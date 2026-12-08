# Release & Cross-Platform Packaging Guide

> [English](release-and-packaging.md) · [简体中文](release-and-packaging.zh-CN.md) · [Docs Hub](README.md) · [Changelog](../CHANGELOG.md)

`Account Manager` enforces strict platform isolation (`-w` for Windows, `-m` for macOS) and four-dimensional version collision protection across local and CI release pipelines.

---

## 1. Platform Source Slicing (`scripts/build/slice-platform.mjs`)

Running `npm run slice:all` (or `slice:w` / `slice:m`) generates isolated platform source trees under `dist-packages/`:

- **`dist-packages/source-windows/`** (`vX.Y.Zw`): Targets `AccountManager-w.exe` + `Account-Manager-w.exe` with `winreg`, `tauri-winres`, `mimalloc-alloc`, and stripped release linker flags enabled.
- **`dist-packages/source-macos/`** (`vX.Y.Zm`): Strips Windows-only dependencies (`winreg`, `tauri-winres`) from `Cargo.toml` and `build.rs` so macOS Universal 2 (`aarch64-apple-darwin` + `x86_64-apple-darwin`) compiles cleanly with `-Wl,-dead_strip`.

---

## 2. Version Collision Guard (`scripts/build/version-tracker.mjs`)

Before packaging, `checkVersionOverlap()` verifies the target semver across four sources:
1. Platform `dist-release/<platform>/RELEASE_INFO.json`
2. Existing versioned installer/zip filenames under `dist-release/<platform>/`
3. Global build history in `dist-release/RELEASE_LEDGER.json`
4. Repository Git tags (`vX.Y.Z`)

Use `npm run version:bump` (`patch`), `npm run version:bump:minor`, or `npm run version:bump:major` to atomically synchronize `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/launcher/Cargo.toml`, `src-tauri/tauri.conf.json`, and `dist-release/RELEASE_LEDGER.json`.

---

## 3. Release Artifact Matrix

```text
dist-release/
├── RELEASE_LEDGER.json
├── windows/
│   ├── Account-Manager-vX.Y.Z-windows-x64-setup.exe
│   ├── Account-Manager-vX.Y.Z-windows-x64.zip
│   ├── Account-Manager-w.exe
│   ├── AccountManager-w.exe
│   ├── WebView2Loader.dll
│   ├── 快捷方式创建助手.bat / 卸载快捷方式.bat / 使用与安装说明.txt
│   ├── RELEASE_INFO.json
│   └── SHA256SUMS.txt
└── macos/
    ├── AccountManager-m.app
    ├── AccountManager-m-macOS.zip
    ├── Account-Manager-m.tar.gz          # includes .app, binaries, INSTALL-macOS.txt, install-macos.sh
    ├── AccountManager-m / Account-Manager-m
    ├── INSTALL-macOS.txt / install-macos.sh
    ├── RELEASE_INFO.json
    └── SHA256SUMS.txt
```

### Automated Release Commands

```powershell
# Local Windows build + portable ZIP + NSIS installer + SHA256SUMS.txt
npm run build:w

# Verify zero-symbol PE32+, zero .pdb, zero console.*, and zero dev/diagnostic leaks
npm run verify:prod

# Sync local Desktop shortcut to dist-release/windows/AccountManager-w.exe
npm run shortcut:update

# Reclaim target/slice caches & prune stale binaries
npm run clean:deep

# Generate CycloneDX 1.5 SBOM locally
node scripts/build/generate-sbom.mjs --platform=windows
```

### CI/CD Supply-Chain & Automated Publishing

- **Platform CI (`.github/workflows/windows-ci.yml`, `.github/workflows/macos-ci.yml`)**: SHA-pinned actions with `contents: read` least privilege, `Swatinem/rust-cache`, `docs:verify`, `oxlint`, both `cargo clippy -D warnings` targets, unit tests, and platform slicing verification. macOS Universal 2 (`arm64` + `x86_64`) compiles natively on `macos-latest` without remote Linux cross-build hosts.
- **Security Audit (`.github/workflows/security-audit.yml`)**: Scheduled weekly + push/PR `cargo audit`, `cargo-deny` (`deny.toml`), `zizmor` workflow lint, tracked-binary hygiene, and PR Conventional Commit enforcement.
- **Immutable Release Pipeline (`.github/workflows/release.yml`)**: Triggered by annotated SemVer tags (`vX.Y.Z`), verifying cross-manifest (`package.json`, `Cargo.toml`, `tauri.conf.json`), `CHANGELOG*.md`, and `docs/releases/vX.Y.Z.md` parity before building Windows + macOS artifacts, generating CycloneDX 1.5 SBOMs, creating a **draft** GitHub Release with `SHA256SUMS.txt`, attaching SLSA build provenance attestations (`actions/attest-build-provenance`), and publishing atomically.
