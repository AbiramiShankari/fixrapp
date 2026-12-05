# Fixr Phase 2 Architecture

Status: Milestone 2.0 architecture baseline; product implementation not started.

## Authority and invariants

The nine-page source PDF is the functional baseline. It defines 14 Admin Web modules, 11 Staff Mobile modules, 10 Customer Mobile modules, their pages, fields, required markers, options, role markers, access guidance, lifecycle, and delivery phases. The approved Fixr architecture deliberately splits Staff Mobile into Fixr Admin Mobile and Fixr Technician while preserving every source requirement.

All four clients use one Rust modular-monolith backend, one MySQL system of record, one authorization model, one lifecycle, shared contracts, and shared real-time events. Frontends provide presentation and local interaction only. Rust owns permissions, tenant and operating-unit access, prices, state transitions, ownership, idempotency, and audit decisions.

## Application boundaries

| Application | Boundary | Source coverage |
| --- | --- | --- |
| Fixr Admin Web | Desktop office and owner operations; tables, dashboards, complex configuration | A1-A14 |
| Fixr Admin Mobile | Native administrative equivalent with full authorized field/action parity, reorganized for mobile interaction | Administrative and supervisor portions of S1-S11 plus corresponding A1-A14 workflows |
| Fixr Technician | Assigned-work execution and technician self-service only | Serviceman `[S]` and shared portions of S1-S11 |
| Fixr Customer | Discovery, booking, tracking, payments, support, and customer self-service | P1-P10 |

Field parity means equivalent capability, validation, options, requiredness, and authorized CRUD, not identical layouts. Platform-specific navigation and progressive disclosure are required.

## Backend layering

```text
HTTP/WebSocket adapters -> application commands/queries -> domain policy
                                      |
                                      v
                         infrastructure repositories/providers
                                      |
                                      v
                                  MySQL 8
```

- API adapters parse typed DTOs, authenticate, authorize, call application services, and map safe responses.
- Application services orchestrate transactions, repositories, audit/outbox writes, idempotency, and concurrency.
- Domain modules own invariants, value types, calculations, and transition policy without Axum/SQLx dependencies.
- Infrastructure owns SQLx queries, storage/provider adapters, and worker delivery implementations.
- Worker jobs are durable, idempotent, retryable with jitter, trace-correlated, and poison-message aware. Phase 2.0 defines this contract; no provider delivery is claimed.

## Domain boundaries

| Domain | Responsibilities and owned entities | Dependencies | API/authorization | Publishes / consumes | Database and tests |
| --- | --- | --- | --- | --- | --- |
| Identity and access | Credentials, invitations, sessions, access/refresh tokens, authenticated identity | Organizations, workforce membership | Auth endpoints; status/session checks; deny by default | Publishes identity/session events; consumes membership deactivation | Owns auth tables; crypto, expiry, reuse, denial, integration tests |
| Organizations and operating units | Business groups, operating units, branches, country/currency/timezone/tax/booking configuration | Identity | Configuration APIs; explicit unit membership required | Publishes configuration changes | Future tenant configuration tables; cross-unit and country-policy tests |
| Team and workforce | Staff profiles, roles, permissions, skills, certifications, availability, leave | Identity, organizations | Team/role APIs; no self-elevation or implicit group access | Publishes staff/availability changes; consumes job activity | Workforce tables; delegation, last-owner, tenant/concurrency tests |
| Catalogue and pricing | Categories, services, add-ons, areas, promotions, server price calculations | Organizations | Catalogue APIs; management vs public projections | Publishes catalogue/price changes | Catalogue tables; decimal, tax-policy, area, tamper tests |
| Customers and addresses | Tenant CRM profiles, identity links, addresses, preferences | Identity, organizations | Staff CRM and customer self-service; ownership derived server-side | Publishes customer/address changes | Customer/address tables; ownership, normalization, default-address tests |
| Jobs and dispatch | Bookings, schedules, assignments, lifecycle, checklists, evidence references | Organizations, workforce, catalogue, customers | Role/ownership/assignment-scoped job commands | Publishes job/assignment/status events; consumes availability/catalogue policy | Job/history/assignment tables; exhaustive transitions, races, isolation tests |
| Quotes and invoices | Line items, quotes, invoices, numbering, tax/discount snapshots, documents | Jobs, catalogue, organizations | Billing permissions and customer ownership | Publishes quote/invoice events; consumes job/extra-work changes | Billing tables; arithmetic, immutability, numbering, authorization tests |
| Payments | Payment intents/records, cash, refunds, payout calculations | Billing, jobs, workforce | Payment/refund/payout permissions; provider callbacks verified | Publishes payment/refund events; consumes invoice completion | Payment tables; idempotency, callback, reconciliation, decimal tests |
| Inventory and parts | Parts, stock, movements, suppliers, POs, van stock | Jobs, workforce, organizations | Inventory and technician stock scopes | Publishes stock events; consumes job part usage | Inventory ledger; balance, race, audit, tenant tests |
| Reviews and support | Reviews, moderation, disputes, complaints, tickets, warranty | Jobs, customers, workforce | Customer ownership and support assignment | Publishes review/ticket events; consumes completion/dispute events | Review/ticket tables; eligibility, visibility, assignment tests |
| Notifications and communication | Templates, preferences, messages, broadcasts, chat metadata | All event-producing domains | Audience, participant, and moderation authorization | Consumes outbox events; publishes delivery/chat events | Message/delivery tables; idempotency, privacy, retry tests |
| Reporting and audit | Read models, exports, KPI definitions, immutable audit access | All domains | Scoped reports; sensitive exports permissioned | Consumes domain events/read models | Audit/projection tables; reconciliation, access, export tests |

Database ownership is logical within one MySQL schema. Cross-domain references go through application services and explicit repository interfaces; modules do not mutate another domain's tables directly.

## Business group, operating unit, and branch model

```text
business_group
  -> operating_unit (security/configuration boundary; one country/base currency/timezone)
       -> branch (optional operational subdivision)
```

An independent company has one group and one operating unit. A larger group may have India and US operating units. Parent-group membership grants no operating-unit access. A user requires an explicit active membership and role for each operating unit, plus branch scope where applicable. Jobs, prices, customers, staff assignments, service areas, audit events, and real-time channels carry the operating-unit boundary.

Phase 1 `organizations` and `organization_id` are the Business Group compatibility root and remain the enforced outer tenant boundary. New operating units receive their own identifier beneath that root, and branches belong to exactly one unit. Users require explicit operating-unit membership and branch scope; authentication or parent-group association alone grants no business-data access. The accepted mapping and compatibility consequences are recorded in `documentation/architecture/ADR-0001-BUSINESS-HIERARCHY-AND-ACCESS.md`. No organization/branch migration is authorized by this document.

## Country, currency, timezone, address, and tax boundaries

- One country and base currency per operating unit: initial pairs IN/INR and US/USD.
- Store money as minor-unit integers or fixed-precision decimal according to an approved ADR; never binary floats.
- Store instants in UTC and keep the operating-unit IANA timezone for local scheduling and DST validation.
- Country policy adapters define address fields, postal/phone normalization, and display formatting. Requiredness remains faithful to the source unless an approved country rule adds a stricter requirement.
- Tax mode is configurable as inclusive/exclusive. Rates and registrations are data, never hardcoded. Fixr records calculations and configuration versions but does not claim tax compliance.

## Authorization boundary

Authentication establishes user/session. Authorization resolves explicit operating-unit membership, branch scope, role permissions, resource ownership/assignment, and action policy. Parent membership, client-supplied IDs, hidden buttons, or JWT permissions alone are insufficient proof. Sensitive changes are versioned, transactional, and audited. Permission delegation cannot exceed the actor's grantable authority.

## Job lifecycle contract

Canonical storage states: Requested, Quoted, Confirmed, Assigned, On the way, Arrived, In progress, Completed, Paid, Reviewed; side states Rescheduled, On hold, Cancelled, Disputed.

| From | To | Actors | Preconditions / required data | Rejection examples |
| --- | --- | --- | --- | --- |
| Requested | Quoted | Authorized office staff | Quote exists and is valid | Quote module unavailable, stale job |
| Requested | Confirmed | Customer or authorized staff | Service/address/slot valid; price policy allows direct confirmation | Blocked customer, unavailable service |
| Quoted | Confirmed | Customer or authorized staff on behalf | Accepted valid quote | Expired/declined quote |
| Confirmed | Assigned | Dispatcher/admin/owner | Active eligible technician; no unapproved conflict | Wrong unit, inactive/unqualified technician |
| Assigned | On the way | Assigned technician; authorized override | Scheduled window/action policy | Not assigned, session revoked |
| On the way | Arrived | Assigned technician | Location/OTP policy satisfied where enabled | Invalid OTP/location policy |
| Arrived | In progress | Assigned technician | Required check-in complete | Missing arrival evidence |
| In progress | Completed | Assigned technician; authorized override | Required checklist, summary, evidence/signature/payment-state fields per policy | Missing required completion data |
| Completed | Paid | Payment system or authorized cash workflow | Reconciled payment record | Amount mismatch/unverified callback |
| Paid | Reviewed | Customer | Eligible completed/paid job; one review policy | Wrong customer/duplicate review |

Reschedule, hold, cancel, and dispute are typed commands with allowed source states, actor-specific policy, reason, timestamps, and resume/terminal semantics. Detailed rules remain open decisions until their owning modules are approved. Customer UI may display “Booked” as a presentation grouping for Requested/Confirmed; it is not an extra backend state.

Every accepted command locks or version-checks the aggregate, writes status history and audit/outbox events atomically, and emits a monotonically versioned real-time event after commit. Rejections use stable safe codes. No frontend owns transition logic.

## API and WebSocket contracts

HTTP remains versioned under `/api/v1`; typed DTOs use explicit projections per actor. Contracts are Rust-owned and published to TypeScript through an approved generation/checking path. Lists have bounded pagination and allowlisted filters/sorts. Retryable creates/actions use tenant/actor/route/request-hash idempotency. Optimistic versions prevent lost updates.

WebSocket connections authenticate before upgrade, bind to one resolved operating-unit context, authorize every channel, enforce payload/queue limits, and use event envelopes with event ID, type, schema version, aggregate ID/version, unit ID, timestamp, trace ID, and role-safe payload. Reconnect uses cursor/sequence recovery where supported. Revoked/expired sessions require periodic revalidation or revocation fan-out before production event delivery.

## Media and file storage strategy

MySQL stores metadata and ownership, not large binaries. A future object-storage adapter issues short-lived upload/download authorizations after tenant/resource checks. Media records include operating unit, owner/resource, purpose, MIME allowlist, byte size, checksum, scan state, retention class, and immutable storage key. Clients compress where appropriate but the server verifies MIME, size, checksum, and authorization. No storage provider is selected or implemented in this milestone.

## Outbox and worker strategy

Critical transactions append a versioned outbox event in the same MySQL transaction. The Rust worker leases rows with bounded concurrency, idempotent handlers, exponential backoff with jitter, maximum attempts, poison/dead-letter state, and trace correlation. Delivery records separate event acceptance from provider success. No fake email/SMS/push success is permitted.

## Errors, audit, and logging

All APIs use the stable Phase 1 error envelope. Future validation details use safe field IDs, not internal SQL/stack data. Logs are structured and contain request/trace IDs, action, outcome, safe resource identifiers, latency, and operating-unit context; never passwords, tokens, OTPs, payment data, or raw sensitive payloads. Audit events are append-only and capture actor, effective unit/branch, action, target, before/after summary where safe, timestamp, and trace metadata.

## Design system boundary

The approved palette is already represented in `@fixr/design-system`: royal blue `#1E5BD8`, deep navy `#0F2A52`, orange `#FF7A1A`, sky blue `#8EBBFF`, peach `#FFE6D1`, and cloud white `#F7F9FC`. Tokens and semantic component contracts are shared; web and native implementations remain platform-specific. Admin parity is validated from the canonical field registry, not by sharing screen layout code.

## Deployment and configuration

Four clients deploy independently. API and worker deploy independently from the same Rust workspace and schema version. Secrets come from environment/secret management and never client bundles. Startup validates required configuration. Health/readiness distinguish process health from MySQL/provider readiness. Migrations are an explicit controlled release step, never an application-start side effect.

## Open architecture decisions

The six Milestone 2.2 preparation decisions now have concrete recommendations in `documentation/architecture/PHASE-2-DECISION-REGISTER.md`; all remain pending explicit owner approval. Later-phase decisions still open are:

1. Customer identity linkage policy when one login has customer records in multiple units; records remain unit-private.
2. Protected break-glass/last-owner recovery mechanics.
3. Approved country address/phone libraries, tax provider boundary, and service-area geometry.
4. Reschedule/hold/cancel/dispute transition semantics.
5. Rust-to-TypeScript contract generation tool and OpenAPI ownership.
6. Object-storage and malware-scanning providers.
7. Shared rate limiter and WebSocket revocation mechanism.
