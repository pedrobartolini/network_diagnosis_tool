pub struct TaskWaiter<T> {
  rx: tokio::sync::mpsc::Receiver<Result<T, tokio::task::JoinError>>
}

impl<T: Send + 'static> TaskWaiter<T> {
  pub fn new(task: tokio::task::JoinHandle<T>) -> Self {
    let (tx, rx) = tokio::sync::mpsc::channel(1);

    tokio::spawn(async move {
      let _ = tx.send(task.await).await;
    });

    Self { rx }
  }

  pub async fn recv(&mut self) -> Option<Result<T, tokio::task::JoinError>> { self.rx.recv().await }
}
