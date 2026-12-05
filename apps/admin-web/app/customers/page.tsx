'use client';

import React, { useCallback, useState } from 'react';

interface CustomerDto {
  id: string;
  name: string;
  phone: string | null;
  email: string | null;
  status: string;
  total_jobs: number;
  total_spend: string;
}

const API_BASE = process.env.NEXT_PUBLIC_API_URL ?? 'http://127.0.0.1:8080';

export default function CustomersPage() {
  const [token, setToken] = useState('');
  const [operatingUnitId, setOperatingUnitId] = useState('');
  const [customers, setCustomers] = useState<CustomerDto[]>([]);
  const [name, setName] = useState('');
  const [phone, setPhone] = useState('');
  const [email, setEmail] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): HeadersInit => {
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (token.trim()) headers['Authorization'] = `Bearer ${token.trim()}`;
    return headers;
  }, [token]);

  const loadCustomers = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/customers?limit=25`, { headers: authHeaders() });
      if (!res.ok) throw new Error(`Failed to load customers (${res.status})`);
      setCustomers(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load customers');
    } finally {
      setLoading(false);
    }
  }, [authHeaders]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/customers`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          operating_unit_id: operatingUnitId,
          name,
          phone: phone || null,
          email: email || null,
        }),
      });
      if (!res.ok) throw new Error(`Create customer failed (${res.status})`);
      const data = await res.json();
      setStatusMessage(
        data.duplicate_warning
          ? `Created customer ${data.customer.name} (Warning: possible duplicate phone/email)`
          : `Created customer ${data.customer.name}`,
      );
      setName('');
      setPhone('');
      setEmail('');
      await loadCustomers();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create customer failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <main style={{ maxWidth: 880, margin: '0 auto', padding: 24, fontFamily: 'sans-serif' }}>
      <h1>Customers (CRM)</h1>
      <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
        <input type="password" value={token} onChange={(e) => setToken(e.target.value)} placeholder="Bearer token" />
        <input value={operatingUnitId} onChange={(e) => setOperatingUnitId(e.target.value)} placeholder="Operating Unit ID" />
        <button type="button" onClick={() => void loadCustomers()} disabled={loading}>
          {loading ? 'Loading...' : 'Refresh'}
        </button>
      </div>
      {error && <div role="alert" style={{ color: '#dc2626', marginBottom: 12 }}>{error}</div>}
      {statusMessage && <div role="status" style={{ color: '#166534', marginBottom: 12 }}>{statusMessage}</div>}

      <form onSubmit={(e) => void handleCreate(e)} style={{ display: 'grid', gap: 8, marginBottom: 24 }}>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Customer name" required />
        <input value={phone} onChange={(e) => setPhone(e.target.value)} placeholder="Phone" />
        <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="Email" />
        <button type="submit" disabled={loading}>Add Customer</button>
      </form>

      {customers.length === 0 ? (
        <p>No customers loaded.</p>
      ) : (
        <ul>
          {customers.map((c) => (
            <li key={c.id}>
              {c.name} — {c.phone ?? 'No phone'} — {c.status} (Jobs: {c.total_jobs}, Spend: {c.total_spend})
            </li>
          ))}
        </ul>
      )}
    </main>
  );
}
