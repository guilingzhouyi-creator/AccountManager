#!/usr/bin/env node
/**
 * Workspace Build Cache & Footprint Cleaner
 * Reclaims stale Rust incremental/target caches (for this project's Cargo build dir),
 * stray compiler probe files, and temporary test/Vite caches without disturbing other repos.
 */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');
const TAURI_DIR = path.join(ROOT_DIR, 'src-tauri');

function dirSizeBytes(target) {
  if (!fs.existsSync(target)) return 0;
  let total = 0;
  const stack = [target];
  while (stack.length > 0) {
    const cur = stack.pop();
    let entries;
    try {
      entries = fs.readdirSync(cur, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const ent of entries) {
      const full = path.join(cur, ent.name);
      try {
        if (ent.isDirectory()) {
          stack.push(full);
        } else if (ent.isFile()) {
          total += fs.statSync(full).size;
        }
      } catch (err) {
        if (process.env.GAM_VERBOSE_CLEAN) {
          console.debug(`[clean:cache] Skipped locked entry ${full}: ${err instanceof Error ? err.message : String(err)}`);
        }
      }
    }
  }
  return total;
}

function fmtMb(bytes) {
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function resolveProjectTargetDirs() {
  const dirs = [];
  const localTarget = path.join(TAURI_DIR, 'target');
  if (fs.existsSync(localTarget)) dirs.push(localTarget);

  try {
    const raw = execFileSync(
      'cargo',
      ['metadata', '--no-deps', '--format-version=1', '--manifest-path', path.join(TAURI_DIR, 'Cargo.toml')],
      { encoding: 'utf-8', stdio: ['ignore', 'pipe', 'ignore'] },
    );
    const meta = JSON.parse(raw);
    const cargoTarget = meta.build_directory || meta.target_directory;
    if (cargoTarget && fs.existsSync(cargoTarget) && !dirs.includes(cargoTarget)) {
      dirs.push(cargoTarget);
    }
  } catch (err) {
    if (process.env.GAM_VERBOSE_CLEAN) {
      console.debug(`[clean:cache] cargo metadata fallback: ${err instanceof Error ? err.message : String(err)}`);
    }
  }
  return dirs;
}

function removeIncrementalDirs(baseDir) {
  let reclaimed = 0;
  for (const profile of ['debug', 'release']) {
    const incDir = path.join(baseDir, profile, 'incremental');
    if (fs.existsSync(incDir)) {
      const sz = dirSizeBytes(incDir);
      fs.rmSync(incDir, { recursive: true, force: true });
      reclaimed += sz;
      console.log(`[clean:cache] Removed ${incDir} (${fmtMb(sz)})`);
    }
  }
  return reclaimed;
}

function parseKeepReleases(argv) {
  const arg = argv.find((a) => a.startsWith('--keep-releases='));
  if (!arg) return 2;
  const n = Number.parseInt(arg.slice('--keep-releases='.length), 10);
  return Number.isFinite(n) && n >= 1 ? n : 2;
}

function pruneOldWindowsReleases(keepCount) {
  const winReleaseDir = path.join(ROOT_DIR, 'dist-release', 'windows');
  if (!fs.existsSync(winReleaseDir)) return 0;

  const entries = fs.readdirSync(winReleaseDir);
  const versionMap = new Map();
  const verRegex = /^(?:Account-Manager|Google-Account-Manager)-v(\d+)\.(\d+)\.(\d+)-windows-x64(?:-setup\.exe|\.zip)$/i;

  for (const name of entries) {
    const m = verRegex.exec(name);
    if (!m) continue;
    const key = `${m[1]}.${m[2]}.${m[3]}`;
    const score = Number(m[1]) * 1e6 + Number(m[2]) * 1e3 + Number(m[3]);
    if (!versionMap.has(key)) versionMap.set(key, { score, files: [] });
    versionMap.get(key).files.push(name);
  }

  const sortedVersions = [...versionMap.entries()].sort((a, b) => b[1].score - a[1].score);
  let reclaimed = 0;
  for (const [ver, info] of sortedVersions.slice(keepCount)) {
    for (const fileName of info.files) {
      const full = path.join(winReleaseDir, fileName);
      try {
        const sz = fs.statSync(full).size;
        fs.rmSync(full, { force: true });
        reclaimed += sz;
        console.log(`[clean:cache] Pruned old release v${ver}: ${fileName} (${fmtMb(sz)})`);
      } catch {
        // Ignore locked archive
      }
    }
  }
  return reclaimed;
}

function cleanBrowserProfileCaches() {
  const browsersRoot = path.join(os.homedir(), '.account_manager', 'browsers');
  if (!fs.existsSync(browsersRoot)) return 0;

  const tempSubdirs = [
    path.join('Default', 'Cache'),
    path.join('Default', 'Code Cache'),
    path.join('Default', 'GPUCache'),
    'GrShaderCache',
    'ShaderCache',
    'Crashpad',
  ];

  let reclaimed = 0;
  for (const entry of fs.readdirSync(browsersRoot, { withFileTypes: true })) {
    if (!entry.isDirectory() || !entry.name.startsWith('acc_')) continue;
    const accDir = path.join(browsersRoot, entry.name);
    for (const rel of tempSubdirs) {
      const target = path.join(accDir, rel);
      if (!fs.existsSync(target)) continue;
      try {
        const sz = dirSizeBytes(target);
        fs.rmSync(target, { recursive: true, force: true });
        reclaimed += sz;
        console.log(`[clean:cache] Pruned browser cache ${entry.name}/${rel} (${fmtMb(sz)})`);
      } catch {
        // Ignore locked cache while browser is open
      }
    }
  }
  return reclaimed;
}

function main() {
  const argv = process.argv.slice(2);
  const isDeep = argv.includes('--deep');
  const cleanBrowsers = argv.includes('--browsers') || isDeep;
  // Preserve historical dist-release archives unless explicit pruning flags are passed
  const pruneReleases = argv.some((a) => a === '--prune-releases' || a.startsWith('--keep-releases='));
  const keepReleases = parseKeepReleases(argv);
  let totalReclaimed = 0;

  // 1. Clean stray autocfg objects, crash logs, legacy tiny stubs, and tmp_test folders
  for (const name of fs.readdirSync(TAURI_DIR)) {
    if ((name.startsWith('debug_autocfg_') && name.endsWith('.o')) || name === 'crash.log') {
      const full = path.join(TAURI_DIR, name);
      totalReclaimed += fs.statSync(full).size;
      fs.rmSync(full, { force: true });
      console.log(`[clean:cache] Removed leftover file src-tauri/${name}`);
    }
  }

  for (const profile of ['debug', 'release']) {
    for (const binName of ['AccountManager-w.exe', 'GoogleAccountManager-w.exe', 'WebView2Loader.dll']) {
      const p = path.join(TAURI_DIR, 'target', profile, binName);
      if (fs.existsSync(p) && fs.statSync(p).size <= 64) {
        totalReclaimed += fs.statSync(p).size;
        fs.rmSync(p, { force: true });
        console.log(`[clean:cache] Removed invalid stub src-tauri/target/${profile}/${binName}`);
      }
    }
  }

  const tempTargets = ['.vite_cache', '.auto-refactor-cache', path.join('src-tauri', 'target', 'tmp_test')];
  if (isDeep) {
    tempTargets.push('dist-packages');
  }

  for (const tempRel of tempTargets) {
    const full = path.join(ROOT_DIR, tempRel);
    if (fs.existsSync(full)) {
      const sz = dirSizeBytes(full);
      fs.rmSync(full, { recursive: true, force: true });
      totalReclaimed += sz;
      console.log(`[clean:cache] Removed ${tempRel} (${fmtMb(sz)})`);
    }
  }

  if (isDeep) {
    for (const rootBin of [
      'Account-Manager.exe',
      'Account-Manager-w.exe',
      'AccountManager-w.exe',
      'Google-Account-Manager.exe',
      'Google-Account-Manager-w.exe',
      'GoogleAccountManager-w.exe',
      'WebView2Loader.dll',
    ]) {
      const full = path.join(ROOT_DIR, rootBin);
      if (fs.existsSync(full)) {
        const sz = fs.statSync(full).size;
        fs.rmSync(full, { force: true });
        totalReclaimed += sz;
        console.log(`[clean:cache] Removed stale root build binary ${rootBin} (${fmtMb(sz)})`);
      }
    }
    for (const relSubdir of ['windows', 'macos']) {
      const releaseDir = path.join(ROOT_DIR, 'dist-release', relSubdir);
      if (fs.existsSync(releaseDir)) {
        for (const fileName of fs.readdirSync(releaseDir)) {
          if (
            fileName.startsWith('Google-Account-Manager-') ||
            fileName.startsWith('GoogleAccountManager-')
          ) {
            const legacyFull = path.join(releaseDir, fileName);
            if (fs.existsSync(legacyFull)) {
              const sz = dirSizeBytes(legacyFull);
              fs.rmSync(legacyFull, { recursive: true, force: true });
              totalReclaimed += sz;
              console.log(`[clean:cache] Removed legacy ${relSubdir} release artifact ${fileName} (${fmtMb(sz)})`);
            }
          }
        }
      }
    }
    const debugTargetDir = path.join(TAURI_DIR, 'target', 'debug');
    if (fs.existsSync(debugTargetDir)) {
      for (const fileName of fs.readdirSync(debugTargetDir)) {
        if (fileName.startsWith('GoogleAccountManager-') || fileName.startsWith('Google-Account-Manager-')) {
          const legacyFull = path.join(debugTargetDir, fileName);
          const sz = dirSizeBytes(legacyFull);
          fs.rmSync(legacyFull, { recursive: true, force: true });
          totalReclaimed += sz;
          console.log(`[clean:cache] Removed legacy debug build artifact ${fileName} (${fmtMb(sz)})`);
        }
      }
    }
    totalReclaimed += pruneOldWindowsReleases(1);
  }

  if (pruneReleases) {
    totalReclaimed += pruneOldWindowsReleases(keepReleases);
  }

  if (cleanBrowsers) {
    totalReclaimed += cleanBrowserProfileCaches();
  }

  // 2. Clean Rust incremental caches and prune stale artifacts via cargo-sweep
  const targetDirs = resolveProjectTargetDirs();
  for (const td of targetDirs) {
    totalReclaimed += removeIncrementalDirs(td);
    const before = dirSizeBytes(td);
    const sweepEnv = { ...process.env, CARGO_TARGET_DIR: td };
    for (const sweepArgs of [
      ['sweep', '--time', '7', '.'],
      ['sweep', '--maxsize', '1536', '.'],
    ]) {
      const sweepRes = spawnSync('cargo', sweepArgs, {
        cwd: TAURI_DIR,
        env: sweepEnv,
        stdio: 'inherit',
      });
      if (sweepRes.status !== 0) {
        console.warn(`[clean:cache] cargo ${sweepArgs.join(' ')} exited with status ${sweepRes.status}`);
      }
    }
    const after = dirSizeBytes(td);
    if (before > after) totalReclaimed += before - after;
  }

  console.log(`[clean:cache] Done. Total reclaimed in this step: ${fmtMb(totalReclaimed)}`);
}

main();
