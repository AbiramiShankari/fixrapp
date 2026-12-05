use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    authorization::require_permission,
    error::ApiError,
    security::{SecurityState, authenticate},
};

#[derive(Debug, Serialize)]
pub struct TemplateDto {
    pub id: Uuid,
    pub doc_type: String,
    pub name: String,
    pub header_text: Option<String>,
    pub footer_text: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTemplateRequest {
    pub operating_unit_id: Uuid,
    pub doc_type: String,
    pub name: String,
    pub header_text: Option<String>,
    pub footer_text: Option<String>,
    pub logo_ref: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct QuoteDto {
    pub id: Uuid,
    pub quote_number: String,
    pub status: String,
    pub currency: String,
    pub total_amount: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateQuoteRequest {
    pub operating_unit_id: Uuid,
    pub customer_id: Uuid,
    pub job_id: Option<Uuid>,
    pub currency: String,
    pub total_amount: String,
}

#[derive(Debug, Serialize)]
pub struct InvoiceDto {
    pub id: Uuid,
    pub invoice_number: Option<String>,
    pub status: String,
    pub currency: String,
    pub total_amount: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateInvoiceRequest {
    pub operating_unit_id: Uuid,
    pub customer_id: Uuid,
    pub quote_id: Option<Uuid>,
    pub currency: String,
    pub total_amount: String,
}

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route(
            "/api/v1/templates",
            get(list_templates).post(create_template),
        )
        .route("/api/v1/quotes", get(list_quotes).post(create_quote))
        .route(
            "/api/v1/quotes/{id}",
            get(get_quote).patch(update_draft_quote),
        )
        .route(
            "/api/v1/quotes/{id}/line-items",
            get(list_quote_line_items).post(add_quote_line_item),
        )
        .route(
            "/api/v1/quotes/{id}/line-items/{item_id}",
            delete(delete_quote_line_item),
        )
        .route("/api/v1/quotes/{id}/accept", post(accept_quote))
        .route("/api/v1/quotes/{id}/reject", post(reject_quote))
        .route("/api/v1/quotes/{id}/questions", post(ask_quote_question))
        .route("/api/v1/invoices", get(list_invoices).post(create_invoice))
        .route("/api/v1/invoices/{id}", get(get_invoice))
        .route("/api/v1/invoices/{id}/issue", post(issue_invoice))
        .with_state(state)
}

async fn list_templates(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<TemplateDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, String, String, Option<String>, Option<String>)>(
        "SELECT id, doc_type, name, header_text, footer_text FROM document_templates WHERE organization_id = ? ORDER BY created_at DESC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(TemplateDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    doc_type: r.1,
                    name: r.2,
                    header_text: r.3,
                    footer_text: r.4,
                })
            })
            .collect(),
    ))
}

async fn create_template(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateTemplateRequest>,
) -> Result<(StatusCode, Json<TemplateDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.doc_type != "quote" && req.doc_type != "invoice" {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO document_templates (id, organization_id, operating_unit_id, doc_type, name, header_text, footer_text, logo_ref) VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(&req.doc_type)
    .bind(req.name.trim())
    .bind(&req.header_text)
    .bind(&req.footer_text)
    .bind(&req.logo_ref)
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::invalid())?;

    Ok((
        StatusCode::CREATED,
        Json(TemplateDto {
            id,
            doc_type: req.doc_type,
            name: req.name.trim().to_string(),
            header_text: req.header_text,
            footer_text: req.footer_text,
        }),
    ))
}

fn is_customer_actor(claims: &fixr_domain::auth::AccessClaims) -> bool {
    claims.role == "customer"
}

async fn verify_customer_quote_access(
    pool: &sqlx::MySqlPool,
    claims: &fixr_domain::auth::AccessClaims,
    quote_id: Uuid,
) -> Result<(), ApiError> {
    let exists: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT q.id FROM quotes q INNER JOIN customers c ON c.id = q.customer_id AND c.organization_id = q.organization_id WHERE q.organization_id = ? AND q.id = ? AND c.user_id = ? LIMIT 1",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .fetch_optional(pool)
    .await
    .map_err(|_| ApiError::internal())?;
    if exists.is_none() {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

async fn list_quotes(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<QuoteDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = if is_customer_actor(&claims) {
        sqlx::query_as::<_, (Vec<u8>, String, String, String, String)>(
            "SELECT q.id, q.quote_number, q.status, q.currency, CAST(q.total_amount AS CHAR) FROM quotes q INNER JOIN customers c ON c.id = q.customer_id AND c.organization_id = q.organization_id WHERE q.organization_id = ? AND c.user_id = ? ORDER BY q.created_at DESC LIMIT 100"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_all(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    } else {
        require_permission(&claims, "quotes:read")?;
        sqlx::query_as::<_, (Vec<u8>, String, String, String, String)>(
            "SELECT id, quote_number, status, currency, CAST(total_amount AS CHAR) FROM quotes WHERE organization_id = ? ORDER BY created_at DESC LIMIT 100"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .fetch_all(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    };

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(QuoteDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    quote_number: r.1,
                    status: r.2,
                    currency: r.3,
                    total_amount: r.4,
                })
            })
            .collect(),
    ))
}

async fn get_quote(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<QuoteDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let row = if is_customer_actor(&claims) {
        sqlx::query_as::<_, (Vec<u8>, String, String, String, String)>(
            "SELECT q.id, q.quote_number, q.status, q.currency, CAST(q.total_amount AS CHAR) FROM quotes q INNER JOIN customers c ON c.id = q.customer_id AND c.organization_id = q.organization_id WHERE q.organization_id = ? AND q.id = ? AND c.user_id = ? LIMIT 1"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(id.as_bytes().as_slice())
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    } else {
        require_permission(&claims, "quotes:read")?;
        sqlx::query_as::<_, (Vec<u8>, String, String, String, String)>(
            "SELECT id, quote_number, status, currency, CAST(total_amount AS CHAR) FROM quotes WHERE organization_id = ? AND id = ? LIMIT 1"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(id.as_bytes().as_slice())
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    };

    let Some(r) = row else {
        return Err(ApiError::forbidden());
    };
    Ok(Json(QuoteDto {
        id: Uuid::from_slice(&r.0).map_err(|_| ApiError::internal())?,
        quote_number: r.1,
        status: r.2,
        currency: r.3,
        total_amount: r.4,
    }))
}

async fn create_quote(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateQuoteRequest>,
) -> Result<(StatusCode, Json<QuoteDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let id = Uuid::new_v4();
    let quote_number = format!("Q-{}", &id.to_string()[..8].to_uppercase());
    sqlx::query(
        "INSERT INTO quotes (id, organization_id, operating_unit_id, customer_id, job_id, quote_number, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, ?, ?, 'draft', ?, ?, ?)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.customer_id.as_bytes().as_slice())
    .bind(req.job_id.map(|j| j.as_bytes().to_vec()))
    .bind(&quote_number)
    .bind(&req.currency)
    .bind(&req.total_amount)
    .bind(&req.total_amount)
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::invalid())?;

    Ok((
        StatusCode::CREATED,
        Json(QuoteDto {
            id,
            quote_number,
            status: "draft".to_string(),
            currency: req.currency,
            total_amount: req.total_amount,
        }),
    ))
}

async fn accept_quote(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if is_customer_actor(&claims) {
        verify_customer_quote_access(&state.pool, &claims, id).await?;
    } else {
        require_permission(&claims, "quotes:write")?;
    }
    let res = sqlx::query(
        "UPDATE quotes SET status = 'accepted', version = version + 1 WHERE organization_id = ? AND id = ? AND status IN ('draft', 'sent')"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;
    if res.rows_affected() == 0 {
        return Err(ApiError::conflict());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn reject_quote(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if is_customer_actor(&claims) {
        verify_customer_quote_access(&state.pool, &claims, id).await?;
    } else {
        require_permission(&claims, "quotes:write")?;
    }
    let res = sqlx::query(
        "UPDATE quotes SET status = 'rejected', version = version + 1 WHERE organization_id = ? AND id = ? AND status IN ('draft', 'sent')"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;
    if res.rows_affected() == 0 {
        return Err(ApiError::conflict());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn list_invoices(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<InvoiceDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = if is_customer_actor(&claims) {
        sqlx::query_as::<_, (Vec<u8>, Option<String>, String, String, String)>(
            "SELECT i.id, i.invoice_number, i.status, i.currency, CAST(i.total_amount AS CHAR) FROM billing_invoices i INNER JOIN customers c ON c.id = i.customer_id AND c.organization_id = i.organization_id WHERE i.organization_id = ? AND c.user_id = ? ORDER BY i.created_at DESC LIMIT 100"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_all(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    } else {
        require_permission(&claims, "invoices:read")?;
        sqlx::query_as::<_, (Vec<u8>, Option<String>, String, String, String)>(
            "SELECT id, invoice_number, status, currency, CAST(total_amount AS CHAR) FROM billing_invoices WHERE organization_id = ? ORDER BY created_at DESC LIMIT 100"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .fetch_all(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    };

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(InvoiceDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    invoice_number: r.1,
                    status: r.2,
                    currency: r.3,
                    total_amount: r.4,
                })
            })
            .collect(),
    ))
}

async fn get_invoice(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<InvoiceDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let row = if is_customer_actor(&claims) {
        sqlx::query_as::<_, (Vec<u8>, Option<String>, String, String, String)>(
            "SELECT i.id, i.invoice_number, i.status, i.currency, CAST(i.total_amount AS CHAR) FROM billing_invoices i INNER JOIN customers c ON c.id = i.customer_id AND c.organization_id = i.organization_id WHERE i.organization_id = ? AND i.id = ? AND c.user_id = ? LIMIT 1"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(id.as_bytes().as_slice())
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    } else {
        require_permission(&claims, "invoices:read")?;
        sqlx::query_as::<_, (Vec<u8>, Option<String>, String, String, String)>(
            "SELECT id, invoice_number, status, currency, CAST(total_amount AS CHAR) FROM billing_invoices WHERE organization_id = ? AND id = ? LIMIT 1"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(id.as_bytes().as_slice())
        .fetch_optional(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?
    };

    let Some(r) = row else {
        return Err(ApiError::forbidden());
    };
    Ok(Json(InvoiceDto {
        id: Uuid::from_slice(&r.0).map_err(|_| ApiError::internal())?,
        invoice_number: r.1,
        status: r.2,
        currency: r.3,
        total_amount: r.4,
    }))
}

async fn create_invoice(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateInvoiceRequest>,
) -> Result<(StatusCode, Json<InvoiceDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO billing_invoices (id, organization_id, operating_unit_id, customer_id, quote_id, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, ?, 'draft', ?, ?, ?)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.customer_id.as_bytes().as_slice())
    .bind(req.quote_id.map(|q| q.as_bytes().to_vec()))
    .bind(&req.currency)
    .bind(&req.total_amount)
    .bind(&req.total_amount)
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::invalid())?;

    Ok((
        StatusCode::CREATED,
        Json(InvoiceDto {
            id,
            invoice_number: None,
            status: "draft".to_string(),
            currency: req.currency,
            total_amount: req.total_amount,
        }),
    ))
}

async fn issue_invoice(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<InvoiceDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    let inv = sqlx::query_as::<_, (Vec<u8>, String, String, String)>(
        "SELECT operating_unit_id, status, currency, CAST(total_amount AS CHAR) FROM billing_invoices WHERE organization_id = ? AND id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    if inv.1 != "draft" {
        return Err(ApiError::conflict());
    }
    let ou_id = Uuid::from_slice(&inv.0).map_err(|_| ApiError::internal())?;

    sqlx::query(
        "INSERT IGNORE INTO invoice_sequences (organization_id, operating_unit_id, next_number) VALUES (?, ?, 1)"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let seq: u64 = sqlx::query_scalar(
        "SELECT next_number FROM invoice_sequences WHERE organization_id = ? AND operating_unit_id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let inv_num = format!("INV-{seq:06}");
    sqlx::query(
        "UPDATE invoice_sequences SET next_number = next_number + 1 WHERE organization_id = ? AND operating_unit_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE billing_invoices SET invoice_number = ?, status = 'issued', issued_at = CURRENT_TIMESTAMP(6), version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(&inv_num)
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok(Json(InvoiceDto {
        id,
        invoice_number: Some(inv_num),
        status: "issued".to_string(),
        currency: inv.2,
        total_amount: inv.3,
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
        token: &str,
        body: Option<&str>,
    ) -> (u16, String) {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let payload = body.unwrap_or("");
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAuthorization: Bearer {token}\r\n\r\n{payload}",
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
        let body_part = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, body_part)
    }

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0010"]
    async fn quotes_and_invoices_integration() {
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

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Bill Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Bill User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("bill-{}@example.com", &user_id.to_string()[..8]))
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
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Bill Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, 'Bill Cust', 'active')")
            .bind(cust_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], sess_id)
            .unwrap()
            .access_token;

        // 1. Create template -> 201
        let t_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","doc_type":"invoice","name":"Default","header_text":"Fixr","footer_text":"Thanks","logo_ref":null}}"#
        );
        let (st_t, _) = send_http(addr, "POST", "/api/v1/templates", &token, Some(&t_body)).await;
        assert_eq!(st_t, 201);

        // 2. Create & accept quote -> 201, 204
        let q_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","customer_id":"{cust_id}","job_id":null,"currency":"INR","total_amount":"999.00"}}"#
        );
        let (st_q, q_resp) = send_http(addr, "POST", "/api/v1/quotes", &token, Some(&q_body)).await;
        assert_eq!(st_q, 201);
        let q_id = serde_json::from_str::<serde_json::Value>(&q_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let (st_acc, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/quotes/{q_id}/accept"),
            &token,
            None,
        )
        .await;
        assert_eq!(st_acc, 204);

        // 3. Create & issue invoice -> 201, 200 with INV-000001
        let i_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","customer_id":"{cust_id}","quote_id":"{q_id}","currency":"INR","total_amount":"999.00"}}"#
        );
        let (st_i, i_resp) =
            send_http(addr, "POST", "/api/v1/invoices", &token, Some(&i_body)).await;
        assert_eq!(st_i, 201);
        let i_id = serde_json::from_str::<serde_json::Value>(&i_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let (st_iss, iss_resp) = send_http(
            addr,
            "POST",
            &format!("/api/v1/invoices/{i_id}/issue"),
            &token,
            None,
        )
        .await;
        assert_eq!(st_iss, 200);
        assert!(iss_resp.contains("INV-000001"));
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateDraftQuoteRequest {
    pub discount_amount: Option<String>,
    pub valid_until: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct QuoteLineItemDto {
    pub id: Uuid,
    pub quote_id: Uuid,
    pub description: String,
    pub quantity: String,
    pub unit_price: String,
    pub line_total: String,
}

#[derive(Debug, Deserialize)]
pub struct AddQuoteLineItemRequest {
    pub description: String,
    pub quantity: String,
    pub unit_price: String,
}

async fn update_draft_quote(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateDraftQuoteRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM quotes WHERE organization_id = ? AND id = ? FOR UPDATE",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    match status.as_deref() {
        None => return Err(ApiError::invalid()),
        Some("draft") => {}
        Some(_) => return Err(ApiError::conflict()),
    }

    sqlx::query(
        "UPDATE quotes SET discount_amount = COALESCE(?, discount_amount), valid_until = COALESCE(?, valid_until), total_amount = GREATEST(0, subtotal_amount - COALESCE(?, discount_amount)), version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(req.discount_amount.as_deref())
    .bind(req.valid_until.as_deref())
    .bind(req.discount_amount.as_deref())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_quote_line_items(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(quote_id): Path<Uuid>,
) -> Result<Json<Vec<QuoteLineItemDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String, String)>(
        "SELECT id, quote_id, description, CAST(quantity AS CHAR), CAST(unit_price AS CHAR), CAST(line_total AS CHAR) FROM quote_line_items WHERE organization_id = ? AND quote_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(QuoteLineItemDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    quote_id: Uuid::from_slice(&r.1).ok()?,
                    description: r.2,
                    quantity: r.3,
                    unit_price: r.4,
                    line_total: r.5,
                })
            })
            .collect(),
    ))
}

async fn add_quote_line_item(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(quote_id): Path<Uuid>,
    Json(req): Json<AddQuoteLineItemRequest>,
) -> Result<(StatusCode, Json<QuoteLineItemDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let qty: f64 = req
        .quantity
        .trim()
        .parse()
        .map_err(|_| ApiError::invalid())?;
    let rate: f64 = req
        .unit_price
        .trim()
        .parse()
        .map_err(|_| ApiError::invalid())?;
    if qty <= 0.0 || rate < 0.0 || req.description.trim().is_empty() {
        return Err(ApiError::invalid());
    }
    let line_total = format!("{:.2}", qty * rate);

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let row = sqlx::query_as::<_, (Vec<u8>, String)>(
        "SELECT operating_unit_id, status FROM quotes WHERE organization_id = ? AND id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    if row.1 != "draft" {
        return Err(ApiError::conflict());
    }
    let ou_id = Uuid::from_slice(&row.0).map_err(|_| ApiError::internal())?;
    let item_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO quote_line_items (id, organization_id, operating_unit_id, quote_id, description, quantity, unit_price, line_total) VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(item_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(ou_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .bind(req.description.trim())
    .bind(req.quantity.trim())
    .bind(req.unit_price.trim())
    .bind(&line_total)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    sqlx::query(
        "UPDATE quotes SET subtotal_amount = (SELECT COALESCE(SUM(line_total), 0.00) FROM quote_line_items WHERE organization_id = ? AND quote_id = ?), total_amount = GREATEST(0, (SELECT COALESCE(SUM(line_total), 0.00) FROM quote_line_items WHERE organization_id = ? AND quote_id = ?) - discount_amount), version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(QuoteLineItemDto {
            id: item_id,
            quote_id,
            description: req.description.trim().to_string(),
            quantity: req.quantity.trim().to_string(),
            unit_price: req.unit_price.trim().to_string(),
            line_total,
        }),
    ))
}

async fn delete_quote_line_item(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path((quote_id, item_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM quotes WHERE organization_id = ? AND id = ? FOR UPDATE",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    match status.as_deref() {
        None => return Err(ApiError::invalid()),
        Some("draft") => {}
        Some(_) => return Err(ApiError::conflict()),
    }

    sqlx::query(
        "DELETE FROM quote_line_items WHERE organization_id = ? AND quote_id = ? AND id = ?",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .bind(item_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod remediation1_tests {
    use super::*;
    use fixr_domain::auth::AuthCrypto;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn send_http(
        addr: std::net::SocketAddr,
        method: &str,
        path: &str,
        token: &str,
        body: Option<&str>,
    ) -> (u16, String) {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let payload = body.unwrap_or("");
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAuthorization: Bearer {token}\r\n\r\n{payload}",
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
        let body_part = buf.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
        (status, body_part)
    }

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0010"]
    async fn quotes_decline_edit_and_concurrent_invoice_integration() {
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

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Rem1 Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Rem1 User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("rem1-{}@example.com", &user_id.to_string()[..8]))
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
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Rem1 Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, 'Rem1 Cust', 'active')")
            .bind(cust_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], sess_id)
            .unwrap()
            .access_token;

        // 1. Create draft quote, add line item, patch discount, reject, repeat reject (409), edit after reject (409)
        let q_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","customer_id":"{cust_id}","job_id":null,"currency":"INR","total_amount":"0.00"}}"#
        );
        let (st_q, q_resp) = send_http(addr, "POST", "/api/v1/quotes", &token, Some(&q_body)).await;
        assert_eq!(st_q, 201);
        let q_id = serde_json::from_str::<serde_json::Value>(&q_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        let li_body = r#"{"description":"Labour","quantity":"2","unit_price":"250.00"}"#;
        let (st_li, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/quotes/{q_id}/line-items"),
            &token,
            Some(li_body),
        )
        .await;
        assert_eq!(st_li, 201);

        let (st_pat, _) = send_http(
            addr,
            "PATCH",
            &format!("/api/v1/quotes/{q_id}"),
            &token,
            Some(r#"{"discount_amount":"50.00"}"#),
        )
        .await;
        assert_eq!(st_pat, 204);

        let (st_rej1, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/quotes/{q_id}/reject"),
            &token,
            None,
        )
        .await;
        assert_eq!(st_rej1, 204);
        let (st_rej2, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/quotes/{q_id}/reject"),
            &token,
            None,
        )
        .await;
        assert_eq!(st_rej2, 409);
        let (st_pat_after, _) = send_http(
            addr,
            "PATCH",
            &format!("/api/v1/quotes/{q_id}"),
            &token,
            Some(r#"{"discount_amount":"10.00"}"#),
        )
        .await;
        assert_eq!(st_pat_after, 409);

        // 2. Concurrent invoice issuance on two different draft invoices -> unique INV-000001 & INV-000002
        let i_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","customer_id":"{cust_id}","quote_id":null,"currency":"INR","total_amount":"450.00"}}"#
        );
        let (_, i1_resp) = send_http(addr, "POST", "/api/v1/invoices", &token, Some(&i_body)).await;
        let (_, i2_resp) = send_http(addr, "POST", "/api/v1/invoices", &token, Some(&i_body)).await;
        let i1_id = serde_json::from_str::<serde_json::Value>(&i1_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let i2_id = serde_json::from_str::<serde_json::Value>(&i2_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let p1 = format!("/api/v1/invoices/{i1_id}/issue");
        let p2 = format!("/api/v1/invoices/{i2_id}/issue");

        let ((s1, r1), (s2, r2)) = tokio::join!(
            send_http(addr, "POST", &p1, &token, None),
            send_http(addr, "POST", &p2, &token, None)
        );
        assert_eq!(s1, 200);
        assert_eq!(s2, 200);
        let n1 = serde_json::from_str::<serde_json::Value>(&r1).unwrap()["invoice_number"]
            .as_str()
            .unwrap()
            .to_string();
        let n2 = serde_json::from_str::<serde_json::Value>(&r2).unwrap()["invoice_number"]
            .as_str()
            .unwrap()
            .to_string();
        assert_ne!(n1, n2);
    }
}

#[derive(Debug, Deserialize)]
pub struct AskQuoteQuestionRequest {
    pub question: String,
}

async fn ask_quote_question(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(quote_id): Path<Uuid>,
    Json(req): Json<AskQuoteQuestionRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if is_customer_actor(&claims) {
        verify_customer_quote_access(&state.pool, &claims, quote_id).await?;
    } else {
        require_permission(&claims, "quotes:write")?;
    }
    let q = req.question.trim();
    if q.is_empty() || q.len() > 1000 {
        return Err(ApiError::invalid());
    }

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let exists: Option<Vec<u8>> =
        sqlx::query_scalar("SELECT id FROM quotes WHERE organization_id = ? AND id = ? LIMIT 1")
            .bind(claims.organization_id.as_bytes().as_slice())
            .bind(quote_id.as_bytes().as_slice())
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| ApiError::internal())?;

    if exists.is_none() {
        return Err(ApiError::invalid());
    }

    sqlx::query(
        "INSERT INTO audit_events (organization_id, actor_user_id, event_type, target_type, target_id, metadata) VALUES (?, ?, 'quote.question.submitted', 'quote', ?, ?)"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .bind(quote_id.as_bytes().as_slice())
    .bind(serde_json::json!({ "length": q.len() }).to_string())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::CREATED)
}

#[cfg(test)]
mod remediation2_tests {
    use super::*;
    use fixr_domain::auth::AuthCrypto;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn send_http(
        addr: std::net::SocketAddr,
        method: &str,
        path: &str,
        token: &str,
        body: Option<&str>,
    ) -> u16 {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let payload = body.unwrap_or("");
        let req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAuthorization: Bearer {token}\r\n\r\n{payload}",
            payload.len()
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
    #[ignore = "requires the verified fixr_test database with migration 0010"]
    async fn remediation2_quote_questions_and_same_invoice_concurrency() {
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
        let quote_id = Uuid::new_v4();
        let inv_id = Uuid::new_v4();

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Rem2 Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Rem2 User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("rem2-{}@example.com", &user_id.to_string()[..8]))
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
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Rem2 Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, 'Rem2 Cust', 'active')")
            .bind(cust_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO quotes (id, organization_id, operating_unit_id, customer_id, quote_number, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, ?, 'sent', 'INR', 100.00, 100.00)")
            .bind(quote_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_id.as_bytes().as_slice())
            .bind(format!("Q-{}", &quote_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO billing_invoices (id, organization_id, operating_unit_id, customer_id, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, 'draft', 'INR', 100.00, 100.00)")
            .bind(inv_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], sess_id)
            .unwrap()
            .access_token;

        // 1. Ask a question: empty -> 422, valid -> 201
        let q_path = format!("/api/v1/quotes/{quote_id}/questions");
        assert_eq!(
            send_http(addr, "POST", &q_path, &token, Some(r#"{"question":"   "}"#)).await,
            422
        );
        assert_eq!(
            send_http(
                addr,
                "POST",
                &q_path,
                &token,
                Some(r#"{"question":"Does this include parts?"}"#)
            )
            .await,
            201
        );

        // 2. Concurrent issuance of the SAME draft invoice -> one 200, one 409
        let i_path = format!("/api/v1/invoices/{inv_id}/issue");
        let (s1, s2) = tokio::join!(
            send_http(addr, "POST", &i_path, &token, None),
            send_http(addr, "POST", &i_path, &token, None)
        );
        assert!(
            (s1 == 200 && s2 == 409) || (s1 == 409 && s2 == 200),
            "expected one 200 and one 409, got ({s1}, {s2})"
        );
    }

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0010"]
    async fn customer_ownership_security_gate() {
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
        let other_org_id = Uuid::new_v4();
        let ou_id = Uuid::new_v4();
        let cust_a_user = Uuid::new_v4();
        let cust_b_user = Uuid::new_v4();
        let unlinked_user = Uuid::new_v4();
        let staff_user = Uuid::new_v4();
        let cust_a_id = Uuid::new_v4();
        let cust_b_id = Uuid::new_v4();
        let quote_a_id = Uuid::new_v4();
        let quote_b_id = Uuid::new_v4();
        let inv_b_id = Uuid::new_v4();

        for (oid, name) in [(org_id, "Gate Org"), (other_org_id, "Other Org")] {
            sqlx::query("INSERT INTO organizations (id, name) VALUES (?, ?)")
                .bind(oid.as_bytes().as_slice())
                .bind(name)
                .execute(&pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Gate OU', 'US', 'USD', 'UTC', 'en-US', 'exclusive', 'us_default', 'US', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();

        let role_id = Uuid::new_v4();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'customer', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        for (uid, oid) in [
            (cust_a_user, org_id),
            (cust_b_user, org_id),
            (unlinked_user, org_id),
            (staff_user, org_id),
        ] {
            sqlx::query("INSERT INTO users (id, organization_id, role_id, email, name, password_hash) VALUES (?, ?, ?, ?, 'User', 'hash')")
                .bind(uid.as_bytes().as_slice())
                .bind(oid.as_bytes().as_slice())
                .bind(role_id.as_bytes().as_slice())
                .bind(format!("u-{}@example.com", uid.simple()))
                .execute(&pool)
                .await
                .unwrap();
        }

        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, user_id, name) VALUES (?, ?, ?, ?, 'Customer A')")
            .bind(cust_a_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_a_user.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO customers (id, organization_id, operating_unit_id, user_id, name) VALUES (?, ?, ?, ?, 'Customer B')")
            .bind(cust_b_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_b_user.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        sqlx::query("INSERT INTO quotes (id, organization_id, operating_unit_id, customer_id, quote_number, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, 'Q-GATE-A', 'sent', 'USD', 100.00, 100.00)")
            .bind(quote_a_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_a_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO quotes (id, organization_id, operating_unit_id, customer_id, quote_number, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, 'Q-GATE-B', 'sent', 'USD', 200.00, 200.00)")
            .bind(quote_b_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_b_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO billing_invoices (id, organization_id, operating_unit_id, customer_id, status, currency, subtotal_amount, total_amount) VALUES (?, ?, ?, ?, 'issued', 'USD', 200.00, 200.00)")
            .bind(inv_b_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(ou_id.as_bytes().as_slice())
            .bind(cust_b_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let other_org_user = Uuid::new_v4();
        let other_role_id = Uuid::new_v4();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'customer', '[]')")
            .bind(other_role_id.as_bytes().as_slice())
            .bind(other_org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, email, name, password_hash) VALUES (?, ?, ?, ?, 'OtherUser', 'hash')")
            .bind(other_org_user.as_bytes().as_slice())
            .bind(other_org_id.as_bytes().as_slice())
            .bind(other_role_id.as_bytes().as_slice())
            .bind(format!("u-{}@example.com", other_org_user.simple()))
            .execute(&pool)
            .await
            .unwrap();
        let make_token = |uid: Uuid, oid: Uuid, role: &str, perms: Vec<String>| {
            let sid = Uuid::new_v4();
            let tok = crypto
                .issue_pair(uid, oid, role.to_string(), perms, sid)
                .unwrap()
                .access_token;
            (sid, uid, oid, tok)
        };
        let specs = vec![
            make_token(cust_a_user, org_id, "customer", vec![]),
            make_token(unlinked_user, org_id, "customer", vec![]),
            make_token(other_org_user, other_org_id, "customer", vec![]),
            make_token(
                staff_user,
                org_id,
                "admin",
                vec!["quotes:read".into(), "invoices:read".into()],
            ),
            make_token(staff_user, org_id, "technician", vec![]),
        ];
        for (sid, uid, oid, _) in &specs {
            sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
                .bind(sid.as_bytes().as_slice())
                .bind(oid.as_bytes().as_slice())
                .bind(uid.as_bytes().as_slice())
                .execute(&pool)
                .await
                .unwrap();
        }
        let tok_a = specs[0].3.clone();
        let tok_unlinked = specs[1].3.clone();
        let tok_other_org = specs[2].3.clone();
        let tok_staff_ok = specs[3].3.clone();
        let tok_staff_no_perm = specs[4].3.clone();

        // 1. Customer A accesses own quote
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/quotes/{quote_a_id}"),
                &tok_a,
                None
            )
            .await,
            200
        );
        // 2. Customer A denied Customer B's quote
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/quotes/{quote_b_id}"),
                &tok_a,
                None
            )
            .await,
            403
        );
        // 3. Customer A denied accepting Customer B's quote
        assert_eq!(
            send_http(
                addr,
                "POST",
                &format!("/api/v1/quotes/{quote_b_id}/accept"),
                &tok_a,
                None
            )
            .await,
            403
        );
        // 4. Customer A denied declining Customer B's quote
        assert_eq!(
            send_http(
                addr,
                "POST",
                &format!("/api/v1/quotes/{quote_b_id}/reject"),
                &tok_a,
                None
            )
            .await,
            403
        );
        // 5. Customer A denied asking question on Customer B's quote
        assert_eq!(
            send_http(
                addr,
                "POST",
                &format!("/api/v1/quotes/{quote_b_id}/questions"),
                &tok_a,
                Some(r#"{"question":"hi"}"#)
            )
            .await,
            403
        );
        // 6. Customer A denied Customer B's invoice
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/invoices/{inv_b_id}"),
                &tok_a,
                None
            )
            .await,
            403
        );
        // 7. Cross-org denied
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/quotes/{quote_a_id}"),
                &tok_other_org,
                None
            )
            .await,
            403
        );
        // 8. Staff with permission allowed
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/quotes/{quote_b_id}"),
                &tok_staff_ok,
                None
            )
            .await,
            200
        );
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/invoices/{inv_b_id}"),
                &tok_staff_ok,
                None
            )
            .await,
            200
        );
        // 9. Staff without permission denied
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/quotes/{quote_b_id}"),
                &tok_staff_no_perm,
                None
            )
            .await,
            403
        );
        // 10. Unlinked customer denied
        assert_eq!(
            send_http(
                addr,
                "GET",
                &format!("/api/v1/quotes/{quote_a_id}"),
                &tok_unlinked,
                None
            )
            .await,
            403
        );

        // Verify quote_b_id state unchanged ('sent') and no audit event created
        let status: String = sqlx::query_scalar("SELECT status FROM quotes WHERE id = ?")
            .bind(quote_b_id.as_bytes().as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(status, "sent");
        let audit_cnt: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM audit_events WHERE target_id = ?")
                .bind(quote_b_id.as_bytes().as_slice())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(audit_cnt, 0);
    }
}
