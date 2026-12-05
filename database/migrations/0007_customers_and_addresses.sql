-- Milestone 2.5: Customers, Customer Addresses & CRM
-- Forward-only additive migration. Preserves 0001-0006.

CREATE TABLE customers (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  user_id BINARY(16) NULL,
  name VARCHAR(160) NOT NULL,
  phone VARCHAR(32) NULL,
  email VARCHAR(254) NULL,
  status ENUM('active', 'blocked') NOT NULL DEFAULT 'active',
  notes TEXT NULL,
  tags JSON NULL,
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_customers_org_unit_id (organization_id, operating_unit_id, id),
  INDEX ix_customers_org_unit_status (organization_id, operating_unit_id, status),
  INDEX ix_customers_org_unit_phone (organization_id, operating_unit_id, phone),
  INDEX ix_customers_org_unit_email (organization_id, operating_unit_id, email),
  CONSTRAINT fk_customers_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_customers_org_user FOREIGN KEY (organization_id, user_id)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE customer_addresses (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  customer_id BINARY(16) NOT NULL,
  label VARCHAR(80) NOT NULL,
  address_line1 VARCHAR(255) NOT NULL,
  address_line2 VARCHAR(255) NULL,
  locality VARCHAR(120) NOT NULL,
  administrative_area VARCHAR(120) NOT NULL,
  postal_code VARCHAR(24) NOT NULL,
  country_code CHAR(2) NOT NULL,
  lat DECIMAL(9,6) NULL,
  lng DECIMAL(9,6) NULL,
  is_default BOOLEAN NOT NULL DEFAULT FALSE,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  INDEX ix_customer_addresses_customer (organization_id, operating_unit_id, customer_id, status, is_default),
  CONSTRAINT fk_customer_addresses_customer FOREIGN KEY (organization_id, operating_unit_id, customer_id)
    REFERENCES customers(organization_id, operating_unit_id, id) ON DELETE RESTRICT,
  CHECK (lat IS NULL OR (lat >= -90 AND lat <= 90)),
  CHECK (lng IS NULL OR (lng >= -180 AND lng <= 180))
);
