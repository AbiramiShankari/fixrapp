-- Enforce organization boundaries at the relational layer without rewriting the
-- initial migration. Application queries must still scope every access by the
-- authenticated organization.

ALTER TABLE roles
  ADD UNIQUE KEY uq_roles_org_id (organization_id, id);

ALTER TABLE users
  ADD UNIQUE KEY uq_users_org_id (organization_id, id),
  ADD CONSTRAINT fk_users_org_role
    FOREIGN KEY (organization_id, role_id)
    REFERENCES roles (organization_id, id);

ALTER TABLE services
  ADD UNIQUE KEY uq_services_org_id (organization_id, id);

ALTER TABLE jobs
  ADD UNIQUE KEY uq_jobs_org_id (organization_id, id),
  ADD CONSTRAINT fk_jobs_org_customer
    FOREIGN KEY (organization_id, customer_id)
    REFERENCES users (organization_id, id),
  ADD CONSTRAINT fk_jobs_org_service
    FOREIGN KEY (organization_id, service_id)
    REFERENCES services (organization_id, id),
  ADD CONSTRAINT fk_jobs_org_technician
    FOREIGN KEY (organization_id, technician_id)
    REFERENCES users (organization_id, id);

ALTER TABLE job_status_history
  ADD CONSTRAINT fk_history_org_job
    FOREIGN KEY (organization_id, job_id)
    REFERENCES jobs (organization_id, id),
  ADD CONSTRAINT fk_history_org_user
    FOREIGN KEY (organization_id, changed_by)
    REFERENCES users (organization_id, id);
