use std::collections::HashSet;
use std::net::IpAddr;
use std::time::Duration;
use std::time::Instant;

use windows::Win32::NetworkManagement::IpHelper::ICMP_ECHO_REPLY;
use windows::Win32::NetworkManagement::IpHelper::IP_OPTION_INFORMATION;
use windows::Win32::NetworkManagement::IpHelper::IP_SUCCESS;
use windows::Win32::NetworkManagement::IpHelper::IcmpCloseHandle;
use windows::Win32::NetworkManagement::IpHelper::IcmpCreateFile;
use windows::Win32::NetworkManagement::IpHelper::IcmpSendEcho;

use super::*;

#[derive(Debug)]
pub struct TraceRouteHop {
  pub timestamp:    timestamp::Timestamp,
  pub ttl:          Option<u8>,
  pub addr:         Option<IpAddr>,
  pub hostname:     Option<String>,
  pub private_addr: bool,
  pub rtt:          Duration
}

pub struct TraceRoute {
  pub target: target::Target
}

impl TraceRoute {
  pub async fn run(target: target::Target, max_hops: u8) -> anyhow::Result<(bool, Vec<TraceRouteHop>)> {
    let (success, mut hops) = tokio::task::spawn_blocking(move || {
      let mut hops = Vec::new();
      let mut success = false;

      let Ok(handle) = (unsafe { IcmpCreateFile() }) else {
        return (false, hops);
      };

      for ttl in 1..=max_hops {
        let start = Instant::now();
        let start_timestamp = timestamp::Timestamp::now();

        const SEND_BUF_LEN: usize = 32;
        let send_buf = [0u8; SEND_BUF_LEN];
        let mut reply_buf = [0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + 8 + SEND_BUF_LEN];

        let mut ip_opt: IP_OPTION_INFORMATION = unsafe { std::mem::zeroed() };
        ip_opt.Ttl = ttl;

        // Windows ICMP APIs are IPv4 only
        let dest_ip: u32 = match target.addr {
          IpAddr::V4(v4) => u32::from_ne_bytes(v4.octets()),
          IpAddr::V6(_) => {
            hops.push(TraceRouteHop { timestamp: start_timestamp, ttl: Some(ttl), addr: None, hostname: None, private_addr: false, rtt: Duration::from_secs(0) });
            continue;
          }
        };

        let ret = unsafe { IcmpSendEcho(handle, dest_ip, send_buf.as_ptr() as *mut _, send_buf.len() as u16, Some(&mut ip_opt), reply_buf.as_mut_ptr() as *mut _, reply_buf.len() as u32, 1000) };

        let rtt = start.elapsed();

        if ret == 0 {
          hops.push(TraceRouteHop { timestamp: start_timestamp, ttl: Some(ttl), addr: None, hostname: None, private_addr: false, rtt });
          break;
        }

        let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };

        let addr = IpAddr::V4(reply.Address.to_ne_bytes().into());

        if reply.Status == IP_SUCCESS && addr == target.addr {
          hops.push(TraceRouteHop { timestamp: start_timestamp, ttl: Some(ttl), addr: Some(addr), hostname: None, private_addr: false, rtt });
          success = true;
          break;
        }

        let successful = match reply.Status {
          IP_TTL_EXPIRED_TRANSIT => true,
          _ => false
        };

        hops.push(TraceRouteHop { timestamp: start_timestamp, ttl: Some(ttl), addr: Some(addr), hostname: None, private_addr: false, rtt });
      }

      unsafe { IcmpCloseHandle(handle) };

      (success, hops)
    })
    .await?;

    // 🔄 Reverse DNS (IP → hostname)
    for hop in &mut hops {
      if let Some(addr) = hop.addr {
        hop.hostname = tokio::task::spawn_blocking(move || dns_lookup::lookup_addr(&addr).ok()).await.ok().flatten();
        hop.private_addr = is_private_addr(&addr);
      }
    }

    Ok((success, hops))
  }

  pub async fn run_reduce(target: target::Target, max_hops: u8) -> anyhow::Result<(bool, Vec<TraceRouteHop>)> {
    let run_result = Self::run(target, max_hops).await;

    run_result.map(|(success, hops)| {
      let mut next_hops = Vec::new();
      let mut inserted_addrs = HashSet::new();

      for hop in hops {
        if inserted_addrs.insert(hop.addr) {
          next_hops.push(hop)
        }
      }

      (success, next_hops)
    })
  }
}

fn is_private_addr(ip: &std::net::IpAddr) -> bool {
  match ip {
    std::net::IpAddr::V4(v4) => {
      let octets = v4.octets();
      (octets[0] == 10) || (octets[0] == 172 && (16..=31).contains(&octets[1])) || (octets[0] == 192 && octets[1] == 168) || (octets[0] == 100 && (64..=127).contains(&octets[1])) // CGNAT
    }
    std::net::IpAddr::V6(_) => false // IPv6 private ranges exist but more complex
  }
}
