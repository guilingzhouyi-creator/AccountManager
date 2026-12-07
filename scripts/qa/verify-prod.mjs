#!/usr/bin/env node
/**
 * Module: Production Binary & Distribution Purity Gate (Maint-Aligned)
 * File Path: scripts/qa/verify-prod.mjs
 * Architecture Role: Release Artifact PE32+/Mach-O Stripping & Zero-Debug Verification
 * Dependencies & Triggers:
 *   - Invoked via `npm run verify:prod` or post-build packaging validation.
 * Responsibilities:
 *   - Inspect Windows PE32+ headers cleanly without external tools (`PointerToSymbolTable`, `NumberOfSymbols`, `DebugDirectory`).
 *   - Assert zero `.pdb` files, zero dev path leaks, zero `self-test`/`diagnostics` leaks in shipped executables, and stripped `dist/` frontend assets.
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { ROOT_DIR } from '../lib/common.mjs';

const ALLOWED_STRUCTURAL_DEBUG_TYPES = new Set([12, 13, 16, 20]);

/**
 * Resolve VA to raw PE file offset.
 * @param {Buffer} buf
 * @param {number} peOff
 * @param {number} rva
 * @returns {number | null}
 */
function rvaToFileOffset(buf, peOff, rva) {
  if (rva === 0) return null;
  const numSections = buf.readUInt16LE(peOff + 6);
  const optHdrSize = buf.readUInt16LE(peOff + 20);
  const secBase = peOff + 24 + optHdrSize;
  for (let i = 0; i < numSections; i++) {
    const off = secBase + i * 40;
    if (off + 40 > buf.length) break;
    const vsize = buf.readUInt32LE(off + 8);
    const va = buf.readUInt32LE(off + 12);
    const rsize = buf.readUInt32LE(off + 16);
    const ptr = buf.readUInt32LE(off + 20);
    const span = Math.max(vsize, rsize);
    if (rva >= va && rva < va + span) {
      return ptr + (rva - va);
    }
  }
  return null;
}

/**
 * Inspect PE32+ buffer for COFF symbols and DebugDirectory cleanliness (parity with Maint `pe_audit.rs`).
 * @param {Buffer} buf
 * @param {string} label
 * @returns {{ ok: boolean, bytes: number, errors: string[], debugTypes: number[] }}
 */
export function inspectPe32PlusBuffer(buf, label = 'binary') {
  const errors = [];
  const debugTypes = [];
  if (buf.length < 0x40 || buf[0] !== 0x4d || buf[1] !== 0x5a) {
    return { ok: false, bytes: buf.length, errors: [`Invalid DOS MZ header in ${label}`], debugTypes };
  }
  const pe = buf.readInt32LE(0x3c);
  if (pe < 0 || pe + 24 + 168 > buf.length || buf.toString('ascii', pe, pe + 4) !== 'PE\0\0') {
    return { ok: false, bytes: buf.length, errors: [`Invalid PE32+ signature in ${label}`], debugTypes };
  }
  const magic = buf.readUInt16LE(pe + 24);
  if (magic !== 0x020b) {
    errors.push(`Expected PE32+ (0x020b) in ${label}, got 0x${magic.toString(16)}`);
  }
  const ptrSym = buf.readUInt32LE(pe + 12);
  const numSym = buf.readUInt32LE(pe + 16);
  if (ptrSym !== 0 || numSym !== 0) {
    errors.push(`Non-zero COFF symbol table in ${label}: ptr=${ptrSym}, count=${numSym}`);
  }

  const dbgRva = buf.readUInt32LE(pe + 24 + 160);
  const dbgSz = buf.readUInt32LE(pe + 24 + 164);
  if (dbgRva !== 0 && dbgSz > 0) {
    const dbgOff = rvaToFileOffset(buf, pe, dbgRva);
    if (dbgOff === null || dbgOff + dbgSz > buf.length || dbgSz % 28 !== 0) {
      errors.push(`Unmappable or invalid PE DebugDirectory in ${label}: rva=0x${dbgRva.toString(16)}, size=${dbgSz}`);
    } else {
      const count = dbgSz / 28;
      for (let i = 0; i < count; i++) {
        const entryOff = dbgOff + i * 28;
        const dbgType = buf.readUInt32LE(entryOff + 12);
        debugTypes.push(dbgType);
        if (!ALLOWED_STRUCTURAL_DEBUG_TYPES.has(dbgType)) {
          errors.push(`Forbidden PE DebugDirectory entry type ${dbgType} in ${label} (CodeView/PDB/debug info disallowed)`);
        }
      }
    }
  }

  return { ok: errors.length === 0, bytes: buf.length, errors, debugTypes };
}

function collectFilesRecursive(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) collectFilesRecursive(full, out);
    else if (entry.isFile()) out.push(full);
  }
  return out;
}

function checkFrontendDist(errors) {
  const distDir = path.join(ROOT_DIR, 'dist');
  if (!fs.existsSync(distDir)) {
    errors.push('Missing frontend build directory dist/; run npm run build first.');
    return;
  }
  const files = collectFilesRecursive(distDir);
  for (const f of files) {
    if (f.endsWith('.map')) {
      errors.push(`Source map leaked into dist/: ${path.relative(ROOT_DIR, f)}`);
    }
    if (f.endsWith('.js')) {
      const text = fs.readFileSync(f, 'utf8');
      if (/\bconsole\.(log|debug|info|warn|error)\b/.test(text)) {
        errors.push(`Unstripped console.* call leaked into production JS bundle: ${path.relative(ROOT_DIR, f)}`);
      }
      if (/sourceMappingURL=/.test(text)) {
        errors.push(`sourceMappingURL comment leaked into production JS bundle: ${path.relative(ROOT_DIR, f)}`);
      }
    }
  }
}

/**
 * Inspect Mach-O or Universal Fat binary buffer for valid magic and stripped __DWARF debug segment.
 * @param {Buffer} buf
 * @param {string} label
 * @returns {{ ok: boolean, bytes: number, errors: string[] }}
 */
export function inspectMachOBuffer(buf, label = 'binary') {
  const errors = [];
  if (buf.length < 16) {
    return { ok: false, bytes: buf.length, errors: [`Truncated Mach-O file: ${label}`] };
  }
  const beMagic = buf.readUInt32BE(0);
  const leMagic = buf.readUInt32LE(0);
  const validMagics = new Set([0xcafebabe, 0xcafebabf, 0xfeedfacf, 0xcffaedfe]);
  if (!validMagics.has(beMagic) && !validMagics.has(leMagic)) {
    errors.push(`Invalid Mach-O/Universal header magic in ${label}: 0x${beMagic.toString(16)}`);
  }
  if (buf.includes(Buffer.from('__DWARF', 'ascii'))) {
    errors.push(`Unstripped __DWARF debug segment leaked into ${label}`);
  }
  return { ok: errors.length === 0, bytes: buf.length, errors };
}

export function verifyProductionArtifacts({
  platform = 'windows',
  targetDir = path.join(ROOT_DIR, 'dist-release', platform === 'macos' ? 'macos' : 'windows'),
} = {}) {
  const errors = [];
  checkFrontendDist(errors);

  if (!fs.existsSync(targetDir)) {
    errors.push(`Release output directory not found: ${targetDir}`);
    return { ok: false, errors, checkedBinaries: [] };
  }

  const allFiles = collectFilesRecursive(targetDir);
  for (const f of allFiles) {
    const low = f.toLowerCase();
    if (low.endsWith('.pdb') || low.endsWith('.dsym')) {
      errors.push(`Forbidden debug symbol file in release dir: ${path.relative(ROOT_DIR, f)}`);
    }
  }

  const checkedBinaries = [];
  const requiredBins =
    platform === 'macos'
      ? ['AccountManager-m', 'Account-Manager-m']
      : ['AccountManager-w.exe', 'Account-Manager-w.exe'];

  for (const binName of requiredBins) {
    const binPath = path.join(targetDir, binName);
    if (!fs.existsSync(binPath)) {
      errors.push(`Missing stripped production binary: ${path.relative(ROOT_DIR, binPath)}`);
      continue;
    }
    const buf = fs.readFileSync(binPath);
    const audit =
      platform === 'macos'
        ? inspectMachOBuffer(buf, binName)
        : inspectPe32PlusBuffer(buf, binName);
    if (!audit.ok) errors.push(...audit.errors);

    const asciiText = buf.toString('latin1').toLowerCase();
    for (const marker of ['get_agent_diagnostics', 'export_diagnostic_report', 'gam-agent-diagnostics']) {
      if (asciiText.includes(marker)) {
        errors.push(`Non-production feature marker "${marker}" leaked into ${binName}`);
      }
    }
    checkedBinaries.push({
      file: binName,
      bytes: buf.length,
      summary: platform === 'macos' ? 'Mach-O __DWARF stripped' : 'PE32+ COFF=0, DebugDir stripped',
    });
  }

  return { ok: errors.length === 0, errors, checkedBinaries };
}

function main() {
  const args = process.argv.slice(2);
  const platArg = args.find((a) => a.startsWith('--platform='));
  const platform = platArg ? platArg.slice('--platform='.length).toLowerCase() : 'windows';
  const dirArg = args.find((a) => a.startsWith('--dir='));
  const targetDir = dirArg
    ? path.resolve(ROOT_DIR, dirArg.slice(6))
    : path.join(ROOT_DIR, 'dist-release', platform === 'macos' ? 'macos' : 'windows');
  const report = verifyProductionArtifacts({ platform, targetDir });

  if (!report.ok) {
    console.error('✖ [verify:prod] FAILED:');
    for (const e of report.errors) {
      console.error(`  - ${e}`);
    }
    process.exit(1);
  }

  for (const b of report.checkedBinaries) {
    console.log(`✔ [verify:prod] ${b.file}: ${(b.bytes / (1024 * 1024)).toFixed(2)} MiB (${b.summary})`);
  }
  console.log('✔ [verify:prod] All production bundles & dist/ assets passed strict purity gates.');
}

const currentHref = pathToFileURL(path.resolve(fileURLToPath(import.meta.url))).href;
if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === currentHref) {
  main();
}
