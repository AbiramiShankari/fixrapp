'use client';

import React, { useCallback, useState } from 'react';

interface RoleDto {
  id: string;
  name: string;
  is_protected: boolean;
}

interface InvitationDto {
  id: string;
  email: string;
  role_id: string;
  revoked: boolean;
}

interface TeamMemberDto {
  user_id: string;
  name: string;
  email: string;
  role_id: string;
  status: string;
}

const API_BASE = process.env.NEXT_PUBLIC_API_URL ?? 'http://127.0.0.1:8080';

export default function TeamManagementPage() {
  const [token, setToken] = useState('');
  const [roles, setRoles] = useState<RoleDto[]>([]);
  const [invitations, setInvitations] = useState<InvitationDto[]>([]);
  const [team, setTeam] = useState<TeamMemberDto[]>([]);
  const [roleName, setRoleName] = useState('');
  const [inviteEmail, setInviteEmail] = useState('');
  const [inviteRoleId, setInviteRoleId] = useState('');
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
      const [rRes, iRes, tRes] = await Promise.all([
        fetch(`${API_BASE}/api/v1/roles`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/invitations`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/team`, { headers: authHeaders() }),
      ]);
      if (!rRes.ok || !iRes.ok || !tRes.ok) {
        throw new Error('Failed to load team, roles, or invitations');
      }
      const rData: RoleDto[] = await rRes.json();
      setRoles(rData);
      if (rData.length > 0 && !inviteRoleId) setInviteRoleId(rData[0].id);
      setInvitations(await iRes.json());
      setTeam(await tRes.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load team data');
    } finally {
      setLoading(false);
    }
  }, [authHeaders, inviteRoleId]);

  const handleCreateRole = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/roles`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({ name: roleName }),
      });
      if (!res.ok) throw new Error(`Create role failed (${res.status})`);
      setStatusMessage(`Created role ${roleName}`);
      setRoleName('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create role failed');
    } finally {
      setLoading(false);
    }
  };

  const handleIssueInvite = async (e: React.FormEvent) => {
    e.preventDefault();
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/invitations`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({ email: inviteEmail, role_id: inviteRoleId }),
      });
      if (!res.ok) throw new Error(`Invitation failed (${res.status})`);
      const data = await res.json();
      setStatusMessage(`Invitation created (${data.delivery_status})`);
      setInviteEmail('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Invitation failed');
    } finally {
      setLoading(false);
    }
  };

  const handleToggleStatus = async (userId: string, nextStatus: 'active' | 'inactive') => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/team/${userId}/status`, {
        method: 'PATCH',
        headers: authHeaders(),
        body: JSON.stringify({ status: nextStatus }),
      });
      if (!res.ok) throw new Error(`Status update failed (${res.status})`);
      setStatusMessage(`Updated member status to ${nextStatus}`);
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Status update failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <main style={{ maxWidth: 880, margin: '0 auto', padding: 24, fontFamily: 'sans-serif' }}>
      <h1>Roles, Invitations &amp; Team</h1>
      <div style={{ marginBottom: 16 }}>
        <input
          type="password"
          value={token}
          onChange={(e) => setToken(e.target.value)}
          placeholder="Paste access token"
          style={{ width: 320, marginRight: 8 }}
        />
        <button type="button" onClick={() => void loadAll()} disabled={loading}>
          {loading ? 'Loading...' : 'Refresh'}
        </button>
      </div>
      {error && <div role="alert" style={{ color: '#dc2626', marginBottom: 12 }}>{error}</div>}
      {statusMessage && <div role="status" style={{ color: '#166534', marginBottom: 12 }}>{statusMessage}</div>}

      <section style={{ marginBottom: 24 }}>
        <h2>Roles</h2>
        <form onSubmit={(e) => void handleCreateRole(e)} style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
          <input value={roleName} onChange={(e) => setRoleName(e.target.value)} placeholder="Role name" required />
          <button type="submit" disabled={loading}>Create Role</button>
        </form>
        {roles.length === 0 ? <p>No roles loaded.</p> : (
          <ul>{roles.map((r) => <li key={r.id}>{r.name} {r.is_protected ? '(Protected)' : ''}</li>)}</ul>
        )}
      </section>

      <section style={{ marginBottom: 24 }}>
        <h2>Invitations</h2>
        <form onSubmit={(e) => void handleIssueInvite(e)} style={{ display: 'flex', gap: 8, marginBottom: 12 }}>
          <input type="email" value={inviteEmail} onChange={(e) => setInviteEmail(e.target.value)} placeholder="Staff email" required />
          <select value={inviteRoleId} onChange={(e) => setInviteRoleId(e.target.value)}>
            {roles.map((r) => <option key={r.id} value={r.id}>{r.name}</option>)}
          </select>
          <button type="submit" disabled={loading}>Issue Invitation</button>
        </form>
        {invitations.length === 0 ? <p>No invitations loaded.</p> : (
          <ul>{invitations.map((i) => <li key={i.id}>{i.email} — {i.revoked ? 'Revoked' : 'Pending'}</li>)}</ul>
        )}
      </section>

      <section>
        <h2>Team Members</h2>
        {team.length === 0 ? <p>No team members loaded.</p> : (
          <ul>
            {team.map((m) => (
              <li key={m.user_id}>
                {m.name} ({m.email}) — {m.status}{' '}
                <button
                  type="button"
                  onClick={() => void handleToggleStatus(m.user_id, m.status === 'active' ? 'inactive' : 'active')}
                >
                  {m.status === 'active' ? 'Deactivate' : 'Activate'}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </main>
  );
}
