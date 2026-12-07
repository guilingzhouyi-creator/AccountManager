#!/usr/bin/env node
/**
 * Module: CDP Script Asset Minifier
 * File Path: scripts/build/minify-cdp.mjs
 * Responsibilities:
 *   - Minify `src/assets/cdp/inject.js` and `autologin.js` via local esbuild into `src-tauri/gen/cdp/`.
 *   - Preserve injected sentinel markers (`__KV_*_INJECTED__`) required by Rust CDP injection.
 */

import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');

const SRC_CDP_DIR = path.join(ROOT_DIR, 'src', 'assets', 'cdp');
const OUT_CDP_DIR = path.join(ROOT_DIR, 'src-tauri', 'gen', 'cdp');
const ESBUILD_ENTRY = path.join(ROOT_DIR, 'node_modules', 'esbuild', 'bin', 'esbuild');

function main() {
  fs.mkdirSync(OUT_CDP_DIR, { recursive: true });
  for (const fileName of ['inject.js', 'autologin.js']) {
    const srcPath = path.join(SRC_CDP_DIR, fileName);
    const outPath = path.join(OUT_CDP_DIR, fileName);
    if (!fs.existsSync(srcPath)) continue;

    if (fs.existsSync(ESBUILD_ENTRY)) {
      execFileSync(
        process.execPath,
        [ESBUILD_ENTRY, srcPath, '--minify', '--legal-comments=inline', `--outfile=${outPath}`],
        { cwd: ROOT_DIR, stdio: 'pipe' },
      );
    } else {
      fs.copyFileSync(srcPath, outPath);
    }
  }
}

main();
