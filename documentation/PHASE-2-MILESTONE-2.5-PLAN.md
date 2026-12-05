# Fixr — Phase 2, Milestone 2.5 Implementation & Readiness Plan

**Title**: Milestone 2.5 — Customers, Customer Addresses & CRM  
**Status**: **Plan Finalized — Awaiting Implementation Authorization (Implementation NOT Started)**  
**Date**: 2026-12-05

---

## 1. Confirmed Scope and Boundaries
- **In Scope**:
  - Proposed forward-only migration `0007_customers_and_addresses.sql` (not yet created).
  - Admin Web & Admin Mobile **A5 Customers (CRM)**: Customer list (Name, Phone, Email, Total jobs, Total spend, Status, Last booking, search/filters/sorting/pagination/export) and Customer profile (Name, Phone, Email, Saved addresses, Job history, Invoices, Notes, Tags, Status: Active/Blocked, Reviews given).
  - Customer Mobile **P10 Saved Addresses**: Add, view, edit, delete, and set default address (Label, Full address, Map pin, Default address).
  - Technician Mobile: Read-only minimum customer/address projection for authorized assigned jobs only.
- **Out of Scope**:
  - Job creation/dispatch/scheduling (Milestone 2.6+), full customer authentication redevelopment, automatic cross-operating-unit customer sharing.

## 2. Proposed Database Design (`0007_customers_and_addresses.sql`)
- `customers` (`id`, `organization_id`, `operating_unit_id`, `user_id NULL`, `name`, `phone`, `email`, `status ENUM('active','blocked')`, `notes`, `tags JSON`, `version`, `created_at`, `updated_at`) — composite FK `(organization_id, operating_unit_id)` referencing `operating_units(organization_id, id)`.
- `customer_addresses` (`id`, `organization_id`, `operating_unit_id`, `customer_id`, `label`, `address_line1`, `address_line2 NULL`, `locality`, `administrative_area`, `postal_code`, `country_code`, `lat NULL`, `lng NULL`, `is_default BOOLEAN`, `status`, `version`).
- **Invariants**:
  - Customer records are **operating-unit-private**; group membership alone grants zero access.
  - Optional `user_id` link does not grant staff membership.
  - At most one `is_default = TRUE` address per customer (enforced transactionally).

## 3. Proposed API Contracts
- **Admin**:
  - `GET/POST /api/v1/customers`, `GET/PATCH /api/v1/customers/{id}`
  - `GET/POST /api/v1/customers/{id}/addresses`, `PATCH/DELETE /api/v1/customers/{id}/addresses/{addr_id}`
- **Customer Mobile (Self-Service)**:
  - `GET/POST /api/v1/me/addresses`, `PATCH/DELETE /api/v1/me/addresses/{addr_id}`
- **Technician Mobile (Assigned Job Projection)**:
  - `GET /api/v1/jobs/{job_id}/customer-summary` (read-only, only when assigned).

## 4. Security, Privacy & Audit
- All endpoints enforce `security::authenticate` + `organization_id` + `operating_unit_id` + explicit permission (`customer.read`, `customer.manage`).
- Customer PII (phone, email, address) is never logged in `audit_events` metadata or server logs.
- All mutations write `audit_events` transactionally.

## 5. Implementation Sequence & Test Strategy
1. Owner approval of open decisions (Section 6).
2. Create & rehearse `0007_customers_and_addresses.sql` on `fixr_migration_rehearsal`, then apply to `fixr_test`.
3. Implement Rust domain & APIs + unit/MySQL/Axum HTTP integration tests (cross-unit denial, blocked customer, default-address atomicity, PII-safe audit).
4. Implement Admin Web, Admin Mobile (100% parity), Customer Mobile (`P10` addresses), and Technician Mobile projection.
5. Run `cargo fmt --check`, `cargo test --workspace`, `cargo test --workspace -- --ignored`, `pnpm -r typecheck`, `pnpm validate:phase2`, `@fixr/admin-web build`, and browser/runtime checks.

## 6. Approved Owner Decisions & Mandatory Technical Conditions
### Approved Owner Decisions (2026-12-05)
1. **Duplicate customer detection**: Soft duplicate warnings based on normalized phone/email; no unique phone constraint; no auto-merge; warnings must not disclose another customer's private information.
2. **Customer CSV export**: Maximum 5,000 rows per export; operating-unit authorization enforced; export activity recorded in `audit_events` without customer PII.
3. **Map pin**: Optional `(lat, lng)` coordinates in V1; no live geocoding provider; validate lat/lng ranges; never infer coordinates from addresses.

### Mandatory Technical Conditions
1. `Total jobs`, `Total spend`, `Job history`, `Invoices`, and `Reviews given` remain empty/zero read-only projections until later milestones implement their real data sources.
2. Default-address changes must be transactionally protected using `SELECT ... FOR UPDATE` so concurrent requests cannot leave multiple default addresses.
3. Migration `0007` must add `UNIQUE KEY uq_customers_org_unit_id (organization_id, operating_unit_id, id)` on `customers` for the composite `customer_addresses` foreign key.
4. `GET /api/v1/customers` must enforce `limit <= 100` (with documented default and safe error response).
5. `scripts/validate-phase2-docs.mjs` must validate A5 customer field parity between Admin Web and Admin Mobile during implementation.
