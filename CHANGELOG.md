# Changelog

> [English](CHANGELOG.md) · [简体中文更新日志](CHANGELOG.zh-CN.md) · [README](README.md) · [简体中文简介](README.zh-CN.md)

All notable user-facing improvements, security hardenings, and architectural milestones in **Account Manager (账号管理器)** are documented in this file.
Format inspired by [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Individual release manifests and checksum archives live under [`docs/releases/`](docs/releases/).

## [Unreleased]

_No unreleased changes yet._

---

## [0.3.1] - 2026-12-09

### Changed
- **Modular Vue 3 Frontend Decoupling (`18,100` -> `16,672` LOC in `src/`)**:
  - Split [`src/App.vue`](src/App.vue) (`2,213` -> `1,047` lines) by extracting [`WorkspaceNavbar.vue`](src/components/WorkspaceNavbar.vue) and [`FilterToolbar.vue`](src/components/FilterToolbar.vue), and split [`VaultUnlock.vue`](src/components/VaultUnlock.vue) (`1,666` -> `1,275` lines) by extracting [`VaultDiscoveryList.vue`](src/components/VaultDiscoveryList.vue).
  - Converted all 7 heavy workspace modals in `App.vue` (`AccountModal`, `ProxyNodeModal`, `ExportImportModal`, `OAuthModal`, `LogViewerModal`, `GroupManagerModal`, `BatchRenameModal`) to `defineAsyncComponent` lazy-loaded chunks.
- **Unified Dark Non-Blocking Modals & Shared Composables**:
  - Consolidated shared modal/spin styles into [`src/styles.css`](src/styles.css), introduced [`BaseModal.vue`](src/components/BaseModal.vue) (stacked `Esc` key handling + scroll locking), and replaced all 13 blocking native `window.confirm()` / `alert()` dialogs across `App.vue`, `GroupManagerModal.vue`, `ProxyNodeModal.vue`, and `LogViewerModal.vue` with [`useConfirmDialog.ts`](src/composables/useConfirmDialog.ts) + [`ConfirmDialogModal.vue`](src/components/ConfirmDialogModal.vue) and inline error banners.
  - Extracted singleton [`useTotpRegistry.ts`](src/composables/useTotpRegistry.ts) (single shared 30-second countdown ticker + per-secret deduplicated cache), [`useAccountActions.ts`](src/composables/useAccountActions.ts), and [`src/utils/network.ts`](src/utils/network.ts) (`isLoopbackProxyUrl`) with unit coverage in [`tests/network.test.ts`](tests/network.test.ts).

### Removed
- **Dead Contracts, Mock Probe Object & Obsolete CSS**:
  - Dropped unused `DiagnosticAnomaly` and `AgentDiagnosticReport` types from [`src/types.ts`](src/types.ts), unified `UsageInfo` with [`src/utils/parser.ts`](src/utils/parser.ts), replaced `openProxyEnvModal()`'s fake 24-field `AccountEntity` placeholder with nullable `ProxyNodeModal` global probe support, removed the dead `exportPlatform` empty `<select>` in `ExportImportModal.vue`, simplified `GroupBadge.vue`, removed noisy `console.debug` logs from `useAgyOAuthBridge.ts`, and deleted obsolete `.google`/`.chatgpt`/`.other` card/table styles.

---

## [0.3.0] - 2026-12-08

> **Breaking Forward-Only Storage Cutover**: Upgrading an existing vault to `v0.3.0` (`AMVT v2` / `Schema v3`) is **one-way and non-downgradable**. Older releases (`<= v0.2.4`) cannot read or write upgraded `AMVT` vaults. An encrypted cold snapshot (`<vault>.v02_archive.bak`) is saved automatically before promoting any `GACV v1` vault.

### Breaking Changes & Removed Legacy Compatibility
- **New `AMVT` v2 AAD-Bound Container Format (`src-tauri/src/crypto.rs`, `constants.rs`)**: Replaced legacy `GACV v1` header with a 64-byte header (`AMVT[4] + Version=2[2] + Flags[2] + MinAppVersion[4] + Salt[32] + Nonce[12] + Reserved[8]`) authenticated in full via AES-256-GCM AAD. Normal decryption strictly rejects `GACV` containers, forged lower versions, higher container versions, and higher `MinAppVersion` locks.
- **Retired Canonical Aliases & Legacy Runtime Fallbacks**:
  - Removed `GoogleAccount` and `AccountRecord` type aliases across Rust (`models.rs`, `vault.rs`, `commands.rs`, `server/routes.rs`, `main.rs`) and TypeScript (`src/`, `tests/`) in favor of unified `AccountEntity`.
  - Removed legacy Serde field aliases (`account`, `secret_key`, `initial_secret_key`, `note`, `category`, `tag`) from canonical `AccountEntity` deserialization.
  - Replaced obsolete `GAMV2 || n >= 48` vault header checks and `"Google 账号保险箱"` strings in `src-tauri/src/dialog.rs` with strict `inspect_vault_header()` checks (`AMVT v2` / upgradable `GACV v1`) and unified `"账号管理器保险箱"` prompts.
  - Removed legacy `GoogleAccountManager` registry cleanup and filters in `src-tauri/src/shim/windows.rs`.

### Added
- **Quarantined One-Way Forward Upgrader (`src-tauri/src/legacy_upgrade.rs`) & Schema `v3`**:
  - Added Vault Schema `v3` (`vault_id`, `min_app_version`, `upgraded_from_version`, `upgraded_at`) with dual-layer downgrade blocking (`MinimumAppVersionRequired` + `VaultError::DowngradeBlocked`).
  - Unlocking a legacy `GACV v1` vault verifies the master password, writes an atomic cold backup (`<vault>.v02_archive.bak`), converts old JSON aliases, backfills missing UUIDs, timestamps, and explicit `login_url` endpoints from legacy `account_type`, re-keys with a fresh Argon2id salt, and seals irreversibly as `AMVT v2 / Schema v3`.
- **One-Time Legacy Directory Retirement (`src-tauri/src/paths.rs`)**: `ensure_migrated_dir()` writes `.migrated_from_legacy_v3` and retires `~/.google_account_manager` cleanly to `~/.google_account_manager.retired_v02` instead of running ongoing fallback scans.
- **Repository Storefront Alignment**: Populated GitHub `AccountManager` About description, homepage link, Discussions, and 17 repository Topics, and aligned all repository links to `guilingzhouyi-creator/AccountManager`.

---

## [0.2.4] - 2026-12-08

### Added
- **Bilingual Storefront, Documentation Hub & Release Dossiers**: Added paired English/Simplified Chinese `README*.md`, `CHANGELOG*.md`, `CONTRIBUTING*.md`, `SECURITY*.md`, `SUPPORT*.md`, `CODE_OF_CONDUCT*.md`, `LICENSE`, `deny.toml`, [`docs/`](docs/README.md) guides, [`docs/releases/v0.2.4.md`](docs/releases/v0.2.4.md), and automated `npm run docs:verify` documentation contract validation.
- **Stealth Fingerprint Parity & 25-Region Geo Alignment**: Hardened `src/assets/cdp/inject.js` (Metal/ANGLE WebGPU alignment, Canvas/Audio/Hardware/prototype protection with auth-domain bypass), added Chromium OS-platform fingerprint presets (`src-tauri/src/browser/fingerprint.rs`), and expanded IP geolocation/timezone/locale alignment across 25 regions (`src-tauri/src/browser/geo.rs`).
- **Dynamic Proxy Subscription IP Binding & Agy Studio OAuth State Persistence**: Replaced hardcoded Agy Studio IP bindings with live local proxy subscription and Clash/Mihomo controller node probing (`src-tauri/src/proxy/`), and persisted bilateral `oauth_authorized` states (`c3d4265`).
- **Cross-Platform Install Adaptation & Automated Packaging Helpers**: Configured explicit Windows NSIS `currentUser` install mode and `downloadBootstrapper` WebView2 adaptation (`src-tauri/tauri.conf.json`), upgraded `快捷方式创建助手.bat` / `卸载快捷方式.bat` (`/silent` support) & `使用与安装说明.txt`, and bundled `INSTALL-macOS.txt` + `install-macos.sh` (Gatekeeper `xattr -cr` removal, `/Applications` installation, Launch Services refresh) inside `Account-Manager-m.tar.gz`.
- **Unified Dev Drive Workspace & Maint-Aligned Security Pipeline**: Standardized workspace configs (`.editorconfig`, `.vscode/settings.json`, `AGENTS.md`, `src-tauri/.cargo/config.toml`), added `npm run shortcut:update` with host-agnostic path resolution, `.github/workflows/security-audit.yml` (`cargo-audit`, `cargo-deny`, `zizmor`, commit/hygiene gates), CycloneDX 1.5 SBOM generation (`scripts/build/generate-sbom.mjs`), and draft-first immutable `release.yml` with SLSA build provenance attestations.

### Changed
- **Unified Account Manager Rebrand, `am-launcher` Zstd Extractor & Release Stripping**:
  - Unified product, window, shortcut, and binary naming cleanly under **Account Manager / 账号管理器** (`AccountManager-w.exe`, `Account-Manager-w.exe`, `AccountManager-m.app`, `com.local.accountmanager`), removed brand splits in favor of custom `login_url`, and migrated runtime storage to `~/.account_manager/` with automatic lossless migration from legacy `~/.google_account_manager/`.
  - Extracted `Account-Manager-w` / `Account-Manager-m` into dedicated Cargo workspace crate `src-tauri/launcher/` (`am-launcher`, Zstd level-19 + pure-Rust `ruzstd` decompression, decoupled from Tauri/crypto/mimalloc), enabled `mimalloc-alloc`, enforced workspace-wide `unwrap_used`/`expect_used`/`panic`/`unsafe_op_in_unsafe_fn` = `deny`, gated `diagnostics` & `testing` behind Cargo features, stripped Web `console.*`/`debugger`/sourcemaps and PE/Mach-O debug symbols (`npm run verify:prod`), and enforced `Cargo.lock` sync during `npm run version:bump`.
- **ASCII English Headless Telemetry, Diagnostics & Safe `list` CLI**: Standardized runtime logs (`app.log`, `events.jsonl`, `crash.log`), `WindowState::fmt`, `gam-agent-diagnostics/v1`, and CLI subcommands to strict ASCII English with normalized subsystem tags (`PROXY`, `WINDOW`, `CLI`, `VERSION`, `SHIM`, `MAIN`, `PANIC`); masked passwords behind `--reveal-secrets` while keeping desktop UI localized.
- **Modular Core, Native macOS OAuth Takeover & Dependency Upgrades**: Modularized `src-tauri/src/` into `browser/launcher/{mod,vault_sync,tests}.rs`, `server/{mod,auth,routes,tests}.rs`, `shim/{mod,windows,macos,tests}.rs`, and `logger/{mod,sanitizer,rotation,diagnostics,tests}.rs`; extracted Vue 3 composables (`useVaultSettings`, `useAccountSelection`, `useAgyOAuthBridge`); implemented native macOS Launch Services (`CoreFoundation`/`CoreServices`) OAuth takeover parity (`shim/macos.rs`); removed obsolete remote Linux SSH scripts; upgraded `argon2` (`0.6.0`), `@vitejs/plugin-vue` (`6.1.1`), and `vue-tsc` (`3.4.0`); and achieved 0 warnings across Clippy, `rustfmt`, `oxlint`, and 166 automated tests (`59 TS + 107 Rust`).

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
