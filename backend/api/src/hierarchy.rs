use sqlx::{Executor, MySql, MySqlPool};
use uuid::Uuid;

/// Resolves branch access from canonical database grants. Legacy JWT/role JSON
/// permissions and group membership are intentionally insufficient.
#[allow(dead_code)]
pub(crate) async fn has_branch_permission(
    pool: &MySqlPool,
    organization_id: Uuid,
    user_id: Uuid,
    branch_id: Uuid,
    permission: &str,
) -> Result<bool, sqlx::Error> {
    has_branch_permission_with(pool, organization_id, user_id, branch_id, permission).await
}

#[cfg_attr(not(test), allow(dead_code))]
async fn has_branch_permission_with<'e, E>(
    executor: E,
    organization_id: Uuid,
    user_id: Uuid,
    branch_id: Uuid,
    permission: &str,
) -> Result<bool, sqlx::Error>
where
    E: Executor<'e, Database = MySql>,
{
    sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS(
          SELECT 1
          FROM user_operating_unit_memberships AS membership
          JOIN branches AS branch
            ON branch.organization_id = membership.organization_id
           AND branch.operating_unit_id = membership.operating_unit_id
           AND branch.id = ?
           AND branch.status = 'active'
          JOIN role_permissions AS role_permission
            ON role_permission.organization_id = membership.organization_id
           AND role_permission.role_id = membership.role_id
           AND role_permission.permission_code = ?
          JOIN permissions AS permission
            ON permission.code = role_permission.permission_code
           AND permission.status = 'active'
          LEFT JOIN membership_branch_scopes AS branch_scope
            ON branch_scope.organization_id = membership.organization_id
           AND branch_scope.operating_unit_id = membership.operating_unit_id
           AND branch_scope.membership_id = membership.id
           AND branch_scope.branch_id = branch.id
          WHERE membership.organization_id = ?
            AND membership.user_id = ?
            AND membership.status = 'active'
            AND (
              membership.scope_mode = 'all_branches'
              OR (
                membership.scope_mode = 'selected_branches'
                AND branch_scope.branch_id IS NOT NULL
              )
            )
        )
        "#,
    )
    .bind(branch_id)
    .bind(permission)
    .bind(organization_id)
    .bind(user_id)
    .fetch_one(executor)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{migrated_test_pool, unique_test_email};

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0004"]
    async fn branch_authorization_and_backfill_recovery_are_fail_closed() {
        let pool = migrated_test_pool().await;
        let mut transaction = pool.begin().await.expect("transaction must begin");

        let organization_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let unit_id = Uuid::new_v4();
        let allowed_branch_id = Uuid::new_v4();
        let denied_branch_id = Uuid::new_v4();
        let membership_id = Uuid::new_v4();
        let email = unique_test_email("phase2-hierarchy");

        sqlx::query("INSERT INTO organizations (id,name) VALUES (?,?)")
            .bind(organization_id)
            .bind("Phase 2 synthetic rehearsal")
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id,organization_id,name,permissions) VALUES (?,?,?,JSON_ARRAY('*'))")
            .bind(role_id)
            .bind(organization_id)
            .bind("Legacy wildcard quarantine fixture")
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id,organization_id,role_id,name,email,status) VALUES (?,?,?,?,?,'active')")
            .bind(user_id)
            .bind(organization_id)
            .bind(role_id)
            .bind("Explicit bootstrap user")
            .bind(email)
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query("INSERT INTO operating_units (id,organization_id,code,name,country_code,base_currency,timezone,locale,tax_pricing_mode,address_policy_key,phone_region) VALUES (?,?,?,?,?,?,?,?,?,?,?)")
            .bind(unit_id)
            .bind(organization_id)
            .bind("IN-TEST")
            .bind("India synthetic unit")
            .bind("IN")
            .bind("INR")
            .bind("Asia/Kolkata")
            .bind("en-IN")
            .bind("exclusive")
            .bind("in-v1")
            .bind("IN")
            .execute(&mut *transaction)
            .await
            .unwrap();
        for (id, code) in [(allowed_branch_id, "ALLOWED"), (denied_branch_id, "DENIED")] {
            sqlx::query("INSERT INTO branches (id,organization_id,operating_unit_id,code,name,address_line1,locality,administrative_area,postal_code) VALUES (?,?,?,?,?,?,?,?,?)")
                .bind(id)
                .bind(organization_id)
                .bind(unit_id)
                .bind(code)
                .bind(code)
                .bind("1 Test Road")
                .bind("Chennai")
                .bind("Tamil Nadu")
                .bind("600001")
                .execute(&mut *transaction)
                .await
                .unwrap();
        }

        // Legacy wildcard authority and group identity do not grant new access.
        assert!(
            !has_branch_permission_with(
                &mut *transaction,
                organization_id,
                user_id,
                allowed_branch_id,
                "branches.read"
            )
            .await
            .unwrap()
        );

        sqlx::query("INSERT INTO role_permissions (organization_id,role_id,permission_code,can_delegate,granted_by) VALUES (?,?,?,FALSE,?)")
            .bind(organization_id)
            .bind(role_id)
            .bind("branches.read")
            .bind(user_id)
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query("INSERT INTO user_operating_unit_memberships (id,organization_id,operating_unit_id,user_id,role_id,scope_mode,granted_by) VALUES (?,?,?,?,?,'selected_branches',?)")
            .bind(membership_id)
            .bind(organization_id)
            .bind(unit_id)
            .bind(user_id)
            .bind(role_id)
            .bind(user_id)
            .execute(&mut *transaction)
            .await
            .unwrap();

        let cross_tenant_membership = sqlx::query("INSERT INTO user_operating_unit_memberships (id,organization_id,operating_unit_id,user_id,role_id,scope_mode) VALUES (?,?,?,?,?,'all_branches')")
            .bind(Uuid::new_v4())
            .bind(Uuid::new_v4())
            .bind(unit_id)
            .bind(user_id)
            .bind(role_id)
            .execute(&mut *transaction)
            .await;
        assert!(cross_tenant_membership.is_err());

        // Empty selected scope fails closed.
        assert!(
            !has_branch_permission_with(
                &mut *transaction,
                organization_id,
                user_id,
                allowed_branch_id,
                "branches.read"
            )
            .await
            .unwrap()
        );

        sqlx::query("INSERT INTO membership_branch_scopes (organization_id,operating_unit_id,membership_id,branch_id,granted_by) VALUES (?,?,?,?,?)")
            .bind(organization_id)
            .bind(unit_id)
            .bind(membership_id)
            .bind(allowed_branch_id)
            .bind(user_id)
            .execute(&mut *transaction)
            .await
            .unwrap();

        let cross_unit_scope = sqlx::query("INSERT INTO membership_branch_scopes (organization_id,operating_unit_id,membership_id,branch_id) VALUES (?,?,?,?)")
            .bind(organization_id)
            .bind(Uuid::new_v4())
            .bind(membership_id)
            .bind(denied_branch_id)
            .execute(&mut *transaction)
            .await;
        assert!(cross_unit_scope.is_err());

        let bootstrap_run_id = Uuid::new_v4();
        let manifest_checksum = [7_u8; 32];
        sqlx::query("INSERT INTO operating_unit_bootstrap_runs (id,organization_id,manifest_checksum,status,started_by,metadata) VALUES (?,?,?,'applying',?,JSON_OBJECT('fixture',TRUE))")
            .bind(bootstrap_run_id)
            .bind(organization_id)
            .bind(manifest_checksum.as_slice())
            .bind(user_id)
            .execute(&mut *transaction)
            .await
            .unwrap();
        let duplicate_manifest = sqlx::query("INSERT INTO operating_unit_bootstrap_runs (id,organization_id,manifest_checksum,status,started_by,metadata) VALUES (?,?,?,'applying',?,JSON_OBJECT('fixture',TRUE))")
            .bind(Uuid::new_v4())
            .bind(organization_id)
            .bind(manifest_checksum.as_slice())
            .bind(user_id)
            .execute(&mut *transaction)
            .await;
        assert!(duplicate_manifest.is_err());

        // Transactional fixture proves allowed, denied, and wrong-tenant behavior.
        assert!(
            has_branch_permission_with(
                &mut *transaction,
                organization_id,
                user_id,
                allowed_branch_id,
                "branches.read"
            )
            .await
            .unwrap()
        );
        assert!(
            !has_branch_permission_with(
                &mut *transaction,
                organization_id,
                user_id,
                denied_branch_id,
                "branches.read"
            )
            .await
            .unwrap()
        );
        assert!(
            !has_branch_permission_with(
                &mut *transaction,
                Uuid::new_v4(),
                user_id,
                allowed_branch_id,
                "branches.read"
            )
            .await
            .unwrap()
        );

        transaction
            .rollback()
            .await
            .expect("synthetic rehearsal must roll back");

        let persisted_fixture: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM organizations WHERE id = ?")
                .bind(organization_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            persisted_fixture, 0,
            "interrupted synthetic backfill must leave no partial data"
        );
    }
}

// --- Milestone 2.2 Protected Hierarchy HTTP APIs ---

use crate::{
    error::ApiError,
    security::{SecurityState, authenticate},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct OperatingUnitDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub code: String,
    pub name: String,
    pub country_code: String,
    pub base_currency: String,
    pub timezone: String,
    pub locale: String,
    pub tax_policy_key: Option<String>,
    pub tax_pricing_mode: String,
    pub address_policy_key: String,
    pub phone_region: String,
    pub status: String,
    pub version: u64,
}

#[derive(Debug, Deserialize)]
pub struct CreateOperatingUnitRequest {
    pub code: String,
    pub name: String,
    pub country_code: String,
    pub base_currency: String,
    pub timezone: String,
    pub locale: String,
    pub tax_policy_key: Option<String>,
    pub tax_pricing_mode: String,
    pub address_policy_key: String,
    pub phone_region: String,
}

#[derive(Debug, Serialize)]
pub struct BranchDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub code: String,
    pub name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub version: u64,
}

#[derive(Debug, Deserialize)]
pub struct CreateBranchRequest {
    pub code: String,
    pub name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PermissionDto {
    pub code: String,
    pub module: String,
    pub action: String,
    pub description: String,
    pub delegable: bool,
    pub status: String,
}

pub fn router(state: SecurityState) -> Router {
    Router::new()
        .route(
            "/api/v1/hierarchy/context/select",
            axum::routing::post(select_context),
        )
        .route(
            "/api/v1/hierarchy/operating-units",
            get(list_operating_units).post(create_operating_unit),
        )
        .route(
            "/api/v1/hierarchy/operating-units/{unit_id}/branches",
            get(list_branches).post(create_branch),
        )
        .route(
            "/api/v1/hierarchy/memberships",
            get(list_memberships).post(grant_membership),
        )
        .route(
            "/api/v1/hierarchy/memberships/{membership_id}/branch-scopes",
            axum::routing::put(replace_branch_scopes),
        )
        .route(
            "/api/v1/hierarchy/roles/{role_id}/permissions",
            axum::routing::post(assign_role_permissions),
        )
        .route("/api/v1/hierarchy/permissions", get(list_permissions))
        .with_state(state)
}

async fn list_operating_units(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<OperatingUnitDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, String, String, String, String, String, String, Option<String>, String, String, String, String, u64)>(
        "SELECT id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_policy_key, tax_pricing_mode, address_policy_key, phone_region, status, version FROM operating_units WHERE organization_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let units = rows
        .into_iter()
        .filter_map(|r| {
            Some(OperatingUnitDto {
                id: Uuid::from_slice(&r.0).ok()?,
                organization_id: Uuid::from_slice(&r.1).ok()?,
                code: r.2,
                name: r.3,
                country_code: r.4,
                base_currency: r.5,
                timezone: r.6,
                locale: r.7,
                tax_policy_key: r.8,
                tax_pricing_mode: r.9,
                address_policy_key: r.10,
                phone_region: r.11,
                status: r.12,
                version: r.13,
            })
        })
        .collect();

    Ok(Json(units))
}

async fn create_operating_unit(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<CreateOperatingUnitRequest>,
) -> Result<(StatusCode, Json<OperatingUnitDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if !fixr_domain::organizations::validate_initial_market(&req.country_code, &req.base_currency) {
        return Err(ApiError::invalid());
    }
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO operating_units (id, organization_id, code, name, country_code, base_currency, timezone, locale, tax_policy_key, tax_pricing_mode, address_policy_key, phone_region, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(&req.code)
    .bind(&req.name)
    .bind(&req.country_code)
    .bind(&req.base_currency)
    .bind(&req.timezone)
    .bind(&req.locale)
    .bind(&req.tax_policy_key)
    .bind(&req.tax_pricing_mode)
    .bind(&req.address_policy_key)
    .bind(&req.phone_region)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        eprintln!("grant_membership insert error: {e}");
        ApiError::invalid()
    })?;

    record_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "hierarchy.operating_unit.created",
        "operating_unit",
        id,
        serde_json::json!({ "code": req.code, "country_code": req.country_code, "base_currency": req.base_currency }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(OperatingUnitDto {
            id,
            organization_id: claims.organization_id,
            code: req.code,
            name: req.name,
            country_code: req.country_code,
            base_currency: req.base_currency,
            timezone: req.timezone,
            locale: req.locale,
            tax_policy_key: req.tax_policy_key,
            tax_pricing_mode: req.tax_pricing_mode,
            address_policy_key: req.address_policy_key,
            phone_region: req.phone_region,
            status: "active".to_string(),
            version: 1,
        }),
    ))
}

async fn list_branches(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(unit_id): Path<Uuid>,
) -> Result<Json<Vec<BranchDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, Option<String>, Option<String>, String, u64)>(
        "SELECT id, organization_id, operating_unit_id, code, name, address_line1, phone, email, status, version FROM branches WHERE organization_id = ? AND operating_unit_id = ? ORDER BY name ASC"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(unit_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let branches = rows
        .into_iter()
        .filter_map(|r| {
            Some(BranchDto {
                id: Uuid::from_slice(&r.0).ok()?,
                organization_id: Uuid::from_slice(&r.1).ok()?,
                operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                code: r.3,
                name: r.4,
                address: Some(r.5),
                phone: r.6,
                email: r.7,
                status: r.8,
                version: r.9,
            })
        })
        .collect();

    Ok(Json(branches))
}

async fn create_branch(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(unit_id): Path<Uuid>,
    Json(req): Json<CreateBranchRequest>,
) -> Result<(StatusCode, Json<BranchDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    let addr1 = req.address.as_deref().unwrap_or("N/A");
    sqlx::query(
        "INSERT INTO branches (id, organization_id, operating_unit_id, code, name, address_line1, locality, administrative_area, postal_code, phone, email, status) VALUES (?, ?, ?, ?, ?, ?, 'N/A', 'N/A', '000000', ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(unit_id.as_bytes().as_slice())
    .bind(&req.code)
    .bind(&req.name)
    .bind(addr1)
    .bind(&req.phone)
    .bind(&req.email)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::invalid())?;

    record_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "hierarchy.branch.created",
        "branch",
        id,
        serde_json::json!({ "operating_unit_id": unit_id, "code": req.code }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(BranchDto {
            id,
            organization_id: claims.organization_id,
            operating_unit_id: unit_id,
            code: req.code,
            name: req.name,
            address: req.address,
            phone: req.phone,
            email: req.email,
            status: "active".to_string(),
            version: 1,
        }),
    ))
}

async fn list_permissions(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PermissionDto>>, ApiError> {
    let _claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (String, String, String, String, bool, String)>(
        "SELECT code, module, action, description, delegable, status FROM permissions ORDER BY code ASC"
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let perms = rows
        .into_iter()
        .map(|r| PermissionDto {
            code: r.0,
            module: r.1,
            action: r.2,
            description: r.3,
            delegable: r.4,
            status: r.5,
        })
        .collect();

    Ok(Json(perms))
}

#[derive(Debug, Deserialize)]
pub struct SelectContextRequest {
    pub operating_unit_id: Uuid,
    pub branch_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct ContextDto {
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub branch_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct MembershipDto {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub operating_unit_id: Uuid,
    pub user_id: Uuid,
    pub role_id: Uuid,
    pub scope_mode: String,
    pub status: String,
    pub version: u64,
}

#[derive(Debug, Deserialize)]
pub struct GrantMembershipRequest {
    pub operating_unit_id: Uuid,
    pub user_id: Uuid,
    pub role_id: Uuid,
    pub scope_mode: String,
    pub branch_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct ReplaceBranchScopesRequest {
    pub operating_unit_id: Uuid,
    pub branch_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct AssignRolePermissionsRequest {
    pub permission_codes: Vec<String>,
}

async fn select_context(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<SelectContextRequest>,
) -> Result<Json<ContextDto>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let active_membership = sqlx::query_scalar::<_, i32>(
        "SELECT 1 FROM user_operating_unit_memberships WHERE organization_id = ? AND operating_unit_id = ? AND user_id = ? AND status = 'active' LIMIT 1"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(claims.sub.as_bytes().as_slice())
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?
    .is_some();

    if !active_membership {
        return Err(ApiError::forbidden());
    }

    if let Some(branch_id) = req.branch_id {
        let branch_ok = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT EXISTS(
              SELECT 1 FROM user_operating_unit_memberships m
              JOIN branches b ON b.organization_id = m.organization_id AND b.operating_unit_id = m.operating_unit_id AND b.id = ? AND b.status = 'active'
              LEFT JOIN membership_branch_scopes s ON s.organization_id = m.organization_id AND s.operating_unit_id = m.operating_unit_id AND s.membership_id = m.id AND s.branch_id = b.id
              WHERE m.organization_id = ? AND m.operating_unit_id = ? AND m.user_id = ? AND m.status = 'active'
                AND (m.scope_mode = 'all_branches' OR (m.scope_mode = 'selected_branches' AND s.branch_id IS NOT NULL))
            )
            "#
        )
        .bind(branch_id.as_bytes().as_slice())
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(req.operating_unit_id.as_bytes().as_slice())
        .bind(claims.sub.as_bytes().as_slice())
        .fetch_one(&state.pool)
        .await
        .map_err(|_| ApiError::internal())?;

        if !branch_ok {
            return Err(ApiError::forbidden());
        }
    }

    Ok(Json(ContextDto {
        organization_id: claims.organization_id,
        operating_unit_id: req.operating_unit_id,
        branch_id: req.branch_id,
    }))
}

async fn list_memberships(
    State(state): State<SecurityState>,
    headers: HeaderMap,
) -> Result<Json<Vec<MembershipDto>>, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let rows = sqlx::query_as::<_, (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, String, String, u64)>(
        "SELECT id, organization_id, operating_unit_id, user_id, role_id, scope_mode, status, version FROM user_operating_unit_memberships WHERE organization_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .fetch_all(&state.pool)
    .await
    .map_err(|_| ApiError::internal())?;

    let items = rows
        .into_iter()
        .filter_map(|r| {
            Some(MembershipDto {
                id: Uuid::from_slice(&r.0).ok()?,
                organization_id: Uuid::from_slice(&r.1).ok()?,
                operating_unit_id: Uuid::from_slice(&r.2).ok()?,
                user_id: Uuid::from_slice(&r.3).ok()?,
                role_id: Uuid::from_slice(&r.4).ok()?,
                scope_mode: r.5,
                status: r.6,
                version: r.7,
            })
        })
        .collect();

    Ok(Json(items))
}

async fn grant_membership(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Json(req): Json<GrantMembershipRequest>,
) -> Result<(StatusCode, Json<MembershipDto>), ApiError> {
    let claims = authenticate(&state, &headers).await?;
    if req.scope_mode != "all_branches" && req.scope_mode != "selected_branches" {
        return Err(ApiError::invalid());
    }

    let id = Uuid::new_v4();
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "INSERT INTO user_operating_unit_memberships (id, organization_id, operating_unit_id, user_id, role_id, scope_mode, status) VALUES (?, ?, ?, ?, ?, ?, 'active')"
    )
    .bind(id.as_bytes().as_slice())
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(req.user_id.as_bytes().as_slice())
    .bind(req.role_id.as_bytes().as_slice())
    .bind(&req.scope_mode)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        eprintln!("grant_membership insert error: {e}");
        ApiError::invalid()
    })?;

    if req.scope_mode == "selected_branches" {
        if let Some(branch_ids) = &req.branch_ids {
            for branch_id in branch_ids {
                sqlx::query(
                    "INSERT INTO membership_branch_scopes (organization_id, operating_unit_id, membership_id, branch_id) VALUES (?, ?, ?, ?)"
                )
                .bind(claims.organization_id.as_bytes().as_slice())
                .bind(req.operating_unit_id.as_bytes().as_slice())
                .bind(id.as_bytes().as_slice())
                .bind(branch_id.as_bytes().as_slice())
                .execute(&mut *tx)
                .await
                .map_err(|e| {
        eprintln!("grant_membership insert error: {e}");
        ApiError::invalid()
    })?;
            }
        }
    }

    record_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "hierarchy.membership.granted",
        "membership",
        id,
        serde_json::json!({ "operating_unit_id": req.operating_unit_id, "user_id": req.user_id, "scope_mode": req.scope_mode }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(MembershipDto {
            id,
            organization_id: claims.organization_id,
            operating_unit_id: req.operating_unit_id,
            user_id: req.user_id,
            role_id: req.role_id,
            scope_mode: req.scope_mode,
            status: "active".to_string(),
            version: 1,
        }),
    ))
}

async fn replace_branch_scopes(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(membership_id): Path<Uuid>,
    Json(req): Json<ReplaceBranchScopesRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;
    sqlx::query(
        "DELETE FROM membership_branch_scopes WHERE organization_id = ? AND operating_unit_id = ? AND membership_id = ?"
    )
    .bind(claims.organization_id.as_bytes().as_slice())
    .bind(req.operating_unit_id.as_bytes().as_slice())
    .bind(membership_id.as_bytes().as_slice())
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::internal())?;

    for branch_id in req.branch_ids {
        sqlx::query(
            "INSERT INTO membership_branch_scopes (organization_id, operating_unit_id, membership_id, branch_id) VALUES (?, ?, ?, ?)"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(req.operating_unit_id.as_bytes().as_slice())
        .bind(membership_id.as_bytes().as_slice())
        .bind(branch_id.as_bytes().as_slice())
        .execute(&mut *tx)
        .await
        .map_err(|e| {
        eprintln!("grant_membership insert error: {e}");
        ApiError::invalid()
    })?;
    }

    record_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "hierarchy.membership.branch_scopes_replaced",
        "membership",
        membership_id,
        serde_json::json!({ "operating_unit_id": req.operating_unit_id }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn assign_role_permissions(
    State(state): State<SecurityState>,
    headers: HeaderMap,
    Path(role_id): Path<Uuid>,
    Json(req): Json<AssignRolePermissionsRequest>,
) -> Result<StatusCode, ApiError> {
    let claims = authenticate(&state, &headers).await?;
    let mut tx = state.pool.begin().await.map_err(|_| ApiError::internal())?;

    for code in req.permission_codes {
        let delegable = sqlx::query_scalar::<_, bool>(
            "SELECT delegable FROM permissions WHERE code = ? AND status = 'active'",
        )
        .bind(&code)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ApiError::internal())?
        .unwrap_or(false);

        if !delegable {
            return Err(ApiError::forbidden());
        }

        sqlx::query(
            "INSERT IGNORE INTO role_permissions (organization_id, role_id, permission_code) VALUES (?, ?, ?)"
        )
        .bind(claims.organization_id.as_bytes().as_slice())
        .bind(role_id.as_bytes().as_slice())
        .bind(&code)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
        eprintln!("grant_membership insert error: {e}");
        ApiError::invalid()
    })?;
    }

    record_audit_tx(
        &mut tx,
        claims.organization_id,
        claims.sub,
        "hierarchy.role.permissions_assigned",
        "role",
        role_id,
        serde_json::json!({ "role_id": role_id }),
    )
    .await
    .map_err(|_| ApiError::internal())?;

    tx.commit().await.map_err(|_| ApiError::internal())?;
    Ok(StatusCode::NO_CONTENT)
}

async fn record_audit_tx(
    tx: &mut sqlx::Transaction<'_, MySql>,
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

#[cfg(test)]
mod route_tests {
    use super::*;
    use axum::response::IntoResponse;

    #[tokio::test]
    async fn unauthenticated_hierarchy_request_is_rejected() {
        let headers = HeaderMap::new();
        let state = SecurityState {
            pool: sqlx::MySqlPool::connect_lazy("mysql://invalid:invalid@127.0.0.1:3306/fixr_test")
                .expect("lazy pool"),
            crypto: fixr_domain::auth::AuthCrypto::new(
                b"0123456789abcdef0123456789abcdef",
                "fixr",
                "fixr-api",
            )
            .expect("valid test key"),
            rate_limiter: crate::security::AuthRateLimiter::default(),
        };
        let err = authenticate(&state, &headers).await.unwrap_err();
        assert_eq!(err.into_response().status(), StatusCode::UNAUTHORIZED);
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
    #[ignore = "requires the verified fixr_test database with migration 0004"]
    async fn authenticated_hierarchy_routes_integration() {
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
        let user_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let session_id = Uuid::new_v4();

        sqlx::query("INSERT INTO organizations (id, name, status) VALUES (?, ?, 'active')")
            .bind(org_id.as_bytes().as_slice())
            .bind(format!("Test Org {}", &org_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO roles (id, organization_id, name, permissions) VALUES (?, ?, 'admin', '[]')")
            .bind(role_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, organization_id, role_id, name, email, password_hash, status) VALUES (?, ?, ?, 'Test User', ?, 'hash', 'active')")
            .bind(user_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(role_id.as_bytes().as_slice())
            .bind(format!("user-{}@example.com", &user_id.to_string()[..8]))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO auth_sessions (id, organization_id, user_id, expires_at) VALUES (?, ?, ?, DATE_ADD(CURRENT_TIMESTAMP(6), INTERVAL 1 HOUR))")
            .bind(session_id.as_bytes().as_slice())
            .bind(org_id.as_bytes().as_slice())
            .bind(user_id.as_bytes().as_slice())
            .execute(&pool)
            .await
            .unwrap();

        let token = crypto
            .issue_pair(user_id, org_id, "admin".to_string(), vec![], session_id)
            .unwrap()
            .access_token;

        // 1. Create & list operating unit + atomic audit_events
        let create_ou_body = r#"{"code":"OU-INT-1","name":"Integration Unit","country_code":"IN","base_currency":"INR","timezone":"Asia/Kolkata","locale":"en-IN","tax_policy_key":null,"tax_pricing_mode":"inclusive","address_policy_key":"in_default","phone_region":"IN"}"#;
        let (st, resp_body) = send_http(
            addr,
            "POST",
            "/api/v1/hierarchy/operating-units",
            Some(&token),
            Some(create_ou_body),
        )
        .await;
        assert_eq!(st, 201, "create OU failed: {resp_body}");
        let ou_json: serde_json::Value = serde_json::from_str(&resp_body).unwrap();
        let ou_id = Uuid::parse_str(ou_json["id"].as_str().unwrap()).unwrap();

        let (st_list, list_body) = send_http(
            addr,
            "GET",
            "/api/v1/hierarchy/operating-units",
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st_list, 200);
        assert!(list_body.contains("OU-INT-1"));

        let audit_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_events WHERE organization_id = ? AND event_type = 'hierarchy.operating_unit.created'")
            .bind(org_id.as_bytes().as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(audit_count, 1);

        // 2. Group-only membership denied on context/select
        let ctx_body = format!(r#"{{"operating_unit_id":"{ou_id}","branch_id":null}}"#);
        let (st_ctx, _) = send_http(
            addr,
            "POST",
            "/api/v1/hierarchy/context/select",
            Some(&token),
            Some(&ctx_body),
        )
        .await;
        assert_eq!(st_ctx, 403);

        // 3. Invalid country/currency rejected
        let bad_ou = r#"{"code":"OU-BAD","name":"Bad","country_code":"IN","base_currency":"USD","timezone":"Asia/Kolkata","locale":"en-IN","tax_policy_key":null,"tax_pricing_mode":"inclusive","address_policy_key":"in_default","phone_region":"IN"}"#;
        let (st_bad, _) = send_http(
            addr,
            "POST",
            "/api/v1/hierarchy/operating-units",
            Some(&token),
            Some(bad_ou),
        )
        .await;
        assert_eq!(st_bad, 422);

        // 4. Create branch + grant selected_branches membership with empty scope -> denied on branch context
        let br_body = r#"{"code":"BR-INT-1","name":"Integration Branch","address":null,"phone":null,"email":null}"#;
        let (st_br, br_resp) = send_http(
            addr,
            "POST",
            &format!("/api/v1/hierarchy/operating-units/{ou_id}/branches"),
            Some(&token),
            Some(br_body),
        )
        .await;
        assert_eq!(st_br, 201);
        let br_json: serde_json::Value = serde_json::from_str(&br_resp).unwrap();
        let br_id = Uuid::parse_str(br_json["id"].as_str().unwrap()).unwrap();

        let mem_body = format!(
            r#"{{"operating_unit_id":"{ou_id}","user_id":"{user_id}","role_id":"{role_id}","scope_mode":"selected_branches","branch_ids":[]}}"#
        );
        let (st_mem, _) = send_http(
            addr,
            "POST",
            "/api/v1/hierarchy/memberships",
            Some(&token),
            Some(&mem_body),
        )
        .await;
        assert_eq!(st_mem, 201);

        let ctx_br_body = format!(r#"{{"operating_unit_id":"{ou_id}","branch_id":"{br_id}"}}"#);
        let (st_ctx_br, _) = send_http(
            addr,
            "POST",
            "/api/v1/hierarchy/context/select",
            Some(&token),
            Some(&ctx_br_body),
        )
        .await;
        assert_eq!(st_ctx_br, 403);

        // 5. Unauthorized role-permission delegation (non-existent/non-delegable) denied & no audit row
        let (st_perm, _) = send_http(
            addr,
            "POST",
            &format!("/api/v1/hierarchy/roles/{role_id}/permissions"),
            Some(&token),
            Some(r#"{"permission_codes":["nonexistent.perm"]}"#),
        )
        .await;
        assert_eq!(st_perm, 403);
        let perm_audit: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_events WHERE organization_id = ? AND event_type = 'hierarchy.role.permissions_assigned'")
            .bind(org_id.as_bytes().as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(perm_audit, 0);
    }
}
