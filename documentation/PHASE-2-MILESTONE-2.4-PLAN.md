# Fixr — Phase 2, Milestone 2.4 Implementation & Readiness Plan

**Title**: Milestone 2.4 — Service Catalogue and Areas  
**Status**: **Planning Complete — Awaiting Owner Approval (Implementation NOT Started)**  
**Date**: 2026-12-05

---

## 1. Confirmed Scope and Exclusions
- **In Scope**:
  - Forward-only additive migration `0006_service_catalogue_and_areas.sql` (with legacy category backfill where applicable).
  - Service categories, services, pricing (`DECIMAL(19,2)` / `DECIMAL(19,4)`), optional add-ons, and service-area geographic coverage scoped by `organization_id` + `operating_unit_id` (and `branch_id` where branch-specific).
  - Rust domain & API endpoints for Admin management and Customer discovery reads.
  - Admin Web & Admin Mobile parity screens for Service Catalogue and Service Areas.
  - Customer Mobile read-only service discovery and eligible area selection.
  - Technician Mobile read-only service reference projection (no admin controls).
- **Out of Scope**:
  - Customer CRM, job creation, dispatch, scheduling, invoicing, and payment processing (Milestone 2.5+).

## 2. Source Module and Screen Traceability
- Maps to `documentation/SOURCE-MODULE-TRACEABILITY.md` for Service Catalogue, Categories, Pricing, and Service Areas.
- **Admin Web**: `/catalogue`, `/catalogue/areas`.
- **Admin Mobile**: Native Service Catalogue & Service Area screens with 100% field/action parity.
- **Customer Mobile**: Service discovery list, service detail view, and eligible service-area selector.
- **Technician Mobile**: Read-only service reference for assigned operating unit.

## 3. Canonical Fields and App Parity Requirements
- Uses canonical field IDs from `documentation/CANONICAL-FIELD-REGISTRY.md` (`F-A4.*` Service Catalogue, `F-A5.*` Service Areas, `F-C2.*` Customer Discovery).
- Admin Web and Admin Mobile manifests must be updated and validated via `pnpm validate:phase2`.

## 4. Backend and Database Design Proposal
- **Migration `0006_service_catalogue_and_areas.sql`** (preserves `0001`–`0005`):
  - `service_categories` (`id`, `organization_id`, `operating_unit_id`, `name`, `status`, `version`).
  - `services` (`id`, `organization_id`, `operating_unit_id`, `category_id`, `code`, `name`, `description`, `base_price DECIMAL(19,2)`, `currency CHAR(3)`, `tax_pricing_mode ENUM('inclusive','exclusive')`, `status`, `version`).
  - `service_addons` (`id`, `organization_id`, `operating_unit_id`, `service_id`, `name`, `price DECIMAL(19,2)`, `status`).
  - `service_areas` (`id`, `organization_id`, `operating_unit_id`, `branch_id NULL`, `postal_code_prefix`, `locality`, `status`, `version`).
  - Composite foreign keys `(organization_id, operating_unit_id)` referencing `operating_units(organization_id, id)`.
- **Domain Rules**:
  - Exact `IN/INR` and `US/USD` currency matching with the owning operating unit.
  - Midpoint-away-from-zero decimal rounding at commercial boundaries; no binary floating point.
  - No cross-operating-unit sharing of catalogue, pricing, or service areas.

## 5. API Contracts
- **Admin**:
  - `GET/POST /api/v1/catalogue/categories`, `PATCH /api/v1/catalogue/categories/{id}`
  - `GET/POST /api/v1/catalogue/services`, `PATCH /api/v1/catalogue/services/{id}`
  - `GET/POST /api/v1/catalogue/areas`, `PATCH /api/v1/catalogue/areas/{id}`
- **Customer Discovery (Read-Only)**:
  - `GET /api/v1/discovery/services?operating_unit_id=...&postal_code=...`
  - `GET /api/v1/discovery/areas?operating_unit_id=...`

## 6. Permission and Tenant-Isolation Matrix
- Admin mutations require `organization_id` + active `user_operating_unit_memberships` + `catalogue.manage` / `area.manage`.
- Customer discovery endpoints never trust client-supplied prices and return only `active` services/areas for the requested `operating_unit_id`.
- All Admin mutations write `audit_events` transactionally.

## 7. Four-Application Implementation Breakdown
- **Admin Web**: Category, Service, Add-on, and Service-Area CRUD with search, filters, pagination, and loading/empty/error/success states.
- **Admin Mobile**: Field-equivalent native workflows.
- **Customer Mobile**: Service discovery, detail view, and postal-code/area eligibility check.
- **Technician Mobile**: Read-only service reference.

## 8. Dependencies and Implementation Sequence
1. Owner approval of unresolved decisions (Section 10).
2. Migration `0006` rehearsal on `fixr_migration_rehearsal` and application to `fixr_test`.
3. Rust domain & Axum APIs + unit/MySQL/HTTP integration tests.
4. Admin Web, Admin Mobile, Customer Mobile, and Technician Mobile UI.
5. Parity, typecheck, build, and runtime verification.

## 9. Test Strategy and Measurable Acceptance Criteria
- **Rust Unit**: Decimal pricing/rounding, IN/INR & US/USD validation, area eligibility.
- **MySQL & Axum HTTP (`fixr_test`)**: Cross-unit isolation, tampered-price rejection, archive/reference integrity, transactional `audit_events`.
- **Frontend & Parity**: `pnpm -r typecheck`, `pnpm validate:phase2`, Admin Web build, Expo exports for all 3 mobile apps, browser & device verification.

## 10. Risks and Owner Decisions
1. **Service-area representation**: Postal-code prefix + locality matching vs. polygon/GIS. *Recommended default*: Postal-code prefix + locality (`VARCHAR`) for Milestone 2.4; defer GIS/geocoding provider.
2. **Branch-level vs. Operating-unit-wide coverage**: *Recommended default*: Operating-unit-owned with optional `branch_id` override.
3. **Media storage**: *Recommended default*: Store private media metadata keys only; defer external object-storage provider integration.

## 11. Estimated Effort by Workstream
- Migration `0006` + rehearsal: 0.5 day
- Rust domain, APIs & integration tests: 2.5 days
- Admin Web, Admin Mobile, Customer Mobile & Technician Mobile UI: 2.5 days
- Verification & documentation: 0.5 day

## 12. Explicit Approval Checklist
- [ ] Approve Milestone 2.4 scope and migration `0006` design.
- [ ] Approve postal-code prefix + locality service-area model.
- [ ] Approve operating-unit-owned catalogue with optional `branch_id` override.
- [ ] Approve private media metadata boundary (no external provider yet).
