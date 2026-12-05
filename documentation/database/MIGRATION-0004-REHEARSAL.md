# Migration 0004 rehearsal and recovery

Status: Milestone 2.2 test rehearsal
Target guard: only `127.0.0.1:3306/fixr_test` for the current execution
Production execution: not approved

## Migration contents

`0004_operating_unit_foundation.sql` is additive. It creates the canonical permission catalogue, operating units, operating hours, branches, normalized role permissions, explicit operating-unit memberships, branch scopes, and bootstrap-run checkpoints. It inserts only the approved global permission codes. It does not create operating units, branches, memberships, role grants, or bootstrap runs and does not alter Phase 1 tables.

## Preflight

Before any execution:

1. Resolve `FIXR_TEST_DATABASE_URL` without printing it.
2. Require host `127.0.0.1`, port `3306`, and database exactly `fixr_test`.
3. Verify Phase 1 tables and composite indexes from migrations `0001`–`0003`.
4. Count all Phase 2 tables. Apply only when none exists. If some but not all exist, stop for recovery review.
5. Record aggregate legacy counts only; do not print credentials, hashes, tokens, or personal values.
6. Confirm no production bootstrap manifest is in scope.

## Existing-data behavior

Migration `0004` is schema-only. Existing organizations, roles, users, services, jobs, sessions, tokens, and audit events are unchanged. Existing users receive no membership. A later bootstrap operation requires a separately approved, checksummed manifest for each production organization. Missing configuration stops that organization's cutover.

Synthetic backfill tests run inside an explicit transaction and roll back their recorded fixture IDs. They prove that group identity and legacy wildcard JSON do not grant branch access, selected-branch scope fails closed, only a listed branch is allowed, cross-organization access is denied, duplicate manifest checksums are rejected, and interruption leaves no partial fixture rows.

## Rerun and recovery

The SQL file is a forward-only migration, not an ad-hoc repeatable script. The guarded runner treats exactly eight valid Phase 2 tables plus the 13 approved permissions as already applied and does not execute the file again. A partial table set, schema mismatch, permission mismatch, or checksum mismatch is a hard stop.

MySQL DDL may commit per statement. If DDL execution is interrupted:

1. Stop application rollout; do not drop or recreate `fixr_test`.
2. Inventory created tables, columns, constraints, indexes, and permission rows.
3. Compare every existing object with the reviewed migration definition.
4. If existing objects match, use a reviewed forward recovery script containing only the missing statements in dependency order.
5. If any object differs, stop and prepare a new corrective migration or restore a reviewed backup into a separately approved database. Never edit migrations `0001`–`0004` after release.
6. Re-run structural, isolation, Phase 1 security, and row-count checks before enabling new routes.

Bootstrap data is transactional and checkpointed by `(organization_id, manifest_checksum)`. A failed transaction rolls back. A committed `failed` checkpoint may be retried only after reviewing the error; identical applied checksums are a no-op at the orchestration layer, while a changed manifest requires a new checksum and approval.

## Required rehearsal matrix

| Scenario | Current method | Approval boundary |
| --- | --- | --- |
| Existing Phase 1 schema | Apply `0004` after exact target and zero-Phase-2-table preflight | Authorized for `fixr_test` |
| Representative populated schema | Existing Phase 1 test artifacts plus transaction-rolled-back synthetic hierarchy fixture | Authorized for `fixr_test` |
| Interrupted backfill/recovery | Transaction rollback, duplicate checksum rejection, and zero-residue assertion | Authorized for `fixr_test` |
| Rerun/idempotency | Guard recognizes complete schema/catalogue and skips raw SQL; bootstrap checksum prevents duplication | Authorized for `fixr_test` |
| Fresh empty installation | Apply `0001`–`0004` to a separately approved disposable empty schema | **Blocked:** no separate disposable schema was approved and `fixr_test` must not be reset |

## Evidence reporting

Report migration design, database execution, structural counts, zero implicit grants, synthetic backfill, recovery/idempotency, Rust tests, parity checks, typecheck/build, and any browser/device work as separate results. A blocked fresh-schema rehearsal prevents the complete migration gate from being marked verified.
