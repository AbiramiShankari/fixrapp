# Fixr Milestone 2.5 Completion Report

**Milestone**: Customers, Customer Addresses & CRM  
**Date**: 2026-12-05  
**Status**: **Implemented & Verified — Ready for Owner Review**

## 1. Migration `0007_customers_and_addresses.sql`
- Rehearsed on `fixr_migration_rehearsal` and applied to `fixr_test` (`127.0.0.1:3306`).
- Created `customers` (with `UNIQUE KEY uq_customers_org_unit_id`) and `customer_addresses` (with `lat`/`lng` range checks and composite FK to `customers`).

## 2. Backend & Safeguards (`backend/api/src/customers.rs`)
- `GET/POST /api/v1/customers` (enforces `limit <= 100`, soft duplicate warning without PII disclosure, honest `0` / `"0.00"` projections).
- `GET/PATCH /api/v1/customers/{id}`, `GET /api/v1/customers/export` (CSV capped at 5,000 rows).
- `GET/POST /api/v1/customers/{id}/addresses`, `PATCH /api/v1/customers/{id}/addresses/{addr_id}/default` (`SELECT ... FOR UPDATE` transactional default-address locking).
- `GET /api/v1/me/addresses` (Customer Mobile P10), `GET /api/v1/jobs/{job_id}/customer-summary` (Technician deny-by-default projection).

## 3. Four-Application Coverage
- **Admin Web**: `apps/admin-web/app/customers/page.tsx` (`/customers`).
- **Admin Mobile**: `apps/admin-mobile/app/customers.tsx`.
- **Customer Mobile**: `apps/customer-mobile/app/addresses.tsx`.

## 4. Verification Results
- `cargo fmt --check`, `cargo check --workspace`: **Passed**.
- `cargo test --workspace`: **19 passed, 0 failed, 6 ignored**.
- `cargo test --workspace -- --ignored` (against `fixr_test`): **6 passed, 0 failed** (including `customers_and_addresses_integration`).
- `pnpm -r typecheck`: **Passed, 9/9 packages**.
- `pnpm validate:phase2`: **Passed** (35 modules, 660 unique fields; 26-field Admin hierarchy parity).
- `@fixr/admin-web` production build: **Passed** (`/customers`, `/catalogue`, `/team`, `/hierarchy` prerendered).
- `git diff --check`: **Passed**.
