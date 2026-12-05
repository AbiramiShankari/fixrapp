# Fixr Phase 2 Implementation Proposal

Status: **Milestones 2.0 and 2.1 complete and awaiting review — product feature implementation not started**
Prepared: 2026-12-05
Approval required before any implementation, migration, or database change

## 1. Purpose and phase boundary

Phase 2 should establish the tenant-operating core needed before dispatch, billing, payments, inventory, or analytics: company configuration, teams and permissions, the service catalogue, customer records, and the complete core job lifecycle.

This document governs the proposed product implementation. Milestones 2.0 and 2.1 added documentation, shared contract foundations, and behavior-preserving Rust modularization only. No Phase 2 product feature or migration has been implemented or executed. The four-client architecture remains:

- Fixr Admin Web
- Fixr Admin Mobile
- Fixr Technician
- Fixr Customer

Rust remains the exclusive backend business-logic language. The proposed backend stays an Axum modular monolith using SQLx and MySQL 8. Shared TypeScript packages carry contracts, validation helpers, API client behavior, and design tokens; they do not duplicate Rust business rules.

Explicitly out of Phase 2 unless separately approved: quotes/invoices, payments/refunds/payouts, inventory, promotions, chat, notifications, reviews/tickets, reporting, automatic assignment, live location tracking, external maps, media storage, signatures, and third-party integrations. The job model may reserve clean extension points for those modules but must not simulate them.

## 2. Repository baseline

### Reusable foundation

- Phase 1 authentication: invitation registration, Argon2id passwords, JWT access tokens, rotating refresh tokens, session revocation, account-status checks, safe error envelopes, authentication rate limiting, and audit events.
- Tenant protection: `organization_id` claims, active session validation, tenant-scoped queries, and composite tenant foreign keys.
- Authorization primitive: deny-by-default permission checks accepting explicit permissions or controlled `*`.
- WebSocket foundation: authenticated upgrade and tenant-scoped job subscription check.
- Existing MySQL entities: `organizations`, `roles`, `users`, `services`, `jobs`, `job_status_history`, invitations, sessions, refresh tokens, and audit events.
- Existing shared contracts: canonical job-status constants, role names, API health type, basic API client, Zod login and organization-ID validation.
- Four buildable clients and shared design-system/package boundaries.
- Verified disposable-MySQL test pattern and forward-only numbered migrations.

### Missing foundations to add deliberately

- Rust application/domain/infrastructure module boundaries beyond authentication; the API is currently a binary with handlers in `main.rs` and `security.rs`.
- A shared authenticated application state and reusable authorization extractor/middleware for feature routers.
- Typed pagination, filtering, sorting, validation-error details, optimistic concurrency, idempotency, and consistent list metadata.
- A formal permission catalogue and protected role-management service.
- Organization profile, operating hours, locale/timezone/currency, booking rules, and service-area models.
- Normalized service categories, service-area assignments, customers, and customer addresses.
- A server-owned job transition policy; the current Rust `JobStatus` enum has no transition rules.
- Durable outbox/event infrastructure. Phase 2 may record transactional outbox events but should not add delivery providers.
- Frontend authentication/session integration, typed feature contracts, meaningful component tests, Playwright/device E2E harnesses, and secure mobile token storage.
- Migration ledger/checksum tooling. Existing tests apply SQL files directly; implementation should decide whether to adopt SQLx migrations before `0004`.

### Existing schema constraints that shape the plan

- `services.category` is free text and must be normalized without rewriting migration history.
- `jobs.address` is JSON. A durable address snapshot is useful, but the source customer address needs a normalized relationship.
- `jobs.amount` cannot be trusted as client input. Phase 2 must store a server-derived price snapshot and calculation components.
- `users` currently holds both staff and potential customers. A tenant-owned CRM customer record needs separation from authenticated identity.
- Status values already include later commercial states (`paid`, `reviewed`, `disputed`). Phase 2 should preserve compatibility but authorize only transitions supported by implemented modules.
- `roles.organization_id` is nullable for potential platform roles, while Phase 2 management is tenant-scoped. Platform-role administration remains out of scope.

## 3. Cross-cutting architecture

### Proposed Rust module layout

Before feature delivery, split the backend into testable modules without changing runtime technology:

```text
backend/domain/src/
  auth.rs
  organization.rs
  identity.rs
  catalog.rs
  customer.rs
  job.rs
backend/api/src/
  main.rs
  state.rs
  error.rs
  auth/
  organizations/
  team/
  catalog/
  customers/
  jobs/
```

Handlers translate HTTP data into application commands. Domain modules own invariants and transitions. SQLx repositories own parameterized persistence. Critical changes use transactions and append audit/outbox records atomically.

### API conventions

- Base path remains `/api/v1`.
- Tenant identity always comes from the authenticated principal, never a request organization ID.
- IDs are UUIDs. Timestamps are UTC RFC 3339 at the API boundary and `TIMESTAMP(6)` in MySQL.
- Lists use bounded `page_size` (default 25, maximum 100), opaque or validated cursor/page input, allowlisted sort fields, and `{data, page}` metadata.
- Mutations return `201` for creation, `200` for replacement/action results, and `204` only when no representation is useful.
- Errors retain the Phase 1 envelope and add safe structured validation fields and a correlation ID. Expected codes include `validation_error`, `unauthorized`, `forbidden`, `not_found`, `conflict`, `invalid_transition`, `rate_limited`, and `internal_error`.
- `Idempotency-Key` is required for customer booking creation and recommended for retryable mobile mutations. Keys are tenant-, actor-, route-, and request-hash scoped.
- Mutable aggregate responses include a `version`; updates use `If-Match` or an explicit expected version to prevent lost updates.
- Never accept authoritative price, permission, tenant ownership, or job-state outcomes from a client.

### Permission catalogue

Proposed permissions, stored in existing role JSON initially but validated against a server-owned catalogue:

- `organization.read`, `organization.update`
- `team.read`, `team.invite`, `team.update`, `team.deactivate`
- `roles.read`, `roles.create`, `roles.update`, `roles.delete`, `roles.assign`
- `catalog.read`, `catalog.manage`
- `customers.read`, `customers.create`, `customers.update`, `customers.block`
- `jobs.read_all`, `jobs.read_assigned`, `jobs.create`, `jobs.update`, `jobs.assign`, `jobs.transition`, `jobs.cancel`

Owner is not a client-side bypass. Protected owner authority must be represented by controlled permissions and server rules. A role cannot grant permissions the acting user does not possess, and protected system/owner roles cannot be deleted or demoted in a way that leaves the tenant without an active owner.

## 4. Module A — Organization/company setup and tenant configuration

### Functional scope and workflows

1. Owner completes company profile: legal/display name, contact details, support contact, timezone, currency, locale, and tax-registration metadata.
2. Owner configures weekly operating hours and dated closures.
3. Owner configures booking policies needed by Phase 2: scheduling horizon, minimum lead time, default job duration, cancellation/reschedule reason requirement, and whether customer self-booking is enabled.
4. Authorized staff view effective configuration; owner updates are audited.
5. Client applications consume read-only public-safe branding/locale configuration separately from protected operational configuration.

### Applications

- Admin Web: full owner configuration and validation workflow.
- Admin Mobile: full authorized configuration field/action parity with Admin Web, presented through native mobile workflows. Owner-only actions remain permission-controlled, not platform-disabled.
- Technician Mobile: read timezone, operating context, and support contact.
- Customer Mobile: public-safe company name, locale/currency, booking availability rules, and support contact.

### Proposed API

- `GET /api/v1/organization`
- `PATCH /api/v1/organization`
- `GET /api/v1/organization/operating-hours`
- `PUT /api/v1/organization/operating-hours`
- `GET /api/v1/organization/closures`
- `POST /api/v1/organization/closures`
- `PATCH /api/v1/organization/closures/{closure_id}`
- `DELETE /api/v1/organization/closures/{closure_id}`
- `GET /api/v1/organization/booking-policy`
- `PUT /api/v1/organization/booking-policy`
- `GET /api/v1/public/organizations/{public_slug}` with an explicit safe response projection

### Data and proposed migration `0004_organization_configuration.sql`

- Extend `organizations`: `public_slug`, `legal_name`, `email`, `phone`, `timezone`, `currency_code`, `locale`, `tax_registration_number`, `version`.
- `organization_operating_hours`: tenant ID, weekday, open/closed flag, start/end local time; unique `(organization_id, weekday)`.
- `organization_closures`: tenant ID, local date, optional start/end time, reason; tenant-first indexes.
- `organization_booking_policies`: one row per tenant with scheduling horizon, lead time, default duration, customer-booking flag, cancellation/reschedule rules, and version.
- Do not store secrets or large arbitrary configuration JSON. Explicit columns make validation and evolution reviewable.

### Authorization

- Reads: `organization.read`; carefully projected public endpoint is unauthenticated.
- Mutations: `organization.update`, normally owner-only by seeded policy.
- All protected operations derive tenant from the principal and write audit events.

### Validation and errors

- IANA timezone and ISO 4217 currency allowlists; normalized locale tag.
- Slug uniqueness and reserved-word validation.
- Operating intervals cannot overlap or end before start.
- Closure intervals must be valid in the organization's timezone.
- Booking horizon and lead-time bounds; conflict on stale version.

### Tests

- Domain: hours overlap, timezone-bound closure interpretation, policy bounds.
- Integration: tenant-scoped reads/updates, public projection excludes private/tax fields, stale-version conflict, audit atomicity.
- Web: accessible settings forms, timezone/currency errors, unsaved/stale state.
- Mobile: config read and timezone/currency rendering.
- E2E: owner updates policy in Admin Web; Customer Mobile receives only public-safe effective settings.

### Acceptance criteria

- An authorized owner can configure the tenant without supplying organization identity.
- Unauthorized and cross-tenant updates are denied and tested.
- Every sensitive update is version-protected and audited.
- All clients interpret dates/money using server-provided tenant settings.

## 5. Module B — User accounts, teams, roles, and permissions

### Functional scope and workflows

1. Owner/admin views searchable staff and invitation lists.
2. Authorized manager invites a staff member with a tenant role; invitation can be revoked or reissued without exposing token hashes.
3. Invitee completes the existing Phase 1 registration flow.
4. Authorized manager updates staff profile, role, employment status, skills, service areas, and availability summary.
5. Owner manages custom tenant roles using a server-owned permission catalogue.
6. Manager blocks/deactivates staff; all active sessions are revoked transactionally.
7. Staff views and edits permitted parts of their own profile; self-service cannot change role or status.

Full leave, timesheet, commissions, banking, certification documents, and payouts remain later modules. Phase 2 includes only fields required for assignment eligibility and safe team administration.

### Applications

- Admin Web: complete team, invitation, role, and permission management.
- Admin Mobile: roster/detail, invite if permitted, role/status changes only where policy allows.
- Technician Mobile: own profile and read-only skills/areas/status.
- Customer Mobile: no team administration; receives minimal assigned-technician public projection on jobs.

### Proposed API

- `GET /api/v1/team/users`
- `GET /api/v1/team/users/{user_id}`
- `PATCH /api/v1/team/users/{user_id}`
- `POST /api/v1/team/users/{user_id}/deactivate`
- `POST /api/v1/team/users/{user_id}/reactivate`
- `GET /api/v1/team/invitations`
- `POST /api/v1/team/invitations`
- `POST /api/v1/team/invitations/{invitation_id}/revoke`
- `POST /api/v1/team/invitations/{invitation_id}/reissue`
- `GET /api/v1/roles`
- `POST /api/v1/roles`
- `GET /api/v1/roles/{role_id}`
- `PATCH /api/v1/roles/{role_id}`
- `DELETE /api/v1/roles/{role_id}`
- `GET /api/v1/permissions`
- `GET /api/v1/profile`
- `PATCH /api/v1/profile`

### Data and proposed migration `0005_team_and_roles.sql`

- Extend `roles`: `kind` (`system`/`custom`), `protected`, `version`, `updated_at`; require tenant ownership for Phase 2 managed roles.
- Extend `users`: normalized phone, employee reference, job title, avatar reference placeholder, version; retain security statuses.
- `skills`: tenant-owned name/code/active.
- `user_skills`: composite tenant/user/skill relationship with proficiency/verified flag if approved.
- `user_service_areas`: tenant/user/area relationship, added after service areas exist or deferred to migration `0006`.
- Add invitation lifecycle metadata: revoked/reissued relationship and last-sent timestamp only if a real delivery mechanism is approved; otherwise API returns a one-time invite artifact to an authorized caller and never simulates delivery.
- Ensure composite FKs for every tenant relationship and indexes for tenant/status/role searches.

### Authorization

- Read roster: `team.read`.
- Invite: `team.invite` plus role-assignment ceiling.
- Staff mutation: `team.update`; block/deactivate: `team.deactivate`.
- Role CRUD/assignment: matching `roles.*` permission.
- A caller cannot grant any permission they lack, modify a protected role beyond allowed policy, change their own role, or remove the last active owner.
- Technician self-profile is field allowlisted, not generic user update.

### Validation and errors

- Normalize email/phone according to an approved policy; uniqueness remains per tenant.
- Role names unique per tenant; permissions must exist in the server catalogue.
- Reject empty/unknown permission sets, stale versions, active role deletion, self-elevation, last-owner removal, and cross-tenant IDs.
- Invitation creation is idempotent for the same active tenant/email/role intent; conflicts are explicit.

### Tests

- Domain: permission subset rule, protected role rules, last-owner invariant, status transitions.
- Integration: invite/register path, revoke/reissue, session revocation on deactivation, cross-tenant role/user rejection, concurrent last-owner updates.
- API: every endpoint unauthenticated/unauthorized/happy/validation/conflict cases.
- Web/mobile: permission-driven rendering plus server-denial handling; hidden UI is never the authorization test.
- E2E: owner creates role, invites admin, invitee registers, admin can perform only granted actions; deactivation immediately invalidates sessions.

### Acceptance criteria

- Team and role changes are tenant-scoped, versioned, audited, and enforced server-side.
- No user can elevate themselves or grant authority they do not hold.
- Deactivation revokes active sessions in the same transaction.
- The last active owner cannot be removed or demoted.

## 6. Module C — Service categories, services, pricing, and service areas

### Functional scope and workflows

1. Owner/catalog manager creates ordered categories and publishes/unpublishes them.
2. Manager creates services with fixed, hourly, or quote pricing; description, duration, tax rate, inclusions/exclusions, active state, and category.
3. Manager defines service areas by postal codes in Phase 2. Polygon/map coverage should wait for an approved geospatial strategy.
4. Manager assigns services to areas with optional server-owned surcharge and availability.
5. Customer browses only active/published categories and services available for the selected address.
6. Staff views catalogue and price details appropriate to permissions; technicians receive the booked service snapshot, not authority to alter prices.

Add-ons, promotions, price books, taxes by jurisdiction, bundles, and surge pricing remain out of scope unless approved.

### Applications

- Admin Web: full category/service/area/pricing management.
- Admin Mobile: full authorized catalogue, availability, pricing, and service-area field/action parity with Admin Web.
- Technician Mobile: read service scope and booked price snapshot on assigned jobs.
- Customer Mobile: discovery, service details, address eligibility, and server-calculated estimate.

### Proposed API

- `GET /api/v1/catalog/categories`
- `POST /api/v1/catalog/categories`
- `PATCH /api/v1/catalog/categories/{category_id}`
- `DELETE /api/v1/catalog/categories/{category_id}` (archive when referenced)
- `GET /api/v1/catalog/services`
- `POST /api/v1/catalog/services`
- `GET /api/v1/catalog/services/{service_id}`
- `PATCH /api/v1/catalog/services/{service_id}`
- `POST /api/v1/catalog/services/{service_id}/archive`
- `GET /api/v1/catalog/service-areas`
- `POST /api/v1/catalog/service-areas`
- `PATCH /api/v1/catalog/service-areas/{area_id}`
- `PUT /api/v1/catalog/services/{service_id}/areas`
- `POST /api/v1/public/catalog/availability` with public slug plus normalized postal/address input
- `GET /api/v1/public/organizations/{public_slug}/catalog/categories`
- `GET /api/v1/public/organizations/{public_slug}/catalog/services/{service_id}`

### Data and proposed migration `0006_catalog_and_service_areas.sql`

- `service_categories`: tenant ID, name, slug, description, sort order, published, version.
- Alter `services`: add `category_id`, description, inclusions/exclusions, version, updated timestamp; backfill categories from distinct legacy text before making `category_id` required. Keep the old text column through a compatibility release, then remove only in a separately approved migration.
- `service_areas`: tenant ID, name, active, optional surcharge type/value, version.
- `service_area_postal_codes`: tenant/area/postal-code rows with normalized code and tenant-first uniqueness.
- `service_area_services`: tenant/area/service availability and optional override surcharge.
- Use `DECIMAL`, never floating point, for money/rates. Define currency precision and rounding in the Rust domain.

### Authorization

- Protected reads: `catalog.read`; mutations: `catalog.manage`.
- Public endpoints return only published/active data and server-calculated estimates.
- Price/tax/surcharge inputs are management-only; booking clients submit service/address intent, never totals.

### Validation and errors

- Category/service names normalized and unique within agreed scope.
- Fixed/hourly pricing rules are type-specific; quote services do not expose a fabricated total.
- Duration, tax, and surcharge bounds; currency-consistent decimal scale.
- Cannot hard-delete referenced categories/services; archive with conflict-safe behavior.
- Postal normalization must be country-aware after the country model is approved.

### Tests

- Domain: pricing-type invariants, decimal rounding, area eligibility, surcharge calculation.
- Migration: legacy category backfill, composite FKs, duplicate postal rejection, archived-reference behavior.
- Integration/API: public projection, inactive filtering, cross-tenant denial, tampered-price rejection.
- Web: accessible CRUD, decimal validation, archive conflicts.
- Customer E2E: select address, see only eligible services and server-derived estimate.

### Acceptance criteria

- Catalogue managers can publish a normalized tenant catalogue.
- Customer results contain only active, eligible services.
- Every displayed estimate comes from Rust domain calculation and includes a transparent breakdown.
- Historical jobs remain stable when catalogue records later change or are archived.

## 7. Module D — Customer management and addresses

### Functional scope and workflows

1. Staff creates or finds a tenant customer by normalized contact details.
2. Staff views and updates customer profile, status, notes summary, tags, and saved addresses.
3. Customer registers/signs in through the established identity system and links to the tenant CRM record through a controlled flow.
4. Customer manages only their own addresses and default address.
5. Staff can block a customer from new bookings while retaining history.
6. Technician receives only the contact/address projection required for an assigned job, not the complete CRM record.

Customer notes/tags may be included as basic CRM metadata. Full history, invoices, reviews, privacy export/deletion workflow, and support tickets are later modules, but the schema must retain auditability and avoid hard deletion of job history.

### Applications

- Admin Web: full CRM list, profile, status, and address management.
- Admin Mobile: full authorized customer/profile/address field/action parity with Admin Web.
- Technician Mobile: assigned-job contact and address snapshot only.
- Customer Mobile: own profile and saved/default addresses.

### Proposed API

- `GET /api/v1/customers`
- `POST /api/v1/customers`
- `GET /api/v1/customers/{customer_id}`
- `PATCH /api/v1/customers/{customer_id}`
- `POST /api/v1/customers/{customer_id}/block`
- `POST /api/v1/customers/{customer_id}/unblock`
- `GET /api/v1/customers/{customer_id}/addresses`
- `POST /api/v1/customers/{customer_id}/addresses`
- `PATCH /api/v1/customers/{customer_id}/addresses/{address_id}`
- `DELETE /api/v1/customers/{customer_id}/addresses/{address_id}` (archive when referenced)
- `GET /api/v1/customer-profile`
- `PATCH /api/v1/customer-profile`
- `GET /api/v1/customer-profile/addresses`
- `POST /api/v1/customer-profile/addresses`
- `PATCH /api/v1/customer-profile/addresses/{address_id}`
- `DELETE /api/v1/customer-profile/addresses/{address_id}`

### Data and proposed migration `0007_customers_and_addresses.sql`

- `customers`: tenant ID, optional linked `user_id`, display name, normalized email/phone, status, tags/notes strategy, version, timestamps.
- `customer_addresses`: tenant/customer IDs, label, recipient/contact, address lines, city/region/postal/country, optional validated coordinates, instructions, default flag, active, version.
- Optional `customer_tags` plus join table if searchable tags are approved; avoid opaque JSON for indexed CRM facts.
- Unique rules must account for optional email/phone without forcing unrelated family/office contacts to merge.
- Jobs reference `customer_id` and optionally `customer_address_id`, while preserving an immutable address/contact snapshot on each job.
- Existing `jobs.customer_id -> users` requires a forward-compatible backfill/transition strategy; do not drop the old relationship until data migration and compatibility are verified.

### Authorization

- Staff operations use `customers.*` permissions.
- Customer self-service derives customer linkage from authenticated identity and tenant membership; request IDs do not establish ownership.
- Technicians access contact/address only through an assigned active job.
- Blocking and identity linking are audited sensitive actions.

### Validation and errors

- Country-aware postal/phone normalization after policy approval.
- At least one reliable contact method where business policy requires it.
- Exactly one active default address per customer, enforced transactionally.
- Coordinates must be valid ranges but are not trusted as proof of service-area eligibility.
- Conflict on duplicate/link ambiguity, stale versions, referenced-address deletion, blocked booking, and cross-tenant IDs.

### Tests

- Domain: default-address invariant, block/unblock transitions, contact normalization/linking decisions.
- Integration: composite FKs, customer ownership, assigned-technician projection, address archival, concurrent default changes.
- API: staff vs customer field projections, cross-tenant and horizontal-ownership denial.
- E2E: staff creates a customer/address; customer sees only own record; technician sees only assigned-job contact.

### Acceptance criteria

- CRM records are tenant-owned and distinct from authentication identities.
- Customer self-service cannot enumerate or modify another customer.
- Address history used by jobs remains immutable even when saved addresses change.
- Blocked customers cannot create bookings but historical records remain accessible to authorized users.

## 8. Module E — Core job/booking management and lifecycle

### Functional scope and workflows

1. Customer or authorized staff creates a booking using a customer, eligible service, address, schedule, description, urgency/priority, and optional preferred technician.
2. Rust validates organization policy, customer status, service/area eligibility, schedule bounds, and calculates the immutable price/tax/surcharge snapshot.
3. Authorized staff views queues, filters jobs, edits permitted pre-execution fields, assigns/reassigns a qualified active technician, and records reasons.
4. Customer views own bookings and permitted transitions such as cancellation/reschedule according to policy.
5. Technician views assigned jobs and performs permitted operational transitions.
6. Every transition is validated by a server-owned state machine, uses optimistic locking/transactional row locking, appends status history and audit/outbox records, and returns the authoritative job.

### Proposed status policy

Base path:

`requested -> quoted? -> confirmed -> assigned -> on_the_way -> arrived -> in_progress -> completed -> paid -> reviewed`

Phase 2 implementation should support operational transitions through `completed`. `quoted` is allowed only if a minimal non-financial quote decision is explicitly approved; otherwise quote transitions remain unavailable until the quote module. `paid` and `reviewed` remain recognized historical enum values but cannot be entered without their later modules.

Side-state rules:

- `rescheduled` should be modeled as an event/action that updates schedule and returns to the appropriate pre-service state, not a permanent dead-end status. Final semantics require approval.
- `on_hold` is permitted from approved operational states and requires a reason plus a recorded resume target.
- `cancelled` requires actor-specific policy, reason, and terminal behavior.
- `disputed` should not be enabled until the complaint/ticket module defines ownership and resolution.

### Applications

- Admin Web: complete list/create/detail/edit/assign/transition/history workflow.
- Admin Mobile: monitor, create if permitted, assign/reassign, operational transitions, and approvals within role.
- Technician Mobile: assigned job list/detail and technician-permitted transitions.
- Customer Mobile: create booking, own list/detail, permitted cancel/reschedule, and status timeline.

### Proposed API

- `GET /api/v1/jobs`
- `POST /api/v1/jobs`
- `GET /api/v1/jobs/{job_id}`
- `PATCH /api/v1/jobs/{job_id}` for allowlisted non-status fields
- `POST /api/v1/jobs/{job_id}/assign`
- `POST /api/v1/jobs/{job_id}/transition`
- `POST /api/v1/jobs/{job_id}/reschedule`
- `POST /api/v1/jobs/{job_id}/cancel`
- `GET /api/v1/jobs/{job_id}/history`
- `GET /api/v1/my/jobs` for customer/technician identity-aware projections
- `GET /api/v1/my/jobs/{job_id}`
- WebSocket channel: authorized `job:{job_id}` events with bounded payloads and sequence/version metadata

Prefer explicit command endpoints over a generic status patch so each action has typed validation and authorization. If retained, `/transition` accepts only a server-known command type and expected version.

### Data and proposed migration `0008_jobs_and_lifecycle.sql`

- Alter `jobs`: new customer/address FKs, public booking reference, source, timezone, scheduled duration, version, cancellation/on-hold metadata as appropriate, and immutable price snapshot columns (`currency`, subtotal, tax, surcharge, total, calculation version).
- Preserve address/contact snapshot as bounded JSON or explicit snapshot columns; document the choice in an ADR.
- Strengthen `job_status_history`: typed actor/source, reason code/note, expected/resulting version, metadata bounded JSON, immutable sequence.
- `job_assignments` or assignment history: tenant/job/technician, assigned_by, assigned/unassigned timestamps, reason. Do not lose reassignment history by only overwriting `jobs.technician_id`.
- `idempotency_keys`: tenant, actor, route/action, key hash, request hash, response reference, expiry; unique scoped key.
- `outbox_events`: tenant, aggregate type/id/version, event type, payload, occurred/published timestamps and retry metadata. Phase 2 records events; delivery consumers may remain future work.
- Tenant-first indexes for status/schedule, technician/schedule, customer/created time, and public reference. Inspect query plans with representative data.

### Authorization

- Office-wide list/detail: `jobs.read_all`.
- Technician: `jobs.read_assigned` and assignment relationship; no arbitrary tenant-wide access.
- Customer: authenticated linked customer and job ownership.
- Creation: `jobs.create` or customer self-booking policy.
- Assignment: `jobs.assign`; technician eligibility checked server-side.
- Transitions: `jobs.transition` plus actor/status-specific domain policy.
- Cancellation: `jobs.cancel` plus customer/staff policy.
- Every request scopes tenant from the principal and verifies record ownership/assignment.

### Validation and errors

- Service/customer/address must be active, same-tenant, and eligible.
- Schedule is interpreted in tenant timezone, stored UTC, within booking horizon, and duration positive/bounded.
- Technician must be active, qualified, area-eligible, and not conflicting where conflict rules are implemented.
- Server derives price snapshot; client totals are ignored/rejected.
- State commands require expected version; invalid/stale/concurrent transitions return safe `409` codes.
- Reasons required for decline, cancel, reschedule, hold, and reassignment according to policy.
- Request/media sizes are bounded; attachments remain out of scope rather than accepting unusable placeholders.

### Tests

- Domain table tests for every allowed and denied status transition by actor/role; terminal-state behavior; price snapshot; schedule policy.
- Property/model tests ensure no unauthorized transition path reaches protected states.
- Repository integration: cross-tenant IDs, customer ownership, technician assignment, atomic history/audit/outbox, idempotent creation, optimistic concurrency, assignment races.
- API: authentication, every permission, projections, filters/sorts/pagination, validation/error envelopes.
- WebSocket: unauthenticated upgrade, unauthorized subscription, cross-tenant isolation, event sequence/version, slow-consumer/backpressure behavior, expiry/revocation strategy.
- Web/mobile components: explicit loading/empty/error/offline/pending states, keyboard/accessibility, safe-area/back behavior.
- Cross-app E2E: customer creates booking; admin assigns; technician progresses to completion; customer sees authoritative timeline. Cancellation and concurrent-transition journeys are separate cases.

### Acceptance criteria

- Every job is tenant-, customer-, and assignment-isolated.
- The Rust domain is the sole authority for pricing and transitions.
- Creation is idempotent; concurrent mutations cannot silently overwrite each other.
- Status, assignment, audit, and outbox history commit atomically.
- Each application receives only its role-appropriate projection.
- The approved end-to-end booking-to-completion journey passes across the real API and disposable MySQL database.

## 9. Dependencies and implementation order

```text
Architecture/contracts
  -> Organization configuration
  -> Roles/team foundation
  -> Categories/services/service areas
  -> Customers/addresses
  -> Jobs/status lifecycle
  -> Cross-application journey hardening
```

Organization settings establish timezone/currency/booking policy. Team roles establish authorization and technician eligibility. Catalogue and service areas establish bookable intent and server pricing. Customers/addresses establish ownership and service location. Jobs can then reference stable versions/snapshots rather than temporary fields.

## 10. Small, independently verifiable milestones

### Milestone 2.0 — Approved architecture and contracts

Deliverables: ADRs for customer identity, address snapshots, transition policy, migration runner, permission catalogue, API conventions, and Rust module boundaries; typed contract skeletons only after approval.

Testing gate: documentation link check; OpenAPI/contract review if adopted; no runtime/database mutation. Exit requires approval of the decisions in section 12.

### Milestone 2.1 — Backend modularization and test harness

Deliverables: extract reusable state/error/authz/router infrastructure without changing Phase 1 behavior; add integration fixture utilities and migration ledger decision.

Testing gate: Phase 1 database test still passes unchanged in behavior; `cargo fmt`, Clippy, `cargo check`, `cargo test`; API authentication regression; no new feature endpoint.

### Milestone 2.2 — Organization configuration

Preparation status: architecture decision accepted in principle and detailed implementation plan prepared; implementation has not started. The governing plan is `documentation/MILESTONE-2.2-IMPLEMENTATION-PLAN.md` and the hierarchy decision is `documentation/architecture/ADR-0001-BUSINESS-HIERARCHY-AND-ACCESS.md`.

Deliverables after separate approval: proposed migration `0004`, Business Group/Operating Unit/Branch Rust domain and repositories, explicit memberships and branch scopes, canonical permissions and delegation, protected APIs, audit events, and field-equivalent Admin Web/Admin Mobile setup workflows.

Testing gate: fresh, Phase 1 upgrade, representative populated, and failure/recovery migration rehearsals; domain/database/API isolation and concurrency tests; automated field parity; India/INR and US/USD country/time/currency tests; meaningful web/mobile unit and component tests; working lint; accessibility/localization; production builds; and separately reported browser and device verification. No blocked or unexecuted mandatory layer may be described as verified.

### Milestone 2.3 — Roles, invitations, and team

Deliverables: migration `0005`, permission catalogue and assignment ceiling, team/invitation/role APIs, field-equivalent Admin Web/Admin Mobile workflows, and technician self-service projections.

Testing gate: self-elevation, last-owner, protected-role, deactivation/session-revocation, cross-tenant, concurrency, and invite/register E2E tests; all workspace builds.

### Milestone 2.4 — Service catalogue and areas

Deliverables: migration `0006` with legacy-category backfill, catalogue/area/pricing domain and APIs, Admin Web management, customer discovery reads.

Testing gate: migration upgrade/fresh tests, decimal pricing/rounding, public projection, tampered-price, area eligibility, archive/reference tests; customer discovery E2E.

### Milestone 2.5 — Customers and addresses

Deliverables: migration `0007` with safe legacy relationship strategy, CRM APIs, Admin Web/Admin Mobile views, Customer Mobile self-service, technician projection.

Testing gate: identity linkage, ownership, default-address concurrency, archive/history, blocked booking, cross-tenant/horizontal-access tests; staff/customer/technician E2E projections.

### Milestone 2.6 — Job creation and staff operations

Deliverables: first portion of migration `0008`, server price/address snapshot, idempotent booking, job lists/details/assignment, Admin Web/Admin Mobile and customer creation UI.

Testing gate: price tampering, idempotency replay/mismatch, tenant/customer ownership, assignment eligibility/race, query plans, accessibility and mobile offline-retry behavior.

### Milestone 2.7 — Job lifecycle and technician execution

Deliverables: transition state machine, history/audit/outbox atomicity, Technician Mobile job flow, customer/admin timelines, authorized WebSocket events.

Testing gate: exhaustive transition matrix, optimistic-lock races, transaction rollback, WebSocket auth/isolation/backpressure, cross-app booking-to-completion E2E on real MySQL, browser/device visual inspection.

### Milestone 2.8 — Phase 2 hardening and closure

Deliverables: documentation, threat review, performance/query-plan findings, migration recovery rehearsal, unresolved-risk register, and acceptance evidence.

Testing gate: format/lint/typecheck, Rust unit/integration tests, TypeScript contract/component tests, Next production build, all Expo exports, real MySQL migration rehearsal, API/WebSocket E2E, dependency/security scan, health/log verification, axe/keyboard checks, and defined browser/device smoke matrix. Phase 2 is not complete until results are recorded without conflating compile, runtime, E2E, or visual evidence.

## 11. Architectural risks

1. **Identity versus CRM customer:** reusing `users` for customers couples tenant authentication, CRM, and cross-company consumer identity. A separate tenant customer record is safer but requires an approved linking model.
2. **Initial schema evolution:** services and jobs exist but are intentionally minimal. Backfills and compatibility windows must be rehearsed rather than modifying old migrations.
3. **Permission JSON:** flexible but weakly constrained by MySQL. Rust must validate a canonical catalogue; a normalized permission schema may be preferable if reporting/querying becomes important.
4. **Job-state semantics:** `rescheduled`, `on_hold`, `quoted`, `paid`, `reviewed`, and `disputed` cross module boundaries. Enabling them prematurely creates fake workflows.
5. **Money and tax:** pricing needs explicit rounding, currency, tax inclusion, and snapshot policy before job creation is trustworthy.
6. **Time and availability:** local operating hours plus UTC schedules create DST edge cases. Store tenant timezone and test ambiguous/nonexistent local times.
7. **Service areas:** postal-code matching is practical for Phase 2; polygon coverage requires an approved spatial/data-provider strategy.
8. **WebSocket revocation:** Phase 1 authenticates at upgrade. Long-lived connections need periodic session/token revalidation or revocation fan-out before operational events are broadly deployed.
9. **Process-local rate limiting:** acceptable for local/single-instance development, insufficient for scaled deployment.
10. **Client foundations:** current clients are thin shells. SecureStore token handling, typed API errors, offline/idempotent retries, component/E2E harnesses, and accessible navigation must precede complex mobile flows.
11. **No delivery providers:** invitations/outbox events must not claim email/push delivery until a real provider and worker lifecycle are implemented.
12. **Dirty working tree:** Phase 1 and closure work are not yet represented as a clean committed baseline. Phase 2 should start only from a reviewed commit/branch so migration and regression evidence are attributable.

## 12. Decisions requiring approval

1. **Tenant model (approved direction):** support independent businesses and parent business groups with explicit India/US operating-unit and branch membership. Parent membership alone grants no branch data. The customer discovery model across units/providers remains an open product decision.
2. **Customer identity:** approve separate tenant `customers` records optionally linked to authenticated `users` (recommended) versus treating every customer directly as a tenant user.
3. **Owner/bootstrap policy:** define how the first owner and protected system roles are created and recovered without enabling self-elevation.
4. **Permission storage:** retain validated JSON for Phase 2 (recommended for minimal migration) or normalize role-permission rows now.
5. **Role delegation:** approve the permission-subset assignment rule and which roles may manage custom roles.
6. **Catalogue geography:** approve postal-code service areas first (recommended) and defer polygons/maps.
7. **Money policy:** base currency per tenant, supported decimal scale, rounding mode, tax-inclusive/exclusive behavior, and whether tax rates may vary by area.
8. **Customer deduplication:** define email/phone normalization and whether staff may merge records; automatic merges are not recommended.
9. **Job lifecycle:** approve the transition matrix, particularly quote handling, reschedule semantics, holds, cancellation actors, and deferral of paid/reviewed/disputed transitions.
10. **Scheduling conflicts:** decide whether Phase 2 blocks overlapping technician assignments or initially warns; blocking with explicit override permission is recommended.
11. **Address snapshot:** approve normalized source address plus immutable job snapshot (recommended).
12. **Migration runner:** approve adopting SQLx migration metadata/checksums for `0004+` while preserving `0001`–`0003` history.
13. **Event outbox:** approve adding a transactional outbox in Phase 2 even though delivery consumers remain later work (recommended for reliable future notifications).
14. **API specification:** approve an OpenAPI source/generation strategy to keep Rust and TypeScript contracts aligned; avoid manually duplicated contracts.
15. **Phase 1 hardening placement:** decide whether shared rate limiting and WebSocket revocation must be a Phase 2 prerequisite or a production-hardening milestone before deployment.

## 13. Recommended first build

After approval, build Milestone 2.0 and 2.1 first: settle the customer/tenant/money/status decisions, then modularize the Rust API and integration-test harness without adding product behavior. The first functional module should be organization configuration, because timezone, currency, operating hours, and booking policy are inputs to every later catalogue, address, and job decision. Building jobs first would force temporary rules and unsafe client-supplied assumptions that would later need migration.

Implementation must wait for explicit approval of this plan and the decisions above.
