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

function parseArgs() {
  const args = process.argv.slice(2);
  let bumpType = 'patch';
  let explicitVer = null;
  let skipBuild = false;
  let skipPush = false;

  for (const arg of args) {
    if (arg === '--minor') bumpType = 'minor';
    else if (arg === '--major') bumpType = 'major';
    else if (arg === '--patch') bumpType = 'patch';
    else if (arg === '--skip-build') skipBuild = true;
    else if (arg === '--skip-push') skipPush = true;
    else if (arg.startsWith('--version=')) explicitVer = arg.slice(10);
    else if (arg.startsWith('--type=')) bumpType = arg.slice(7);
  }

  return { bumpType, explicitVer, skipBuild, skipPush };
}

async function main() {
  const { bumpType, explicitVer, skipBuild, skipPush } = parseArgs();

  console.log('=================================================================');
  console.log('🚀 [Google Account Manager] 一键全自动生产级发布推进器');
  console.log('=================================================================');

  // 1. 本地前置质量门禁审查
  console.log('\n[1/6] 执行发布前置测试全量回归...');
  run('npm', ['test']);
  run('cargo', [
    'test',
    '--no-default-features',
    '--manifest-path',
    'src-tauri/Cargo.toml',
    '--',
    '--quiet'
  ]);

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

  // 3. 生产级多平台构建与封装
  if (!skipBuild) {
    console.log('\n[3/6] 开始构建 Windows 全量生产制品...');
    run('node', ['scripts/build/build-platform.mjs', '--platform=windows']);
  } else {
    console.log('\n[3/6] 跳过本地构建 (--skip-build)');
  }

  // 4. 更新本地桌面快捷方式
  console.log('\n[4/6] 同步更新桌面快捷方式指向最新构建产物...');
  try {
    run('powershell', [
      '-ExecutionPolicy',
      'Bypass',
      '-File',
      'scripts/ops/update-desktop-shortcut.ps1'
    ]);
  } catch (err) {
    console.warn('⚠️ 桌面快捷方式更新警告:', err.message);
  }

  // 5. Git 提交与打 Tag
  console.log('\n[5/6] 提交版本变更与发布台账...');
  run('git', ['add', '.']);
  const commitMsg = `chore(release): bump version to ${tagName} with complete artifacts`;
  run('git', ['commit', '-m', commitMsg], { shell: false });

  console.log(`\n🏷️ 创建带注释的 Git Tag: ${tagName}`);
  const tagMsg = `Release ${tagName}: automated production release`;
  run('git', ['tag', '-a', tagName, '-m', tagMsg], { shell: false });

  // 6. 推送到远端
  if (!skipPush) {
    console.log('\n[6/6] 推送主干与 Tag 至 GitHub 远端仓库...');
    run('git', ['push', 'origin', 'main']);
    run('git', ['push', 'origin', tagName]);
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
