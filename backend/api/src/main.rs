mod authorization;
mod billing;
mod catalogue;
mod customers;
mod error;
mod hierarchy;
mod jobs;
mod payments;
mod security;
mod team;
#[cfg(test)]
mod test_support;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use fixr_domain::auth::AuthCrypto;
use serde::Serialize;
use sqlx::{MySqlPool, mysql::MySqlPoolOptions};
use std::{env, sync::Arc, time::Duration};

#[derive(Clone)]
struct AppState {
    pool: MySqlPool,
}
#[derive(Serialize)]
struct Health {
    api: &'static str,
    database: &'static str,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be configured");
    let pool = MySqlPoolOptions::new()
        .acquire_timeout(Duration::from_secs(2))
        .connect_lazy(&database_url)
        .expect("DATABASE_URL must be valid");
    let health_state = Arc::new(AppState { pool: pool.clone() });
    let jwt_secret = env::var("JWT_SECRET").expect("JWT_SECRET must be configured");
    let security_state = security::SecurityState {
        pool,
        crypto: AuthCrypto::new(jwt_secret.as_bytes(), "fixr", "fixr-api")
            .expect("JWT_SECRET must contain at least 32 bytes"),
        rate_limiter: security::AuthRateLimiter::default(),
    };
    let health_routes = Router::new()
        .route("/api/v1/health", get(health))
        .with_state(health_state);
    let security_routes = Router::new()
        .route("/api/v1/auth/register", post(security::register))
        .route("/api/v1/auth/login", post(security::login))
        .route("/api/v1/auth/refresh", post(security::refresh))
        .route("/api/v1/auth/logout", post(security::logout))
        .route(
            "/api/v1/auth/change-password",
            post(security::change_password),
        )
        .route("/api/v1/auth/me", get(security::me))
        .route(
            "/api/v1/auth/authorize/{permission}",
            get(security::authorize_permission),
        )
        .route("/api/v1/ws", get(security::websocket))
        .with_state(security_state.clone());
    let hierarchy_routes = hierarchy::router(security_state.clone());
    let team_routes = team::router(security_state.clone());
    let catalogue_routes = catalogue::router(security_state.clone());
    let customer_routes = customers::router(security_state.clone());
    let job_routes = jobs::router(security_state.clone());
    let billing_routes = billing::router(security_state.clone());
    let payment_routes = payments::router(security_state);
    let app = health_routes
        .merge(security_routes)
        .merge(hierarchy_routes)
        .merge(team_routes)
        .merge(catalogue_routes)
        .merge(customer_routes)
        .merge(job_routes)
        .merge(billing_routes)
        .merge(payment_routes);
    let addr = format!(
        "{}:{}",
        env::var("API_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
        env::var("API_PORT").unwrap_or_else(|_| "8080".into())
    );
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("API bind failed");
    tracing::info!(%addr,"Fixr API listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("API server failed");
}
async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let database = if sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.pool)
        .await
        .is_ok()
    {
        "healthy"
    } else {
        "unhealthy"
    };
    let code = if database == "healthy" {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        code,
        Json(Health {
            api: "healthy",
            database,
        }),
    )
}
async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to install shutdown signal handler");
    }
    tracing::info!("Fixr API shutdown requested");
}
