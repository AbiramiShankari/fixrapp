# Fixr MySQL 8 operations

## Create and migrate a development database

Create a least-privileged MySQL user and an empty database named `fixr`, then set `DATABASE_URL` locally. Apply migrations in numeric order:

```powershell
mysql --database fixr < database/migrations/0001_foundation.sql
mysql --database fixr < database/migrations/0002_tenant_integrity.sql
mysql --database fixr < database/migrations/0003_security_foundation.sql
mysql --database fixr < database/migrations/0004_operating_unit_foundation.sql
```

Take a backup before applying migrations to an existing environment. Never place credentials in command history, source files, or reports.

Migration `0004` is schema-only and must pass the guarded process in `documentation/database/MIGRATION-0004-REHEARSAL.md`. It never infers operating-unit configuration or grants memberships. Production migration and bootstrap manifests require separate approval.

## Disposable security test database

Create a new, empty database whose name ends in `_test` and set `FIXR_TEST_DATABASE_URL`. The ignored Rust integration test applies all migrations itself and refuses a non-empty database or a database without the `_test` suffix:

```powershell
cargo test -p fixr-api mysql_authentication_and_tenant_security_behaviors -- --ignored
```

The test verifies invitation registration, valid and invalid login, password hashing through the real registration/login path, refresh rotation and reuse revocation, inactive-account rejection, cross-tenant subscription denial, and relational rejection of a cross-tenant role assignment.

## Reset and recovery

A reset is destructive. Confirm the resolved host and database name, ensure it is a disposable development/test database, and take a backup if recovery may be required. Drop and recreate only the explicitly verified database, then reapply migrations in order. Do not automate a reset against a URL supplied by an untrusted environment.

Recover by restoring the latest tested backup into a new database, applying only migrations newer than the backup, validating foreign keys and row counts, then switching the application connection after verification. Keep the previous database intact until the recovered service passes health and authentication checks.
