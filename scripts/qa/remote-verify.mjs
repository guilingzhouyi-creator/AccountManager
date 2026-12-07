#!/usr/bin/env node
/**
 * Module: Remote Linux Verification & Sync Runner
 * File Path: scripts/remote-verify.mjs
 * Architecture Role: Remote Verification & Cross-Platform CI Pipeline
 * Dependencies & Triggers:
 *   - Triggered via `npm run remote:sync`, `npm run remote:test`, or `npm run remote:verify`.
 *   - Connects to remote Linux runner via SSH (port 2222).
 * Responsibilities:
 *   - Synchronize sliced macOS source code to isolated remote workspace (`/data/workspace/google-account-manager`).
 *   - Run unit tests and cross-compilation checks under non-Windows POSIX environment.
 * Exit Semantics & Design Rationale:
 *   - Exit 0: Remote tests and cross-checks passed cleanly.
 *   - Human-Recoverable Operations Protocol:
 *     - Network/SSH Timeout: Re-tryable command with non-destructive rsync semantics.
 *   - Agent Quick Reference:
 *     - Remote host: `ibssh_jgzat7ocfg4cmtio5kha7mkj2m@ssh.instabox.sh:2222`
 */

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');

const SSH_USER = 'ibssh_jgzat7ocfg4cmtio5kha7mkj2m';
const SSH_HOST = 'ssh.instabox.sh';
const SSH_PORT = 2222;

// 规范化远端项目专属命名空间，杜绝与机器上其他项目产生任何目录或构建冲突
const REMOTE_PROJECT_ROOT = '/data/workspace/google-account-manager';
const REMOTE_DIR = `${REMOTE_PROJECT_ROOT}/source-macos`;
const REMOTE_RELEASE_DIR = `${REMOTE_PROJECT_ROOT}/dist-release/macos`;

function safeRun(cmd, args, options = {}) {
  const result = spawnSync(cmd, args, {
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

function runRemoteCommand(cmdStr) {
  console.log(`\n📡 [远程执行] ${cmdStr}`);
  return safeRun('ssh', ['-p', String(SSH_PORT), '-o', 'StrictHostKeyChecking=no', `${SSH_USER}@${SSH_HOST}`, cmdStr]);
}

function syncSource() {
  console.log(`\n========================================`);
  console.log(`🔄 开始同步切分后的 macOS 源码至远端 Linux...`);
  console.log(`目标机器: ${SSH_HOST}:${SSH_PORT}`);
  console.log(`远端目录: ${REMOTE_DIR}`);
  console.log(`========================================`);

  const macSourceDir = path.join(ROOT_DIR, 'dist-packages', 'source-macos');
  if (!fs.existsSync(macSourceDir)) {
    console.log(`⚠️ 未检测到切分源码，正在自动触发切分...`);
    safeRun(process.execPath, [path.join(__dirname, '..', 'build', 'slice-platform.mjs'), '--platform=macos']);
  }

  // 1. 创建远端目标目录
  console.log(`📁 1. 初始化远端工作目录...`);
  runRemoteCommand(`mkdir -p ${REMOTE_DIR}`);

  // 2. 打包并在远端解压
  console.log(`📦 2. 流式打包并传输源码...`);
  const archivePath = path.join(ROOT_DIR, 'dist-packages', 'source-macos.tar.gz');
  try {
    safeRun('tar', ['-czf', archivePath, '-C', macSourceDir, '.']);
    console.log(`  -> 本地压缩完成: source-macos.tar.gz`);

    console.log(`🚀 3. SCP 传输压缩包...`);
    safeRun('scp', ['-P', String(SSH_PORT), '-o', 'StrictHostKeyChecking=no', archivePath, `${SSH_USER}@${SSH_HOST}:${REMOTE_DIR}/source.tar.gz`]);

    console.log(`📂 4. 远端解压...`);
    runRemoteCommand(`cd ${REMOTE_DIR} && tar -xzf source.tar.gz && rm source.tar.gz`);
    console.log(`✅ 远端源码同步完成！`);
  } finally {
    if (fs.existsSync(archivePath)) {
      fs.unlinkSync(archivePath);
    }
  }
}

function runRemoteTests() {
  console.log(`\n========================================`);
  console.log(`🧪 在远端 Linux 执行多维度验证与测试套件...`);
  console.log(`========================================`);

  // 1. 测试基础 POSIX 架构与无 Win32 依赖的 Rust 单元测试
  console.log(`\n🦀 [1/3] 运行 Rust 核心引擎单元测试 (53 项单元测试)...`);
  runRemoteCommand(`cd ${REMOTE_DIR} && cargo test --no-default-features --manifest-path src-tauri/Cargo.toml`);

  // 2. 检查 aarch64-apple-darwin (Apple Silicon M1/M2/M3/M4) 架构类型与无错误编译
  console.log(`\n🍏 [2/3] 校验 aarch64-apple-darwin (Apple Silicon) 目标架构...`);
  runRemoteCommand(`cd ${REMOTE_DIR} && cargo check --bins --target aarch64-apple-darwin --manifest-path src-tauri/Cargo.toml --no-default-features`);

  // 3. 检查 x86_64-apple-darwin (Intel Mac) 架构类型与无错误编译
  console.log(`\n🖥️ [3/3] 校验 x86_64-apple-darwin (Intel Mac) 目标架构...`);
  runRemoteCommand(`cd ${REMOTE_DIR} && cargo check --bins --target x86_64-apple-darwin --manifest-path src-tauri/Cargo.toml --no-default-features`);

  console.log(`\n🎉 远端跨平台闭环测试 100% 全部通过！无任何 Windows 依赖泄露与类型错误。`);
}

function main() {
  const args = process.argv.slice(2);
  let action = 'all';

  for (const arg of args) {
    if (arg.startsWith('--action=')) {
      action = arg.split('=')[1].toLowerCase();
    } else if (arg === 'sync') {
      action = 'sync';
    } else if (arg === 'test') {
      action = 'test';
    } else if (arg === 'all') {
      action = 'all';
    }
  }

  if (action === 'sync') {
    syncSource();
  } else if (action === 'test') {
    runRemoteTests();
  } else {
    syncSource();
    runRemoteTests();
  }
}

main();

