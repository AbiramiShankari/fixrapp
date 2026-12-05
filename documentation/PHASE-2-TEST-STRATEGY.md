# Fixr Phase 2 Test Strategy

Status: Milestones 2.0/2.1 foundation. Compile evidence is not runtime, database, browser, device, or visual evidence.

## Test layers

| Layer | Purpose | Required examples |
| --- | --- | --- |
| Rust domain unit | Pure invariants/calculation/state | Transition matrix, money rounding, delegation, schedule/DST policy |
| Rust application unit | Orchestration with repository fakes | Idempotency, audit/outbox atomic intent, authorization decisions |
| MySQL integration | Real constraints and SQLx mappings | Cross-unit FKs, scoped queries, transactions, locks, migrations, query plans |
| API integration | Axum routes/extractors/envelopes | Auth, permissions, validation, ownership, concurrency, pagination |
| Contract | Rust schema/serialization to strict TS | Enums, errors, money, dates, field IDs, backward compatibility |
| Web component | Accessible interaction | Keyboard/focus/names, error/pending/empty/success, responsive forms |
| Mobile component | Native interaction | Safe areas, back behavior, text scale, offline/permission states |
| E2E | Critical real journeys | Customer booking -> admin assign -> technician execute -> customer timeline |
| WebSocket | Real-time security/reliability | Upgrade/subscription isolation, revocation, ordering, backpressure/reconnect |
| Visual/device | Actual presentation | Defined browsers/viewports and iOS/Android devices; compilation is insufficient |

## Deterministic fixture strategy

- Tests use synthetic data, unique UUID/email/token values, fixed clocks where time matters, and explicit seeded randomness.
- Database tests require `FIXR_TEST_DATABASE_URL` ending `_test`; helpers apply immutable Phase 1 migrations only to an empty schema and validate an existing schema without resetting it.
- Future tests create uniquely named operating units and scope every fixture. Cleanup must target only recorded fixture IDs or use an explicitly approved disposable-schema lifecycle.
- No production credentials, copied personal data, or hidden demo accounts.
- Provider adapters use deterministic contract fakes; a fake cannot be reported as provider E2E success.

## Tenant and branch authorization matrix

Every protected repository/API operation tests:

1. unauthenticated;
2. authenticated without permission;
3. correct permission, wrong operating unit;
4. parent group member without unit membership;
5. correct unit, wrong branch scope;
6. correct role but wrong ownership/assignment;
7. inactive/blocked user or revoked session;
8. authorized success;
9. stale version/concurrent race where mutable;
10. audit record and safe error behavior.

Until operating-unit migrations are approved, branch cases are architecture test specifications, not executable claims.

## Field registry and parity checks

Documentation validation must confirm 35 modules exist, every source screen is mapped, each canonical field has a stable ID/status/destination, and Admin Web/Admin Mobile have equivalent authorized destinations.

The implementation must expose machine-readable Admin Web and Admin Mobile workflow manifests derived from the canonical registry. For every corresponding administrative workflow, the parity test compares:

- stable field ID;
- field type;
- required/optional status;
- allowed enum and dropdown values;
- validation rules;
- editable, read-only, or calculated behavior;
- role and permission requirements; and
- API mapping.

The test fails on a missing required field or any inconsistent definition. Layout metadata is deliberately excluded so responsive desktop/mobile presentation can differ. A business-capability or field-definition exception requires an approved registry/parity-document change; client-local exceptions are invalid. Registry uniqueness, source-module coverage, API-contract references, unknown field IDs, and stale/dead field declarations are also checked in CI.

## Country, currency, time, and operating-hours tests

India and United States configurations use separate deterministic fixtures and fixed clocks. Required cases include:

- INR and USD fixed-decimal precision, parsing, persistence, arithmetic, serialization, and formatting;
- midpoint-away-from-zero rounding at documented line-tax, line-total, invoice-total, refund, and payout boundaries, including half-way and negative/refund cases;
- tax-inclusive and tax-exclusive calculations using fixture-supplied policy/rates, never hardcoded jurisdiction rates;
- Indian and US address validation/normalization, including invalid and optional region-specific fields;
- Indian and US phone parsing/validation/formatting without assuming one universal format;
- UTC ↔ operating-unit timezone conversion;
- US spring-forward gaps and fall-back ambiguity in at least one DST-observing IANA zone;
- Asia/Kolkata behavior without DST assumptions leaking from US logic;
- open, close, overnight, closed-day, holiday/future-policy, and exact operating-hour boundary behavior; and
- long localized labels and country-formatted values in both admin clients.

Fixtures declare country, currency, timezone, locale, tax mode, tax inputs, and expected decimal results. Tests must not infer tax compliance or universal GST/sales-tax behavior.

## Migration test matrix

Every future migration is independently rehearsed against:

1. a fresh empty disposable schema;
2. an existing Phase 1 schema with immutable migrations `0001`–`0003` applied;
3. a representative populated disposable schema with boundary and relationship data; and
4. injected migration failure plus documented recovery/resume behavior.

The harness verifies Phase 1 migration checksums, resulting columns/constraints/indexes, deterministic backfill counts, preserved rows, tenant/unit foreign-key rejection, idempotent recovery steps, and relevant query plans. It records the exact database host/port/schema without credentials.

The established `fixr_test` database is never dropped, reset, or recreated without explicit approval. Destructive experiments require a separately approved, uniquely named disposable schema and exact-target guards. Completed migrations are never rewritten; defects use a new forward-only corrective migration or reviewed backup restore.

Milestone 2.2 migration fixtures include an operator bootstrap manifest. Tests prove that missing country, currency, timezone, locale, tax mode, address/phone policy, hours, or bootstrap authority stops that organization's cutover; no default is inferred. Existing users absent from the manifest receive zero new memberships. Manifest checksums, idempotent reruns, partial-organization failure, staged enablement, and recovery continuation are mandatory.

## Concurrency and idempotency requirements

The complete platform test backlog must include real transactional races for:

- simultaneous job assignments;
- duplicate booking submissions with the same and conflicting idempotency keys;
- duplicate payment requests and callbacks;
- concurrent refresh-token rotation and token-reuse detection;
- concurrent default-address updates;
- stale job updates;
- competing job-status transitions; and
- outbox retry, lease recovery, and duplicate delivery.

Tests use barriers/latches rather than timing-only sleeps, assert exactly one valid winner where required, verify stable replay responses, and inspect resulting audit/history/outbox rows. Transactions, row locks, unique idempotency constraints, optimistic versions, and idempotent consumers are selected by invariant—not used as blanket substitutes for one another. Later-domain tests remain mandatory backlog items and are not claimed by Milestone 2.2.

Branch authorization tests distinguish `all_branches` from `selected_branches`: empty selected scope denies all branches, selected scope denies unlisted/cross-unit branches, and all-branch scope deliberately includes a branch created after the grant. Tests call protected Rust APIs directly so UI hiding cannot satisfy the gate.

Outbox contract tests use the approved recommendation: immutable event-ID deduplication, aggregate-version ordering, 60-second renewable lease, 12 attempts over 24 hours, dead-letter transition, 30-day delivered payload retention, 90-day dead-letter payload retention, 365-day minimal metadata retention, unauthorized/bounded dry-run replay, schema incompatibility denial, payload redaction/deletion, and audit/metrics evidence.

## Accessibility, responsive, localization, and resilience tests

Web component/E2E coverage includes keyboard-only navigation, visible focus, accessible names/labels, form-error association, focus movement after validation and dialogs, responsive layouts, and explicit empty/loading/error/success states. Automated axe checks supplement but do not replace keyboard and browser inspection.

Mobile component/device coverage includes screen-reader labels, dynamic text scaling, safe-area behavior, native back/navigation behavior, permission-denied states, offline actions, reconnect/retry behavior, interrupted requests, and supported device sizes on iOS and Android. Long labels, INR/USD values, Indian/US addresses and phones, timezone names, and validation messages must not clip or hide required actions.

## Milestone 2.1 regression gate

- `cargo fmt --all -- --check`
- `cargo check --workspace`
- `cargo test --workspace`
- Explicit Phase 1 database-backed security test against verified `fixr_test` when available
- `pnpm install --frozen-lockfile`
- `pnpm typecheck`
- available lint scripts (absence reported, not treated as passed)
- shared package tests
- Admin Web production build
- Expo public config and exports for all three mobile apps
- documentation/traceability/parity checks
- `git diff --check`

Phase 1 security regression requires password hashing, claims/signature/expiry, token randomness, invitation registration, invalid credentials, refresh rotation/reuse revocation, inactive account, RBAC denial, tenant FK rejection, and WebSocket subscription isolation.

## Milestone gates for later features

Each feature milestone requires fresh/upgrade migration rehearsal and recovery notes, domain tests, database/API isolation tests, contract generation checks, relevant component/E2E journeys, build/export, and actual browser/device/visual inspection where UI changed.

## Reporting vocabulary

- **Static inspection:** files/schema reviewed only.
- **Type checked:** compiler type analysis only.
- **Compiled/built:** artifact compilation only.
- **Automated test:** named test executed with result.
- **Database integration:** executed against named safe disposable MySQL target.
- **Runtime:** service started and endpoint/lifecycle observed.
- **Browser/device:** inspected in actual browser/device.
- **Visual fidelity:** rendered UI compared against defined expectations.

Blocked/skipped checks remain explicit. No milestone passes by silently omitting environment-dependent security tests.

## Mandatory evidence record

Every executed check records its exact command, target package/service/browser/device/database, result, failure output or safe summary, and evidence location. Reports use separate rows and conclusions for:

1. static/document inspection;
2. formatting and linting;
3. type checking;
4. compilation/build/export;
5. automated unit/component tests;
6. database/API/WebSocket integration tests;
7. runtime endpoint/lifecycle verification;
8. browser interaction/accessibility/visual verification; and
9. physical or emulated device interaction/accessibility/visual verification.

One layer cannot stand in for another. Empty test scripts, compilation, configuration output, or snapshots are not meaningful behavioral coverage. A feature or milestone remains **not verified** whenever a mandatory layer is failed, blocked, skipped, unavailable, or unexecuted.
