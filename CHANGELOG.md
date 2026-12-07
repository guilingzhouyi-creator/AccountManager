# Changelog

> [English](CHANGELOG.md) · [简体中文更新日志](CHANGELOG.zh-CN.md) · [README](README.md) · [简体中文简介](README.zh-CN.md)

All notable user-facing improvements, security hardenings, and architectural milestones in **Account Manager (账号管理器)** are documented in this file.
Format inspired by [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Individual release manifests and checksum archives live under [`docs/releases/`](docs/releases/).

## [Unreleased]

### Added
- **Bilingual Storefront, Documentation Hub & Release Dossiers**: Added paired English/Simplified Chinese `README*.md`, `CHANGELOG*.md`, `CONTRIBUTING*.md`, `SECURITY*.md`, `SUPPORT*.md`, `CODE_OF_CONDUCT*.md`, `LICENSE`, `deny.toml`, [`docs/`](docs/README.md) guides, [`docs/releases/`](docs/releases/v0.2.3.md), and automated `npm run docs:verify` documentation contract validation.
- **Unified Dev Drive Workspace & Portable Shortcut Tooling**: Migrated workspace configuration to ReFS Dev Drive standards (`.editorconfig`, `.vscode/settings.json`, `AGENTS.md`, `src-tauri/.cargo/config.toml`), added `npm run shortcut:update`, and refactored `scripts/ops/update-desktop-shortcut.ps1` to resolve paths dynamically without hardcoded drive letters.
- **Maint-Aligned CI/CD, Security Audit & Provenance Release Pipeline**: Added `.github/workflows/security-audit.yml` (`cargo-audit`, `cargo-deny`, `zizmor`, commit/hygiene gates) and `scripts/build/generate-sbom.mjs` (CycloneDX 1.5), and upgraded `windows-ci.yml`, `macos-ci.yml`, and `release.yml` with SHA-pinned Actions, least-privilege permissions, tag/manifest/changelog parity checks, draft-first immutable releases, and SLSA build provenance attestations.

### Changed
- **Unified Account Manager Rebrand, Zero-Panic Release Stripping & Toolchain Parity**:
  - Unified product, window, shortcut, and binary naming cleanly under **Account Manager / 账号管理器** (`AccountManager-w.exe`, `Account-Manager-w.exe`, `AccountManager-m.app`, `com.local.accountmanager`), removed Google/ChatGPT brand splits in favor of unified multi-account lists with custom `login_url`, and migrated runtime storage to `~/.account_manager/` with automatic lossless migration from legacy `~/.google_account_manager/`.
  - Aligned toolchain and release purity with `Maint`: enabled `mimalloc-alloc`, enforced workspace-wide `unwrap_used`/`expect_used`/`panic`/`unsafe_op_in_unsafe_fn` = `deny`, moved optional `diagnostics` and `testing` wrappers behind Cargo feature flags so production binaries ship logging-only (`app.log`, `events.jsonl`, `crash.log`), dropped `console.*`/`debugger` and sourcemaps from Vite production builds, added linker symbol stripping (`-s` / `/DEBUG:NONE` / `-Wl,-dead_strip`), and added automated `npm run verify:prod` PE32+ zero-COFF/DebugDirectory checks + extended `npm run clean:deep` disk reclamation.
- **ASCII English Headless Telemetry, Diagnostics & Safe `list` CLI**: Standardized all low-level runtime logs (`app.log`, `events.jsonl`, `crash.log`, panic hook, `log_from_frontend`), `WindowState::fmt`, `gam-agent-diagnostics/v1` anomalies and `proxy.client_name`, and all headless CLI subcommands to strict ASCII English with normalized subsystem tags (`PROXY`, `WINDOW`, `CLI`, `VERSION`, `SHIM`, `MAIN`, `PANIC`); masked `password` output in CLI `list` behind an explicit `--reveal-secrets` flag while keeping desktop UI labels localized; and added automated logger/diagnostic ASCII regression checks.
- **Modularization, Native macOS OAuth Takeover & Static Gate Hardening**: Implemented native macOS Agy Studio browser OAuth takeover parity (`CoreFoundation`/`CoreServices` Launch Services handler backup/restore + `lsregister`, `CFBundleURLTypes` for `http`/`https`, `tauri::RunEvent::Opened` URL routing, non-recursive browser passthrough, desktop Tauri bundle build for `GoogleAccountManager-m`, and single-instance `--oauth-url` forwarding); split monolithic `src-tauri/src/logger.rs` into `logger/{mod,sanitizer,rotation,diagnostics}.rs`; extracted Vue 3 composables (`useVaultSettings`, `useAccountSelection`, `useAgyOAuthBridge`); removed obsolete remote Linux SSH tooling (`remote-verify.mjs`, `remote:*`, `buildMacOSRemote`); added `license = "MIT"` and patched `Cargo.lock` advisories; and eliminated all Clippy `-D warnings` (including macOS `scutil` `strip_prefix`), `rustfmt`, and Oxlint warnings.

---

## [0.2.3] - 2026-11-20

### Added
- **Workspace Script Taxonomy & Log Viewer Diagnostics**: Reorganized operational scripts under `scripts/{build,ops,qa}/`, added `scripts/ops/clean-cache.mjs` for incremental/target cache hygiene, and expanded `LogViewerModal.vue` with structured Agent diagnostic bundle export and log maintenance actions (`1cb93cc`).

### Fixed
- **Clipboard Auto-Clear, Server Gateway & Vault Durability**: Hardened loopback HTTP gateway authentication (`server.rs`), enhanced sensitive clipboard clearing (`clipboard.ts`), and strengthened browser/proxy session synchronization (`vault.rs`, `browser/launcher.rs`).

## [0.2.2] - 2026-11-11

### Added
- **Batch Selection UX & Teleported Popovers**: Added Shift-click range selection, `Ctrl+I` / UI invert selection (`selection.ts`), viewport-clamped teleported sort/group popovers (`popover.ts`), and synchronized hidden-selection count indicators (`1942387`, `612db6c`).

## [0.2.1] - 2026-11-06

### Added
- **Dense Table Notes Column & UI Refinements**: Added inline `notes` column display and quick inspection in `AccountTable.vue` alongside updated Windows installer/portable release packages (`025b650`).

## [0.2.0] - 2026-11-06

### Added
- **OAuth Modal Fuzzy Search & Compact Layout**: Added instant fuzzy filtering across email, alias, proxy node, and notes in `OAuthModal.vue` with prioritized unauthenticated account sorting (`ba57e95`).

## [0.1.7] - 2026-11-06

### Fixed
- **Smart Fill Assistant via Edge Compatibility**: Restored smart fill assistant behavior for Microsoft Edge profiles and removed conflicting Chromium startup warning flags (`a4ecacb`).

## [0.1.6] - 2026-11-06

### Added
- **Manual-by-Default Smart Fill Assistant**: Re-introduced safe, explicit manual-trigger credential fill controls in `autologin.js` without automatic unprompted submission (`fe5bd35`).

## [0.1.5] - 2026-11-06

### Fixed
- **Google Sign-In & OAuth Botguard Resilience**: Hardened browser launch arguments and CDP injection heuristics to prevent Google Botguard rejections during OAuth sign-in (`c99057e`, `f47108f`).

## [0.1.4] - 2026-11-06

### Added
- **Batch Rename, Group Increment Rules & Desktop Shortcut Helper**: Added sequential group alias generation (`XX1`, `XX2`...) and `BatchRenameModal.vue`, fixed startup window stretch flicker, and added `update-desktop-shortcut.ps1` (`2803578`, `96c521d`, `1a94ce7`, `f753443`).

## [0.1.3] - 2026-11-06

### Security
- **Deep Browser Fingerprint & Stealth Hardening (`inject.js`)**: Added WebGL `readPixels`, OffscreenCanvas, AudioContext, ClientRects, TextMetrics, Keyboard/Font/SpeechSynthesis probes, WebGPU Metal alignment on macOS, dynamic iframe realm synchronization, and worker scope parity (`8e670db`, `4f3d376`, `3b3722b`, `90ea793`, `0959fa9`, `6f361b1`, `fddccdc`).

## [0.1.2] - 2026-11-05

### Security
- **DNS Leak Prevention, Closure Isolation & Structured Dual-Sink Logging**: Blocked non-proxied UDP/QUIC DNS leaks, removed global `window` credential exposure, added `events.jsonl` companion logs with UTF-8 safe redaction, and added WebRTC/Win32 timezone alignment (`b24dd66`, `46744c8`, `e3b971b`, `34b1b00`, `a44f547`, `4da6095`, `cb54d62`).

## [0.1.1] - 2026-11-05

### Added
- **Version Collision Guard & macOS CI Alignment**: Added 4-dimension release collision detection (`version-tracker.mjs`, `RELEASE_LEDGER.json`), fixed NSIS bundle version matching, and stabilized macOS Universal 2 CI (`d0ae6f2`, `5b3fa49`, `eccab6f`).

## [0.1.0] - 2026-11-04

### Added
- **Initial Production Release**: Launched offline `.vault` encrypted storage (`Argon2id` + `AES-256-GCM` + `zeroize`), RFC 6238 TOTP generator, multi-format clipboard parser, Clash/Mihomo proxy discovery, modularized `browser/` and `proxy/` Rust subsystems, Agy Studio OAuth URL shim, Windows NSIS/portable packaging, and macOS source slicing (`ef36852`, `ec834fd`, `66ec7db`, `da60eed`).
