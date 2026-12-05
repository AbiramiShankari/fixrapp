-- Milestone 2.2 operating-unit/branch authorization foundation.
-- Additive only: Phase 1 tables and data remain unchanged. This migration does
-- not infer configuration, create operating units, or grant memberships.

CREATE TABLE permissions (
  code VARCHAR(120) PRIMARY KEY,
  module VARCHAR(80) NOT NULL,
  action VARCHAR(80) NOT NULL,
  description VARCHAR(255) NOT NULL,
  delegable BOOLEAN NOT NULL DEFAULT FALSE,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  INDEX ix_permissions_module_status (module, status, code),
  CHECK (CHAR_LENGTH(code) > 0),
  CHECK (CHAR_LENGTH(module) > 0),
  CHECK (CHAR_LENGTH(action) > 0)
);

CREATE TABLE operating_units (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  code VARCHAR(40) NOT NULL,
  name VARCHAR(160) NOT NULL,
  country_code CHAR(2) NOT NULL,
  base_currency CHAR(3) NOT NULL,
  timezone VARCHAR(64) NOT NULL,
  locale VARCHAR(35) NOT NULL,
  tax_policy_key VARCHAR(80) NULL,
  tax_pricing_mode ENUM('inclusive', 'exclusive') NOT NULL,
  address_policy_key VARCHAR(80) NOT NULL,
  phone_region CHAR(2) NOT NULL,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_operating_units_org_id (organization_id, id),
  UNIQUE KEY uq_operating_units_org_code (organization_id, code),
  INDEX ix_operating_units_org_status_name (organization_id, status, name),
  CONSTRAINT fk_operating_units_org FOREIGN KEY (organization_id)
    REFERENCES organizations(id) ON DELETE RESTRICT,
  CHECK (CHAR_LENGTH(code) > 0),
  CHECK (CHAR_LENGTH(name) > 0),
  CHECK (CHAR_LENGTH(country_code) = 2),
  CHECK (CHAR_LENGTH(base_currency) = 3),
  CHECK (CHAR_LENGTH(timezone) > 0),
  CHECK (CHAR_LENGTH(locale) > 0),
  CHECK (CHAR_LENGTH(address_policy_key) > 0),
  CHECK (CHAR_LENGTH(phone_region) = 2),
  CHECK (version >= 1)
);

CREATE TABLE operating_unit_hours (
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  weekday TINYINT UNSIGNED NOT NULL,
  sequence SMALLINT UNSIGNED NOT NULL DEFAULT 0,
  opens_at TIME NULL,
  closes_at TIME NULL,
  is_closed BOOLEAN NOT NULL DEFAULT FALSE,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  PRIMARY KEY (organization_id, operating_unit_id, weekday, sequence),
  CONSTRAINT fk_unit_hours_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CHECK (weekday <= 6),
  CHECK (
    (is_closed = TRUE AND opens_at IS NULL AND closes_at IS NULL)
    OR
    (is_closed = FALSE AND opens_at IS NOT NULL AND closes_at IS NOT NULL
      AND opens_at <> closes_at)
  )
);

CREATE TABLE branches (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  code VARCHAR(40) NOT NULL,
  name VARCHAR(160) NOT NULL,
  address_line1 VARCHAR(255) NOT NULL,
  address_line2 VARCHAR(255) NULL,
  locality VARCHAR(120) NOT NULL,
  administrative_area VARCHAR(120) NOT NULL,
  postal_code VARCHAR(24) NOT NULL,
  phone VARCHAR(32) NULL,
  email VARCHAR(254) NULL,
  latitude DECIMAL(9,6) NULL,
  longitude DECIMAL(10,6) NULL,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_branches_org_id (organization_id, id),
  UNIQUE KEY uq_branches_org_unit_id (organization_id, operating_unit_id, id),
  UNIQUE KEY uq_branches_org_unit_code (organization_id, operating_unit_id, code),
  INDEX ix_branches_org_unit_status_name
    (organization_id, operating_unit_id, status, name),
  CONSTRAINT fk_branches_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CHECK (CHAR_LENGTH(code) > 0),
  CHECK (CHAR_LENGTH(name) > 0),
  CHECK (version >= 1),
  CHECK (latitude IS NULL OR (latitude >= -90 AND latitude <= 90)),
  CHECK (longitude IS NULL OR (longitude >= -180 AND longitude <= 180))
);

CREATE TABLE role_permissions (
  organization_id BINARY(16) NOT NULL,
  role_id BINARY(16) NOT NULL,
  permission_code VARCHAR(120) NOT NULL,
  can_delegate BOOLEAN NOT NULL DEFAULT FALSE,
  granted_by BINARY(16) NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  PRIMARY KEY (organization_id, role_id, permission_code),
  INDEX ix_role_permissions_org_permission
    (organization_id, permission_code, role_id),
  CONSTRAINT fk_role_permissions_role FOREIGN KEY (organization_id, role_id)
    REFERENCES roles(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_role_permissions_permission FOREIGN KEY (permission_code)
    REFERENCES permissions(code) ON DELETE RESTRICT,
  CONSTRAINT fk_role_permissions_actor FOREIGN KEY (organization_id, granted_by)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE user_operating_unit_memberships (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  user_id BINARY(16) NOT NULL,
  role_id BINARY(16) NOT NULL,
  scope_mode ENUM('all_branches', 'selected_branches') NOT NULL,
  status ENUM('active', 'inactive', 'revoked') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  granted_by BINARY(16) NULL,
  revoked_by BINARY(16) NULL,
  granted_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  revoked_at TIMESTAMP(6) NULL,
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_memberships_org_id (organization_id, id),
  UNIQUE KEY uq_memberships_org_unit_id (organization_id, operating_unit_id, id),
  UNIQUE KEY uq_memberships_org_unit_user
    (organization_id, operating_unit_id, user_id),
  INDEX ix_memberships_user_context
    (organization_id, user_id, status, operating_unit_id),
  INDEX ix_memberships_unit_status_role
    (organization_id, operating_unit_id, status, role_id),
  CONSTRAINT fk_memberships_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_memberships_user FOREIGN KEY (organization_id, user_id)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_memberships_role FOREIGN KEY (organization_id, role_id)
    REFERENCES roles(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_memberships_granter FOREIGN KEY (organization_id, granted_by)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_memberships_revoker FOREIGN KEY (organization_id, revoked_by)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT,
  CHECK (version >= 1),
  CHECK (
    (status = 'revoked' AND revoked_at IS NOT NULL)
    OR
    (status <> 'revoked' AND revoked_at IS NULL)
  )
);

CREATE TABLE membership_branch_scopes (
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  membership_id BINARY(16) NOT NULL,
  branch_id BINARY(16) NOT NULL,
  granted_by BINARY(16) NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  PRIMARY KEY (organization_id, membership_id, branch_id),
  INDEX ix_branch_scopes_branch
    (organization_id, operating_unit_id, branch_id, membership_id),
  CONSTRAINT fk_branch_scopes_membership
    FOREIGN KEY (organization_id, operating_unit_id, membership_id)
    REFERENCES user_operating_unit_memberships
      (organization_id, operating_unit_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_branch_scopes_branch
    FOREIGN KEY (organization_id, operating_unit_id, branch_id)
    REFERENCES branches(organization_id, operating_unit_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_branch_scopes_granter FOREIGN KEY (organization_id, granted_by)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE operating_unit_bootstrap_runs (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  manifest_checksum BINARY(32) NOT NULL,
  status ENUM('prepared', 'applying', 'applied', 'failed') NOT NULL,
  error_code VARCHAR(80) NULL,
  started_by BINARY(16) NOT NULL,
  started_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  completed_at TIMESTAMP(6) NULL,
  metadata JSON NOT NULL,
  UNIQUE KEY uq_bootstrap_org_checksum (organization_id, manifest_checksum),
  INDEX ix_bootstrap_org_status_time (organization_id, status, started_at),
  CONSTRAINT fk_bootstrap_org FOREIGN KEY (organization_id)
    REFERENCES organizations(id) ON DELETE RESTRICT,
  CONSTRAINT fk_bootstrap_actor FOREIGN KEY (organization_id, started_by)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT,
  CHECK (
    (status IN ('applied', 'failed') AND completed_at IS NOT NULL)
    OR
    (status IN ('prepared', 'applying') AND completed_at IS NULL)
  )
);

INSERT INTO permissions (code, module, action, description, delegable) VALUES
  ('operating_units.read', 'operating_units', 'read', 'Read authorized operating units', FALSE),
  ('operating_units.manage', 'operating_units', 'manage', 'Create and update operating units', TRUE),
  ('branches.read', 'branches', 'read', 'Read authorized branches', FALSE),
  ('branches.manage', 'branches', 'manage', 'Create and update authorized branches', TRUE),
  ('memberships.read', 'memberships', 'read', 'Read operating-unit memberships', FALSE),
  ('memberships.manage', 'memberships', 'manage', 'Grant, update, and revoke memberships', TRUE),
  ('roles.read', 'roles', 'read', 'Read roles and canonical permissions', FALSE),
  ('roles.manage', 'roles', 'manage', 'Create and update organization roles', TRUE),
  ('roles.delegate', 'roles', 'delegate', 'Delegate approved permissions within authority', TRUE),
  ('contexts.select', 'contexts', 'select', 'Select an explicitly authorized context', FALSE),
  ('audit.read', 'audit', 'read', 'Read authorized audit events', FALSE),
  ('reports.group', 'reports', 'group', 'Read explicitly authorized group reports', TRUE),
  ('outbox.replay', 'outbox', 'replay', 'Replay bounded authorized outbox events', FALSE);
