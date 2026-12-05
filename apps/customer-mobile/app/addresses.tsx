import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

interface AddressDto {
  id: string;
  label: string;
  address_line1: string;
  locality: string;
  administrative_area: string;
  postal_code: string;
  country_code: string;
  is_default: boolean;
}

export default function SavedAddressesScreen() {
  const [token, setToken] = useState('');
  const [addresses, setAddresses] = useState<AddressDto[]>([]);
  const [label, setLabel] = useState('');
  const [line1, setLine1] = useState('');
  const [locality, setLocality] = useState('');
  const [postalCode, setPostalCode] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): Record<string, string> => ({
    'Content-Type': 'application/json',
    ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
  }), [token]);

  const loadAddresses = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/me/addresses`, { headers: authHeaders() });
      if (!res.ok) throw new Error(`Failed to load addresses (${res.status})`);
      setAddresses(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load addresses');
    } finally {
      setLoading(false);
    }
  }, [authHeaders]);

  const handleAdd = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/me/addresses`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          label,
          address_line1: line1,
          locality,
          administrative_area: 'NA',
          postal_code: postalCode,
          country_code: 'IN',
          is_default: addresses.length === 0,
        }),
      });
      if (!res.ok) throw new Error(`Add address failed (${res.status})`);
      setStatusMessage(`Added address ${label}`);
      setLabel('');
      setLine1('');
      setLocality('');
      setPostalCode('');
      await loadAddresses();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Add address failed');
    } finally {
      setLoading(false);
    }
  };

  const handleSetDefault = async (addrId: string) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/me/addresses/${addrId}/default`, {
        method: 'PATCH',
        headers: authHeaders(),
      });
      if (!res.ok) throw new Error(`Set default failed (${res.status})`);
      setStatusMessage('Default address updated');
      await loadAddresses();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Set default failed');
    } finally {
      setLoading(false);
    }
  };

  const handleDelete = async (addrId: string) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/me/addresses/${addrId}`, {
        method: 'DELETE',
        headers: authHeaders(),
      });
      if (!res.ok) throw new Error(`Delete failed (${res.status})`);
      setStatusMessage('Address removed');
      await loadAddresses();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Delete failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Saved Addresses</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}

      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TouchableOpacity style={styles.button} onPress={() => void loadAddresses()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Load My Addresses'}</Text>
      </TouchableOpacity>

      <View style={styles.section}>
        <TextInput style={styles.input} placeholder="Label (Home / Work)" value={label} onChangeText={setLabel} />
        <TextInput style={styles.input} placeholder="Address line 1" value={line1} onChangeText={setLine1} />
        <TextInput style={styles.input} placeholder="Locality" value={locality} onChangeText={setLocality} />
        <TextInput style={styles.input} placeholder="Postal code" value={postalCode} onChangeText={setPostalCode} />
        <TouchableOpacity style={styles.button} onPress={() => void handleAdd()} disabled={loading}>
          <Text style={styles.buttonText}>Add Address</Text>
        </TouchableOpacity>
      </View>

      {addresses.map((a) => (
        <View key={a.id} style={styles.card}>
          <Text style={styles.label}>{a.label} {a.is_default ? '(Default)' : ''}</Text>
          <Text>{a.address_line1}, {a.locality} {a.postal_code}</Text>
          <View style={styles.row}>
            {!a.is_default ? (
              <TouchableOpacity onPress={() => void handleSetDefault(a.id)}>
                <Text style={styles.link}>Set Default</Text>
              </TouchableOpacity>
            ) : null}
            <TouchableOpacity onPress={() => void handleDelete(a.id)}>
              <Text style={styles.deleteLink}>Delete</Text>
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
  section: { gap: 8 },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6, gap: 6 },
  label: { fontWeight: '600' },
  row: { flexDirection: 'row', gap: 16 },
  link: { color: '#2563eb', fontWeight: '600' },
  deleteLink: { color: '#dc2626', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
