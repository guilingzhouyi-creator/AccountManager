/**
 * Module: CycloneDX SBOM & Common Release Helpers Unit Tests
 * File Path: tests/sbom.test.ts
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { buildCycloneDxBom, collectNpmRuntimeComponents } from '../scripts/build/generate-sbom.mjs';
import { formatSize, getAppVersion } from '../scripts/lib/common.mjs';

test('formatSize formats bytes, KB, and MB cleanly', () => {
  assert.equal(formatSize(0), '0 B');
  assert.equal(formatSize(1024), '1 KB');
  assert.equal(formatSize(1536), '1.5 KB');
  assert.equal(formatSize(1024 * 1024), '1 MB');
});

test('collectNpmRuntimeComponents returns only production runtime packages', () => {
  const npmComponents = collectNpmRuntimeComponents();
  assert.ok(npmComponents.length > 0);
  const names = new Set(npmComponents.map((comp) => comp.name));
  assert.ok(names.has('vue'));
  assert.equal(names.has('typescript'), false);
  assert.equal(names.has('vite'), false);
});

test('buildCycloneDxBom generates valid CycloneDX 1.5 metadata and Rust + npm components', () => {
  const version = getAppVersion();
  const bom = buildCycloneDxBom({ platform: 'windows', version });
  assert.equal(bom.bomFormat, 'CycloneDX');
  assert.equal(bom.specVersion, '1.5');
  assert.equal(bom.metadata.component.name, 'Account-Manager (windows)');
  assert.equal(bom.metadata.component.version, version);
  assert.ok(bom.components.some((comp) => comp.purl.startsWith('pkg:cargo/aes-gcm@')));
  assert.ok(bom.components.some((comp) => comp.purl.startsWith('pkg:cargo/argon2@')));
  assert.ok(bom.components.some((comp) => comp.purl.startsWith('pkg:npm/vue@')));
});
