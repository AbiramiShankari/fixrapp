'use client';

import React, { useCallback, useState } from 'react';

interface CategoryDto {
  id: string;
  name: string;
  status: string;
}

interface ServiceDto {
  id: string;
  code: string;
  name: string;
  base_price: string;
  currency: string;
  status: string;
  published: boolean;
}

interface AreaDto {
  id: string;
  postal_code_prefix: string;
  locality: string;
  status: string;
}

const API_BASE = process.env.NEXT_PUBLIC_API_URL ?? 'http://127.0.0.1:8080';

export default function CatalogueManagementPage() {
  const [token, setToken] = useState('');
  const [operatingUnitId, setOperatingUnitId] = useState('');
  const [categories, setCategories] = useState<CategoryDto[]>([]);
  const [services, setServices] = useState<ServiceDto[]>([]);
  const [areas, setAreas] = useState<AreaDto[]>([]);
  const [catName, setCatName] = useState('');
  const [svcCode, setSvcCode] = useState('');
  const [svcName, setSvcName] = useState('');
  const [svcPrice, setSvcPrice] = useState('');
  const [svcCurrency, setSvcCurrency] = useState('INR');
  const [svcCategoryId, setSvcCategoryId] = useState('');
  const [areaPrefix, setAreaPrefix] = useState('');
  const [areaLocality, setAreaLocality] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): HeadersInit => {
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (token.trim()) headers['Authorization'] = `Bearer ${token.trim()}`;
    return headers;
  }, [token]);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [cRes, sRes, aRes] = await Promise.all([
        fetch(`${API_BASE}/api/v1/catalogue/categories`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/catalogue/services`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/catalogue/areas`, { headers: authHeaders() }),
      ]);
      if (!cRes.ok || !sRes.ok || !aRes.ok) throw new Error('Failed to load catalogue');
      const cData: CategoryDto[] = await cRes.json();
      setCategories(cData);
      if (cData.length > 0 && !svcCategoryId) setSvcCategoryId(cData[0].id);
      setServices(await sRes.json());
      setAreas(await aRes.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load catalogue');
    } finally {
      setLoading(false);
    }
  }, [authHeaders, svcCategoryId]);

  const handleCreateCategory = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/catalogue/categories`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({ operating_unit_id: operatingUnitId, name: catName }),
      });
      if (!res.ok) throw new Error(`Create category failed (${res.status})`);
      setStatusMessage(`Created category ${catName}`);
      setCatName('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create category failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCreateService = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/catalogue/services`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          operating_unit_id: operatingUnitId,
          category_id: svcCategoryId,
          code: svcCode,
          name: svcName,
          base_price: svcPrice,
          currency: svcCurrency,
          tax_pricing_mode: 'inclusive',
          status: 'active',
          published: true,
        }),
      });
      if (!res.ok) throw new Error(`Create service failed (${res.status})`);
      setStatusMessage(`Created service ${svcCode}`);
      setSvcCode('');
      setSvcName('');
      setSvcPrice('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create service failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCreateArea = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/catalogue/areas`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          operating_unit_id: operatingUnitId,
          postal_code_prefix: areaPrefix,
          locality: areaLocality,
        }),
      });
      if (!res.ok) throw new Error(`Create area failed (${res.status})`);
      setStatusMessage(`Created service area ${areaPrefix} — ${areaLocality}`);
      setAreaPrefix('');
      setAreaLocality('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create area failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <main style={{ maxWidth: 880, margin: '0 auto', padding: 24, fontFamily: 'sans-serif' }}>
      <h1>Service Catalogue &amp; Areas</h1>
      <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
        <input type="password" value={token} onChange={(e) => setToken(e.target.value)} placeholder="Bearer token" />
        <input value={operatingUnitId} onChange={(e) => setOperatingUnitId(e.target.value)} placeholder="Operating Unit ID" />
        <button type="button" onClick={() => void loadAll()} disabled={loading}>
          {loading ? 'Loading...' : 'Refresh'}
        </button>
      </div>
      {error && <div role="alert" style={{ color: '#dc2626', marginBottom: 12 }}>{error}</div>}
      {statusMessage && <div role="status" style={{ color: '#166534', marginBottom: 12 }}>{statusMessage}</div>}

      <section style={{ marginBottom: 24 }}>
        <h2>Categories</h2>
        <form onSubmit={(e) => void handleCreateCategory(e)} style={{ display: 'flex', gap: 8 }}>
          <input value={catName} onChange={(e) => setCatName(e.target.value)} placeholder="Category name" required />
          <button type="submit" disabled={loading}>Add Category</button>
        </form>
        <ul>{categories.map((c) => <li key={c.id}>{c.name} ({c.status})</li>)}</ul>
      </section>

      <section style={{ marginBottom: 24 }}>
        <h2>Services</h2>
        <form onSubmit={(e) => void handleCreateService(e)} style={{ display: 'grid', gap: 8 }}>
          <input value={svcCode} onChange={(e) => setSvcCode(e.target.value)} placeholder="Service code" required />
          <input value={svcName} onChange={(e) => setSvcName(e.target.value)} placeholder="Service name" required />
          <input value={svcPrice} onChange={(e) => setSvcPrice(e.target.value)} placeholder="Base price (e.g. 499.00)" required />
          <select value={svcCurrency} onChange={(e) => setSvcCurrency(e.target.value)}>
            <option value="INR">INR</option>
            <option value="USD">USD</option>
          </select>
          <select value={svcCategoryId} onChange={(e) => setSvcCategoryId(e.target.value)}>
            {categories.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <button type="submit" disabled={loading}>Add Service</button>
        </form>
        <ul>{services.map((s) => <li key={s.id}>{s.code} — {s.name} ({s.currency} {s.base_price})</li>)}</ul>
      </section>

      <section>
        <h2>Service Areas</h2>
        <form onSubmit={(e) => void handleCreateArea(e)} style={{ display: 'flex', gap: 8 }}>
          <input value={areaPrefix} onChange={(e) => setAreaPrefix(e.target.value)} placeholder="Postal prefix" required />
          <input value={areaLocality} onChange={(e) => setAreaLocality(e.target.value)} placeholder="Locality" required />
          <button type="submit" disabled={loading}>Add Area</button>
        </form>
        <ul>{areas.map((a) => <li key={a.id}>{a.postal_code_prefix} — {a.locality}</li>)}</ul>
      </section>
    </main>
  );
}
