# Fixr — Milestone 2.7 Remediation Pass 2 Report

**Date**: 2026-12-05  
**Scope**: Customer quote "Ask a question", Admin Mobile invoice list & issue parity, and same-invoice concurrency test

## 1. Implemented Changes
- **Customer Quote Questions** (`backend/api/src/billing.rs`, `apps/customer-mobile/app/quotes.tsx`):
  - Added `POST /api/v1/quotes/{id}/questions` (validates non-empty question `<= 1000` chars, verifies `organization_id` ownership, records `quote.question.submitted` in `audit_events` transactionally).
  - Wired `Ask a Question` input & submit action in `apps/customer-mobile/app/quotes.tsx`.
- **Admin Mobile Invoice Parity** (`apps/admin-mobile/app/billing.tsx`):
  - Added invoice list (`GET /api/v1/invoices`) and `Issue` action (`POST /api/v1/invoices/{id}/issue`) matching Admin Web `/billing`.

## 2. Verification Results
- `cargo fmt --check`, `cargo check --workspace`: **Passed**.
- `cargo test --workspace`: **20 passed, 0 failed, 16 ignored**.
- `cargo test -p fixr-api -- --ignored` (against `fixr_test`): **11 passed, 0 failed** (including `remediation2_quote_questions_and_same_invoice_concurrency`: empty question `422`, valid question `201`, and concurrent same-invoice `issue` returning one `200` and one `409 Conflict`).
- `pnpm -r typecheck`: **Passed, 9/9 packages**.
- `pnpm validate:phase2`: **Passed** (35 modules, 660 unique fields; 26-field Admin hierarchy parity).
- `@fixr/admin-web` production build: **Passed**.
- `git diff --check`: **Passed**.
- **Milestone 2.8 has NOT been started.**
