# Account Manager

> **Offline-First, Zero-Knowledge Encrypted Account Vault, Live RFC 6238 TOTP Engine, Isolated Fingerprint Browser Launcher & Proxy Orchestrator.**
>
> Last Verified: 2026-12-07 (`v0.2.3`)

[English](README.md) · [简体中文](README.zh-CN.md) · [Docs Hub](docs/README.md) · [Changelog (EN)](CHANGELOG.md) · [更新日志 (中文)](CHANGELOG.zh-CN.md) · [For AI Agents](AGENTS.md) · [Architecture](docs/architecture.md) · [Security & Cryptography](docs/security-and-cryptography.md) · [Release & Packaging](docs/release-and-packaging.md)

[![Windows CI](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/windows-ci.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/windows-ci.yml)
[![macOS CI](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/macos-ci.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/macos-ci.yml)
[![Security Audit](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/security-audit.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/security-audit.yml)
[![Release](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/release.yml/badge.svg)](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/release.yml)
![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20macOS%20Universal%202-0078D6?style=flat-square)
![Stack](https://img.shields.io/badge/stack-Vue%203%20%2B%20Tauri%202.1%20%2B%20Rust-DEA584?style=flat-square)
![Tests](https://img.shields.io/badge/tests-155%20passed%20(57%20TS%20%2B%2098%20Rust)-2EA043?style=flat-square)
![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)

---

## Why `Account Manager`?

Managing multi-account credentials and browser sessions in cloud vaults or shared browser profiles introduces severe operational risks: centralized breach exposure, cross-account cookie/fingerprint correlation, manual 2FA look-ups, and brittle clipboard exports.

`Account Manager` combines a **Vue 3 + TypeScript** frontend with a **Rust + Tauri 2.1** (`mimalloc`) security core around five practical guarantees:

| Pillar | What You Get Out of the Box |
| :--- | :--- |
| **Portable Offline `.vault`** | Zero cloud sync, zero telemetry egress. All credentials live in a single authenticated binary vault (`%USERPROFILE%\.account_manager\accounts.vault`, with automatic lossless migration from legacy `.google_account_manager`) with atomic `.tmp` + `sync_all` persistence and rolling backups. |
| **Bank-Grade Cryptography** | **Argon2id** (`m=64 MiB`, `t=3`, `p=1`) key derivation + **AES-256-GCM** AEAD encryption + automatic `zeroize` scrubbing on lock or drop. |
| **Live RFC 6238 TOTP** | Millisecond-aligned 6-digit 2FA token generation with synchronized 30-second countdown ring and critical 5-second visual warning. |
| **Anti-Association Isolation** | Per-account Chromium `User Data Dir`, deterministic hardware/WebGPU/Canvas/Audio stealth profile, automatic credential scrubbing on inactive profiles, and live Clash/Mihomo/v2rayN proxy node probing & switching. |
| **Agy Studio OAuth Shim** | Optional URL protocol interceptor (`--register-shim`) that captures OAuth flows, wakes the vault without breaking maximized window geometry, prioritizes unauthenticated accounts, and records `oauth_authorized` status. |

---

## Architecture

```mermaid
flowchart LR
    UI["Vue 3 + TypeScript UI<br/>(App.vue + composables/ + components/)"] -->|"Tauri IPC (primary)"| Cmds["Rust Commands<br/>(commands.rs)"]
    UI -->|"Loopback HTTP + Bearer Token (fallback)"| Server["Local HTTP Gateway<br/>(server.rs · 127.0.0.1:28888)"]
    Cmds --> Core["Core Engine (account_manager_core)"]
    Server --> Core
    Core --> Vault["Crypto & Vault<br/>(crypto.rs · vault.rs · totp.rs)"]
    Core --> Browser["Browser Isolation<br/>(browser/{detector,fingerprint,geo,launcher,session}.rs)"]
    Core --> Proxy["Proxy Orchestrator<br/>(proxy/{types,discovery,controller,parser,allocator}.rs)"]
    Core --> Logger["Logging System<br/>(logger/{mod,sanitizer,rotation}.rs)"]
    Vault --> Disk["~/.account_manager/*.vault"]
    Browser --> Chromium["Isolated Chromium Profile + CDP Stealth"]
```

- **Desktop GUI (`AccountManager-w` / `AccountManager-m`)**: Tauri v2 WebView2/WKWebView desktop shell (`default = ["desktop", "mimalloc-alloc"]`), stripped PE32+ binaries (`DebugDirectory == 0`, zero COFF symbols, zero `diagnostics`/`testing` code in release).
- **Standalone Portable Bootstrapper (`Account-Manager-w` / `Account-Manager-m`)**: `--no-default-features --features mimalloc-alloc` single-file self-extracting launcher embedding compressed runtime payloads (`--version` prints `vX.Y.Zw` / `vX.Y.Zm`).

---

## Quick Start

### Option A — Prebuilt Binaries

- **Windows (`vX.Y.Zw`)**:
  - **Installer**: `Account-Manager-vX.Y.Z-windows-x64-setup.exe` (NSIS per-user install, no UAC elevation required).
  - **Portable ZIP**: `Account-Manager-vX.Y.Z-windows-x64.zip` (extract and launch `Account-Manager-w.exe`, or run `快捷方式创建助手.bat`).
- **macOS (`vX.Y.Zm`)**:
  - Extract `Account-Manager-m.tar.gz` and copy `AccountManager-m.app` (Universal 2: Apple Silicon + Intel) to `/Applications`.

See [`docs/release-and-packaging.md`](docs/release-and-packaging.md) and [`CHANGELOG.md`](CHANGELOG.md) for artifact manifests and `SHA256SUMS.txt` verification.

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
| `src-tauri/` | Rust security core (`crypto`, `vault`, `totp`, `browser/`, `proxy/`, `logger/`, `server`, `shim`, `commands`, `bin/standalone`) |
| `scripts/` | Organized build, ops & QA tooling (`build/`, `ops/`, `qa/`, `lib/`, `assets/`) |
| `tests/` | Node.js native TS test suites (`npm test`) |
| [`docs/README.md`](docs/README.md) · [`docs/README.zh-CN.md`](docs/README.zh-CN.md) | **Unified Bilingual Documentation Hub & Reading Map** |
| [`CHANGELOG.md`](CHANGELOG.md) · [`CHANGELOG.zh-CN.md`](CHANGELOG.zh-CN.md) | **Bilingual Release Notes & Version History (`v0.1.0` .. `v0.2.3`)** |
| [`AGENTS.md`](AGENTS.md) · [`docs/agent-guide.md`](docs/agent-guide.md) | **AI Agent Orientation & Diagnostic Contract** ([中文版](docs/agent-guide.zh-CN.md)) |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`SECURITY.md`](SECURITY.md) · [`SUPPORT.md`](SUPPORT.md) | **Contributor Guardrails, Security Boundaries & Support Routing** |

---

## License

Licensed under the [MIT License](LICENSE).
