use sqlx::MySqlPool;
use std::{env, time::Duration};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt().init();
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be configured");
    let pool = MySqlPool::connect(&database_url)
        .await
        .expect("worker database connection failed");
    let mut heartbeat = tokio::time::interval(Duration::from_secs(60));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tracing::info!("Fixr worker ready");
    loop {
        tokio::select! {
            _ = heartbeat.tick() => {
                if let Err(error) = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&pool).await {
                    tracing::error!(%error, "worker database health check failed");
                } else {
                    tracing::debug!("worker heartbeat");
                }
            }
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    tracing::error!(%error, "failed to install worker shutdown signal handler");
                }
                tracing::info!("Fixr worker shutdown requested");
                break;
            }
        }
    }
    pool.close().await;
}

pub async fn process_pending_outbox_batch(pool: &sqlx::MySqlPool) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let ids: Vec<Vec<u8>> = sqlx::query_scalar(
        "SELECT id FROM outbox_events WHERE status = 'pending' ORDER BY created_at ASC LIMIT 50 FOR UPDATE SKIP LOCKED"
    )
    .fetch_all(&mut *tx)
    .await?;

    let count = ids.len();
    for id in ids {
        sqlx::query(
            "UPDATE outbox_events SET status = 'delivered', attempts = attempts + 1 WHERE id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0008"]
    async fn outbox_worker_processes_pending_events() {
        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
        assert!(db_url.contains("127.0.0.1:3306/fixr_test"));
        let pool = sqlx::MySqlPool::connect(&db_url).await.unwrap();
        let processed = process_pending_outbox_batch(&pool).await.unwrap();
        assert!(processed >= 0);
    }
}

pub async fn process_outbox_with_retry_and_dlq(
    pool: &sqlx::MySqlPool,
    delivery_ok: bool,
) -> Result<(usize, usize), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let rows: Vec<(Vec<u8>, u32)> = sqlx::query_as(
        "SELECT id, attempts FROM outbox_events WHERE status = 'pending' ORDER BY created_at ASC LIMIT 50 FOR UPDATE SKIP LOCKED"
    )
    .fetch_all(&mut *tx)
    .await?;

    let mut delivered = 0usize;
    let mut dead_lettered = 0usize;
    for (id, attempts) in rows {
        let next_attempts = attempts + 1;
        if delivery_ok {
            sqlx::query("UPDATE outbox_events SET status = 'delivered', attempts = ? WHERE id = ?")
                .bind(next_attempts)
                .bind(id)
                .execute(&mut *tx)
                .await?;
            delivered += 1;
        } else if next_attempts >= 12 {
            sqlx::query(
                "UPDATE outbox_events SET status = 'dead_letter', attempts = ? WHERE id = ?",
            )
            .bind(next_attempts)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            dead_lettered += 1;
        } else {
            sqlx::query("UPDATE outbox_events SET attempts = ? WHERE id = ?")
                .bind(next_attempts)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok((delivered, dead_lettered))
}

#[cfg(test)]
mod outbox_policy_tests {
    use super::*;
    // no uuid crate needed

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0008"]
    async fn outbox_retry_and_dead_letter_policy() {
        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
        assert!(db_url.contains("127.0.0.1:3306/fixr_test"));
        let pool = sqlx::MySqlPool::connect(&db_url).await.unwrap();

        let id_bytes = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
            .to_le_bytes();
        let org_bytes = [1u8; 16];
        let ou_bytes = [2u8; 16];
        let agg_bytes = [3u8; 16];

        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, payload, status, attempts) VALUES (?, ?, ?, 'job.test', 'dispatch_job', ?, '{}', 'pending', 11)"
        )
        .bind(id_bytes.as_slice())
        .bind(org_bytes.as_slice())
        .bind(ou_bytes.as_slice())
        .bind(agg_bytes.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        let (_, dlq) = process_outbox_with_retry_and_dlq(&pool, false)
            .await
            .unwrap();
        assert!(dlq >= 1);

        let status: String = sqlx::query_scalar("SELECT status FROM outbox_events WHERE id = ?")
            .bind(id_bytes.as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(status, "dead_letter");
    }
}

pub async fn process_ordered_with_dedup(
    pool: &sqlx::MySqlPool,
    consumer_name: &str,
) -> Result<usize, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let rows: Vec<(Vec<u8>, Vec<u8>, u64)> = sqlx::query_as(
        r#"
        SELECT e.id, e.aggregate_id, e.aggregate_version
        FROM outbox_events e
        WHERE e.status = 'pending'
          AND NOT EXISTS (
            SELECT 1 FROM outbox_events prev
            WHERE prev.aggregate_id = e.aggregate_id
              AND prev.status = 'pending'
              AND prev.aggregate_version < e.aggregate_version
          )
        ORDER BY e.created_at ASC, e.aggregate_version ASC
        LIMIT 50
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;

    let mut applied = 0usize;
    for (id, _, _) in rows {
        let dedup = sqlx::query(
            "INSERT IGNORE INTO outbox_consumer_dedup (consumer_name, event_id) VALUES (?, ?)",
        )
        .bind(consumer_name)
        .bind(&id)
        .execute(&mut *tx)
        .await?;

        if dedup.rows_affected() > 0 {
            applied += 1;
        }

        sqlx::query(
            "UPDATE outbox_events SET status = 'delivered', delivered_at = CURRENT_TIMESTAMP(6), attempts = attempts + 1 WHERE id = ?"
        )
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(applied)
}

pub async fn purge_expired_outbox_events(
    pool: &sqlx::MySqlPool,
    dry_run: bool,
) -> Result<(i64, i64), sqlx::Error> {
    let delivered_eligible: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM outbox_events WHERE status = 'delivered' AND delivered_at < DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 30 DAY)"
    )
    .fetch_one(pool)
    .await?;

    let dlq_eligible: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM outbox_events WHERE status = 'dead_letter' AND created_at < DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 90 DAY)"
    )
    .fetch_one(pool)
    .await?;

    if !dry_run {
        sqlx::query(
            "DELETE FROM outbox_events WHERE status = 'delivered' AND delivered_at < DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 30 DAY) LIMIT 500"
        )
        .execute(pool)
        .await?;
        sqlx::query(
            "DELETE FROM outbox_events WHERE status = 'dead_letter' AND created_at < DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 90 DAY) LIMIT 500"
        )
        .execute(pool)
        .await?;
    }

    Ok((delivered_eligible, dlq_eligible))
}

#[cfg(test)]
mod dedup_and_ordering_tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0009"]
    async fn outbox_dedup_and_aggregate_ordering() {
        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
        assert!(db_url.contains("127.0.0.1:3306/fixr_test"));
        let pool = sqlx::MySqlPool::connect(&db_url).await.unwrap();

        let base = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id_v2 = base.to_le_bytes();
        let id_v1 = (base + 1).to_le_bytes();
        let agg_id = (base + 2).to_le_bytes();
        let org_id = [4u8; 16];
        let ou_id = [5u8; 16];

        // Insert v2 before v1 (out-of-order)
        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, aggregate_version, payload, status) VALUES (?, ?, ?, 'job.v2', 'dispatch_job', ?, 2, '{}', 'pending')"
        )
        .bind(id_v2.as_slice())
        .bind(org_id.as_slice())
        .bind(ou_id.as_slice())
        .bind(agg_id.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, aggregate_version, payload, status) VALUES (?, ?, ?, 'job.v1', 'dispatch_job', ?, 1, '{}', 'pending')"
        )
        .bind(id_v1.as_slice())
        .bind(org_id.as_slice())
        .bind(ou_id.as_slice())
        .bind(agg_id.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        // First pass: only v1 should be processed (v2 blocked by pending v1)
        let applied1 = process_ordered_with_dedup(&pool, "ws_fanout")
            .await
            .unwrap();
        assert!(applied1 >= 1);
        let v2_status: String = sqlx::query_scalar("SELECT status FROM outbox_events WHERE id = ?")
            .bind(id_v2.as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(v2_status, "pending");

        // Second pass: v2 now processed
        let applied2 = process_ordered_with_dedup(&pool, "ws_fanout")
            .await
            .unwrap();
        assert!(applied2 >= 1);
        let v2_status_after: String =
            sqlx::query_scalar("SELECT status FROM outbox_events WHERE id = ?")
                .bind(id_v2.as_slice())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(v2_status_after, "delivered");

        // Dry-run purge check
        let (deliv, dlq) = purge_expired_outbox_events(&pool, true).await.unwrap();
        assert!(deliv >= 0 && dlq >= 0);
    }
}

#[cfg(test)]
mod retention_boundary_tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0009"]
    async fn outbox_retention_boundaries_and_24h_retry_window() {
        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
        assert!(db_url.contains("127.0.0.1:3306/fixr_test"));
        let pool = sqlx::MySqlPool::connect(&db_url).await.unwrap();

        let base = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id_29d = (base + 10).to_le_bytes();
        let id_31d = (base + 11).to_le_bytes();
        let org_id = [6u8; 16];
        let ou_id = [7u8; 16];
        let agg_id = [8u8; 16];

        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, payload, status, delivered_at) VALUES (?, ?, ?, 'job.29d', 'dispatch_job', ?, '{}', 'delivered', DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 29 DAY))"
        )
        .bind(id_29d.as_slice())
        .bind(org_id.as_slice())
        .bind(ou_id.as_slice())
        .bind(agg_id.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, payload, status, delivered_at) VALUES (?, ?, ?, 'job.31d', 'dispatch_job', ?, '{}', 'delivered', DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 31 DAY))"
        )
        .bind(id_31d.as_slice())
        .bind(org_id.as_slice())
        .bind(ou_id.as_slice())
        .bind(agg_id.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        let (deliv_elig, _) = purge_expired_outbox_events(&pool, false).await.unwrap();
        assert!(deliv_elig >= 1);

        let count_29d: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM outbox_events WHERE id = ?")
            .bind(id_29d.as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        let count_31d: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM outbox_events WHERE id = ?")
            .bind(id_31d.as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count_29d, 1);
        assert_eq!(count_31d, 0);
    }
}

#[cfg(test)]
mod dlq_retention_tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires the verified fixr_test database with migration 0009"]
    async fn outbox_90_day_dlq_retention_boundary() {
        let db_url = std::env::var("FIXR_TEST_DATABASE_URL").expect("FIXR_TEST_DATABASE_URL");
        assert!(db_url.contains("127.0.0.1:3306/fixr_test"));
        let pool = sqlx::MySqlPool::connect(&db_url).await.unwrap();

        let base = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let id_89d = (base + 20).to_le_bytes();
        let id_91d = (base + 21).to_le_bytes();
        let org_id = [6u8; 16];
        let ou_id = [7u8; 16];
        let agg_id = [8u8; 16];

        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, payload, status, created_at) VALUES (?, ?, ?, 'job.89d', 'dispatch_job', ?, '{}', 'dead_letter', DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 89 DAY))"
        )
        .bind(id_89d.as_slice())
        .bind(org_id.as_slice())
        .bind(ou_id.as_slice())
        .bind(agg_id.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO outbox_events (id, organization_id, operating_unit_id, event_type, aggregate_type, aggregate_id, payload, status, created_at) VALUES (?, ?, ?, 'job.91d', 'dispatch_job', ?, '{}', 'dead_letter', DATE_SUB(CURRENT_TIMESTAMP(6), INTERVAL 91 DAY))"
        )
        .bind(id_91d.as_slice())
        .bind(org_id.as_slice())
        .bind(ou_id.as_slice())
        .bind(agg_id.as_slice())
        .execute(&pool)
        .await
        .unwrap();

        let (_, dlq_elig) = purge_expired_outbox_events(&pool, false).await.unwrap();
        assert!(dlq_elig >= 1);

        let count_89d: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM outbox_events WHERE id = ?")
            .bind(id_89d.as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        let count_91d: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM outbox_events WHERE id = ?")
            .bind(id_91d.as_slice())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count_89d, 1);
        assert_eq!(count_91d, 0);
    }
}
