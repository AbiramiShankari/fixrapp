ALTER TABLE users
  ADD COLUMN password_changed_at TIMESTAMP(6) NULL,
  ADD INDEX ix_users_org_email_status (organization_id, email, status);

CREATE TABLE organization_invitations (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  role_id BINARY(16) NOT NULL,
  email VARCHAR(254) NOT NULL,
  token_hash BINARY(32) NOT NULL,
  expires_at TIMESTAMP(6) NOT NULL,
  accepted_at TIMESTAMP(6) NULL,
  revoked_at TIMESTAMP(6) NULL,
  invited_by BINARY(16) NOT NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_invitation_token_hash (token_hash),
  INDEX ix_invitations_org_email (organization_id, email, expires_at),
  CONSTRAINT fk_invitation_org_role FOREIGN KEY (organization_id, role_id)
    REFERENCES roles (organization_id, id),
  CONSTRAINT fk_invitation_org_actor FOREIGN KEY (organization_id, invited_by)
    REFERENCES users (organization_id, id)
);

CREATE TABLE auth_sessions (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  user_id BINARY(16) NOT NULL,
  user_agent_hash BINARY(32) NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  last_used_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  expires_at TIMESTAMP(6) NOT NULL,
  revoked_at TIMESTAMP(6) NULL,
  revoked_reason VARCHAR(80) NULL,
  INDEX ix_sessions_user_active (organization_id, user_id, revoked_at, expires_at),
  CONSTRAINT fk_sessions_org_user FOREIGN KEY (organization_id, user_id)
    REFERENCES users (organization_id, id)
);

CREATE TABLE auth_refresh_tokens (
  id BINARY(16) PRIMARY KEY,
  session_id BINARY(16) NOT NULL,
  token_hash BINARY(32) NOT NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  expires_at TIMESTAMP(6) NOT NULL,
  consumed_at TIMESTAMP(6) NULL,
  replaced_by BINARY(16) NULL,
  UNIQUE KEY uq_refresh_token_hash (token_hash),
  INDEX ix_refresh_session (session_id, consumed_at, expires_at),
  CONSTRAINT fk_refresh_session FOREIGN KEY (session_id) REFERENCES auth_sessions(id),
  CONSTRAINT fk_refresh_replacement FOREIGN KEY (replaced_by) REFERENCES auth_refresh_tokens(id)
);

CREATE TABLE audit_events (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  actor_user_id BINARY(16) NULL,
  event_type VARCHAR(100) NOT NULL,
  target_type VARCHAR(80) NULL,
  target_id BINARY(16) NULL,
  metadata JSON NOT NULL,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  INDEX ix_audit_org_time (organization_id, created_at),
  INDEX ix_audit_actor (organization_id, actor_user_id, created_at),
  CONSTRAINT fk_audit_org FOREIGN KEY (organization_id) REFERENCES organizations(id),
  CONSTRAINT fk_audit_org_actor FOREIGN KEY (organization_id, actor_user_id)
    REFERENCES users (organization_id, id)
);
