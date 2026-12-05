import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8090';

interface QuoteDto {
  id: string;
  quote_number: string;
  status: string;
  currency: string;
  total_amount: string;
}

interface InvoiceDto {
  id: string;
  invoice_number: string | null;
  status: string;
  currency: string;
  total_amount: string;
}

export default function AdminBillingScreen() {
  const [token, setToken] = useState('');
  const [quotes, setQuotes] = useState<QuoteDto[]>([]);
  const [invoices, setInvoices] = useState<InvoiceDto[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const authHeaders = useCallback((): Record<string, string> => ({
    'Content-Type': 'application/json',
    ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
  }), [token]);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [qRes, iRes] = await Promise.all([
        fetch(`${API_BASE}/api/v1/quotes`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/invoices`, { headers: authHeaders() }),
      ]);
      if (!qRes.ok || !iRes.ok) throw new Error('Failed to load quotes/invoices');
      setQuotes(await qRes.json());
      setInvoices(await iRes.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load billing');
    } finally {
      setLoading(false);
    }
  }, [authHeaders]);

  const issueInvoice = async (id: string) => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/invoices/${id}/issue`, {
        method: 'POST',
        headers: authHeaders(),
      });
      if (!res.ok) throw new Error(`Issue failed (${res.status})`);
      const issued: InvoiceDto = await res.json();
      setStatusMessage(`Issued ${issued.invoice_number ?? id}`);
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Issue failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Quotes &amp; Invoices</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}
      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TouchableOpacity style={styles.button} onPress={() => void loadAll()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Refresh'}</Text>
      </TouchableOpacity>
      <Text style={styles.heading}>Quotes ({quotes.length})</Text>
      {quotes.map((q) => (
        <View key={q.id} style={styles.card}>
          <Text>{q.quote_number} — {q.status} ({q.currency} {q.total_amount})</Text>
        </View>
      ))}
      <Text style={styles.heading}>Invoices ({invoices.length})</Text>
      {invoices.map((i) => (
        <View key={i.id} style={styles.card}>
          <Text>{i.invoice_number ?? 'DRAFT'} — {i.status} ({i.currency} {i.total_amount})</Text>
          {i.status === 'draft' ? (
            <TouchableOpacity onPress={() => void issueInvoice(i.id)}>
              <Text style={styles.link}>Issue</Text>
            </TouchableOpacity>
          ) : null}
        </View>
      ))}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 12 },
  title: { fontSize: 22, fontWeight: '700' },
  heading: { fontSize: 18, fontWeight: '600' },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6, gap: 6 },
  link: { color: '#2563eb', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
