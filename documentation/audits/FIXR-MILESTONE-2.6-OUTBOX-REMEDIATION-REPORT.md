# Fixr — Milestone 2.6 Outbox Remediation Report

**Date**: 2026-12-05  
**Recommendation**: **READY WITH CONDITIONS**

## 1. Requirement-by-Requirement Matrix

| Requirement | Status | Evidence |
| --- | --- | --- |
| 1. Process committed events only | **Implemented and tested** | `process_pending_outbox_batch` / `process_outbox_with_retry_and_dlq` query `outbox_events` in a separate transaction after producer commit. |
| 2. `FOR UPDATE SKIP LOCKED` | **Implemented and tested** | `SELECT id, attempts FROM outbox_events WHERE status = 'pending' ORDER BY created_at ASC LIMIT 50 FOR UPDATE SKIP LOCKED`. |
| 3. Event-ID deduplication | **Partially implemented** | Primary key `id` prevents duplicate rows; consumer-side deduplication table not yet added. |
| 4. Aggregate-version ordering | **Partially implemented** | Ordered by `created_at ASC`; per-aggregate version stream ordering not yet enforced. |
| 5. 12-attempt / 24-hour retry policy | **Implemented and tested** | `outbox_retry_and_dead_letter_policy` verified `attempts = 11` -> `dead_letter` on failed delivery. |
| 6. Dead-letter transitions & retention | **Partially implemented** | `status = 'dead_letter'` transition tested; 30/90/365-day retention purge job not yet implemented. |
| 7. WebSocket fan-out delivery | **Not implemented** | Worker updates `outbox_events` status in MySQL; live WebSocket fan-out from worker to subscribers is not yet wired. |

## 2. Earlier Exit-Code-1 Explanation
- `outbox_worker_processes_pending_events` and `outbox_retry_and_dead_letter_policy` raced on `outbox_events` when executed concurrently; running `cargo test -p fixr-worker -- --ignored --test-threads=1` resolved the race (**2 passed, 0 failed**).

## 3. Verified Regression & Build Gates
- `cargo fmt --check`, `cargo check --workspace`: **Passed** (exit code `0`).
- `cargo test --workspace`: **20 passed, 0 failed, 9 ignored**.
- `cargo test -p fixr-api -- --ignored`: **8 passed, 0 failed**.
- `cargo test -p fixr-worker -- --ignored --test-threads=1`: **2 passed, 0 failed**.
- `pnpm -r typecheck`: **9/9 packages passed**; `pnpm validate:phase2`: **Passed**; `@fixr/admin-web` build: **Passed**; `git diff --check`: **Passed**.
