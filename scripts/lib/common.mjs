#!/usr/bin/env node
/**
 * Module: Shared Build & QA Script Utilities
 * File Path: scripts/lib/common.mjs
 * Architecture Role: Common Infrastructure Helpers for Build, Release, and Remote QA
 */

import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
export const ROOT_DIR = path.resolve(__dirname, '..', '..');

export const UTF8_ENCODING = 'utf-8';
export const ZERO_SIZE_FORMATTED = '0 B';

/**
 * Read semantic version from root package.json.
 * @param {string} [rootDir]
 * @returns {string}
 */
export function getAppVersion(rootDir = ROOT_DIR) {
  try {
    const pkgPath = path.join(rootDir, 'package.json');
    const pkg = JSON.parse(fs.readFileSync(pkgPath, UTF8_ENCODING));
    return pkg.version || '0.1.0';
  } catch (err) {
    console.warn(`[common] Failed to read package.json version, falling back to 0.1.0: ${err.message}`);
    return '0.1.0';
  }
}

/**
 * Execute a subprocess synchronously, failing fast on non-zero exit codes.
 * @param {string} cmd
 * @param {string[]} args
 * @param {import('node:child_process').SpawnSyncOptions} [options]
 */
export function safeRun(cmd, args, options = {}) {
  let executable = cmd;
  let execArgs = args;

  if (process.platform === 'win32' && (cmd.endsWith('.cmd') || cmd.endsWith('.bat') || cmd === 'npm' || cmd === 'npx')) {
    executable = 'cmd.exe';
    execArgs = ['/d', '/s', '/c', cmd, ...args];
  }

  const result = spawnSync(executable, execArgs, {
    stdio: 'inherit',
    cwd: ROOT_DIR,
    ...options,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`Command ${cmd} ${args.join(' ')} failed with exit code ${result.status}`);
  }
  return result;
}

/**
 * Compute lowercase SHA-256 hex digest for a file.
 * @param {string} filePath
 * @returns {string}
 */
export function getSha256(filePath) {
  if (!fs.existsSync(filePath)) return 'N/A';
  const buffer = fs.readFileSync(filePath);
  return crypto.createHash('sha256').update(buffer).digest('hex');
}

/**
 * Format byte size into human-readable units.
 * @param {number} bytes
 * @returns {string}
 */
export function formatSize(bytes) {
  if (bytes === 0) return ZERO_SIZE_FORMATTED;
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(2))} ${sizes[i]}`;
}

