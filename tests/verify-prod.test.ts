/**
 * Module: Production Purity Gate Unit Tests
 * File Path: tests/verify-prod.test.ts
 */

import test from 'node:test';
import assert from 'node:assert/strict';
import { inspectMachOBuffer, inspectPe32PlusBuffer } from '../scripts/qa/verify-prod.mjs';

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

function buildSyntheticMachOSlice(segname, embeddedCString = '') {
  const slice = Buffer.alloc(160, 0);
  slice.writeUInt32LE(0xfeedfacf, 0); // MH_MAGIC_64
  slice.writeUInt32LE(1, 16); // ncmds = 1
  slice.writeUInt32LE(72, 20); // sizeofcmds = 72
  slice.writeUInt32LE(0x19, 32); // LC_SEGMENT_64
  slice.writeUInt32LE(72, 36); // cmdsize
  slice.write(segname, 40, 'ascii');
  if (embeddedCString) {
    slice.write(embeddedCString, 112, 'ascii');
  }
  return slice;
}

test('inspectMachOBuffer accepts stripped Universal/Mach-O headers and rejects __DWARF segments', () => {
  // Clean slice containing "__DWARF" only as a runtime string constant (as in std::backtrace) must pass
  const cleanSlice = buildSyntheticMachOSlice('__TEXT', '__DWARF');
  const fatHeader = Buffer.alloc(32, 0);
  fatHeader.writeUInt32BE(0xcafebabe, 0);
  fatHeader.writeUInt32BE(1, 4); // nfat_arch = 1
  fatHeader.writeUInt32BE(32, 8 + 8); // offset = 32
  fatHeader.writeUInt32BE(cleanSlice.length, 8 + 12); // size
  const cleanUniversal = Buffer.concat([fatHeader, cleanSlice]);
  assert.equal(inspectMachOBuffer(cleanUniversal, 'clean-m').ok, true);

  // Real LC_SEGMENT_64 __DWARF debug segment must fail
  const leakySlice = buildSyntheticMachOSlice('__DWARF');
  const leakyUniversal = Buffer.concat([fatHeader, leakySlice]);
  const leaky = inspectMachOBuffer(leakyUniversal, 'leaky-m');
  assert.equal(leaky.ok, false);
  assert.ok(leaky.errors.some((e) => e.includes('__DWARF')));
});
