-- Milestone 2.8.1: Payment Foundation, Ledger, Idempotency, Refunds & Settlements
-- Additive forward-only migration. Preserves billing_invoices.status semantics.

ALTER TABLE billing_invoices
    ADD COLUMN payment_status ENUM('unpaid', 'partially_paid', 'paid', 'partially_refunded', 'refunded')
        NOT NULL DEFAULT 'unpaid' AFTER status;

CREATE TABLE IF NOT EXISTS payments (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    operating_unit_id BINARY(16) NOT NULL,
    customer_id BINARY(16) NOT NULL,
    currency CHAR(3) NOT NULL,
    amount DECIMAL(19,2) NOT NULL,
    captured_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
    refunded_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
    status ENUM('pending', 'authorized', 'captured', 'failed', 'cancelled', 'partially_refunded', 'refunded') NOT NULL DEFAULT 'pending',
    provider VARCHAR(32) NOT NULL DEFAULT 'manual',
    provider_reference VARCHAR(128) NULL,
    created_by_user_id BINARY(16) NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6) ON UPDATE CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    KEY idx_payments_org_ou (organization_id, operating_unit_id),
    KEY idx_payments_customer (organization_id, customer_id),
    CONSTRAINT fk_payments_ou FOREIGN KEY (organization_id, operating_unit_id)
        REFERENCES operating_units (organization_id, id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS payment_allocations (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    operating_unit_id BINARY(16) NOT NULL,
    payment_id BINARY(16) NOT NULL,
    invoice_id BINARY(16) NOT NULL,
    allocated_amount DECIMAL(19,2) NOT NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    UNIQUE KEY uq_payment_invoice_alloc (payment_id, invoice_id),
    KEY idx_alloc_invoice (organization_id, invoice_id),
    CONSTRAINT fk_alloc_payment FOREIGN KEY (payment_id) REFERENCES payments (id),
    CONSTRAINT fk_alloc_invoice FOREIGN KEY (invoice_id) REFERENCES billing_invoices (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS payment_attempts (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    operating_unit_id BINARY(16) NOT NULL,
    payment_id BINARY(16) NOT NULL,
    attempt_number INT NOT NULL,
    provider VARCHAR(32) NOT NULL,
    provider_reference VARCHAR(128) NULL,
    status ENUM('initiated', 'succeeded', 'failed') NOT NULL,
    failure_code VARCHAR(64) NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    UNIQUE KEY uq_payment_attempt_num (payment_id, attempt_number),
    CONSTRAINT fk_attempt_payment FOREIGN KEY (payment_id) REFERENCES payments (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS payment_lifecycle_events (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    payment_id BINARY(16) NOT NULL,
    from_status VARCHAR(32) NULL,
    to_status VARCHAR(32) NOT NULL,
    actor_user_id BINARY(16) NULL,
    note VARCHAR(255) NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    KEY idx_ple_payment (payment_id, created_at),
    CONSTRAINT fk_ple_payment FOREIGN KEY (payment_id) REFERENCES payments (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS refunds (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    operating_unit_id BINARY(16) NOT NULL,
    payment_id BINARY(16) NOT NULL,
    invoice_id BINARY(16) NOT NULL,
    currency CHAR(3) NOT NULL,
    amount DECIMAL(19,2) NOT NULL,
    reason VARCHAR(255) NOT NULL,
    status ENUM('requested', 'pending_provider', 'succeeded', 'failed') NOT NULL DEFAULT 'requested',
    provider_refund_id VARCHAR(128) NULL,
    requested_by_user_id BINARY(16) NOT NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6) ON UPDATE CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    KEY idx_refunds_payment (payment_id),
    KEY idx_refunds_invoice (invoice_id),
    CONSTRAINT fk_refund_payment FOREIGN KEY (payment_id) REFERENCES payments (id),
    CONSTRAINT fk_refund_invoice FOREIGN KEY (invoice_id) REFERENCES billing_invoices (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS refund_lifecycle_events (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    refund_id BINARY(16) NOT NULL,
    from_status VARCHAR(32) NULL,
    to_status VARCHAR(32) NOT NULL,
    actor_user_id BINARY(16) NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    KEY idx_rle_refund (refund_id, created_at),
    CONSTRAINT fk_rle_refund FOREIGN KEY (refund_id) REFERENCES refunds (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS payment_ledger_entries (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    operating_unit_id BINARY(16) NOT NULL,
    invoice_id BINARY(16) NOT NULL,
    payment_id BINARY(16) NULL,
    refund_id BINARY(16) NULL,
    entry_type ENUM('capture', 'refund', 'reversal', 'settlement_adjustment') NOT NULL,
    currency CHAR(3) NOT NULL,
    amount_signed DECIMAL(19,2) NOT NULL,
    provider_reference VARCHAR(128) NULL,
    idempotency_key VARCHAR(128) NOT NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    UNIQUE KEY uq_ledger_idempotency (organization_id, idempotency_key),
    KEY idx_ledger_invoice (organization_id, invoice_id, created_at),
    CONSTRAINT fk_ledger_ou FOREIGN KEY (organization_id, operating_unit_id)
        REFERENCES operating_units (organization_id, id),
    CONSTRAINT fk_ledger_invoice FOREIGN KEY (invoice_id) REFERENCES billing_invoices (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS payment_idempotency_keys (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    scope VARCHAR(64) NOT NULL,
    idempotency_key VARCHAR(128) NOT NULL,
    request_hash CHAR(64) NOT NULL,
    response_status SMALLINT NOT NULL,
    response_body JSON NOT NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    UNIQUE KEY uq_idem_org_scope_key (organization_id, scope, idempotency_key)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS gateway_webhook_events (
    id BINARY(16) NOT NULL,
    provider VARCHAR(32) NOT NULL,
    provider_event_id VARCHAR(128) NOT NULL,
    event_type VARCHAR(128) NOT NULL,
    signature_verified TINYINT(1) NOT NULL DEFAULT 0,
    payload_json JSON NOT NULL,
    processed_at TIMESTAMP(6) NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    UNIQUE KEY uq_webhook_provider_event (provider, provider_event_id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE IF NOT EXISTS merchant_settlements (
    id BINARY(16) NOT NULL,
    organization_id BINARY(16) NOT NULL,
    operating_unit_id BINARY(16) NOT NULL,
    provider VARCHAR(32) NOT NULL,
    provider_settlement_id VARCHAR(128) NOT NULL,
    currency CHAR(3) NOT NULL,
    gross_amount DECIMAL(19,2) NOT NULL,
    fee_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
    net_amount DECIMAL(19,2) NOT NULL,
    status ENUM('pending', 'reconciled', 'disputed') NOT NULL DEFAULT 'pending',
    settled_at TIMESTAMP(6) NULL,
    created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
    PRIMARY KEY (id),
    UNIQUE KEY uq_settlement_provider (organization_id, provider, provider_settlement_id),
    CONSTRAINT fk_settlement_ou FOREIGN KEY (organization_id, operating_unit_id)
        REFERENCES operating_units (organization_id, id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
