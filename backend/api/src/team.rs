use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, patch, post},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{MySql, Transaction};
use uuid::Uuid;

use crate::{
    error::ApiError,
    security::{SecurityState, authenticate},
};

#[derive(Debug, Serialize)]
pub struct RoleDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub is_protected: bool,
    pub version: u64,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoleRequest {
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct InvitationDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub email: String,
    pub role_id: Uuid,
    pub operating_unit_id: Option<Uuid>,
    pub branch_scope_mode: String,
    pub revoked: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateInvitationRequest {
    pub email: String,
    pub role_id: Uuid,
    pub operating_unit_id: Option<Uuid>,
    pub branch_scope_mode: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateInvitationResponse {
    pub invitation: InvitationDto,
    pub delivery_status: String,
}

#[derive(Debug, Serialize)]
pub struct TeamMemberDto {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role_id: Uuid,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMemberStatusRequest {
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct TechnicianSelfProfileDto {
    pub user_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub email: String,
    pub status: String,
}

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route("/api/v1/roles", get(list_roles).post(create_role))
        .route("/api/v1/roles/{role_id}", delete(delete_role))
        .route(
            "/api/v1/invitations",
            get(list_invitations).post(create_invitation),
        )
        .route("/api/v1/invitations/{id}/revoke", post(revoke_invitation))
        .route("/api/v1/team", get(list_team))
        .route("/api/v1/team/{user_id}/status", patch(update_member_status))
        .route("/api/v1/team/me", get(get_self_profile))
        .with_state(state)
}

async fn record_team_audit_tx(
    tx: &mut Transaction<'_, MySql>,
    organization_id: Uuid,
    actor_user_id: Uuid,
    event_type: &str,
    target_type: &str,
    target_id: Uuid,
    metadata: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_events (organization_id, actor_user_id, event_type, target_type, target_id, metadata) VALUES (?, ?, ?, ?, ?, ?)"
    )
    .bind(organization_id.as_bytes().as_slice())
    .bind(actor_user_id.as_bytes().as_slice())
    .bind(event_type)
    .bind(target_type)
    .bind(target_id.as_bytes().as_slice())
    .bind(metadata.to_string())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn list_roles(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<RoleDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, bool, u64)>(
        "SELECT id, organization_id, name, is_protected, version FROM roles WHERE organization_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(RoleDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    name: r.2,
                    is_protected: r.3,
                    version: r.4,
                })
            })
            .collect(),
    ))
}

async fn create_role(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateRoleRequest>,
) -> Result<(StatusCode, Json<RoleDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.name.trim().is_empty() {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO roles (id, organization_id, name, permissions, is_protected, version) VALUES (?, ?, ?, '[]', FALSE, 1)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.name.trim())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_team_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "team.role.created",
        "role",
        id,
        serde_json::json!({ "name": req.name.trim() }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(RoleDto {
            id,
            organization_id: claims.organization_id,
            name: req.name.trim().to_string(),
            is_protected: false,
            version: 1,
        }),
    ))
}

async fn delete_role(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(role_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let is_protected = sqlx::query_scalar::<_, bool>(
        "SELECT is_protected FROM roles WHERE organization_id = ? AND id = ? FOR UPDATE",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(role_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    match is_protected {
        None => return Err(ApiError::invalid()),
        Some(true) => return Err(ApiError::forbidden()),
        Some(false) => {}
    }

    sqlx::query("DELETE FROM roles WHERE organization_id = ? AND id = ?")
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(role_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::invalid())?;

    record_team_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "team.role.deleted",
        "role",
        role_id,
        serde_json::json!({}),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_invitations(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<InvitationDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, Vec<u8>, Option<Vec<u8>>, String, bool)>(
        "SELECT id, organization_id, email, role_id, operating_unit_id, branch_scope_mode, (revoked_at IS NOT NULL) FROM organization_invitations WHERE organization_id = ? ORDER BY created_at DESC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(InvitationDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    email: r.2,
                    role_id: Uuid::from_slice(&r.3).ok()?,
                    operating_unit_id: r.4.and_then(|b| Uuid::from_slice(&b).ok()),
                    branch_scope_mode: r.5,
                    revoked: r.6,
                })
            })
            .collect(),
    ))
}

async fn create_invitation(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateInvitationRequest>,
) -> Result<(StatusCode, Json<CreateInvitationResponse>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let id = Uuid::new_v4();
    let raw_token = Uuid::new_v4().to_string();
    let token_hash: [u8; 32] = Sha256::digest(raw_token.as_bytes()).into();
    let scope_mode = req
        .branch_scope_mode
        .unwrap_or_else(|| "selected_branches".to_string());

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO organization_invitations (id, organization_id, email, role_id, token_hash, invited_by, expires_at, operating_unit_id, branch_scope_mode) VALUES (?, ?, ?, ?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 72 HOUR), ?, ?)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.email.trim())
    .bind(req.role_id.as_bytes().as_slice())
    .bind(token_hash.as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .bind(req.operating_unit_id.map(|u| u.as_bytes().to_vec()))
    .bind(&scope_mode)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_team_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "team.invitation.issued",
        "invitation",
        id,
        serde_json::json!({ "role_id": req.role_id, "branch_scope_mode": scope_mode }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(CreateInvitationResponse {
            invitation: InvitationDto {
                id,
                organization_id: claims.organization_id,
                email: req.email.trim().to_string(),
                role_id: req.role_id,
                operating_unit_id: req.operating_unit_id,
                branch_scope_mode: scope_mode,
                revoked: false,
            },
            delivery_status: "pending_provider_configuration".to_string(),
        }),
    ))
}

async fn revoke_invitation(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let res = sqlx::query(
        "UPDATE organization_invitations SET revoked_at = CURRENT_TIMESTAMP(6), revoked_by = ? WHERE organization_id = ? AND id = ? AND revoked_at IS NULL"
    )
    .bind(claims.sub.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }

    record_team_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "team.invitation.revoked",
        "invitation",
        id,
        serde_json::json!({}),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_team(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<TeamMemberDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, String, String, Vec<u8>, String)>(
        "SELECT id, name, email, role_id, status FROM users WHERE organization_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(TeamMemberDto {
                    user_id: Uuid::from_slice(&r.0).ok()?,
                    name: r.1,
                    email: r.2,
                    role_id: Uuid::from_slice(&r.3).ok()?,
                    status: r.4,
                })
            })
            .collect(),
    ))
}

async fn update_member_status(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(user_id): Path<Uuid>,
    Json(req): Json<UpdateMemberStatusRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.status != "active" && req.status != "inactive" {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    if req.status == "inactive" {
        // Last-active-owner safeguard (transactional lock)
        let active_owners: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM users u JOIN roles r ON r.organization_id = u.organization_id AND r.id = u.role_id WHERE u.organization_id = ? AND u.status = 'active' AND r.is_protected = TRUE AND u.id <> ? FOR UPDATE"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(user_id.as_bytes().as_slice())
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

        let target_is_protected: bool = sqlx::query_scalar(
            "SELECT r.is_protected FROM users u JOIN roles r ON r.organization_id = u.organization_id AND r.id = u.role_id WHERE u.organization_id = ? AND u.id = ?"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(user_id.as_bytes().as_slice())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?
        .unwrap_or(false);

        if target_is_protected && active_owners == 0 {
            return Err(ApiError::forbidden());
        }
    }

    sqlx::query("UPDATE users SET status = ? WHERE organization_id = ? AND id = ?")
        .bind(&req.status)
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(user_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

    if req.status == "inactive" {
        sqlx::query(
            "UPDATE auth_sessions SET revoked_at = CURRENT_TIMESTAMP(6), revoked_reason = 'account_deactivated' WHERE organization_id = ? AND user_id = ? AND revoked_at IS NULL"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(user_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
    }

    record_team_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "team.member.status_updated",
        "user",
        user_id,
        serde_json::json!({ "status": req.status }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn get_self_profile(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<TechnicianSelfProfileDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let row = sqlx::query_as::<_, (String, String, String)>(
        "SELECT name, email, status FROM users WHERE organization_id = ? AND id = ?",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::unauthorized)?;

    Ok(Json(TechnicianSelfProfileDto {
        user_id: claims.sub,
        organization_id: claims.organization_id,
        name: row.0,
        email: row.1,
        status: row.2,
    }))
}

#[cfg(test)]
mod http_integration_tests {
    use super::*;
    use fixr_domain::auth::AuthCrypto;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn send_http(
        addr: std::net::SocketAddr,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&str>,
    ) -> (u16, String) {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let payload = body.unwrap_or("");
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            payload.len()
        );
        if let Some(t) = token {
            req.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(payload);
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).await.unwrap();
        let status = buf
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0);
        let body_part = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, body_part)
    }

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0005"]
    async fn team_roles_invitations_integration() {
        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
        assert!(db_url.contains("127.0.0.1:3306/fixr_test"));
        let pool = sqlx::MySqlPool::connect(&db_url).await.unwrap();
        let crypto =
            AuthCrypto::new(b"0123456789abcdef0123456789abcdef", "fixr", "fixr-api").unwrap();
        let state = SecurityState {
            pool: pool.clone(),
            crypto: crypto.clone(),
            rate_limiter: crate::security::AuthRateLimiter::default(),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = router(state);
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let org_id = Uuid::new_v4();
        let owner_id = Uuid::new_v4();
        let staff_id = Uuid::new_v4();
        let owner_role_id = Uuid::new_v4();
        let staff_role_id = Uuid::new_v4();
        let owner_sess = Uuid::new_v4();
        let staff_sess = Uuid::new_v4();

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Team Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions, is_protected, version) VALUES (?, ?, 'owner', '[]', TRUE, 1)")
            .bind(owner_role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions, is_protected, version) VALUES (?, ?, 'tech', '[]', FALSE, 1)")
            .bind(staff_role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Owner', ?, 'hash', 'active')")
            .bind(owner_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(owner_role_id.as_bytes().as_slice())
            .bind(format!("owner-{}@example.com", &owner_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Tech', ?, 'hash', 'active')")
            .bind(staff_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(staff_role_id.as_bytes().as_slice())
            .bind(format!("tech-{}@example.com", &staff_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
            .bind(owner_sess.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(owner_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
            .bind(staff_sess.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(staff_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let owner_token = crypto
            .issue_pair(owner_id, org_id, "owner".to_string(), vec![], owner_sess)
            .unwrap()
            .access_token;

        // 1. Protected role deletion denied (403)
        let (st_del, _) = send_http(
            addr,
            "DELETE",
            &format!("/api/v1/roles/{owner_role_id}"),
            Some(&owner_token),
            None,
        )
        .await;
        assert_eq!(st_del, 403);

        // 2. Create custom role (201)
        let (st_cr, _) = send_http(
            addr,
            "POST",
            "/api/v1/roles",
            Some(&owner_token),
            Some(r#"{"name":"dispatcher"}"#),
        )
        .await;
        assert_eq!(st_cr, 201);

        // 3. Issue & revoke invitation
        let inv_body = format!(
            r#"{{"email":"new-{}@example.com","role_id":"{staff_role_id}"}}"#,
            &org_id.to_string()[..6]
        );
        let (st_inv, inv_resp) = send_http(
            addr,
            "POST",
            "/api/v1/invitations",
            Some(&owner_token),
            Some(&inv_body),
        )
        .await;
        assert_eq!(st_inv, 201);
        let inv_json: serde_json::Value = serde_json::from_str(&inv_resp).unwrap();
        let inv_id = inv_json["invitation"]["id"].as_str().unwrap();
        let (st_rev, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/invitations/{inv_id}/revoke"),
            Some(&owner_token),
            None,
        )
        .await;
        assert_eq!(st_rev, 204);

        // 4. Last-active-owner deactivation denied (403)
        let (st_last, _) = send_http(
            addr,
            "PATCH",
            &format!("/api/v1/team/{owner_id}/status"),
            Some(&owner_token),
            Some(r#"{"status":"inactive"}"#),
        )
        .await;
        assert_eq!(st_last, 403);

        // 5. Staff deactivation revokes auth_sessions atomically (204)
        let (st_deact, _) = send_http(
            addr,
            "PATCH",
            &format!("/api/v1/team/{staff_id}/status"),
            Some(&owner_token),
            Some(r#"{"status":"inactive"}"#),
        )
        .await;
        assert_eq!(st_deact, 204);
        let active_staff_sessions: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_sessions WHERE organization_id = ? AND user_id = ? AND revoked_at IS NULL")
            .bind(org_id.as_bytes().as_slice())
            .bind(staff_id.as_bytes().as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(active_staff_sessions, 0);

        // 6. Technician self-service projection
        let (st_me, me_body) =
            send_http(addr, "GET", "/api/v1/team/me", Some(&owner_token), None).await;
        assert_eq!(st_me, 200);
        assert!(me_body.contains("Owner"));
    }
}
