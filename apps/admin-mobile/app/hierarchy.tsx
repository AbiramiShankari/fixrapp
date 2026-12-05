import React, { useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

export default function HierarchySetupScreen() {
  const [token, setToken] = useState('');
  const [unitCode, setUnitCode] = useState('');
  const [unitName, setUnitName] = useState('');
  const [countryCode, setCountryCode] = useState('IN');
  const [currency, setCurrency] = useState('INR');
  const [branchCode, setBranchCode] = useState('');
  const [branchName, setBranchName] = useState('');
  const [selectedUnitId, setSelectedUnitId] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const handleCreateUnit = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/hierarchy/operating-units`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
        },
        body: JSON.stringify({
          code: unitCode,
          name: unitName,
          country_code: countryCode,
          base_currency: currency,
          timezone: countryCode === 'US' ? 'America/New_York' : 'Asia/Kolkata',
          locale: countryCode === 'US' ? 'en-US' : 'en-IN',
          tax_policy_key: null,
          tax_pricing_mode: 'inclusive',
          address_policy_key: `${countryCode.toLowerCase()}_default`,
          phone_region: countryCode,
        }),
      });
      if (!res.ok) throw new Error(`Operating unit creation failed (${res.status})`);
      const created = await res.json();
      setSelectedUnitId(created.id);
      setStatusMessage(`Created operating unit ${created.code} (${created.country_code}/${created.base_currency})`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Operating unit creation failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCreateBranch = async () => {
    if (!selectedUnitId) {
      setError('Create or select an operating unit first');
      return;
    }
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/hierarchy/operating-units/${selectedUnitId}/branches`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          ...(token.trim() ? { Authorization: `Bearer ${token.trim()}` } : {}),
        },
        body: JSON.stringify({
          code: branchCode,
          name: branchName,
          address: null,
          phone: null,
          email: null,
        }),
      });
      if (!res.ok) throw new Error(`Branch creation failed (${res.status})`);
      const created = await res.json();
      setStatusMessage(`Created branch ${created.code} — ${created.name}`);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Branch creation failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Hierarchy &amp; Access Setup</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}

      <TextInput
        style={styles.input}
        placeholder="Bearer Token"
        secureTextEntry
        value={token}
        onChangeText={setToken}
      />

      <View style={styles.section}>
        <Text style={styles.heading}>Operating Unit</Text>
        <TextInput
          style={styles.input}
          placeholder="Unit Code (F-A14.UNIT.CODE)"
          value={unitCode}
          onChangeText={setUnitCode}
        />
        <TextInput
          style={styles.input}
          placeholder="Unit Name (F-A14.UNIT.NAME)"
          value={unitName}
          onChangeText={setUnitName}
        />
        <TextInput
          style={styles.input}
          placeholder="Country (IN / US)"
          value={countryCode}
          onChangeText={setCountryCode}
        />
        <TextInput
          style={styles.input}
          placeholder="Currency (INR / USD)"
          value={currency}
          onChangeText={setCurrency}
        />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreateUnit()} disabled={loading}>
          <Text style={styles.buttonText}>{loading ? 'Saving...' : 'Save Operating Unit'}</Text>
        </TouchableOpacity>
      </View>

      <View style={styles.section}>
        <Text style={styles.heading}>Branch</Text>
        <TextInput
          style={styles.input}
          placeholder="Branch Code (F-A14.BRANCH.CODE)"
          value={branchCode}
          onChangeText={setBranchCode}
        />
        <TextInput
          style={styles.input}
          placeholder="Branch Name (F-A14.BRANCH.NAME)"
          value={branchName}
          onChangeText={setBranchName}
        />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreateBranch()} disabled={loading}>
          <Text style={styles.buttonText}>{loading ? 'Saving...' : 'Save Branch'}</Text>
        </TouchableOpacity>
      </View>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 16 },
  title: { fontSize: 22, fontWeight: '700' },
  heading: { fontSize: 18, fontWeight: '600', marginBottom: 8 },
  section: { gap: 10 },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
