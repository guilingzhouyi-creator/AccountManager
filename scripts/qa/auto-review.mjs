#!/usr/bin/env node
/**
 * Module: Auto Review Engine Runner & CI Audit Bridge
 * File Path: scripts/auto-review.mjs
 * Architecture Role: Developer Tooling & Static Analysis Gatekeeper
 * Dependencies & Triggers:
 *   - Invoked via `npm run review`, `npm run review:gate`, or VSCode tasks.
 *   - Spawns `auto-refactor` engine from VSCode extension workspace.
 * Responsibilities:
 *   - Auto-locate `auto-refactor` CLI across local and CI environments.
 *   - Apply `.auto-refactor/config.json` rules, comment standards, and security audits.
 *   - Support baseline ratcheting and granular severity enforcement.
 * Exit Semantics & Design Rationale:
 *   - Exit 0: All quality standards and review checks passed.
 *   - Exit non-zero: Blocking issues or analyzer errors detected.
 *   - Human-Recoverable Operations Protocol:
 *     - Missing Engine: Prints explicit resolution path (clone or specify `AUTO_REFACTOR_ENGINE`).
 *   - Agent Quick Reference:
 *     - Basic run: `node scripts/auto-review.mjs`
 *     - CI gate: `node scripts/auto-review.mjs --gate`
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const PROJECT_ROOT = path.resolve(__dirname, '..', '..');

function findEngineCli(explicit) {
  if (explicit && fs.existsSync(explicit)) {
    return path.resolve(explicit);
  }

  if (process.env.AUTO_REFACTOR_ENGINE) {
    const candidate = path.resolve(process.env.AUTO_REFACTOR_ENGINE);
    const cli = candidate.endsWith('.js') ? candidate : path.join(candidate, 'dist', 'index.js');
    if (fs.existsSync(cli)) return cli;
  }

  // Look in sibling vscode-extensions folder
  const candidates = [
    path.resolve(PROJECT_ROOT, '../vscode-extensions/auto-refactor/dist/index.js'),
    path.resolve(PROJECT_ROOT, '../../vscode-extensions/auto-refactor/dist/index.js'),
    path.resolve(PROJECT_ROOT, 'node_modules/auto-refactor/dist/index.js'),
    '/data/workspace/vscode-extensions/auto-refactor/dist/index.js',
  ];

  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }

  return null;
}

function parseCliArgs(argv) {
  const args = argv.slice(2);
  let explicitEngine = null;
  let isGate = false;
  let isStrict = false;
  let updateBaseline = false;
  let format = 'text';
  const extraArgs = [];

  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    switch (arg) {
      case '--gate':
        isGate = true;
        break;
      case '--strict':
        isStrict = true;
        break;
      case '--update-baseline':
        updateBaseline = true;
        break;
      case '--engine':
        explicitEngine = args[++i];
        break;
      case '--format':
        format = args[++i] || 'text';
        break;
      default:
        if (arg.startsWith('--engine=')) {
          explicitEngine = arg.slice(9);
        } else {
          extraArgs.push(arg);
        }
        break;
    }
  }

  return { explicitEngine, isGate, isStrict, updateBaseline, format, extraArgs };
}

async function main() {
  const { explicitEngine, isGate, isStrict, updateBaseline, format, extraArgs } = parseCliArgs(process.argv);
  const engineCli = findEngineCli(explicitEngine);

  if (!engineCli) {
    console.error('================================================================================');
    console.error('❌ [Auto Review] 未能定位到 VSCode 扩展工作区下的 auto-refactor 审查引擎！');
    console.error('建议排查步骤:');
    console.error('  1. 确认 ../vscode-extensions/auto-refactor 存在并已执行 npm run build');
    console.error('  2. 或设置环境变量: set AUTO_REFACTOR_ENGINE=<path-to-auto-refactor>');
    console.error('  3. 或通过命令行指定: node scripts/auto-review.mjs --engine <path>');
    console.error('================================================================================');
    process.exit(1);
  }

  const configPath = path.join(PROJECT_ROOT, '.auto-refactor', 'config.json');
  const baselinePath = path.join(PROJECT_ROOT, '.auto-refactor', 'baseline.json');

  const scanArgs = [
    'scan',
    '--root', PROJECT_ROOT,
    '--config', configPath,
    '--format', format,
  ];

  if (isGate) {
    scanArgs.push('--fail-on-severity', 'warning');
  }

  if (isStrict) {
    scanArgs.push('--comment-level', 'strict', '--security-level', 'full');
  }

  if (updateBaseline) {
    scanArgs.push('--update-baseline', baselinePath);
  } else if (fs.existsSync(baselinePath)) {
    scanArgs.push('--baseline', baselinePath);
  }

  scanArgs.push(...extraArgs);

  console.log(`[Auto Review] 🚀 启动工业级代码规范与架构审查系统...`);
  console.log(`[Auto Review] 引擎位置: ${engineCli}`);
  console.log(`[Auto Review] 配置文件: ${configPath}`);
  console.log(`[Auto Review] 运行参数: ${scanArgs.join(' ')}\n`);

  const proc = spawnSync(process.execPath, [engineCli, ...scanArgs], {
    stdio: 'inherit',
    cwd: PROJECT_ROOT,
    env: { ...process.env, FORCE_COLOR: '1' },
  });

  if (proc.error) {
    console.error(`[Auto Review] 进程执行异常: ${proc.error.message}`);
    process.exit(2);
  }

  process.exit(proc.status ?? 0);
}

main().catch((err) => {
  console.error('[Auto Review] 致命异常:', err);
  process.exit(1);
});
