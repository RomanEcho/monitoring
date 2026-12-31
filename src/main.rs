use std::time::Duration;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    tracing::info!("RomanEcho Monitoring starting");

    loop {
        tracing::debug!("Collecting metrics (not yet implemented)");
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
