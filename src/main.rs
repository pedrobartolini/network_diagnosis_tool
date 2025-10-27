use std::sync::LazyLock;

mod icmp;
mod target;
mod timestamp;
mod traceroute;
mod utils;

static START_TIME: LazyLock<timestamp::Timestamp> = LazyLock::new(|| timestamp::Timestamp::now());

#[tokio::main]
async fn main() -> anyhow::Result<()> {
  let google_target = target::Target::new_from_hostname("Google", "www.google.com").await?;
  let google_icmp_pinger = icmp::IcmpPinger::new(google_target.clone(), 10);
  let google_icmp_task = google_icmp_pinger.start();

  // let router_target = target::Target::new_from_hostname("Router", "192.168.0.1").await?;
  // let router_icmp_pinger = icmp::IcmpPinger::new(router_target, 10);
  // let router_icmp_task = router_icmp_pinger.start();

  // let google_traceroute_task = tokio::spawn(traceroute::TraceRoute::run_reduce(google_target, 30));
  // let mut google_traceroute_task_waiter = utils::TaskWaiter::new(google_traceroute_task);

  // loop {
  //   let traceroute_result = google_traceroute_task_waiter.recv().await;

  //   if let Some(Ok(Ok((success, hops)))) = traceroute_result {
  //     for hop in hops {
  //       println!("{:?}", hop);
  //     }
  //   }

  //   break;
  // }

  let mut i = 0;

  loop {
    println!("google-state {:?}", google_icmp_pinger.state.read().unwrap());

    if i == 5 {
      google_icmp_task.abort();
    }

    i += 1;

    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
  }

  Ok(())
}
