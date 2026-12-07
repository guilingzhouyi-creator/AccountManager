#!/usr/bin/env node
/**
 * Module: CycloneDX 1.5 SBOM Generator
 * File Path: scripts/build/generate-sbom.mjs
 * Architecture Role: Supply-Chain Transparency & Release Artifact Provenance
 * Dependencies & Triggers:
 *   - Invoked by CI/CD release workflows (`release.yml`) or manually for audit bundles.
 * Responsibilities:
 *   - Resolve reachable Cargo dependencies via `cargo metadata --locked`.
 *   - Resolve production npm runtime dependencies from `package-lock.json`.
 *   - Emit deterministic CycloneDX 1.5 JSON (`*.cdx.json`).
 */

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { ROOT_DIR, UTF8_ENCODING, getAppVersion } from '../lib/common.mjs';

function isRuntimeOrBuildDependency(dep) {
  const kinds = (dep.dep_kinds || []).map((k) => k.kind);
  return kinds.length === 0 || kinds.some((k) => k === null || k === 'build');
}

function computeReachablePackageIds(workspaceIds, nodes) {
  const reachable = new Set();
  const queue = [...workspaceIds];
  while (queue.length > 0) {
    const cur = queue.shift();
    if (!cur || reachable.has(cur)) continue;
    reachable.add(cur);
    const node = nodes.get(cur);
    if (!node) continue;
    for (const dep of (node.deps || []).filter(isRuntimeOrBuildDependency)) {
      queue.push(dep.pkg);
    }
  }
  return reachable;
}

/**
 * Collect reachable Rust crate components from `cargo metadata`.
 * @param {string} targetTriple
 * @returns {object[]}
 */
export function collectRustComponents(targetTriple) {
  const args = [
    'metadata',
    '--format-version',
    '1',
    '--locked',
    '--manifest-path',
    path.join(ROOT_DIR, 'src-tauri', 'Cargo.toml'),
  ];
  if (targetTriple) args.push('--filter-platform', targetTriple);

  const proc = spawnSync('cargo', args, { cwd: ROOT_DIR, encoding: UTF8_ENCODING, maxBuffer: 32 * 1024 * 1024 });
  if (proc.status !== 0) {
    throw new Error(`cargo metadata failed (${proc.status}): ${proc.stderr || proc.stdout}`);
  }
  const metadata = JSON.parse(proc.stdout);
  const workspaceIds = new Set(metadata.workspace_members || []);
  const pkgs = new Map((metadata.packages || []).map((p) => [p.id, p]));
  const nodes = new Map(((metadata.resolve && metadata.resolve.nodes) || []).map((n) => [n.id, n]));
  const reachable = computeReachablePackageIds(workspaceIds, nodes);

  return [...reachable]
    .sort()
    .filter((id) => !workspaceIds.has(id) && pkgs.has(id))
    .map((id) => {
      const pkg = pkgs.get(id);
      const comp = {
        type: 'library',
        name: pkg.name,
        version: pkg.version,
        purl: `pkg:cargo/${pkg.name}@${pkg.version}`,
      };
      if (pkg.license) comp.licenses = [{ expression: pkg.license }];
      return comp;
    });
}

/**
 * Collect runtime npm components from `package-lock.json` (excluding dev-only dependencies).
 * @returns {object[]}
 */
export function collectNpmRuntimeComponents() {
  const lockPath = path.join(ROOT_DIR, 'package-lock.json');
  if (!fs.existsSync(lockPath)) return [];
  const lock = JSON.parse(fs.readFileSync(lockPath, UTF8_ENCODING));
  const packages = lock.packages || {};
  const components = [];
  const seen = new Set();

  for (const [pkgPath, entry] of Object.entries(packages)) {
    if (!pkgPath || !pkgPath.startsWith('node_modules/') || entry.dev || entry.devOptional) continue;
    const name = entry.name || pkgPath.replace(/^.*node_modules\//, '');
    const version = entry.version;
    if (!name || !version) continue;
    const purl = `pkg:npm/${name}@${version}`;
    if (seen.has(purl)) continue;
    seen.add(purl);
    const comp = {
      type: 'library',
      name,
      version,
      purl,
    };
    if (entry.license) {
      comp.licenses = [{ expression: entry.license }];
    }
    components.push(comp);
  }

  return components.sort((a, b) => a.purl.localeCompare(b.purl));
}

/**
 * Build a CycloneDX 1.5 JSON BOM object.
 * @param {{ platform: string, targetTriple?: string, version?: string }} opts
 * @returns {object}
 */
export function buildCycloneDxBom({ platform, targetTriple = '', version = getAppVersion() }) {
  const rustComponents = collectRustComponents(targetTriple);
  const npmComponents = collectNpmRuntimeComponents();
  return {
    bomFormat: 'CycloneDX',
    specVersion: '1.5',
    version: 1,
    metadata: {
      timestamp: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
      component: {
        type: 'application',
        name: `Google-Account-Manager (${platform})`,
        version,
      },
    },
    components: [...rustComponents, ...npmComponents],
  };
}

function parseCliArgs(argv) {
  let platform = process.platform === 'darwin' ? 'macos' : 'windows';
  let targetTriple = '';
  let outFile = '';

  for (const arg of argv) {
    if (arg.startsWith('--platform=')) platform = arg.slice(11).toLowerCase();
    else if (arg.startsWith('--target=')) targetTriple = arg.slice(9);
    else if (arg.startsWith('--out=')) outFile = arg.slice(6);
  }

  return { platform, targetTriple, outFile };
}

function main() {
  const { platform, targetTriple, outFile } = parseCliArgs(process.argv.slice(2));
  const version = getAppVersion();
  const suffix = platform === 'macos' ? 'macos-universal' : 'windows-x64';
  const defaultOut = path.join(ROOT_DIR, 'dist-release', platform, `Google-Account-Manager-v${version}-${suffix}-sbom.cdx.json`);
  const targetOut = outFile ? path.resolve(ROOT_DIR, outFile) : defaultOut;

  fs.mkdirSync(path.dirname(targetOut), { recursive: true });
  const bom = buildCycloneDxBom({ platform, targetTriple, version });
  fs.writeFileSync(targetOut, JSON.stringify(bom, null, 2) + '\n', UTF8_ENCODING);
  console.log(`✔ Generated CycloneDX 1.5 SBOM (${bom.components.length} components): ${path.relative(ROOT_DIR, targetOut)}`);
}

const currentHref = pathToFileURL(path.resolve(fileURLToPath(import.meta.url))).href;
if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === currentHref) {
  main();
}
