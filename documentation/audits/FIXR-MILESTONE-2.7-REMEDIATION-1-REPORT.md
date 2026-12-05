# Fixr — Milestone 2.7 Remediation Pass 1 Report

**Date**: 2026-12-05  
**Scope**: Quote decline, concurrent invoice issuance, and quote draft editing / line-item management

## 1. Implemented Endpoints (`backend/api/src/billing.rs`)
- `PATCH /api/v1/quotes/{id}`: Draft-only quote update (`discount_amount`, `valid_until`, recalculates `total_amount`); returns `409 Conflict` for non-draft quotes.
- `GET/POST /api/v1/quotes/{id}/line-items`, `DELETE /api/v1/quotes/{id}/line-items/{item_id}`: Draft-only line-item CRUD with backend `line_total`, `subtotal_amount`, and `total_amount` recalculation.

## 2. MySQL Integration Test Evidence (`fixr_test`)
- `cargo test -p fixr-api -- --ignored`: **10 passed, 0 failed** (including `billing::remediation1_tests::quotes_decline_edit_and_concurrent_invoice_integration`):
  - Draft quote creation (`201`), line-item add (`201`), draft `PATCH` (`204`), quote `reject` (`204`), repeated `reject` (`409 Conflict`), edit after `reject` (`409 Conflict`).
  - Concurrent `issue_invoice` via `tokio::join!` on two different draft invoices: both returned `200` with distinct sequential invoice numbers.
- `cargo fmt --check`: **Passed**.
- **Milestone 2.8 has NOT been started.**
