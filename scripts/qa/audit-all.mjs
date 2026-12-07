#!/usr/bin/env node
/**
 * Module: Unified Full-Repository Quality Audit & Verification Dashboard
 * File Path: scripts/audit-all.mjs
 * Architecture Role: Cross-Platform Pre-Flight Quality Gatekeeper
 * Responsibilities:
 *   1. Execute frontend and TypeScript unit tests (41+ tests).
 *   2. Execute Rust core encryption and security unit tests (76+ tests).
 *   3. Verify Vite production asset bundling.
 *   4. Verify release ledger integrity and version collision status.
 *   5. Verify platform slicing isolation (Windows / macOS).
 *   6. Output standardized industrial audit matrix with timings.
 */

import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');

const isWindows = process.platform === 'win32';

function execute(cmd, args, options = {}) {
  const res = spawnSync(cmd, args, {
    stdio: 'inherit',
    cwd: ROOT_DIR,
    shell: isWindows,
    ...options,
  });
  return res.status === 0;
}

function parseCliArgs() {
  const args = process.argv.slice(2);
  const fast = args.includes('--fast') || args.includes('-f');
  const skipRust = args.includes('--skip-rust');
  return { fast, skipRust };
}

async function main() {
  const { fast, skipRust } = parseCliArgs();

  console.log('=================================================================');
  console.log('🔍 [Google Account Manager] 全仓一键工业级质量综合审计看板');
  console.log('=================================================================');

  const startTotal = Date.now();
  const summary = [];

  function recordStep(name, success, durationMs) {
    summary.push({ name, status: success ? 'PASS' : 'FAIL', durationMs });
  }

  // 1. 前端与算法单元测试
  console.log('\n▶ [1/5] 前端与算法单元测试 (npm test)...');
  const t1 = Date.now();
  const ok1 = execute('npm', ['test']);
  recordStep('前端与算法单元测试 (npm test)', ok1, Date.now() - t1);

  // 2. Rust 核心引擎安全与加密测试
  let ok2 = true;
  if (!skipRust) {
    console.log('\n▶ [2/5] Rust 核心测试 (cargo test)...');
    const t2 = Date.now();
    ok2 = execute('cargo', [
      'test',
      '--no-default-features',
      '--manifest-path',
      'src-tauri/Cargo.toml',
      '--',
      '--quiet',
    ]);
    recordStep('Rust 核心测试 (cargo test)', ok2, Date.now() - t2);
  } else {
    recordStep('Rust 核心测试 (cargo test) [跳过]', true, 0);
  }

  // 3. 前端 Vite 生产构建编译验证
  console.log('\n▶ [3/5] 前端生产资源构建编译 (vue-tsc && vite build)...');
  const t3 = Date.now();
  const ok3 = execute('npm', ['run', 'build']);
  recordStep('前端资源构建编译 (vue-tsc && vite build)', ok3, Date.now() - t3);

  // 4. 版本追踪与产物碰撞检测
  console.log('\n▶ [4/6] 版本号追踪与发布台账核验 (version-tracker)...');
  const t4 = Date.now();
  const ok4 = execute('node', ['scripts/build/version-tracker.mjs', 'check']);
  recordStep('版本号追踪与发布台账核验', ok4, Date.now() - t4);

  // 5. 文档契约与双语门面核验
  console.log('\n▶ [5/6] 双语文档与仓库门面契约核验 (docs:verify)...');
  const t5 = Date.now();
  const ok5 = execute('node', ['scripts/qa/docs-verify.mjs']);
  recordStep('双语文档与门面契约核验 (docs:verify)', ok5, Date.now() - t5);

  // 6. 平台切片编译校验
  let ok6 = true;
  if (!fast) {
    console.log('\n▶ [6/6] 平台切片隔离构建核验 (slice-platform)...');
    const t6 = Date.now();
    ok6 = execute('node', ['scripts/build/slice-platform.mjs', '--all']);
    recordStep('平台切片隔离构建核验', ok6, Date.now() - t6);
  } else {
    recordStep('平台切片隔离构建核验 [快速模式跳过]', true, 0);
  }

  const totalTime = Date.now() - startTotal;

  console.log('\n=================================================================');
  console.log(`📊 综合审计结果汇总 (总耗时: ${totalTime}ms):`);
  let failedCount = 0;
  for (const s of summary) {
    const symbol = s.status === 'PASS' ? '✔' : '✖';
    console.log(`  ${symbol} [${s.status}] ${s.name} - ${s.durationMs}ms`);
    if (s.status !== 'PASS') failedCount++;
  }
  console.log('=================================================================');

  if (failedCount === 0) {
    console.log('🎉 全仓质量门禁 100% 全部通过！工作区处于工业级可交付健康状态。\n');
    process.exit(0);
  } else {
    console.error(`✖ 存在 ${failedCount} 项审计未通过，请优先修复后再行提交或发布！\n`);
    process.exit(1);
  }
}

main().catch((err) => {
  console.error('Fatal audit failure:', err);
  process.exit(1);
});
