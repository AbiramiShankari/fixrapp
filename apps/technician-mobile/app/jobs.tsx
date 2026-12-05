import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8090';

interface JobDto {
  id: string;
  status: string;
}

const NEXT_TRANSITION: Record<string, string | undefined> = {
  Assigned: 'On the way',
  'On the way': 'Arrived',
  Arrived: 'In progress',
  'In progress': 'Completed',
};

export default function TechnicianJobsScreen() {
  const [token, setToken] = useState('');
  const [jobs, setJobs] = useState<JobDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadJobs = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/technician/jobs`, {
        headers: token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {},
      });
      if (!res.ok) throw new Error(`Failed to load assigned jobs (${res.status})`);
      setJobs(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load assigned jobs');
    } finally {
      setLoading(false);
    }
  }, [token]);

  const transition = async (jobId: string, toStatus: string) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/technician/jobs/${jobId}/transition`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
        },
        body: JSON.stringify({ to_status: toStatus }),
      });
      if (!res.ok) throw new Error(`Transition failed (${res.status})`);
      await loadJobs();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Transition failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>My Assigned Jobs</Text>
      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TouchableOpacity style={styles.button} onPress={() => void loadJobs()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Refresh Assigned Jobs'}</Text>
      </TouchableOpacity>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {jobs.map((j) => {
        const next = NEXT_TRANSITION[j.status];
        return (
          <View key={j.id} style={styles.card}>
            <Text>{j.id} — {j.status}</Text>
            {next ? (
              <TouchableOpacity onPress={() => void transition(j.id, next)}>
                <Text style={styles.link}>Mark {next}</Text>
              </TouchableOpacity>
            ) : null}
          </View>
        );
      })}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 12 },
  title: { fontSize: 22, fontWeight: '700' },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6, gap: 6 },
  link: { color: '#2563eb', fontWeight: '600' },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
