import React, { useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

interface DiscoveryService {
  id: string;
  name: string;
  base_price: string;
  currency: string;
}

export default function CustomerDiscoveryScreen() {
  const [operatingUnitId, setOperatingUnitId] = useState('');
  const [postalCode, setPostalCode] = useState('');
  const [services, setServices] = useState<DiscoveryService[]>([]);
  const [eligible, setEligible] = useState<boolean | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const checkDiscovery = async () => {
    setLoading(true);
    setError(null);
    try {
      const [sRes, aRes] = await Promise.all([
        fetch(`${API_BASE}/api/v1/discovery/services?operating_unit_id=${encodeURIComponent(operatingUnitId)}`),
        fetch(`${API_BASE}/api/v1/discovery/areas?operating_unit_id=${encodeURIComponent(operatingUnitId)}&postal_code=${encodeURIComponent(postalCode)}`),
      ]);
      if (!sRes.ok || !aRes.ok) throw new Error('Discovery lookup failed');
      setServices(await sRes.json());
      const areas = await aRes.json();
      setEligible(Array.isArray(areas) && areas.length > 0);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Discovery failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Browse Services</Text>
      <TextInput style={styles.input} placeholder="Operating Unit ID" value={operatingUnitId} onChangeText={setOperatingUnitId} />
      <TextInput style={styles.input} placeholder="Postal Code" value={postalCode} onChangeText={setPostalCode} />
      <TouchableOpacity style={styles.button} onPress={() => void checkDiscovery()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Checking...' : 'Check Availability'}</Text>
      </TouchableOpacity>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {eligible === false ? <Text style={styles.warn}>Service is not available in this postal code.</Text> : null}
      {services.map((s) => (
        <View key={s.id} style={styles.card}>
          <Text style={styles.name}>{s.name}</Text>
          <Text>{s.currency} {s.base_price}</Text>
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
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6 },
  name: { fontWeight: '600' },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
  warn: { padding: 10, backgroundColor: '#fef3c7', borderRadius: 6 },
});
