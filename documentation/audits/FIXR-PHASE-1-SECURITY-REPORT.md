# Fixr Phase 1 Security Report

Date: 2026-12-05

## 1. Implemented security architecture

The Rust API now provides real, database-backed authentication rather than simulated success responses. `fixr-domain` owns password and token cryptography; `fixr-api` owns HTTP validation, session persistence, tenant-scoped authorization, safe errors, audit writes, rate limiting, and authenticated WebSocket handling. MySQL remains the system of record.

Migration `0003_security_foundation.sql` adds invitation records, server-side sessions, hashed one-time refresh-token records, password-change timestamps, and audit events. Tenant-aware composite foreign keys link invitations and sessions to the correct organization membership.

## 2. Authentication and token lifecycle

- Registration requires a matching, active, unexpired invitation and creates the user, session, refresh-token hash, and audit event in one transaction.
- Passwords use Argon2id with per-password random salts. Plaintext passwords are never persisted.
- Login requires an organization locator plus email and password, then validates organization and account status. The supplied organization ID is not treated as authorization proof.
- Access JWTs use HS256, a deployment-supplied secret of at least 32 bytes, issuer/audience validation, and a 15-minute lifetime.
- Random refresh tokens have a 30-day lifetime; only SHA-256 hashes are stored. Rotation consumes the old record and inserts a new one transactionally.
- Reuse of a consumed refresh token revokes its entire session and records an audit event.
- Logout revokes the current session. Password change verifies the current password and revokes all sessions for the user.
- Every protected request validates both the JWT and the active server-side session/account state.
- Authentication failures use non-enumerating error messages.

## 3. Organization isolation

Protected tenant context comes from the validated token and active session. Queries for users, sessions, and jobs bind both organization and resource/user identifiers. Composite foreign keys in migrations `0002` and `0003` prevent cross-organization user-role, job-user, job-service, invitation-role, and session-user relationships.

The disposable integration test contains explicit rejection checks for a user assigned a role from another organization and a cross-tenant/missing job WebSocket subscription. It could not execute because MySQL and `FIXR_TEST_DATABASE_URL` were unavailable.

## 4. RBAC matrix

Roles remain organization-owned data in the existing `roles` table; permissions are server-evaluated JSON strings. Authorization denies by default and accepts only an exact permission or `*`. This avoids hardcoding role names as authority and supports the existing owner, administrator, dispatcher, supervisor, technician, and additional staff roles.

| Role family | Authority source | Expected permission scope |
| --- | --- | --- |
| Owner | Organization role record | Explicit permissions or controlled `*` |
| Administrator | Organization role record | Membership/configuration permissions assigned by owner policy |
| Dispatcher | Organization role record | Dispatch and job permissions assigned by policy |
| Supervisor | Organization role record | Operational oversight permissions assigned by policy |
| Technician | Organization role record | Assigned-work permissions such as `jobs.read` |
| Other staff | Organization role record | Explicit least-privilege permissions |

No endpoint grants roles or permits self-elevation in this phase. Future membership-change endpoints must require an explicit management permission and write `audit_events`.

## 5. WebSocket security design

`/api/v1/ws` now authenticates the bearer access token and checks the active session before completing the upgrade. The previous unauthenticated route was removed. Job subscriptions require `jobs.read` and a tenant-scoped job lookup. Invalid and cross-tenant subscriptions return a safe forbidden envelope. Ping/pong and close handling are preserved. Because session validity is checked at connection time, Phase 2 should add periodic revalidation or forced-disconnect fan-out for long-lived connections so mid-connection token expiry/revocation closes promptly.

## 6. Database migration verification

Static inspection completed for migrations `0001_foundation.sql`, `0002_tenant_integrity.sql`, and `0003_security_foundation.sql`. The security test runner applies them in order only to an empty database whose name ends in `_test`.

Actual MySQL execution is **blocked**: no disposable MySQL 8 database or `FIXR_TEST_DATABASE_URL` was available. The explicit ignored test was invoked and failed immediately with `FIXR_TEST_DATABASE_URL ... NotPresent`; no migration result is claimed. Creation, reset, and recovery procedures are documented in `documentation/database/MYSQL-OPERATIONS.md`.

## 7. Automated tests and results

### Passed

- Five domain security tests: password salting/verification, tenant/session/permission claims, invalid signature, expired access token, and refresh-token randomness/hashing.
- Three API security tests: deny-by-default RBAC, authentication rate limiting, and missing bearer-token rejection before database access.
- `cargo test --workspace`: 8 passed, 0 failed, 1 explicitly ignored MySQL test.
- The ignored MySQL test compiles and covers invitation registration, valid/invalid login, real password verification, refresh rotation/reuse, inactive-account rejection, tenant-aware relational rejection, and WebSocket subscription isolation.

### Blocked

- Migration execution and database-backed authentication/API tests.
- Logout/session revocation and refresh-reuse behavior against a running MySQL instance.
- Database-backed unauthorized/cross-tenant WebSocket subscription behavior.
- API startup/health against MySQL.

These tests were not silently skipped: the ignored suite was run explicitly and failed because the required test URL was absent.

## 8. Commands executed

| Command | Result |
| --- | --- |
| `pnpm install --frozen-lockfile` | Passed; lockfile current and supply-chain policy passed |
| `pnpm typecheck` | Passed; 9/9 workspaces |
| `pnpm --filter @fixr/admin-web build` | Passed; production build and static routes generated |
| Expo public config for all three apps | Passed |
| Expo export for Admin Mobile | Passed for web, iOS, Android |
| Expo export for Technician | Passed for web, iOS, Android |
| Expo export for Customer | Passed for web, iOS, Android |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --workspace` | Passed |
| `cargo test --workspace` | Passed; 8 passed, 1 explicit DB test ignored |
| `cargo test -p fixr-api mysql_authentication_and_tenant_security_behaviors -- --ignored` | Blocked/failed: `FIXR_TEST_DATABASE_URL` absent |

No physical-device or browser visual testing was performed or claimed.

## 9. Remaining risks and blockers

1. MySQL 8 migration and behavioral verification must run before production use.
2. The in-memory authentication rate limiter is per process and keyed by account/token prefix. Production multi-instance deployments need a shared limiter with trusted proxy/IP handling and bounded storage.
3. JWT signing uses a symmetric secret. Secret rotation/key IDs and an operational rotation runbook are not yet implemented.
4. Long-lived WebSockets need periodic session/token revalidation or a revocation broadcast mechanism.
5. Invitation issuance and membership/permission mutation endpoints are intentionally not implemented; when added, they require strict management permissions and audit events.
6. Email normalization is lowercase-only; a documented canonicalization policy should be selected before broader identity federation.

## 10. Phase 2 readiness recommendation

**Not yet ready for Phase 2 production feature work.** The code foundation compiles and all non-database checks pass, but the disposable MySQL migration and behavioral security suite must pass first. After that gate, address shared rate limiting and long-lived WebSocket revocation before exposing the API beyond a controlled development environment.

Phase 1 stopped here; no job management, dispatch, quotes, invoices, payments, or other FSM modules were implemented.
