# ID FIXR Engineering Rules

## Scope and architecture
- Work only in this repository. Four independent clients use one Rust modular-monolith backend and one MySQL database.
- Keep UI, application, domain, and infrastructure concerns separate. Share contracts, validation, utilities, API clients, and visual tokens through packages.
- Record important architectural decisions in `documentation/architecture`.

## Code and security
- TypeScript is strict; avoid `any`. Prefer small reusable modules and accessible components.
- Rust is the only backend runtime. Validate every request; enforce RBAC and `organization_id` isolation server-side.
- Never trust client prices, permissions, ownership, or state transitions. Use transactions for critical changes and write audit events.
- Hash passwords, rotate refresh tokens, rate-limit sensitive routes, keep secrets out of code/logs/docs, and use secure configuration.
- No fake success responses, hardcoded secrets, duplicated business rules, unapproved stack changes, or silent fallback behavior.

## Quality gate
- Run format, lint, typecheck, tests, and builds. Separate compile checks from runtime/E2E checks.
- Never call a screen visually verified without inspecting it in a browser or device. Report blockers and unimplemented work precisely.
- Consult the relevant file in `skills/` before screen, backend, database, or testing work.
