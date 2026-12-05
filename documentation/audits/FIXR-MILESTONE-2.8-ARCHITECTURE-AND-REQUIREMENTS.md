# Fixr — Milestone 2.8.0: Payments, Refunds, and Payouts — Architecture and Requirements Plan

**Repository:** `C:\Users\HP\.gemini\antigravity\scratch\fixrapp`  
**Milestone:** 2.8 — Payments, Refunds, and Payouts  
**Phase:** 2.8.0 — Architecture, Requirements, and Implementation Plan  
**Status:** Planning Complete — Awaiting Owner Approval  

> [!IMPORTANT]
> **Planning-Only Deliverable:** No payment processing code, database migrations, or gateway integrations have been implemented in Milestone 2.8.0. Milestone 2.7 remains **Ready with Conditions**.

---

## 1. Source Requirement Traceability

This plan traces requirements from `FSM_Modules_Pages_Fields.pdf` and `ADR-0001-BUSINESS-HIERARCHY-AND-ACCESS.md`:

| Source Module / Area | Requirement | Target Milestone 2.8 Component |
| :--- | :--- | :--- |
| **Admin A8 (Invoices & Payments)** | View invoice payment status (`Unpaid`, `Partially Paid`, `Paid`, `Refunded`, `Void`), record manual/offline payments (cash, bank transfer, cheque), issue refunds, and view payment ledger & reconciliation. | `payments`, `payment_attempts`, `refunds`, `payment_ledger_entries` + Admin Web & Admin Mobile payment/refund views |
| **Customer P4 (Payments & Invoices)** | View issued invoices, pay online via checkout/payment link, view payment receipts, and see refund status. | Customer Mobile & Web checkout flow + `payment_intents` / `checkout_sessions` |
| **Technician App** | Collect on-site payment (cash/UPI/card link) for assigned jobs where permitted, and view job payment status (`Paid` / `Due`). | Technician Mobile payment collection / status view |
| **ADR-0001 (Hierarchy & Currency)** | Business Group (`organizations`) -> Operating Unit -> Branch isolation; `IN`/`INR` and `US`/`USD` with no automatic FX conversion; `DECIMAL(19,2)` amounts; midpoint-away-from-zero rounding; transactional outbox. | Operating-unit-scoped gateway routing, currency-locked ledger, outbox events |

---

## 2. Payment Domain Model

### Core Entities
- **Payment Intent / Order (`payment_intents`)**: Represents an authorized intent to collect a specific amount (`DECIMAL(19,2)`) in the operating unit's currency (`INR` or `USD`) for a single `billing_invoices` record.
- **Payment Attempt (`payment_attempts`)**: Individual gateway or manual collection attempt under a `payment_intent` (supports retries without losing audit history).
- **Payment (`payments`)**: Immutable record of a confirmed/settled payment (online gateway capture or verified manual/offline collection).
- **Refund (`refunds`)**: Immutable record of a full or partial refund against a settled `payments` record, tracked through gateway/manual lifecycle.
- **Payout / Settlement (`payouts`)**: Optional/future-ready entity representing gateway settlements to the tenant's operating-unit bank account, or technician/vendor payouts if enabled.
- **Payment Ledger Entry (`payment_ledger_entries`)**: Append-only double-entry-style or signed-amount financial log (`charge`, `refund`, `fee`, `adjustment`) ensuring `invoice.amount_paid` and `invoice.balance_due` are always derivable and auditable.
- **Webhook Event (`gateway_webhook_events`)**: Idempotent inbox table storing raw verified webhook payloads, `provider_event_id`, signature verification status, and processing state.

---

## 3. Database Entity & Relationship Proposal (Additive Forward-Only)

All new tables will be introduced in future additive SQLx migrations (e.g., `0011_payments_and_refunds.sql`) without modifying `0010_quotes_invoices_templates.sql`.

- `billing_invoices` (existing)
  - Additive columns (or derived view/projection): `paid_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00`, `refunded_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00`, `payment_status ENUM('unpaid','partially_paid','paid','partially_refunded','refunded') NOT NULL DEFAULT 'unpaid'`.
  - Existing `status ENUM('draft','issued','void')` remains the document lifecycle; `payment_status` tracks financial settlement.
- `payment_intents`
  - `id`, `organization_id`, `operating_unit_id`, `branch_id`, `invoice_id`, `customer_id`, `currency CHAR(3)`, `amount DECIMAL(19,2)`, `status`, `idempotency_key`, `provider`, `provider_intent_id`, `created_by_user_id`, `created_at`, `updated_at`.
  - Unique constraint on `(organization_id, idempotency_key)`.
- `payment_attempts`
  - `id`, `payment_intent_id`, `attempt_number`, `provider`, `provider_reference`, `status`, `failure_code`, `failure_message`, `created_at`.
- `payments`
  - `id`, `organization_id`, `operating_unit_id`, `branch_id`, `invoice_id`, `payment_intent_id` (nullable for manual payments), `method ENUM('card','upi','netbanking','ach','cash','bank_transfer','cheque','other')`, `provider`, `provider_payment_id`, `currency CHAR(3)`, `amount DECIMAL(19,2)`, `status ENUM('captured','settled','failed')`, `recorded_by_user_id`, `captured_at`, `created_at`.
- `refunds`
  - `id`, `organization_id`, `operating_unit_id`, `branch_id`, `payment_id`, `invoice_id`, `currency CHAR(3)`, `amount DECIMAL(19,2)`, `reason`, `status ENUM('requested','pending_provider','succeeded','failed')`, `provider_refund_id`, `idempotency_key`, `requested_by_user_id`, `created_at`, `updated_at`.
- `gateway_webhook_events`
  - `id`, `provider`, `provider_event_id`, `event_type`, `signature_verified BOOLEAN`, `payload_json`, `processed_at`, `processing_error`, `created_at`.
  - Unique constraint on `(provider, provider_event_id)`.
- `payment_ledger_entries`
  - `id`, `organization_id`, `operating_unit_id`, `branch_id`, `invoice_id`, `payment_id`, `refund_id`, `entry_type ENUM('payment','refund','adjustment')`, `currency CHAR(3)`, `amount_signed DECIMAL(19,2)`, `created_at`.

---

## 4. Payment & Refund State Diagrams

```mermaid
stateDiagram-v2
    [*] --> Created: Create Payment Intent
    Created --> RequiresAction: Provider Checkout / 3DS / UPI
    Created --> Processing: Server-side / Manual Submit
    RequiresAction --> Processing: Customer Completes Auth
    Processing --> Succeeded: Webhook / Verified Capture
    Processing --> Failed: Provider Decline / Timeout
    RequiresAction --> Expired: TTL Elapsed
    Failed --> RequiresAction: Retry Attempt
    Succeeded --> [*]
```

```mermaid
stateDiagram-v2
    [*] --> Requested: Admin Initiates Refund
    Requested --> PendingProvider: Submitted to Gateway
    Requested --> Succeeded: Manual Refund Recorded
    PendingProvider --> Succeeded: Refund Webhook Confirmed
    PendingProvider --> Failed: Gateway Rejected
    Succeeded --> [*]
    Failed --> [*]
```

---

## 5. Gateway Abstraction Design (Rust)

Define a trait-based gateway abstraction in `fixr-api` (or a dedicated `fixr-payments` workspace crate):

```rust
#[async_trait]
pub trait PaymentGateway: Send + Sync {
    fn provider_name(&self) -> &'static str;
    fn supported_currencies(&self) -> &'static [&'static str];
    async fn create_intent(&self, req: CreateIntentRequest) -> Result<GatewayIntentResponse, GatewayError>;
    async fn verify_webhook(&self, headers: &HeaderMap, raw_body: &[u8]) -> Result<VerifiedWebhookEvent, GatewayError>;
    async fn create_refund(&self, req: CreateRefundRequest) -> Result<GatewayRefundResponse, GatewayError>;
}
```

- **Routing**: Resolved by `operating_unit.country_code` / `operating_unit.currency_code` (e.g., `IN`/`INR` -> India provider; `US`/`USD` -> US provider).
- **Webhook Processing**: Verify cryptographic signature against raw request bytes before JSON deserialization; persist to `gateway_webhook_events` with `ON DUPLICATE KEY` / unique-key idempotency; process inside a DB transaction that updates `payment_intents`, `payments`, `billing_invoices`, `payment_ledger_entries`, and emits an outbox event.

---

## 6. India & US Provider Comparison

| Criteria | India (`INR`) — **Razorpay** (Recommended) | India (`INR`) — Cashfree | US (`USD`) — **Stripe** (Recommended) |
| :--- | :--- | :--- | :--- |
| **Payment Methods** | UPI (Intent/Collect/QR), Cards, NetBanking, Wallets | UPI, Cards, NetBanking | Cards, ACH Direct Debit, Apple/Google Pay |
| **Webhook Security** | HMAC-SHA256 (`X-Razorpay-Signature`) | HMAC-SHA256 | HMAC-SHA256 (`Stripe-Signature` + timestamp) |
| **Refunds API** | Full & partial instant/normal refunds | Full & partial refunds | Full & partial refunds |
| **Idempotency** | Order/receipt + webhook `event_id` | Order ID + webhook idempotency | Native `Idempotency-Key` header + `event.id` |
| **Rust Integration** | Clean REST + `reqwest` + `hmac`/`sha2` | Clean REST + `reqwest` | Clean REST (`reqwest`) or `async-stripe` |

---

## 7. Four-Application Responsibility Matrix

| Capability | Admin Web | Admin Mobile | Technician Mobile | Customer Mobile / Web |
| :--- | :---: | :---: | :---: | :---: |
| View invoice payment status & ledger | Full | Full | Job-scoped summary | Own invoices only |
| Record manual/offline payment | Yes | Yes | Optional (if permitted) | No |
| Initiate online payment / checkout | Payment link | Payment link | Collect via link/QR | Yes (Pay Now) |
| Initiate / approve refund | Yes | Yes (if permitted) | No | No (view status only) |
| View payouts / reconciliation | Yes | Summary | No | No |

---

## 8. Authorization & Financial-Integrity Rules

1. **Milestone 2.7 Security Dependency (Blocking for Customer Online Payments):**
   - In Milestone 2.7, `ask_quote_question`, `accept_quote`, and `reject_quote` check `organization_id` rather than `customers.user_id = claims.sub` for customer-role actors.
   - **Rule:** Before enabling customer payment initiation or customer invoice/payment viewing in Milestone 2.8, customer-ownership authorization (`customers.user_id = claims.sub`) MUST be enforced on all customer-facing quote, invoice, and payment endpoints.
2. **Deny-by-Default RBAC**: Separate permissions for `payments:read`, `payments:create_manual`, `payments:refund`, and `payouts:read`, scoped to `organization_id`, `operating_unit_id`, and `branch_id`.
3. **No Premature `Paid` Status**: An invoice's `payment_status` may transition to `paid` or `partially_paid` ONLY when a verified `payments` record is committed inside the same DB transaction.
4. **Overpayment & Over-Refund Guards**:
   - `SUM(payments.amount) - SUM(refunds.amount)` must be validated under `SELECT ... FOR UPDATE` on `billing_invoices`.
   - `refund.amount` cannot exceed `payment.amount - already_refunded_for_payment`.
5. **Currency Lock**: `payment_intent.currency` and `payment.currency` must match `billing_invoices.currency` and `operating_unit.currency`.

---

## 9. Security & Operational Requirements

- **No Card/PCI Data Storage**: Never store raw PAN, CVV, or bank credentials in Fixr DB; use hosted checkout / tokenized provider SDKs.
- **Secrets Management**: Gateway API keys and webhook secrets loaded from environment/secret manager only; never hardcoded or logged.
- **Idempotency**: All payment-intent creations, manual payment recordings, refund requests, and webhook handlers must be idempotent.
- **Audit & Outbox**: Every state transition (`payment.succeeded`, `payment.failed`, `refund.succeeded`, `invoice.paid`) writes an `audit_logs` entry and a `domain_outbox_events` record in the same transaction.

---

## 10. Phased Implementation Sequence

1. **2.8.1 — Security Prerequisite & Schema**: Remediate Milestone 2.7 customer-ownership authorization (`customers.user_id = claims.sub`); add `0011_payments_and_refunds.sql` migration + Rust domain models and ledger/balance-calculation unit tests.
2. **2.8.2 — Core Payment & Manual Collection API**: Implement `PaymentGateway` trait, manual/offline payment recording, `SELECT ... FOR UPDATE` overpayment/refund guards, and MySQL integration tests.
3. **2.8.3 — Gateway Adapters & Webhooks**: Implement Stripe (`USD`) and Razorpay (`INR`) adapters, raw-body webhook signature verification, and idempotent `gateway_webhook_events` processing.
4. **2.8.4 — Four-App UI & E2E Verification**: Wire Admin Web, Admin Mobile, Technician Mobile, and Customer Mobile payment/refund flows; run end-to-end sandbox/test-mode verification.

---

## 11. Risks, Dependencies, and Unresolved Owner Decisions

### Unresolved Owner Decisions Needed
1. **Primary Providers**: Confirm **Razorpay** for India (`INR`) and **Stripe** for US (`USD`).
2. **Technician On-Site Collection**: Should Technicians be permitted to record manual cash/UPI payments on-site, or only generate/present a customer payment link?
3. **Partial Payments**: Should `billing_invoices` allow partial payments (installments/deposits) in 2.8, or require full invoice settlement?
4. **Payouts Scope**: Does Milestone 2.8 include gateway-to-merchant settlement reconciliation only, or also technician/vendor payouts?

### Key Risks & Dependencies
- **Dependency**: Milestone 2.7 customer-ownership fix must land before customer payment endpoints are enabled.
- **Risk**: Webhook delivery delays or out-of-order events — mitigated by `gateway_webhook_events` idempotency and state-machine guards.

---

## 12. Explicit Confirmation

> **No payment processing code, database migrations, or payment gateway integrations were implemented in Milestone 2.8.0.** Milestone 2.7 remains **Ready with Conditions** and untouched.
