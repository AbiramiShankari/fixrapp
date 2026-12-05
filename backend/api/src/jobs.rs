use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, patch, post},
};
use serde::{Deserialize, Serialize};
use sqlx::{MySql, Transaction};
use uuid::Uuid;

use crate::{
    error::ApiError,
    security::{SecurityState, authenticate},
};

#[derive(Debug, Serialize)]
pub struct JobDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub customer_id: Uuid,
    pub assigned_technician_id: Option<Uuid>,
    pub status: String,
    pub currency: String,
    pub total_amount: String,
    pub version: u64,
}

#[derive(Debug, Deserialize)]
pub struct CreateBookingRequest {
    pub operating_unit_id: Uuid,
    pub customer_id: Uuid,
    pub customer_address_id: Uuid,
    pub service_id: Uuid,
    pub scheduled_start_utc: String,
    pub scheduled_end_utc: String,
}

#[derive(Debug, Deserialize)]
pub struct AssignJobRequest {
    pub technician_user_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct RescheduleJobRequest {
    pub scheduled_start_utc: String,
    pub scheduled_end_utc: String,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CancelJobRequest {
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TransitionJobRequest {
    pub to_status: String,
}

pub fn can_customer_cancel(status: &str) -> bool {
    matches!(
        status,
        "Requested" | "Quoted" | "Confirmed" | "Assigned" | "Rescheduled" | "On hold"
    )
}

pub fn is_valid_technician_transition(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("Assigned", "On the way")
            | ("On the way", "Arrived")
            | ("Arrived", "In progress")
            | ("In progress", "Completed")
            | ("In progress", "On hold")
            | ("On hold", "In progress")
    )
}

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route("/api/v1/bookings", post(create_booking))
        .route("/api/v1/jobs", get(list_jobs))
        .route("/api/v1/jobs/{id}/confirm", post(confirm_job))
        .route("/api/v1/jobs/{id}/assign", post(assign_job))
        .route("/api/v1/jobs/{id}/reschedule", patch(reschedule_job))
        .route("/api/v1/jobs/{id}/cancel", post(cancel_job))
        .route("/api/v1/technician/jobs", get(list_technician_jobs))
        .route(
            "/api/v1/technician/jobs/{id}/transition",
            post(transition_job),
        )
        .with_state(state)
}

async fn write_job_audit_and_outbox(
    tx: &mut Transaction<'_, MySql>,
    organization_id: Uuid,
    operating_unit_id: Uuid,
    actor_user_id: Uuid,
    event_type: &str,
    job_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO audit_events (organization_id, actor_user_id, event_type, target_type, target_id, metadata) VALUES (?, ?, ?, 'dispatch_job', ?, ?)"
    )
    .bind(organization_id.as_bytes().as_slice())
    .bind(actor_user_id.as_bytes().as_slice())
    .bind(event_type)
    .bind(job_id.as_bytes().as_slice())
    .bind(payload.to_string())
    .execute(&mut **tx)
    .await?;

    let outbox_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, payload) VALUES (?, ?, ?, ?, 'dispatch_job', ?, ?)"
    )
    .bind(outbox_id.as_bytes().as_slice())
    .bind(organization_id.as_bytes().as_slice())
    .bind(operating_unit_id.as_bytes().as_slice())
    .bind(event_type)
    .bind(job_id.as_bytes().as_slice())
    .bind(payload.to_string())
    .execute(&mut **tx)
    .await?;

    Ok(())
}

async fn create_booking(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateBookingRequest>,
) -> Result<(StatusCode, Json<JobDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let svc = sqlx::query_as::<_, (String, String, String, String, String)>(
        "SELECT code, name, CAST(base_price AS CHAR), currency, tax_pricing_mode FROM catalogue_services WHERE organization_id = ? AND operating_unit_id = ? AND id = ? AND status = 'active' AND published = TRUE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.service_id.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    let job_id = Uuid::new_v4();
    let snap_id = Uuid::new_v4();
    let hist_id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO dispatch_jobs (id, organization_id, operating_unit_id, customer_id, customer_address_id, status, scheduled_start_utc, scheduled_end_utc, currency, subtotal_amount, tax_amount, total_amount) VALUES (?, ?, ?, ?, ?, 'Requested', ?, ?, ?, ?, 0.00, ?)"
    )
    .bind(job_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.customer_id.as_bytes().as_slice())
    .bind(req.customer_address_id.as_bytes().as_slice())
    .bind(&req.scheduled_start_utc)
    .bind(&req.scheduled_end_utc)
    .bind(&svc.3)
    .bind(&svc.2)
    .bind(&svc.2)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    sqlx::query(
        "INSERT INTO job_service_snapshots (id, organization_id, operating_unit_id, job_id, service_id, service_code, service_name, unit_price, quantity, currency, tax_pricing_mode) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?)"
    )
    .bind(snap_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(req.service_id.as_bytes().as_slice())
    .bind(&svc.0)
    .bind(&svc.1)
    .bind(&svc.2)
    .bind(&svc.3)
    .bind(&svc.4)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO dispatch_job_status_history (id, organization_id, operating_unit_id, job_id, from_status, to_status, actor_user_id) VALUES (?, ?, ?, ?, NULL, 'Requested', ?)"
    )
    .bind(hist_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    write_job_audit_and_outbox(
        &mut tx,
        claims.organization_id,
        req.operating_unit_id,
        claims.sub,
        "job.created",
        job_id,
        serde_json::json!({ "status": "Requested" }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(JobDto {
            id: job_id,
            organization_id: claims.organization_id,
            operating_unit_id: req.operating_unit_id,
            customer_id: req.customer_id,
            assigned_technician_id: None,
            status: "Requested".to_string(),
            currency: svc.3,
            total_amount: svc.2,
            version: 1,
        }),
    ))
}

async fn list_jobs(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<JobDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Option<Vec<u8>>, String, String, String, u64)>(
        "SELECT id, organization_id, operating_unit_id, customer_id, assigned_technician_id, status, currency, CAST(total_amount AS CHAR), version FROM dispatch_jobs WHERE organization_id = ? ORDER BY created_at DESC LIMIT 100"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(JobDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    customer_id: Uuid::from_slice(&r.3).ok()?,
                    assigned_technician_id: r.4.and_then(|b| Uuid::from_slice(&b).ok()),
                    status: r.5,
                    currency: r.6,
                    total_amount: r.7,
                    version: r.8,
                })
            })
            .collect(),
    ))
}

async fn confirm_job(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(job_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let row = sqlx::query_as::<_, (Vec<u8>, String)>(
        "SELECT operating_unit_id, status FROM dispatch_jobs WHERE organization_id = ? AND id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    let ou_id = Uuid::from_slice(&row.0).map_err(|_| ApiError::internal())?;
    if row.1 != "Requested" && row.1 != "Quoted" {
        return Err(ApiError::conflict());
    }

    sqlx::query("UPDATE dispatch_jobs SET status = 'Confirmed', version = version + 1 WHERE organization_id = ? AND id = ?")
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(job_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

    write_job_audit_and_outbox(
        &mut tx,
        claims.organization_id,
        ou_id,
        claims.sub,
        "job.confirmed",
        job_id,
        serde_json::json!({ "status": "Confirmed" }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn assign_job(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(job_id): Path<Uuid>,
    Json(req): Json<AssignJobRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let job = sqlx::query_as::<_, (Vec<u8>, String, String, String)>(
        "SELECT operating_unit_id, status, DATE_FORMAT(scheduled_start_utc, '%Y-%m-%d %H:%i:%s'), DATE_FORMAT(scheduled_end_utc, '%Y-%m-%d %H:%i:%s') FROM dispatch_jobs WHERE organization_id = ? AND id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    let ou_id = Uuid::from_slice(&job.0).map_err(|_| ApiError::internal())?;

    // Hard-reject overlapping technician appointments with 409 Conflict
    let overlap_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM dispatch_jobs WHERE organization_id = ? AND operating_unit_id = ? AND assigned_technician_id = ? AND id <> ? AND status NOT IN ('Completed', 'Cancelled') AND scheduled_start_utc < ? AND scheduled_end_utc > ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .bind(req.technician_user_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(&job.3)
    .bind(&job.2)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    if overlap_count > 0 {
        return Err(ApiError::conflict());
    }

    sqlx::query(
        "UPDATE dispatch_jobs SET assigned_technician_id = ?, status = 'Assigned', version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(req.technician_user_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let assign_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO job_assignments (id, organization_id, operating_unit_id, job_id, technician_user_id, assigned_by_user_id) VALUES (?, ?, ?, ?, ?, ?)"
    )
    .bind(assign_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(req.technician_user_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    write_job_audit_and_outbox(
        &mut tx,
        claims.organization_id,
        ou_id,
        claims.sub,
        "job.assigned",
        job_id,
        serde_json::json!({ "technician_user_id": req.technician_user_id }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reschedule_job(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(job_id): Path<Uuid>,
    Json(req): Json<RescheduleJobRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let job = sqlx::query_as::<_, (Vec<u8>, String, String, String)>(
        "SELECT operating_unit_id, status, DATE_FORMAT(scheduled_start_utc, '%Y-%m-%d %H:%i:%s'), DATE_FORMAT(scheduled_end_utc, '%Y-%m-%d %H:%i:%s') FROM dispatch_jobs WHERE organization_id = ? AND id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    let ou_id = Uuid::from_slice(&job.0).map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE dispatch_jobs SET scheduled_start_utc = ?, scheduled_end_utc = ?, status = 'Rescheduled', version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(&req.scheduled_start_utc)
    .bind(&req.scheduled_end_utc)
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    let hist_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dispatch_job_status_history (id, organization_id, operating_unit_id, job_id, from_status, to_status, actor_user_id, reason, previous_start_utc, previous_end_utc) VALUES (?, ?, ?, ?, ?, 'Rescheduled', ?, ?, ?, ?)"
    )
    .bind(hist_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(&job.1)
    .bind(claims.sub.as_bytes().as_slice())
    .bind(&req.reason)
    .bind(&job.2)
    .bind(&job.3)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    write_job_audit_and_outbox(
        &mut tx,
        claims.organization_id,
        ou_id,
        claims.sub,
        "job.rescheduled",
        job_id,
        serde_json::json!({ "previous_start_utc": job.2, "previous_end_utc": job.3 }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn cancel_job(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(job_id): Path<Uuid>,
    Json(req): Json<CancelJobRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let job = sqlx::query_as::<_, (Vec<u8>, String)>(
        "SELECT operating_unit_id, status FROM dispatch_jobs WHERE organization_id = ? AND id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    let ou_id = Uuid::from_slice(&job.0).map_err(|_| ApiError::internal())?;
    if !can_customer_cancel(&job.1) {
        return Err(ApiError::conflict());
    }

    sqlx::query("UPDATE dispatch_jobs SET status = 'Cancelled', version = version + 1 WHERE organization_id = ? AND id = ?")
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(job_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

    let hist_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO dispatch_job_status_history (id, organization_id, operating_unit_id, job_id, from_status, to_status, actor_user_id, reason) VALUES (?, ?, ?, ?, ?, 'Cancelled', ?, ?)"
    )
    .bind(hist_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(&job.1)
    .bind(claims.sub.as_bytes().as_slice())
    .bind(&req.reason)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    write_job_audit_and_outbox(
        &mut tx,
        claims.organization_id,
        ou_id,
        claims.sub,
        "job.cancelled",
        job_id,
        serde_json::json!({ "from_status": job.1 }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_technician_jobs(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<JobDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Option<Vec<u8>>, String, String, String, u64)>(
        "SELECT id, organization_id, operating_unit_id, customer_id, assigned_technician_id, status, currency, CAST(total_amount AS CHAR), version FROM dispatch_jobs WHERE organization_id = ? AND assigned_technician_id = ? ORDER BY scheduled_start_utc ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(JobDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    customer_id: Uuid::from_slice(&r.3).ok()?,
                    assigned_technician_id: r.4.and_then(|b| Uuid::from_slice(&b).ok()),
                    status: r.5,
                    currency: r.6,
                    total_amount: r.7,
                    version: r.8,
                })
            })
            .collect(),
    ))
}

async fn transition_job(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(job_id): Path<Uuid>,
    Json(req): Json<TransitionJobRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let job = sqlx::query_as::<_, (Vec<u8>, String)>(
        "SELECT operating_unit_id, status FROM dispatch_jobs WHERE organization_id = ? AND id = ? AND assigned_technician_id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(job_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::forbidden)?;

    let ou_id = Uuid::from_slice(&job.0).map_err(|_| ApiError::internal())?;
    if !is_valid_technician_transition(&job.1, &req.to_status) {
        return Err(ApiError::conflict());
    }

    sqlx::query("UPDATE dispatch_jobs SET status = ?, version = version + 1 WHERE organization_id = ? AND id = ?")
        .bind(&req.to_status)
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(job_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

    write_job_audit_and_outbox(
        &mut tx,
        claims.organization_id,
        ou_id,
        claims.sub,
        "job.status_changed",
        job_id,
        serde_json::json!({ "from_status": job.1, "to_status": req.to_status }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_transitions_and_cancellation_rules() {
        assert!(can_customer_cancel("Requested"));
        assert!(can_customer_cancel("Assigned"));
        assert!(!can_customer_cancel("In progress"));
        assert!(!can_customer_cancel("Completed"));
        assert!(is_valid_technician_transition("Assigned", "On the way"));
        assert!(is_valid_technician_transition("In progress", "Completed"));
        assert!(!is_valid_technician_transition("Assigned", "Completed"));
    }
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
    #[ignore = "requires the verified fixr_test database with migration 0008"]
    async fn jobs_booking_dispatch_integration() {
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
        let ou_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let sess_id = Uuid::new_v4();
        let cust_id = Uuid::new_v4();
        let addr_id = Uuid::new_v4();
        let cat_id = Uuid::new_v4();
        let svc_id = Uuid::new_v4();

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Job Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Tech User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("job-{}@example.com", &user_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
            .bind(sess_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(user_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Job Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, 'Bob', 'active')")
            .bind(cust_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customer_addresses (id, organization_id, operating_unit_id, customer_id, label, address_line1, locality, administrative_area, postal_code, country_code, is_default, status) VALUES (?, ?, ?, ?, 'Home', '1 Main', 'BLR', 'KA', '560001', 'IN', TRUE, 'active')")
            .bind(addr_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO service_categories (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, 'AC', 'active')")
            .bind(cat_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO catalogue_services (id, organization_id, operating_unit_id, category_id, code, name, base_price, currency, tax_pricing_mode, status, published) VALUES (?, ?, ?, ?, 'AC-01', 'AC Service', 599.00, 'INR', 'inclusive', 'active', TRUE)")
            .bind(svc_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cat_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], sess_id)
            .unwrap()
            .access_token;

        // 1. Create booking 1 -> 201 + snapshot + outbox
        let b1 = format!(
            r#"{{"operating_unit_id":"{ou_id}","customer_id":"{cust_id}","customer_address_id":"{addr_id}","service_id":"{svc_id}","scheduled_start_utc":"2026-12-06 10:00:00","scheduled_end_utc":"2026-12-06 11:00:00"}}"#
        );
        let (st1, r1) = send_http(addr, "POST", "/api/v1/bookings", Some(&token), Some(&b1)).await;
        assert_eq!(st1, 201);
        let job1_id = serde_json::from_str::<serde_json::Value>(&r1).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        // 2. Create overlapping booking 2 -> 201
        let (st2, r2) = send_http(addr, "POST", "/api/v1/bookings", Some(&token), Some(&b1)).await;
        assert_eq!(st2, 201);
        let job2_id = serde_json::from_str::<serde_json::Value>(&r2).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        // 3. Assign job 1 -> 204; assign overlapping job 2 to same tech -> 409 Conflict
        let assign_body = format!(r#"{{"technician_user_id":"{user_id}"}}"#);
        let (sa1, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/jobs/{job1_id}/assign"),
            Some(&token),
            Some(&assign_body),
        )
        .await;
        assert_eq!(sa1, 204);
        let (sa2, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/jobs/{job2_id}/assign"),
            Some(&token),
            Some(&assign_body),
        )
        .await;
        assert_eq!(sa2, 409);

        // 4. Technician transitions job 1 to In progress -> cancel rejected (409)
        for next in ["On the way", "Arrived", "In progress"] {
            let (st_t, _) = send_http(
                addr,
                "POST",
                &format!("/api/v1/technician/jobs/{job1_id}/transition"),
                Some(&token),
                Some(&format!(r#"{{"to_status":"{next}"}}"#)),
            )
            .await;
            assert_eq!(st_t, 204);
        }
        let (st_can, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/jobs/{job1_id}/cancel"),
            Some(&token),
            Some("{}"),
        )
        .await;
        assert_eq!(st_can, 409);
    }
}

#[cfg(test)]
mod concurrent_tests {
    use super::*;
    use fixr_domain::auth::AuthCrypto;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn send_http(
        addr: std::net::SocketAddr,
        method: &str,
        path: &str,
        token: &str,
        body: &str,
    ) -> u16 {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAuthorization: Bearer {token}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).await.unwrap();
        buf.lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(0)
    }

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0008"]
    async fn concurrent_assignment_double_booking_rejected() {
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
        let ou_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let sess_id = Uuid::new_v4();
        let cust_id = Uuid::new_v4();
        let addr_id = Uuid::new_v4();
        let job1_id = Uuid::new_v4();
        let job2_id = Uuid::new_v4();

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Conc Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Conc Tech', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("conc-{}@example.com", &user_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
            .bind(sess_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(user_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Conc Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, 'Conc Cust', 'active')")
            .bind(cust_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customer_addresses (id, organization_id, operating_unit_id, customer_id, label, address_line1, locality, administrative_area, postal_code, country_code, is_default, status) VALUES (?, ?, ?, ?, 'Home', '1 Main', 'BLR', 'KA', '560001', 'IN', TRUE, 'active')")
            .bind(addr_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        for jid in [job1_id, job2_id] {
            sqlx::query("INSERT INTO dispatch_jobs (id, organization_id, operating_unit_id, customer_id, customer_address_id, status, scheduled_start_utc, scheduled_end_utc, currency, subtotal_amount, tax_amount, total_amount) VALUES (?, ?, ?, ?, ?, 'Confirmed', '2026-12-07 10:00:00', '2026-12-07 11:00:00', 'INR', 500.00, 0.00, 500.00)")
                .bind(jid.as_bytes().as_slice())
                .bind(org_id.as_bytes().as_slice())
                .bind(ou_id.as_bytes().as_slice())
                .bind(cust_id.as_bytes().as_slice())
                .bind(addr_id.as_bytes().as_slice())
                .execute(&pool)
                .await
                .unwrap();
        }

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], sess_id)
            .unwrap()
            .access_token;
        let body = format!(r#"{{"technician_user_id":"{user_id}"}}"#);
        let p1 = format!("/api/v1/jobs/{job1_id}/assign");
        let p2 = format!("/api/v1/jobs/{job2_id}/assign");
        let (s1, s2) = tokio::join!(
            send_http(addr, "POST", &p1, &token, &body),
            send_http(addr, "POST", &p2, &token, &body)
        );
        assert!(
            (s1 == 204 && s2 == 409) || (s1 == 409 && s2 == 204),
            "expected one 204 and one 409, got ({s1}, {s2})"
        );
    }
}
