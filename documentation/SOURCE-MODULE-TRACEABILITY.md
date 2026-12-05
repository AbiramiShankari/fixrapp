# Fixr Source Module Traceability

Source: all nine pages of `FSM_Modules_Pages_Fields.pdf`, visually inspected on 2026-12-05. Documentation status does not imply product implementation.

Status vocabulary: **Not started**, **Planned**, **In progress**, **Implemented**, **Verified**, **Deferred with approved reason**.

## Admin Web source modules (14)

| Source | Pages/screens accounted for | Fixr destination | Delivery | Status |
| --- | --- | --- | --- | --- |
| A1 Authentication and access | Login; Forgot/reset password; Roles and permissions; Users | Admin Web + equivalent Admin Mobile administration; shared auth backend | MVP | In progress: Phase 1 auth verified; recovery/team UI planned |
| A2 Dashboard | Overview | Admin Web + field-equivalent Admin Mobile dashboard | MVP | Planned |
| A3 Dispatch and scheduling | Dispatch board; Calendar; Auto-assign rules | Admin Web + Admin Mobile | MVP board/calendar; Scale auto-assign | Planned |
| A4 Jobs | Job list; Create/edit; Detail; Cancellation/reschedule | Admin Web + Admin Mobile | MVP | Planned |
| A5 Customers CRM | Customer list; Customer profile | Admin Web + Admin Mobile | MVP | Planned |
| A6 Technicians and team | Staff list; Add/edit staff; Performance; Leave/availability | Admin Web + Admin Mobile; technician self-projection | MVP | Planned |
| A7 Services and pricing | Categories; Services/pricing; Zones; Promotions | Admin Web + Admin Mobile | MVP catalogue/zones; Scale promotions | Planned |
| A8 Quotes and invoices | Quote list/builder; Invoice list/detail; Templates | Admin Web + Admin Mobile | Growth | Planned |
| A9 Payments | Transactions; Refunds; Payouts; Settings | Admin Web + Admin Mobile | Growth | Planned |
| A10 Inventory and parts | Parts; Stock movement; Suppliers/POs | Admin Web + Admin Mobile; technician van-stock projection | Scale | Planned |
| A11 Reviews and complaints | Reviews; Disputes/tickets | Admin Web + Admin Mobile | Growth | Planned |
| A12 Reports and analytics | Reports | Admin Web + Admin Mobile | Scale | Planned |
| A13 Notifications and communication | Templates; Broadcast; Chat monitor | Admin Web + Admin Mobile | Growth | Planned |
| A14 Settings | Company profile; App configuration; Audit log | Admin Web + Admin Mobile | Scale in source; company configuration prerequisite proposed earlier | Planned; sequencing requires approval |

## Staff Mobile source modules (11)

The source combines staff roles in one app. Fixr intentionally maps `[A]` to Admin Mobile, `[S]` to Technician Mobile, and unmarked screens to both according to server permissions.

| Source | Pages/screens accounted for | Admin Mobile | Technician Mobile | Delivery | Status |
| --- | --- | --- | --- | --- | --- |
| S1 Authentication | Splash/login; Forgot password; Permissions | Full authorized flow | Full technician flow | MVP | Phase 1 backend implemented/verified; clients planned |
| S2 Home | Serviceman home `[S]`; Admin home `[A]` | Admin home | Serviceman home | MVP | Planned |
| S3 My jobs | Job list `[S]`; Job request `[S]`; Job detail | Administrative job detail/monitor equivalent | All source screens | MVP | Planned |
| S4 Navigation/check-in | Route map `[S]`; Arrival check-in `[S]` | Operational visibility only where authorized | All source screens | MVP | Planned |
| S5 Job execution | Checklist; Photos; Parts; Extra work; Complete; Pause/reschedule `[S]` | Approval/monitor equivalents | All source screens | MVP | Planned |
| S6 Chat and calls | Chat list; Chat thread | Yes | Yes | Growth | Planned |
| S7 Time and earnings | Timesheet; Earnings; Payout history `[S]` | Administrative staff/pay views via corresponding A modules | All source screens | Growth | Planned |
| S8 Availability and leave | Availability; Leave; Van stock `[S]` | Approval/team equivalents | All source screens | Growth/Scale van stock | Planned |
| S9 Admin tools | Team map; Assign/reassign; Monitor; Approvals; Quick reports `[A]` | All source screens | None except data/actions explicitly assigned to technician flows | Growth | Planned |
| S10 Notifications | Notification list | Yes | Yes | MVP | Planned |
| S11 Profile/settings | Profile; Settings | Full authorized admin profile/settings | Technician profile/settings | MVP | Planned |

## Customer Mobile source modules (10)

| Source | Pages/screens accounted for | Fixr destination | Delivery | Status |
| --- | --- | --- | --- | --- |
| P1 Onboarding/sign in | Intro; Sign up; Login/OTP; Set location | Customer Mobile | MVP | Phase 1 password backend implemented/verified; OTP/social/location clients planned |
| P2 Home/discovery | Home; Service list; Detail; Search | Customer Mobile | MVP | Planned |
| P3 Booking | Describe issue; Address; Date/time; Review/confirm; Confirmation | Customer Mobile | MVP | Planned |
| P4 Quotes | Quote detail | Customer Mobile | Growth | Planned |
| P5 Live tracking | Status; Change/cancel; Extra-work approval | Customer Mobile | MVP | Planned |
| P6 Payments | Checkout; Methods; Invoices/receipts; Wallet/offers | Customer Mobile | MVP checkout; Scale wallet/referral | Planned |
| P7 My bookings | List; Detail; Warranty/complaint | Customer Mobile | Growth/Scale warranty | Planned |
| P8 Reviews | Rate service | Customer Mobile | Growth | Planned |
| P9 Chat/notifications | Chat; Notifications | Customer Mobile | Growth | Planned |
| P10 Profile/support | Profile; Addresses; Settings; Help/support; About | Customer Mobile | MVP profile/support; Scale multilingual | Planned |

## Coverage summary

- Source modules: **35 of 35 accounted for** (14 + 11 + 10).
- Source pages/screens: **all named PDF rows accounted for** in the tables above and field registry.
- No later-phase requirement is removed because of delivery sequencing.
- No documentation-only row is marked product implemented or verified, except the specifically identified Phase 1 backend security capabilities.

## Source/repository conflicts and resolution status

| Conflict | Resolution |
| --- | --- |
| Three source apps vs four Fixr apps | Approved split; trace `[A]`, `[S]`, and shared staff requirements without loss |
| Admin Mobile previously described as limited/read-only in places | Superseded by full authorized field/action parity requirement; plan and matrix updated |
| “Booked” customer label vs canonical status enum | Presentation mapping to Requested/Confirmed; no additional backend state |
| Phase 1 organization tenant vs group/unit/branch model | Preserve Phase 1; design future explicit memberships; no migration in 2.0/2.1 |
| Later-module statuses in current enum | Keep canonical vocabulary; do not enable transitions without owning modules |
| Existing minimal services/jobs schema | Treat as forward-compatible foundation; normalize through future migrations only |
| Source delivery plan puts A14 in Scale, but unit settings are prerequisites | Record as sequencing decision for approval; source capability remains intact |
