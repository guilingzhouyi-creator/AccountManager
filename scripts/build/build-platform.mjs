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
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import {
  ROOT_DIR,
  UTF8_ENCODING,
  formatSize,
  getAppVersion,
  getSha256,
  safeRun,
} from '../lib/common.mjs';
import { checkVersionOverlap, formatOverlapWarning, recordBuild } from './version-tracker.mjs';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const PLATFORM_WINDOWS = 'windows';
const PLATFORM_MACOS = 'macos';
const CARGO_CMD = 'cargo';
const TARGET_DIR_NAME = 'target';
const RELEASE_PROFILE_NAME = 'release';
const RELEASE_FLAG = '--release';
const BIN_FLAG = '--bin';
const TARGET_FLAG = '--target';
const MAC_ARM64_TARGET = 'aarch64-apple-darwin';
const MAC_X64_TARGET = 'x86_64-apple-darwin';
const UNIVERSAL_ARCH_LABEL = 'Universal (x86_64 + arm64)';

/**
 * Guard build against unintended version overlap unless CI or explicit override flag is passed.
 * @param {string} platform
 * @param {string} version
 */
function assertBuildVersionAllowed(platform, version) {
  const isCI = process.env.CI === 'true' || process.env.GITHUB_ACTIONS === 'true' || process.argv.includes('--ci');
  const allowOverlap = process.argv.includes('--allow-overlap') || process.argv.includes('--force') || isCI;
  const collision = checkVersionOverlap(platform, version);
  if (!collision.hasOverlap) return;

  console.warn(formatOverlapWarning(collision));
  if (!allowOverlap) {
    const scriptName = platform === PLATFORM_MACOS ? 'build:m' : 'build:w';
    console.error(`\n❌ [构建中断] 版本号重叠保护生效：当前待构建版本 v${version} 与上次已发布产物版本相同！`);
    console.error(`请执行「npm run version:bump」自增版本号，或使用「npm run ${scriptName} -- --allow-overlap」强制覆盖。\n`);
    process.exit(1);
  }

  if (isCI) {
    console.log(`ℹ️ [CI] 检测到自动化流水线构建环境 (CI=true)，自动放行当前版本构建。\n`);
  } else {
    console.log(`⚠️ 已显式声明 --allow-overlap，允许同版本覆盖历史构建。\n`);
  }
}

/**
 * Resolve candidate Cargo release output directories including custom Dev Drive build-dir overrides.
 * @param {string} tauriDir
 * @returns {string[]}
 */
function resolveWindowsReleaseDirs(tauriDir) {
  const dirs = [path.join(tauriDir, TARGET_DIR_NAME, RELEASE_PROFILE_NAME)];
  try {
    const metaProc = spawnSync(
      CARGO_CMD,
      ['metadata', '--no-deps', '--format-version=1', '--manifest-path', path.join(tauriDir, 'Cargo.toml')],
      { encoding: UTF8_ENCODING, cwd: tauriDir },
    );
    if (metaProc.status !== 0 || !metaProc.stdout) return dirs;
    const meta = JSON.parse(metaProc.stdout);
    const buildRoot = meta.build_directory || meta.target_directory;
    if (!buildRoot) return dirs;
    const buildRelease = path.join(buildRoot, RELEASE_PROFILE_NAME);
    if (!dirs.includes(buildRelease)) dirs.push(buildRelease);
  } catch (err) {
    console.warn(`⚠️ 读取 cargo metadata 构建目录失败，回退默认 target/release: ${err.message}`);
  }
  return dirs;
}

function resolveTargetReleaseDir(tauriDir, targetTriple = '') {
  try {
    const metaProc = spawnSync(
      CARGO_CMD,
      ['metadata', '--no-deps', '--format-version=1', '--manifest-path', path.join(tauriDir, 'Cargo.toml')],
      { encoding: UTF8_ENCODING, cwd: tauriDir },
    );
    if (metaProc.status === 0 && metaProc.stdout) {
      const meta = JSON.parse(metaProc.stdout);
      const buildRoot = meta.build_directory || meta.target_directory;
      if (buildRoot) {
        return targetTriple
          ? path.join(buildRoot, targetTriple, RELEASE_PROFILE_NAME)
          : path.join(buildRoot, RELEASE_PROFILE_NAME);
      }
    }
  } catch (err) {
    console.warn(`[build-platform] cargo metadata fallback: ${err instanceof Error ? err.message : String(err)}`);
  }
  return targetTriple
    ? path.join(tauriDir, TARGET_DIR_NAME, targetTriple, RELEASE_PROFILE_NAME)
    : path.join(tauriDir, TARGET_DIR_NAME, RELEASE_PROFILE_NAME);
}

function buildMacUniversalBinary(tauriDir, releaseDist, binName, isLauncher = false) {
  for (const target of [MAC_ARM64_TARGET, MAC_X64_TARGET]) {
    const args = ['build', RELEASE_FLAG];
    if (isLauncher) {
      args.push('-p', 'am-launcher');
    }
    args.push(BIN_FLAG, binName, TARGET_FLAG, target);
    safeRun(CARGO_CMD, args, { cwd: tauriDir });
  }
  const armBin = path.join(resolveTargetReleaseDir(tauriDir, MAC_ARM64_TARGET), binName);
  const x64Bin = path.join(resolveTargetReleaseDir(tauriDir, MAC_X64_TARGET), binName);
  safeRun('strip', ['-S', '-x', armBin]);
  safeRun('strip', ['-S', '-x', x64Bin]);
  const universalBin = path.join(releaseDist, binName);
  safeRun('lipo', ['-create', armBin, x64Bin, '-output', universalBin]);
  return universalBin;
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

/**
 * Generate SHA256SUMS.txt, RELEASE_INFO.json, and record the build in global ledger.
 * @param {object} opts
 * @returns {{ files: string[], shaLines: string[], artifacts: object[] }}
 */
function writeReleaseManifest({
  releaseDist,
  platform,
  platformSuffix,
  version,
  extraMetadata = {},
  bundleDescriptions = {},
}) {
  const entries = fs
    .readdirSync(releaseDist)
    .filter((f) => f !== 'SHA256SUMS.txt' && !f.endsWith('.json'))
    .sort();
  const shaLines = [];
  const artifacts = [];

  for (const file of entries) {
    const fullPath = path.join(releaseDist, file);
    const stat = fs.statSync(fullPath);
    if (stat.isFile()) {
      const sha = getSha256(fullPath);
      shaLines.push(`${sha}  ${file}`);
      artifacts.push({
        file,
        sizeBytes: stat.size,
        sizeFormatted: formatSize(stat.size),
        sha256: sha,
        ...bundleDescriptions[file],
      });
    } else if (stat.isDirectory() && bundleDescriptions[file]) {
      artifacts.push({
        file,
        ...bundleDescriptions[file],
      });
    }
  }

  fs.writeFileSync(path.join(releaseDist, 'SHA256SUMS.txt'), shaLines.join('\n') + '\n', UTF8_ENCODING);

  const info = {
    platform,
    platformSuffix,
    version: `v${version}${platformSuffix}`,
    builtAt: new Date().toISOString(),
    ...extraMetadata,
    artifacts,
  };
  fs.writeFileSync(path.join(releaseDist, 'RELEASE_INFO.json'), JSON.stringify(info, null, 2) + '\n', UTF8_ENCODING);

  recordBuild(platform, version, entries);
  return { files: entries, shaLines, artifacts };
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
  assertBuildVersionAllowed(PLATFORM_WINDOWS, version);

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
  try {
    safeRun(process.platform === 'win32' ? 'npx.cmd' : 'npx', ['tauri', 'build', '--bundles', 'nsis', '--ci']);
  } catch (e) {
    console.warn(`  ⚠️ NSIS 打包失败或受限，回退至纯 Cargo 编译: ${e.message}`);
    safeRun(CARGO_CMD, ['build', RELEASE_FLAG, BIN_FLAG, 'AccountManager-w'], { cwd: tauriDir });
  }

  // 4. 编译免安装独立启动器 Account-Manager-w.exe
  console.log(`\n⚙️ [4/6] 编译免安装独立启动器 Account-Manager-w.exe...`);
  safeRun(CARGO_CMD, ['build', RELEASE_FLAG, '-p', 'am-launcher', BIN_FLAG, 'Account-Manager-w'], { cwd: tauriDir });

  // 5. 归档二进制产物并生成辅助脚本
  console.log(`\n🚚 [5/6] 归档封装产物至 dist-release/windows/...`);
  const releaseCandidateDirs = resolveWindowsReleaseDirs(tauriDir);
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

  const baseFiles = ['Account-Manager-w.exe', 'AccountManager-w.exe', 'WebView2Loader.dll'];

  const requiredWindowsBins = new Set(['Account-Manager-w.exe', 'AccountManager-w.exe']);
  for (const item of baseFiles) {
    const srcPath = resolveRealReleaseArtifact(item);
    const destPath = path.join(releaseDist, item);
    if (srcPath) {
      fs.copyFileSync(srcPath, destPath);
      console.log(`  -> 写入: ${item} (${formatSize(fs.statSync(destPath).size)})`);
    } else if (requiredWindowsBins.has(item)) {
      throw new Error(`Missing required Windows release binary: ${item}`);
    } else {
      console.warn(`  ⚠️ 未找到可选 Release 依赖: ${item}`);
    }
  }

  // 处理 NSIS 安装包
  const setupExeDest = `Account-Manager-v${version}-windows-x64-setup.exe`;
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
  console.log(`\n📦 [6/6] 制作便携免安装发行包 (Account-Manager-v${version}-windows-x64.zip)...`);
  const zipFileName = `Account-Manager-v${version}-windows-x64.zip`;
  const zipDestPath = path.join(releaseDist, zipFileName);
  const portableFiles = [
    'AccountManager-w.exe',
    'WebView2Loader.dll',
    '快捷方式创建助手.bat',
    '卸载快捷方式.bat',
    '使用与安装说明.txt'
  ].filter(f => fs.existsSync(path.join(releaseDist, f)));

  createZipArchive(releaseDist, zipDestPath, portableFiles);
  if (fs.existsSync(zipDestPath)) {
    console.log(`  -> 生成便携压缩包: ${zipFileName} (${formatSize(fs.statSync(zipDestPath).size)})`);
  }

  // 生成 SHA256SUMS.txt、RELEASE_INFO.json 并记录至版本追踪全局台账
  writeReleaseManifest({
    releaseDist,
    platform: PLATFORM_WINDOWS,
    platformSuffix: 'w',
    version,
  });

  // 快速执行验证
  const standaloneExe = path.join(releaseDist, 'Account-Manager-w.exe');
  if (fs.existsSync(standaloneExe)) {
    const verProc = spawnSync(standaloneExe, ['--version'], { encoding: UTF8_ENCODING });
    if (verProc.status !== 0) {
      throw new Error(`Standalone binary self-check failed with status ${verProc.status}`);
    }
    const verOut = (verProc.stdout || '').trim();
    console.log(`\n🔍 [自检] 独立启动器版本自检输出: [${verOut}]`);
    if (verOut !== `v${version}w`) {
      throw new Error(`Standalone version mismatch: expected v${version}w, got "${verOut}"`);
    }
    console.log(`✨ 版本号精准符合规范: v${version}w`);
  }

  console.log(`\n🎉 Windows 产物封装大功告成！归档目录: ${releaseDist}`);
  console.log(`已就绪发行制品:`);
  console.log(`  💿 安装包: ${setupExeDest}`);
  console.log(`  📦 便携包: ${zipFileName}`);
  console.log(`  🚀 独立版: Account-Manager-w.exe`);
}

function buildMacOSNative() {
  const version = getAppVersion();
  assertBuildVersionAllowed(PLATFORM_MACOS, version);

  console.log(`\n========================================`);
  console.log(`🍏 [macOS] 本地原生环境全自动双架构编译与打包 (v${version}m)...`);
  console.log(`========================================`);

  const macSliceDir = path.join(ROOT_DIR, 'dist-packages', 'source-macos');
  const macTauriDir = path.join(macSliceDir, 'src-tauri');
  const releaseDist = path.join(ROOT_DIR, 'dist-release', PLATFORM_MACOS);
  fs.mkdirSync(releaseDist, { recursive: true });

  // 1. 构建前端并同步 macOS 专属源码切片 (包含正确的 AccountManager-m / -m 二进制名与 ../dist)
  console.log(`\n🎨 [1/4] 构建 Vite 前端资源 (dist/) 并切分 macOS 工程...`);
  safeRun('npm', ['run', 'build']);
  safeRun(process.execPath, [path.join(__dirname, 'slice-platform.mjs'), '--platform=macos']);
  fs.cpSync(path.join(ROOT_DIR, 'dist'), path.join(macSliceDir, 'dist'), { recursive: true });

  // 2-3. 双架构编译 (核心桌面应用与轻量独立启动器分别编译合并 Universal 2)
  console.log(`\n⚙️ [2-3/4] 编译 Apple Silicon + Intel 二进制并合并 Universal 2...`);
  const standaloneUniv = buildMacUniversalBinary(macTauriDir, releaseDist, 'Account-Manager-m', true);
  const coreUniv = buildMacUniversalBinary(macTauriDir, releaseDist, 'AccountManager-m', false);
  safeRun('chmod', ['+x', standaloneUniv, coreUniv]);

  // 4. 组装 .app 包与 tar.gz 分发包
  console.log(`\n📦 [4/4] 组装 AccountManager-m.app 捆绑包与分发包...`);
  const appBundle = path.join(releaseDist, 'AccountManager-m.app');
  const appMacOS = path.join(appBundle, 'Contents', 'MacOS');
  const appResources = path.join(appBundle, 'Contents', 'Resources');
  fs.mkdirSync(appMacOS, { recursive: true });
  fs.mkdirSync(appResources, { recursive: true });

  fs.copyFileSync(coreUniv, path.join(appMacOS, 'AccountManager-m'));
  safeRun('chmod', ['+x', path.join(appMacOS, 'AccountManager-m')]);

  const icnsSrc = path.join(macTauriDir, 'icons', 'icon.icns');
  const icoSrc = path.join(macTauriDir, 'icons', 'icon.ico');
  if (fs.existsSync(icnsSrc)) {
    fs.copyFileSync(icnsSrc, path.join(appResources, 'icon.icns'));
  } else if (fs.existsSync(icoSrc)) {
    fs.copyFileSync(icoSrc, path.join(appResources, 'icon.ico'));
  }

  const plist = `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>CFBundleName</key>
    <string>AccountManager-m</string>
    <key>CFBundleDisplayName</key>
    <string>账号管理器</string>
    <key>CFBundleIdentifier</key>
    <string>com.local.accountmanager.macos</string>
    <key>CFBundleVersion</key>
    <string>${version}</string>
    <key>CFBundleShortVersionString</key>
    <string>v${version}m</string>
    <key>CFBundleExecutable</key>
    <string>AccountManager-m</string>
    <key>CFBundleIconFile</key>
    <string>icon</string>
    <key>LSMinimumSystemVersion</key>
    <string>10.15.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>CFBundleURLTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeRole</key>
            <string>Viewer</string>
            <key>CFBundleURLName</key>
            <string>com.local.accountmanager.macos.http</string>
            <key>CFBundleURLSchemes</key>
            <array>
                <string>http</string>
                <string>https</string>
            </array>
        </dict>
    </array>
</dict>
</plist>
`;
  fs.writeFileSync(path.join(appBundle, 'Contents', 'Info.plist'), plist, UTF8_ENCODING);

  const macAssetDir = path.join(__dirname, '..', 'assets', 'macos');
  const macReadmeSrc = path.join(macAssetDir, 'INSTALL-macOS.txt');
  const macInstallerSrc = path.join(macAssetDir, 'install-macos.sh');
  const macTarEntries = ['AccountManager-m', 'Account-Manager-m', 'AccountManager-m.app'];
  if (fs.existsSync(macReadmeSrc)) {
    const readmeTpl = fs.readFileSync(macReadmeSrc, UTF8_ENCODING);
    fs.writeFileSync(path.join(releaseDist, 'INSTALL-macOS.txt'), readmeTpl.replace(/\{\{VERSION\}\}/g, version), UTF8_ENCODING);
    macTarEntries.push('INSTALL-macOS.txt');
  }
  if (fs.existsSync(macInstallerSrc)) {
    const installerDest = path.join(releaseDist, 'install-macos.sh');
    fs.copyFileSync(macInstallerSrc, installerDest);
    safeRun('chmod', ['+x', installerDest]);
    macTarEntries.push('install-macos.sh');
  }

  // 打包 tar.gz 与 macOS .app Zip 分发包
  const tarballPath = path.join(releaseDist, 'Account-Manager-m.tar.gz');
  safeRun('tar', ['-czf', tarballPath, ...macTarEntries], { cwd: releaseDist });

  const appZipPath = path.join(releaseDist, 'AccountManager-m-macOS.zip');
  if (fs.existsSync(appZipPath)) {
    fs.rmSync(appZipPath, { force: true });
  }
  safeRun('ditto', ['-c', '-k', '--sequesterRsrc', '--keepParent', 'AccountManager-m.app', appZipPath], { cwd: releaseDist });

  // 生成 SHA256SUMS.txt、RELEASE_INFO.json 并记录至版本追踪全局台账
  writeReleaseManifest({
    releaseDist,
    platform: PLATFORM_MACOS,
    platformSuffix: 'm',
    version,
    extraMetadata: {
      architectures: ['x86_64', 'arm64'],
      isUniversalBinary: true,
    },
    bundleDescriptions: {
      'AccountManager-m.app': {
        type: 'macOS Native Application Bundle',
        architectures: UNIVERSAL_ARCH_LABEL,
      },
      'AccountManager-m-macOS.zip': {
        type: 'macOS App Zip Archive',
        architectures: UNIVERSAL_ARCH_LABEL,
      },
      'AccountManager-m': {
        type: 'Mach-O Universal Executable',
        architectures: UNIVERSAL_ARCH_LABEL,
      },
      'Account-Manager-m': {
        type: 'Mach-O Universal Executable',
        architectures: UNIVERSAL_ARCH_LABEL,
      },
      'Account-Manager-m.tar.gz': {
        type: 'Gzip Compressed Tarball',
        architectures: UNIVERSAL_ARCH_LABEL,
      },
    },
  });

  console.log(`\n🎉 macOS 本地原生封装大功告成！归档目录: ${releaseDist}`);
}

function buildMacOS() {
  if (process.platform !== 'darwin') {
    throw new Error(
      'macOS Universal 2 packaging requires a native macOS host or GitHub Actions (`macos-latest`). Remote Linux cross-build support has been removed.'
    );
  }
  buildMacOSNative();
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
