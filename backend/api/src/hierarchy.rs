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
