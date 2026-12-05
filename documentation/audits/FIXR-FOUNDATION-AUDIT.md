# Fixr Foundation Audit

Audit date: 5 December 2026 (Asia/Calcutta)

## 1. Project identity changes

- Standardized the product name to **Fixr** in active user-facing web metadata, navigation branding, repository rules, skills, README, backend logs, and development documentation.
- Renamed the root JavaScript project to `fixr` and all nine workspace packages/apps to the `@fixr/*` scope.
- Standardized app display names: **Fixr Admin**, **Fixr Admin Mobile**, **Fixr Technician**, and **Fixr Customer**. Expo slugs now use `fixr-admin-mobile`, `fixr-technician`, and `fixr-customer`.
- Changed the documented/default MySQL database from `id_fixr` to `fixr` without printing or introducing real credentials.
- Preserved Rust crate names (`fixr-api`, `fixr-domain`, `fixr-worker`) because they already follow valid Rust naming.
- Preserved existing Expo URL schemes and iOS/Android bundle identifiers (`idfixr*` / `com.idfixr.*`). Those identifiers can affect installed-app upgrades and deep links, so changing them without a release/migration decision would be unsafe.
- Preserved migration `0001_foundation.sql`; tenant-integrity corrections were added as forward migration `0002_tenant_integrity.sql`.

## 2. Repository structure

The repository has four applications under `apps/`: Admin Web, Admin Mobile, Technician Mobile, and Customer Mobile. Shared TypeScript packages are `design-system`, `shared-types`, `api-client`, `validation`, and `shared-utils`. The Rust workspace contains API, domain, and worker crates. MySQL migrations and seed guidance live under `database/`; architecture, requirements, development, testing, and audit documents live under `documentation/`.

The pnpm workspace patterns correctly include `apps/*` and `packages/*`. Turborepo discovers nine packages. The Rust workspace correctly includes all three backend crates.

## 3. Issues discovered

1. The project and active UI still used the former `ID FIXR` / `@id-fixr/*` identity.
2. `packages/design-system/` was empty even though Admin Web declared it as a workspace dependency. A clean checkout could not reliably install or build.
3. Expo Router's native navigation peers were left transitive and resolved to `react-native-screens` 4.30.1, incompatible with the SDK 54 / React Native 0.81.5 code-generation path. All three Expo exports failed.
4. Expo web peers were implicit, producing a React peer mismatch. `react-dom` and `react-native-web` were not declared by the apps.
5. Next.js generated production and empty development route declarations were both included in the normal TypeScript check, causing a false `Route ... never` failure after a clean production build.
6. The initial schema used separate organization and entity foreign keys. MySQL could therefore accept a job or history row whose referenced user/service belonged to another organization.
7. The API and worker did not load the documented `.env` file. Neither process implemented a graceful shutdown lifecycle.
8. The worker declared SQLx but did not establish or monitor its database connection.
9. The health check could block for the client's default database timeout when MySQL was unavailable.
10. The WebSocket endpoint echoed arbitrary frames and did not complete a standards-compliant close handshake.
11. Authentication and authorization are not implemented. The current login is a foundation UI only, and the WebSocket route is not authenticated.
12. Rust tests exist only as empty harnesses (0 tests). Frontend and mobile `test` scripts explicitly report that no tests exist. Effective automated behavioral coverage is therefore 0%/not measured.

## 4. Changes made

- Applied the identity changes listed above and regenerated `pnpm-lock.yaml`.
- Restored a strict, exportable `@fixr/design-system` package with the approved tokens.
- Declared Expo SDK 54-compatible `react-native-screens ~4.16.0`, `react-native-safe-area-context ~5.6.0`, `react-dom 19.1.0`, and `react-native-web ~0.21.0` in all mobile apps.
- Added a stable Admin Web `tsconfig.typecheck.json` so normal type checks exclude stale `.next/dev` route declarations while Next retains its generated configuration.
- Added migration `0002_tenant_integrity.sql` with composite `(organization_id, id)` keys and tenant-bound foreign keys for roles, customers, technicians, services, jobs, and history actors.
- Added dotenv loading to API and worker. Added API graceful shutdown, a two-second database acquisition timeout, explicit WebSocket ping/close handling, and a completed close handshake.
- Added worker startup database connection, periodic database health query, missed-tick protection, Ctrl+C shutdown selection, and pool closure.
- Removed the unused API-to-domain dependency; retained Rust crate identities and made workspace license inheritance explicit.

## 5. Commands executed and results

| Command/check | Result |
|---|---|
| `pnpm install` | Passed; lockfile updated and supply-chain policy passed. Three deprecated transitive packages remain. |
| `pnpm install --frozen-lockfile` | Passed after lockfile update. |
| `pnpm peers check` | Passed after explicit Expo web/native peer fixes. |
| `pnpm typecheck` | Passed for all nine workspaces. |
| `pnpm --filter @fixr/admin-web build` | Passed; `/`, `/login`, and `/dashboard` generated. No browser visual test was performed in this audit. |
| `expo config --type public` for three mobile apps | Passed; standardized names/slugs and SDK 54 configuration resolved. |
| Offline `expo export` for all three mobile apps | Passed for web, Android, and iOS bundles after dependency fixes. This is bundling evidence, not device execution. |
| `expo install --check` | Passed for the audited SDK 54 dependency set. |
| `cargo fmt --all -- --check` | Passed after formatting the lifecycle changes. |
| `cargo check --workspace` | Passed. |
| `cargo test --workspace` | Passed with 0 tests; this does not provide behavioral coverage. |
| `cargo build -p fixr-api` | Passed. |
| API start on audit port 18080 | Passed with a syntactically valid, intentionally unavailable local database endpoint. |
| `GET /api/v1/health` | Returned HTTP 503 in about 2.2 seconds with `api=healthy` and `database=unhealthy`, correctly separating API and database health. |
| WebSocket connect and normal close | Passed; connection reached Open and completed a normal close handshake to Closed. |
| MySQL migration execution | Not run: no MySQL CLI or listener on port 3306 was available. SQL was statically reviewed only. |
| Worker runtime start/shutdown | Not run: the worker now correctly requires a real database connection, and no MySQL instance was available. Compilation passed. |

## 6. Remaining blockers

- Provision MySQL 8 and execute both migrations in order. Verify composite foreign keys, rollback/recovery procedure, and query plans against the real server.
- Implement real authentication, password hashing, token/session lifecycle, refresh-token rotation, RBAC, organization context derivation, rate limiting, and audit events. Until then, login controls and the WebSocket endpoint must not be treated as production security.
- Add authorization to the WebSocket upgrade before carrying tenant events.
- Add domain, API, repository, cross-tenant, migration, lifecycle, frontend, mobile, accessibility, and end-to-end tests. Current behavioral coverage is effectively absent.
- Validate API and worker Ctrl+C shutdown against a running MySQL instance. The lifecycle code compiles, but the worker runtime could not be exercised here.
- Review the three deprecated transitive Node packages (`glob@7`, `inflight`, `rimraf@3`) through their parent dependency upgrade paths.
- Perform actual browser and physical-device/simulator verification. This audit made no visual-quality or device-runtime claim.

## 7. Four-app verification status

| Application | Identity/config | TypeScript | Production output | Runtime/visual status |
|---|---|---|---|---|
| Fixr Admin | Passed | Passed | Next.js build passed | Browser/device visual verification not run in this audit |
| Fixr Admin Mobile | Passed (`expo config`) | Passed | Expo web/Android/iOS export passed | Physical device/simulator not run |
| Fixr Technician | Passed (`expo config`) | Passed | Expo web/Android/iOS export passed | Physical device/simulator not run |
| Fixr Customer | Passed (`expo config`) | Passed | Expo web/Android/iOS export passed | Physical device/simulator not run |

## 8. Backend and database verification status

- Rust formatting, workspace compilation, empty test harnesses, and API binary build passed.
- API runtime startup, bounded unhealthy-database health response, WebSocket connection, and close handshake passed on an isolated audit port.
- The worker compiles with explicit database and shutdown lifecycle, but runtime verification is blocked by the missing MySQL service.
- Authentication/RBAC is not implemented; organization isolation is represented in schema migrations and engineering rules but not yet enforced through authenticated application queries.
- Migrations were statically reviewed. `0002_tenant_integrity.sql` closes cross-tenant relational-reference gaps while preserving migration history. Execution remains blocked until MySQL 8 is available.

## 9. Recommended next development phase

Proceed with a security-first platform slice, not broad feature work: provision disposable MySQL for CI/local integration tests; run and test both migrations; implement configuration/error envelopes, user credentials, password hashing, session/refresh-token handling, organization derivation, RBAC middleware, and authenticated WebSocket upgrades. Add cross-tenant denial tests before implementing jobs, dispatch, payments, or other FSM workflows.
