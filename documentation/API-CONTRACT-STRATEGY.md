# Fixr API Contract Strategy

Status: Milestone 2.0 contract policy; no product endpoints added.

## Ownership

Rust is authoritative. Domain/application types define semantics; API DTOs define transport projections. TypeScript consumers must be generated or mechanically checked against a versioned API specification. Hand-maintained duplicate enums and validation are temporary and cannot become an independent business-rule source.

Open decision: select a Rust-compatible OpenAPI/schema workflow after a small proof covering UUID, decimal money, tagged enums, validation errors, pagination, and WebSocket event references. Generation must be deterministic and reviewed; generated files must not hide breaking changes.

## HTTP conventions

- Base: `/api/v1`; breaking transport changes require a new version or compatible rollout.
- JSON uses `snake_case` unless the generation decision approves a different repository-wide rule.
- UUID identifiers, RFC 3339 UTC instants, explicit IANA timezone fields for local schedules, ISO country/currency codes.
- Money is an object containing amount in the approved exact representation, currency, and calculation/rounding context; never float.
- Requests use typed DTOs with bounded strings/collections and deny unknown sensitive fields where practical.
- Responses use actor-specific projections; absence of a field is not authorization.
- Lists expose bounded pagination, allowlisted filters/sorts, and stable metadata.
- Retriable creates/actions require `Idempotency-Key`; request-hash mismatch is a conflict.
- Mutable aggregates expose `version`; stale writes return `409 conflict`.

## Error envelope

Phase 1 shape remains stable:

```json
{"error":{"code":"validation_error","message":"Request validation failed"}}
```

Future optional members: `field_errors` keyed by canonical field ID, `correlation_id`, and safe retry metadata. Never expose SQL errors, stack traces, credentials, token material, internal topology, or existence details that enable enumeration.

## Authentication and authorization

Bearer access tokens establish identity but do not alone establish current authorization. Protected handlers validate active session/account, resolve explicit operating-unit/branch membership, check action permission, then verify resource ownership/assignment. Client-provided tenant IDs are filters only after server authorization, never proof.

## Contract change policy

- Additive optional fields: compatible after consumer review.
- New required request fields, enum removals/renames, meaning changes, or required response removal: breaking.
- Enum additions require consumers to handle unknown values safely without silently treating them as success.
- Every contract change records source field IDs, affected applications, migration compatibility, and rollout order.
- API deprecation has telemetry and a removal milestone; no silent endpoint replacement.

## Shared package responsibilities

- `@fixr/shared-types`: generated/checked transport types, canonical identifiers/statuses, no backend decisions.
- `@fixr/validation`: UI feedback schemas derived from canonical contract where feasible; server validation remains authoritative.
- `@fixr/api-client`: auth header, refresh coordination, error decoding, cancellation, idempotency/version headers, typed methods.
- `@fixr/shared-utils`: presentation-safe deterministic helpers only.
- `@fixr/design-system`: visual/interaction tokens and field components, no business rules.

## Validation pipeline

1. Client provides immediate UX feedback from shared contract metadata.
2. Axum/Serde/validator enforce transport constraints.
3. Application/domain enforce permissions, ownership, state, price, concurrency, and cross-entity rules.
4. MySQL constraints provide final relational integrity.

## Contract tests

- Snapshot/compatibility check of the published API schema.
- Rust serialization tests for every enum/error/money/date form.
- Generated TypeScript compiles under strict mode.
- Consumer fixtures parse success and every stable error category.
- Server tests reject unknown/tampered price, tenant, permission, ownership, and state inputs.
- Field registry check maps every implemented source field to request/response/property or explicitly calculated/read-only behavior.

Existing Phase 1 routes remain unchanged in Milestone 2.1.
