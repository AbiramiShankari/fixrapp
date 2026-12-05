# Fixr — Phase 2, Milestone 2.3 Implementation & Readiness Plan

**Title**: Milestone 2.3 — Roles, Invitations, and Team  
**Status**: **Planned — Awaiting Owner Approval (Implementation NOT Started)**  
**Date**: 2026-12-05

---

## 1. Milestone Objectives and Boundaries
- **Objectives**: Implement complete role management, permission-delegation ceilings, audited staff invitations, team/staff lifecycle management (activation/deactivation with immediate session revocation), and technician self-service profile projections.
- **In Scope**: Migration `0005`, Rust domain/API modules for roles, permissions, invitations, and team/staff, Admin Web & Admin Mobile parity screens, Technician Mobile self-service profile projection, and full security/E2E gates.
- **Out of Scope**: Service catalogue, areas, pricing, customers, jobs, dispatch, billing (Milestone 2.4+).

## 2. Detailed Implementation Sequence
1. **Owner Approval**: Approve migration `0005` design, last-owner/protected-role guardrails, and invitation token TTL/revocation policy.
2. **Database (`0005_roles_invitations_team.sql`)**: Forward-only additive migration adding team/staff profile metadata, invitation lifecycle columns/indexes, and protected-role/last-owner constraints; rehearse on `fixr_migration_rehearsal`.
3. **Rust Domain & API**:
   - Permission catalogue & delegation ceiling (acting user cannot grant permissions they do not hold or non-delegable permissions).
   - Role CRUD + protected-role & last-owner guards + optimistic `version` checks.
   - Invitation issuance, listing, resend, and revocation (hashed tokens, TTL, single-use, transactional `audit_events`).
   - Team/staff listing, operating-unit/branch assignment, and deactivation (atomic `auth_sessions` revocation).
   - Technician self-service profile projection (`GET /api/v1/team/me`).
4. **Admin Web & Admin Mobile**: Field-equivalent Role, Permission, Invitation, and Team management screens connected to Rust APIs.
5. **Technician Mobile**: Self-service profile/assignment projection screen.
6. **Verification**: Unit, MySQL, Axum HTTP route-level, concurrency, parity, build, and browser/device checks.

## 3. Backend and Database Design
- **Migrations `0001`–`0004`**: Preserved unchanged.
- **Migration `0005` (additive)**:
  - `staff_profiles` (scoped by `organization_id`, `user_id`, `operating_unit_id`, `status`, `version`).
  - `roles` extensions (`is_protected`, `version` for optimistic concurrency).
  - `invitations` extensions (`operating_unit_id`, `branch_scope_mode`, `revoked_at`, `revoked_by`).
- **Transactional Audit**: Every role, permission, invitation, and staff-status mutation writes to `audit_events` in the same transaction.

## 4. API Contracts
- `GET /api/v1/roles`, `POST /api/v1/roles`, `PATCH /api/v1/roles/{role_id}`, `DELETE /api/v1/roles/{role_id}`
- `GET /api/v1/permissions` (with `delegable` flag)
- `PUT /api/v1/roles/{role_id}/permissions` (enforces delegation ceiling)
- `GET /api/v1/invitations`, `POST /api/v1/invitations`, `POST /api/v1/invitations/{id}/revoke`
- `GET /api/v1/team`, `PATCH /api/v1/team/{user_id}/status` (revokes active `auth_sessions` on deactivation)
- `GET /api/v1/team/me` (Technician self-service projection)

## 5. Four-App Screen and Module Impact
- **Admin Web**: `/team`, `/roles`, `/invitations` (full CRUD, filters, search, loading/empty/error/success states).
- **Admin Mobile**: Native screens for Team, Roles, and Invitations with 100% field/action parity with Admin Web.
- **Technician Mobile**: Read-only self-service profile & assigned unit/branch projection.
- **Customer Mobile**: No impact.

## 6. Canonical Field Coverage
- Covers `F-A1.*` (Team, Roles, Permissions, Invitations) and `F-T1.*` (Technician profile projection) from `documentation/CANONICAL-FIELD-REGISTRY.md`.

## 7. Authorization Matrix
- Deny-by-default; requires `organization_id` + active `user_operating_unit_memberships` + explicit permission (`role.manage`, `invitation.manage`, `team.manage`, `team.read_self`).
- Self-elevation, last-owner removal/demotion, and protected-role deletion are rejected with `403`/`409`.

## 8. Test and Acceptance Matrix
- **Rust Unit**: Delegation ceiling, last-owner guard, protected-role guard, version conflict.
- **Axum HTTP + MySQL (`fixr_test`)**: Self-elevation denial, last-owner denial, deactivation revoking `auth_sessions`, cross-tenant denial, invite -> register -> login E2E, concurrent role update conflict (`409`).
- **Frontend & Parity**: `pnpm -r typecheck`, `pnpm validate:phase2`, Admin Web build, Admin Mobile & Technician Mobile Expo exports, browser & device verification.

## 9. Risks and Dependencies
- **Security**: Last-owner lockout, stale JWTs after deactivation (mitigated by `auth_sessions` check in `security::authenticate`).
- **Migration**: Additive `0005` must be rehearsed on `fixr_migration_rehearsal` before `fixr_test`.
- **Parity**: Admin Web and Admin Mobile manifests must be updated and validated via `pnpm validate:phase2`.

## 10. Estimated Implementation Effort
- Migration `0005` + rehearsal: 0.5 day
- Rust domain & Axum APIs + HTTP integration tests: 2 days
- Admin Web, Admin Mobile, Technician Mobile screens: 2 days
- Verification & documentation: 0.5 day

## 11. Explicit Approval Decisions Required
1. Approve Milestone 2.3 scope and migration `0005` design.
2. Approve last-owner and protected-role guardrail rules.
3. Approve invitation token TTL (e.g., 72 hours) and revocation behavior.

## 12. Definition of Done
- Migration `0005` rehearsed on `fixr_migration_rehearsal` and applied to `fixr_test`.
- All Rust unit, MySQL, and Axum HTTP integration tests pass.
- Admin Web, Admin Mobile, and Technician Mobile workflows connected to real APIs with parity validated.
- All builds, typechecks, browser, and device checks pass and documentation is updated.
