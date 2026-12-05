---
name: database-design
description: Design organization-safe MySQL schemas and migrations.
---
# Database rules
Normalize durable business facts; use explicit join tables for many-to-many data and JSON only for bounded schemaless payloads. Every tenant-owned table carries `organization_id`; indexes begin with it for scoped access. Add foreign keys, uniqueness, checks, sensible precision and UTC timestamps. Do not overload status strings or silently delete audit/financial records.

Migrations are ordered, forward-only, transactional when MySQL allows, and paired with a rollback/recovery plan for destructive changes. Large-table DDL needs online-safety review. Critical multi-table changes use transactions and locking/optimistic versioning appropriate to race risk. Status history/audit data is append-only. Seeds are idempotent, synthetic and tenant-scoped.

Checklist: access patterns listed; indexes explained; cross-tenant uniqueness tested; cascade behavior explicit; query plan inspected; backup/restore and migration rehearsal documented.
