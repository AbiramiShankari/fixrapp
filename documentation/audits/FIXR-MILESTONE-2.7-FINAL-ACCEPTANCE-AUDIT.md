# Fixr — Milestone 2.7 Final Targeted Acceptance Audit

**Date**: 2026-12-05  
**Milestone**: 2.7 — Quotes, Invoices and Templates  
**Executive Verdict**: **READY WITH CONDITIONS**

---

## 1. Source A8 & P4 Field/Action Traceability Matrix

| Source Requirement | App / Page | Backend / DB Support | Evidence | Status | Gap / Recommended Action |
| --- | --- | --- | --- | --- | --- |
| Quote no., Customer, Job, Total, Status (`draft`/`sent`/`accepted`/`rejected`) | Admin Web `/billing`, Admin Mobile `billing.tsx`, Customer `quotes.tsx` | `quotes` table (`0010`), `GET/POST /api/v1/quotes`, `POST /api/v1/quotes/{id}/accept`, `POST /api/v1/quotes/{id}/reject` | `quotes_and_invoices_integration` (**Passed**: create `201`, accept `204`) | **PASS (Core) / PARTIAL (Decline/Send/Edit)** | Add `POST /api/v1/quotes/{id}/send`, `PATCH /api/v1/quotes/{id}` (draft edit), and `reject` test case. |
| Quote line items (`item`, `qty`, `rate`, `tax`), `Discount`, `Valid until`, `Terms` | Admin Web / Mobile | `quote_line_items` (`0010`), `quotes.discount_amount`, `quotes.valid_until` | Schema & `create_quote` inspected | **PARTIAL** | Add line-item CRUD & `terms` field in `billing.rs` + UI quote builder. |
| Customer P4 `Ask a question` | Customer Mobile `quotes.tsx` | Not implemented | Code inspection | **NOT EVIDENCED** | Add `POST /api/v1/quotes/{id}/questions` or inquiry note if required. |
| Invoice no., Customer, Quote/Job, Total, Status (`draft`/`issued`) | Admin Web `/billing`, Admin Mobile `billing.tsx` | `billing_invoices`, `invoice_sequences` (`0010`), `GET/POST /api/v1/invoices`, `POST /api/v1/invoices/{id}/issue` | `quotes_and_invoices_integration` (**Passed**: create `201`, issue `200` `INV-000001`) | **PASS (Core)** | Sequential numbering via `SELECT ... FOR UPDATE` verified. |
| Invoice `Paid` / `Overdue`, `Download PDF`, `Send by email/SMS` | Admin Web / Mobile | `Paid` deferred to Milestone 2.8; PDF/Email/SMS not implemented | Code inspection | **NOT EVIDENCED / DEFERRED** | `Paid` requires Milestone 2.8 payment record; PDF/Email/SMS need provider integration or explicit unavailable state. |
| Document Templates (`Logo`, `Terms text`, `Footer`, `Numbering format`, `Tax settings`) | Admin Web / Mobile | `document_templates` (`0010`), `GET/POST /api/v1/templates` | `quotes_and_invoices_integration` (**Passed**: create `201`) | **PARTIAL** | Add `PATCH /api/v1/templates/{id}`, `numbering_format`, `tax_settings`, and preview. |

---

## 2. Four-Application Coverage & Parity
- **Admin Web** (`apps/admin-web/app/billing/page.tsx`): Lists quotes & invoices, issues draft invoices.
- **Admin Mobile** (`apps/admin-mobile/app/billing.tsx`): Lists quotes; missing invoice list/issue and template management (partial parity).
- **Customer Mobile** (`apps/customer-mobile/app/quotes.tsx`): Lists quotes, Accept/Reject actions; missing invoice viewing and `Ask a question`.
- **Technician Mobile**: No financial admin controls exposed (**PASS**).

---

## 3. Verification Gates (Observed)
- `cargo fmt --check`, `cargo check --workspace`: **Passed**.
- `cargo test --workspace`: **20 passed, 0 failed, 14 ignored**.
- `cargo test -p fixr-api -- --ignored` (against `fixr_test`): **9 passed, 0 failed** (including `quotes_and_invoices_integration`).
- `pnpm -r typecheck`: **Passed, 9/9 packages**.
- `pnpm validate:phase2`: **Passed** (35 modules, 660 unique fields; 26-field Admin hierarchy parity).
- `@fixr/admin-web` production build: **Passed** (`/billing` prerendered).
- `git diff --check`: **Passed**.
- **Native Android/iOS Device Testing**: **Deferred** (not performed).

---

## 4. Smallest Recommended Remediation Plan
1. Add `quotes/{id}/reject` and concurrent `issue_invoice` tests to `quotes_and_invoices_integration`.
2. Add `PATCH /api/v1/quotes/{id}` (draft only), `POST /api/v1/quotes/{id}/send`, and `quote_line_items` endpoints.
3. Bring `apps/admin-mobile/app/billing.tsx` to parity with `apps/admin-web/app/billing/page.tsx` (add invoice list + issue action).
4. **Milestone 2.8 has NOT been started.**
