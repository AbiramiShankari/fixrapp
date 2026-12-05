# Fixr — Milestone 2.5 Plan Review & Implementation Readiness Audit

**Date**: 2026-12-05  
**Scope**: Read-only review of `documentation/PHASE-2-MILESTONE-2.5-PLAN.md`  
**Executive Verdict**: **READY WITH CONDITIONS**

---

## 1. Scope Completeness
- **PASS**: Covers Admin Web & Admin Mobile **A5 Customers (CRM)** (list + profile), Customer Mobile **P10 Saved Addresses**, and Technician Mobile restricted assigned-job customer projection.
- **Condition**: Explicitly state that `Total jobs`, `Total spend`, `Job history`, `Invoices`, and `Reviews given` on the A5 Customer Profile will return empty/zero read-only projections until Milestones 2.6+ implement jobs, invoices, and reviews.

## 2. Architecture & Security Findings
- **PASS**: Enforces operating-unit-private `customers` and `customer_addresses`, optional `user_id` linking without staff membership, group-only denial, and PII-free `audit_events` metadata.
- **Condition**: Add explicit concurrency protection (`SELECT ... FOR UPDATE` inside a transaction) when toggling `is_default = TRUE` on `customer_addresses` so concurrent requests cannot leave two default addresses.

## 3. Database & API Design Findings
- **PASS**: Proposes forward-only `0007_customers_and_addresses.sql` preserving `0001`–`0006`, with composite `(organization_id, operating_unit_id)` foreign keys.
- **Condition**:
  - Add `UNIQUE KEY uq_customers_org_unit_id (organization_id, operating_unit_id, id)` on `customers` so `customer_addresses` can reference `(organization_id, operating_unit_id, customer_id)`.
  - Enforce pagination limits (`limit <= 100`) on `GET /api/v1/customers`.

## 4. Field Registry & Parity Findings
- **PASS**: Aligns with A5 and P10 canonical fields; requires 100% Admin Web / Admin Mobile parity.
- **Condition**: Update `scripts/validate-phase2-docs.mjs` during implementation to validate A5 customer field parity alongside hierarchy parity.

## 5. Testing & Acceptance Gates
- **PASS**: Covers cross-unit denial, group-only denial, default-address atomicity, blocked customer behavior, Technician assigned-job-only projection, and migration rehearsal on `fixr_migration_rehearsal` before `fixr_test`.

## 6. Owner Decisions Still Needed
1. Duplicate customer detection: soft warning vs. unique `(operating_unit_id, phone)` constraint.
2. CSV export row cap (5,000 rows).
3. Optional `(lat, lng)` map pin without live geocoding provider in V1.

## 7. Confirmation
- **No implementation, migration, or database changes were made.**
