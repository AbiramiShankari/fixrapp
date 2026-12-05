import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const root = process.cwd();
const read = (path) => readFileSync(resolve(root, path), 'utf8');
const registry = read('documentation/CANONICAL-FIELD-REGISTRY.md');
const traceability = read('documentation/SOURCE-MODULE-TRACEABILITY.md');
const parity = read('documentation/APP-FIELD-PARITY-MATRIX.md');
const adminWebHierarchy = JSON.parse(read('apps/admin-web/contracts/hierarchy-fields.json'));
const adminMobileHierarchy = JSON.parse(read('apps/admin-mobile/contracts/hierarchy-fields.json'));

const ids = [...registry.matchAll(/`?(F-[A-Z0-9_.-]+)\s*=/g)].map((match) => match[1]);
const duplicates = [...new Set(ids.filter((id, index) => ids.indexOf(id) !== index))];
if (duplicates.length > 0) {
  throw new Error(`Duplicate canonical field IDs: ${duplicates.join(', ')}`);
}
if (ids.length < 300) {
  throw new Error(`Field inventory unexpectedly small: ${ids.length}`);
}

const modules = [
  ...Array.from({ length: 14 }, (_, index) => `A${index + 1}`),
  ...Array.from({ length: 11 }, (_, index) => `S${index + 1}`),
  ...Array.from({ length: 10 }, (_, index) => `P${index + 1}`),
];
const missingModules = modules.filter(
  (module) => !new RegExp(`(^|[^A-Z0-9])${module}([^A-Z0-9]|$)`, 'm').test(traceability),
);
if (missingModules.length > 0) {
  throw new Error(`Missing source modules: ${missingModules.join(', ')}`);
}

for (const requiredStatement of [
  'Admin Web versus Admin Mobile',
  'Staff source versus Technician Mobile',
  'Customer source versus Customer Mobile',
  'hierarchy UI implementation not started',
]) {
  if (!parity.toLowerCase().includes(requiredStatement.toLowerCase())) {
    throw new Error(`Parity contract missing: ${requiredStatement}`);
  }
}

const hierarchyIds = ids.filter((id) =>
  id.startsWith('F-A14.CONTEXT.') ||
  id.startsWith('F-A14.UNIT.') ||
  id.startsWith('F-A14.BRANCH.') ||
  id.startsWith('F-A1.MEMBERSHIP.'),
);
if (hierarchyIds.length !== 26) {
  throw new Error(`Expected 26 approved hierarchy fields, found ${hierarchyIds.length}`);
}
for (const [name, manifest] of [
  ['Admin Web', adminWebHierarchy],
  ['Admin Mobile', adminMobileHierarchy],
]) {
  if (manifest.canonicalSource !== 'documentation/CANONICAL-FIELD-REGISTRY.md') {
    throw new Error(`${name} hierarchy manifest has a non-canonical source`);
  }
  if (JSON.stringify(manifest.fieldIds) !== JSON.stringify(hierarchyIds)) {
    throw new Error(`${name} hierarchy field coverage differs from the canonical registry`);
  }
}
if (JSON.stringify(adminWebHierarchy) !== JSON.stringify(adminMobileHierarchy)) {
  throw new Error('Admin Web/Admin Mobile hierarchy fields or actions are inconsistent');
}

console.log(`Phase 2 documentation contracts valid: ${modules.length} modules, ${ids.length} unique fields; Admin hierarchy parity passed for ${hierarchyIds.length} fields.`);
