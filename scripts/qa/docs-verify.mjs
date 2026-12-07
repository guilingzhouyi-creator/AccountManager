#!/usr/bin/env node
/**
 * Module: Documentation & Storefront Contract Verifier
 * File Path: scripts/qa/docs-verify.mjs
 * Architecture Role: Bilingual Docs Parity, Link Integrity & Hygiene Gate
 * Dependencies & Triggers:
 *   - Invoked via `npm run docs:verify`, `npm run audit`, `.githooks/pre-commit`, and CI.
 * Responsibilities:
 *   - Enforce UTF-8 without BOM and single trailing LF newline on active Markdown files.
 *   - Verify zero broken relative links, zero `file:///` URIs, and zero placeholder markers.
 *   - Enforce bilingual `*.md` / `*.zh-CN.md` pair parity and CHANGELOG version alignment.
 *   - Block hardcoded personal workstation paths or leaked SSH credentials in repo docs/scripts.
 */

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { ROOT_DIR, UTF8_ENCODING, getAppVersion } from '../lib/common.mjs';

const EXCLUDED_DIRS = new Set([
  '.git',
  'node_modules',
  'target',
  'dist',
  'dist-packages',
  'dist-release',
  '.vite_cache',
  '.auto-refactor-cache',
  'archive',
]);

const BILINGUAL_ROOT_STEMS = [
  'README',
  'CHANGELOG',
  'CONTRIBUTING',
  'SECURITY',
  'SUPPORT',
  'CODE_OF_CONDUCT',
];

const BILINGUAL_DOCS_STEMS = [
  'README',
  'architecture',
  'security-and-cryptography',
  'agent-guide',
  'release-and-packaging',
];

const FORBIDDEN_HOST_PATTERNS = [
  { label: 'hardcoded legacy workspace path', regex: new RegExp('CODE_' + 'game-development', 'i') },
  { label: 'hardcoded ephemeral SSH user', regex: new RegExp('ib' + 'ssh_', 'i') },
  { label: 'hardcoded ephemeral SSH host', regex: new RegExp('instabox' + '\\.sh', 'i') },
];

/**
 * Recursively collect active Markdown files inside a directory.
 * @param {string} dir
 * @param {string[]} [acc]
 * @returns {string[]}
 */
export function collectMarkdownFiles(dir, acc = []) {
  if (!fs.existsSync(dir)) return acc;
  const entries = fs.readdirSync(dir, { withFileTypes: true });
  for (const ent of entries) {
    if (EXCLUDED_DIRS.has(ent.name)) continue;
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) {
      collectMarkdownFiles(full, acc);
    } else if (ent.isFile() && ent.name.toLowerCase().endsWith('.md')) {
      acc.push(full);
    }
  }
  return acc;
}

/**
 * Validate raw Markdown file content against encoding, newline, link, and placeholder rules.
 * @param {string} filePath
 * @param {Buffer} rawBuffer
 * @returns {string[]} List of violation messages
 */
export function validateMarkdownContent(filePath, rawBuffer) {
  const issues = [];
  if (rawBuffer.length >= 3 && rawBuffer[0] === 0xef && rawBuffer[1] === 0xbb && rawBuffer[2] === 0xbf) {
    issues.push('UTF-8 BOM detected (must be UTF-8 without BOM)');
  }

  const text = rawBuffer.toString(UTF8_ENCODING);
  if (!text.endsWith('\n') || text.endsWith('\n\n')) {
    issues.push('EOF newline violation (must end with exactly one LF newline)');
  }

  // Strip fenced code blocks before checking prose placeholders and links
  const withoutFences = text.replace(/```[\s\S]*?```/g, '');
  const withoutInlineCode = withoutFences.replace(/`[^`\n]+`/g, '');

  if (/file:\/\/\//i.test(withoutInlineCode)) {
    issues.push('Local file:/// URI detected in Markdown prose');
  }
  if (/\b(TODO|TBD|FIXME)\b/.test(withoutInlineCode)) {
    issues.push('Unresolved placeholder marker (TODO/TBD/FIXME) detected');
  }

  const linkRegex = /!?\[[^\]]*\]\(([^)]+)\)/g;
  let match;
  while ((match = linkRegex.exec(withoutFences)) !== null) {
    const rawTarget = match[1].trim().split(/\s+/)[0];
    if (
      !rawTarget ||
      rawTarget.startsWith('#') ||
      /^(https?:|mailto:|tel:)/i.test(rawTarget)
    ) {
      continue;
    }
    const cleanTarget = rawTarget.split('#')[0].split('?')[0];
    if (!cleanTarget) continue;
    const resolved = path.resolve(path.dirname(filePath), decodeURIComponent(cleanTarget));
    if (!fs.existsSync(resolved)) {
      issues.push(`Broken relative link: ${rawTarget}`);
    }
  }

  for (const rule of FORBIDDEN_HOST_PATTERNS) {
    if (rule.regex.test(text)) {
      issues.push(`Forbidden host artifact (${rule.label})`);
    }
  }

  return issues;
}

/**
 * Run complete documentation and storefront verification across the repository.
 * @param {string} [rootDir]
 * @returns {{ ok: boolean, checkedFiles: number, errors: string[] }}
 */
export function verifyRepositoryDocs(rootDir = ROOT_DIR) {
  const errors = [];

  // 1. Bilingual pair parity
  for (const stem of BILINGUAL_ROOT_STEMS) {
    for (const suffix of ['.md', '.zh-CN.md']) {
      const p = path.join(rootDir, `${stem}${suffix}`);
      if (!fs.existsSync(p)) {
        errors.push(`Missing root storefront file: ${stem}${suffix}`);
      }
    }
  }
  for (const stem of BILINGUAL_DOCS_STEMS) {
    for (const suffix of ['.md', '.zh-CN.md']) {
      const p = path.join(rootDir, 'docs', `${stem}${suffix}`);
      if (!fs.existsSync(p)) {
        errors.push(`Missing docs guide file: docs/${stem}${suffix}`);
      }
    }
  }
  if (!fs.existsSync(path.join(rootDir, 'LICENSE'))) {
    errors.push('Missing root LICENSE file');
  }

  // 2. Active Markdown file validation
  const mdFiles = collectMarkdownFiles(rootDir);
  for (const mdFile of mdFiles) {
    const rel = path.relative(rootDir, mdFile).replace(/\\/g, '/');
    const buf = fs.readFileSync(mdFile);
    const issues = validateMarkdownContent(mdFile, buf);
    for (const issue of issues) {
      errors.push(`${rel}: ${issue}`);
    }
  }

  // 3. Changelog & manifest version parity
  const appVer = getAppVersion(rootDir);
  for (const clName of ['CHANGELOG.md', 'CHANGELOG.zh-CN.md']) {
    const clPath = path.join(rootDir, clName);
    if (!fs.existsSync(clPath)) continue;
    const content = fs.readFileSync(clPath, UTF8_ENCODING);
    if (!content.includes('## [Unreleased]')) {
      errors.push(`${clName}: missing "## [Unreleased]" section`);
    }
    if (!content.includes(`## [${appVer}]`)) {
      errors.push(`${clName}: missing release heading "## [${appVer}]" matching package.json`);
    }
  }

  // 4. Verify latest release dossier exists
  const latestDossier = path.join(rootDir, 'docs', 'releases', `v${appVer}.md`);
  if (!fs.existsSync(latestDossier)) {
    errors.push(`Missing release dossier: docs/releases/v${appVer}.md`);
  }

  // 5. Scan active scripts for leaked host/credential literals
  const scriptsDir = path.join(rootDir, 'scripts');
  if (fs.existsSync(scriptsDir)) {
    const stack = [scriptsDir];
    while (stack.length > 0) {
      const cur = stack.pop();
      for (const ent of fs.readdirSync(cur, { withFileTypes: true })) {
        const full = path.join(cur, ent.name);
        if (ent.isDirectory()) {
          stack.push(full);
        } else if (ent.isFile() && /\.(mjs|js|ts|ps1|sh)$/i.test(ent.name)) {
          const text = fs.readFileSync(full, UTF8_ENCODING);
          const rel = path.relative(rootDir, full).replace(/\\/g, '/');
          for (const rule of FORBIDDEN_HOST_PATTERNS) {
            if (rule.regex.test(text)) {
              errors.push(`${rel}: ${rule.label}`);
            }
          }
        }
      }
    }
  }

  return {
    ok: errors.length === 0,
    checkedFiles: mdFiles.length,
    errors,
  };
}

function main() {
  const result = verifyRepositoryDocs(ROOT_DIR);
  if (result.ok) {
    console.log(`✔ [docs:verify] Passed (${result.checkedFiles} Markdown files verified, bilingual parity & links clean).`);
    process.exit(0);
  }
  console.error(`✖ [docs:verify] Found ${result.errors.length} documentation/contract violation(s):`);
  for (const err of result.errors) {
    console.error(`  - ${err}`);
  }
  process.exit(1);
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
  main();
}
