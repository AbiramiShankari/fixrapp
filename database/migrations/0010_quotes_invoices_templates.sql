-- Milestone 2.7: Quotes, Invoices and Templates
-- Forward-only additive migration. Preserves 0001-0009.

CREATE TABLE document_templates (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  doc_type ENUM('quote', 'invoice') NOT NULL,
  name VARCHAR(120) NOT NULL,
  header_text VARCHAR(255) NULL,
  footer_text VARCHAR(255) NULL,
  logo_ref VARCHAR(255) NULL,
  is_default BOOLEAN NOT NULL DEFAULT FALSE,
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  CONSTRAINT fk_templates_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE quotes (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  customer_id BINARY(16) NOT NULL,
  job_id BINARY(16) NULL,
  template_id BINARY(16) NULL,
  quote_number VARCHAR(40) NOT NULL,
  status ENUM('draft', 'sent', 'accepted', 'rejected', 'expired', 'revised') NOT NULL DEFAULT 'draft',
  currency CHAR(3) NOT NULL,
  subtotal_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  discount_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  tax_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  total_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  valid_until DATE NULL,
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_quotes_org_unit_num (organization_id, operating_unit_id, quote_number),
  UNIQUE KEY uq_quotes_org_unit_id (organization_id, operating_unit_id, id),
  CONSTRAINT fk_quotes_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_quotes_customer FOREIGN KEY (organization_id, operating_unit_id, customer_id)
    REFERENCES customers(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);

CREATE TABLE quote_line_items (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  quote_id BINARY(16) NOT NULL,
  description VARCHAR(255) NOT NULL,
  quantity DECIMAL(19,4) NOT NULL DEFAULT 1.0000,
  unit_price DECIMAL(19,2) NOT NULL,
  line_total DECIMAL(19,2) NOT NULL,
  CONSTRAINT fk_quote_lines_quote FOREIGN KEY (organization_id, operating_unit_id, quote_id)
    REFERENCES quotes(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);

CREATE TABLE invoice_sequences (
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  next_number BIGINT UNSIGNED NOT NULL DEFAULT 1,
  PRIMARY KEY (organization_id, operating_unit_id),
  CONSTRAINT fk_inv_seq_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT
);

CREATE TABLE billing_invoices (
  id BINARY(16) PRIMARY KEY,
  organization_id BINARY(16) NOT NULL,
  operating_unit_id BINARY(16) NOT NULL,
  customer_id BINARY(16) NOT NULL,
  quote_id BINARY(16) NULL,
  job_id BINARY(16) NULL,
  invoice_number VARCHAR(40) NULL,
  status ENUM('draft', 'issued', 'void') NOT NULL DEFAULT 'draft',
  currency CHAR(3) NOT NULL,
  subtotal_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  tax_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  total_amount DECIMAL(19,2) NOT NULL DEFAULT 0.00,
  issued_at TIMESTAMP(6) NULL,
  due_date DATE NULL,
  version BIGINT UNSIGNED NOT NULL DEFAULT 1,
  created_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6),
  updated_at TIMESTAMP(6) NOT NULL DEFAULT CURRENT_TIMESTAMP(6)
    ON UPDATE CURRENT_TIMESTAMP(6),
  UNIQUE KEY uq_billing_invoices_org_unit_num (organization_id, operating_unit_id, invoice_number),
  CONSTRAINT fk_billing_invoices_org_unit FOREIGN KEY (organization_id, operating_unit_id)
    REFERENCES operating_units(organization_id, id) ON DELETE RESTRICT,
  CONSTRAINT fk_billing_invoices_customer FOREIGN KEY (organization_id, operating_unit_id, customer_id)
    REFERENCES customers(organization_id, operating_unit_id, id) ON DELETE RESTRICT
);
