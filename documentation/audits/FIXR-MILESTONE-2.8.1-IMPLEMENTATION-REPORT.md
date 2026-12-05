# Fixr — Milestone 2.8.1 Implementation Report
## Security Hardening and Payment Foundation

**Repository:** `C:\Users\HP\.gemini\antigravity\scratch\fixrapp`  
**Milestone:** 2.8 — Payments, Refunds and Payouts  
**Sub-milestone:** 2.8.1 — Security and Payment Foundation  
**Status:** Complete — Awaiting Owner Review (Milestone 2.7 remains **Ready with Conditions**)  

---

## 1. Customer Ownership Security Remediation (First Gate)
- Remediated customer-facing authorization in `backend/api/src/billing.rs`:
  - `list_quotes`, `get_quote` (`GET /api/v1/quotes/{id}`), `accept_quote`, `reject_quote`, `ask_quote_question`, `list_invoices`, and `get_invoice` (`GET /api/v1/invoices/{id}`).
  - For customer-role actors (`claims.role == "customer"`), all reads and writes now enforce `customers.user_id = claims.sub` joined with `organization_id = claims.organization_id`.
  - Staff actors continue to use explicit RBAC (`quotes:read`, `quotes:write`, `invoices:read`).

## 2. Security Test Matrix & Outcomes (`customer_ownership_security_gate`)
Executed against `fixr_test` (`1 passed, 0 failed`):
- Customer A accesses own quote: **200 OK**
- Customer A accesses Customer B's quote: **403 Forbidden**
- Customer A accepts/declines/asks question on Customer B's quote: **403 Forbidden**
- Customer A retrieves Customer B's invoice: **403 Forbidden**
- Cross-organization access: **403 Forbidden**
- Staff with `quotes:read` / `invoices:read`: **200 OK**
- Staff without permission: **403 Forbidden**
- Unlinked customer (`customers.user_id` absent): **403 Forbidden**
- Verified Customer B's quote status remained `sent` and `audit_events` count remained `0`.

## 3. Payment Domain Model (`backend/api/src/payments.rs`)
- Implemented `payments`, `payment_allocations`, `payment_attempts`, `payment_lifecycle_events`, `refunds`, `refund_lifecycle_events`, `payment_ledger_entries`, `payment_idempotency_keys`, `gateway_webhook_events`, and `merchant_settlements`.
- Separated `billing_invoices.status` (`draft`, `issued`, `void`) from `billing_invoices.payment_status` (`unpaid`, `partially_paid`, `paid`, `partially_refunded`, `refunded`).

## 4. Database Migration Details (`database/migrations/0011_payments_and_refunds.sql`)
- Additive, forward-only migration; `0010_quotes_invoices_templates.sql` untouched.
- Rehearsed cleanly on `fixr_migration_rehearsal` and applied to `fixr_test`.
- Uses `BINARY(16)` UUIDs, `DECIMAL(19,2)` amounts, and composite `(organization_id, operating_unit_id)` foreign keys.

## 5. Ledger Design & Balance Derivation
- Append-only `payment_ledger_entries` with `entry_type` (`capture`, `refund`, `reversal`, `settlement_adjustment`) and unique `(organization_id, idempotency_key)`.
- Invoice `payment_status` is derived from `SUM(capture)` and `SUM(ABS(refund))` in `payment_ledger_entries` via `derive_invoice_payment_status`.

## 6. Payment Lifecycle & Payment-Status Rules
- Internal canonical payment statuses: `pending`, `authorized`, `captured`, `failed`, `cancelled`, `partially_refunded`, `refunded`.
- Creating a payment leaves it `pending` and does **not** mark the invoice `paid`.

## 7. Partial Payment & Refund Safeguards
- `create_payment` locks `billing_invoices` with `SELECT ... FOR UPDATE` and rejects allocations exceeding `total_amount - already_allocated` (`409 Conflict`).
- `create_refund` locks `payments` and `billing_invoices` with `SELECT ... FOR UPDATE` and rejects refunds exceeding `captured_amount - refunded_amount` (`409 Conflict`).

## 8. Idempotency Design
- `Idempotency-Key` header required on `POST /api/v1/payments`, `POST /api/v1/payments/{id}/capture`, and `POST /api/v1/payments/{id}/refunds`.
- Stores SHA-256 `request_hash` in `payment_idempotency_keys`; identical replays return the stored response, while payload mismatches return `409 Conflict`.

## 9. Permission Catalogue Changes
- Explicit deny-by-default permissions: `payments:read`, `payments:create`, `payments:capture`, `payments:refund`, `payments:history`, `settlements:read`.
- Technicians are denied payment administration and manual recording.

## 10. API Inventory
- `GET /api/v1/payments`
- `POST /api/v1/payments`
- `POST /api/v1/payments/{id}/capture`
- `POST /api/v1/payments/{id}/refunds`
- `GET /api/v1/payments/{id}/ledger`
- `GET /api/v1/settlements`

## 11. Exact Test & Build Results
- `cargo fmt --check`: **Passed**
- `cargo check --workspace`: **Passed**
- `cargo test --workspace` (unit tests): `fixr-api` **11 passed, 0 failed** (13 ignored); `fixr-domain` **10 passed, 0 failed**; `fixr-worker` **0 passed, 0 failed** (5 ignored).
- `customer_ownership_security_gate` (`fixr_test`): **1 passed, 0 failed**
- `payment_foundation_integration` (`fixr_test`): **1 passed, 0 failed**
- `pnpm -r typecheck`: **Passed** (all packages/apps)
- `pnpm validate:phase2`: **Passed** (`35 modules, 660 unique fields`)
- `git diff --check`: **Passed**

## 12. Known Limitations & Dependencies
- Gateway adapters, live payment links, and webhook signature verification are deferred to **2.8.2+**.

## 13. Confirmation: Razorpay & Stripe Not Started
- **Confirmed:** No Razorpay or Stripe SDKs, API calls, or webhook handlers were implemented in 2.8.1.

## 14. Confirmation: Milestone 2.8.2 Not Started
- **Confirmed:** Milestone 2.8.2 has not started.
