-- Milestone 2.6 Outbox Remediation: Durable Deduplication, Ordering & Retention
-- Forward-only additive migration. Preserves 0001-0008.

ALTER TABLE outbox_events
  ADD COLUMN aggregate_version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  ADD COLUMN delivered_at TIMESTAMP(6) NULL,
  ADD INDEX ix_outbox_aggregate_order (aggregate_id, status, aggregate_version);

CREATE TABLE outbox_consumer_dedup (
  consumer_name VARCHAR(80) NOT NULL,
  event_id BINARY(16) NOT NULL,
  processed_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  PRIMARY KEY (consumer_name, event_id),
  INDEX ix_outbox_dedup_processed (processed_at)
);
