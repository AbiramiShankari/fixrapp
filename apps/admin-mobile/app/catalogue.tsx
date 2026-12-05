import React, { useCallback, useState } from 'react';
import { ScrollView, StyleSheet, Text, TextInput, TouchableOpacity, View } from 'react-native';

const API_BASE = 'http://127.0.0.1:8080';

interface CategoryDto {
  id: string;
  name: string;
  status: string;
}

interface ServiceDto {
  id: string;
  code: string;
  name: string;
  base_price: string;
  currency: string;
  status: string;
  published: boolean;
}

interface AreaDto {
  id: string;
  postal_code_prefix: string;
  locality: string;
  status: string;
}

export default function CatalogueManagementScreen() {
  const [token, setToken] = useState('');
  const [operatingUnitId, setOperatingUnitId] = useState('');
  const [categories, setCategories] = useState<CategoryDto[]>([]);
  const [services, setServices] = useState<ServiceDto[]>([]);
  const [areas, setAreas] = useState<AreaDto[]>([]);
  const [catName, setCatName] = useState('');
  const [svcCode, setSvcCode] = useState('');
  const [svcName, setSvcName] = useState('');
  const [svcPrice, setSvcPrice] = useState('');
  const [svcCurrency, setSvcCurrency] = useState('INR');
  const [svcCategoryId, setSvcCategoryId] = useState('');
  const [areaPrefix, setAreaPrefix] = useState('');
  const [areaLocality, setAreaLocality] = useState('');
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
      const [cRes, sRes, aRes] = await Promise.all([
        fetch(`${API_BASE}/api/v1/catalogue/categories`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/catalogue/services`, { headers: authHeaders() }),
        fetch(`${API_BASE}/api/v1/catalogue/areas`, { headers: authHeaders() }),
      ]);
      if (!cRes.ok || !sRes.ok || !aRes.ok) throw new Error('Failed to load catalogue');
      const cData: CategoryDto[] = await cRes.json();
      setCategories(cData);
      if (cData.length > 0 && !svcCategoryId) setSvcCategoryId(cData[0].id);
      setServices(await sRes.json());
      setAreas(await aRes.json());
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Unable to load catalogue');
    } finally {
      setLoading(false);
    }
  }, [authHeaders, svcCategoryId]);

  const handleCreateCategory = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/catalogue/categories`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({ operating_unit_id: operatingUnitId, name: catName }),
      });
      if (!res.ok) throw new Error(`Create category failed (${res.status})`);
      setStatusMessage(`Created category ${catName}`);
      setCatName('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create category failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCreateService = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/catalogue/services`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          operating_unit_id: operatingUnitId,
          category_id: svcCategoryId,
          code: svcCode,
          name: svcName,
          base_price: svcPrice,
          currency: svcCurrency,
          tax_pricing_mode: 'inclusive',
          status: 'active',
          published: true,
        }),
      });
      if (!res.ok) throw new Error(`Create service failed (${res.status})`);
      setStatusMessage(`Created service ${svcCode}`);
      setSvcCode('');
      setSvcName('');
      setSvcPrice('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create service failed');
    } finally {
      setLoading(false);
    }
  };

  const handleCreateArea = async () => {
    setLoading(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await fetch(`${API_BASE}/api/v1/catalogue/areas`, {
        method: 'POST',
        headers: authHeaders(),
        body: JSON.stringify({
          operating_unit_id: operatingUnitId,
          postal_code_prefix: areaPrefix,
          locality: areaLocality,
        }),
      });
      if (!res.ok) throw new Error(`Create area failed (${res.status})`);
      setStatusMessage(`Created service area ${areaPrefix} — ${areaLocality}`);
      setAreaPrefix('');
      setAreaLocality('');
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Create area failed');
    } finally {
      setLoading(false);
    }
  };

  return (
    <ScrollView contentContainerStyle={styles.container}>
      <Text style={styles.title}>Service Catalogue &amp; Areas</Text>
      {error ? <Text style={styles.error}>{error}</Text> : null}
      {statusMessage ? <Text style={styles.status}>{statusMessage}</Text> : null}

      <TextInput style={styles.input} placeholder="Bearer Token" secureTextEntry value={token} onChangeText={setToken} />
      <TextInput style={styles.input} placeholder="Operating Unit ID" value={operatingUnitId} onChangeText={setOperatingUnitId} />
      <TouchableOpacity style={styles.button} onPress={() => void loadAll()} disabled={loading}>
        <Text style={styles.buttonText}>{loading ? 'Loading...' : 'Refresh Catalogue'}</Text>
      </TouchableOpacity>

      <View style={styles.section}>
        <Text style={styles.heading}>Categories ({categories.length})</Text>
        <TextInput style={styles.input} placeholder="Category name" value={catName} onChangeText={setCatName} />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreateCategory()} disabled={loading}>
          <Text style={styles.buttonText}>Add Category</Text>
        </TouchableOpacity>
        {categories.map((c) => <Text key={c.id}>• {c.name} ({c.status})</Text>)}
      </View>

      <View style={styles.section}>
        <Text style={styles.heading}>Services ({services.length})</Text>
        <TextInput style={styles.input} placeholder="Service code" value={svcCode} onChangeText={setSvcCode} />
        <TextInput style={styles.input} placeholder="Service name" value={svcName} onChangeText={setSvcName} />
        <TextInput style={styles.input} placeholder="Base price (e.g. 499.00)" value={svcPrice} onChangeText={setSvcPrice} />
        <TextInput style={styles.input} placeholder="Currency (INR / USD)" value={svcCurrency} onChangeText={setSvcCurrency} />
        <TextInput style={styles.input} placeholder="Category ID" value={svcCategoryId} onChangeText={setSvcCategoryId} />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreateService()} disabled={loading}>
          <Text style={styles.buttonText}>Add Service</Text>
        </TouchableOpacity>
        {services.map((s) => <Text key={s.id}>• {s.code} — {s.name} ({s.currency} {s.base_price})</Text>)}
      </View>

      <View style={styles.section}>
        <Text style={styles.heading}>Service Areas ({areas.length})</Text>
        <TextInput style={styles.input} placeholder="Postal prefix" value={areaPrefix} onChangeText={setAreaPrefix} />
        <TextInput style={styles.input} placeholder="Locality" value={areaLocality} onChangeText={setAreaLocality} />
        <TouchableOpacity style={styles.button} onPress={() => void handleCreateArea()} disabled={loading}>
          <Text style={styles.buttonText}>Add Area</Text>
        </TouchableOpacity>
        {areas.map((a) => <Text key={a.id}>• {a.postal_code_prefix} — {a.locality}</Text>)}
      </View>
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  container: { padding: 20, gap: 16 },
  title: { fontSize: 22, fontWeight: '700' },
  heading: { fontSize: 18, fontWeight: '600' },
  section: { gap: 10 },
  input: { borderWidth: 1, borderColor: '#ccc', borderRadius: 6, padding: 10 },
  button: { backgroundColor: '#111', padding: 12, borderRadius: 6, alignItems: 'center' },
  buttonText: { color: '#fff', fontWeight: '600' },
  status: { padding: 10, backgroundColor: '#dcfce7', borderRadius: 6 },
  error: { padding: 10, backgroundColor: '#fee2e2', color: '#b91c1c', borderRadius: 6 },
});
