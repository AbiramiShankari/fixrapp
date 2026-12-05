---
name: rust-backend
description: Implement secure Axum/SQLx domain and worker features.
---
# Rust backend rules
Axum handlers translate transport data into application commands; domain modules own invariants; SQLx/external integrations stay in infrastructure. Use typed request/response DTOs, Serde validation, a stable error envelope and correct HTTP status. Never leak internals.

Authentication derives user, role and organization from verified credentials. Every tenant query is organization-scoped. Authorization is checked per action; prices, ownership and transitions are server-derived. Use SQL transactions for status/financial/inventory changes and append audit events atomically. SQL is parameterized. Bound request sizes/rates and use timeouts. WebSocket subscriptions authorize channels and handle backpressure/reconnect. Workers use durable jobs, idempotency keys, retry with jitter, poison handling and trace correlation.

Checklist: threat boundary reviewed; happy/denied/cross-tenant/concurrency tests added; `cargo fmt`, Clippy, tests and build pass; migration compatibility and observability verified.
