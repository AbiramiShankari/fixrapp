---
name: ui-ux-design
description: Design premium, accessible ID FIXR web and mobile screens.
---
# UI/UX workflow
Before a screen, identify role, job-to-be-done, primary action, urgency and device context. Reuse tokens from `packages/design-system`; do not invent local colors/radii. Map loading, empty, error, success, offline and permission-denied states before polishing.

## Rules
- SaaS desktop: stable navigation, dense but breathable information, progressive disclosure, keyboard access and visible focus. Preserve context across filters, sorting and pagination.
- Mobile: prioritize the next real-world action, bottom-reachable controls, 44px targets, safe areas, platform navigation, interruption recovery and one-handed use.
- FSM: status and ownership must be unmistakable. Dispatch combines list/map without hiding conflicts. Technician views surface route, safety, checklist, evidence and customer contact. Booking reveals price scope, availability, trust signals and cancellation terms before confirmation.
- Type hierarchy uses restrained sizes/weights; spacing follows 4px increments. Use approved colors purposefully, AA contrast, semantic status labels plus color, and Lucide-style icons—never emoji icons.
- Forms have persistent labels, required markers, examples, field-level errors and preserved values. Tables expose filter/sort state and responsive card alternatives. Charts include labels, units and accessible summaries.
- Avoid random gradients, excessive shadows, ornamental motion, inconsistent radii, oversized headings and generic dashboard filler.

## Screen checklist
1. Confirm hierarchy/navigation and role permissions. 2. Design happy and non-happy states. 3. Verify responsive breakpoints and touch/keyboard paths. 4. Check contrast, labels, focus and reduced motion. 5. Inspect browser/device screenshots at target sizes. 6. Add or update visual-regression baselines only after review.
