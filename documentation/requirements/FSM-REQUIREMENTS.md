# FSM Functional Requirements

Source terminology is preserved from the supplied "Field Service Management Platform - Modules, pages and fields" document. Asterisks in the source denote required fields. Standard list behavior is search, filters, sort, pagination, relevant exports, and empty/error states.

## Shared model and workflow
All clients use one authentication service, API, database, payment/notification infrastructure, and real-time channel. Roles are customer, serviceman/technician, admin/supervisor, and owner. Canonical job flow: Requested -> Quoted (optional) -> Confirmed -> Assigned -> On the way -> Arrived -> In progress -> Completed -> Paid -> Reviewed. Side states: Rescheduled, On hold, Cancelled, Disputed.

Core entities: User (identity, role, status); Service (category, pricing, duration, tax, zones); Job/Booking (customer, service, address, schedule, technician, status, priority, amount, notes); Quote/Invoice (line items, tax, discount, total, status, due date); Payment (method, reference, status, refund); Review/Ticket (rating, comment/type, resolution).

## Admin Web - 14 modules
- A1 Authentication and access: Login; Forgot/reset password; Roles and permissions with module x CRUD matrix; admin Users and last login.
- A2 Dashboard: date range, jobs today/unassigned/overdue, active technicians, revenue, rating, alerts, jobs-by-status and revenue charts.
- A3 Dispatch and scheduling: filterable live dispatch map, ETA/priority/reassign; day/week/month drag calendar with conflicts; auto-assign rules by area, skill, capacity and distance.
- A4 Jobs: lifecycle list; create/edit with customer, service, description, address/map, slot, priority, technician, duration, attachments and notes; detail timeline with checklist, photos, parts, signature, documents, payment/chat/review/activity; cancellation/reschedule with reason, fee/refund and notification.
- A5 Customers (CRM): customer list and profile with contacts, addresses, history, invoices, notes, tags, Active/Blocked status, and reviews.
- A6 Technicians and team: staff list; profile with employee/contact data, role, skills, areas, certification expiry, hours, employment/commission, ID/bank/vehicle details; performance; leave and availability approval.
- A7 Services and pricing: categories; Fixed/Hourly/Quote services, inclusions, add-ons and zones; zone postal/map coverage and surcharge; %/Flat promotions, validity and usage limits.
- A8 Quotes and invoices: quote builder (Draft/Sent/Accepted/Declined); invoices (Draft/Sent/Paid/Overdue), PDF and delivery; document branding, numbering and tax settings.
- A9 Payments: transactions, refunds and approval, technician payouts, gateway/currency/tax/commission/cash rules.
- A10 Inventory and parts: SKU/catalogue and stock/reorder/supplier data; In/Out/Adjust movements; suppliers and purchase orders.
- A11 Reviews and complaints: review moderation and replies; dispute/ticket assignment, attachments, priority, Open/In progress/Resolved state and resolution.
- A12 Reports and analytics: revenue, jobs, technicians, retention, demand and inventory; date range, service/technician/zone/status filters, grouping, charts, PDF/CSV.
- A13 Notifications and communication: Push/SMS/Email event templates and variables; scheduled broadcasts by audience; job chat monitoring and flags.
- A14 Settings: company profile, hours/timezone/currency; booking/cancellation/status/checklist/legal/support rules; user/action/module/record/timestamp/IP audit log.

## Technician Mobile - role-specific staff experience
- S1 Authentication: phone/email with password/OTP, biometric/PIN unlock, recovery, and first-use location/notification/camera/photo permissions.
- S2 Serviceman home: online/offline, today/next job, daily earnings and alerts.
- S3 My jobs: New/Today/Upcoming/Completed tabs; accept/decline request with required reason; detail, customer call/chat, map, issue/photos, schedule/instructions/status/history.
- S4 Navigation/check-in: route, distance, ETA, start travel, external maps; location-confirmed arrival, optional customer OTP, start job.
- S5 Execution: checklist/notes; before/after photos and upload state; parts/van stock; extra-work description/amount/photos/customer approval; completion summary, required signature, Cash/Online/Pending payment and receipt; pause/reschedule.
- S6 Chat/calls; S7 timesheet, earnings and payout history; S8 availability, leave request and van-stock request; S10 notifications; S11 profile, skills/areas/certifications/vehicle/documents and settings.

## Admin Mobile - supervisor-specific staff experience
- S1 shared authentication and permissions; S2 admin home with status counts, unassigned jobs, online technicians, revenue and alerts.
- S3 shared job detail; S6 chat/calls; S9 live team map, skill/area/availability-aware assign/reassign, all-job monitoring/state changes, leave/extra work/refund approvals with comments, and daily KPIs.
- S10 notifications; S11 profile and settings. Admin Mobile must not expose owner-only full pricing, payout, or system-setting privileges.

## Customer Mobile - 10 modules
- P1 Onboarding/sign-in: intro; required name/phone/credential/terms; login/OTP/social option; auto-detect/search/map-pin location.
- P2 Discovery: home location/search/categories/popular/offers/active/recent; category lists with price/rating filters; service inclusions/exclusions/price/FAQ/reviews; recent search and suggestions.
- P3 Booking: service, issue description, media, Now/Scheduled/Emergency urgency; labelled address and contact; slot/preferred technician; estimate/promo/payment/notes; booking ID, calendar and tracking.
- P4 Quotes: line items, validity, Accept/Decline/Ask question.
- P5 Live tracking: canonical progress timeline, technician identity/rating, map/ETA/OTP/call/chat; reschedule/cancel with fee; approve/decline extra work.
- P6 Payments: service/parts/tax/discount/tip breakdown; Card/UPI/Wallet/Cash; saved cards; invoices/receipts; wallet, transactions, promos and referral.
- P7 My bookings: Upcoming/Past/Cancelled, detail, photos/invoice/rebook/issue; warranty/complaint status.
- P8 Reviews: required stars, tags, comment, photos and tip.
- P9 Chat and notifications: technician/support text, photos and calls; booking/offer/reminder read state.
- P10 Profile/support: personal data, saved/default addresses, preferences/privacy/delete/logout, FAQ/ticket/contact, legal and app version.

## Delivery and access
Customers book/pay and access own jobs. Technicians access assigned work and own earnings. Admin/supervisors view all jobs, dispatch, approve operational requests and view reports. Owners additionally control catalogue/pricing, staff/payouts, and settings. MVP covers A1-A7; S1-S5/S10/S11; P1-P3/P5/P6/P10. Growth and scale modules remain required, not omitted.
