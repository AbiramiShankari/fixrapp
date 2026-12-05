use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    authorization::require_permission,
    error::ApiError,
    security::{SecurityState, authenticate},
};

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route("/api/v1/payments", get(list_payments).post(create_payment))
        .route("/api/v1/payments/{id}/capture", post(capture_payment))
        .route("/api/v1/payments/{id}/refunds", post(create_refund))
        .route("/api/v1/payments/{id}/ledger", get(list_payment_ledger))
        .route("/api/v1/settlements", get(list_settlements))
        .with_state(state)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoicePaymentStatus {
    Unpaid,
    PartiallyPaid,
    Paid,
    PartiallyRefunded,
    Refunded,
}

impl InvoicePaymentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpaid => "unpaid",
            Self::PartiallyPaid => "partially_paid",
            Self::Paid => "paid",
            Self::PartiallyRefunded => "partially_refunded",
            Self::Refunded => "refunded",
        }
    }
}

/// Midpoint-away-from-zero rounding from 4-decimal-place minor units (1/10000) to 2-decimal-place cents (1/100).
pub fn round_half_away_from_zero_4_to_2(value_10000ths: i64) -> i64 {
    let sign = if value_10000ths < 0 { -1 } else { 1 };
    let abs = value_10000ths.abs();
    let rounded = (abs + 50) / 100;
    sign * rounded
}

pub fn derive_invoice_payment_status(
    invoice_total_cents: i64,
    captured_cents: i64,
    refunded_cents: i64,
) -> InvoicePaymentStatus {
    if captured_cents <= 0 {
        return InvoicePaymentStatus::Unpaid;
    }
    if refunded_cents >= captured_cents {
        return InvoicePaymentStatus::Refunded;
    }
    if refunded_cents > 0 {
        return InvoicePaymentStatus::PartiallyRefunded;
    }
    if captured_cents >= invoice_total_cents {
        InvoicePaymentStatus::Paid
    } else {
        InvoicePaymentStatus::PartiallyPaid
    }
}

fn parse_cents(s: &str) -> Result<i64, ApiError> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return Err(ApiError::invalid());
    }
    let mut parts = trimmed.split('.');
    let whole: i64 = parts
        .next()
        .ok_or_else(ApiError::invalid)?
        .parse()
        .map_err(|_| ApiError::invalid())?;
    let frac_str = parts.next().unwrap_or("00");
    if parts.next().is_some() || frac_str.len() > 2 {
        return Err(ApiError::invalid());
    }
    let frac: i64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<i64>().map_err(|_| ApiError::invalid())? * 10,
        2 => frac_str.parse::<i64>().map_err(|_| ApiError::invalid())?,
        _ => return Err(ApiError::invalid()),
    };
    whole
        .checked_mul(100)
        .and_then(|w| w.checked_add(frac))
        .ok_or_else(ApiError::invalid)
}

fn format_cents(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn idempotency_key(headers: &HeaderMap) -> Result<String, ApiError> {
    let raw = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .ok_or_else(ApiError::invalid)?;
    Ok(raw.to_string())
}

fn request_hash<T: Serialize>(val: &T) -> Result<String, ApiError> {
    let bytes = serde_json::to_vec(val).map_err(|_| ApiError::internal())?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaymentDto {
    pub id: Uuid,
    pub operating_unit_id: Uuid,
    pub customer_id: Uuid,
    pub invoice_id: Uuid,
    pub currency: String,
    pub amount: String,
    pub captured_amount: String,
    pub refunded_amount: String,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreatePaymentRequest {
    pub invoice_id: Uuid,
    pub amount: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CapturePaymentRequest {
    pub provider_reference: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateRefundRequest {
    pub invoice_id: Uuid,
    pub amount: String,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RefundDto {
    pub id: Uuid,
    pub payment_id: Uuid,
    pub invoice_id: Uuid,
    pub currency: String,
    pub amount: String,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct LedgerEntryDto {
    pub id: Uuid,
    pub entry_type: String,
    pub currency: String,
    pub amount_signed: String,
    pub idempotency_key: String,
}

#[derive(Debug, Serialize)]
pub struct SettlementDto {
    pub id: Uuid,
    pub operating_unit_id: Uuid,
    pub provider: String,
    pub provider_settlement_id: String,
    pub currency: String,
    pub net_amount: String,
    pub status: String,
}

async fn list_payments(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PaymentDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = if claims.role == "customer" {
        sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, String, String)>(
            "SELECT p.id, p.operating_unit_id, p.customer_id, pa.invoice_id, p.currency, CAST(p.amount AS CHAR), CAST(p.captured_amount AS CHAR), CAST(p.refunded_amount AS CHAR), p.status \
             FROM payments p \
             INNER JOIN payment_allocations pa ON pa.payment_id = p.id \
             INNER JOIN customers c ON c.id = p.customer_id AND c.organization_id = p.organization_id \
             WHERE p.organization_id = ? AND c.user_id = ? ORDER BY p.created_at DESC LIMIT 100"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_all(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    } else {
        require_permission(&claims, "payments:read")?;
        sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, String, String)>(
            "SELECT p.id, p.operating_unit_id, p.customer_id, pa.invoice_id, p.currency, CAST(p.amount AS CHAR), CAST(p.captured_amount AS CHAR), CAST(p.refunded_amount AS CHAR), p.status \
             FROM payments p \
             INNER JOIN payment_allocations pa ON pa.payment_id = p.id \
             WHERE p.organization_id = ? ORDER BY p.created_at DESC LIMIT 100"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .fetch_all(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    };

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(PaymentDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.1).ok()?,
                    customer_id: Uuid::from_slice(&r.2).ok()?,
                    invoice_id: Uuid::from_slice(&r.3).ok()?,
                    currency: r.4,
                    amount: r.5,
                    captured_amount: r.6,
                    refunded_amount: r.7,
                    status: r.8,
                })
            })
            .collect(),
    ))
}

async fn create_payment(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreatePaymentRequest>,
) -> Result<(StatusCode, Json<PaymentDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if claims.role != "customer" {
        require_permission(&claims, "payments:create")?;
    }
    let idem_key = idempotency_key(&headers)?;
    let req_hash = request_hash(&req)?;
    let amount_cents = parse_cents(&req.amount)?;
    if amount_cents <= 0 {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    if let Some((stored_hash, stored_status, stored_body)) = sqlx::query_as::<_, (String, i16, String)>(
        "SELECT request_hash, response_status, CAST(response_body AS CHAR) FROM payment_idempotency_keys WHERE organization_id = ? AND scope = 'create_payment' AND idempotency_key = ? LIMIT 1"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&idem_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    {
        if stored_hash != req_hash {
            return Err(ApiError::conflict());
        }
        let dto: PaymentDto = serde_json::from_str(&stored_body).map_err(|_| ApiError::internal())?;
        let status = StatusCode::from_u16(stored_status as u16).unwrap_or(StatusCode::CREATED);
        return Ok((status, Json(dto)));
    }

    let inv_row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String)>(
        "SELECT operating_unit_id, customer_id, status, currency, CAST(total_amount AS CHAR) \
         FROM billing_invoices WHERE organization_id = ? AND id = ? LIMIT 1 FOR UPDATE",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let Some((ou_bytes, cust_bytes, inv_status, currency, total_str)) = inv_row else {
        return Err(ApiError::forbidden());
    };
    if inv_status != "issued" {
        return Err(ApiError::conflict());
    }

    if claims.role == "customer" {
        let owns: Option<Vec<u8>> = sqlx::query_scalar(
            "SELECT id FROM customers WHERE organization_id = ? AND id = ? AND user_id = ? LIMIT 1",
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(&cust_bytes)
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
        if owns.is_none() {
            return Err(ApiError::forbidden());
        }
    }

    let allocated_str: String = sqlx::query_scalar(
        "SELECT CAST(COALESCE(SUM(pa.allocated_amount), 0.00) AS CHAR) \
         FROM payment_allocations pa \
         INNER JOIN payments p ON p.id = pa.payment_id \
         WHERE pa.organization_id = ? AND pa.invoice_id = ? AND p.status IN ('pending', 'authorized', 'captured', 'partially_refunded')"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let total_cents = parse_cents(&total_str)?;
    let already_allocated = parse_cents(&allocated_str)?;
    if already_allocated + amount_cents > total_cents {
        return Err(ApiError::conflict());
    }

    let payment_id = Uuid::new_v4();
    let alloc_id = Uuid::new_v4();
    let ple_id = Uuid::new_v4();
    let amount_fmt = format_cents(amount_cents);

    sqlx::query(
        "INSERT INTO payments (id, organization_id, operating_unit_id, customer_id, currency, amount, status, created_by_user_id) VALUES (?, ?, ?, ?, ?, ?, 'pending', ?)"
    )
    .bind(payment_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&ou_bytes)
    .bind(&cust_bytes)
    .bind(&currency)
    .bind(&amount_fmt)
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO payment_allocations (id, organization_id, operating_unit_id, payment_id, invoice_id, allocated_amount) VALUES (?, ?, ?, ?, ?, ?)"
    )
    .bind(alloc_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&ou_bytes)
    .bind(payment_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .bind(&amount_fmt)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO payment_lifecycle_events (id, organization_id, payment_id, from_status, to_status, actor_user_id) VALUES (?, ?, ?, NULL, 'pending', ?)"
    )
    .bind(ple_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let dto = PaymentDto {
        id: payment_id,
        operating_unit_id: Uuid::from_slice(&ou_bytes).map_err(|_| ApiError::internal())?,
        customer_id: Uuid::from_slice(&cust_bytes).map_err(|_| ApiError::internal())?,
        invoice_id: req.invoice_id,
        currency,
        amount: amount_fmt,
        captured_amount: "0.00".to_string(),
        refunded_amount: "0.00".to_string(),
        status: "pending".to_string(),
    };

    sqlx::query(
        "INSERT INTO payment_idempotency_keys (id, organization_id, scope, idempotency_key, request_hash, response_status, response_body) VALUES (?, ?, 'create_payment', ?, ?, 201, ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&idem_key)
    .bind(&req_hash)
    .bind(serde_json::to_string(&dto).map_err(|_| ApiError::internal())?)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok((StatusCode::CREATED, Json(dto)))
}

async fn capture_payment(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(payment_id): Path<Uuid>,
    Json(req): Json<CapturePaymentRequest>,
) -> Result<Json<PaymentDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    require_permission(&claims, "payments:capture")?;
    let idem_key = idempotency_key(&headers)?;
    let req_hash = request_hash(&req)?;

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    if let Some((stored_hash, _, stored_body)) = sqlx::query_as::<_, (String, i16, String)>(
        "SELECT request_hash, response_status, CAST(response_body AS CHAR) FROM payment_idempotency_keys WHERE organization_id = ? AND scope = 'capture_payment' AND idempotency_key = ? LIMIT 1"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&idem_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    {
        if stored_hash != req_hash {
            return Err(ApiError::conflict());
        }
        let dto: PaymentDto = serde_json::from_str(&stored_body).map_err(|_| ApiError::internal())?;
        return Ok(Json(dto));
    }

    let p_row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String)>(
        "SELECT operating_unit_id, customer_id, currency, CAST(amount AS CHAR), status \
         FROM payments WHERE organization_id = ? AND id = ? LIMIT 1 FOR UPDATE",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let Some((ou_bytes, cust_bytes, currency, amount_str, p_status)) = p_row else {
        return Err(ApiError::forbidden());
    };
    if p_status != "pending" && p_status != "authorized" {
        return Err(ApiError::conflict());
    }

    let invoice_bytes: Vec<u8> = sqlx::query_scalar(
        "SELECT invoice_id FROM payment_allocations WHERE organization_id = ? AND payment_id = ? LIMIT 1"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let inv_total_str: String = sqlx::query_scalar(
        "SELECT CAST(total_amount AS CHAR) FROM billing_invoices WHERE organization_id = ? AND id = ? LIMIT 1 FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&invoice_bytes)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE payments SET status = 'captured', captured_amount = amount, provider_reference = ? WHERE organization_id = ? AND id = ?"
    )
    .bind(&req.provider_reference)
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO payment_lifecycle_events (id, organization_id, payment_id, from_status, to_status, actor_user_id) VALUES (?, ?, ?, ?, 'captured', ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .bind(&p_status)
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO payment_ledger_entries (id, organization_id, operating_unit_id, invoice_id, payment_id, entry_type, currency, amount_signed, provider_reference, idempotency_key) VALUES (?, ?, ?, ?, ?, 'capture', ?, ?, ?, ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&ou_bytes)
    .bind(&invoice_bytes)
    .bind(payment_id.as_bytes().as_slice())
    .bind(&currency)
    .bind(&amount_str)
    .bind(&req.provider_reference)
    .bind(format!("cap:{idem_key}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let (cap_str, ref_str): (String, String) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(CASE WHEN entry_type = 'capture' THEN amount_signed ELSE 0 END), 0.00) AS CHAR), \
                CAST(COALESCE(SUM(CASE WHEN entry_type = 'refund' THEN ABS(amount_signed) ELSE 0 END), 0.00) AS CHAR) \
         FROM payment_ledger_entries WHERE organization_id = ? AND invoice_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&invoice_bytes)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let derived = derive_invoice_payment_status(
        parse_cents(&inv_total_str)?,
        parse_cents(&cap_str)?,
        parse_cents(&ref_str)?,
    );
    sqlx::query(
        "UPDATE billing_invoices SET payment_status = ? WHERE organization_id = ? AND id = ?",
    )
    .bind(derived.as_str())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&invoice_bytes)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let dto = PaymentDto {
        id: payment_id,
        operating_unit_id: Uuid::from_slice(&ou_bytes).map_err(|_| ApiError::internal())?,
        customer_id: Uuid::from_slice(&cust_bytes).map_err(|_| ApiError::internal())?,
        invoice_id: Uuid::from_slice(&invoice_bytes).map_err(|_| ApiError::internal())?,
        currency,
        amount: amount_str.clone(),
        captured_amount: amount_str,
        refunded_amount: "0.00".to_string(),
        status: "captured".to_string(),
    };

    sqlx::query(
        "INSERT INTO payment_idempotency_keys (id, organization_id, scope, idempotency_key, request_hash, response_status, response_body) VALUES (?, ?, 'capture_payment', ?, ?, 200, ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&idem_key)
    .bind(&req_hash)
    .bind(serde_json::to_string(&dto).map_err(|_| ApiError::internal())?)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(Json(dto))
}

async fn create_refund(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(payment_id): Path<Uuid>,
    Json(req): Json<CreateRefundRequest>,
) -> Result<(StatusCode, Json<RefundDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    require_permission(&claims, "payments:refund")?;
    let idem_key = idempotency_key(&headers)?;
    let req_hash = request_hash(&req)?;
    let refund_cents = parse_cents(&req.amount)?;
    if refund_cents <= 0 || req.reason.trim().is_empty() {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    if let Some((stored_hash, stored_status, stored_body)) = sqlx::query_as::<_, (String, i16, String)>(
        "SELECT request_hash, response_status, CAST(response_body AS CHAR) FROM payment_idempotency_keys WHERE organization_id = ? AND scope = 'create_refund' AND idempotency_key = ? LIMIT 1"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&idem_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    {
        if stored_hash != req_hash {
            return Err(ApiError::conflict());
        }
        let dto: RefundDto = serde_json::from_str(&stored_body).map_err(|_| ApiError::internal())?;
        let status = StatusCode::from_u16(stored_status as u16).unwrap_or(StatusCode::CREATED);
        return Ok((status, Json(dto)));
    }

    let p_row = sqlx::query_as::<_, (Vec<u8>, String, String, String, String)>(
        "SELECT operating_unit_id, currency, CAST(captured_amount AS CHAR), CAST(refunded_amount AS CHAR), status \
         FROM payments WHERE organization_id = ? AND id = ? LIMIT 1 FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let Some((ou_bytes, currency, cap_str, ref_str, p_status)) = p_row else {
        return Err(ApiError::forbidden());
    };
    if p_status != "captured" && p_status != "partially_refunded" {
        return Err(ApiError::conflict());
    }

    let cap_cents = parse_cents(&cap_str)?;
    let already_ref_cents = parse_cents(&ref_str)?;
    if already_ref_cents + refund_cents > cap_cents {
        return Err(ApiError::conflict());
    }

    let inv_total_str: String = sqlx::query_scalar(
        "SELECT CAST(total_amount AS CHAR) FROM billing_invoices WHERE organization_id = ? AND id = ? LIMIT 1 FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let refund_id = Uuid::new_v4();
    let refund_fmt = format_cents(refund_cents);
    let new_ref_fmt = format_cents(already_ref_cents + refund_cents);
    let new_p_status = if already_ref_cents + refund_cents >= cap_cents {
        "refunded"
    } else {
        "partially_refunded"
    };

    sqlx::query(
        "INSERT INTO refunds (id, organization_id, operating_unit_id, payment_id, invoice_id, currency, amount, reason, status, requested_by_user_id) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'succeeded', ?)"
    )
    .bind(refund_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&ou_bytes)
    .bind(payment_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .bind(&currency)
    .bind(&refund_fmt)
    .bind(req.reason.trim())
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO refund_lifecycle_events (id, organization_id, refund_id, from_status, to_status, actor_user_id) VALUES (?, ?, ?, NULL, 'succeeded', ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(refund_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE payments SET refunded_amount = ?, status = ? WHERE organization_id = ? AND id = ?",
    )
    .bind(&new_ref_fmt)
    .bind(new_p_status)
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT INTO payment_ledger_entries (id, organization_id, operating_unit_id, invoice_id, payment_id, refund_id, entry_type, currency, amount_signed, idempotency_key) VALUES (?, ?, ?, ?, ?, ?, 'refund', ?, ?, ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&ou_bytes)
    .bind(req.invoice_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .bind(refund_id.as_bytes().as_slice())
    .bind(&currency)
    .bind(format!("-{refund_fmt}"))
    .bind(format!("ref:{idem_key}"))
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let (inv_cap_str, inv_ref_str): (String, String) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(CASE WHEN entry_type = 'capture' THEN amount_signed ELSE 0 END), 0.00) AS CHAR), \
                CAST(COALESCE(SUM(CASE WHEN entry_type = 'refund' THEN ABS(amount_signed) ELSE 0 END), 0.00) AS CHAR) \
         FROM payment_ledger_entries WHERE organization_id = ? AND invoice_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let derived = derive_invoice_payment_status(
        parse_cents(&inv_total_str)?,
        parse_cents(&inv_cap_str)?,
        parse_cents(&inv_ref_str)?,
    );
    sqlx::query(
        "UPDATE billing_invoices SET payment_status = ? WHERE organization_id = ? AND id = ?",
    )
    .bind(derived.as_str())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.invoice_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let dto = RefundDto {
        id: refund_id,
        payment_id,
        invoice_id: req.invoice_id,
        currency,
        amount: refund_fmt,
        status: "succeeded".to_string(),
    };

    sqlx::query(
        "INSERT INTO payment_idempotency_keys (id, organization_id, scope, idempotency_key, request_hash, response_status, response_body) VALUES (?, ?, 'create_refund', ?, ?, 201, ?)"
    )
    .bind(Uuid::new_v4().as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&idem_key)
    .bind(&req_hash)
    .bind(serde_json::to_string(&dto).map_err(|_| ApiError::internal())?)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok((StatusCode::CREATED, Json(dto)))
}

async fn list_payment_ledger(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(payment_id): Path<Uuid>,
) -> Result<Json<Vec<LedgerEntryDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    require_permission(&claims, "payments:history")?;
    let rows = sqlx::query_as::<_, (Vec<u8>, String, String, String, String)>(
        "SELECT id, entry_type, currency, CAST(amount_signed AS CHAR), idempotency_key \
         FROM payment_ledger_entries WHERE organization_id = ? AND payment_id = ? ORDER BY created_at ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(payment_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(LedgerEntryDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    entry_type: r.1,
                    currency: r.2,
                    amount_signed: r.3,
                    idempotency_key: r.4,
                })
            })
            .collect(),
    ))
}

async fn list_settlements(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SettlementDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    require_permission(&claims, "settlements:read")?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String, String, String)>(
        "SELECT id, operating_unit_id, provider, provider_settlement_id, currency, CAST(net_amount AS CHAR), status \
         FROM merchant_settlements WHERE organization_id = ? ORDER BY created_at DESC LIMIT 100"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(SettlementDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.1).ok()?,
                    provider: r.2,
                    provider_settlement_id: r.3,
                    currency: r.4,
                    net_amount: r.5,
                    status: r.6,
                })
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn midpoint_away_from_zero_and_status_derivation() {
        assert_eq!(round_half_away_from_zero_4_to_2(10050), 101);
        assert_eq!(round_half_away_from_zero_4_to_2(10049), 100);
        assert_eq!(round_half_away_from_zero_4_to_2(-10050), -101);
        assert_eq!(
            derive_invoice_payment_status(10000, 0, 0),
            InvoicePaymentStatus::Unpaid
        );
        assert_eq!(
            derive_invoice_payment_status(10000, 4000, 0),
            InvoicePaymentStatus::PartiallyPaid
        );
        assert_eq!(
            derive_invoice_payment_status(10000, 10000, 0),
            InvoicePaymentStatus::Paid
        );
        assert_eq!(
            derive_invoice_payment_status(10000, 10000, 3000),
            InvoicePaymentStatus::PartiallyRefunded
        );
        assert_eq!(
            derive_invoice_payment_status(10000, 10000, 10000),
            InvoicePaymentStatus::Refunded
        );
    }

    #[tokio::test]
    #[ignore = "requires fixr_test database with migration 0011"]
    async fn payment_foundation_integration() {
        use fixr_domain::auth::AuthCrypto;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        async fn send_http(
            addr: std::net::SocketAddr,
            method: &str,
            path: &str,
            token: &str,
            idem: Option<&str>,
            body: Option<&str>,
        ) -> (u16, String) {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            let payload = body.unwrap_or("");
            let idem_hdr = idem
                .map(|k| format!("Idempotency-Key: {k}\r\n"))
                .unwrap_or_default();
            let req = format!(
                "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{idem_hdr}Authorization: Bearer {token}\r\n\r\n{payload}",
                payload.len()
            );
            stream.write_all(req.as_bytes()).await.unwrap();
            let mut buf = String::new();
            stream.read_to_string(&mut buf).await.unwrap();
            let status = buf
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            let body_out = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
            (status, body_out)
        }

        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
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
        tokio::spawn(async move {
            let _ = axum::serve(listener, router(state)).await;
        });

        let org_id = Uuid::new_v4();
        let ou_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let staff_id = Uuid::new_v4();
        let tech_id = Uuid::new_v4();
        let cust_user = Uuid::new_v4();
        let cust_id = Uuid::new_v4();
        let inv_id = Uuid::new_v4();

        sqlx::query("INSERT INTO organizations (id, name) VALUES (?, 'Pay Org')")
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Pay OU', 'US', 'USD', 'UTC', 'en-US', 'exclusive', 'us_default', 'US', 'active')")
            .bind(ou_id.as_bytes().as_slice()).bind(org_id.as_bytes().as_slice()).bind(format!("OU-{}", &ou_id.to_string()[..6])).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice()).bind(org_id.as_bytes().as_slice()).execute(&pool).await.unwrap();
        for uid in [staff_id, tech_id, cust_user] {
            sqlx::query("INSERT INTO users (id, organization_id, role_id, email, name, password_hash) VALUES (?, ?, ?, ?, 'U', 'h')")
                .bind(uid.as_bytes().as_slice()).bind(org_id.as_bytes().as_slice()).bind(role_id.as_bytes().as_slice()).bind(format!("p-{}@example.com", uid.simple())).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, user_id, name) VALUES (?, ?, ?, ?, 'Pay Cust')")
            .bind(cust_id.as_bytes().as_slice()).bind(org_id.as_bytes().as_slice()).bind(ou_id.as_bytes().as_slice()).bind(cust_user.as_bytes().as_slice()).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO billing_invoices (id, organization_id, operating_unit_id, customer_id, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, 'issued', 'USD', 100.00, 100.00)")
            .bind(inv_id.as_bytes().as_slice()).bind(org_id.as_bytes().as_slice()).bind(ou_id.as_bytes().as_slice()).bind(cust_id.as_bytes().as_slice()).execute(&pool).await.unwrap();

        let make_tok = |uid: Uuid, role: &str, perms: Vec<String>| {
            let sid = Uuid::new_v4();
            let tok = crypto
                .issue_pair(uid, org_id, role.to_string(), perms, sid)
                .unwrap()
                .access_token;
            (sid, uid, tok)
        };
        let s_staff = make_tok(
            staff_id,
            "admin",
            vec![
                "payments:read".into(),
                "payments:create".into(),
                "payments:capture".into(),
                "payments:refund".into(),
                "payments:history".into(),
            ],
        );
        let s_tech = make_tok(tech_id, "technician", vec![]);
        for (sid, uid, _) in [&s_staff, &s_tech] {
            sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
                .bind(sid.as_bytes().as_slice()).bind(org_id.as_bytes().as_slice()).bind(uid.as_bytes().as_slice()).execute(&pool).await.unwrap();
        }
        let tok_staff = s_staff.2;
        let tok_tech = s_tech.2;

        // 1. Technician denied
        let (st, _) = send_http(
            addr,
            "POST",
            "/api/v1/payments",
            &tok_tech,
            Some("k-tech"),
            Some(&format!(r#"{{"invoice_id":"{inv_id}","amount":"40.00"}}"#)),
        )
        .await;
        assert_eq!(st, 403);

        // 2. Partial payment + idempotent replay + idempotency conflict
        let body1 = format!(r#"{{"invoice_id":"{inv_id}","amount":"40.00"}}"#);
        let (st1, b1) = send_http(
            addr,
            "POST",
            "/api/v1/payments",
            &tok_staff,
            Some("k-1"),
            Some(&body1),
        )
        .await;
        assert_eq!(st1, 201);
        let p1: PaymentDto = serde_json::from_str(&b1).unwrap();
        let (st_dup, _) = send_http(
            addr,
            "POST",
            "/api/v1/payments",
            &tok_staff,
            Some("k-1"),
            Some(&body1),
        )
        .await;
        assert_eq!(st_dup, 201);
        let (st_conf, _) = send_http(
            addr,
            "POST",
            "/api/v1/payments",
            &tok_staff,
            Some("k-1"),
            Some(&format!(r#"{{"invoice_id":"{inv_id}","amount":"50.00"}}"#)),
        )
        .await;
        assert_eq!(st_conf, 409);

        // 3. Capture partial payment -> invoice payment_status = partially_paid, status = issued
        let (st_cap, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/payments/{}/capture", p1.id),
            &tok_staff,
            Some("cap-1"),
            Some("{}"),
        )
        .await;
        assert_eq!(st_cap, 200);
        let (doc_st, pay_st): (String, String) =
            sqlx::query_as("SELECT status, payment_status FROM billing_invoices WHERE id = ?")
                .bind(inv_id.as_bytes().as_slice())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(doc_st, "issued");
        assert_eq!(pay_st, "partially_paid");

        // 4. Over-allocation prevented (remaining is 60.00, trying 70.00 -> 409)
        let (st_over, _) = send_http(
            addr,
            "POST",
            "/api/v1/payments",
            &tok_staff,
            Some("k-over"),
            Some(&format!(r#"{{"invoice_id":"{inv_id}","amount":"70.00"}}"#)),
        )
        .await;
        assert_eq!(st_over, 409);

        // 5. Refund limit enforcement (captured 40.00, trying 50.00 -> 409, then 15.00 -> 201)
        let (st_ref_over, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/payments/{}/refunds", p1.id),
            &tok_staff,
            Some("ref-over"),
            Some(&format!(
                r#"{{"invoice_id":"{inv_id}","amount":"50.00","reason":"too much"}}"#
            )),
        )
        .await;
        assert_eq!(st_ref_over, 409);
        let (st_ref_ok, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/payments/{}/refunds", p1.id),
            &tok_staff,
            Some("ref-ok"),
            Some(&format!(
                r#"{{"invoice_id":"{inv_id}","amount":"15.00","reason":"partial"}}"#
            )),
        )
        .await;
        assert_eq!(st_ref_ok, 201);
        let pay_st2: String =
            sqlx::query_scalar("SELECT payment_status FROM billing_invoices WHERE id = ?")
                .bind(inv_id.as_bytes().as_slice())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(pay_st2, "partially_refunded");
    }
}
