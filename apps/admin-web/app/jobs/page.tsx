'use client';

import React, { useCallback, useState } from 'react';

interface JobDto {
  id: string;
  status: string;
  currency: string;
  total_amount: string;
  assigned_technician_id: string | null;
}

const API_BASE = process.env.NEXT_PUBLIC_API_URL ?? 'http://127.0.0.1:8080';

export default function JobsDispatchPage() {
  const [token, setToken] = useState('');
  const [jobs, setJobs] = useState<JobDto[]>([]);
  const [techId, setTechId] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): HeadersInit => {
    const headers: Record<string, string> = { 'Content-Type': 'application/json' };
    if (token.trim()) headers['Authorization'] = `Bearer ${token.trim()}`;
    return headers;
  }, [token]);

  const loadJobs = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/jobs`, { headers: authHeaders() });
      if (!res.ok) throw new Error(`Failed to load jobs (${res.status})`);
      setJobs(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load jobs');
    } finally {
      setLoading(false);
    }
  }, [authHeaders]);

  const handleAssign = async (jobId: string) => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/jobs/${jobId}/assign`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({ technician_user_id: techId }),
      });
      if (!res.ok) throw new Error(`Assign failed (${res.status})`);
      setStatusMessage(`Assigned job ${jobId}`);
      await loadJobs();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Assign failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <main style={{ maxWidth: 880, margin: '0 auto', padding: 24, fontFamily: 'sans-serif' }}>
      <h1>Jobs &amp; Dispatch</h1>
      <div style={{ display: 'flex', gap: 8, marginBottom: 16 }}>
        <input type="password" value={token} onChange={(e) => setToken(e.target.value)} placeholder="Bearer token" />
        <input value={techId} onChange={(e) => setTechId(e.target.value)} placeholder="Technician User ID" />
        <button type="button" onClick={() => void loadJobs()} disabled={loading}>
          {loading ? 'Loading...' : 'Refresh Jobs'}
        </button>
      </div>
      {error && <div role="alert" style={{ color: '#dc2626', marginBottom: 12 }}>{error}</div>}
      {statusMessage && <div role="status" style={{ color: '#166534', marginBottom: 12 }}>{statusMessage}</div>}
      {jobs.length === 0 ? (
        <p>No jobs loaded.</p>
      ) : (
        <ul>
          {jobs.map((j) => (
            <li key={j.id}>
              {j.id} — {j.status} ({j.currency} {j.total_amount}){' '}
              <button type="button" onClick={() => void handleAssign(j.id)} disabled={loading || !techId}>
                Assign
              </button>{' '}
              <button
                type="button"
                onClick={() =>
                  void fetch(`${API_BASE}/api/v1/jobs/${j.id}/confirm`, {
                    method: 'POST',
                    headers: authHeaders(),
                  }).then(() => void loadJobs())
                }
                disabled={loading}
              >
                Confirm
              </button>{' '}
              <button
                type="button"
                onClick={() =>
                  void fetch(`${API_BASE}/api/v1/jobs/${j.id}/cancel`, {
                    method: 'POST',
                    headers: authHeaders(),
                    body: JSON.stringify({}),
                  }).then(() => void loadJobs())
                }
                disabled={loading}
              >
                Cancel
              </button>
            </li>
          ))}
        </ul>
      )}
    </main>
  );
}
