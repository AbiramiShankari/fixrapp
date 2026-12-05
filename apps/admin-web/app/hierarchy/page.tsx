'use client';

import React, { useCallback, useEffect, useState } from 'react';

interface OperatingUnit {
  id: string;
  code: string;
  name: string;
  country_code: string;
  base_currency: string;
  timezone: string;
  locale: string;
  tax_pricing_mode: string;
  status: string;
}

interface Branch {
  id: string;
  operating_unit_id: string;
  code: string;
  name: string;
  status: string;
}

const API_BASE = process.env.NEXT_PUBLIC_API_URL ?? 'http://127.0.0.1:8080';

export default function HierarchySetupPage() {
  const [token, setToken] = useState('');
  const [units, setUnits] = useState<OperatingUnit[]>([]);
  const [selectedUnitId, setSelectedUnitId] = useState('');
  const [branches, setBranches] = useState<Branch[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const [unitCode, setUnitCode] = useState('');
  const [unitName, setUnitName] = useState('');
  const [countryCode, setCountryCode] = useState('IN');
  const [currency, setCurrency] = useState('INR');
  const [timezone, setTimezone] = useState('Asia/Kolkata');
  const [locale, setLocale] = useState('en-IN');
  const [taxMode, setTaxMode] = useState<'inclusive' | 'exclusive'>('inclusive');

  const [branchCode, setBranchCode] = useState('');
  const [branchName, setBranchName] = useState('');

  const authHeaders = useCallback((): HeadersInit => {
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (token.trim()) headers['Authorization'] = `Bearer ${token.trim()}`;
    return headers;
  }, [token]);

  const loadUnits = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/hierarchy/operating-units`, {
        headers: authHeaders(),
      });
      if (!res.ok) throw new Error(`Failed to load operating units (${res.status})`);
      const data: OperatingUnit[] = await res.json();
      setUnits(data);
      if (data.length > 0 && !selectedUnitId) {
        setSelectedUnitId(data[0].id);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load operating units');
    } finally {
      setLoading(false);
    }
  }, [authHeaders, selectedUnitId]);

  const loadBranches = useCallback(
    async (unitId: string) => {
      if (!unitId) return;
      try {
        const res = await fetch(`${API_BASE}/api/v1/hierarchy/operating-units/${unitId}/branches`, {
          headers: authHeaders(),
        });
        if (!res.ok) throw new Error(`Failed to load branches (${res.status})`);
        setBranches(await res.json());
      } catch (err) {
        setError(err instanceof Error ? err.message : 'Unable to load branches');
      }
    },
    [authHeaders],
  );

  useEffect(() => {
    if (token.trim()) {
      void loadUnits();
    }
  }, [token, loadUnits]);

  useEffect(() => {
    if (token.trim() && selectedUnitId) {
      void loadBranches(selectedUnitId);
    }
  }, [token, selectedUnitId, loadBranches]);

  const handleCreateUnit = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/hierarchy/operating-units`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          code: unitCode,
          name: unitName,
          country_code: countryCode,
          base_currency: currency,
          timezone,
          locale,
          tax_policy_key: null,
          tax_pricing_mode: taxMode,
          address_policy_key: `${countryCode.toLowerCase()}_default`,
          phone_region: countryCode,
        }),
      });
      if (!res.ok) throw new Error(`Operating unit creation failed (${res.status})`);
      const created: OperatingUnit = await res.json();
      setStatusMessage(`Created operating unit ${created.code} (${created.country_code}/${created.base_currency})`);
      setUnitCode('');
      setUnitName('');
      await loadUnits();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Operating unit creation failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCreateBranch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedUnitId) {
      setError('Select an operating unit first');
      return;
    }
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/hierarchy/operating-units/${selectedUnitId}/branches`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          code: branchCode,
          name: branchName,
          address: null,
          phone: null,
          email: null,
        }),
      });
      if (!res.ok) throw new Error(`Branch creation failed (${res.status})`);
      const created: Branch = await res.json();
      setStatusMessage(`Created branch ${created.code} — ${created.name}`);
      setBranchCode('');
      setBranchName('');
      await loadBranches(selectedUnitId);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Branch creation failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <main style={{ maxWidth: 880, margin: '0 auto', padding: 24, fontFamily: 'sans-serif' }}>
      <h1>Hierarchy &amp; Access Setup</h1>
      <p>Configure Business Group operating units, branches, and explicit memberships.</p>

      <div style={{ marginBottom: 16 }}>
        <label>
          Bearer Token (Session)
          <input
            type="password"
            value={token}
            onChange={(e) => setToken(e.target.value)}
            placeholder="Paste access token to connect"
            style={{ marginLeft: 8, width: 320 }}
          />
        </label>
        <button type="button" onClick={() => void loadUnits()} disabled={loading} style={{ marginLeft: 8 }}>
          {loading ? 'Loading...' : 'Refresh'}
        </button>
      </div>

      {error && (
        <div role="alert" style={{ padding: 12, marginBottom: 16, border: '1px solid #dc2626', color: '#dc2626' }}>
          {error}
        </div>
      )}

      {statusMessage && (
        <div role="status" style={{ padding: 12, marginBottom: 16, border: '1px solid #16a34a', color: '#166534' }}>
          {statusMessage}
        </div>
      )}

      <section aria-labelledby="unit-heading" style={{ marginBottom: 32 }}>
        <h2 id="unit-heading">Operating Unit</h2>
        {units.length === 0 ? (
          <p>No operating units loaded.</p>
        ) : (
          <ul>
            {units.map((u) => (
              <li key={u.id}>
                <button type="button" onClick={() => setSelectedUnitId(u.id)}>
                  {u.code} — {u.name} ({u.country_code}/{u.base_currency})
                </button>
              </li>
            ))}
          </ul>
        )}
        <form onSubmit={(e) => void handleCreateUnit(e)} style={{ display: 'grid', gap: 12 }}>
          <label>
            Unit Code (F-A14.UNIT.CODE)
            <input value={unitCode} onChange={(e) => setUnitCode(e.target.value)} required />
          </label>
          <label>
            Unit Name (F-A14.UNIT.NAME)
            <input value={unitName} onChange={(e) => setUnitName(e.target.value)} required />
          </label>
          <label>
            Country (F-A14.UNIT.COUNTRY)
            <select value={countryCode} onChange={(e) => setCountryCode(e.target.value)}>
              <option value="IN">IN</option>
              <option value="US">US</option>
            </select>
          </label>
          <label>
            Base Currency (F-A14.UNIT.CURRENCY)
            <select value={currency} onChange={(e) => setCurrency(e.target.value)}>
              <option value="INR">INR</option>
              <option value="USD">USD</option>
            </select>
          </label>
          <label>
            Timezone (F-A14.UNIT.TIMEZONE)
            <input value={timezone} onChange={(e) => setTimezone(e.target.value)} required />
          </label>
          <label>
            Locale (F-A14.UNIT.LOCALE)
            <input value={locale} onChange={(e) => setLocale(e.target.value)} required />
          </label>
          <label>
            Tax Pricing Mode (F-A14.UNIT.TAX_MODE)
            <select
              value={taxMode}
              onChange={(e) => setTaxMode(e.target.value as 'inclusive' | 'exclusive')}
            >
              <option value="inclusive">inclusive</option>
              <option value="exclusive">exclusive</option>
            </select>
          </label>
          <button type="submit" disabled={loading}>
            Save Operating Unit
          </button>
        </form>
      </section>

      <section aria-labelledby="branch-heading">
        <h2 id="branch-heading">Branch</h2>
        {branches.length === 0 ? (
          <p>No branches loaded for selected operating unit.</p>
        ) : (
          <ul>
            {branches.map((b) => (
              <li key={b.id}>
                {b.code} — {b.name} ({b.status})
              </li>
            ))}
          </ul>
        )}
        <form onSubmit={(e) => void handleCreateBranch(e)} style={{ display: 'grid', gap: 12 }}>
          <label>
            Branch Code (F-A14.BRANCH.CODE)
            <input value={branchCode} onChange={(e) => setBranchCode(e.target.value)} required />
          </label>
          <label>
            Branch Name (F-A14.BRANCH.NAME)
            <input value={branchName} onChange={(e) => setBranchName(e.target.value)} required />
          </label>
          <button type="submit" disabled={loading}>
            Save Branch
          </button>
        </form>
      </section>
    </main>
  );
}
