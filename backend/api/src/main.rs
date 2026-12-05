use axum::{
    Json, Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use serde::Serialize;
use sqlx::MySqlPool;
use std::{env, sync::Arc};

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
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be configured");
    let pool = MySqlPool::connect_lazy(&database_url).expect("DATABASE_URL must be valid");
    let state = Arc::new(AppState { pool });
    let app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/ws", get(ws))
        .with_state(state);
    let addr = format!(
        "{}:{}",
        env::var("API_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
        env::var("API_PORT").unwrap_or_else(|_| "8080".into())
    );
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("API bind failed");
    tracing::info!(%addr,"ID FIXR API listening");
    axum::serve(listener, app).await.expect("API server failed");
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
async fn ws(ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(socket)
}
async fn socket(mut socket: WebSocket) {
    while let Some(Ok(message)) = socket.recv().await {
        if matches!(message, Message::Close(_)) {
            break;
        }
        if socket.send(message).await.is_err() {
            break;
        }
    }
}
