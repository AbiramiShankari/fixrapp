# ADR-0001: Business hierarchy and access boundary

Status: **Accepted; all six implementation policies owner-approved on 2026-12-05; Milestone 2.2 started under controlled gates**
Date: 2026-12-05

## Context

Phase 1 uses `organizations.id` as `organization_id` on identities, roles, business rows, sessions, invitations, and audit events. Phase 2 requires a precise hierarchy that supports an independent company and multi-country groups without weakening that proven boundary.

## Decision

The hierarchy is:

```text
Business Group (`organizations` compatibility root)
  └─ Operating Unit (country, commercial and primary data-access boundary)
       └─ Branch (operational scope within exactly one operating unit)
```

### Exact identity mapping

- The existing `organizations` row is the **Business Group**. Its primary key remains the existing `organization_id` and continues to be the Phase 1 compatibility/tenant guard.
- An `operating_unit` belongs to exactly one Business Group. Every operating-unit-owned row carries both `organization_id` and `operating_unit_id`; composite foreign keys prove that the unit belongs to the same group.
- A `branch` belongs to exactly one operating unit and therefore one Business Group. Branch-owned relationships carry `organization_id`, `operating_unit_id`, and `branch_id` where the access path benefits from relational enforcement.
- A `user` remains an authenticated identity anchored to one existing `organization_id` for Phase 1 compatibility. Authentication does not itself grant operating-unit or branch access.
- A `user_operating_unit_membership` explicitly grants an active user access to one operating unit and assigns a role. Zero memberships means no operating-unit business-data access.
- A `membership_branch_scope` explicitly grants that membership access to a branch. Membership `scope_mode` is explicitly `all_branches` or `selected_branches`; an empty selected set grants no branch access. `all_branches` deliberately includes future branches and is never inferred from group membership.
- Existing `roles.organization_id` continues to identify group-owned role definitions. Assigning a role to a membership does not bypass unit/branch scope.
- A customer is a future CRM record owned by exactly one operating unit. It is not a staff membership. It may optionally reference a login identity, but no customer login is automatically an employee or unit member.

There is no separate overlapping “company owner” entity. “Organization” in existing schema/API names means the Business Group compatibility root. New product language uses Business Group, Operating Unit, and Branch explicitly.

## Authorization invariants

1. The Rust backend resolves the authenticated user, existing `organization_id`, active operating-unit membership, branch scope, permission, ownership/assignment, and resource version for every sensitive action.
2. Parent group membership alone grants no operating-unit or branch business-data access.
3. Customer records are private to their owning operating unit by default; there is no implicit cross-unit sharing.
4. A job belongs to exactly one operating unit. Cross-unit technician access requires explicit membership authorization and assignment.
5. Group reporting requires a dedicated group-reporting permission and never implies access to operational branch APIs.
6. Authorization is deny-by-default. Client state, hidden controls, tokens containing stale grants, or possession of identifiers are not authority.
7. A user may delegate only permissions marked delegable that the actor is authorized to delegate in the target scope. Wildcard possession does not silently make every permission delegable.
8. Membership, role, permission, and scope changes are transactional, version-checked, and audited.

## Operating-unit commercial configuration

Each operating unit owns country, ISO 4217 base currency, IANA timezone, locale, tax policy reference/version, inclusive/exclusive pricing mode, address policy, phone-region policy, and operating hours. Initial validated pairs are India/INR and United States/USD. Currency conversion is not supported initially. Tax rates are configuration data, never constants.

Money uses fixed-precision decimal values in MySQL and decimal arithmetic in Rust. The recommended policy stores finalized INR/USD amounts as `DECIMAL(19,2)`, high-precision unit/rate calculations as purpose-specific `DECIMAL(19,4)`, and rounds midpoint away from zero only at documented commercial boundaries. APIs use currency plus decimal strings; binary floating point is prohibited. Instants are stored in UTC, while scheduling retains the unit timezone and handles US DST and India Standard Time explicitly.

## Media and event decisions

- Media is private by default. MySQL stores ownership and metadata; access uses short-lived server-authorized operations after unit/resource checks. Unrestricted public object URLs are prohibited.
- WebSocket messages use versioned envelopes and authorized unit/branch channels.
- Durable domain events are appended to a transactional outbox in the same transaction as state changes.
- Proposed baseline delivery is at-least-once, ordered only within an aggregate version stream, with idempotent consumers. The recommended operational policy is 12 attempts over 24 hours, 30-day delivered payload retention, 90-day dead-letter payload retention, 365-day minimal metadata retention, and scoped/audited manual replay only after dry-run and schema compatibility checks.

## Compatibility and consequences

This decision preserves Phase 1 `organization_id` checks as an outer guard while adding a narrower operating-unit boundary. Existing rows are not reinterpreted as branches. A future forward-only migration may create one configured operating unit per existing organization only from an operator-approved manifest. It creates memberships only for explicitly listed bootstrap users; other existing users gain no implicit operating-unit or branch access.

During a staged rollout, a request must pass both the legacy organization guard and the new unit guard. Compatibility reads may derive the default unit only inside a controlled adapter; authorization may never silently fall back to group-wide access.

## Rejected alternatives

- Reinterpreting each `organization` as an operating unit was rejected because it leaves the Business Group without a stable compatibility root and creates ambiguous ownership.
- Treating branches as tenants was rejected because country/commercial policy belongs at operating-unit scope.
- Granting all group members access to all units was rejected because it violates least privilege and the approved sharing policy.
- Replacing Phase 1 identity/security tables was rejected because it creates unnecessary security and migration risk.

## Pre-implementation decision status

The six required recommendations, alternatives, consequences, tests, and approval requirements are recorded in `documentation/architecture/PHASE-2-DECISION-REGISTER.md`:

1. canonical hierarchy field IDs;
2. currency-aware decimal scale and midpoint-away-from-zero rounding;
3. explicit `all_branches` versus `selected_branches` scope;
4. fail-closed, allowlisted legacy permission translation;
5. operator-supplied configuration and bootstrap membership manifests; and
6. bounded outbox retention, replay, and dead-letter operations.

The project owner approved all six recommendations on 2026-12-05 without changing their wording. Their required tests and safeguards remain mandatory. Every production bootstrap manifest requires separate explicit approval. Separately unresolved later choices include approved address/phone libraries, tax provider integration, protected break-glass/last-owner mechanics, and production storage/provider selection.
