import React, { useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

interface CustomerSummary {
  name: string;
  phone: string | null;
  address: string;
}

export default function TechnicianJobCustomerScreen() {
  const [token, setToken] = useState('');
  const [jobId, setJobId] = useState('');
  const [summary, setSummary] = useState<CustomerSummary | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadSummary = async () => {
    setLoading(true);
    setError(null);
    setSummary(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/jobs/${encodeURIComponent(jobId)}/customer-summary`, {
        headers: token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {},
      });
      if (!res.ok) throw new Error(`Customer summary unavailable (${res.status})`);
      setSummary(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load customer summary');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Assigned Job Customer</Text>
      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TextInput style={styles.input} placeholder="Assigned Job ID" value={jobId} onChangeText={setJobId} />
      <TouchableOpacity style={styles.button} onPress={() => void loadSummary()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Load Customer Summary'}</Text>
      </TouchableOpacity>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {summary ? (
        <View style={styles.card}>
          <Text style={styles.name}>{summary.name}</Text>
          <Text>{summary.phone ?? 'No phone'}</Text>
          <Text>{summary.address}</Text>
        </View>
      ) : null}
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
  name: { fontWeight: '600' },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
