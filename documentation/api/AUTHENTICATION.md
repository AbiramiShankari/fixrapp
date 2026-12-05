# Fixr API authentication

## Configuration

The API requires `DATABASE_URL` and `JWT_SECRET`. `JWT_SECRET` must contain at least 32 bytes and must be supplied by the deployment secret store. Never commit a production value.

Access tokens are HS256 JWTs with issuer `fixr`, audience `fixr-api`, a 15-minute lifetime, user ID, organization ID, role, permissions, and session ID. Refresh tokens are 32 random bytes encoded as base64url. Only their SHA-256 hashes are stored. Refresh tokens expire after 30 days.

## Endpoints

- `POST /api/v1/auth/register`: accepts `name`, `email`, `password`, and `invitation_token`. Registration succeeds only for a valid, unexpired, unrevoked invitation whose email and tenant role match.
- `POST /api/v1/auth/login`: accepts `organization_id`, `email`, and `password`. The organization is an account locator, not authorization proof; the server validates the tenant membership and organization status before issuing tokens.
- `POST /api/v1/auth/refresh`: rotates a refresh token. Reuse of a consumed token revokes the entire session.
- `POST /api/v1/auth/logout`: requires a bearer token and revokes its session.
- `POST /api/v1/auth/change-password`: verifies the current password, hashes the replacement with Argon2id, and revokes every active session for that user.
- `GET /api/v1/auth/me`: returns the authenticated principal.
- `GET /api/v1/auth/authorize/{permission}`: applies the deny-by-default permission check.
- `GET /api/v1/ws`: requires a valid bearer token before upgrade.

Authentication endpoints use bounded in-process attempt counters (five attempts per key per minute). Production horizontal scaling should replace this with a shared, trusted-client-IP-aware limiter.

## Errors and authorization

Errors use a stable envelope:

```json
{"error":{"code":"unauthorized","message":"Authentication failed"}}
```

Authentication failures intentionally do not reveal whether an email, invitation, tenant membership, or password was wrong. Protected queries derive the organization from validated claims and an active server-side session. Permission checks allow only an exact permission or `*`; absent permissions are denied.

WebSocket clients may send `{"action":"subscribe_job","job_id":"<uuid>"}`. The API requires `jobs.read` and confirms that the job belongs to the principal's organization. Invalid or cross-tenant subscriptions receive a safe forbidden envelope. Ping, pong, and close behavior remains standards-compliant.
