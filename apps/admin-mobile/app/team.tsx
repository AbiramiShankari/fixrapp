import React, { useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

export default function TeamManagementScreen() {
  const [token, setToken] = useState('');
  const [roleName, setRoleName] = useState('');
  const [inviteEmail, setInviteEmail] = useState('');
  const [inviteRoleId, setInviteRoleId] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const handleCreateRole = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/roles`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
        },
        body: JSON.stringify({ name: roleName }),
      });
      if (!res.ok) throw new Error(`Create role failed (${res.status})`);
      setStatusMessage(`Created role ${roleName}`);
      setRoleName('');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create role failed');
    } finally {
      setLoading(false);
    }
  };

  const handleIssueInvite = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/invitations`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
        },
        body: JSON.stringify({ email: inviteEmail, role_id: inviteRoleId }),
      });
      if (!res.ok) throw new Error(`Invitation failed (${res.status})`);
      const data = await res.json();
      setStatusMessage(`Invitation created (${data.delivery_status})`);
      setInviteEmail('');
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Invitation failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Roles, Invitations &amp; Team</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}

      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />

      <View style={styles.section}>
        <Text style={styles.heading}>Create Role</Text>
        <TextInput style={styles.input} placeholder="Role name" value={roleName} onChangeText={setRoleName} />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreateRole()} disabled={loading}>
          <Text style={styles.buttonText}>{loading ? 'Saving...' : 'Create Role'}</Text>
        </TouchableOpacity>
      </View>

      <View style={styles.section}>
        <Text style={styles.heading}>Issue Invitation</Text>
        <TextInput style={styles.input} placeholder="Staff email" value={inviteEmail} onChangeText={setInviteEmail} />
        <TextInput style={styles.input} placeholder="Role ID" value={inviteRoleId} onChangeText={setInviteRoleId} />
        <TouchableOpacity style={styles.button} onPress={() => void handleIssueInvite()} disabled={loading}>
          <Text style={styles.buttonText}>{loading ? 'Sending...' : 'Issue Invitation'}</Text>
        </TouchableOpacity>
      </View>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 16 },
  title: { fontSize: 22, fontWeight: '700' },
  heading: { fontSize: 18, fontWeight: '600' },
  section: { gap: 10 },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
