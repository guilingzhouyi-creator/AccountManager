# Account Manager

> **Offline-First, Zero-Knowledge Encrypted Account Vault, Live RFC 6238 TOTP Engine, Isolated Fingerprint Browser Launcher & Proxy Orchestrator.**
>
> Last Verified: 2026-12-09 (`v0.3.1`)

[English](README.md) · [简体中文](README.zh-CN.md) · [Docs Hub](docs/README.md) · [Changelog (EN)](CHANGELOG.md) · [更新日志 (中文)](CHANGELOG.zh-CN.md) · [For AI Agents](AGENTS.md) · [Architecture](docs/architecture.md) · [Security & Cryptography](docs/security-and-cryptography.md) · [Release & Packaging](docs/release-and-packaging.md)

[![Windows CI](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/windows-ci.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/windows-ci.yml)
[![macOS CI](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/macos-ci.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/macos-ci.yml)
[![Security Audit](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/security-audit.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/security-audit.yml)
[![Release](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/release.yml/badge.svg)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/release.yml)
![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20macOS%20Universal%202-0078D6?style=flat-square)
![Stack](https://img.shields.io/badge/stack-Vue%203%20%2B%20Tauri%202.13%20%2B%20Rust-DEA584?style=flat-square)
![Tests](https://img.shields.io/badge/tests-174%20passed%20(61%20TS%20%2B%20113%20Rust)-2EA043?style=flat-square)
[![License: MITNC-1.0](https://img.shields.io/badge/license-MITNC--1.0-red?style=flat-square)](LICENSE)

---

## Why `Account Manager`?

Managing multi-account credentials and browser sessions in cloud vaults or shared browser profiles introduces severe operational risks: centralized breach exposure, cross-account cookie/fingerprint correlation, manual 2FA look-ups, and brittle clipboard exports.

`Account Manager` combines a **Vue 3 + TypeScript** frontend with a **Rust + Tauri 2.13** (`mimalloc`) security core around five practical guarantees:

| Pillar | What You Get Out of the Box |
| :--- | :--- |
| **Portable Offline `.vault`** | Zero cloud sync, zero telemetry egress. Uses AAD-bound **`AMVT v2`** + **`Schema v3`** single-file vaults (`%USERPROFILE%\.account_manager\accounts.vault`) with atomic `.tmp` + `sync_all` persistence and anti-downgrade seals (`legacy_upgrade.rs` one-way upgrades legacy `GACV v1` vaults). |
| **Bank-Grade Cryptography** | **Argon2id** (`m=64 MiB`, `t=3`, `p=1`) key derivation + **AES-256-GCM** AEAD encryption (full 64-byte header bound as AAD) + automatic `zeroize` scrubbing on lock or drop. |
| **Live RFC 6238 TOTP** | Millisecond-aligned 6-digit 2FA token generation with synchronized 30-second countdown ring and critical 5-second visual warning. |
| **Anti-Association Isolation** | Per-account Chromium `User Data Dir`, deterministic hardware/WebGPU/Canvas/Audio stealth profile, automatic credential scrubbing on inactive profiles, and live Clash/Mihomo/v2rayN proxy node probing & switching. |
| **Agy Studio OAuth Shim** | Optional URL protocol interceptor (`--register-shim`) that captures OAuth flows, wakes the vault without breaking maximized window geometry, prioritizes unauthenticated accounts, and records `oauth_authorized` status. |

---

## Architecture

```mermaid
flowchart LR
    UI["Vue 3 + TypeScript UI<br/>(App.vue + composables/ + components/)"] -->|"Tauri IPC (primary)"| Cmds["Rust Commands<br/>(commands.rs)"]
    UI -->|"Loopback HTTP + Bearer Token (fallback)"| Server["Local HTTP Gateway<br/>(server/{mod,auth,routes}.rs · 127.0.0.1:28888)"]
    Cmds --> Core["Core Engine (account_manager_core)"]
    Server --> Core
    Core --> Vault["Crypto & Vault<br/>(crypto.rs · vault.rs · totp.rs)"]
    Core --> Browser["Browser Isolation<br/>(browser/{detector,fingerprint,geo,session}.rs · launcher/)"]
    Core --> Proxy["Proxy Orchestrator<br/>(proxy/{types,discovery,controller,parser,allocator}.rs)"]
    Core --> Logger["Logging System<br/>(logger/{mod,sanitizer,rotation}.rs)"]
    Vault --> Disk["~/.account_manager/*.vault"]
    Browser --> Chromium["Isolated Chromium Profile + CDP Stealth"]
```

- **Desktop GUI (`AccountManager-w` / `AccountManager-m`)**: Tauri v2 WebView2/WKWebView desktop shell (`default = ["desktop", "mimalloc-alloc"]`), stripped PE32+ binaries (`DebugDirectory == 0`, zero COFF symbols, zero `diagnostics`/`testing` code in release).
- **Standalone Portable Bootstrapper (`Account-Manager-w` / `Account-Manager-m`)**: Dedicated `am-launcher` workspace crate (`src-tauri/launcher/`) using pure-Rust `ruzstd` Zstd decompression (`--version` prints `v0.3.1w` / `v0.3.1m`).

---

## Quick Start

### Option A — Download & Install Prebuilt Releases (`v0.3.1`)

- **All Releases (Latest Redirect)**: https://github.com/guilingzhouyi-creator/AccountManager/releases/latest
- **Release `v0.3.1` Dossier & Checksums**: https://github.com/guilingzhouyi-creator/AccountManager/releases/tag/v0.3.1 · [`docs/releases/v0.3.1.md`](docs/releases/v0.3.1.md)

| Platform | Artifact | Direct Download (`v0.3.1`) | Install & Adaptation Notes |
| :--- | :--- | :--- | :--- |
| **Windows x64** | **NSIS Installer** *(Recommended)* | [`Account-Manager-v0.3.1-windows-x64-setup.exe`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-v0.3.1-windows-x64-setup.exe) | Per-user install (`%LOCALAPPDATA%\Programs\Account Manager`, no UAC, supports `/S` silent upgrade & automatic WebView2 Evergreen fallback) |
| **Windows x64** | **Portable ZIP** | [`Account-Manager-v0.3.1-windows-x64.zip`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-v0.3.1-windows-x64.zip) | Extract and run `AccountManager-w.exe` directly, or run `快捷方式创建助手.bat` (`/silent` supported) |
| **Windows x64** | **Single-File Launcher** | [`Account-Manager-w.exe`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-w.exe) | Self-contained Zstd bootstrapper with post-exit hijack recovery |
| **macOS Universal 2** | **Tarball + Installer Script** | [`Account-Manager-m.tar.gz`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-m.tar.gz) | Includes `AccountManager-m.app`, CLI binaries & `./install-macos.sh` (clears Gatekeeper quarantine + installs to `/Applications`) |
| **macOS Universal 2** | **Native `.app` Zip** | [`AccountManager-m-macOS.zip`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/AccountManager-m-macOS.zip) | Drag `AccountManager-m.app` to `/Applications`; if Gatekeeper warns, run `xattr -cr /Applications/AccountManager-m.app` |
| **Verification** | **SHA-256 Checksums** | [`SHA256SUMS.txt`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/SHA256SUMS.txt) | Windows: `Get-FileHash <file> -Algorithm SHA256` · macOS: `shasum -a 256 -c SHA256SUMS.txt` |

See [`docs/release-and-packaging.md`](docs/release-and-packaging.md) and [`CHANGELOG.md`](CHANGELOG.md) for CycloneDX SBOM files and SLSA provenance verification.

### Option B — Build & Verify from Source

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run TypeScript + Rust tests, lints, docs gate & production build
npm test
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml
cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
oxlint src scripts tests
npm run docs:verify
npm run build

# 3. Full audit dashboard (includes platform slicing verification)
npm run audit

# 4. Package Windows release artifacts & sync Desktop shortcut
npm run build:w
npm run shortcut:update
```

---

## Repository Map & Documentation Index

| Path | Purpose |
| :--- | :--- |
| `src/` | Vue 3 UI (`App.vue`, `composables/`, `components/`, `utils/`, `constants/`, `assets/cdp/`) |
| `src-tauri/` | Rust security core (`crypto`, `vault`, `legacy_upgrade`, `totp`, `browser/`, `proxy/`, `logger/`, `server/`, `shim/`, `commands`, `launcher/`) |
| `scripts/` | Organized build, ops & QA tooling (`build/`, `ops/`, `qa/`, `lib/`, `assets/`) |
| `tests/` | Node.js native TS test suites (`npm test`) |
| [`docs/README.md`](docs/README.md) · [`docs/README.zh-CN.md`](docs/README.zh-CN.md) | **Unified Bilingual Documentation Hub & Reading Map** |
| [`CHANGELOG.md`](CHANGELOG.md) · [`CHANGELOG.zh-CN.md`](CHANGELOG.zh-CN.md) | **Bilingual Release Notes & Version History (`v0.1.0` .. `v0.3.1`)** |
| [`AGENTS.md`](AGENTS.md) · [`docs/agent-guide.md`](docs/agent-guide.md) | **AI Agent Orientation & Diagnostic Contract** ([中文版](docs/agent-guide.zh-CN.md)) |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`SECURITY.md`](SECURITY.md) · [`SUPPORT.md`](SUPPORT.md) | **Contributor Guardrails, Security Boundaries & Support Routing** |

---

## License

Licensed under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) (`LicenseRef-MITNC-1.0`).
