-- Milestone 2.4: Service Catalogue and Areas
-- Forward-only additive migration. Preserves 0001-0005.

CREATE TABLE service_categories (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  name VARCHAR(120) NOT NULL,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_service_categories_org_unit_id (organization_id, operating_unit_id, id),
  INDEX ix_service_categories_org_unit_status (organization_id, operating_unit_id, status),
  CONSTRAINT fk_service_categories_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE catalogue_services (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  category_id BINARY(16) NOT NULL,
  code VARCHAR(40) NOT NULL,
  name VARCHAR(160) NOT NULL,
  description TEXT NULL,
  base_price DECIMAL(19,2) NOT NULL,
  currency CHAR(3) NOT NULL,
  tax_pricing_mode ENUM('inclusive', 'exclusive') NOT NULL,
  status ENUM('draft', 'active', 'inactive') NOT NULL DEFAULT 'draft',
  published BOOLEAN NOT NULL DEFAULT FALSE,
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_catalogue_services_org_unit_code (organization_id, operating_unit_id, code),
  UNIQUE KEY uq_catalogue_services_org_unit_id (organization_id, operating_unit_id, id),
  INDEX ix_catalogue_services_discovery (organization_id, operating_unit_id, status, published),
  CONSTRAINT fk_catalogue_services_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_catalogue_services_category FOREIGN KEY (organization_id, operating_unit_id, category_id)
    REFERENCES service_categories(organization_id, operating_unit_id, id) ON DELETE RESTRICT,
  CHECK (base_price >= 0)
);

CREATE TABLE service_addons (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  service_id BINARY(16) NOT NULL,
  name VARCHAR(160) NOT NULL,
  price DECIMAL(19,2) NOT NULL,
  currency CHAR(3) NOT NULL,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  INDEX ix_service_addons_service (organization_id, operating_unit_id, service_id, status),
  CONSTRAINT fk_service_addons_service FOREIGN KEY (organization_id, operating_unit_id, service_id)
    REFERENCES catalogue_services(organization_id, operating_unit_id, id) ON DELETE RESTRICT,
  CHECK (price >= 0)
);

CREATE TABLE service_areas (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  branch_id BINARY(16) NULL,
  postal_code_prefix VARCHAR(16) NOT NULL,
  locality VARCHAR(120) NOT NULL,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  INDEX ix_service_areas_lookup (organization_id, operating_unit_id, status, postal_code_prefix),
  CONSTRAINT fk_service_areas_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_service_areas_branch FOREIGN KEY (organization_id, operating_unit_id, branch_id)
    REFERENCES branches(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);
