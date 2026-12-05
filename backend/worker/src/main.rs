use std::time::Duration;
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().init();
    tracing::info!("ID FIXR worker ready");
    loop {
        tokio::time::sleep(Duration::from_secs(60)).await;
        tracing::debug!("worker heartbeat")
    }
}
