# Fixr Phase 2 Milestones 2.0–2.1 Report

Date: 2026-12-05
Outcome: **Complete; awaiting review**
Boundary: Phase 2 product implementation (Milestone 2.2+) has **not started**.

## 1. Repository state before this work

The repository already contained the four-client pnpm workspace, a Rust Axum modular-monolith foundation, SQLx/MySQL migrations `0001`–`0003`, Phase 1 authentication and tenant security, a worker binary, and early shared TypeScript packages. Product-domain code beyond authentication was mostly absent. The schema had useful foundations but also future-model constraints: free-text service categories, JSON job addresses, user/customer identity overlap, and organization-only tenancy.

The working tree contained pre-existing uncommitted and untracked work. It was preserved. This milestone did not reset, overwrite, or clean unrelated changes.

## 2. Source inspection

All nine pages of `FSM_Modules_Pages_Fields.pdf` were rendered and visually inspected. The source defines 35 modules: 14 admin, 11 staff/technician, and 10 public/customer modules. Its three-client wording was reconciled with the approved four-app architecture by assigning complete authorized admin field/action parity to both Admin Web and Admin Mobile while keeping platform-appropriate presentation.

## 3. Files created

- `documentation/PHASE-2-ARCHITECTURE.md`
- `documentation/SOURCE-MODULE-TRACEABILITY.md`
- `documentation/CANONICAL-FIELD-REGISTRY.md`
- `documentation/APP-FIELD-PARITY-MATRIX.md`
- `documentation/API-CONTRACT-STRATEGY.md`
- `documentation/REALTIME-EVENT-CONTRACTS.md`
- `documentation/PHASE-2-TEST-STRATEGY.md`
- `documentation/audits/FIXR-PHASE-2-MILESTONES-2.0-2.1-REPORT.md`
- `backend/api/src/error.rs`
- `backend/api/src/authorization.rs`
- `backend/api/src/test_support.rs`
- `backend/domain/src/{organizations,workforce,catalogue,customers,jobs,billing,payments,inventory,support,communications,reporting}.rs`
- `scripts/validate-phase2-docs.mjs`

## 4. Files updated

- `documentation/PHASE-2-PLAN.md`
- `documentation/ROADMAP.md`
- `documentation/PROGRESS.md`
- `backend/api/src/main.rs`
- `backend/api/src/security.rs`
- `backend/domain/src/lib.rs`
- `packages/shared-types/src/index.ts`
- `packages/design-system/src/index.ts`
- `package.json`

## 5. Architecture decisions

- Preserve four independent clients and one Rust/Axum/SQLx/MySQL modular monolith.
- Treat the Rust server as the authority for tenancy, permissions, price, ownership, and lifecycle transitions.
- Evolve tenancy toward business group → operating unit → branch, with explicit memberships and operating-unit context; retain `organization_id` compatibility until a reviewed migration plan exists.
- Model country, currency, timezone, tax, phone, and address policy at the operating-unit boundary, with immutable commercial snapshots on transactions.
- Use domain boundaries for organizations, workforce, catalogue, customers, jobs, billing, payments, inventory, support, communications, and reporting.
- Use stable API error envelopes, versioned WebSocket event envelopes, transactional outbox delivery, private media references, structured audit events, and correlation-safe logs.
- Keep Admin Web and Admin Mobile at field/action parity; presentation and device affordances may differ.

## 6. Source-module traceability

All 35 source modules are represented with source screens, destination applications, delivery horizon, implementation status, dependencies, and conflicts. The authoritative mapping is `documentation/SOURCE-MODULE-TRACEABILITY.md`.

## 7. Canonical field registry

The registry contains **634 unique atomic field IDs**. It records inherited source/module metadata plus field label, data type, requiredness, validation, options, role visibility, application coverage, backend ownership, API direction, country sensitivity, and implementation status. The validator rejects duplicate IDs and insufficient source coverage.

## 8. Application parity findings

- Admin Web and Admin Mobile require complete authorized parity for A1–A14.
- Technician Mobile owns the field workflows mapped from S1–S11; privileged administration remains excluded.
- Customer Mobile owns the public/account/booking/history/tracking/review/support/profile workflows mapped from P1–P10.
- Shared fields are canonical contracts, not independently redefined per client.
- “Booked” is a presentation label that must map to canonical requested/confirmed states rather than become a second server state.

## 9. Technician and customer findings

Technician workflows depend on future assignment, job lifecycle, evidence/media, location, communications, invoice/payment visibility, ratings, leave, and profile modules. Customer workflows depend on catalogue discovery, addresses, server-priced booking, lifecycle tracking, history, payments, reviews, support, and profile management. Later-domain dependencies are recorded but not simulated.

## 10. Multi-country model

The proposed hierarchy supports group governance with operating-unit and branch isolation. Membership, authorization, currency, locale, timezone, tax, service area, and data residency choices must be explicit. Cross-unit access is deny-by-default. Decisions still needing approval include customer sharing across units, cross-unit technician assignment, currency conversion, tax-provider integration, data residency, and group-level reporting visibility.

## 11. Backend modularization

The API now has reusable error and deny-by-default authorization modules. Phase 1 integration-test setup is centralized in a test-only helper that verifies an `_test` target, applies only migrations `0001`–`0003` to an empty schema, and never resets a database. Domain namespaces now expose intended boundaries; they contain no Phase 2 product workflows. The canonical `JobStatus` type moved to the jobs namespace with its public re-export preserved.

## 12. Phase 1 preservation evidence

Existing routes and security behavior were retained. `cargo check --workspace`, `cargo test --workspace`, and the explicit database-backed security integration test all passed after modularization. The DB test verified the exact target as `127.0.0.1:3306/fixr_test` without emitting credentials.

## 13. Database and migration status

No migration `0004` or later was created. No database reset, drop, recreation, or product-schema change occurred. Migrations `0001`–`0003` remain the only approved migrations and were not edited during these milestones. The verified Phase 1 database remained intact.

## 14. Commands and results

| Check | Result |
| --- | --- |
| `pnpm validate:phase2` | Passed: 35 modules, 634 unique fields |
| `pnpm typecheck` | Passed: 9/9 workspace packages |
| `pnpm test` | Command passed, but all four app scripts report `No tests yet`; this is not test coverage |
| `pnpm install --frozen-lockfile` | Blocked/hung without output and was interrupted; installed workspace dependencies were sufficient for all subsequent checks |
| Admin Web production build | Passed |
| Expo public configuration for all three mobile apps | Passed |
| Admin Mobile Expo export | Passed |
| Technician Mobile Expo export | Passed |
| Customer Mobile Expo export | Passed to a fresh output directory |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --workspace` | Passed |
| `cargo test --workspace` | Passed: 11 passed, 0 failed, 1 ignored DB test |
| Explicit ignored MySQL security integration test | Passed: 1/1 against verified `fixr_test` |
| `git diff --check` | Passed; line-ending warnings only |
| Lint | Not available: no workspace package defines a `lint` script |

## 15. Failures and warnings

- The first Customer Mobile export compiled bundles but Windows returned `EPERM` while reusing an existing output directory. Re-export to a fresh directory passed.
- Expo reported that `NO_COLOR` was ignored because `FORCE_COLOR` was set; this did not affect builds.
- Frozen dependency installation produced no output and did not terminate; it was interrupted. No dependency change was required.
- `pnpm test` currently proves task wiring only, not application behavior. Meaningful frontend tests remain a required gate before feature delivery.
- No browser or physical-device visual verification was performed or claimed.

## 16. Risks

- Tenant hierarchy migration must preserve Phase 1 organization isolation throughout rollout.
- The current schema needs careful forward-only normalization for customers, addresses, service categories, and job snapshots.
- Commercial and support statuses depend on later modules and must not be prematurely enabled.
- WebSocket revocation fan-out, shared rate limiting, key rotation, media storage, outbox processing, and frontend session handling remain foundations to complete deliberately.
- A canonical-field registry this broad needs automated generation/validation as contracts become executable.

## 17. Unresolved approvals

Approval is required for hierarchy naming and migration strategy, cross-unit data-sharing rules, permission catalogue governance, customer identity linking, status-transition compatibility, idempotency policy, media provider, event retention, tax/currency behavior, and the first Milestone 2.2 product slice.

## 18. Acceptance outcomes

Milestone 2.0 acceptance: **Passed**. Required architecture, traceability, canonical fields, parity, API, realtime, testing, deployment, audit, and multi-country decisions are documented and machine-checked.

Milestone 2.1 acceptance: **Passed**. Safe modularization compiles, formats, and tests; Phase 1 database-backed security remains verified; no product feature or migration was introduced.

## 19. Recommended next step

Review and approve the unresolved architecture decisions first. Then begin Milestone 2.2 with the smallest vertical slice: operating-unit/branch context and explicit membership authorization, protected by a forward-only migration, tenant-isolation tests, API contract tests, and Admin Web/Admin Mobile parity checks.

## 20. Stop point

Work stops here. Milestone 2.2, Phase 2 product features, and migration `0004+` have not started.
