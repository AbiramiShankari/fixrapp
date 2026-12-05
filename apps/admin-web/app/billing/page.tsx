'use client';

import React, { useCallback, useState } from 'react';

interface QuoteDto {
  id: string;
  quote_number: string;
  status: string;
  currency: string;
  total_amount: string;
}

interface InvoiceDto {
  id: string;
  invoice_number: string | null;
  status: string;
  currency: string;
  total_amount: string;
}

const API_BASE = process.env.NEXT_PUBLIC_API_URL ?? 'http://127.0.0.1:8090';

export default function BillingPage() {
  const [token, setToken] = useState('');
  const [quotes, setQuotes] = useState<QuoteDto[]>([]);
  const [invoices, setInvoices] = useState<InvoiceDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const authHeaders = useCallback((): HeadersInit => {
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (token.trim()) headers['Authorization'] = `Bearer ${token.trim()}`;
    return headers;
  }, [token]);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [qRes, iRes] = await Promise.all([
        fetch(`${API_BASE}/api/v1/quotes`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/invoices`, { headers: authHeaders() }),
      ]);
      if (!qRes.ok || !iRes.ok) throw new Error('Failed to load quotes/invoices');
      setQuotes(await qRes.json());
      setInvoices(await iRes.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load billing');
    } finally {
      setLoading(false);
    }
  }, [authHeaders]);

  return (
    <main style={{ maxWidth: 880, margin: '0 auto', padding: 24, fontFamily: 'sans-serif' }}>
      <h1>Quotes, Invoices &amp; Templates</h1>
      <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
        <input type="password" value={token} onChange={(e) => setToken(e.target.value)} placeholder="Bearer token" />
        <button type="button" onClick={() => void loadAll()} disabled={loading}>
          {loading ? 'Loading...' : 'Refresh'}
        </button>
      </div>
      {error && <div role="alert" style={{ color: '#dc2626', marginBottom: 12 }}>{error}</div>}
      <section style={{ marginBottom: 24 }}>
        <h2>Quotes ({quotes.length})</h2>
        <ul>{quotes.map((q) => <li key={q.id}>{q.quote_number} — {q.status} ({q.currency} {q.total_amount})</li>)}</ul>
      </section>
      <section>
        <h2>Invoices ({invoices.length})</h2>
        <ul>
          {invoices.map((i) => (
            <li key={i.id}>
              {i.invoice_number ?? 'DRAFT'} — {i.status} ({i.currency} {i.total_amount}){' '}
              {i.status === 'draft' && (
                <button
                  type="button"
                  onClick={() =>
                    void fetch(`${API_BASE}/api/v1/invoices/${i.id}/issue`, {
                      method: 'POST',
                      headers: authHeaders(),
                    }).then(() => void loadAll())
                  }
                >
                  Issue
                </button>
              )}
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}
