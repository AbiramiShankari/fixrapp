use sqlx::MySqlPool;
use std::{env, time::Duration};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt().init();
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be configured");
    let pool = MySqlPool::connect(&database_url)
        .await
        .expect("worker database connection failed");
    let mut heartbeat = tokio::time::interval(Duration::from_secs(60));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tracing::info!("Fixr worker ready");
    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if let Err(error) = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&pool).await {
                    tracing::error!(%error, "worker database health check failed");
                } else {
                    tracing::debug!("worker heartbeat");
                }
            }
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    tracing::error!(%error, "failed to install worker shutdown signal handler");
                }
                tracing::info!("Fixr worker shutdown requested");
                break;
            }
        }
    }
    pool.close().await;
}
