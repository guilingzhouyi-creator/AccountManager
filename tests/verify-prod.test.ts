/**
 * Module: Production Purity Gate Unit Tests
 * File Path: tests/verify-prod.test.ts
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { inspectPe32PlusBuffer } from '../scripts/qa/verify-prod.mjs';

test('inspectPe32PlusBuffer accepts clean zero-symbol PE32+ header and rejects COFF/PDB leaks', () => {
  const buf = Buffer.alloc(512, 0);
  buf.write('MZ', 0, 'ascii');
  buf.writeInt32LE(0x80, 0x3c);
  buf.write('PE\0\0', 0x80, 'ascii');
  buf.writeUInt16LE(0x020b, 0x80 + 24); // PE32+

  const clean = inspectPe32PlusBuffer(buf, 'clean.exe');
  assert.equal(clean.ok, true);
  assert.equal(clean.errors.length, 0);

  // Inject COFF symbols -> must fail
  buf.writeUInt32LE(1234, 0x80 + 12);
  buf.writeUInt32LE(5, 0x80 + 16);
  const leaky = inspectPe32PlusBuffer(buf, 'leaky.exe');
  assert.equal(leaky.ok, false);
  assert.ok(leaky.errors.some((e) => e.includes('COFF symbol table')));
});
