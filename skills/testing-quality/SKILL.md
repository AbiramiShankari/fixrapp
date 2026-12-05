---
name: testing-quality
description: Verify ID FIXR changes proportionally across the stack.
---
# Quality strategy
Test behavior at the lowest useful layer: pure domain unit tests, database/API integration tests, component tests, and a small set of critical E2E journeys. Required security cases include unauthenticated, unauthorized, cross-organization, tampered price/ownership, rate limit and expired token. Exercise state-transition races, retries and idempotency.

Web: test keyboard, focus, screen-reader names, axe and responsive layouts. Mobile: test permissions, offline/online transitions, interrupted uploads, device sizes and both platforms. API contracts must match shared types. Visual regression uses stable fixtures and reviewed baselines; a snapshot is not proof of usability.

Release checklist: format/lint/typecheck; unit/integration/E2E; production builds; dependency/security scan; migration rehearsal; browser/device visual inspection; health endpoint and logs verified; results and gaps recorded without conflating compile, runtime and E2E evidence.
