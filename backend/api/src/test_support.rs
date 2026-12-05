#![cfg(test)]

use sqlx::{MySqlPool, mysql::MySqlPoolOptions};
use uuid::Uuid;

const REQUIRED_TABLES: &[&str] = &[
    "organizations",
    "roles",
    "users",
    "jobs",
    "organization_invitations",
    "auth_sessions",
    "auth_refresh_tokens",
    "audit_events",
    "operating_units",
    "operating_unit_hours",
    "branches",
    "permissions",
    "role_permissions",
    "user_operating_unit_memberships",
    "membership_branch_scopes",
    "operating_unit_bootstrap_runs",
];

/// Connect only to a disposable test schema. Empty schemas receive the immutable
/// Phase 1 migrations; existing schemas are validated and never reset.
pub(crate) async fn migrated_test_pool() -> MySqlPool {
    let url = std::env::var("FIXR_TEST_DATABASE_URL")
        .expect("FIXR_TEST_DATABASE_URL must name a disposable database");
    let database_name = url
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .split('?')
        .next()
        .unwrap_or_default();
    assert!(
        database_name.ends_with("_test"),
        "refusing to use a database not suffixed _test"
    );

    let pool = MySqlPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .expect("disposable MySQL test database must be reachable");
    let existing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()",
    )
    .fetch_one(&pool)
    .await
    .expect("test schema inspection must succeed");

    if existing == 0 {
        for migration in [
            include_str!("../../../database/migrations/0001_foundation.sql"),
            include_str!("../../../database/migrations/0002_tenant_integrity.sql"),
            include_str!("../../../database/migrations/0003_security_foundation.sql"),
            include_str!("../../../database/migrations/0004_operating_unit_foundation.sql"),
        ] {
            sqlx::raw_sql(migration)
                .execute(&pool)
                .await
                .expect("Phase 1 migration must apply to an empty test schema");
        }
    } else {
        for table in REQUIRED_TABLES {
            let present: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE() AND table_name=?")
                .bind(table)
                .fetch_one(&pool)
                .await
                .expect("test schema validation must succeed");
            assert_eq!(
                present, 1,
                "existing disposable schema is not fully migrated: {table}"
            );
        }
    }

    pool
}

pub(crate) fn unique_test_email(prefix: &str) -> String {
    format!("{prefix}-{}@example.test", Uuid::new_v4().simple())
}
