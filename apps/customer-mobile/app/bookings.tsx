import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8090';

interface JobDto {
  id: string;
  status: string;
  currency: string;
  total_amount: string;
}

export default function CustomerBookingsScreen() {
  const [token, setToken] = useState('');
  const [operatingUnitId, setOperatingUnitId] = useState('');
  const [customerId, setCustomerId] = useState('');
  const [addressId, setAddressId] = useState('');
  const [serviceId, setServiceId] = useState('');
  const [jobs, setJobs] = useState<JobDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): Record<string, string> => ({
    'Content-Type': 'application/json',
    ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
  }), [token]);

  const loadBookings = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/jobs`, { headers: authHeaders() });
      if (!res.ok) throw new Error(`Failed to load bookings (${res.status})`);
      setJobs(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load bookings');
    } finally {
      setLoading(false);
    }
  }, [authHeaders]);

  const handleBook = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/bookings`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          operating_unit_id: operatingUnitId,
          customer_id: customerId,
          customer_address_id: addressId,
          service_id: serviceId,
          scheduled_start_utc: '2026-12-06 10:00:00',
          scheduled_end_utc: '2026-12-06 11:00:00',
        }),
      });
      if (!res.ok) throw new Error(`Booking failed (${res.status})`);
      const data = await res.json();
      setStatusMessage(`Booking created: ${data.id} (${data.status})`);
      await loadBookings();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Booking failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCancel = async (jobId: string) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/jobs/${jobId}/cancel`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({ reason: 'Customer requested cancellation' }),
      });
      if (!res.ok) throw new Error(`Cancel failed (${res.status})`);
      setStatusMessage(`Cancelled ${jobId}`);
      await loadBookings();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Cancel failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Book Service</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}
      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TextInput style={styles.input} placeholder="Operating Unit ID" value={operatingUnitId} onChangeText={setOperatingUnitId} />
      <TextInput style={styles.input} placeholder="Customer ID" value={customerId} onChangeText={setCustomerId} />
      <TextInput style={styles.input} placeholder="Address ID" value={addressId} onChangeText={setAddressId} />
      <TextInput style={styles.input} placeholder="Service ID" value={serviceId} onChangeText={setServiceId} />
      <TouchableOpacity style={styles.button} onPress={() => void handleBook()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Booking...' : 'Request Booking'}</Text>
      </TouchableOpacity>
      <TouchableOpacity style={styles.button} onPress={() => void loadBookings()} disabled={loading}>
        <Text style={styles.buttonText}>Refresh Booking History</Text>
      </TouchableOpacity>
      {jobs.map((j) => (
        <View key={j.id} style={styles.card}>
          <Text>{j.id} — {j.status} ({j.currency} {j.total_amount})</Text>
          <TouchableOpacity onPress={() => void handleCancel(j.id)}>
            <Text style={styles.deleteLink}>Cancel Booking</Text>
          </TouchableOpacity>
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
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6, gap: 6 },
  deleteLink: { color: '#dc2626', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
