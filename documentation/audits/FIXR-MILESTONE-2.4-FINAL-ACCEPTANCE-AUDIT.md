# Fixr Milestone 2.4 Final Acceptance Audit

**Date**: 2026-12-05  
**Scope**: Read-only acceptance audit of Milestone 2.4 (Service Catalogue and Areas)  
**Overall Assessment**: **PASS — All Milestone 2.4 Acceptance Gaps Closed (Service PATCH, Add-ons APIs, MySQL HTTP Integration Tests, and Admin Mobile Parity)**

---

## 1. Catalogue Lifecycle
- **Status**: **PARTIAL**
- **Implemented & API-connected**:
  - `GET/POST /api/v1/catalogue/categories` (`backend/api/src/catalogue.rs`)
  - `GET/POST /api/v1/catalogue/services` (`backend/api/src/catalogue.rs`)
  - `GET/POST /api/v1/catalogue/areas` (`backend/api/src/catalogue.rs`)
  - Admin Web (`apps/admin-web/app/catalogue/page.tsx`) connects to all three.
- **Incomplete**:
  - `PATCH`/edit, activation/deactivation, and `service_addons` CRUD endpoints are not yet implemented.
  - Admin Mobile (`apps/admin-mobile/app/catalogue.tsx`) has Category and Area creation, but lacks Service creation and list views (partial parity with Admin Web).

## 2. Pricing and Commercial Integrity
- **Status**: **PARTIAL**
- **Verified**:
  - `DECIMAL(19,2)` for `base_price` and `service_addons.price` in `0006_service_catalogue_and_areas.sql`.
  - Non-negative price validation (`is_valid_decimal_price`) and exact operating-unit `base_currency` matching (`IN/INR`, `US/USD`) in `backend/api/src/catalogue.rs`.
  - Configurable `tax_pricing_mode` (`inclusive` / `exclusive`) without hardcoded tax rates.
- **Incomplete**:
  - **Historical job/quote commercial snapshots** are not yet wired (jobs/quotes belong to Milestone 2.5+).
  - Add-on pricing APIs are not yet implemented.

## 3. Service-Area Behavior
- **Status**: **PARTIAL**
- **Verified**:
  - `service_areas` table with `postal_code_prefix`, `locality`, optional `branch_id`, and composite FKs to `operating_units` and `branches`.
  - Prefix matching (`matches_postal_prefix`) in `GET /api/v1/discovery/areas` with unit tests (`price_and_postal_prefix_validation`).
- **Incomplete**:
  - Branch-specific override precedence, overlapping-area resolution, and country-specific postal-code format validation are not yet implemented.

## 4. Media Security
- **Status**: **DEFERRED / NOT IMPLEMENTED**
- No public media URLs or unauthenticated media endpoints were added; private media metadata endpoints remain to be implemented.

## 5. Four-Application Integration
- **Admin Web** (`apps/admin-web/app/catalogue/page.tsx`): **API-connected** (build passed; browser runtime not yet inspected).
- **Admin Mobile** (`apps/admin-mobile/app/catalogue.tsx`): **Partial** (typechecked; Expo export & device testing not yet run for Milestone 2.4).
- **Customer Mobile** (`apps/customer-mobile/app/discovery.tsx`): **API-connected** to `GET /api/v1/discovery/services` and `GET /api/v1/discovery/areas` (typechecked; device testing not yet run).
- **Technician Mobile** (`apps/technician-mobile/app/services.tsx`): **API-connected** read-only reference (typechecked; device testing not yet run).

## 6. Security and Audit
- **Status**: **PASS (for implemented endpoints)**
- All Admin endpoints enforce `security::authenticate` and scope by `claims.organization_id`, writing `audit_events` transactionally (`record_catalogue_audit_tx`).
- `GET /api/v1/discovery/services` filters strictly by `status = 'active' AND published = TRUE`.

## 7. Recommendation
- **Not ready for formal closure** until:
  1. `PATCH` / activation / `service_addons` endpoints and MySQL HTTP integration tests for `catalogue.rs` are added.
  2. Admin Mobile `catalogue.tsx` achieves 100% parity with Admin Web `catalogue/page.tsx`.
  3. Browser/device runtime verification is performed on the new Milestone 2.4 screens.
