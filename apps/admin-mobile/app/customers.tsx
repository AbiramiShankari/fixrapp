import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

interface CustomerDto {
  id: string;
  name: string;
  phone: string | null;
  status: string;
  total_jobs: number;
  total_spend: string;
}

export default function CustomersScreen() {
  const [token, setToken] = useState('');
  const [operatingUnitId, setOperatingUnitId] = useState('');
  const [customers, setCustomers] = useState<CustomerDto[]>([]);
  const [name, setName] = useState('');
  const [phone, setPhone] = useState('');
  const [email, setEmail] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): Record<string, string> => ({
    'Content-Type': 'application/json',
    ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
  }), [token]);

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

  const handleCreate = async () => {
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
          ? `Created customer ${data.customer.name} (Warning: possible duplicate)`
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
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Customers (CRM)</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}

      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TextInput style={styles.input} placeholder="Operating Unit ID" value={operatingUnitId} onChangeText={setOperatingUnitId} />
      <TouchableOpacity style={styles.button} onPress={() => void loadCustomers()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Refresh Customers'}</Text>
      </TouchableOpacity>

      <View style={styles.section}>
        <TextInput style={styles.input} placeholder="Customer name" value={name} onChangeText={setName} />
        <TextInput style={styles.input} placeholder="Phone" value={phone} onChangeText={setPhone} />
        <TextInput style={styles.input} placeholder="Email" value={email} onChangeText={setEmail} />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreate()} disabled={loading}>
          <Text style={styles.buttonText}>Add Customer</Text>
        </TouchableOpacity>
      </View>

      {customers.map((c) => (
        <Text key={c.id}>• {c.name} — {c.phone ?? 'No phone'} ({c.status})</Text>
      ))}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 12 },
  title: { fontSize: 22, fontWeight: '700' },
  section: { gap: 10 },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
