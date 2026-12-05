use crate::{authorization::require_permission, error::ApiError};
use axum::{
    Json,
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use fixr_domain::auth::{AccessClaims, AuthCrypto, AuthError, TokenPair};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{MySql, MySqlPool, Row, Transaction};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration as StdDuration, Instant},
};
use tokio::sync::Mutex;
use uuid::Uuid;
use validator::Validate;

#[derive(Clone)]
pub struct SecurityState {
    pub pool: MySqlPool,
    pub crypto: AuthCrypto,
    pub rate_limiter: AuthRateLimiter,
}

#[derive(Clone, Default)]
pub struct AuthRateLimiter(Arc<Mutex<HashMap<String, (Instant, u16)>>>);

impl AuthRateLimiter {
    async fn check(&self, key: &str) -> Result<(), ApiError> {
        let mut entries = self.0.lock().await;
        let now = Instant::now();
        entries.retain(|_, (started, _)| now.duration_since(*started) < StdDuration::from_secs(60));
        let entry = entries.entry(key.to_owned()).or_insert((now, 0));
        entry.1 += 1;
        if entry.1 > 5 {
            Err(ApiError::rate_limited())
        } else {
            Ok(())
        }
    }
}

#[derive(Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(length(min = 1, max = 160))]
    name: String,
    #[validate(email)]
    email: String,
    #[validate(length(min = 12, max = 128))]
    password: String,
    #[validate(length(min = 32, max = 256))]
    invitation_token: String,
}
#[derive(Deserialize, Validate)]
pub struct LoginRequest {
    organization_id: Uuid,
    #[validate(email)]
    email: String,
    #[validate(length(min = 1, max = 128))]
    password: String,
}
#[derive(Deserialize, Validate)]
pub struct RefreshRequest {
    #[validate(length(min = 32, max = 256))]
    refresh_token: String,
}
#[derive(Deserialize, Validate)]
pub struct ChangePasswordRequest {
    #[validate(length(min = 1, max = 128))]
    current_password: String,
    #[validate(length(min = 12, max = 128))]
    new_password: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    access_token: String,
    refresh_token: String,
    token_type: &'static str,
    expires_in: i64,
}
#[derive(Serialize)]
pub struct PrincipalResponse {
    user_id: Uuid,
    organization_id: Uuid,
    role: String,
    permissions: Vec<String>,
}
#[derive(Serialize)]
pub struct SuccessResponse {
    success: bool,
}

struct IdentityRow {
    user_id: Uuid,
    organization_id: Uuid,
    role: String,
    permissions: Vec<String>,
    password_hash: String,
    status: String,
}

pub async fn register(
    State(state): State<SecurityState>,
    Json(request): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    request.validate().map_err(|_| ApiError::invalid())?;
    state
        .rate_limiter
        .check(&format!("register:{}", request.email.to_lowercase()))
        .await?;
    let invite_hash: [u8; 32] = Sha256::digest(request.invitation_token.as_bytes()).into();
    let password = request.password;
    let password_hash = tokio::task::spawn_blocking(move || AuthCrypto::hash_password(&password))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|_| ApiError::internal())?;
    let mut tx = state.pool.begin().await.map_err(db_error)?;
    let invitation = sqlx::query("SELECT HEX(i.id) invite_id, HEX(i.organization_id) organization_id, HEX(i.role_id) role_id, i.email, r.name role_name, r.permissions FROM organization_invitations i JOIN roles r ON r.organization_id=i.organization_id AND r.id=i.role_id WHERE i.token_hash=? AND i.accepted_at IS NULL AND i.revoked_at IS NULL AND i.expires_at > CURRENT_TIMESTAMP(6) FOR UPDATE")
        .bind(invite_hash.as_slice()).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or_else(ApiError::unauthorized)?;
    let invited_email: String = invitation.try_get("email").map_err(db_error)?;
    if !invited_email.eq_ignore_ascii_case(&request.email) {
        return Err(ApiError::unauthorized());
    }
    let organization_id = parse_hex_uuid(invitation.try_get("organization_id").map_err(db_error)?)?;
    let role_id = parse_hex_uuid(invitation.try_get("role_id").map_err(db_error)?)?;
    let role: String = invitation.try_get("role_name").map_err(db_error)?;
    let permissions = parse_permissions(invitation.try_get("permissions").map_err(db_error)?)?;
    let user_id = Uuid::new_v4();
    let result = sqlx::query("INSERT INTO users (id,organization_id,role_id,name,email,password_hash,status,password_changed_at) VALUES (?,?,?,?,?,?,'active',CURRENT_TIMESTAMP(6))")
        .bind(user_id.as_bytes().as_slice()).bind(organization_id.as_bytes().as_slice()).bind(role_id.as_bytes().as_slice()).bind(request.name.trim()).bind(request.email.to_lowercase()).bind(password_hash).execute(&mut *tx).await;
    if result.is_err() {
        return Err(ApiError::conflict());
    }
    sqlx::query(
        "UPDATE organization_invitations SET accepted_at=CURRENT_TIMESTAMP(6) WHERE token_hash=?",
    )
    .bind(invite_hash.as_slice())
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    let pair = create_session(
        &state.crypto,
        &mut tx,
        user_id,
        organization_id,
        role,
        permissions,
    )
    .await?;
    audit(
        &mut tx,
        organization_id,
        Some(user_id),
        "auth.registration",
        "user",
        Some(user_id),
    )
    .await?;
    tx.commit().await.map_err(db_error)?;
    Ok(Json(auth_response(pair)))
}

pub async fn login(
    State(state): State<SecurityState>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    request.validate().map_err(|_| ApiError::invalid())?;
    let email = request.email.to_lowercase();
    state.rate_limiter.check(&format!("login:{email}")).await?;
    let row = sqlx::query("SELECT HEX(u.id) user_id, HEX(u.organization_id) organization_id, u.password_hash, u.status, r.name role_name, r.permissions FROM users u JOIN roles r ON r.organization_id=u.organization_id AND r.id=u.role_id JOIN organizations o ON o.id=u.organization_id WHERE u.organization_id=? AND u.email=? AND o.status='active' LIMIT 1")
        .bind(request.organization_id.as_bytes().as_slice()).bind(&email).fetch_optional(&state.pool).await.map_err(db_error)?.ok_or_else(ApiError::unauthorized)?;
    let identity = identity_from_row(&row)?;
    if identity.status != "active" {
        return Err(ApiError::unauthorized());
    }
    let password = request.password;
    let encoded = identity.password_hash.clone();
    tokio::task::spawn_blocking(move || AuthCrypto::verify_password(&password, &encoded))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|_| ApiError::unauthorized())?;
    let mut tx = state.pool.begin().await.map_err(db_error)?;
    let pair = create_session(
        &state.crypto,
        &mut tx,
        identity.user_id,
        identity.organization_id,
        identity.role,
        identity.permissions,
    )
    .await?;
    audit(
        &mut tx,
        identity.organization_id,
        Some(identity.user_id),
        "auth.login",
        "session",
        None,
    )
    .await?;
    tx.commit().await.map_err(db_error)?;
    Ok(Json(auth_response(pair)))
}

pub async fn refresh(
    State(state): State<SecurityState>,
    Json(request): Json<RefreshRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    request.validate().map_err(|_| ApiError::invalid())?;
    let hash = AuthCrypto::hash_refresh_token(&request.refresh_token);
    state
        .rate_limiter
        .check(&format!(
            "refresh:{:x}",
            u64::from_be_bytes(hash[..8].try_into().map_err(|_| ApiError::internal())?)
        ))
        .await?;
    let mut tx = state.pool.begin().await.map_err(db_error)?;
    let row = sqlx::query("SELECT HEX(t.id) token_id, t.consumed_at, HEX(s.id) session_id, HEX(s.organization_id) organization_id, HEX(s.user_id) user_id, s.revoked_at, s.expires_at, u.status, r.name role_name, r.permissions FROM auth_refresh_tokens t JOIN auth_sessions s ON s.id=t.session_id JOIN users u ON u.organization_id=s.organization_id AND u.id=s.user_id JOIN roles r ON r.organization_id=u.organization_id AND r.id=u.role_id WHERE t.token_hash=? FOR UPDATE")
        .bind(hash.as_slice()).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or_else(ApiError::unauthorized)?;
    let session_id = parse_hex_uuid(row.try_get("session_id").map_err(db_error)?)?;
    let organization_id = parse_hex_uuid(row.try_get("organization_id").map_err(db_error)?)?;
    let user_id = parse_hex_uuid(row.try_get("user_id").map_err(db_error)?)?;
    let consumed: Option<chrono::DateTime<Utc>> = row.try_get("consumed_at").map_err(db_error)?;
    if consumed.is_some() {
        sqlx::query("UPDATE auth_sessions SET revoked_at=CURRENT_TIMESTAMP(6), revoked_reason='refresh_reuse' WHERE id=?").bind(session_id.as_bytes().as_slice()).execute(&mut *tx).await.map_err(db_error)?;
        audit(
            &mut tx,
            organization_id,
            Some(user_id),
            "auth.refresh_reuse",
            "session",
            Some(session_id),
        )
        .await?;
        tx.commit().await.map_err(db_error)?;
        return Err(ApiError::unauthorized());
    }
    let revoked: Option<chrono::DateTime<Utc>> = row.try_get("revoked_at").map_err(db_error)?;
    let expires: chrono::DateTime<Utc> = row.try_get("expires_at").map_err(db_error)?;
    let status: String = row.try_get("status").map_err(db_error)?;
    if revoked.is_some() || expires < Utc::now() || status != "active" {
        return Err(ApiError::unauthorized());
    }
    let role: String = row.try_get("role_name").map_err(db_error)?;
    let permissions = parse_permissions(row.try_get("permissions").map_err(db_error)?)?;
    let pair = state
        .crypto
        .issue_pair(user_id, organization_id, role, permissions, session_id)
        .map_err(auth_error)?;
    let new_token_id = Uuid::new_v4();
    let old_token_id = parse_hex_uuid(row.try_get("token_id").map_err(db_error)?)?;
    insert_refresh(&mut tx, new_token_id, session_id, &pair).await?;
    sqlx::query("UPDATE auth_refresh_tokens SET consumed_at=CURRENT_TIMESTAMP(6), replaced_by=? WHERE id=? AND consumed_at IS NULL").bind(new_token_id.as_bytes().as_slice()).bind(old_token_id.as_bytes().as_slice()).execute(&mut *tx).await.map_err(db_error)?;
    sqlx::query("UPDATE auth_sessions SET last_used_at=CURRENT_TIMESTAMP(6) WHERE id=?")
        .bind(session_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
    tx.commit().await.map_err(db_error)?;
    Ok(Json(auth_response(pair)))
}

pub async fn logout(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<SuccessResponse>, ApiError> {
    let principal = authenticate(&state, &headers).await?;
    sqlx::query("UPDATE auth_sessions SET revoked_at=CURRENT_TIMESTAMP(6), revoked_reason='logout' WHERE id=? AND revoked_at IS NULL").bind(principal.session_id.as_bytes().as_slice()).execute(&state.pool).await.map_err(db_error)?;
    Ok(Json(SuccessResponse { success: true }))
}

pub async fn change_password(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<Json<SuccessResponse>, ApiError> {
    request.validate().map_err(|_| ApiError::invalid())?;
    let principal = authenticate(&state, &headers).await?;
    let row = sqlx::query(
        "SELECT password_hash FROM users WHERE organization_id=? AND id=? AND status='active'",
    )
    .bind(principal.organization_id.as_bytes().as_slice())
    .bind(principal.sub.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(db_error)?
    .ok_or_else(ApiError::unauthorized)?;
    let encoded: String = row.try_get("password_hash").map_err(db_error)?;
    let current = request.current_password;
    tokio::task::spawn_blocking(move || AuthCrypto::verify_password(&current, &encoded))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|_| ApiError::unauthorized())?;
    let new_password = request.new_password;
    let new_hash = tokio::task::spawn_blocking(move || AuthCrypto::hash_password(&new_password))
        .await
        .map_err(|_| ApiError::internal())?
        .map_err(|_| ApiError::internal())?;
    let mut tx = state.pool.begin().await.map_err(db_error)?;
    sqlx::query("UPDATE users SET password_hash=?, password_changed_at=CURRENT_TIMESTAMP(6) WHERE organization_id=? AND id=?").bind(new_hash).bind(principal.organization_id.as_bytes().as_slice()).bind(principal.sub.as_bytes().as_slice()).execute(&mut *tx).await.map_err(db_error)?;
    sqlx::query("UPDATE auth_sessions SET revoked_at=CURRENT_TIMESTAMP(6), revoked_reason='password_changed' WHERE organization_id=? AND user_id=? AND revoked_at IS NULL").bind(principal.organization_id.as_bytes().as_slice()).bind(principal.sub.as_bytes().as_slice()).execute(&mut *tx).await.map_err(db_error)?;
    audit(
        &mut tx,
        principal.organization_id,
        Some(principal.sub),
        "auth.password_changed",
        "user",
        Some(principal.sub),
    )
    .await?;
    tx.commit().await.map_err(db_error)?;
    Ok(Json(SuccessResponse { success: true }))
}

pub async fn me(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<PrincipalResponse>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    Ok(Json(PrincipalResponse {
        user_id: claims.sub,
        organization_id: claims.organization_id,
        role: claims.role,
        permissions: claims.permissions,
    }))
}

pub async fn authorize_permission(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(permission): Path<String>,
) -> Result<Json<SuccessResponse>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    require_permission(&claims, &permission)?;
    Ok(Json(SuccessResponse { success: true }))
}

pub async fn websocket(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let principal = authenticate(&state, &headers).await?;
    Ok(ws
        .on_upgrade(move |socket| websocket_loop(socket, state, principal))
        .into_response())
}

#[derive(Deserialize)]
struct Subscription {
    action: String,
    job_id: Option<Uuid>,
}
async fn websocket_loop(mut socket: WebSocket, state: SecurityState, principal: AccessClaims) {
    while let Some(Ok(message)) = socket.recv().await {
        match message {
            Message::Ping(payload) => {
                if socket.send(Message::Pong(payload)).await.is_err() {
                    break;
                }
            }
            Message::Close(frame) => {
                let _ = socket.send(Message::Close(frame)).await;
                let _ = futures_util::SinkExt::close(&mut socket).await;
                break;
            }
            Message::Text(text) => {
                let allowed = match serde_json::from_str::<Subscription>(&text) {
                    Ok(request) if request.action == "subscribe_job" => {
                        authorize_job_subscription(&state, &principal, request.job_id).await
                    }
                    _ => false,
                };
                let response = if allowed {
                    r#"{"type":"subscribed"}"#
                } else {
                    r#"{"error":{"code":"forbidden","message":"Permission denied"}}"#
                };
                if socket.send(Message::Text(response.into())).await.is_err() {
                    break;
                }
            }
            Message::Binary(_) | Message::Pong(_) => {}
        }
    }
}

async fn authorize_job_subscription(
    state: &SecurityState,
    principal: &AccessClaims,
    job_id: Option<Uuid>,
) -> bool {
    if require_permission(principal, "jobs.read").is_err() {
        return false;
    }
    let Some(job_id) = job_id else {
        return false;
    };
    sqlx::query_scalar::<_, i32>("SELECT 1 FROM jobs WHERE organization_id=? AND id=?")
        .bind(principal.organization_id.as_bytes().as_slice())
        .bind(job_id.as_bytes().as_slice())
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten()
        .is_some()
}

pub async fn authenticate(
    state: &SecurityState,
    headers: &HeaderMap,
) -> Result<AccessClaims, ApiError> {
    let value = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or_else(ApiError::unauthorized)?;
    let claims = state
        .crypto
        .validate_access_token(value)
        .map_err(auth_error)?;
    let active = sqlx::query_scalar::<_, i32>("SELECT 1 FROM auth_sessions s JOIN users u ON u.organization_id=s.organization_id AND u.id=s.user_id WHERE s.id=? AND s.organization_id=? AND s.user_id=? AND s.revoked_at IS NULL AND s.expires_at>CURRENT_TIMESTAMP(6) AND u.status='active'")
        .bind(claims.session_id.as_bytes().as_slice()).bind(claims.organization_id.as_bytes().as_slice()).bind(claims.sub.as_bytes().as_slice()).fetch_optional(&state.pool).await.map_err(db_error)?.is_some();
    if !active {
        return Err(ApiError::unauthorized());
    }
    Ok(claims)
}

async fn create_session(
    crypto: &AuthCrypto,
    tx: &mut Transaction<'_, MySql>,
    user_id: Uuid,
    organization_id: Uuid,
    role: String,
    permissions: Vec<String>,
) -> Result<TokenPair, ApiError> {
    let session_id = Uuid::new_v4();
    let pair = crypto
        .issue_pair(user_id, organization_id, role, permissions, session_id)
        .map_err(auth_error)?;
    sqlx::query("INSERT INTO auth_sessions (id,organization_id,user_id,expires_at) VALUES (?,?,?,FROM_UNIXTIME(?))").bind(session_id.as_bytes().as_slice()).bind(organization_id.as_bytes().as_slice()).bind(user_id.as_bytes().as_slice()).bind(pair.refresh_expires_at).execute(&mut **tx).await.map_err(db_error)?;
    insert_refresh(tx, Uuid::new_v4(), session_id, &pair).await?;
    Ok(pair)
}
async fn insert_refresh(
    tx: &mut Transaction<'_, MySql>,
    token_id: Uuid,
    session_id: Uuid,
    pair: &TokenPair,
) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO auth_refresh_tokens (id,session_id,token_hash,expires_at) VALUES (?,?,?,FROM_UNIXTIME(?))").bind(token_id.as_bytes().as_slice()).bind(session_id.as_bytes().as_slice()).bind(pair.refresh_token_hash.as_slice()).bind(pair.refresh_expires_at).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}
async fn audit(
    tx: &mut Transaction<'_, MySql>,
    organization_id: Uuid,
    actor: Option<Uuid>,
    event: &'static str,
    target_type: &'static str,
    target: Option<Uuid>,
) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO audit_events (organization_id,actor_user_id,event_type,target_type,target_id,metadata) VALUES (?,?,?,?,?,JSON_OBJECT())")
        .bind(organization_id.as_bytes().as_slice()).bind(actor.map(|v| v.as_bytes().to_vec())).bind(event).bind(target_type).bind(target.map(|v| v.as_bytes().to_vec())).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}
fn auth_response(pair: TokenPair) -> AuthResponse {
    AuthResponse {
        access_token: pair.access_token,
        refresh_token: pair.refresh_token,
        token_type: "Bearer",
        expires_in: pair.access_expires_at - Utc::now().timestamp(),
    }
}
fn identity_from_row(row: &sqlx::mysql::MySqlRow) -> Result<IdentityRow, ApiError> {
    Ok(IdentityRow {
        user_id: parse_hex_uuid(row.try_get("user_id").map_err(db_error)?)?,
        organization_id: parse_hex_uuid(row.try_get("organization_id").map_err(db_error)?)?,
        role: row.try_get("role_name").map_err(db_error)?,
        permissions: parse_permissions(row.try_get("permissions").map_err(db_error)?)?,
        password_hash: row.try_get("password_hash").map_err(db_error)?,
        status: row.try_get("status").map_err(db_error)?,
    })
}
fn parse_hex_uuid(value: String) -> Result<Uuid, ApiError> {
    Uuid::parse_str(&value).map_err(|_| ApiError::internal())
}
fn parse_permissions(value: serde_json::Value) -> Result<Vec<String>, ApiError> {
    serde_json::from_value(value).map_err(|_| ApiError::internal())
}
fn db_error(error: sqlx::Error) -> ApiError {
    tracing::error!(%error, "database operation failed");
    ApiError::internal()
}
fn auth_error(error: AuthError) -> ApiError {
    match error {
        AuthError::InvalidCredentials | AuthError::InvalidToken | AuthError::TokenExpired => {
            ApiError::unauthorized()
        }
        _ => ApiError::internal(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{migrated_test_pool, unique_test_email};
    use axum::extract::State;
    use axum::http::StatusCode;
    use sqlx::mysql::MySqlPoolOptions;
    #[test]
    fn rbac_denies_by_default_and_accepts_explicit_permission() {
        let mut claims = AccessClaims {
            sub: Uuid::new_v4(),
            organization_id: Uuid::new_v4(),
            role: "technician".into(),
            permissions: vec![],
            session_id: Uuid::new_v4(),
            iat: 1,
            exp: i64::MAX,
            iss: "fixr".into(),
            aud: "fixr-api".into(),
        };
        assert!(require_permission(&claims, "jobs.read").is_err());
        claims.permissions.push("jobs.read".into());
        assert!(require_permission(&claims, "jobs.read").is_ok());
        assert!(require_permission(&claims, "users.manage").is_err());
    }
    #[tokio::test]
    async fn auth_rate_limit_blocks_sixth_attempt() {
        let limiter = AuthRateLimiter::default();
        for _ in 0..5 {
            limiter.check("same-principal").await.unwrap();
        }
        assert!(limiter.check("same-principal").await.is_err());
    }

    #[tokio::test]
    async fn missing_bearer_token_is_rejected_before_database_access() {
        let pool = MySqlPoolOptions::new()
            .connect_lazy("mysql://fixr:unused@127.0.0.1:1/fixr_test")
            .expect("test URL is syntactically valid");
        let state = SecurityState {
            pool,
            crypto: AuthCrypto::new(b"0123456789abcdef0123456789abcdef", "fixr", "fixr-api")
                .unwrap(),
            rate_limiter: AuthRateLimiter::default(),
        };
        let error = authenticate(&state, &HeaderMap::new()).await.unwrap_err();
        assert_eq!(error.status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    #[ignore = "requires a disposable MySQL 8 database in FIXR_TEST_DATABASE_URL"]
    async fn mysql_authentication_and_tenant_security_behaviors() {
        let pool = migrated_test_pool().await;
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();

        let org_a = Uuid::new_v4();
        let org_b = Uuid::new_v4();
        let role_a = Uuid::new_v4();
        let role_b = Uuid::new_v4();
        let inviter = Uuid::new_v4();
        let run = Uuid::new_v4().simple().to_string();
        let inviter_email = unique_test_email("inviter");
        let new_email = unique_test_email("new");
        for (org, name) in [(org_a, "Tenant A"), (org_b, "Tenant B")] {
            sqlx::query("INSERT INTO organizations(id,name) VALUES (?,?)")
                .bind(org.as_bytes().as_slice())
                .bind(name)
                .execute(&pool)
                .await
                .unwrap();
        }
        for (role, org) in [(role_a, org_a), (role_b, org_b)] {
            sqlx::query("INSERT INTO roles(id,organization_id,name,permissions) VALUES (?,?,?,JSON_ARRAY('jobs.read'))")
                .bind(role.as_bytes().as_slice()).bind(org.as_bytes().as_slice()).bind("technician").execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO users(id,organization_id,role_id,name,email,status) VALUES (?,?,?,?,?,'active')")
            .bind(inviter.as_bytes().as_slice()).bind(org_a.as_bytes().as_slice()).bind(role_a.as_bytes().as_slice())
            .bind("Inviter").bind(&inviter_email).execute(&pool).await.unwrap();

        let cross_tenant_user = sqlx::query("INSERT INTO users(id,organization_id,role_id,name,email,status) VALUES (?,?,?,?,?,'active')")
            .bind(Uuid::new_v4().as_bytes().as_slice()).bind(org_a.as_bytes().as_slice()).bind(role_b.as_bytes().as_slice())
            .bind("Cross tenant").bind(format!("cross-{run}@example.test")).execute(&pool).await;
        assert!(
            cross_tenant_user.is_err(),
            "composite tenant foreign key must reject a role from another organization"
        );

        let invitation_token = format!("a-cryptographically-random-test-invitation-token-{run}");
        let invitation_hash: [u8; 32] = Sha256::digest(invitation_token.as_bytes()).into();
        sqlx::query("INSERT INTO organization_invitations(id,organization_id,role_id,email,token_hash,expires_at,invited_by) VALUES (?,?,?,?,?,DATE_ADD(NOW(),INTERVAL 1 HOUR),?)")
            .bind(Uuid::new_v4().as_bytes().as_slice()).bind(org_a.as_bytes().as_slice()).bind(role_a.as_bytes().as_slice())
            .bind(&new_email).bind(invitation_hash.as_slice()).bind(inviter.as_bytes().as_slice()).execute(&pool).await.unwrap();
        let state = SecurityState {
            pool: pool.clone(),
            crypto: AuthCrypto::new(b"0123456789abcdef0123456789abcdef", "fixr", "fixr-api")
                .unwrap(),
            rate_limiter: AuthRateLimiter::default(),
        };
        let registered = register(
            State(state.clone()),
            Json(RegisterRequest {
                name: "New User".into(),
                email: new_email.clone(),
                password: "correct horse battery staple".into(),
                invitation_token,
            }),
        )
        .await
        .unwrap()
        .0;
        assert!(!registered.refresh_token.is_empty());

        let bad_login = login(
            State(state.clone()),
            Json(LoginRequest {
                organization_id: org_a,
                email: new_email.clone(),
                password: "wrong password".into(),
            }),
        )
        .await;
        assert!(bad_login.is_err());
        let logged_in = login(
            State(state.clone()),
            Json(LoginRequest {
                organization_id: org_a,
                email: new_email,
                password: "correct horse battery staple".into(),
            }),
        )
        .await
        .unwrap()
        .0;
        let rotated = refresh(
            State(state.clone()),
            Json(RefreshRequest {
                refresh_token: logged_in.refresh_token.clone(),
            }),
        )
        .await
        .unwrap()
        .0;
        assert_ne!(logged_in.refresh_token, rotated.refresh_token);
        assert!(
            refresh(
                State(state.clone()),
                Json(RefreshRequest {
                    refresh_token: logged_in.refresh_token
                })
            )
            .await
            .is_err()
        );

        let claims = state
            .crypto
            .validate_access_token(&registered.access_token)
            .unwrap();
        let other_job = Uuid::new_v4();
        assert!(!authorize_job_subscription(&state, &claims, Some(other_job)).await);
        sqlx::query("UPDATE users SET status='inactive' WHERE organization_id=? AND id=?")
            .bind(org_a.as_bytes().as_slice())
            .bind(claims.sub.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {}", registered.access_token)
                .parse()
                .unwrap(),
        );
        assert!(authenticate(&state, &headers).await.is_err());
    }
}
