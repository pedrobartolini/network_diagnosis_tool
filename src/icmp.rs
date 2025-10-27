use std::sync::Arc;
use std::sync::RwLock;

use chrono::format;
use tokio::io::AsyncWriteExt;

use super::*;

#[derive(Debug)]
pub struct IcmpStatus {
  timestamp: timestamp::Timestamp,
  seq:       u16,
  bytes:     usize,
  rtt:       tokio::time::Duration,
  ttl:       Option<u8>
}

impl IcmpStatus {
  pub fn to_row(&self, target: &target::Target) -> String {
    let ttl_str = match self.ttl {
      Some(ttl) => ttl.to_string(),
      None => "N/A".to_string()
    };

    format!("[{}]\ttarget={}\taddr={}\tseq={}\tbytes={}\trtt={}ms\tttl={}", self.timestamp.format_brt(), target.name, target.addr, self.seq, self.bytes, self.rtt.as_millis(), ttl_str)
  }

  pub fn to_row_failed(seq: u16, elapsed: tokio::time::Duration, target: &target::Target) -> String {
    format!("[{}]\ttarget={}\taddr={}\tseq={}\trequest timed out after {}ms", timestamp::Timestamp::now().format_brt(), target.name, target.addr, seq, elapsed.as_millis())
  }
}

#[derive(Default, Debug)]
pub struct IcmpPingerState {
  sent_packets:     u64,
  received_packets: u64,
  last_status:      Option<IcmpStatus>
}

#[derive(Clone)]
pub struct IcmpPinger {
  target:            target::Target,
  ping_rate_per_sec: u64,
  pub state:         Arc<RwLock<IcmpPingerState>>
}

impl IcmpPinger {
  pub fn new(target: target::Target, ping_rate_per_sec: u64) -> Self { Self { target, ping_rate_per_sec, state: Arc::new(RwLock::new(IcmpPingerState::default())) } }
  pub fn start(&self) -> tokio::task::JoinHandle<anyhow::Result<()>> { tokio::spawn(icmp_pinger_loop(self.clone())) }
}

async fn icmp_pinger_loop(pinger: IcmpPinger) -> anyhow::Result<()> {
  let icmp_client = surge_ping::Client::new(&Default::default())?;

  let mut icmp_pinger = icmp_client.pinger(pinger.target.addr, surge_ping::PingIdentifier(rand::random())).await;
  icmp_pinger.timeout(tokio::time::Duration::from_secs(pinger.ping_rate_per_sec));

  let mut seq = 0;

  let interval = tokio::time::Duration::from_secs_f64(1.0 / pinger.ping_rate_per_sec as f64);

  // ensure folder exists
  // open log file
  tokio::fs::create_dir_all(format!("logs/{}", START_TIME.format_brt_filename())).await?;
  let mut log_file = tokio::fs::OpenOptions::new().create(true).append(true).open(format!("logs/{}/{}.log", START_TIME.format_brt_filename(), pinger.target.name)).await?;

  loop {
    let start_instant = tokio::time::Instant::now();
    let start_timestamp = timestamp::Timestamp::now();

    let ping_result = icmp_pinger.ping(surge_ping::PingSequence(seq), &[0u8; 32]).await;
    let elapsed = start_instant.elapsed();

    match ping_result {
      Ok((reply, _)) => {
        let (size, ttl) = match &reply {
          surge_ping::IcmpPacket::V4(r) => (r.get_size(), r.get_ttl()),
          surge_ping::IcmpPacket::V6(r) => (r.get_size(), None)
        };

        let status = IcmpStatus { timestamp: start_timestamp, seq, bytes: size, rtt: elapsed, ttl };

        let status_as_row = status.to_row(&pinger.target);
        log_file.write_all(format!("{}\n", status_as_row).as_bytes()).await?;
        println!("{}", status_as_row);

        {
          let mut state = pinger.state.write().unwrap();
          state.sent_packets += 1;
          state.received_packets += 1;
          state.last_status = Some(status);
        }
      }

      Err(_) => {
        // init traceroute to locate failing node

        {
          let mut state = pinger.state.write().unwrap();
          state.sent_packets += 1;
        }

        let status_as_row = IcmpStatus::to_row_failed(seq, elapsed, &pinger.target);
        log_file.write_all(format!("{}\n", status_as_row).as_bytes()).await?;
        println!("{}", status_as_row);
      }
    }

    seq = seq.wrapping_add(1);

    // sleep for the remainder of the interval, targeting the rate per sec
    if elapsed < interval {
      tokio::time::sleep(interval - elapsed).await;
    }
  }
}
