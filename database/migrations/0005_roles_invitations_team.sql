-- Milestone 2.3: Roles, Invitations, and Team
-- Forward-only additive migration. Preserves 0001-0004.

ALTER TABLE roles
  ADD COLUMN is_protected BOOLEAN NOT NULL DEFAULT FALSE,
  ADD COLUMN version BIGINT UNSIGNED NOT NULL DEFAULT 1;

ALTER TABLE organization_invitations
  ADD COLUMN operating_unit_id BINARY(16) NULL,
  ADD COLUMN branch_scope_mode ENUM('all_branches', 'selected_branches') NOT NULL DEFAULT 'selected_branches',
  ADD COLUMN revoked_by BINARY(16) NULL,
  ADD CONSTRAINT fk_invitations_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT;

CREATE TABLE staff_profiles (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  user_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NULL,
  job_title VARCHAR(120) NULL,
  employee_code VARCHAR(40) NULL,
  status ENUM('active', 'inactive') NOT NULL DEFAULT 'active',
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_staff_profiles_org_user (organization_id, user_id),
  INDEX ix_staff_profiles_org_status (organization_id, status),
  CONSTRAINT fk_staff_profiles_org FOREIGN KEY (organization_id)
    REFERENCES organizations(id) ON DELETE RESTRICT,
  CONSTRAINT fk_staff_profiles_org_user FOREIGN KEY (organization_id, user_id)
    REFERENCES users(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_staff_profiles_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT
);
