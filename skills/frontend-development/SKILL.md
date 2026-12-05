---
name: frontend-development
description: Build accessible Next.js application features for ID FIXR.
---
# Frontend rules
Use App Router and Server Components by default; add client boundaries only for interaction. Keep routes thin, domain-independent UI reusable, and server/API access typed through `api-client`. Strict TypeScript; no `any`, unchecked assertions or duplicated status constants. Use semantic HTML, labelled controls, logical headings, focus management and keyboard-complete dialogs/menus.

Validate forms at client boundaries for feedback and again on the server for trust. Model pending/error/empty/success states explicitly and never fake API success. Keep URL-addressable filter/sort/page state. Apply caching deliberately; protect sensitive data from shared caches. Optimize images/fonts, split expensive client code, and measure Core Web Vitals.

Checklist: authorization assumption reviewed; API errors mapped; cancellation/race handling present; mobile/desktop responsive; axe and keyboard checked; unit/component tests added; build/typecheck/lint run; browser screenshot inspected.
