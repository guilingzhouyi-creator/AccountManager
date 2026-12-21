#!/usr/bin/env node
/**
 * Module: Multi-Platform Source Slicing & Packaging Engine
 * File Path: scripts/slice-platform.mjs
 * Architecture Role: Release Engineering & Artifact Isolation Pipeline
 * Dependencies & Triggers:
 *   - Triggered via `npm run slice:w`, `npm run slice:m`, or `npm run slice:all`.
 * Responsibilities:
 *   - Split unified single codebase into isolated Windows (`source-windows`) and macOS (`source-macos`) trees.
 *   - Customize platform-specific `tauri.conf.json`, `Cargo.toml`, and target binaries.
 *   - Enforce "-w" (Windows) and "-m" (macOS) naming invariants across targets and bundles.
 * Exit Semantics & Design Rationale:
 *   - Exit 0: All platform slices generated and validated.
 *   - Human-Recoverable Operations Protocol:
 *     - Slicing Errors: Cleanly deletes output directory before attempting regeneration.
 *   - Agent Quick Reference:
 *     - Output paths: `dist-packages/source-windows/`, `dist-packages/source-macos/`
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..', '..');

// 忽略与排除的目录/文件
const EXCLUDE_NAMES = new Set([
  'node_modules',
  'target',
  'dist',
  'dist-packages',
  'dist-release',
  '.git',
  '.vscode',
  '.idea',
  '.DS_Store',
  'Thumbs.db',
  '.vite_cache',
  '.auto-refactor-cache',
  'crash.log'
]);

const SHARED_CARGO_PROFILES = `
[profile.dev]
incremental = false
debug = "line-tables-only"

[profile.dev.package."*"]
debug = 0

[profile.dev.build-override]
debug = 0
strip = "symbols"

[profile.dev.package.argon2]
opt-level = 2

[profile.dev.package.aes-gcm]
opt-level = 2

[profile.dev.package.sha2]
opt-level = 2

[profile.dev.package.flate2]
opt-level = 2

[profile.dev.package.zlib-rs]
opt-level = 2

[profile.test]
incremental = false
debug = "line-tables-only"

[profile.test.package."*"]
debug = 0

[profile.test.build-override]
debug = 0
strip = "symbols"

[profile.test.package.argon2]
opt-level = 2

[profile.test.package.aes-gcm]
opt-level = 2

[profile.test.package.sha2]
opt-level = 2

[profile.test.package.flate2]
opt-level = 2

[profile.test.package.zlib-rs]
opt-level = 2

[profile.release]
incremental = false
opt-level = "z"
lto = "fat"
codegen-units = 1
debug = 0
debug-assertions = false
overflow-checks = false
strip = "symbols"
panic = "abort"

[profile.release.build-override]
debug = 0
strip = "symbols"

[profile.release-dev]
inherits = "release"
lto = "thin"
`;

function readRootPackageMeta() {
  try {
    const pkg = JSON.parse(fs.readFileSync(path.join(ROOT_DIR, 'package.json'), 'utf-8'));
    return {
      version: pkg.version || '0.1.0',
      dependencies: pkg.dependencies || {},
      devDependencies: pkg.devDependencies || {},
    };
  } catch (err) {
    console.warn(`[slice-platform] Failed to parse root package.json: ${err instanceof Error ? err.message : String(err)}`);
    return {
      version: '0.1.0',
      dependencies: {},
      devDependencies: {},
    };
  }
}

function getAppVersion() {
  return readRootPackageMeta().version;
}

function copyDirRecursive(src, dest) {
  if (!fs.existsSync(src)) return;
  fs.mkdirSync(dest, { recursive: true });

  const entries = fs.readdirSync(src, { withFileTypes: true });
  for (const entry of entries) {
    if (EXCLUDE_NAMES.has(entry.name)) continue;
    if (entry.isFile() && /\.(exe|dll|log|tmp)$/i.test(entry.name)) continue;

    const srcPath = path.join(src, entry.name);
    const destPath = path.join(dest, entry.name);

    if (entry.isDirectory()) {
      copyDirRecursive(srcPath, destPath);
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, destPath);
    }
  }
}

function sliceForWindows(outDir) {
  const appVersion = getAppVersion();
  console.log(`\n========================================`);
  console.log(`🚀 开始切分 Windows 构建源码包 (v${appVersion}w)...`);
  console.log(`输出目标: ${outDir}`);
  console.log(`========================================`);

  if (fs.existsSync(outDir)) {
    fs.rmSync(outDir, { recursive: true, force: true });
  }
  fs.mkdirSync(outDir, { recursive: true });

  // 1. 复制通用核心代码与静态资源
  const copyList = [
    'src',
    'tests',
    'index.html',
    'vite.config.ts',
    'tsconfig.json',
    'tsconfig.node.json',
    'LICENSE',
    'package-lock.json',
  ];

  for (const item of copyList) {
    const srcPath = path.join(ROOT_DIR, item);
    const destPath = path.join(outDir, item);
    if (fs.existsSync(srcPath)) {
      if (fs.statSync(srcPath).isDirectory()) {
        copyDirRecursive(srcPath, destPath);
      } else {
        fs.copyFileSync(srcPath, destPath);
      }
    }
  }

  const minifySrc = path.join(ROOT_DIR, 'scripts', 'build', 'minify-cdp.mjs');
  if (fs.existsSync(minifySrc)) {
    const minifyDestDir = path.join(outDir, 'scripts', 'build');
    fs.mkdirSync(minifyDestDir, { recursive: true });
    fs.copyFileSync(minifySrc, path.join(minifyDestDir, 'minify-cdp.mjs'));
  }

  // 2. 复制并切分 src-tauri (build.rs 会在需要时将临时 stub 隔离写入 OUT_DIR，不再预填充 target/release)
  const tauriSrc = path.join(ROOT_DIR, 'src-tauri');
  const tauriDest = path.join(outDir, 'src-tauri');
  copyDirRecursive(tauriSrc, tauriDest);

  // 3. 生成专属 Windows package.json (动态同步根包依赖，防止与 package-lock.json 漂移)
  const rootMeta = readRootPackageMeta();
  const winPkgJson = {
    name: "account-manager-ui-windows",
    private: true,
    license: "SEE LICENSE IN LICENSE",
    version: appVersion,
    type: "module",
    scripts: {
      "dev": "vite",
      "build": "node scripts/build/minify-cdp.mjs && vue-tsc && vite build",
      "preview": "vite preview",
      "test": "node --experimental-strip-types --test tests/*.test.ts",
      "build:binary": "npm run build && cd src-tauri && cargo build --release --bin AccountManager-w && cargo build --release -p am-launcher --bin Account-Manager-w",
      "pack": "npm run build:binary && powershell -Command \"New-Item -ItemType Directory -Force ../../dist-release/windows; Copy-Item src-tauri/target/release/Account-Manager-w.exe ../../dist-release/windows/ -Force; Copy-Item src-tauri/target/release/AccountManager-w.exe ../../dist-release/windows/ -Force; if (Test-Path src-tauri/target/release/WebView2Loader.dll) { Copy-Item src-tauri/target/release/WebView2Loader.dll ../../dist-release/windows/ -Force }\"",
      "tauri": "tauri"
    },
    dependencies: rootMeta.dependencies,
    devDependencies: rootMeta.devDependencies,
  };
  fs.writeFileSync(path.join(outDir, 'package.json'), JSON.stringify(winPkgJson, null, 2), 'utf-8');

  // 4. 生成专属 Windows Cargo.toml
  const winCargoToml = `[workspace]
members = [".", "launcher"]
default-members = ["."]
resolver = "2"

[package]
name = "account-manager-windows"
version = "${appVersion}"
edition = "2021"
license-file = "../LICENSE"
default-run = "AccountManager-w"

[lib]
name = "account_manager_core"
path = "src/lib.rs"
bench = false

[[bin]]
name = "AccountManager-w"
path = "src/main.rs"
bench = false

[lints.rust]
unsafe_op_in_unsafe_fn = "deny"

[dependencies]
tauri = { version = "2.13", features = [], optional = true }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
aes-gcm = "0.10"
argon2 = "0.6"
hmac = "0.12"
sha1 = "0.10"
sha2 = "0.10"
data-encoding = "2.6"
zeroize = { version = "1.8", features = ["derive"] }
uuid = { version = "1.10", features = ["v4", "serde"] }
thiserror = "2.0"
flate2 = { version = "1.1", default-features = false, features = ["zlib-rs"] }
mimalloc = { version = "0.1", default-features = false, optional = true }

[target.'cfg(windows)'.dependencies]
winreg = "0.56"

[features]
default = ["desktop", "mimalloc-alloc"]
desktop = ["dep:tauri", "dep:tauri-build"]
mimalloc-alloc = ["dep:mimalloc"]
diagnostics = []
testing = []

[build-dependencies]
tauri-build = { version = "2.8", features = [], optional = true }
tauri-winres = "0.3"
${SHARED_CARGO_PROFILES}`;
  fs.writeFileSync(path.join(tauriDest, 'Cargo.toml'), winCargoToml, 'utf-8');

  // 5. 生成专属 Windows tauri.conf.json
  const winTauriConf = {
    "$schema": "https://schema.tauri.app/config/2",
    "productName": "AccountManager-w",
    "version": appVersion,
    "identifier": "com.local.accountmanager.windows",
    "build": {
      "frontendDist": "../dist"
    },
    "app": {
      "windows": [
        {
          "label": "main",
          "title": "账号管理器 (Windows)",
          "width": 1100,
          "height": 760,
          "minWidth": 900,
          "minHeight": 620,
          "center": true,
          "resizable": true,
          "theme": "Dark"
        }
      ],
      "security": {
        "csp": "default-src 'self' ipc: http://127.0.0.1:28888; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://127.0.0.1:28888 http://localhost:28888;"
      }
    },
    "bundle": {
      "active": true,
      "targets": "all",
      "icon": [
        "icons/icon.ico",
        "icons/icon.png"
      ],
      "windows": {
        "webviewInstallMode": {
          "type": "downloadBootstrapper",
          "silent": true
        },
        "nsis": {
          "installMode": "currentUser",
          "installerIcon": "icons/icon.ico",
          "displayLanguageSelector": false
        }
      }
    }
  };
  fs.writeFileSync(path.join(tauriDest, 'tauri.conf.json'), JSON.stringify(winTauriConf, null, 2), 'utf-8');

  // 6. 写入切分说明清单
  const manifest = {
    targetPlatform: "windows",
    platformSuffix: "w",
    expectedVersion: `v${appVersion}w`,
    binaries: [
      { name: "AccountManager-w", file: "AccountManager-w.exe", type: "core" },
      { name: "Account-Manager-w", file: "Account-Manager-w.exe", type: "standalone" }
    ],
    generatedAt: new Date().toISOString()
  };
  fs.writeFileSync(path.join(outDir, 'PLATFORM_MANIFEST.json'), JSON.stringify(manifest, null, 2), 'utf-8');

  const readme = `# 账号管理器 - Windows 专属构建源码包

本目录由主代码仓库平台切分引擎自动生成，为专供 Windows 平台编译与封装的纯净构建源码。

## 产物命名与规范
- 规范化版本号: \`v${appVersion}w\`
- 核心图形应用: \`AccountManager-w.exe\`
- 免安装独立启动器: \`Account-Manager-w.exe\`

## 构建指令
\`\`\`bash
npm install
npm run build:binary
# 或一键打包至发布归档目录:
npm run pack
\`\`\`
`;
  fs.writeFileSync(path.join(outDir, 'README.md'), readme, 'utf-8');

  console.log(`✅ Windows 构建源码包切分完成: ${outDir}`);
}

function sliceForMacOS(outDir) {
  const appVersion = getAppVersion();
  console.log(`\n========================================`);
  console.log(`🍏 开始切分 macOS 构建源码包 (v${appVersion}m)...`);
  console.log(`输出目标: ${outDir}`);
  console.log(`========================================`);

  if (fs.existsSync(outDir)) {
    fs.rmSync(outDir, { recursive: true, force: true });
  }
  fs.mkdirSync(outDir, { recursive: true });

  // 1. 复制通用核心代码与静态资源
  const copyList = [
    'src',
    'tests',
    'index.html',
    'vite.config.ts',
    'tsconfig.json',
    'tsconfig.node.json',
    'LICENSE',
    'package-lock.json',
  ];

  for (const item of copyList) {
    const srcPath = path.join(ROOT_DIR, item);
    const destPath = path.join(outDir, item);
    if (fs.existsSync(srcPath)) {
      if (fs.statSync(srcPath).isDirectory()) {
        copyDirRecursive(srcPath, destPath);
      } else {
        fs.copyFileSync(srcPath, destPath);
      }
    }
  }

  const minifySrc = path.join(ROOT_DIR, 'scripts', 'build', 'minify-cdp.mjs');
  if (fs.existsSync(minifySrc)) {
    const minifyDestDir = path.join(outDir, 'scripts', 'build');
    fs.mkdirSync(minifyDestDir, { recursive: true });
    fs.copyFileSync(minifySrc, path.join(minifyDestDir, 'minify-cdp.mjs'));
  }

  // 2. 复制并切分 src-tauri
  const tauriSrc = path.join(ROOT_DIR, 'src-tauri');
  const tauriDest = path.join(outDir, 'src-tauri');
  copyDirRecursive(tauriSrc, tauriDest);

  // 3. 生成专属 macOS package.json (动态同步根包依赖，防止与 package-lock.json 漂移)
  const rootMeta = readRootPackageMeta();
  const macPkgJson = {
    name: "account-manager-ui-macos",
    private: true,
    license: "SEE LICENSE IN LICENSE",
    version: appVersion,
    type: "module",
    scripts: {
      "dev": "vite",
      "build": "node scripts/build/minify-cdp.mjs && vue-tsc && vite build",
      "preview": "vite preview",
      "test": "node --experimental-strip-types --test tests/*.test.ts",
      "build:binary": "npm run build && cd src-tauri && cargo build --release --bin AccountManager-m && cargo build --release -p am-launcher --bin Account-Manager-m",
      "pack": "npm run build:binary && mkdir -p ../../dist-release/macos && cp src-tauri/target/release/Account-Manager-m ../../dist-release/macos/ && cp src-tauri/target/release/AccountManager-m ../../dist-release/macos/",
      "tauri": "tauri"
    },
    dependencies: rootMeta.dependencies,
    devDependencies: rootMeta.devDependencies,
  };
  fs.writeFileSync(path.join(outDir, 'package.json'), JSON.stringify(macPkgJson, null, 2), 'utf-8');

  // 4. 生成专属 macOS Cargo.toml (彻底移除 winreg 和 tauri-winres，并将 launcher 名称切换为 -m)
  const macLauncherCargo = path.join(tauriDest, 'launcher', 'Cargo.toml');
  if (fs.existsSync(macLauncherCargo)) {
    const updatedLauncherCargo = fs
      .readFileSync(macLauncherCargo, 'utf-8')
      .replace('name = "Account-Manager-w"', 'name = "Account-Manager-m"');
    fs.writeFileSync(macLauncherCargo, updatedLauncherCargo, 'utf-8');
  }

  const macCargoToml = `[workspace]
members = [".", "launcher"]
default-members = ["."]
resolver = "2"

[package]
name = "account-manager-macos"
version = "${appVersion}"
edition = "2021"
license-file = "../LICENSE"
default-run = "AccountManager-m"

[lib]
name = "account_manager_core"
path = "src/lib.rs"
bench = false

[[bin]]
name = "AccountManager-m"
path = "src/main.rs"
bench = false

[lints.rust]
unsafe_op_in_unsafe_fn = "deny"

[dependencies]
tauri = { version = "2.13", features = [], optional = true }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
aes-gcm = "0.10"
argon2 = "0.6"
hmac = "0.12"
sha1 = "0.10"
sha2 = "0.10"
data-encoding = "2.6"
zeroize = { version = "1.8", features = ["derive"] }
uuid = { version = "1.10", features = ["v4", "serde"] }
thiserror = "2.0"
flate2 = { version = "1.1", default-features = false, features = ["zlib-rs"] }
mimalloc = { version = "0.1", default-features = false, optional = true }

[features]
default = ["desktop", "mimalloc-alloc"]
desktop = ["dep:tauri", "dep:tauri-build"]
mimalloc-alloc = ["dep:mimalloc"]
diagnostics = []
testing = []

[build-dependencies]
tauri-build = { version = "2.8", features = [], optional = true }
${SHARED_CARGO_PROFILES}`;
  fs.writeFileSync(path.join(tauriDest, 'Cargo.toml'), macCargoToml, 'utf-8');

  // 5. 生成纯净 macOS build.rs (无 winres 编译调用，保留 CDP 资产路径注入与确定性构建时间)
  const macBuildRs = `use std::path::{Path, PathBuf};
use std::process::Command;

fn get_git_hash() -> String {
    Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|output| {
            if output.status.success() {
                String::from_utf8(output.stdout)
                    .ok()
                    .map(|s| s.trim().to_string())
            } else {
                None
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "ada7b40".to_string())
}

fn get_deterministic_build_time() -> String {
    if let Ok(epoch) = std::env::var("SOURCE_DATE_EPOCH") {
        let trimmed = epoch.trim();
        if !trimmed.is_empty() {
            return format!("epoch:{trimmed}");
        }
    }
    if let Ok(output) = Command::new("git")
        .args(["log", "-1", "--format=%cI"])
        .output()
    {
        if output.status.success() {
            if let Ok(ts) = String::from_utf8(output.stdout) {
                let trimmed = ts.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }
    "reproducible".to_string()
}

fn resolve_cdp_asset(manifest_dir: &Path, file_name: &str) -> PathBuf {
    let min_path = manifest_dir.join("gen").join("cdp").join(file_name);
    if min_path.is_file() {
        return min_path;
    }
    manifest_dir
        .parent()
        .map(|root| root.join("src").join("assets").join("cdp").join(file_name))
        .unwrap_or(min_path)
}

fn main() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()),
    );
    let git_hash = get_git_hash();
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let build_time = if profile == "release" {
        get_deterministic_build_time()
    } else {
        "dev-cached".to_string()
    };
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());

    println!("cargo:rustc-env=GAM_BUILD_GIT_HASH={}", git_hash);
    println!("cargo:rustc-env=GAM_BUILD_TIME={}", build_time);
    println!("cargo:rustc-env=GAM_TARGET_TRIPLE={}", target);

    let inject_path = resolve_cdp_asset(&manifest_dir, "inject.js");
    let autologin_path = resolve_cdp_asset(&manifest_dir, "autologin.js");
    println!("cargo:rustc-env=AM_CDP_INJECT_PATH={}", inject_path.display());
    println!("cargo:rustc-env=AM_CDP_AUTOLOGIN_PATH={}", autologin_path.display());
    if inject_path.exists() {
        println!("cargo:rerun-if-changed={}", inject_path.display());
    }
    if autologin_path.exists() {
        println!("cargo:rerun-if-changed={}", autologin_path.display());
    }

    if profile == "release" && target.contains("apple") {
        println!("cargo:rustc-link-arg=-Wl,-dead_strip");
    }

    #[cfg(feature = "desktop")]
    tauri_build::build();
}
`;
  fs.writeFileSync(path.join(tauriDest, 'build.rs'), macBuildRs, 'utf-8');

  // 6. 生成专属 macOS tauri.conf.json
  const macTauriConf = {
    "$schema": "https://schema.tauri.app/config/2",
    "productName": "AccountManager-m",
    "version": appVersion,
    "identifier": "com.local.accountmanager.macos",
    "build": {
      "frontendDist": "../dist"
    },
    "app": {
      "windows": [
        {
          "label": "main",
          "title": "账号管理器 (macOS)",
          "width": 1100,
          "height": 760,
          "minWidth": 900,
          "minHeight": 620,
          "center": true,
          "resizable": true,
          "theme": "Dark"
        }
      ],
      "security": {
        "csp": "default-src 'self' ipc: http://127.0.0.1:28888; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' ipc: http://127.0.0.1:28888 http://localhost:28888;"
      }
    },
    "bundle": {
      "active": true,
      "targets": ["app", "dmg"],
      "icon": [
        "icons/icon.icns",
        "icons/icon.png",
        "icons/icon.ico"
      ],
      "macOS": {
        "minimumSystemVersion": "10.15"
      }
    }
  };
  fs.writeFileSync(path.join(tauriDest, 'tauri.conf.json'), JSON.stringify(macTauriConf, null, 2), 'utf-8');

  // 7. 写入切分说明清单
  const manifest = {
    targetPlatform: "macos",
    platformSuffix: "m",
    expectedVersion: `v${appVersion}m`,
    binaries: [
      { name: "AccountManager-m", file: "AccountManager-m", type: "core" },
      { name: "Account-Manager-m", file: "Account-Manager-m", type: "standalone" }
    ],
    generatedAt: new Date().toISOString()
  };
  fs.writeFileSync(path.join(outDir, 'PLATFORM_MANIFEST.json'), JSON.stringify(manifest, null, 2), 'utf-8');

  const readme = `# 账号管理器 - macOS 专属构建源码包

本目录由主代码仓库平台切分引擎自动生成，为专供 macOS 平台编译与封装的纯净构建源码。已完全剥离所有 Windows 依赖（如 winreg、tauri-winres 等）。

## 产物命名与规范
- 规范化版本号: \`v${appVersion}m\`
- 核心图形应用: \`AccountManager-m\` (或 \`AccountManager-m.app\`)
- 终端与独立启动器: \`Account-Manager-m\`

## 构建指令
\`\`\`bash
npm install
npm run build:binary
# 或一键打包至发布归档目录:
npm run pack
\`\`\`
`;
  fs.writeFileSync(path.join(outDir, 'README.md'), readme, 'utf-8');

  console.log(`✅ macOS 构建源码包切分完成: ${outDir}`);
}

function main() {
  const args = process.argv.slice(2);
  let platform = 'all';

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

  const distPackagesDir = path.join(ROOT_DIR, 'dist-packages');
  fs.mkdirSync(distPackagesDir, { recursive: true });

  const winOut = path.join(distPackagesDir, 'source-windows');
  const macOut = path.join(distPackagesDir, 'source-macos');

  if (platform === 'windows' || platform === 'w') {
    sliceForWindows(winOut);
  } else if (platform === 'macos' || platform === 'm') {
    sliceForMacOS(macOut);
  } else {
    sliceForWindows(winOut);
    sliceForMacOS(macOut);
  }

  console.log(`\n🎉 平台源码切分任务圆满完成！`);
  console.log(`- Windows 源码: ${winOut}`);
  console.log(`- macOS 源码:   ${macOut}`);
}

main();
