# Fixr Milestone 2.2 Foundation Implementation Report

Date: 2026-12-05
Status: **Database and authorization foundation implemented; milestone not complete**

## 1. Approval record

The project owner approved decision-register items D-001 through D-006 on 2026-12-05. The ADR, decision register, plan, roadmap, and progress tracker record the approval without changing the approved meaning. Every production bootstrap manifest and production migration execution remains separately approval-gated.

## 2. Migration design review — passed

Created additive migration `0004_operating_unit_foundation.sql`. It preserves migrations `0001`–`0003` and creates:

- canonical `permissions`;
- `operating_units` and normalized `operating_unit_hours`;
- `branches`;
- normalized `role_permissions`;
- `user_operating_unit_memberships`;
- `membership_branch_scopes`; and
- `operating_unit_bootstrap_runs` for manifest checksum/recovery state.

The design contains organization-leading indexes, composite organization/unit foreign keys, organization-scoped uniqueness, optimistic versions, restrictive deletes, status/check constraints, and 13 approved permission codes. It does not infer or insert organization configuration, units, branches, memberships, role grants, or bootstrap manifests.

## 3. Test-database migration execution — passed

`FIXR_TEST_DATABASE_URL` was resolved without printing credentials and verified as exactly `127.0.0.1:3306/fixr_test`. Preflight confirmed all eight Phase 2 tables were absent and Phase 1 composite indexes were present. Migration `0004` then applied successfully.

Post-migration structure:

- 8 Phase 2 tables;
- 13 canonical permissions;
- 16 foreign keys; and
- 22 check constraints.

No production database or bootstrap manifest was accessed.

## 4. Legacy and backfill verification — passed within authorized scope

Before migration, `fixr_test` contained 10 organizations, 10 roles, 9 users, zero services, zero jobs, valid role JSON, and no wildcard role. These are retained Phase 1 test artifacts.

After migration there were zero operating units, branches, memberships, normalized role grants, or bootstrap runs. Existing users therefore gained no implicit access.

The database-backed synthetic rehearsal ran inside a transaction and rolled back. It verified explicit configuration, explicit membership, canonical permission grants, selected-branch allow/deny behavior, wrong-organization denial, cross-tenant membership FK rejection, cross-unit scope FK rejection, duplicate bootstrap checksum rejection, and zero persisted fixture residue.

No real organization was backfilled because no separately approved bootstrap manifest was supplied.

## 5. Recovery verification — partially passed

Passed:

- transactional synthetic backfill rollback leaves no partial data;
- duplicate `(organization_id, manifest_checksum)` is rejected;
- complete-schema/catalogue guard recognizes migration `0004` as applied and avoids raw rerun;
- non-destructive partial-DDL recovery procedure is documented.

Blocked:

- a full fresh `0001`–`0004` installation and destructive/interrupted-DDL rehearsal require a separately approved empty disposable schema. The established `fixr_test` was not reset, dropped, or recreated.

Because that mandatory layer is blocked, the complete migration gate is not marked verified.

## 6. Rust authorization and repository tests — passed for the implemented foundation

Added domain rules for explicit branch scope, active membership, exact IN/INR and US/USD market pairs, and fail-closed legacy wildcard/malformed permissions. Added a repository authorization query that requires canonical permission, active operating-unit membership, active branch, and explicit branch scope. Legacy JWT/role JSON wildcard authority is not used by the new repository.

Results:

- domain tests: 10 passed;
- workspace tests: 16 passed, 0 failed, 2 ignored database tests;
- explicit hierarchy database test: 1 passed;
- explicit Phase 1 MySQL security regression: 1 passed.

Protected hierarchy HTTP APIs are not yet implemented, so route-level authorization tests remain pending.

## 7. Admin Web/Admin Mobile field parity — contract passed, UI pending

Added equivalent hierarchy manifests for Admin Web and Admin Mobile. The validator compares canonical source, all 26 approved hierarchy field IDs, and all 18 planned actions. Documentation validation passed with 35 modules and 660 unique fields.

No hierarchy screens were implemented, so component, runtime, browser, device, accessibility, and visual parity remain unexecuted.

## 8. Typecheck and builds

- `pnpm typecheck`: passed, 9/9 packages.
- Admin Web production build: passed.
- Technician Mobile Expo export: passed during the workspace build.
- Admin Mobile Expo export: passed to a fresh verification directory.
- Customer Mobile compiled all bundles, but the combined build failed persisting into its existing `dist` directory with Windows `EPERM`; a separate export to a fresh verification directory passed.
- Overall `pnpm build`: failed because of that existing Customer Mobile output-directory lock. This is reported as a failed aggregate command, not a generic build pass.

No browser, device, runtime, or visual verification was performed.

## 9. Exact implementation files

- `database/migrations/0004_operating_unit_foundation.sql`
- `backend/domain/src/organizations.rs`
- `backend/api/src/hierarchy.rs`
- `backend/api/src/main.rs`
- `backend/api/src/test_support.rs`
- `apps/admin-web/contracts/hierarchy-fields.json`
- `apps/admin-mobile/contracts/hierarchy-fields.json`
- `scripts/validate-phase2-docs.mjs`
- `documentation/database/MIGRATION-0004-REHEARSAL.md`
- `documentation/database/MYSQL-OPERATIONS.md`
- architecture/approval/roadmap/progress documents listed in the change report.

## 10. Remaining risks and next approval boundary

- Fresh-schema and interrupted-DDL rehearsal remains blocked without approval for a separate disposable empty schema.
- No production bootstrap manifest is approved; existing organizations remain uncut-over.
- Protected hierarchy APIs, transactional audit writes for commands, role delegation services, context selection, and full repository coverage remain to be implemented.
- Admin Web/Admin Mobile setup screens and their unit/component/accessibility/browser/device tests remain pending.
- Legacy permission translation has policy and fail-closed primitives but no approved production mapping manifest.
- Outbox policy is approved but outbox implementation remains outside this foundation stage.

Next approval is required either for a separately named disposable schema to complete fresh/failure migration rehearsal or for continuation into protected hierarchy APIs and admin setup screens. Production migration and bootstrap manifests remain separately prohibited.
