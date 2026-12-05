-- Milestone 2.6: Jobs, Booking & Dispatch
-- Forward-only additive migration. Preserves 0001-0007.

CREATE TABLE dispatch_jobs (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  branch_id BINARY(16) NULL,
  customer_id BINARY(16) NOT NULL,
  customer_address_id BINARY(16) NOT NULL,
  assigned_technician_id BINARY(16) NULL,
  status ENUM('Requested', 'Quoted', 'Confirmed', 'Assigned', 'On the way', 'Arrived', 'In progress', 'Completed', 'Rescheduled', 'On hold', 'Cancelled', 'Disputed') NOT NULL DEFAULT 'Requested',
  scheduled_start_utc TIMESTAMP(6) NOT NULL,
  scheduled_end_utc TIMESTAMP(6) NOT NULL,
  currency CHAR(3) NOT NULL,
  subtotal_amount DECIMAL(19,2) NOT NULL,
  tax_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  total_amount DECIMAL(19,2) NOT NULL,
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_jobs_org_unit_id (organization_id, operating_unit_id, id),
  INDEX ix_jobs_org_unit_status (organization_id, operating_unit_id, status),
  INDEX ix_jobs_tech_schedule (organization_id, operating_unit_id, assigned_technician_id, scheduled_start_utc, scheduled_end_utc),
  CONSTRAINT fk_dispatch_jobs_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_dispatch_jobs_customer FOREIGN KEY (organization_id, operating_unit_id, customer_id)
    REFERENCES customers(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);

CREATE TABLE job_service_snapshots (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  job_id BINARY(16) NOT NULL,
  service_id BINARY(16) NOT NULL,
  service_code VARCHAR(40) NOT NULL,
  service_name VARCHAR(160) NOT NULL,
  unit_price DECIMAL(19,2) NOT NULL,
  quantity INT UNSIGNED NOT NULL DEFAULT 1,
  currency CHAR(3) NOT NULL,
  tax_pricing_mode ENUM('inclusive', 'exclusive') NOT NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  CONSTRAINT fk_job_snapshots_job FOREIGN KEY (organization_id, operating_unit_id, job_id)
    REFERENCES dispatch_jobs(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);

CREATE TABLE dispatch_job_status_history (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  job_id BINARY(16) NOT NULL,
  from_status VARCHAR(32) NULL,
  to_status VARCHAR(32) NOT NULL,
  actor_user_id BINARY(16) NOT NULL,
  reason VARCHAR(255) NULL,
  previous_start_utc TIMESTAMP(6) NULL,
  previous_end_utc TIMESTAMP(6) NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  INDEX ix_job_status_history_job (organization_id, operating_unit_id, job_id, created_at),
  CONSTRAINT fk_job_history_job FOREIGN KEY (organization_id, operating_unit_id, job_id)
    REFERENCES dispatch_jobs(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);

CREATE TABLE job_assignments (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  job_id BINARY(16) NOT NULL,
  technician_user_id BINARY(16) NOT NULL,
  assigned_by_user_id BINARY(16) NOT NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  CONSTRAINT fk_job_assignments_job FOREIGN KEY (organization_id, operating_unit_id, job_id)
    REFERENCES dispatch_jobs(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);

CREATE TABLE outbox_events (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  event_type VARCHAR(100) NOT NULL,
  aggregate_type VARCHAR(80) NOT NULL,
  aggregate_id BINARY(16) NOT NULL,
  payload JSON NOT NULL,
  status ENUM('pending', 'delivered', 'dead_letter') NOT NULL DEFAULT 'pending',
  attempts INT UNSIGNED NOT NULL DEFAULT 0,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  INDEX ix_outbox_status_created (status, created_at)
);
