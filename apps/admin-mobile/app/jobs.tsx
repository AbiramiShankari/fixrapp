import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8090';

interface JobDto {
  id: string;
  status: string;
  currency: string;
  total_amount: string;
}

export default function AdminJobsScreen() {
  const [token, setToken] = useState('');
  const [techId, setTechId] = useState('');
  const [jobs, setJobs] = useState<JobDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): Record<string, string> => ({
    'Content-Type': 'application/json',
    ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
  }), [token]);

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

  const runAction = async (path: string, method: string, body?: object) => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}${path}`, {
        method,
        headers: authHeaders(),
        ...(body ? { body: JSON.stringify(body) } : {}),
      });
      if (!res.ok) throw new Error(`Action failed (${res.status})`);
      setStatusMessage('Action completed');
      await loadJobs();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Action failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Jobs &amp; Dispatch</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}
      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TextInput style={styles.input} placeholder="Technician User ID" value={techId} onChangeText={setTechId} />
      <TouchableOpacity style={styles.button} onPress={() => void loadJobs()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Refresh Jobs'}</Text>
      </TouchableOpacity>
      {jobs.map((j) => (
        <View key={j.id} style={styles.card}>
          <Text>{j.id} — {j.status} ({j.currency} {j.total_amount})</Text>
          <View style={styles.row}>
            <TouchableOpacity onPress={() => void runAction(`/api/v1/jobs/${j.id}/confirm`, 'POST')}>
              <Text style={styles.link}>Confirm</Text>
            </TouchableOpacity>
            <TouchableOpacity onPress={() => void runAction(`/api/v1/jobs/${j.id}/assign`, 'POST', { technician_user_id: techId })}>
              <Text style={styles.link}>Assign</Text>
            </TouchableOpacity>
            <TouchableOpacity onPress={() => void runAction(`/api/v1/jobs/${j.id}/cancel`, 'POST', {})}>
              <Text style={styles.deleteLink}>Cancel</Text>
            </TouchableOpacity>
          </View>
        </View>
      ))}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 12 },
  title: { fontSize: 22, fontWeight: '700' },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6, gap: 8 },
  row: { flexDirection: 'row', gap: 16 },
  link: { color: '#2563eb', fontWeight: '600' },
  deleteLink: { color: '#dc2626', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
