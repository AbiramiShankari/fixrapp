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

export default function CustomerQuotesScreen() {
  const [token, setToken] = useState('');
  const [quotes, setQuotes] = useState<QuoteDto[]>([]);
  const [questionText, setQuestionText] = useState('');
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadQuotes = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/quotes`, {
        headers: token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {},
      });
      if (!res.ok) throw new Error(`Failed to load quotes (${res.status})`);
      setQuotes(await res.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load quotes');
    } finally {
      setLoading(false);
    }
  }, [token]);

  const act = async (id: string, action: 'accept' | 'reject') => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/quotes/${id}/${action}`, {
        method: 'POST',
        headers: token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {},
      });
      if (!res.ok) throw new Error(`Quote ${action} failed (${res.status})`);
      await loadQuotes();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Action failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>My Quotes</Text>
      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TouchableOpacity style={styles.button} onPress={() => void loadQuotes()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Load My Quotes'}</Text>
      </TouchableOpacity>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {quotes.map((q) => (
        <View key={q.id} style={styles.card}>
          <Text>{q.quote_number} — {q.status} ({q.currency} {q.total_amount})</Text>
          <View style={styles.row}>
            <TouchableOpacity onPress={() => void act(q.id, 'accept')}>
              <Text style={styles.link}>Accept</Text>
            </TouchableOpacity>
            <TouchableOpacity onPress={() => void act(q.id, 'reject')}>
              <Text style={styles.deleteLink}>Reject</Text>
            </TouchableOpacity>
          </View>
          <TextInput
            style={styles.input}
            placeholder="Ask a question about this quote"
            value={questionText}
            onChangeText={setQuestionText}
          />
          <TouchableOpacity
            onPress={() =>
              void fetch(`${API_BASE}/api/v1/quotes/${q.id}/questions`, {
                method: 'POST',
                headers: {
                  'Content-Type': 'application/json',
                  ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
                },
                body: JSON.stringify({ question: questionText }),
              }).then((r) => {
                if (r.ok) {
                  setQuestionText('');
                  setStatusMessage('Question submitted');
                }
              })
            }
          >
            <Text style={styles.link}>Ask a Question</Text>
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
  card: { padding: 12, borderWidth: 1, borderColor: '#ddd', borderRadius: 6, gap: 8 },
  row: { flexDirection: 'row', gap: 16 },
  link: { color: '#2563eb', fontWeight: '600' },
  deleteLink: { color: '#dc2626', fontWeight: '600' },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
