#!/usr/bin/env node
/**
 * Module: Application Version Tracking & Collision Detection Engine
 * File Path: scripts/version-tracker.mjs
 * Architecture Role: Release Governance & Version Collision Prevention
 * Dependencies & Triggers:
 *   - Called via `npm run version:check`, `npm run version:bump`, and `npm run build:w`.
 *   - Inspects `dist-release/`, `package.json`, `Cargo.toml`, and Git tags.
 * Responsibilities:
 *   - Detect if current target version overlaps with previous build artifacts or release tags.
 *   - Provide prominent warning alerts when an un-bumped version collision occurs.
 *   - Maintain structured release ledger (`dist-release/RELEASE_LEDGER.json`).
 *   - Atomically synchronize semver increments across npm, Cargo, and Tauri configs.
 * Exit Semantics & Design Rationale:
 *   - `check`: Exit 0 on clean/new version; Exit 1 when overlap detected with `--exit-on-overlap`.
 *   - Human-Recoverable Operations Protocol:
 *     - Collision Detected: Prompts user with exact `npm run version:bump` command.
 *   - Agent Quick Reference:
 *     - Ledger path: `dist-release/RELEASE_LEDGER.json`
 */

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { ROOT_DIR, UTF8_ENCODING, getAppVersion } from '../lib/common.mjs';

const __filename = fileURLToPath(import.meta.url);

const LEDGER_FILE_NAME = 'RELEASE_LEDGER.json';
const RELEASE_INFO_NAME = 'RELEASE_INFO.json';

const PLATFORM_WINDOWS = 'windows';
const PLATFORM_MACOS = 'macos';
const PLATFORM_ALL = 'all';

export { getAppVersion };

/**
 * Get the ledger path in dist-release
 * @returns {string} Absolute path to RELEASE_LEDGER.json
 */
export function getLedgerPath() {
  return path.join(ROOT_DIR, 'dist-release', LEDGER_FILE_NAME);
}

/**
 * Read release ledger or construct fallback from existing RELEASE_INFO.json files
 * @returns {object} Ledger object with builds array
 */
export function readLedger() {
  const ledgerPath = getLedgerPath();
  if (fs.existsSync(ledgerPath)) {
    try {
      return JSON.parse(fs.readFileSync(ledgerPath, UTF8_ENCODING));
    } catch (err) {
      console.warn(`[version-tracker] Skipping unreadable ledger: ${err instanceof Error ? err.message : String(err)}`);
    }
  }

  // Auto-discover historical builds from dist-release directories if ledger is absent
  const initialBuilds = [];
  for (const plat of [PLATFORM_WINDOWS, PLATFORM_MACOS]) {
    const infoPath = path.join(ROOT_DIR, 'dist-release', plat, RELEASE_INFO_NAME);
    if (fs.existsSync(infoPath)) {
      try {
        const info = JSON.parse(fs.readFileSync(infoPath, UTF8_ENCODING));
        const rawVer = (info.version || '').replace(/^v/, '').replace(/[wml]$/, '');
        initialBuilds.push({
          version: rawVer,
          formattedVersion: info.version || `v${rawVer}`,
          platform: plat,
          builtAt: info.builtAt || new Date().toISOString(),
          artifacts: (info.artifacts || []).map(a => a.file)
        });
      } catch (err) {
        console.warn(`[version-tracker] Skipping invalid RELEASE_INFO.json for ${plat}: ${err.message}`);
      }
    }
  }

  return {
    lastUpdated: new Date().toISOString(),
    currentVersion: getAppVersion(),
    builds: initialBuilds
  };
}

/**
 * Save release ledger to dist-release/RELEASE_LEDGER.json
 * @param {object} ledger
 */
export function writeLedger(ledger) {
  const ledgerDir = path.join(ROOT_DIR, 'dist-release');
  if (!fs.existsSync(ledgerDir)) {
    fs.mkdirSync(ledgerDir, { recursive: true });
  }
  ledger.lastUpdated = new Date().toISOString();
  ledger.currentVersion = getAppVersion();
  fs.writeFileSync(getLedgerPath(), JSON.stringify(ledger, null, 2) + '\n', UTF8_ENCODING);
}

/**
 * Query existing Git tags in repository
 * @returns {string[]} List of tag names
 */
export function getGitTags() {
  try {
    const res = spawnSync('git', ['tag', '-l'], { cwd: ROOT_DIR, encoding: UTF8_ENCODING });
    if (res.status === 0 && res.stdout) {
      return res.stdout.split('\n').map(t => t.trim()).filter(Boolean);
    }
  } catch (err) {
    console.warn(`[version-tracker] git tag query skipped: ${err instanceof Error ? err.message : String(err)}`);
  }
  return [];
}

/**
 * Compute the next semver version
 * @param {string} current Current semver
 * @param {'patch' | 'minor' | 'major'} type Bump type
 * @returns {string} Next semver
 */
export function computeNextVersion(current, type = 'patch') {
  const parts = current.split('.').map(n => parseInt(n, 10));
  while (parts.length < 3) parts.push(0);

  if (type === 'major') {
    return `${parts[0] + 1}.0.0`;
  } else if (type === 'minor') {
    return `${parts[0]}.${parts[1] + 1}.0`;
  }
  // Default: patch
  return `${parts[0]}.${parts[1]}.${parts[2] + 1}`;
}

/**
 * Check if the target version overlaps with previous build outputs or Git tags
 * @param {string} platform 'windows' | 'macos' | 'all'
 * @param {string} [targetVer] Optional version to check (defaults to current package.json)
 * @returns {object} Detailed collision report
 */
export function checkVersionOverlap(platform = PLATFORM_WINDOWS, targetVer = null) {
  const currentVersion = targetVer || getAppVersion();
  const ledger = readLedger();
  const gitTags = getGitTags();
  const conflicts = [];
  let previousBuiltAt = null;

  const platformsToCheck = platform === PLATFORM_ALL
    ? [PLATFORM_WINDOWS, PLATFORM_MACOS]
    : [platform];

  for (const plat of platformsToCheck) {
    const releaseDir = path.join(ROOT_DIR, 'dist-release', plat);
    const infoPath = path.join(releaseDir, RELEASE_INFO_NAME);

    // 1. Check RELEASE_INFO.json in platform directory
    if (fs.existsSync(infoPath)) {
      try {
        const info = JSON.parse(fs.readFileSync(infoPath, UTF8_ENCODING));
        const rawVer = (info.version || '').replace(/^v/, '').replace(/[wml]$/, '');
        if (rawVer === currentVersion) {
          conflicts.push({
            type: 'artifact_manifest',
            platform: plat,
            source: `dist-release/${plat}/${RELEASE_INFO_NAME}`,
            detail: `包含已构建版本 [${info.version}]`,
            builtAt: info.builtAt
          });
          if (!previousBuiltAt) previousBuiltAt = info.builtAt;
        }
      } catch (err) {
        console.warn(`[version-tracker] Ignoring unreadable manifest ${infoPath}: ${err.message}`);
      }
    }

    // 2. Check for existing versioned bundle files (e.g. setup exe or zip)
    if (fs.existsSync(releaseDir)) {
      const files = fs.readdirSync(releaseDir);
      for (const f of files) {
        if (f.includes(`v${currentVersion}-`) || f.includes(`_${currentVersion}_`)) {
          conflicts.push({
            type: 'binary_file',
            platform: plat,
            source: `dist-release/${plat}/${f}`,
            detail: `已存在同版本发布产物文件`
          });
        }
      }
    }
  }

  // 3. Check historical build ledger
  for (const entry of (ledger.builds || [])) {
    if (entry.version === currentVersion) {
      if (platform === PLATFORM_ALL || entry.platform === platform) {
        conflicts.push({
          type: 'ledger_entry',
          platform: entry.platform,
          source: `dist-release/${LEDGER_FILE_NAME}`,
          detail: `历史构建台账记录于 ${entry.builtAt}`,
          builtAt: entry.builtAt
        });
        if (!previousBuiltAt) previousBuiltAt = entry.builtAt;
      }
    }
  }

  // 4. Check Git release tags
  const matchingTags = gitTags.filter(t => t === `v${currentVersion}` || t === currentVersion);
  for (const tag of matchingTags) {
    conflicts.push({
      type: 'git_tag',
      platform: 'git',
      source: `Git Tag: ${tag}`,
      detail: `代码仓库已存在正式发布标签 [${tag}]`
    });
  }

  const hasOverlap = conflicts.length > 0;
  const recommendedNextVersion = computeNextVersion(currentVersion, 'patch');

  return {
    hasOverlap,
    currentVersion,
    platform,
    conflicts,
    previousBuiltAt,
    recommendedNextVersion
  };
}

/**
 * Format a prominent, high-visibility collision warning box
 * @param {object} collisionReport Output of checkVersionOverlap
 * @returns {string} Formatted text
 */
export function formatOverlapWarning(collisionReport) {
  const line = '═'.repeat(80);
  const { currentVersion, platform, conflicts, previousBuiltAt, recommendedNextVersion } = collisionReport;

  const conflictLines = conflicts.map(c => `  • [${c.type}] ${c.source}: ${c.detail}`).join('\n');
  const builtTimeStr = previousBuiltAt ? ` (上次构建于: ${previousBuiltAt})` : '';

  return `
${line}
⚠️  【版本追踪系统预警】检测到发布产物版本号重叠 (Version Collision Detected)!
${line}
当前构建目标版本:  v${currentVersion} (平台: ${platform})
上次历史产物状态:  v${currentVersion}${builtTimeStr}

【检测到以下重叠来源】:
${conflictLines}

【风险提醒】:
  当前代码仓版本号与上次已生成的正式交付物完全一致！
  若继续构建并推送，将会直接同名覆盖历史发布制品，并可能导致：
  1. GitHub Actions CI 自动化流水线因 Release Tag 已存在被拒绝；
  2. 客户端无法拉取增量升级、用户无法感知 Bug 修复与新特性。

【推荐解决方案】:
  ⚡ 方案 A (推荐)：执行版本号自动递增升级
      npm run version:bump        -> 升级为 v${recommendedNextVersion} 并同步所有平台配置
      npm run version:bump:minor  -> 升级中版本 (例如 v0.2.0)
  
  ⚡ 方案 B：自定义指定版本号
      node scripts/version-tracker.mjs set <新版本号>

  ⚡ 方案 C (仅供本地重新调试)：显式允许同版本重叠覆盖
      npm run build:w -- --allow-overlap
${line}
`;
}

/**
 * Set an explicit version across all project descriptors
 * @param {string} newVer Version string (e.g. "0.1.1")
 */
export function setVersion(newVer) {
  const cleanVer = newVer.trim().replace(/^v/, '');
  if (!/^\d+\.\d+\.\d+(-[a-zA-Z0-9.]+)?$/.test(cleanVer)) {
    throw new Error(`Invalid semver version format: "${newVer}". Expected e.g. "0.1.1"`);
  }

  const oldVer = getAppVersion();

  // 1. Update package.json
  const pkgPath = path.join(ROOT_DIR, 'package.json');
  if (fs.existsSync(pkgPath)) {
    const pkg = JSON.parse(fs.readFileSync(pkgPath, UTF8_ENCODING));
    pkg.version = cleanVer;
    fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + '\n', UTF8_ENCODING);
  }

  // 2. Update package-lock.json if exists
  const lockPath = path.join(ROOT_DIR, 'package-lock.json');
  if (fs.existsSync(lockPath)) {
    try {
      const lock = JSON.parse(fs.readFileSync(lockPath, UTF8_ENCODING));
      lock.version = cleanVer;
      if (lock.packages && lock.packages['']) {
        lock.packages[''].version = cleanVer;
      }
      fs.writeFileSync(lockPath, JSON.stringify(lock, null, 2) + '\n', UTF8_ENCODING);
    } catch (err) {
      console.warn(`[version-tracker] Skipped package-lock.json sync: ${err.message}`);
    }
  }

  // 3. Update src-tauri/Cargo.toml & src-tauri/launcher/Cargo.toml
  for (const relCargo of ['src-tauri/Cargo.toml', 'src-tauri/launcher/Cargo.toml']) {
    const cargoPath = path.join(ROOT_DIR, relCargo);
    if (fs.existsSync(cargoPath)) {
      let cargoContent = fs.readFileSync(cargoPath, UTF8_ENCODING);
      cargoContent = cargoContent.replace(/version\s*=\s*"[^"]+"/, `version = "${cleanVer}"`);
      fs.writeFileSync(cargoPath, cargoContent, UTF8_ENCODING);
    }
  }

  // Keep Cargo.lock in sync with Cargo.toml version updates when Cargo is available
  const lockPathCargo = path.join(ROOT_DIR, 'src-tauri', 'Cargo.lock');
  if (fs.existsSync(lockPathCargo)) {
    spawnSync('cargo', ['update', '--workspace', '--offline', '--manifest-path', 'src-tauri/Cargo.toml'], {
      cwd: ROOT_DIR,
      stdio: 'ignore',
    });
  }

  // 4. Update src-tauri/tauri.conf.json
  const tauriPath = path.join(ROOT_DIR, 'src-tauri', 'tauri.conf.json');
  if (fs.existsSync(tauriPath)) {
    const tauri = JSON.parse(fs.readFileSync(tauriPath, UTF8_ENCODING));
    tauri.version = cleanVer;
    fs.writeFileSync(tauriPath, JSON.stringify(tauri, null, 2) + '\n', UTF8_ENCODING);
  }

  // 5. Update dist-release ledger current version
  const ledger = readLedger();
  ledger.currentVersion = cleanVer;
  writeLedger(ledger);

  return { oldVer, newVer: cleanVer };
}

/**
 * Bump version by patch, minor, or major
 * @param {'patch' | 'minor' | 'major'} type
 */
export function bumpVersion(type = 'patch') {
  const current = getAppVersion();
  const next = computeNextVersion(current, type);
  return setVersion(next);
}

/**
 * Record a newly built release artifact to ledger
 * @param {string} platform 'windows' | 'macos'
 * @param {string} version Version string
 * @param {string[]} artifactFiles List of filenames
 */
export function recordBuild(platform, version, artifactFiles = []) {
  const ledger = readLedger();
  const cleanVer = (version || getAppVersion()).replace(/^v/, '').replace(/[wml]$/, '');
  const suffix = platform === PLATFORM_WINDOWS ? 'w' : (platform === PLATFORM_MACOS ? 'm' : 'l');

  if (!ledger.builds) ledger.builds = [];

  // Filter out duplicate previous record for the exact same version and platform to prevent unbounded growth
  ledger.builds = ledger.builds.filter(b => !(b.version === cleanVer && b.platform === platform));

  ledger.builds.push({
    version: cleanVer,
    formattedVersion: `v${cleanVer}${suffix}`,
    platform,
    builtAt: new Date().toISOString(),
    artifacts: artifactFiles
  });

  writeLedger(ledger);
}

// CLI Execution Entrypoint
function main() {
  const args = process.argv.slice(2);
  const command = (args[0] || 'check').toLowerCase();

  if (command === 'check') {
    let platform = PLATFORM_WINDOWS;
    let exitOnOverlap = false;

    for (const arg of args.slice(1)) {
      if (arg.startsWith('--platform=')) {
        platform = arg.split('=')[1].toLowerCase();
      } else if (arg === '--exit-on-overlap' || arg === '--strict') {
        exitOnOverlap = true;
      }
    }

    const report = checkVersionOverlap(platform);
    if (report.hasOverlap) {
      console.warn(formatOverlapWarning(report));
      if (exitOnOverlap) {
        process.exit(1);
      }
    } else {
      console.log(`✅ [版本检查] 当前版本 v${report.currentVersion} 暂无历史产物重叠，构建安全通行。`);
    }
  } else if (command === 'bump') {
    const bumpType = (args[1] || 'patch').toLowerCase();
    const result = bumpVersion(bumpType);
    console.log(`\n🎉 版本号已成功自增升级: v${result.oldVer} -> v${result.newVer}`);
    console.log(`已同步写入 package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json 与版本追踪台账。\n`);
  } else if (command === 'set') {
    const target = args[1];
    if (!target) {
      console.error('用法: node scripts/version-tracker.mjs set <新版本号, 例如 0.1.1>');
      process.exit(1);
    }
    const result = setVersion(target);
    console.log(`\n🎉 版本号已成功更新: v${result.oldVer} -> v${result.newVer}`);
    console.log(`已同步更新各平台核心配置文件。\n`);
  } else if (command === 'status' || command === 'history') {
    const current = getAppVersion();
    const ledger = readLedger();
    console.log(`\n📊 [版本号追踪台账状态]`);
    console.log(`  当前项目定义版本: v${current}`);
    console.log(`  台账最近更新时间: ${ledger.lastUpdated || '无'}`);
    console.log(`  历史构建记录 (${(ledger.builds || []).length} 条):`);
    for (const b of (ledger.builds || [])) {
      console.log(`    • [${b.platform}] ${b.formattedVersion} (v${b.version}) @ ${b.builtAt}`);
      if (b.artifacts && b.artifacts.length) {
        console.log(`      产物: ${b.artifacts.slice(0, 3).join(', ')}${b.artifacts.length > 3 ? '...' : ''}`);
      }
    }
    console.log('');
  } else {
    console.log(`
版本号追踪管理系统 CLI:
  node scripts/version-tracker.mjs check [--platform=windows|macos|all] [--exit-on-overlap]
  node scripts/version-tracker.mjs bump [patch|minor|major]
    • patch (第3位): 修复小 Bug（小修小补）
    • minor (第2位): 新增功能
    • major (第1位): 重大数项改动（风格UI以及技术栈更换）
  node scripts/version-tracker.mjs set <版本号>
  node scripts/version-tracker.mjs status
`);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === path.resolve(__filename)) {
  main();
}
