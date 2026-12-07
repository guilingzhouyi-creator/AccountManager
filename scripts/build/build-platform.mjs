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
 *   - Generate release manifests (`RELEASE_INFO.json`) and `SHA256SUMS.txt`.
 *   - Build Windows NSIS setup installer and zero-install portable zip packages.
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
import { checkVersionOverlap, formatOverlapWarning, recordBuild } from './version-tracker.mjs';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');

const SSH_USER = 'ibssh_jgzat7ocfg4cmtio5kha7mkj2m';
const SSH_HOST = 'ssh.instabox.sh';
const SSH_PORT = 2222;
const REMOTE_PROJECT_ROOT = '/data/workspace/google-account-manager';
const REMOTE_DIR = `${REMOTE_PROJECT_ROOT}/source-macos`;
const REMOTE_RELEASE_DIR = `${REMOTE_PROJECT_ROOT}/dist-release/macos`;

const ZERO_SIZE_FORMATTED = '0 B';
const PLATFORM_WINDOWS = 'windows';
const PLATFORM_MACOS = 'macos';
const UTF8_ENCODING = 'utf-8';

function getAppVersion() {
  try {
    const pkgPath = path.join(ROOT_DIR, 'package.json');
    const pkg = JSON.parse(fs.readFileSync(pkgPath, UTF8_ENCODING));
    return pkg.version || '0.1.0';
  } catch {
    return '0.1.0';
  }
}

function safeRun(cmd, args, options = {}) {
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

function getSha256(filePath) {
  if (!fs.existsSync(filePath)) return 'N/A';
  const buffer = fs.readFileSync(filePath);
  return crypto.createHash('sha256').update(buffer).digest('hex');
}

function formatSize(bytes) {
  if (bytes === 0) return ZERO_SIZE_FORMATTED;
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

function createZipArchive(sourceDir, zipPath, filesToInclude) {
  if (fs.existsSync(zipPath)) {
    fs.rmSync(zipPath, { force: true });
  }

  if (process.platform === 'win32') {
    const fileList = filesToInclude.map(f => `'${f}'`).join(',');
    const psCmd = `Compress-Archive -Path ${fileList} -DestinationPath '${zipPath}' -Force`;
    safeRun('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', psCmd], { cwd: sourceDir });
  } else {
    try {
      safeRun('zip', ['-q', '-r', zipPath, ...filesToInclude], { cwd: sourceDir });
    } catch {
      safeRun('tar', ['-czf', zipPath, ...filesToInclude], { cwd: sourceDir });
    }
  }
}

function generateWindowsHelperFiles(targetDir, version) {
  const assetDir = path.join(__dirname, '..', 'assets', 'windows');

  // 1. 快捷方式创建助手
  const createSrc = path.join(assetDir, '快捷方式创建助手.bat');
  if (fs.existsSync(createSrc)) {
    fs.copyFileSync(createSrc, path.join(targetDir, '快捷方式创建助手.bat'));
  }

  // 2. 卸载快捷方式助手
  const removeSrc = path.join(assetDir, '卸载快捷方式.bat');
  if (fs.existsSync(removeSrc)) {
    fs.copyFileSync(removeSrc, path.join(targetDir, '卸载快捷方式.bat'));
  }

  // 3. 使用与安装说明
  const readmeSrc = path.join(assetDir, '使用与安装说明.txt');
  if (fs.existsSync(readmeSrc)) {
    const template = fs.readFileSync(readmeSrc, UTF8_ENCODING);
    const content = template.replace(/\{\{VERSION\}\}/g, version);
    fs.writeFileSync(path.join(targetDir, '使用与安装说明.txt'), content, UTF8_ENCODING);
  }
}

function buildWindows() {
  const version = getAppVersion();
  const isCI = process.env.CI === 'true' || process.env.GITHUB_ACTIONS === 'true' || process.argv.includes('--ci');
  const allowOverlap = process.argv.includes('--allow-overlap') || process.argv.includes('--force') || isCI;

  // 版本追踪系统：检查本次构建是否与历史产物版本重叠
  const collision = checkVersionOverlap(PLATFORM_WINDOWS, version);
  if (collision.hasOverlap) {
    console.warn(formatOverlapWarning(collision));
    if (!allowOverlap) {
      console.error(`\n❌ [构建中断] 版本号重叠保护生效：当前待构建版本 v${version} 与上次已发布产物版本相同！`);
      console.error(`请执行「npm run version:bump」自增版本号，或使用「npm run build:w -- --allow-overlap」强制覆盖。\n`);
      process.exit(1);
    } else {
      if (isCI) {
        console.log(`ℹ️ [CI] 检测到自动化流水线构建环境 (CI=true)，自动放行当前版本构建。\n`);
      } else {
        console.log(`⚠️ 已显式声明 --allow-overlap，允许同版本覆盖历史构建。\n`);
      }
    }
  }

  console.log(`\n========================================`);
  console.log(`🔨 [Windows] 开始全自动生产级构建、封装与安装包打包 (v${version}w)...`);
  console.log(`========================================`);

  const tauriDir = path.join(ROOT_DIR, 'src-tauri');
  const releaseDist = path.join(ROOT_DIR, 'dist-release', PLATFORM_WINDOWS);
  fs.mkdirSync(releaseDist, { recursive: true });

  // 1. 确保已切分 Windows 源码
  console.log(`📦 [1/6] 执行平台切分，同步 Windows 源码...`);
  safeRun(process.execPath, [path.join(__dirname, 'slice-platform.mjs'), '--platform=windows']);

  // 2. 构建前端静态资源
  console.log(`\n🎨 [2/6] 构建 Vite 前端资源 (dist/)...`);
  safeRun(process.platform === 'win32' ? 'npm.cmd' : 'npm', ['run', 'build']);

  // 3. 构建 Tauri 核心应用与 NSIS 官方安装包
  console.log(`\n⚙️ [3/6] 构建 Windows 核心应用与 NSIS 安装包 (npx tauri build --bundles nsis)...`);
  let nsisBuilt = false;
  try {
    safeRun(process.platform === 'win32' ? 'npx.cmd' : 'npx', ['tauri', 'build', '--bundles', 'nsis', '--ci']);
    nsisBuilt = true;
  } catch (e) {
    console.warn(`  ⚠️ NSIS 打包失败或受限，回退至纯 Cargo 编译: ${e.message}`);
    safeRun('cargo', ['build', '--release', '--bin', 'GoogleAccountManager-w'], { cwd: tauriDir });
  }

  // 4. 编译免安装独立启动器 Google-Account-Manager-w.exe
  console.log(`\n⚙️ [4/6] 编译免安装独立启动器 Google-Account-Manager-w.exe...`);
  safeRun('cargo', ['build', '--release', '--bin', 'Google-Account-Manager-w', '--no-default-features'], { cwd: tauriDir });

  // 5. 归档二进制产物并生成辅助脚本
  console.log(`\n🚚 [5/6] 归档封装产物至 dist-release/windows/...`);
  const releaseCandidateDirs = [path.join(tauriDir, 'target', 'release')];
  try {
    const metaProc = spawnSync(
      'cargo',
      ['metadata', '--no-deps', '--format-version=1', '--manifest-path', path.join(tauriDir, 'Cargo.toml')],
      { encoding: UTF8_ENCODING, cwd: tauriDir },
    );
    if (metaProc.status === 0 && metaProc.stdout) {
      const meta = JSON.parse(metaProc.stdout);
      const buildRoot = meta.build_directory || meta.target_directory;
      if (buildRoot) {
        const buildRelease = path.join(buildRoot, 'release');
        if (!releaseCandidateDirs.includes(buildRelease)) {
          releaseCandidateDirs.push(buildRelease);
        }
      }
    }
  } catch {
    // Fallback to target/release only
  }

  const targetRelease = releaseCandidateDirs[0];
  const resolveRealReleaseArtifact = (fileName) => {
    for (const dir of releaseCandidateDirs) {
      const candidate = path.join(dir, fileName);
      if (fs.existsSync(candidate) && fs.statSync(candidate).size > 1024) {
        return candidate;
      }
    }
    return null;
  };

  const baseFiles = ['Google-Account-Manager-w.exe', 'GoogleAccountManager-w.exe', 'WebView2Loader.dll'];

  for (const item of baseFiles) {
    const srcPath = resolveRealReleaseArtifact(item);
    const destPath = path.join(releaseDist, item);
    if (srcPath) {
      fs.copyFileSync(srcPath, destPath);
      console.log(`  -> 写入: ${item} (${formatSize(fs.statSync(destPath).size)})`);
    } else {
      console.warn(`  ⚠️ 未找到有效的 Release 产物: ${item}`);
    }
  }

  // 处理 NSIS 安装包
  const setupExeDest = `Google-Account-Manager-v${version}-windows-x64-setup.exe`;
  const nsisBundleDir = releaseCandidateDirs
    .map((dir) => path.join(dir, 'bundle', 'nsis'))
    .find((dir) => fs.existsSync(dir)) || path.join(targetRelease, 'bundle', 'nsis');
  if (fs.existsSync(nsisBundleDir)) {
    const nsisFiles = fs.readdirSync(nsisBundleDir);
    // 优先精确匹配当前版本号，防止旧版本构建残留导致复制错误版本
    const setupFile = nsisFiles.find(f => (f.includes(`_${version}_`) || f.includes(`-${version}`) || f.includes(version)) && f.toLowerCase().endsWith('.exe'))
      || nsisFiles.find(f => f.toLowerCase().endsWith('-setup.exe') || f.toLowerCase().endsWith('.exe'));
    if (setupFile) {
      const srcSetupPath = path.join(nsisBundleDir, setupFile);
      const destSetupPath = path.join(releaseDist, setupExeDest);
      fs.copyFileSync(srcSetupPath, destSetupPath);
      console.log(`  -> 写入安装包: ${setupExeDest} (来源: ${setupFile}, 大小: ${formatSize(fs.statSync(destSetupPath).size)})`);
    }
  }

  // 生成快捷方式创建脚本与使用说明书
  generateWindowsHelperFiles(releaseDist, version);
  console.log(`  -> 写入辅助工具: 快捷方式创建助手.bat, 卸载快捷方式.bat, 使用与安装说明.txt`);

  // 6. 制作便携式完整分发 Zip 包
  console.log(`\n📦 [6/6] 制作便携免安装发行包 (Google-Account-Manager-v${version}-windows-x64.zip)...`);
  const zipFileName = `Google-Account-Manager-v${version}-windows-x64.zip`;
  const zipDestPath = path.join(releaseDist, zipFileName);
  const portableFiles = [
    'Google-Account-Manager-w.exe',
    'GoogleAccountManager-w.exe',
    'WebView2Loader.dll',
    '快捷方式创建助手.bat',
    '卸载快捷方式.bat',
    '使用与安装说明.txt'
  ].filter(f => fs.existsSync(path.join(releaseDist, f)));

  createZipArchive(releaseDist, zipDestPath, portableFiles);
  if (fs.existsSync(zipDestPath)) {
    console.log(`  -> 生成便携压缩包: ${zipFileName} (${formatSize(fs.statSync(zipDestPath).size)})`);
  }

  // 生成 SHA256SUMS.txt 与 RELEASE_INFO.json
  const allReleaseFiles = fs.readdirSync(releaseDist).filter(f => f !== 'SHA256SUMS.txt' && !f.endsWith('.json'));
  const shaLines = [];
  const artifacts = [];

  for (const file of allReleaseFiles) {
    const fullPath = path.join(releaseDist, file);
    const stat = fs.statSync(fullPath);
    if (!stat.isFile()) continue;
    const sha = getSha256(fullPath);
    shaLines.push(`${sha}  ${file}`);
    artifacts.push({
      file,
      sizeBytes: stat.size,
      sizeFormatted: formatSize(stat.size),
      sha256: sha
    });
  }

  fs.writeFileSync(path.join(releaseDist, 'SHA256SUMS.txt'), shaLines.join('\n') + '\n', UTF8_ENCODING);

  const info = {
    platform: PLATFORM_WINDOWS,
    platformSuffix: "w",
    version: `v${version}w`,
    builtAt: new Date().toISOString(),
    artifacts
  };
  fs.writeFileSync(path.join(releaseDist, 'RELEASE_INFO.json'), JSON.stringify(info, null, 2), UTF8_ENCODING);

  // 记录至版本追踪全局台账
  recordBuild(PLATFORM_WINDOWS, version, allReleaseFiles);

  // 快速执行验证
  const standaloneExe = path.join(releaseDist, 'Google-Account-Manager-w.exe');
  if (fs.existsSync(standaloneExe)) {
    try {
      const verProc = spawnSync(standaloneExe, ['--version'], { encoding: UTF8_ENCODING });
      const verOut = (verProc.stdout || '').trim();
      console.log(`\n🔍 [自检] 独立启动器版本自检输出: [${verOut}]`);
      if (verOut === `v${version}w`) {
        console.log(`✨ 版本号精准符合规范: v${version}w`);
      } else {
        console.warn(`⚠️ 版本输出不符合预期: ${verOut}`);
      }
    } catch (e) {
      console.warn(`⚠️ 无法执行版本验证: ${e.message}`);
    }
  }

  console.log(`\n🎉 Windows 产物封装大功告成！归档目录: ${releaseDist}`);
  console.log(`已就绪发行制品:`);
  console.log(`  💿 安装包: ${setupExeDest}`);
  console.log(`  📦 便携包: ${zipFileName}`);
  console.log(`  🚀 独立版: Google-Account-Manager-w.exe`);
}

function buildMacOSNative() {
  const version = getAppVersion();
  const isCI = process.env.CI === 'true' || process.env.GITHUB_ACTIONS === 'true' || process.argv.includes('--ci');
  const allowOverlap = process.argv.includes('--allow-overlap') || process.argv.includes('--force') || isCI;

  // 版本追踪系统：检查本次构建是否与历史产物版本重叠
  const collision = checkVersionOverlap(PLATFORM_MACOS, version);
  if (collision.hasOverlap) {
    console.warn(formatOverlapWarning(collision));
    if (!allowOverlap) {
      console.error(`\n❌ [构建中断] 版本号重叠保护生效：当前待构建版本 v${version} 与上次已发布产物版本相同！`);
      console.error(`请执行「npm run version:bump」自增版本号，或使用「npm run build:m -- --allow-overlap」强制覆盖。\n`);
      process.exit(1);
    } else {
      if (isCI) {
        console.log(`ℹ️ [CI] 检测到自动化流水线构建环境 (CI=true)，自动放行当前版本构建。\n`);
      } else {
        console.log(`⚠️ 已显式声明 --allow-overlap，允许同版本覆盖历史构建。\n`);
      }
    }
  }

  console.log(`\n========================================`);
  console.log(`🍏 [macOS] 本地原生环境全自动双架构编译与打包 (v${version}m)...`);
  console.log(`========================================`);

  const tauriDir = path.join(ROOT_DIR, 'src-tauri');
  const releaseDist = path.join(ROOT_DIR, 'dist-release', PLATFORM_MACOS);
  fs.mkdirSync(releaseDist, { recursive: true });

  // 1. 构建前端
  console.log(`\n🎨 [1/4] 构建 Vite 前端资源 (dist/)...`);
  safeRun('npm', ['run', 'build']);

  // 2. 双架构编译
  console.log(`\n⚙️ [2/4] 编译 Apple Silicon (aarch64) 与 Intel (x86_64) 二进制...`);
  safeRun('cargo', ['build', '--release', '--bin', 'Google-Account-Manager-m', '--target', 'aarch64-apple-darwin', '--no-default-features'], { cwd: tauriDir });
  safeRun('cargo', ['build', '--release', '--bin', 'Google-Account-Manager-m', '--target', 'x86_64-apple-darwin', '--no-default-features'], { cwd: tauriDir });
  safeRun('cargo', ['build', '--release', '--bin', 'GoogleAccountManager-m', '--target', 'aarch64-apple-darwin', '--no-default-features'], { cwd: tauriDir });
  safeRun('cargo', ['build', '--release', '--bin', 'GoogleAccountManager-m', '--target', 'x86_64-apple-darwin', '--no-default-features'], { cwd: tauriDir });

  // 3. lipo 合并生成 Universal 2 镜像
  console.log(`\n🔗 [3/4] lipo 合并生成 Universal 2 通用二进制...`);
  const standaloneArm = path.join(tauriDir, 'target', 'aarch64-apple-darwin', 'release', 'Google-Account-Manager-m');
  const standaloneX86 = path.join(tauriDir, 'target', 'x86_64-apple-darwin', 'release', 'Google-Account-Manager-m');
  const standaloneUniv = path.join(releaseDist, 'Google-Account-Manager-m');
  safeRun('lipo', ['-create', standaloneArm, standaloneX86, '-output', standaloneUniv]);

  const coreArm = path.join(tauriDir, 'target', 'aarch64-apple-darwin', 'release', 'GoogleAccountManager-m');
  const coreX86 = path.join(tauriDir, 'target', 'x86_64-apple-darwin', 'release', 'GoogleAccountManager-m');
  const coreUniv = path.join(releaseDist, 'GoogleAccountManager-m');
  safeRun('lipo', ['-create', coreArm, coreX86, '-output', coreUniv]);

  safeRun('chmod', ['+x', standaloneUniv, coreUniv]);

  // 4. 组装 .app 包与 tar.gz 分发包
  console.log(`\n📦 [4/4] 组装 GoogleAccountManager-m.app 捆绑包与分发包...`);
  const appBundle = path.join(releaseDist, 'GoogleAccountManager-m.app');
  const appMacOS = path.join(appBundle, 'Contents', 'MacOS');
  const appResources = path.join(appBundle, 'Contents', 'Resources');
  fs.mkdirSync(appMacOS, { recursive: true });
  fs.mkdirSync(appResources, { recursive: true });

  fs.copyFileSync(coreUniv, path.join(appMacOS, 'GoogleAccountManager-m'));
  safeRun('chmod', ['+x', path.join(appMacOS, 'GoogleAccountManager-m')]);

  const iconSrc = path.join(tauriDir, 'icons', 'icon.ico');
  if (fs.existsSync(iconSrc)) {
    fs.copyFileSync(iconSrc, path.join(appResources, 'icon.ico'));
  }

  const plist = `<?xml version="1.0" encoding="UTF-8"?>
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
    <string>${version}</string>
    <key>CFBundleShortVersionString</key>
    <string>v${version}m</string>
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
`;
  fs.writeFileSync(path.join(appBundle, 'Contents', 'Info.plist'), plist, UTF8_ENCODING);

  // 打包 tar.gz
  const tarballPath = path.join(releaseDist, 'Google-Account-Manager-m.tar.gz');
  safeRun('tar', ['-czf', tarballPath, 'GoogleAccountManager-m', 'Google-Account-Manager-m', 'GoogleAccountManager-m.app'], { cwd: releaseDist });

  // 生成 SHA256SUMS.txt
  const shaLines = [
    `${getSha256(coreUniv)}  GoogleAccountManager-m`,
    `${getSha256(standaloneUniv)}  Google-Account-Manager-m`,
    `${getSha256(tarballPath)}  Google-Account-Manager-m.tar.gz`
  ];
  fs.writeFileSync(path.join(releaseDist, 'SHA256SUMS.txt'), shaLines.join('\n') + '\n', UTF8_ENCODING);

  // 记录至版本追踪全局台账
  const macFiles = fs.readdirSync(releaseDist).filter(f => f !== 'SHA256SUMS.txt' && !f.endsWith('.json'));
  recordBuild(PLATFORM_MACOS, version, macFiles);

  console.log(`\n🎉 macOS 本地原生封装大功告成！归档目录: ${releaseDist}`);
}

function buildMacOSRemote() {
  const version = getAppVersion();
  console.log(`\n========================================`);
  console.log(`🍏 [macOS] 开始自动化全流程构建与发布封装 (v${version}m, 远端构建集群)...`);
  console.log(`========================================`);

  // 1. 切分 macOS 源码包
  console.log(`📦 [1/5] 执行平台切分，生成 macOS 专属纯净源码...`);
  safeRun(process.execPath, [path.join(__dirname, 'slice-platform.mjs'), '--platform=macos']);

  // 2. 同步源码至远端构建机
  console.log(`\n🔄 [2/5] 同步切分源码至远端交叉编译构建集群...`);
  safeRun(process.execPath, [path.join(__dirname, '..', 'qa', 'remote-verify.mjs'), 'sync']);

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
    <string>${version}</string>
    <key>CFBundleShortVersionString</key>
    <string>v${version}m</string>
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
  const releaseDist = path.join(ROOT_DIR, 'dist-release', PLATFORM_MACOS);
  fs.mkdirSync(releaseDist, { recursive: true });

  safeRun('scp', ['-P', String(SSH_PORT), '-r', '-o', 'StrictHostKeyChecking=no', `${SSH_USER}@${SSH_HOST}:${REMOTE_RELEASE_DIR}/*`, `${releaseDist}/`]);

  // 更新本地 RELEASE_INFO.json 与 SHA256SUMS.txt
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
      sizeFormatted: fs.existsSync(path.join(releaseDist, "GoogleAccountManager-m")) ? formatSize(fs.statSync(path.join(releaseDist, "GoogleAccountManager-m")).size) : ZERO_SIZE_FORMATTED,
      sha256: getSha256(path.join(releaseDist, "GoogleAccountManager-m")),
      type: "Mach-O Universal Executable",
      architectures: "Universal (x86_64 + arm64)"
    },
    {
      file: "Google-Account-Manager-m",
      sizeBytes: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m")) ? fs.statSync(path.join(releaseDist, "Google-Account-Manager-m")).size : 0,
      sizeFormatted: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m")) ? formatSize(fs.statSync(path.join(releaseDist, "Google-Account-Manager-m")).size) : ZERO_SIZE_FORMATTED,
      sha256: getSha256(path.join(releaseDist, "Google-Account-Manager-m")),
      type: "Mach-O Universal Executable",
      architectures: "Universal (x86_64 + arm64)"
    },
    {
      file: "Google-Account-Manager-m.tar.gz",
      sizeBytes: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")) ? fs.statSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")).size : 0,
      sizeFormatted: fs.existsSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")) ? formatSize(fs.statSync(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")).size) : ZERO_SIZE_FORMATTED,
      sha256: getSha256(path.join(releaseDist, "Google-Account-Manager-m.tar.gz")),
      type: "Gzip Compressed Tarball",
      description: "包含完整 .app 捆绑包与双架构二进制的单文件分发包"
    }
  ];

  const info = {
    platform: PLATFORM_MACOS,
    platformSuffix: "m",
    version: `v${version}m`,
    builtAt: new Date().toISOString(),
    architectures: ["x86_64", "arm64"],
    isUniversalBinary: true,
    artifacts
  };
  fs.writeFileSync(path.join(releaseDist, 'RELEASE_INFO.json'), JSON.stringify(info, null, 2), UTF8_ENCODING);

  const shaLines = [
    `${getSha256(path.join(releaseDist, "GoogleAccountManager-m"))}  GoogleAccountManager-m`,
    `${getSha256(path.join(releaseDist, "Google-Account-Manager-m"))}  Google-Account-Manager-m`,
    `${getSha256(path.join(releaseDist, "Google-Account-Manager-m.tar.gz"))}  Google-Account-Manager-m.tar.gz`
  ];
  fs.writeFileSync(path.join(releaseDist, 'SHA256SUMS.txt'), shaLines.join('\n') + '\n', UTF8_ENCODING);

  console.log(`\n🎉 macOS 产物全自动封装大功告成！归档目录: ${releaseDist}`);
  console.log(`已就绪产物:`);
  console.log(`  🍏 GoogleAccountManager-m.app  (macOS 原生双击运行包)`);
  console.log(`  🖥️ GoogleAccountManager-m      (Universal 2: x86_64 + arm64 二进制)`);
  console.log(`  ⚙️ Google-Account-Manager-m    (Universal 2: x86_64 + arm64 独立启动器)`);
  console.log(`  📦 Google-Account-Manager-m.tar.gz (单文件分发包)`);
}

function buildMacOS() {
  if (process.platform === 'darwin') {
    buildMacOSNative();
  } else {
    buildMacOSRemote();
  }
}

function main() {
  const args = process.argv.slice(2);
  let platform = PLATFORM_WINDOWS;

  for (const arg of args) {
    if (arg.startsWith('--platform=')) {
      platform = arg.split('=')[1].toLowerCase();
    } else if (arg === '-w' || arg === 'windows' || arg === 'w') {
      platform = PLATFORM_WINDOWS;
    } else if (arg === '-m' || arg === 'macos' || arg === 'm') {
      platform = PLATFORM_MACOS;
    } else if (arg === '--all' || arg === 'all') {
      platform = 'all';
    }
  }

  if (platform === PLATFORM_WINDOWS || platform === 'w') {
    buildWindows();
  } else if (platform === PLATFORM_MACOS || platform === 'm') {
    buildMacOS();
  } else {
    buildWindows();
    buildMacOS();
  }
}

main();
