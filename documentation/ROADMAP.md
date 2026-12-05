# Fixr Roadmap

Last updated: 2026-12-05

| Phase | Status | Scope | Evidence |
| --- | --- | --- | --- |
| Foundation audit | Complete | Monorepo identity, workspace, clients, Rust services, MySQL structure, and development baseline | `documentation/audits/FIXR-FOUNDATION-AUDIT.md` |
| Phase 1 — Secure Backend Foundation | **Complete** | Authentication, sessions, tenant isolation, RBAC foundation, WebSocket authorization, migrations, and security tests | `documentation/audits/FIXR-PHASE-1-COMPLETION.md` |
| Phase 2 — Milestone 2.2 | **Complete** | Operating-unit/branch foundation, migration `0004` rehearsal, hierarchy APIs, transactional audit, HTTP integration tests, Admin Web/Mobile screens, and user-confirmed Android testing | `documentation/audits/FIXR-MILESTONE-2.2-COMPLETION-REPORT.md` |
| Phase 2 — Milestone 2.3 | **Complete** | Roles, invitations, and team (migration `0005`, protected roles, last-owner guard, atomic session revocation, Admin Web/Mobile & Technician projection) | `documentation/audits/FIXR-MILESTONE-2.3-COMPLETION-REPORT.md` |
| Phase 2 — Milestone 2.4 | **Complete (Formally Closed)** | Service catalogue and areas (`0006`, Rust domain/APIs, Admin Web/Mobile, Customer discovery, Technician reference; Admin Mobile verified on Expo Web) | `documentation/audits/FIXR-MILESTONE-2.4-COMPLETION-REPORT.md` |
| Phase 2 — Milestone 2.5 | **Complete — Awaiting Closure** | Customers, customer addresses & CRM (`0007`, Rust APIs, A5 Admin Web/Mobile, P10 Customer addresses) | `documentation/audits/FIXR-MILESTONE-2.5-COMPLETION-REPORT.md` |
| Phase 2 — Milestone 2.6 | **Complete — Awaiting Closure** | Jobs, booking & dispatch (`0008`, canonical lifecycle, snapshots, outbox, 4-app UI) | `documentation/audits/FIXR-MILESTONE-2.6-COMPLETION-REPORT.md` |

## Current phase boundary

Phase 1 was formally closed on 2026-12-05 after the MySQL-backed security integration test and Rust workspace quality gates passed. Phase 2 Milestones 2.0 and 2.1 are accepted. On 2026-12-05 the owner approved all six Milestone 2.2 design decisions and authorized controlled implementation. Production migration execution and every production bootstrap manifest remain separately approval-gated.
