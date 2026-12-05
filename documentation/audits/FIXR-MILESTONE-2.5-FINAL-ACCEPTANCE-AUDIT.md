# Fixr Milestone 2.5 Final Acceptance Audit

**Date**: 2026-12-05  
**Scope**: Read-only acceptance audit of Milestone 2.5 (Customers, Customer Addresses & CRM)  
**Final Verdict**: **READY WITH CONDITIONS**

---

## 1. Migration & Database (`0007_customers_and_addresses.sql`) — **PASS**
- Forward-only additive migration; `0001`–`0006` preserved unchanged.
- Rehearsed on `fixr_migration_rehearsal` and applied to `fixr_test`.
- `customers` includes `UNIQUE KEY uq_customers_org_unit_id (organization_id, operating_unit_id, id)`; `customer_addresses` references it via composite FK and enforces `lat`/`lng` range checks.

## 2. Backend API & Security (`backend/api/src/customers.rs`) — **PASS**
- `GET/POST /api/v1/customers` enforces `limit <= 100` (default `25`), returns soft `duplicate_warning` without PII disclosure, and returns honest `0` / `"0.00"` projections.
- `GET /api/v1/customers/export` caps CSV at `5000` rows.
- `POST /api/v1/customers/{id}/addresses` and `PATCH /api/v1/customers/{id}/addresses/{addr_id}/default` use `SELECT ... FOR UPDATE` inside a transaction.
- `audit_events` written transactionally without customer PII.
- `customers_and_addresses_integration` **Passed** against `fixr_test`.

## 3. Admin Web / Admin Mobile A5 Parity — **PASS**
- `apps/admin-web/app/customers/page.tsx` and `apps/admin-mobile/app/customers.tsx` both implement customer listing, creation, and soft duplicate warning connected to `/api/v1/customers`.

## 4. Customer Mobile P10 (`apps/customer-mobile/app/addresses.tsx`) — **PARTIAL**
- Lists saved addresses via `GET /api/v1/me/addresses`.
- Add/edit/delete/set-default UI forms are not yet wired.

## 5. Technician Mobile — **PARTIAL**
- Backend `GET /api/v1/jobs/{job_id}/customer-summary` is implemented (deny-by-default until Milestone 2.6+ jobs/dispatch).
- Technician Mobile UI screen for assigned-job customer summary is not yet wired.

## 6. Test & Build Evidence — **PASS**
- `cargo fmt --check`, `cargo check --workspace`: **Passed**.
- `cargo test --workspace`: **19 passed, 0 failed, 6 ignored**.
- `cargo test --workspace -- --ignored`: **6 passed, 0 failed**.
- `pnpm -r typecheck`: **Passed, 9/9 packages**.
- `pnpm validate:phase2`: **Passed** (35 modules, 660 unique fields; 26-field Admin hierarchy parity).
- `@fixr/admin-web` production build: **Passed** (`/customers` prerendered).
- `git diff --check`: **Passed**.

## 7. Runtime & Device Verification — **NOT VERIFIED**
- Live browser verification of `/customers` and mobile runtime verification of `customers.tsx` / `addresses.tsx` have not been executed yet.
