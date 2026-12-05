# Fixr Application Field Parity Matrix

Status: Milestone 2.2 contract manifests added; hierarchy UI implementation not started.

## Parity rules

1. Canonical field IDs, requiredness, enum options, validation, permissions, and API meaning are shared.
2. Admin Web and Admin Mobile provide equivalent authorized CRUD, filters, and actions for corresponding administrative workflows. Mobile may use steps, sheets, lists, and progressive disclosure but may not silently omit or weaken fields.
3. Technician Mobile implements every `[S]` and shared staff requirement relevant to technicians and cannot access admin-only or other-technician private data.
4. Customer Mobile implements P1-P10 with ownership-scoped APIs.
5. A workflow cannot be complete while any mandatory canonical field is missing, inconsistent, or undocumented.

## Admin Web versus Admin Mobile

| Source | Workflow parity contract | Admin Web destination | Admin Mobile destination | Current status |
| --- | --- | --- | --- | --- |
| A1 | Login/recovery; roles matrix; admin user fields/actions | Desktop auth/team settings | Native auth/team settings with same fields/actions | Phase 1 backend partial; UI planned |
| A2 | Same date filters, KPIs, alerts, status/revenue charts | Dashboard | Mobile KPI cards/charts/detail lists | Planned |
| A3 | Same job filters, map data, assignment inputs, calendar fields/conflicts, auto-rule fields | Board/map/calendar/forms | Native map/list/calendar/step forms | Planned |
| A4 | Same job list fields/filters/actions; create/edit/detail/cancel/reschedule fields | Tables and detail panels | Lists, tabs, step forms, detail stack | Planned |
| A5 | Same customer list/profile fields, status, notes/tags/history access | CRM table/profile | Search/list/profile stack | Planned |
| A6 | Same staff/profile/performance/leave fields and authorized actions | Workforce tables/forms | Native lists/forms/approval flows | Planned |
| A7 | Same category/service/zone/promotion fields and CRUD | Catalogue tables/forms | Native catalogue lists/step forms | Planned |
| A8 | Same quote/invoice/template fields and actions | Builders/tables | Native line-item editor/detail flows | Planned |
| A9 | Same transaction/refund/payout/settings fields subject to permission | Finance tables/forms | Native finance lists/forms | Planned |
| A10 | Same parts/movement/supplier/PO fields and actions | Inventory tables | Native inventory lists/forms | Planned |
| A11 | Same review/ticket fields, visibility, assignment, resolution actions | Moderation/ticket views | Native moderation/ticket flows | Planned |
| A12 | Same date/filter/group/export inputs and report definitions | Full charts/tables | Mobile charts/summaries/export actions | Planned |
| A13 | Same template/broadcast/chat-monitor fields/actions | Communication console | Native forms/lists/monitor | Planned |
| A14 | Same company/config/audit plus approved context, operating-unit, branch, membership-scope fields and authorized edits | Settings sections, hierarchy setup, context selector | Native settings sections, hierarchy setup, context selector | Planned |

Any future exception (for example, provider limitations or owner-only risk) requires an approved, recorded reason; screen size alone is not a reason.

## Staff source versus Technician Mobile

| Source screen | Required coverage | Role restriction | Status |
| --- | --- | --- | --- |
| S1 Splash/login, recovery, permissions | Phone/email, password/OTP, remember/biometric/PIN, first-use permissions | Own session/device | Planned; Phase 1 password backend verified |
| S2 Serviceman home | Online state, date, today/next jobs, earnings, alerts | Technician own | Planned |
| S3 Job list/request/detail | All listed tabs, job fields, accept/decline reason, customer/address/instructions/history | Assigned work only | Planned |
| S4 Route/check-in | Destination, distance, ETA, travel, maps, location/OTP/arrival | Assigned active job | Planned |
| S5 Execution | Checklist, notes, photos/captions/upload, parts/cost/source, extra work/approval, summary/signature/payment, pause/reschedule | Assigned active job and transition policy | Planned |
| S6 Chat/calls | Lists, participants, messages, media/voice/call | Job/support participant | Planned |
| S7 Time/earnings | Timesheet, gross/tips/commission/net/status, payout history | Technician own | Planned |
| S8 Availability/leave/van stock | Hours/days/breaks, request fields/status, stock/request | Technician own | Planned |
| S10 Notifications | Event content, time, read status | Recipient only | Planned |
| S11 Profile/settings | All profile, skills/areas/certification/vehicle/document and preference actions | Technician own, sensitive fields scoped | Planned |

S9 is Admin/Supervisor-only and therefore belongs to Admin Mobile, not Technician Mobile.

## Customer source versus Customer Mobile

| Source | Coverage requirement | Ownership/security | Status |
| --- | --- | --- | --- |
| P1 | All intro, registration, login/OTP/social option, and location fields | Own identity/device | Planned; Phase 1 password backend verified |
| P2 | Location/search/categories/services/offers/active/recent, filters, details, FAQ/reviews | Public-safe tenant catalogue | Planned |
| P3 | Issue/media/urgency, full address/contact, slot/preference, estimate/promo/payment/notes, confirmation | Own booking; server price/eligibility | Planned |
| P4 | Quote number/items/amount/validity and actions | Own job/quote | Planned |
| P5 | Timeline, technician card/map/ETA/OTP/call/chat, reschedule/cancel, extra work | Own booking; policy-driven actions | Planned |
| P6 | Breakdown/tip/method/payment, saved methods, invoices, wallet/offers/referral | Own finance records; provider/token security | Planned |
| P7 | Booking tabs/detail/rebook/issue and warranty complaint | Own bookings | Planned |
| P8 | Rating/tags/comment/photos/tip | Eligible own completed job | Planned |
| P9 | Chat/media/call and notification/read state | Participant/recipient | Planned |
| P10 | Profile, addresses, preferences/privacy/delete/logout, tickets/contact/legal/version | Own identity/customer record | Planned |

## Automated consistency contract

The canonical registry uses stable IDs and one status vocabulary. A future repository check must fail when:

- a mandatory source field has no destination;
- Admin Web and Admin Mobile differ in requiredness, type, enum options, validation, or allowed operation without an approved exception;
- a technician/customer field is assigned to the wrong role or ownership scope;
- a field is marked implemented without an API/entity mapping;
- an enum/status differs from the canonical shared contract.
- any Milestone 2.2 hierarchy field differs across Admin Web and Admin Mobile in type, requiredness, options, validation, edit/read/calc classification, permission, action, or API mapping.

Milestone 2.0 validates documentation coverage. Implementation-level parity checks remain **Planned**, because screens and generated contracts do not yet exist.
