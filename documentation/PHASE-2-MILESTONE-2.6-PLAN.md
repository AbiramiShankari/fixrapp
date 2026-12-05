# Fixr — Phase 2, Milestone 2.6 Implementation & Readiness Plan

**Title**: Milestone 2.6 — Jobs, Booking & Dispatch  
**Status**: **Plan Finalized — Awaiting Implementation Authorization (Implementation NOT Started)**  
**Date**: 2026-12-05

---

## 1. Scope and Source Traceability
- **Admin Web & Admin Mobile (100% Functional Parity)**: Job list, booking requests, job details, scheduling & dispatch, technician assignment/reassignment, status monitoring, rescheduling/cancellation, and job activity/history.
- **Technician Mobile (S1–S11)**: Assigned jobs, job details, authorized customer/service projection (`GET /api/v1/jobs/{job_id}/customer-summary`), schedule/address, status transitions (`On the way`, `Arrived`, `In progress`, `Completed`, `On hold`), work notes, and completion evidence references.
- **Customer Mobile (P1–P10)**: Service selection & booking request, address/area eligibility, preferred scheduling window, booking confirmation & tracking, reschedule/cancellation requests, and customer-visible job history.
- **Out of Scope**: Payment processing (`Paid` state) and customer reviews (`Reviewed` state) belong to later billing/reviews milestones; Milestone 2.6 defines their integration boundaries only.

## 2. Canonical Job Lifecycle & Transition Matrix
`Requested` → `Quoted` (optional) → `Confirmed` → `Assigned` → `On the way` → `Arrived` → `In progress` → `Completed` (→ `Paid` → `Reviewed` in later milestones).  
Side states: `Rescheduled`, `On hold`, `Cancelled`, `Disputed`.
- Backend enforces every transition by role (`customer`, `admin`, `technician`), `organization_id`, `operating_unit_id`, and `branch_id` scope, with optimistic `version` checks and transactional `audit_events`.

## 3. Proposed Database Design (`0008_jobs_booking_dispatch.sql` — Not Yet Created)
- `jobs` (`id`, `organization_id`, `operating_unit_id`, `branch_id NULL`, `customer_id`, `customer_address_id`, `assigned_technician_id NULL`, `status`, `scheduled_start_utc`, `scheduled_end_utc`, `currency`, `subtotal_amount DECIMAL(19,2)`, `tax_amount DECIMAL(19,2)`, `total_amount DECIMAL(19,2)`, `version`, `created_at`, `updated_at`).
- `job_service_snapshots` (immutable service + add-on price/name/tax-mode snapshot at booking confirmation).
- `job_status_history`, `job_assignments`, `job_notes`, and `outbox_events` (transactional outbox for versioned WebSocket events).

## 4. API Contracts
- **Customer**: `POST /api/v1/bookings`, `GET /api/v1/me/jobs`, `POST /api/v1/me/jobs/{id}/reschedule`, `POST /api/v1/me/jobs/{id}/cancel`.
- **Admin**: `GET /api/v1/jobs`, `GET /api/v1/jobs/{id}`, `POST /api/v1/jobs/{id}/confirm`, `POST /api/v1/jobs/{id}/assign`, `PATCH /api/v1/jobs/{id}/reschedule`, `POST /api/v1/jobs/{id}/cancel`.
- **Technician**: `GET /api/v1/technician/jobs`, `POST /api/v1/technician/jobs/{id}/transition`, `GET /api/v1/jobs/{job_id}/customer-summary`.

## 5. Scheduling, Dispatch & Real-Time Events
- Manual assignment/reassignment with `SELECT ... FOR UPDATE` conflict detection for overlapping technician appointments.
- UTC instants stored in MySQL; operating-unit IANA timezone used for display and DST-aware scheduling.
- Versioned WebSocket events (`job.created`, `job.confirmed`, `job.assigned`, `job.status_changed`, `job.rescheduled`, `job.completed`) emitted via transactional outbox.

## 6. Approved Owner Decisions (2026-12-05)
1. **Technician appointment conflicts**: Hard-reject overlapping appointments with `HTTP 409 Conflict` using transactional `SELECT ... FOR UPDATE` locking (no warn-only behavior).
2. **Customer cancellation**: Allowed before `In progress` (enforced on backend; records actor, timestamp, reason, and previous status; rejected once `In progress`).
3. **Rescheduling**: Updates `scheduled_start_utc` and `scheduled_end_utc`, records a `Rescheduled` audit/status-history event preserving the previous window, and validates operating-unit timezone, branch scope, operating hours, technician availability, and DST transitions.
