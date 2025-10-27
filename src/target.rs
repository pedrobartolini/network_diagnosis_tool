#[derive(Clone)]
pub struct Target {
  pub name:     String,
  pub hostname: Option<String>,
  pub addr:     std::net::IpAddr
}

impl Target {
  pub async fn new_from_hostname(name: &str, hostname: &str) -> anyhow::Result<Self> {
    let addrs = tokio::net::lookup_host((hostname, 0)).await?;
    let addr = addrs
      .filter_map(|sockaddr| match sockaddr {
        std::net::SocketAddr::V4(v4) => Some(std::net::IpAddr::V4(*v4.ip())),
        std::net::SocketAddr::V6(v6) => Some(std::net::IpAddr::V6(*v6.ip()))
      })
      .next()
      .ok_or_else(|| anyhow::anyhow!("No IP address found for hostname {}", hostname))?;

    Ok(Target { name: name.to_string(), hostname: Some(hostname.to_string()), addr })
  }

  pub fn new_from_ip(name: &str, ip: &str) -> anyhow::Result<Self> {
    let addr: std::net::IpAddr = ip.parse()?;
    Ok(Target { name: name.to_string(), hostname: None, addr })
  }
}
