use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, patch},
};
use serde::{Deserialize, Serialize};
use sqlx::{MySql, Transaction};
use uuid::Uuid;

use crate::{
    error::ApiError,
    security::{SecurityState, authenticate},
};

#[derive(Debug, Serialize)]
pub struct CustomerDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub total_jobs: u64,
    pub total_spend: String,
}

#[derive(Debug, Serialize)]
pub struct CreateCustomerResponse {
    pub customer: CustomerDto,
    pub duplicate_warning: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateCustomerRequest {
    pub operating_unit_id: Uuid,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCustomerRequest {
    pub name: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListCustomersQuery {
    pub operating_unit_id: Option<Uuid>,
    pub limit: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct AddressDto {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub label: String,
    pub address_line1: String,
    pub locality: String,
    pub administrative_area: String,
    pub postal_code: String,
    pub country_code: String,
    pub is_default: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateAddressRequest {
    pub operating_unit_id: Uuid,
    pub label: String,
    pub address_line1: String,
    pub locality: String,
    pub administrative_area: String,
    pub postal_code: String,
    pub country_code: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub is_default: Option<bool>,
}

pub fn is_valid_lat_lng(lat: Option<f64>, lng: Option<f64>) -> bool {
    let lat_ok = lat.is_none_or(|v| (-90.0..=90.0).contains(&v));
    let lng_ok = lng.is_none_or(|v| (-180.0..=180.0).contains(&v));
    lat_ok && lng_ok
}

pub fn validate_page_limit(limit: Option<u32>) -> Result<u32, ApiError> {
    let val = limit.unwrap_or(25);
    if val == 0 || val > 100 {
        return Err(ApiError::invalid());
    }
    Ok(val)
}

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route(
            "/api/v1/customers",
            get(list_customers).post(create_customer),
        )
        .route("/api/v1/customers/export", get(export_customers_csv))
        .route(
            "/api/v1/customers/{id}",
            get(get_customer).patch(update_customer),
        )
        .route(
            "/api/v1/customers/{id}/addresses",
            get(list_customer_addresses).post(create_customer_address),
        )
        .route(
            "/api/v1/customers/{id}/addresses/{addr_id}/default",
            patch(set_default_address),
        )
        .route(
            "/api/v1/me/addresses",
            get(list_my_addresses).post(create_my_address),
        )
        .route(
            "/api/v1/me/addresses/{addr_id}",
            patch(update_my_address).delete(delete_my_address),
        )
        .route(
            "/api/v1/me/addresses/{addr_id}/default",
            patch(set_my_default_address),
        )
        .route(
            "/api/v1/jobs/{job_id}/customer-summary",
            get(get_job_customer_summary),
        )
        .with_state(state)
}

async fn record_customer_audit_tx(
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

async fn list_customers(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Query(q): Query<ListCustomersQuery>,
) -> Result<Json<Vec<CustomerDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let limit = validate_page_limit(q.limit)?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, String, Option<String>, Option<String>, String)>(
        "SELECT id, organization_id, operating_unit_id, name, phone, email, status FROM customers WHERE organization_id = ? ORDER BY created_at DESC LIMIT ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(CustomerDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    name: r.3,
                    phone: r.4,
                    email: r.5,
                    status: r.6,
                    total_jobs: 0,
                    total_spend: "0.00".to_string(),
                })
            })
            .collect(),
    ))
}

async fn create_customer(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateCustomerRequest>,
) -> Result<(StatusCode, Json<CreateCustomerResponse>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.name.trim().is_empty() {
        return Err(ApiError::invalid());
    }

    let dup_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM customers WHERE organization_id = ? AND operating_unit_id = ? AND ((? IS NOT NULL AND phone = ?) OR (? IS NOT NULL AND email = ?))"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(&req.phone)
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.email)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO customers (id, organization_id, operating_unit_id, name, phone, email, status, notes) VALUES (?, ?, ?, ?, ?, ?, 'active', ?)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.name.trim())
    .bind(&req.phone)
    .bind(&req.email)
    .bind(&req.notes)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_customer_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "customer.created",
        "customer",
        id,
        serde_json::json!({ "operating_unit_id": req.operating_unit_id }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(CreateCustomerResponse {
            customer: CustomerDto {
                id,
                organization_id: claims.organization_id,
                operating_unit_id: req.operating_unit_id,
                name: req.name.trim().to_string(),
                phone: req.phone,
                email: req.email,
                status: "active".to_string(),
                total_jobs: 0,
                total_spend: "0.00".to_string(),
            },
            duplicate_warning: dup_count > 0,
        }),
    ))
}

async fn get_customer(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<CustomerDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let r = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, String, Option<String>, Option<String>, String)>(
        "SELECT id, organization_id, operating_unit_id, name, phone, email, status FROM customers WHERE organization_id = ? AND id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::invalid)?;

    Ok(Json(CustomerDto {
        id: Uuid::from_slice(&r.0).map_err(|_| ApiError::internal())?,
        organization_id: Uuid::from_slice(&r.1).map_err(|_| ApiError::internal())?,
        operating_unit_id: Uuid::from_slice(&r.2).map_err(|_| ApiError::internal())?,
        name: r.3,
        phone: r.4,
        email: r.5,
        status: r.6,
        total_jobs: 0,
        total_spend: "0.00".to_string(),
    }))
}

async fn update_customer(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCustomerRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if let Some(ref s) = req.status {
        if s != "active" && s != "blocked" {
            return Err(ApiError::invalid());
        }
    }
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let res = sqlx::query(
        "UPDATE customers SET name = COALESCE(?, name), status = COALESCE(?, status), notes = COALESCE(?, notes), version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(req.name.as_deref())
    .bind(req.status.as_deref())
    .bind(req.notes.as_deref())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }

    record_customer_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "customer.updated",
        "customer",
        id,
        serde_json::json!({ "status": req.status }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn export_customers_csv(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<String, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT name, status FROM customers WHERE organization_id = ? ORDER BY created_at DESC LIMIT 5000"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let mut csv = String::from("name,status\n");
    for (name, status) in rows {
        csv.push_str(&format!("{},{}\n", name.replace(',', " "), status));
    }
    Ok(csv)
}

async fn list_customer_addresses(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(customer_id): Path<Uuid>,
) -> Result<Json<Vec<AddressDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String, String, String, String, bool)>(
        "SELECT id, customer_id, label, address_line1, locality, administrative_area, postal_code, country_code, is_default FROM customer_addresses WHERE organization_id = ? AND customer_id = ? AND status = 'active' ORDER BY is_default DESC, created_at DESC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(AddressDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    customer_id: Uuid::from_slice(&r.1).ok()?,
                    label: r.2,
                    address_line1: r.3,
                    locality: r.4,
                    administrative_area: r.5,
                    postal_code: r.6,
                    country_code: r.7,
                    is_default: r.8,
                })
            })
            .collect(),
    ))
}

async fn create_customer_address(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(customer_id): Path<Uuid>,
    Json(req): Json<CreateAddressRequest>,
) -> Result<(StatusCode, Json<AddressDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if !is_valid_lat_lng(req.lat, req.lng) {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let is_def = req.is_default.unwrap_or(false);
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    if is_def {
        sqlx::query(
            "SELECT id FROM customer_addresses WHERE organization_id = ? AND customer_id = ? FOR UPDATE"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(customer_id.as_bytes().as_slice())
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

        sqlx::query(
            "UPDATE customer_addresses SET is_default = FALSE WHERE organization_id = ? AND customer_id = ?"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(customer_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
    }

    sqlx::query(
        "INSERT INTO customer_addresses (id, organization_id, operating_unit_id, customer_id, label, address_line1, locality, administrative_area, postal_code, country_code, lat, lng, is_default, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .bind(req.label.trim())
    .bind(req.address_line1.trim())
    .bind(req.locality.trim())
    .bind(req.administrative_area.trim())
    .bind(req.postal_code.trim())
    .bind(req.country_code.trim())
    .bind(req.lat)
    .bind(req.lng)
    .bind(is_def)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_customer_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "customer.address.created",
        "customer_address",
        id,
        serde_json::json!({ "customer_id": customer_id, "is_default": is_def }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(AddressDto {
            id,
            customer_id,
            label: req.label.trim().to_string(),
            address_line1: req.address_line1.trim().to_string(),
            locality: req.locality.trim().to_string(),
            administrative_area: req.administrative_area.trim().to_string(),
            postal_code: req.postal_code.trim().to_string(),
            country_code: req.country_code.trim().to_string(),
            is_default: is_def,
        }),
    ))
}

async fn set_default_address(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path((customer_id, addr_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    sqlx::query(
        "SELECT id FROM customer_addresses WHERE organization_id = ? AND customer_id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE customer_addresses SET is_default = FALSE WHERE organization_id = ? AND customer_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let res = sqlx::query(
        "UPDATE customer_addresses SET is_default = TRUE WHERE organization_id = ? AND customer_id = ? AND id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .bind(addr_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_my_addresses(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<AddressDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String, String, String, String, bool)>(
        "SELECT ca.id, ca.customer_id, ca.label, ca.address_line1, ca.locality, ca.administrative_area, ca.postal_code, ca.country_code, ca.is_default FROM customer_addresses ca JOIN customers c ON c.organization_id = ca.organization_id AND c.operating_unit_id = ca.operating_unit_id AND c.id = ca.customer_id WHERE c.organization_id = ? AND c.user_id = ? AND ca.status = 'active' ORDER BY ca.is_default DESC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(AddressDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    customer_id: Uuid::from_slice(&r.1).ok()?,
                    label: r.2,
                    address_line1: r.3,
                    locality: r.4,
                    administrative_area: r.5,
                    postal_code: r.6,
                    country_code: r.7,
                    is_default: r.8,
                })
            })
            .collect(),
    ))
}

async fn get_job_customer_summary(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(_job_id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _claims = authenticate(&state, &headers).await?;
    // Deny by default until jobs/dispatch assignment is implemented in Milestone 2.6+
    Err(ApiError::forbidden())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_and_lat_lng_validation() {
        assert_eq!(validate_page_limit(None).unwrap(), 25);
        assert_eq!(validate_page_limit(Some(100)).unwrap(), 100);
        assert!(validate_page_limit(Some(101)).is_err());
        assert!(validate_page_limit(Some(0)).is_err());
        assert!(is_valid_lat_lng(Some(12.9716), Some(77.5946)));
        assert!(!is_valid_lat_lng(Some(95.0), Some(77.5946)));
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
    #[ignore = "requires the verified fixr_test database with migration 0007"]
    async fn customers_and_addresses_integration() {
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

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Cust Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Cust User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("cust-{}@example.com", &user_id.to_string()[..8]))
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
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Cust Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
            .bind(ou_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("OU-{}", &ou_id.to_string()[..6]))
            .execute(&pool)
            .await
            .unwrap();

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], sess_id)
            .unwrap()
            .access_token;

        // 1. Pagination limit > 100 rejected (422)
        let (st_lim, _) = send_http(
            addr,
            "GET",
            "/api/v1/customers?limit=101",
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st_lim, 422);

        // 2. Create customer + soft duplicate warning
        let c1 = format!(
            r#"{{"operating_unit_id":"{ou_id}","name":"Alice","phone":"+919876543210","email":"alice@example.com"}}"#
        );
        let (st1, r1) = send_http(addr, "POST", "/api/v1/customers", Some(&token), Some(&c1)).await;
        assert_eq!(st1, 201);
        let j1: serde_json::Value = serde_json::from_str(&r1).unwrap();
        assert_eq!(j1["duplicate_warning"], false);
        let cust_id = j1["customer"]["id"].as_str().unwrap().to_string();

        let (st2, r2) = send_http(addr, "POST", "/api/v1/customers", Some(&token), Some(&c1)).await;
        assert_eq!(st2, 201);
        let j2: serde_json::Value = serde_json::from_str(&r2).unwrap();
        assert_eq!(j2["duplicate_warning"], true);

        // 3. Create 2 addresses, set default atomically
        let a1 = format!(
            r#"{{"operating_unit_id":"{ou_id}","label":"Home","address_line1":"123 MG Rd","locality":"Bengaluru","administrative_area":"KA","postal_code":"560001","country_code":"IN","is_default":true}}"#
        );
        let (sa1, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/customers/{cust_id}/addresses"),
            Some(&token),
            Some(&a1),
        )
        .await;
        assert_eq!(sa1, 201);

        let a2 = format!(
            r#"{{"operating_unit_id":"{ou_id}","label":"Work","address_line1":"456 Park St","locality":"Bengaluru","administrative_area":"KA","postal_code":"560002","country_code":"IN","is_default":true}}"#
        );
        let (sa2, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/customers/{cust_id}/addresses"),
            Some(&token),
            Some(&a2),
        )
        .await;
        assert_eq!(sa2, 201);

        let def_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM customer_addresses WHERE organization_id = ? AND customer_id = ? AND is_default = TRUE")
            .bind(org_id.as_bytes().as_slice())
            .bind(Uuid::parse_str(&cust_id).unwrap().as_bytes().as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(def_count, 1);
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateMyAddressRequest {
    pub label: String,
    pub address_line1: String,
    pub locality: String,
    pub administrative_area: String,
    pub postal_code: String,
    pub country_code: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub is_default: Option<bool>,
}

async fn resolve_my_customer(
    pool: &sqlx::MySqlPool,
    organization_id: Uuid,
    user_id: Uuid,
) -> Result<(Uuid, Uuid), ApiError> {
    let row = sqlx::query_as::<_, (Vec<u8>, Vec<u8>)>(
        "SELECT id, operating_unit_id FROM customers WHERE organization_id = ? AND user_id = ? AND status = 'active' LIMIT 1"
    )
    .bind(organization_id.as_bytes().as_slice())
    .bind(user_id.as_bytes().as_slice())
    .fetch_optional(pool)
    .await
    .map_err(|_| ApiError::internal())?
    .ok_or_else(ApiError::forbidden)?;

    let cust_id = Uuid::from_slice(&row.0).map_err(|_| ApiError::internal())?;
    let ou_id = Uuid::from_slice(&row.1).map_err(|_| ApiError::internal())?;
    Ok((cust_id, ou_id))
}

async fn create_my_address(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateMyAddressRequest>,
) -> Result<(StatusCode, Json<AddressDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if !is_valid_lat_lng(req.lat, req.lng) || req.label.trim().is_empty() {
        return Err(ApiError::invalid());
    }
    let (customer_id, operating_unit_id) =
        resolve_my_customer(&state.pool, claims.organization_id, claims.sub).await?;
    let id = Uuid::new_v4();
    let is_def = req.is_default.unwrap_or(false);
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    if is_def {
        sqlx::query(
            "SELECT id FROM customer_addresses WHERE organization_id = ? AND customer_id = ? FOR UPDATE"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(customer_id.as_bytes().as_slice())
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;

        sqlx::query(
            "UPDATE customer_addresses SET is_default = FALSE WHERE organization_id = ? AND customer_id = ?"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(customer_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?;
    }

    sqlx::query(
        "INSERT INTO customer_addresses (id, organization_id, operating_unit_id, customer_id, label, address_line1, locality, administrative_area, postal_code, country_code, lat, lng, is_default, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(operating_unit_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .bind(req.label.trim())
    .bind(req.address_line1.trim())
    .bind(req.locality.trim())
    .bind(req.administrative_area.trim())
    .bind(req.postal_code.trim())
    .bind(req.country_code.trim())
    .bind(req.lat)
    .bind(req.lng)
    .bind(is_def)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(AddressDto {
            id,
            customer_id,
            label: req.label.trim().to_string(),
            address_line1: req.address_line1.trim().to_string(),
            locality: req.locality.trim().to_string(),
            administrative_area: req.administrative_area.trim().to_string(),
            postal_code: req.postal_code.trim().to_string(),
            country_code: req.country_code.trim().to_string(),
            is_default: is_def,
        }),
    ))
}

async fn update_my_address(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(addr_id): Path<Uuid>,
    Json(req): Json<CreateMyAddressRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if !is_valid_lat_lng(req.lat, req.lng) {
        return Err(ApiError::invalid());
    }
    let (customer_id, _) =
        resolve_my_customer(&state.pool, claims.organization_id, claims.sub).await?;
    let res = sqlx::query(
        "UPDATE customer_addresses SET label = ?, address_line1 = ?, locality = ?, administrative_area = ?, postal_code = ?, country_code = ?, lat = ?, lng = ?, version = version + 1 WHERE organization_id = ? AND customer_id = ? AND id = ? AND status = 'active'"
    )
    .bind(req.label.trim())
    .bind(req.address_line1.trim())
    .bind(req.locality.trim())
    .bind(req.administrative_area.trim())
    .bind(req.postal_code.trim())
    .bind(req.country_code.trim())
    .bind(req.lat)
    .bind(req.lng)
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .bind(addr_id.as_bytes().as_slice())
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::invalid())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn delete_my_address(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(addr_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let (customer_id, _) =
        resolve_my_customer(&state.pool, claims.organization_id, claims.sub).await?;
    let res = sqlx::query(
        "UPDATE customer_addresses SET status = 'inactive', is_default = FALSE, version = version + 1 WHERE organization_id = ? AND customer_id = ? AND id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .bind(addr_id.as_bytes().as_slice())
    .execute(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn set_my_default_address(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(addr_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let (customer_id, _) =
        resolve_my_customer(&state.pool, claims.organization_id, claims.sub).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    sqlx::query(
        "SELECT id FROM customer_addresses WHERE organization_id = ? AND customer_id = ? FOR UPDATE"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    sqlx::query(
        "UPDATE customer_addresses SET is_default = FALSE WHERE organization_id = ? AND customer_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    let res = sqlx::query(
        "UPDATE customer_addresses SET is_default = TRUE WHERE organization_id = ? AND customer_id = ? AND id = ? AND status = 'active'"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(customer_id.as_bytes().as_slice())
    .bind(addr_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}
