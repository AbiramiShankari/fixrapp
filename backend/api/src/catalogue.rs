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
pub struct CategoryDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub name: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub operating_unit_id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct ServiceDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub category_id: Uuid,
    pub code: String,
    pub name: String,
    pub base_price: String,
    pub currency: String,
    pub tax_pricing_mode: String,
    pub status: String,
    pub published: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateServiceRequest {
    pub operating_unit_id: Uuid,
    pub category_id: Uuid,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub base_price: String,
    pub currency: String,
    pub tax_pricing_mode: String,
    pub status: Option<String>,
    pub published: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ServiceAreaDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub postal_code_prefix: String,
    pub locality: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateServiceAreaRequest {
    pub operating_unit_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub postal_code_prefix: String,
    pub locality: String,
}

#[derive(Debug, Deserialize)]
pub struct DiscoveryQuery {
    pub operating_unit_id: Uuid,
    pub postal_code: Option<String>,
}

pub fn is_valid_decimal_price(price: &str) -> bool {
    let trimmed = price.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return false;
    }
    trimmed.parse::<f64>().is_ok_and(|v| v >= 0.0)
}

pub fn matches_postal_prefix(prefix: &str, postal_code: &str) -> bool {
    let p = prefix.trim().to_ascii_uppercase();
    let c = postal_code.trim().to_ascii_uppercase();
    !p.is_empty() && c.starts_with(&p)
}

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route(
            "/api/v1/catalogue/categories",
            get(list_categories).post(create_category),
        )
        .route(
            "/api/v1/catalogue/services",
            get(list_services).post(create_service),
        )
        .route(
            "/api/v1/catalogue/services/{service_id}",
            patch(update_service),
        )
        .route(
            "/api/v1/catalogue/services/{service_id}/addons",
            get(list_addons).post(create_addon),
        )
        .route("/api/v1/catalogue/addons/{addon_id}", patch(update_addon))
        .route("/api/v1/catalogue/areas", get(list_areas).post(create_area))
        .route("/api/v1/discovery/services", get(discover_services))
        .route("/api/v1/discovery/areas", get(discover_areas))
        .with_state(state)
}

async fn record_catalogue_audit_tx(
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

async fn list_categories(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CategoryDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, String, String)>(
        "SELECT id, organization_id, operating_unit_id, name, status FROM service_categories WHERE organization_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(CategoryDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    name: r.3,
                    status: r.4,
                })
            })
            .collect(),
    ))
}

async fn create_category(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateCategoryRequest>,
) -> Result<(StatusCode, Json<CategoryDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.name.trim().is_empty() {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO service_categories (id, organization_id, operating_unit_id, name, status) VALUES (?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.name.trim())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_catalogue_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "catalogue.category.created",
        "service_category",
        id,
        serde_json::json!({ "operating_unit_id": req.operating_unit_id, "name": req.name.trim() }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(CategoryDto {
            id,
            organization_id: claims.organization_id,
            operating_unit_id: req.operating_unit_id,
            name: req.name.trim().to_string(),
            status: "active".to_string(),
        }),
    ))
}

async fn list_services(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ServiceDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, String, String, String, bool)>(
        "SELECT id, organization_id, operating_unit_id, category_id, code, name, CAST(base_price AS CHAR), currency, tax_pricing_mode, status, published FROM catalogue_services WHERE organization_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(ServiceDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    category_id: Uuid::from_slice(&r.3).ok()?,
                    code: r.4,
                    name: r.5,
                    base_price: r.6,
                    currency: r.7,
                    tax_pricing_mode: r.8,
                    status: r.9,
                    published: r.10,
                })
            })
            .collect(),
    ))
}

async fn create_service(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateServiceRequest>,
) -> Result<(StatusCode, Json<ServiceDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if !is_valid_decimal_price(&req.base_price) {
        return Err(ApiError::invalid());
    }
    let unit_currency: Option<String> = sqlx::query_scalar(
        "SELECT base_currency FROM operating_units WHERE organization_id = ? AND id = ?",
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    if unit_currency.as_deref() != Some(req.currency.as_str()) {
        return Err(ApiError::invalid());
    }

    let id = Uuid::new_v4();
    let status = req.status.unwrap_or_else(|| "draft".to_string());
    let published = req.published.unwrap_or(false);
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO catalogue_services (id, organization_id, operating_unit_id, category_id, code, name, description, base_price, currency, tax_pricing_mode, status, published) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.category_id.as_bytes().as_slice())
    .bind(req.code.trim())
    .bind(req.name.trim())
    .bind(&req.description)
    .bind(req.base_price.trim())
    .bind(&req.currency)
    .bind(&req.tax_pricing_mode)
    .bind(&status)
    .bind(published)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_catalogue_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "catalogue.service.created",
        "catalogue_service",
        id,
        serde_json::json!({ "operating_unit_id": req.operating_unit_id, "code": req.code.trim(), "currency": req.currency }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(ServiceDto {
            id,
            organization_id: claims.organization_id,
            operating_unit_id: req.operating_unit_id,
            category_id: req.category_id,
            code: req.code.trim().to_string(),
            name: req.name.trim().to_string(),
            base_price: req.base_price.trim().to_string(),
            currency: req.currency,
            tax_pricing_mode: req.tax_pricing_mode,
            status,
            published,
        }),
    ))
}

async fn list_areas(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ServiceAreaDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Option<Vec<u8>>, String, String, String)>(
        "SELECT id, organization_id, operating_unit_id, branch_id, postal_code_prefix, locality, status FROM service_areas WHERE organization_id = ? ORDER BY postal_code_prefix ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(ServiceAreaDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    branch_id: r.3.and_then(|b| Uuid::from_slice(&b).ok()),
                    postal_code_prefix: r.4,
                    locality: r.5,
                    status: r.6,
                })
            })
            .collect(),
    ))
}

async fn create_area(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateServiceAreaRequest>,
) -> Result<(StatusCode, Json<ServiceAreaDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.postal_code_prefix.trim().is_empty() || req.locality.trim().is_empty() {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO service_areas (id, organization_id, operating_unit_id, branch_id, postal_code_prefix, locality, status) VALUES (?, ?, ?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.branch_id.map(|b| b.as_bytes().to_vec()))
    .bind(req.postal_code_prefix.trim())
    .bind(req.locality.trim())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_catalogue_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "catalogue.area.created",
        "service_area",
        id,
        serde_json::json!({ "operating_unit_id": req.operating_unit_id, "postal_code_prefix": req.postal_code_prefix.trim() }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(ServiceAreaDto {
            id,
            organization_id: claims.organization_id,
            operating_unit_id: req.operating_unit_id,
            branch_id: req.branch_id,
            postal_code_prefix: req.postal_code_prefix.trim().to_string(),
            locality: req.locality.trim().to_string(),
            status: "active".to_string(),
        }),
    ))
}

async fn discover_services(
    State(state): State<SecurityState>,
    Query(q): Query<DiscoveryQuery>,
) -> Result<Json<Vec<ServiceDto>>, ApiError> {
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, String, String, String, bool)>(
        "SELECT id, organization_id, operating_unit_id, category_id, code, name, CAST(base_price AS CHAR), currency, tax_pricing_mode, status, published FROM catalogue_services WHERE operating_unit_id = ? AND status = 'active' AND published = TRUE ORDER BY name ASC"
    )
    .bind(q.operating_unit_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(ServiceDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    category_id: Uuid::from_slice(&r.3).ok()?,
                    code: r.4,
                    name: r.5,
                    base_price: r.6,
                    currency: r.7,
                    tax_pricing_mode: r.8,
                    status: r.9,
                    published: r.10,
                })
            })
            .collect(),
    ))
}

async fn discover_areas(
    State(state): State<SecurityState>,
    Query(q): Query<DiscoveryQuery>,
) -> Result<Json<Vec<ServiceAreaDto>>, ApiError> {
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Option<Vec<u8>>, String, String, String)>(
        "SELECT id, organization_id, operating_unit_id, branch_id, postal_code_prefix, locality, status FROM service_areas WHERE operating_unit_id = ? AND status = 'active' ORDER BY postal_code_prefix ASC"
    )
    .bind(q.operating_unit_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let mut areas: Vec<ServiceAreaDto> = rows
        .into_iter()
        .filter_map(|r| {
            Some(ServiceAreaDto {
                id: Uuid::from_slice(&r.0).ok()?,
                organization_id: Uuid::from_slice(&r.1).ok()?,
                operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                branch_id: r.3.and_then(|b| Uuid::from_slice(&b).ok()),
                postal_code_prefix: r.4,
                locality: r.5,
                status: r.6,
            })
        })
        .collect();

    if let Some(postal) = q.postal_code.as_deref() {
        areas.retain(|a| matches_postal_prefix(&a.postal_code_prefix, postal));
    }

    Ok(Json(areas))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_and_postal_prefix_validation() {
        assert!(is_valid_decimal_price("499.00"));
        assert!(!is_valid_decimal_price("-10.00"));
        assert!(!is_valid_decimal_price(""));
        assert!(matches_postal_prefix("560", "560001"));
        assert!(!matches_postal_prefix("560", "110001"));
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateServiceRequest {
    pub name: Option<String>,
    pub base_price: Option<String>,
    pub status: Option<String>,
    pub published: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AddonDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub service_id: Uuid,
    pub name: String,
    pub price: String,
    pub currency: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateAddonRequest {
    pub operating_unit_id: Uuid,
    pub name: String,
    pub price: String,
    pub currency: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAddonRequest {
    pub name: Option<String>,
    pub price: Option<String>,
    pub status: Option<String>,
}

async fn update_service(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(service_id): Path<Uuid>,
    Json(req): Json<UpdateServiceRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if let Some(ref p) = req.base_price {
        if !is_valid_decimal_price(p) {
            return Err(ApiError::invalid());
        }
    }
    if let Some(ref s) = req.status {
        if s != "draft" && s != "active" && s != "inactive" {
            return Err(ApiError::invalid());
        }
    }

    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let res = sqlx::query(
        "UPDATE catalogue_services SET name = COALESCE(?, name), base_price = COALESCE(?, base_price), status = COALESCE(?, status), published = COALESCE(?, published), version = version + 1 WHERE organization_id = ? AND id = ?"
    )
    .bind(req.name.as_deref())
    .bind(req.base_price.as_deref())
    .bind(req.status.as_deref())
    .bind(req.published)
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(service_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }

    record_catalogue_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "catalogue.service.updated",
        "catalogue_service",
        service_id,
        serde_json::json!({ "status": req.status, "published": req.published }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_addons(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(service_id): Path<Uuid>,
) -> Result<Json<Vec<AddonDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, String)>(
        "SELECT id, organization_id, operating_unit_id, service_id, name, CAST(price AS CHAR), currency, status FROM service_addons WHERE organization_id = ? AND service_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(service_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                Some(AddonDto {
                    id: Uuid::from_slice(&r.0).ok()?,
                    organization_id: Uuid::from_slice(&r.1).ok()?,
                    operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                    service_id: Uuid::from_slice(&r.3).ok()?,
                    name: r.4,
                    price: r.5,
                    currency: r.6,
                    status: r.7,
                })
            })
            .collect(),
    ))
}

async fn create_addon(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(service_id): Path<Uuid>,
    Json(req): Json<CreateAddonRequest>,
) -> Result<(StatusCode, Json<AddonDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if !is_valid_decimal_price(&req.price) || req.name.trim().is_empty() {
        return Err(ApiError::invalid());
    }
    let svc_currency: Option<String> = sqlx::query_scalar(
        "SELECT currency FROM catalogue_services WHERE organization_id = ? AND operating_unit_id = ? AND id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(service_id.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    if svc_currency.as_deref() != Some(req.currency.as_str()) {
        return Err(ApiError::invalid());
    }

    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO service_addons (id, organization_id, operating_unit_id, service_id, name, price, currency, status) VALUES (?, ?, ?, ?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(service_id.as_bytes().as_slice())
    .bind(req.name.trim())
    .bind(req.price.trim())
    .bind(&req.currency)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_catalogue_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "catalogue.addon.created",
        "service_addon",
        id,
        serde_json::json!({ "service_id": service_id, "currency": req.currency }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(AddonDto {
            id,
            organization_id: claims.organization_id,
            operating_unit_id: req.operating_unit_id,
            service_id,
            name: req.name.trim().to_string(),
            price: req.price.trim().to_string(),
            currency: req.currency,
            status: "active".to_string(),
        }),
    ))
}

async fn update_addon(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(addon_id): Path<Uuid>,
    Json(req): Json<UpdateAddonRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if let Some(ref p) = req.price {
        if !is_valid_decimal_price(p) {
            return Err(ApiError::invalid());
        }
    }
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let res = sqlx::query(
        "UPDATE service_addons SET name = COALESCE(?, name), price = COALESCE(?, price), status = COALESCE(?, status) WHERE organization_id = ? AND id = ?"
    )
    .bind(req.name.as_deref())
    .bind(req.price.as_deref())
    .bind(req.status.as_deref())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(addon_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    if res.rows_affected() == 0 {
        return Err(ApiError::invalid());
    }

    record_catalogue_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "catalogue.addon.updated",
        "service_addon",
        addon_id,
        serde_json::json!({ "status": req.status }),
    )
    .await
    .map_err(|_| ApiError::internal())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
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
    #[ignore = "requires the verified fixr_test database with migration 0006"]
    async fn catalogue_and_addons_integration() {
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
            .bind(format!("Cat Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Cat User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("cat-{}@example.com", &user_id.to_string()[..8]))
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
        sqlx::query("INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, 'Cat Unit', 'IN', 'INR', 'Asia/Kolkata', 'en-IN', 'inclusive', 'in_default', 'IN', 'active')")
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

        // 1. Create category
        let cat_body = format!(r#"{{"operating_unit_id":"{ou_id}","name":"Plumbing"}}"#);
        let (st_cat, cat_resp) = send_http(
            addr,
            "POST",
            "/api/v1/catalogue/categories",
            Some(&token),
            Some(&cat_body),
        )
        .await;
        assert_eq!(st_cat, 201);
        let cat_id = serde_json::from_str::<serde_json::Value>(&cat_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        // 2. Create draft service -> hidden from discovery
        let svc_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","category_id":"{cat_id}","code":"PLM-01","name":"Pipe Fix","base_price":"499.00","currency":"INR","tax_pricing_mode":"inclusive"}}"#
        );
        let (st_svc, svc_resp) = send_http(
            addr,
            "POST",
            "/api/v1/catalogue/services",
            Some(&token),
            Some(&svc_body),
        )
        .await;
        assert_eq!(st_svc, 201);
        let svc_id = serde_json::from_str::<serde_json::Value>(&svc_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        let (st_disc1, disc1_body) = send_http(
            addr,
            "GET",
            &format!("/api/v1/discovery/services?operating_unit_id={ou_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(st_disc1, 200);
        assert!(!disc1_body.contains("PLM-01"));

        // 3. Activate & publish service -> visible in discovery
        let (st_upd, _) = send_http(
            addr,
            "PATCH",
            &format!("/api/v1/catalogue/services/{svc_id}"),
            Some(&token),
            Some(r#"{"status":"active","published":true}"#),
        )
        .await;
        assert_eq!(st_upd, 204);

        let (st_disc2, disc2_body) = send_http(
            addr,
            "GET",
            &format!("/api/v1/discovery/services?operating_unit_id={ou_id}"),
            None,
            None,
        )
        .await;
        assert_eq!(st_disc2, 200);
        assert!(disc2_body.contains("PLM-01"));

        // 4. Create & update add-on + currency mismatch rejected
        let bad_addon = format!(
            r#"{{"operating_unit_id":"{ou_id}","name":"Extra","price":"10.00","currency":"USD"}}"#
        );
        let (st_bad, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/catalogue/services/{svc_id}/addons"),
            Some(&token),
            Some(&bad_addon),
        )
        .await;
        assert_eq!(st_bad, 422);

        let ok_addon = format!(
            r#"{{"operating_unit_id":"{ou_id}","name":"Valve","price":"150.00","currency":"INR"}}"#
        );
        let (st_add, add_resp) = send_http(
            addr,
            "POST",
            &format!("/api/v1/catalogue/services/{svc_id}/addons"),
            Some(&token),
            Some(&ok_addon),
        )
        .await;
        assert_eq!(st_add, 201);
        let addon_id = serde_json::from_str::<serde_json::Value>(&add_resp).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        let (st_add_upd, _) = send_http(
            addr,
            "PATCH",
            &format!("/api/v1/catalogue/addons/{addon_id}"),
            Some(&token),
            Some(r#"{"status":"inactive"}"#),
        )
        .await;
        assert_eq!(st_add_upd, 204);
    }
}
