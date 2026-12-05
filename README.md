# ID FIXR

Premium field-service operations foundation for owners, dispatchers, supervisors, technicians, and customers. The monorepo contains a Next.js admin console, three Expo apps, shared TypeScript packages, a Rust/Axum API and worker, and MySQL migrations.

## Quick start

1. Install Node 24+, pnpm 12+, Rust 1.100+, and MySQL 8.x.
2. Copy `.env.example` to `.env` and replace development placeholders.
3. Run `pnpm install` and `cargo build --workspace`.
4. Apply `database/migrations/0001_foundation.sql` to an empty database.
5. Start a client with `pnpm --filter @id-fixr/admin-web dev` or one of the Expo scripts in the app packages.
6. Start the API with `cargo run -p fixr-api` and the worker with `cargo run -p fixr-worker`.

Ports: admin web `3000`, API `8080`, admin mobile `8081`, technician `8082`, customer `8083`, MySQL loopback-only `3306`. See `documentation/development/LOCAL-DEVELOPMENT.md`.

This repository is an application foundation, not a completed FSM product. Functional scope is indexed in `documentation/requirements/FSM-REQUIREMENTS.md`.
