# Fixr Real-Time Event Contracts

Status: Milestone 2.0 strategy; no new events or delivery behavior implemented.

## Connection boundary

The existing `/api/v1/ws` authenticates before upgrade and tenant-scopes job subscription checks. Production expansion requires operating-unit membership resolution, periodic session/token revalidation or revocation fan-out, bounded queues, heartbeat/idle policy, reconnect recovery, and slow-consumer handling.

## Envelope

```json
{
  "event_id": "uuid",
  "event_type": "job.status_changed",
  "schema_version": 1,
  "occurred_at": "RFC3339 UTC",
  "operating_unit_id": "uuid",
  "aggregate_type": "job",
  "aggregate_id": "uuid",
  "aggregate_version": 12,
  "sequence": 12,
  "trace_id": "opaque-safe-id",
  "payload": {}
}
```

Payloads are projection-specific. Sensitive internal fields are never broadcast to all roles. Clients ignore unknown additive payload members but must not treat unknown event types as successful state transitions.

## Channel authorization

- `job:{id}`: customer owner, assigned technician, or staff with authorized job scope.
- `technician:{id}`: that technician or authorized operational staff.
- `operating_unit:{id}:dispatch`: explicitly authorized dispatch/admin roles.
- `user:{id}:notifications`: that authenticated user only.
- Chat/ticket channels require participant/assignment checks.

Authorization is re-evaluated on subscribe and after relevant membership/assignment changes. Parent-group membership alone grants no channel.

## Planned event catalogue

| Domain | Events (planned) | Primary audiences |
| --- | --- | --- |
| Identity | session_revoked, account_status_changed | Affected user/device |
| Organization | configuration_changed | Authorized staff/clients needing refresh |
| Workforce | technician_availability_changed, assignment_eligibility_changed | Dispatch/admin, affected technician |
| Catalogue | service_published, pricing_changed | Public cache invalidation, authorized staff |
| Customers | customer_profile_changed | Authorized staff, owning customer |
| Jobs | created, assigned, reassigned, status_changed, rescheduled, cancelled, extra_work_requested/decided | Job-authorized participants |
| Billing | quote_sent/accepted/declined, invoice_issued/paid | Job-authorized participants |
| Payments | payment_status_changed, refund_status_changed | Finance-authorized staff, owning customer |
| Inventory | stock_changed, reorder_triggered | Inventory-authorized staff/technician projection |
| Support | review_created/moderated, ticket_status_changed | Authorized participants |
| Communication | message_created, notification_delivery_changed | Conversation participant/recipient |

These are reserved contracts, not implemented functionality.

## Transaction and delivery

Domain mutations append outbox rows in the same transaction as aggregate/history/audit changes. The Rust worker publishes after commit with at-least-once delivery. Consumers deduplicate by `event_id` and apply only newer aggregate versions. Retry, dead-letter, and retention policies require operational approval.

## Reconnect, ordering, and backpressure

- Ordering is guaranteed only per aggregate/channel sequence, not globally.
- Client sends last acknowledged cursor where recovery is supported; otherwise it refreshes authoritative HTTP state.
- Queue and payload limits are explicit. Slow consumers receive a recoverable close/error and must resync.
- Ping/pong and close remain standards-compliant.
- WebSocket messages are hints; HTTP/API state remains authoritative.

## Tests required before event implementation is accepted

Unauthenticated upgrade, expired/revoked session, unauthorized/cross-unit subscription, assignment removal, role-safe projection, ordering/version, duplicate delivery, reconnect/resync, payload bounds, backpressure, and graceful close.
