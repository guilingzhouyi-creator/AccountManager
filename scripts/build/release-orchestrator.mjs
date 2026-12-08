#!/usr/bin/env node
/**
 * Module: Release Orchestrator & Automated Pipeline Driver
 * File Path: scripts/release-orchestrator.mjs
 * Architecture Role: One-Click Production Release & Distribution Orchestration
 * Responsibilities:
 *   1. Execute full pre-flight audit (tests, compilation, collision checks).
 *   2. Atomically bump semver version based on release intent (patch/minor/major).
 *   3. Build production Windows artifacts (setup, portable, standalone).
 *   4. Synchronize local desktop shortcuts.
 *   5. Perform Git commit, annotated Tag creation, and remote push.
 */

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');

function run(cmd, args, options = {}) {
  console.log(`\n▶ $ ${cmd} ${args.join(' ')}`);
  const isCmdBatch = process.platform === 'win32' && (cmd === 'npm' || cmd === 'npx');
  const res = spawnSync(cmd, args, {
    stdio: 'inherit',
    cwd: ROOT_DIR,
    shell: isCmdBatch,
    ...options,
  });
  if (res.status !== 0) {
    throw new Error(`Command "${cmd} ${args.join(' ')}" failed with code ${res.status}`);
  }
  return res;
}

const NPM_CMD = 'npm';
const GIT_CMD = 'git';

function parseArgs() {
  const args = process.argv.slice(2);
  const state = {
    bumpType: 'patch',
    explicitVer: null,
    skipBuild: false,
    skipPush: false,
    dryRun: false,
  };
  const bumpFlags = { '--minor': 'minor', '--major': 'major', '--patch': 'patch' };

  for (const arg of args) {
    if (bumpFlags[arg]) state.bumpType = bumpFlags[arg];
    else if (arg === '--skip-build') state.skipBuild = true;
    else if (arg === '--skip-push') state.skipPush = true;
    else if (arg === '--dry-run') state.dryRun = true;
    else if (arg.startsWith('--version=')) state.explicitVer = arg.slice(10);
    else if (arg.startsWith('--type=')) state.bumpType = arg.slice(7);
  }

  return state;
}

function assertReleaseDocsReady(version) {
  const relDoc = path.join(ROOT_DIR, 'docs', 'releases', `v${version}.md`);
  if (!fs.existsSync(relDoc)) {
    throw new Error(`Missing release dossier: docs/releases/v${version}.md`);
  }
  for (const clName of ['CHANGELOG.md', 'CHANGELOG.zh-CN.md']) {
    const content = fs.readFileSync(path.join(ROOT_DIR, clName), 'utf8');
    if (!content.includes(`## [${version}]`)) {
      throw new Error(`${clName} is missing section "## [${version}]"`);
    }
  }
}

async function main() {
  const { bumpType, explicitVer, skipBuild, skipPush, dryRun } = parseArgs();

  console.log('=================================================================');
  console.log(`🚀 [Account Manager] 一键全自动生产级发布推进器${dryRun ? ' (DRY-RUN)' : ''}`);
  console.log('=================================================================');

  // 1. 本地前置质量门禁审查 (文档 + Lint + 单元测试 + 前端构建)
  console.log('\n[1/6] 执行发布前置全量质量门禁 (docs:verify + fmt + lint + test + build)...');
  run(NPM_CMD, ['run', 'docs:verify']);
  run(NPM_CMD, ['run', 'lint:web']);
  run(NPM_CMD, ['run', 'lint:rust:fmt']);
  run('cargo', ['clippy', '--no-default-features', '--manifest-path', 'src-tauri/Cargo.toml', '--all-targets', '--', '-D', 'warnings']);
  run('cargo', ['clippy', '--manifest-path', 'src-tauri/Cargo.toml', '--all-targets', '--', '-D', 'warnings']);
  run(NPM_CMD, ['test']);
  run('cargo', [
    'test',
    '--no-default-features',
    '--manifest-path',
    'src-tauri/Cargo.toml',
    '--',
    '--quiet'
  ]);
  run(NPM_CMD, ['run', 'build']);

  if (dryRun) {
    console.log('\n[DRY-RUN] 前置质量门禁全部通过，未修改版本号或提交 Git 变更。');
    return;
  }

  // 2. 版本号升级
  console.log(`\n[2/6] 语义化版本自增 (${explicitVer ? '精确设定: v' + explicitVer : '类型: ' + bumpType})...`);
  if (explicitVer) {
    run('node', ['scripts/build/version-tracker.mjs', 'set', explicitVer]);
  } else {
    run('node', ['scripts/build/version-tracker.mjs', 'bump', bumpType]);
  }

  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT_DIR, 'package.json'), 'utf8'));
  const newVer = pkg.version;
  const tagName = `v${newVer}`;
  console.log(`✨ 目标发布版本确认: ${tagName}`);

  // 校验 Tag 尚不存在且 CHANGELOG / release dossier 已就绪
  const existingTag = spawnSync(GIT_CMD, ['rev-parse', '-q', '--verify', `refs/tags/${tagName}`], {
    cwd: ROOT_DIR,
    encoding: 'utf8',
  });
  if (existingTag.status === 0) {
    throw new Error(`Git tag ${tagName} already exists locally.`);
  }
  assertReleaseDocsReady(newVer);

  // 3. 生产级 Windows 构建与封装 (macOS Universal 2 由 GitHub Actions macos-latest 在 Push Tag 后原生构建并合成发布)
  if (!skipBuild) {
    console.log('\n[3/6] 开始构建 Windows 全量生产制品并执行纯净校验...');
    run('node', ['scripts/build/build-platform.mjs', '--platform=windows', '--allow-overlap']);
    run('node', ['scripts/build/generate-sbom.mjs', '--platform=windows']);
    run(NPM_CMD, ['run', 'verify:prod']);
  } else {
    console.log('\n[3/6] 跳过本地构建 (--skip-build)');
  }

  // 4. 更新本地桌面快捷方式
  console.log('\n[4/6] 同步更新桌面快捷方式指向最新构建产物...');
  try {
    run('pwsh', [
      '-NoProfile',
      '-ExecutionPolicy',
      'Bypass',
      '-File',
      'scripts/ops/update-desktop-shortcut.ps1'
    ]);
  } catch (err) {
    console.warn('⚠️ 桌面快捷方式更新警告:', err.message);
  }

  // 5. Git 提交与打 Annotated Tag
  console.log('\n[5/6] 提交版本变更与发布台账...');
  run(GIT_CMD, ['add', '.']);
  const commitMsg = `chore(release): bump version to ${tagName} with complete artifacts`;
  run(GIT_CMD, ['commit', '-m', commitMsg], { shell: false });

  console.log(`\n🏷️ 创建带注释的 Git Tag: ${tagName}`);
  const tagMsg = `Release ${tagName}: automated production release`;
  run(GIT_CMD, ['tag', '-a', tagName, '-m', tagMsg], { shell: false });

  // 6. 推送到远端（触发 GitHub Actions 发布流水线构建 Windows + macOS + SBOM + SLSA 证明）
  if (!skipPush) {
    console.log('\n[6/6] 推送主干与 Tag 至 GitHub 远端仓库...');
    run(GIT_CMD, ['push', 'origin', 'main']);
    run(GIT_CMD, ['push', 'origin', tagName]);
  } else {
    console.log('\n[6/6] 跳过远端推送 (--skip-push)');
  }

  console.log('\n=================================================================');
  console.log(`🎉 生产级版本 ${tagName} 发布推进圆满完成！`);
  console.log('=================================================================');
}

main().catch((err) => {
  console.error('\n✖ [RELEASE FAILED]', err.message);
  process.exit(1);
});
