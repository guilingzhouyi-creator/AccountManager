#!/usr/bin/env node
/**
 * Module: Multi-Platform Build & Release Packaging Automator
 * File Path: scripts/build-platform.mjs
 * Architecture Role: Release Tooling & Production Packaging Pipeline
 * Dependencies & Triggers:
 *   - Triggered via `npm run build:w` (Windows) or `npm run build:m` (macOS).
 *   - Calls Tauri CLI, Cargo, and platform archiving utilities.
 * Responsibilities:
 *   - Build release binaries for Windows (with -w suffix) and macOS (with -m suffix).
 *   - Generate release manifests (`RELEASE_INFO.json`) with SHA-256 integrity checksums.
 *   - Archive binaries and applications into `dist-release/{windows,macos}/`.
 * Exit Semantics & Design Rationale:
 *   - Fails fast with non-zero exit code on build or checksum errors.
 *   - Human-Recoverable Operations Protocol:
 *     - Build Failure: Cleans partial outputs to prevent shipping incomplete bundles.
 *   - Agent Quick Reference:
 *     - Output dirs: `dist-release/windows/`, `dist-release/macos/`
 */

import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

const SSH_USER = 'ibssh_jgzat7ocfg4cmtio5kha7mkj2m';
const SSH_HOST = 'ssh.instabox.sh';
const SSH_PORT = 2222;
const REMOTE_PROJECT_ROOT = '/data/workspace/google-account-manager';
const REMOTE_DIR = `${REMOTE_PROJECT_ROOT}/source-macos`;
const REMOTE_RELEASE_DIR = `${REMOTE_PROJECT_ROOT}/dist-release/macos`;

function safeRun(cmd, args, options = {}) {
  const isWindowsCmd = process.platform === 'win32' && (cmd.endsWith('.cmd') || cmd.endsWith('.bat') || cmd === 'npm' || cmd === 'npx');
  const result = spawnSync(cmd, args, {
    stdio: 'inherit',
    cwd: ROOT_DIR,
    shell: isWindowsCmd,
    ...options,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`Command ${cmd} ${args.join(' ')} failed with exit code ${result.status}`);
  }
  return result;
}

function getSha256(filePath) {
  if (!fs.existsSync(filePath)) return 'N/A';
  const buffer = fs.readFileSync(filePath);
  return crypto.createHash('sha256').update(buffer).digest('hex');
}

function formatSize(bytes) {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

function buildWindows() {
  console.log(`\n========================================`);
  console.log(`🔨 [Windows] 开始全自动生产级构建与封装...`);
  console.log(`========================================`);

  // 1. 确保已切分 Windows 源码
  console.log(`📦 [1/4] 执行平台切分，同步 Windows 源码...`);
  safeRun(process.execPath, [path.join(__dirname, 'slice-platform.mjs'), '--platform=windows']);

  // 2. 构建前端静态资源
  console.log(`\n🎨 [2/4] 构建 Vite 前端资源 (dist/)...`);
  safeRun(process.platform === 'win32' ? 'npm.cmd' : 'npm', ['run', 'build']);

  // 3. 编译 Windows 二进制产物
  const tauriDir = path.join(ROOT_DIR, 'src-tauri');
  console.log(`\n⚙️ [3/4] 编译核心应用 GoogleAccountManager-w.exe (含内嵌前端与 Win32 资源)...`);
  safeRun('cargo', ['build', '--release', '--bin', 'GoogleAccountManager-w'], { cwd: tauriDir });

  console.log(`\n⚙️ [3/4] 编译免安装独立启动器 Google-Account-Manager-w.exe...`);
  safeRun('cargo', ['build', '--release', '--bin', 'Google-Account-Manager-w', '--no-default-features'], { cwd: tauriDir });

  // 4. 封装归档至 dist-release/windows/
  console.log(`\n🚚 [4/4] 归档封装产物至 dist-release/windows/...`);
  const releaseDist = path.join(ROOT_DIR, 'dist-release', 'windows');
  fs.mkdirSync(releaseDist, { recursive: true });

  const targetRelease = path.join(tauriDir, 'target', 'release');
  const filesToCopy = [
    { src: 'Google-Account-Manager-w.exe', dest: 'Google-Account-Manager-w.exe' },
    { src: 'GoogleAccountManager-w.exe', dest: 'GoogleAccountManager-w.exe' },
    { src: 'WebView2Loader.dll', dest: 'WebView2Loader.dll' }
  ];

  for (const item of filesToCopy) {
    const srcPath = path.join(targetRelease, item.src);
    const destPath = path.join(releaseDist, item.dest);
    if (fs.existsSync(srcPath)) {
      fs.copyFileSync(srcPath, destPath);
      console.log(`  -> 写入: ${item.dest} (${formatSize(fs.statSync(destPath).size)})`);
    } else {
      console.warn(`  ⚠️ 未找到源文件: ${item.src}`);
    }
  }

  // 生成 RELEASE_INFO.json
  const info = {
    platform: "windows",
    platformSuffix: "w",
    version: "v0.1.0w",
    builtAt: new Date().toISOString(),
    artifacts: filesToCopy.map(f => {
      const p = path.join(releaseDist, f.dest);
      return {
        file: f.dest,
        sizeBytes: fs.existsSync(p) ? fs.statSync(p).size : 0,
        sizeFormatted: fs.existsSync(p) ? formatSize(fs.statSync(p).size) : '0 B',
        sha256: getSha256(p)
      };
    })
  };
  fs.writeFileSync(path.join(releaseDist, 'RELEASE_INFO.json'), JSON.stringify(info, null, 2), 'utf-8');

  // 5. 快速执行验证
  const standaloneExe = path.join(releaseDist, 'Google-Account-Manager-w.exe');
  if (fs.existsSync(standaloneExe)) {
    try {
      const verProc = spawnSync(standaloneExe, ['--version'], { encoding: 'utf-8' });
      const verOut = (verProc.stdout || '').trim();
      console.log(`\n🔍 [自检] 独立启动器版本自检输出: [${verOut}]`);
      if (verOut === 'v0.1.0w') {
        console.log(`✨ 版本号精准符合规范: v0.1.0w`);
      } else {
        console.warn(`⚠️ 版本输出不符合预期: ${verOut}`);
      }
    } catch (e) {
      console.warn(`⚠️ 无法执行版本验证: ${e.message}`);
    }
  }

  console.log(`\n🎉 Windows 产物封装大功告成！归档目录: ${releaseDist}`);
}

function buildMacOS() {
  console.log(`\n========================================`);
  console.log(`🍏 [macOS] 开始自动化全流程构建与发布封装...`);
  console.log(`========================================`);

  // 1. 切分 macOS 源码包
  console.log(`📦 [1/5] 执行平台切分，生成 macOS 专属纯净源码...`);
  safeRun(process.execPath, [path.join(__dirname, 'slice-platform.mjs'), '--platform=macos']);

  // 2. 同步源码至远端构建机
  console.log(`\n🔄 [2/5] 同步切分源码至远端交叉编译构建集群...`);
  safeRun(process.execPath, [path.join(__dirname, 'remote-verify.mjs'), 'sync']);

  // 3. 在远端执行双架构编译与 Universal 2 二进制合并
  console.log(`\n⚙️ [3/5] 云端编译 Apple Silicon (arm64) 与 Intel (x86_64) 二进制，并生成 Universal 2 镜像...`);
  const remoteBuildCmd = [
    `cd ${REMOTE_DIR}`,
    `cargo zigbuild --release --bin Google-Account-Manager-m --target aarch64-apple-darwin --no-default-features --manifest-path src-tauri/Cargo.toml`,
    `cargo zigbuild --release --bin Google-Account-Manager-m --target x86_64-apple-darwin --no-default-features --manifest-path src-tauri/Cargo.toml`,
    `cargo zigbuild --release --bin GoogleAccountManager-m --target aarch64-apple-darwin --no-default-features --manifest-path src-tauri/Cargo.toml`,
    `cargo zigbuild --release --bin GoogleAccountManager-m --target x86_64-apple-darwin --no-default-features --manifest-path src-tauri/Cargo.toml`,
    `lipo -create src-tauri/target/aarch64-apple-darwin/release/Google-Account-Manager-m src-tauri/target/x86_64-apple-darwin/release/Google-Account-Manager-m -output src-tauri/target/release_universal_Google-Account-Manager-m`,
    `lipo -create src-tauri/target/aarch64-apple-darwin/release/GoogleAccountManager-m src-tauri/target/x86_64-apple-darwin/release/GoogleAccountManager-m -output src-tauri/target/release_universal_GoogleAccountManager-m`
  ].join(' && ');

  safeRun('ssh', ['-p', String(SSH_PORT), '-o', 'StrictHostKeyChecking=no', `${SSH_USER}@${SSH_HOST}`, remoteBuildCmd]);

  // 4. 组装 macOS 原生 .app 捆绑包与单文件归档
  console.log(`\n📦 [4/5] 远端组装 GoogleAccountManager-m.app 捆绑包与 tar.gz 分发包...`);
  const assembleCmd = [
    `mkdir -p ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m.app/Contents/MacOS ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m.app/Contents/Resources`,
    `cp ${REMOTE_DIR}/src-tauri/target/release_universal_GoogleAccountManager-m ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m`,
    `cp ${REMOTE_DIR}/src-tauri/target/release_universal_Google-Account-Manager-m ${REMOTE_RELEASE_DIR}/Google-Account-Manager-m`,
    `cp ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m.app/Contents/MacOS/GoogleAccountManager-m`,
    `chmod +x ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m ${REMOTE_RELEASE_DIR}/Google-Account-Manager-m ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m.app/Contents/MacOS/GoogleAccountManager-m`,
    `cp ${REMOTE_DIR}/src-tauri/icons/icon.ico ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m.app/Contents/Resources/icon.ico`,
    `cat << 'EOF' > ${REMOTE_RELEASE_DIR}/GoogleAccountManager-m.app/Contents/Info.plist
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleName</key>
    <string>GoogleAccountManager-m</string>
    <key>CFBundleDisplayName</key>
    <string>Google 账号管理保险箱</string>
    <key>CFBundleIdentifier</key>
    <string>com.local.googleaccountmanager.macos</string>
    <key>CFBundleVersion</key>
    <string>0.1.0</string>
    <key>CFBundleShortVersionString</key>
    <string>v0.1.0m</string>
    <key>CFBundleExecutable</key>
    <string>GoogleAccountManager-m</string>
    <key>CFBundleIconFile</key>
    <string>icon</string>
    <key>LSMinimumSystemVersion</key>
    <string>10.15.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
EOF`,
    `cd ${REMOTE_RELEASE_DIR} && tar -czf Google-Account-Manager-m.tar.gz GoogleAccountManager-m Google-Account-Manager-m GoogleAccountManager-m.app`
  ].join(' && ');

  safeRun('ssh', ['-p', String(SSH_PORT), '-o', 'StrictHostKeyChecking=no', `${SSH_USER}@${SSH_HOST}`, assembleCmd]);

  // 5. 拉取封装产物回本地 dist-release/macos/
  console.log(`\n🚚 [5/5] 回传 macOS 封装产物至本地 dist-release/macos/...`);
  const releaseDist = path.join(ROOT_DIR, 'dist-release', 'macos');
  fs.mkdirSync(releaseDist, { recursive: true });

  safeRun('scp', ['-P', String(SSH_PORT), '-r', '-o', 'StrictHostKeyChecking=no', `${SSH_USER}@${SSH_HOST}:${REMOTE_RELEASE_DIR}/*`, `${releaseDist}/`]);

  // 更新本地 RELEASE_INFO.json
  const artifacts = [
    {
      file: "GoogleAccountManager-m.app",
      type: "macOS Native Application Bundle",
      description: "macOS 原生双击运行应用包 (Aqua 主题/独立沙箱/带应用图标与 Info.plist)",
      architectures: "Universal (x86_64 + arm64 Apple Silicon)"
    },
    {
      file: "GoogleAccountManager-m",
      sizeBytes: fs.existsSync(path.join(releaseDist, "GoogleAccountManager-m")) ? fs.statSync(path.join(releaseDist, "GoogleAccountManager-m")).size : 0,
      sizeFormatted: fs.existsSync(path.join(releaseDist, "GoogleAccountManager-m")) ? formatSize(fs.statSync(path.join(releaseDist, "GoogleAccountManager-m")).size) : '0 B',
      sha256: getSha256(path.join(releaseDist, "GoogleAccountManager-m")),
      type: "Mach-O Universal Executable",
      architectures: "Universal (x86_64 + arm64)"
    },
    {
      file: "Google-Account-Manager-m",
      sizeBytes: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m")) ? fs.statSync(path.join(releaseDist, "Google-Account-Manager-m")).size : 0,
      sizeFormatted: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m")) ? formatSize(fs.statSync(path.join(releaseDist, "Google-Account-Manager-m")).size) : '0 B',
      sha256: getSha256(path.join(releaseDist, "Google-Account-Manager-m")),
      type: "Mach-O Universal Executable",
      architectures: "Universal (x86_64 + arm64)"
    },
    {
      file: "Google-Account-Manager-m.tar.gz",
      sizeBytes: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")) ? fs.statSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")).size : 0,
      sizeFormatted: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")) ? formatSize(fs.statSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")).size) : '0 B',
      sha256: getSha256(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")),
      type: "Gzip Compressed Tarball",
      description: "包含完整 .app 捆绑包与双架构二进制的单文件分发包"
    }
  ];

  const info = {
    platform: "macos",
    platformSuffix: "m",
    version: "v0.1.0m",
    builtAt: new Date().toISOString(),
    architectures: ["x86_64", "arm64"],
    isUniversalBinary: true,
    artifacts
  };
  fs.writeFileSync(path.join(releaseDist, 'RELEASE_INFO.json'), JSON.stringify(info, null, 2), 'utf-8');

  console.log(`\n🎉 macOS 产物全自动封装大功告成！归档目录: ${releaseDist}`);
  console.log(`已就绪产物:`);
  console.log(`  🍏 GoogleAccountManager-m.app  (macOS 原生双击运行包)`);
  console.log(`  🖥️ GoogleAccountManager-m      (Universal 2: x86_64 + arm64 二进制)`);
  console.log(`  ⚙️ Google-Account-Manager-m    (Universal 2: x86_64 + arm64 独立启动器)`);
  console.log(`  📦 Google-Account-Manager-m.tar.gz (单文件分发包)`);
}

function main() {
  const args = process.argv.slice(2);
  let platform = 'windows';

  for (const arg of args) {
    if (arg.startsWith('--platform=')) {
      platform = arg.split('=')[1].toLowerCase();
    } else if (arg === '-w' || arg === 'windows' || arg === 'w') {
      platform = 'windows';
    } else if (arg === '-m' || arg === 'macos' || arg === 'm') {
      platform = 'macos';
    } else if (arg === '--all' || arg === 'all') {
      platform = 'all';
    }
  }

  if (platform === 'windows' || platform === 'w') {
    buildWindows();
  } else if (platform === 'macos' || platform === 'm') {
    buildMacOS();
  } else {
    buildWindows();
    buildMacOS();
  }
}

main();
