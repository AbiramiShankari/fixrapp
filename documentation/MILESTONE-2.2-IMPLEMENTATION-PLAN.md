# Fixr Milestone 2.2 Implementation Plan

Status: **Implementation started 2026-12-05; approved decisions fixed; production bootstrap manifests require separate approval**
Scope: smallest Business Group → Operating Unit → Branch membership vertical slice
Current authorized stage: exact additive migration design, guarded `fixr_test` rehearsal, hierarchy authorization/repository foundation, parity contracts, and verification.

## 1. Goal and boundaries

Deliver one independently verifiable administration slice that creates and configures operating units and branches, grants explicit scoped memberships and canonical permissions, selects an authorized branch context, and proves isolation through the Rust backend. Preserve Phase 1 authentication and existing `organization_id` enforcement.

Excluded: customers, catalogue, jobs, dispatch, payments, public media delivery, production outbox processing, migration execution, and any fake success workflow.

## 2. Canonical field usage

Admin Web and Admin Mobile consume the same field metadata and API DTOs. Corresponding workflows use canonical fields already defined for A1 and A14:

- Roles: `F-A1.ROLE.NAME`, `DESCRIPTION`, `PERMISSION_MATRIX`, `STATUS`.
- Users: `F-A1.USER.NAME`, `EMAIL`, `PHONE`, `ROLE`, `STATUS`, `LAST_LOGIN`.
- Company/unit configuration: `F-A14.COMPANY.NAME`, `LOGO`, `ADDRESS`, `PHONE`, `EMAIL`, `TAX_ID`, `HOURS`, `TIMEZONE`, `CURRENCY`.
- Audit: `F-A14.AUDIT.USER`, `ACTION`, `MODULE`, `RECORD`, `TIMESTAMP`, `IP`.

The owner approved the hierarchy extensions on 2026-12-05. Implementations must generate/validate both admin workflow manifests from this single contract; no client may invent or redefine fields.

## 3. Migration 0004 schema

The approved additive design is implemented in `database/migrations/0004_operating_unit_foundation.sql`. It creates no operating-unit, branch, membership, role-grant, or bootstrap-manifest business data. Production execution remains separately approval-gated. The schema is:

### `operating_units`

- `id BINARY(16)` primary key.
- `organization_id BINARY(16) NOT NULL` → `organizations(id)`.
- `code VARCHAR(40) NOT NULL`, `name VARCHAR(160) NOT NULL`.
- `country_code CHAR(2) NOT NULL`, `base_currency CHAR(3) NOT NULL`.
- `timezone VARCHAR(64) NOT NULL`, `locale VARCHAR(35) NOT NULL`.
- `tax_policy_key VARCHAR(80) NULL`, `tax_pricing_mode ENUM('inclusive','exclusive') NOT NULL`.
- `address_policy_key VARCHAR(80) NOT NULL`, `phone_region CHAR(2) NOT NULL`.
- `status ENUM('active','inactive') NOT NULL`, `version BIGINT UNSIGNED NOT NULL DEFAULT 1`.
- UTC `created_at`, `updated_at`.
- Unique `(organization_id, id)` and `(organization_id, code)`; index `(organization_id, status, name)`.
- Checks constrain ISO-code lengths and supported initial country/currency pair policy in Rust, not hardcoded tax data.

### `operating_unit_hours`

- Composite tenant identity: `organization_id`, `operating_unit_id`.
- `weekday TINYINT UNSIGNED`, `sequence SMALLINT UNSIGNED`, local `opens_at`, `closes_at`, and `is_closed`.
- Unique `(organization_id, operating_unit_id, weekday, sequence)`.
- Composite FK `(organization_id, operating_unit_id)` → `operating_units`.
- Domain validation handles overnight periods, overlap, DST ambiguity, and closure semantics.

### `branches`

- `id BINARY(16)` primary key; `organization_id`, `operating_unit_id` required.
- `code VARCHAR(40)`, `name VARCHAR(160)`, `phone VARCHAR(32) NULL`, `email VARCHAR(254) NULL`.
- Normalized address columns: lines, locality/city, administrative area, postal code, country code; optional latitude/longitude fixed decimals.
- `status`, `version`, UTC timestamps.
- Unique `(organization_id, id)`, `(organization_id, operating_unit_id, id)`, and `(organization_id, operating_unit_id, code)`.
- Composite FK `(organization_id, operating_unit_id)` → `operating_units`; index `(organization_id, operating_unit_id, status, name)`.

### `permissions`

- `code VARCHAR(120)` primary key; module, action, safe description, `delegable`, and status.
- Codes are canonical server-owned constants. Initial slice includes read/manage permissions for operating units, branches, memberships, roles, context selection, audit read, and group reporting.
- Permission removal is deactivation/versioning, not destructive deletion.

### `role_permissions`

- `organization_id`, `role_id`, `permission_code`, `can_delegate`, UTC grant metadata.
- Primary key `(organization_id, role_id, permission_code)`.
- Composite FK `(organization_id, role_id)` → existing `roles(organization_id,id)` and FK to `permissions(code)`.
- Existing `roles.permissions` JSON remains during compatibility rollout and is checked against normalized rows; removal is a later separately approved migration.

### `user_operating_unit_memberships`

- `id BINARY(16)` primary key; `organization_id`, `operating_unit_id`, `user_id`, `role_id` required.
- Explicit `scope_mode ENUM('all_branches','selected_branches')`, membership status, version, grant/revoke actors and timestamps. An empty selected set grants no branch access; `all_branches` deliberately includes future branches.
- Unique `(organization_id, id)`, `(organization_id, operating_unit_id, user_id)`.
- Composite FKs prove user, role, and operating unit share the same `organization_id`.
- Indexes support user context resolution and unit member administration.

### `membership_branch_scopes`

- `organization_id`, `operating_unit_id`, `membership_id`, `branch_id`, grant actor/time.
- Primary key `(organization_id, membership_id, branch_id)`.
- Composite FKs prove membership and branch share the same organization and operating unit.
- Rows are allowed only for `selected_branches`; the Rust domain enforces this invariant transactionally. Every branch operation resolves membership, mode, branch, and permission server-side.

### Audit compatibility

Phase 1 `audit_events` remains unchanged. This slice records safe operating-unit/branch IDs in metadata. Adding first-class nullable unit/branch audit columns is deferred until the migration design proves indexes and compatibility; audit evidence is never deleted.

## 4. Existing-data preservation and staged compatibility

1. Verify migrations `0001`–`0003` checksums and database target; take a reviewed backup before production rollout.
2. Create new tables without dropping or rewriting existing objects.
3. Import a reviewed, checksummed operator manifest per organization. It supplies unit identity, country, currency, timezone, locale, tax mode/policy reference, address/phone policy, hours, optional branches, and explicitly approved bootstrap users/scopes. No value is guessed.
4. Create memberships only for bootstrap users explicitly listed in that manifest. All other existing users receive no new operating-unit or branch access.
5. Convert known exact role JSON permissions through a versioned allowlist. Unknown, malformed, deprecated, and wildcard entries are quarantined and grant no Milestone 2.2 permission until individually approved; produce a reconciliation report.
6. Run dual authorization: legacy organization guard plus explicit unit/branch guard. There is no silent group-wide fallback.
7. Enable writes only after backfill completeness and isolation queries pass. Later migration phases may add unit keys to product tables; they are outside this slice.

If required operating-unit configuration or bootstrap authority is absent or invalid, that organization's cutover stops and is reported. The process must not fabricate country, currency, timezone, locale, tax, hours, branch, or membership data.

Finalized INR/USD monetary amounts use `DECIMAL(19,2)`; purpose-specific high-precision rates/unit calculations may use `DECIMAL(19,4)`. Rust uses decimal value objects and midpoint-away-from-zero rounding at named commercial boundaries. APIs transmit currency plus decimal strings. This slice stores configuration only and performs no commercial calculation, but the contract is fixed before later modules.

## 5. Rollback and recovery

The migration is forward-only. Recovery uses backup restore for unrecoverable DDL failure and an additive corrective migration for defects after release. Feature flags/API routing keep new workflows disabled until schema verification succeeds. Backfill operations are idempotent and checkpointed. New tables may be left unused if rollout is aborted; dropping them is not an automatic rollback. MySQL DDL atomicity and lock impact must be rehearsed against representative volume before approval.

## 6. Protected API proposal

All routes remain under `/api/v1`, use typed DTOs, stable errors, optimistic `version`, bounded lists, and server-resolved context.

- `GET/POST /business-groups/{group_id}/operating-units`
- `GET/PATCH /operating-units/{unit_id}`
- `GET/PUT /operating-units/{unit_id}/hours`
- `GET/POST /operating-units/{unit_id}/branches`
- `GET/PATCH /operating-units/{unit_id}/branches/{branch_id}`
- `GET/POST /operating-units/{unit_id}/memberships`
- `PATCH/DELETE /operating-units/{unit_id}/memberships/{membership_id}` (delete means revoke, not physical deletion)
- `PUT /operating-units/{unit_id}/memberships/{membership_id}/branch-scopes`
- `GET /permissions` and protected role/permission assignment endpoints
- `GET /me/authorized-contexts`
- `POST /me/context` validates and returns an effective context; it never grants access
- `GET /operating-units/{unit_id}/audit-events`

Every repository query begins with `organization_id` and `operating_unit_id`; branch queries add `branch_id`. Request path IDs are compared to authenticated context and composite relations. Sensitive writes append audit records atomically.

## 7. Permission and delegation model

The canonical catalogue is deny-by-default. Application services require both permission and resource scope. Role assignment validates that the actor may manage memberships, may assign the target role, and possesses each delegated permission with delegation authority in the target scope. Actors cannot elevate themselves, bypass protected owner policy, remove the last recoverable owner, or grant group-reporting access through a unit role.

## 8. Admin Web and Admin Mobile workflows

Both clients provide the same capabilities and canonical fields:

1. Authorized context selector.
2. Operating-unit list, create, view, and edit.
3. Commercial/location configuration and operating hours.
4. Branch list, create, view, edit, and status management.
5. Member list, invitation/selection, role assignment, scope mode, and branch scopes.
6. Role/permission matrix with delegation constraints.
7. Scoped audit-event list.

Admin Web uses tables, split views, and desktop dialogs/pages. Admin Mobile uses native lists, stacked forms, bottom sheets where accessible, safe areas, and mobile navigation. Neither client contains authorization logic or separately authored field definitions. Pending, empty, validation, authorization, conflict, offline, and retry states are explicit; no simulated success is allowed.

## 9. Delivery sequence and testing gates

### 2.2.0 Contract readiness

- Approve the proposed hierarchy field IDs, permission catalogue/mapping, decimal/rounding policy, operator-manifest schema, branch-scope semantics, outbox policy, and API schemas.
- Add working lint/unit/component tooling and registry/parity validation.
- Gate: documentation validator, parity validator, lint, typecheck, contract tests.

### 2.2.1 Migration rehearsal

- Author migration only after separate approval.
- Rehearse on fresh empty, Phase 1-only, representative populated, and injected-failure disposable schemas.
- Gate: checksum preservation, schema assertions, backfill reconciliation, isolation constraints, query plans, recovery evidence.

### 2.2.2 Rust domain and repositories

- Implement hierarchy value types, configuration validation, memberships, delegation, branch scope, context resolution, and audit transaction boundaries.
- Gate: unit tests plus real MySQL happy/denied/cross-group/cross-unit/cross-branch/stale/concurrent cases.

### 2.2.3 Protected APIs

- Add routes and typed contracts without changing Phase 1 authentication behavior.
- Gate: unauthenticated, unauthorized, non-delegable, wrong unit/branch, inactive membership, stale version, validation, safe error, and audit tests.

### 2.2.4 Admin clients

- Build Admin Web and Admin Mobile from shared canonical metadata/contracts.
- Gate: unit/component/accessibility/localization/parity tests, production web build, Expo checks/exports, browser inspection, and actual iOS/Android device verification. Each evidence category is reported separately.

### 2.2.5 Release readiness

- Re-run Phase 1 security suite, database isolation, runtime health, API integration, and controlled migration rehearsal.
- Gate: no mandatory layer blocked or unexecuted; otherwise milestone remains unverified.

## 10. Acceptance criteria

- One group can safely manage one or more configured operating units and branches.
- Only explicitly active memberships resolve a unit context; branch access follows explicit scope.
- Parent group association alone cannot read or mutate unit/branch data.
- Delegation cannot exceed the actor's approved delegable authority.
- Admin Web and Admin Mobile pass automated canonical-field parity and provide equivalent business capability.
- India/INR and US/USD configuration validation passes independent deterministic tests.
- Migration rehearsals preserve Phase 1 data and checksums and document recovery.
- Audit events identify actor, group, effective unit/branch, action, target, result, and trace safely.
- Phase 1 security regression remains green.
- No customer, catalogue, job, dispatch, payment, or other later-domain implementation is included.

## 11. Approval and remaining gates

The project owner approved these six design baselines on 2026-12-05:

1. approve the proposed hierarchy field IDs;
2. approve `DECIMAL(19,2)` finalized amounts, purpose-specific `DECIMAL(19,4)` calculation values, and midpoint-away-from-zero boundary rounding;
3. approve explicit `all_branches` versus `selected_branches` scope semantics;
4. approve fail-closed allowlisted role translation and manual wildcard review;
5. approve the operator-manifest schema and each production bootstrap manifest; and
6. approve outbox delivery, retention, replay, and dead-letter policy.

Implementation is authorized only within the staged plan. Every production bootstrap manifest, production migration execution, and any later expansion of scope requires separate explicit approval. Mandatory migration, security, parity, build, runtime, browser, and device evidence remains unchanged.

## 12. Outbox policy reserved for later implementation

Milestone 2.2 audit writes remain synchronous database records. When a transactional outbox is introduced, it follows the decision register: at-least-once delivery, aggregate-version ordering, immutable event-ID deduplication, 60-second renewable leases, up to 12 attempts over 24 hours, 30-day delivered payload retention, 90-day dead-letter payload retention, 365-day minimal metadata retention, and permissioned/audited bounded replay. This plan does not create or operate an outbox.
