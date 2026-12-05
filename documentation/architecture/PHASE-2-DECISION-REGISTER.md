# Fixr Phase 2 Decision Register

Status: **All six recommendations approved by the project owner as the design baseline**
Decision date: 2026-12-05
Scope: Milestone 2.2 implementation is authorized within the approved boundaries; every production bootstrap manifest still requires separate explicit approval.

## Approval record

On 2026-12-05 the project owner explicitly approved D-001 through D-006 with the wording recorded below. Approval fixes these recommendations as the implementation baseline; it does not waive their security constraints, required tests, migration rehearsal, recovery evidence, or release gates. It does not approve any production bootstrap manifest.

## D-001 — Canonical hierarchy field IDs

**Recommended choice.** Adopt the architecture-extension fields recorded under “Milestone 2.2 hierarchy extensions” in `documentation/CANONICAL-FIELD-REGISTRY.md`. Existing A1/A14 fields retain their meaning; new IDs cover context, operating-unit, branch, and membership concepts without reusing or redefining source IDs. Both admin clients consume one machine-readable registry-derived manifest.

**Alternatives considered.** Reusing `F-A14.COMPANY.*` for group, unit, and branch was rejected as ambiguous. Client-local fields were rejected because parity becomes unprovable. Delaying stable IDs until UI work was rejected because it makes contracts drift.

**Security/data integrity.** Stable permission and API mappings prevent clients from silently omitting scope fields. The backend remains authoritative; registry metadata never grants access.

**Consequences.** Shared contracts expose the new IDs; API validation errors refer to them; Admin Web/Admin Mobile manifests must match type, requiredness, options, classification, permissions, and API mapping. Layout metadata may differ.

**Required tests.** Unique-ID and schema validation; unknown/dead ID checks; complete workflow coverage; web/mobile manifest parity; API error-to-field mapping; missing/changed field failure fixtures.

**Owner approval.** **Approved 2026-12-05.** The listed IDs are the canonical baseline; implementation must still pass registry and cross-app parity tests.

## D-002 — Currency-aware decimal scale and rounding

**Recommended choice.** Use ISO 4217 currency metadata. INR and USD both have a two-decimal settlement exponent. Persist finalized monetary amounts as `DECIMAL(19,2)` and high-precision rates/unit calculations as `DECIMAL(19,4)`; percentages/rates use separately named decimal columns with declared scale. Rust uses decimal arithmetic only. Apply midpoint-away-from-zero rounding at explicit line-tax, line-total, invoice-total, refund, and payout boundaries; never round binary floats. Sum already rounded line amounts for payable totals. APIs transmit `{ currency: "INR" | "USD", amount: "decimal-string" }`, never JSON numbers. Store calculation-policy version on future commercial snapshots.

**Alternatives considered.** Minor-unit integers were rejected for this stage because rates and prorated quantities still require a decimal calculation layer. `DECIMAL(19,2)` everywhere was rejected for premature intermediate rounding. Banker's rounding was rejected unless later required by an approved jurisdiction/provider rule. Per-operation ad hoc rounding was rejected.

**Security/data integrity.** Fixed precision prevents float drift and tampered client totals. Currency is derived from the operating unit and cannot be overridden by a request. Overflow, scale, sign, and currency mismatch are rejected server-side.

**Consequences.** Database columns declare purpose-specific precision; Rust value objects carry currency; APIs use strings; clients format by locale but do not calculate authoritative totals. No automatic currency conversion is introduced.

**Required tests.** INR/USD boundaries, midpoint positive/negative, large/zero values, quantity×rate, inclusive/exclusive tax from fixture rates, discounts/refunds, serialization round trips, database precision/overflow, and locale formatting. Golden fixtures document every expected result.

**Owner approval.** **Approved 2026-12-05.** A later legal/provider requirement must be a separately approved versioned policy change.

## D-003 — Branch access representation

**Recommended choice.** Store `scope_mode ENUM('all_branches','selected_branches')` on each operating-unit membership. `all_branches` deliberately covers current and future branches in that unit. `selected_branches` grants only rows in `membership_branch_scopes`; an empty set grants no branch access. Unit-level configuration remains separately permissioned. Parent-group membership and role assignment alone grant nothing.

**Alternatives considered.** Materializing every branch for unit-wide access was rejected because newly created branches would create authorization gaps or require unsafe implicit writes. A nullable branch ID was rejected as ambiguous. Inferring all-branch access from an empty scope set was rejected because empty must fail closed.

**Security/data integrity.** Rust resolves active membership, mode, branch scope, and permission on every branch operation. Composite foreign keys prove that membership and branch belong to the same organization and unit. The UI may hide unavailable branches but is never the enforcement point.

**Consequences.** API responses expose explicit scope mode and selected branch IDs. Scope changes are versioned, transactional, audited, and invalidate/revalidate active context. Database checks/FKs protect relationships; the Rust domain enforces mode/row consistency.

**Required tests.** No membership, inactive membership, group-only user, all-branch current/new branch, selected allowed/denied/empty, cross-group/unit FK rejection, stale scope update, concurrent scope change, API horizontal access, WebSocket channel authorization, and audit evidence.

**Owner approval.** **Approved 2026-12-05.** Every actual `all_branches` grant remains an audited, backend-authorized operation.

## D-004 — Legacy role JSON mapping

**Recommended choice.** Use a versioned, allowlisted translation manifest from exact legacy JSON permission strings to canonical permission codes. Known exact codes map one-to-one. Unknown, malformed, deprecated, or wildcard (`*`) entries are quarantined for manual review and grant no Milestone 2.2 permission. Produce a per-role reconciliation report and checksum before writing normalized `role_permissions`. New endpoints authorize only canonical rows; existing Phase 1 endpoints continue their legacy checks during the compatibility window. Bootstrap roles/actors require an operator-approved manifest—never inferred wildcard expansion.

**Alternatives considered.** Copying JSON strings directly was rejected because unknown semantics become authority. Expanding `*` to every catalogue permission was rejected as privilege escalation. Taking the union of legacy and canonical grants was rejected as unsafe. Silently dropping unknown codes was rejected because it hides lost access.

**Security/data integrity.** Mapping is fail-closed, deterministic, idempotent, organization-scoped, and audited. No user receives a permission absent from both an approved mapping and explicit membership scope. Delegation requires separate `can_delegate` authority.

**Consequences.** A reviewed catalogue/mapping version is release input. Reconciliation must be clean or explicitly waived per role. The legacy JSON column remains unchanged until a later migration proves equivalence and removes it separately.

**Required tests.** Known, unknown, malformed, duplicate, deprecated, wildcard, mixed, cross-organization, rerun/idempotency, reconciliation checksum, dual-path regression, self-elevation, delegation ceiling, and last-owner recovery cases.

**Owner approval.** **Approved 2026-12-05 for the fail-closed mapping policy.** The concrete catalogue/mapping release input, every wildcard/manual exception, and each production bootstrap actor still require reviewed operational approval.

## D-005 — Existing-organization bootstrap manifest

**Recommended choice.** Require an operator-supplied, schema-validated manifest per existing organization containing organization ID, unit code/name, country, currency, IANA timezone, locale, tax pricing mode, optional tax-policy reference, address policy, phone region, operating hours, optional initial branches, and explicitly named bootstrap memberships/scopes. The manifest is reviewed, checksummed, idempotent, and stored as migration evidence without secrets. No values or memberships are guessed.

**Alternatives considered.** Inferring country/currency/timezone from addresses, phone numbers, or server locale was rejected as unreliable. Creating blank active units was rejected because required commercial configuration would be false. Backfilling all active users was rejected because it grants implicit access. Blocking all legacy operation immediately was rejected because Phase 1 compatibility needs a staged cutover.

**Security/data integrity.** Existing users receive no new unit/branch access unless explicitly listed. New unit APIs fail closed without membership. Legacy Phase 1 endpoints retain their existing organization guard during the controlled compatibility period; group membership cannot bypass new unit APIs.

**Consequences.** Migration preparation has a preflight/import phase and completeness report. Missing or invalid manifests stop that organization's cutover without fabricating data. Operators can stage organizations independently behind a feature gate.

**Required tests.** Missing/invalid/duplicate manifest, wrong organization/user/role, country-currency mismatch, invalid timezone/locale/hours, checksum/rerun, partial batch failure, zero implicit memberships, staged compatibility, backup/restore, and recovery continuation.

**Owner approval.** **Manifest policy approved 2026-12-05.** Every production organization's supplied values and bootstrap grants require separate explicit approval before execution.

## D-006 — Outbox retention, replay, and dead-letter operations

**Recommended choice.** Guarantee at-least-once delivery, with ordering only by aggregate ID/version and idempotency by immutable event ID. Lease for 60 seconds with heartbeat; use exponential backoff with jitter and at most 12 attempts over 24 hours before dead-lettering. Retain delivered payloads 30 days, dead-letter payloads 90 days, and minimal non-sensitive delivery metadata 365 days; retention jobs redact/delete payloads while preserving audit evidence. Manual replay requires `outbox.replay`, explicit unit scope, bounded selection, reason, current-schema compatibility validation, dry-run count, idempotent consumers, and an audit event. Automatic cross-version replay is prohibited.

**Alternatives considered.** Exactly-once delivery was rejected as an unrealistic distributed guarantee. Unlimited retry/retention was rejected for operational and privacy risk. Immediate payload deletion was rejected because incident recovery needs a bounded window. Unscoped bulk replay was rejected as dangerous.

**Security/data integrity.** Payloads contain the minimum data needed and remain unit-scoped. Replay cannot bypass current authorization or schema validation. Dead-letter access is restricted and audited. Consumers deduplicate by event ID and reject aggregate-version regressions.

**Consequences.** The future outbox schema needs status, attempts, lease, next-attempt, aggregate/version, schema version, retention timestamps, and safe failure classification. Worker metrics/alerts cover lag, retries, lease expiry, and dead letters. This policy defines contracts only; outbox implementation is outside the current task.

**Required tests.** Transaction rollback, crash after side effect/before acknowledgement, lease expiry, duplicate delivery, aggregate ordering, retry schedule, attempt exhaustion, dead-letter transition, scoped dry-run/replay, unauthorized replay, incompatible schema, retention redaction/deletion, and audit/metrics evidence.

**Owner approval.** **Approved 2026-12-05 as the baseline.** Production retention jobs and replay tooling must still pass privacy, authorization, recovery, and operational verification.

## Approval state

All six recommendations were approved on 2026-12-05. Milestone 2.2 implementation may proceed in controlled stages. Migration `0004` may be designed and rehearsed only under the target guards and non-destructive rules in the approved plan. Production migration execution and every production bootstrap manifest remain outside this approval.

## Pre-implementation invariant review

| Required invariant | Review result |
| --- | --- |
| Existing organizations remain Phase 1 compatible | Confirmed: `organizations.id` remains the Business Group/`organization_id` outer guard; no Phase 1 table or migration is rewritten. |
| Existing users gain no implicit unit/branch access | Confirmed after correction: only users explicitly named in an approved bootstrap manifest receive memberships. |
| Group membership cannot bypass unit membership | Confirmed: new protected APIs require an active operating-unit membership plus permission and branch scope where applicable. |
| Composite FKs enforce consistency | Confirmed in the proposed schema: tenant-owned relationships carry `organization_id`; unit/branch/membership relations use composite organization/unit keys. Exact DDL still requires migration review and rehearsal. |
| Branch scope is enforced in Rust | Confirmed as a mandatory application-service/repository invariant and direct API test; UI visibility is non-authoritative. |
| Backfill/recovery is non-destructive | Confirmed by additive forward-only design, manifest preflight, idempotent checkpoints, staged enablement, backup/restore, and corrective-migration recovery. |
| Admin parity is testable | Confirmed: approved stable IDs plus registry-derived workflow manifests support automated field/action comparison. |
| Missing business configuration is not assumed | Confirmed: absent/invalid operator values stop the affected organization's cutover; no country, currency, timezone, locale, tax, hours, branch, or membership data is guessed. |
