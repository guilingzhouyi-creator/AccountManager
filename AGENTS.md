# AGENTS.md — `Account Manager`

Desktop offline-first encrypted vault, RFC 6238 TOTP engine, and anti-association browser/proxy launcher built with Vue 3 + TypeScript + Vite (`src/`) and Rust + Tauri v2 (`src-tauri/`), hosted on ReFS Dev Drive (`R:\CODE\google-account-manager`).

> Bilingual Documentation Hub: [`docs/README.md`](docs/README.md) · [`docs/README.zh-CN.md`](docs/README.zh-CN.md) · [`docs/agent-guide.md`](docs/agent-guide.md)

## 1. Architecture & Binaries

- **Core Desktop GUI (`AccountManager-w` / `-m`)**: `src-tauri/src/main.rs` (`default = ["desktop", "mimalloc-alloc"]`, Tauri WebView container, stripped PE32+ zero COFF/DebugDirectory, zero `diagnostics`/`testing` in production).
- **Standalone Portable Bootstrapper (`Account-Manager-w` / `-m`)**: Isolated lightweight Cargo workspace crate `src-tauri/launcher/src/main.rs` (`am-launcher`, Zstd level-19 + pure-Rust `ruzstd` decompression, zero crypto/Tauri/mimalloc overhead, embeds release payloads at build time via `src-tauri/launcher/build.rs`).
- **Modular Subsystems**:
  - Frontend (`src/`): `App.vue` (with `defineAsyncComponent` lazy modals), `composables/` (`useVaultSettings`, `useAccountSelection`, `useAgyOAuthBridge`, `useTotpRegistry`, `useAccountActions`, `useConfirmDialog`), `components/` (`BaseModal`, `ConfirmDialogModal`, `WorkspaceNavbar`, `FilterToolbar`, `VaultDiscoveryList`, cards/tables/modals), `utils/` (including `network.ts`), `constants/`, `assets/cdp/`. Vite production builds drop `console.*` and `debugger` with zero sourcemaps.
  - Rust (`src-tauri/src/`): `crypto.rs` (`AMVT v2` AAD-bound envelope), `vault.rs`, `legacy_upgrade.rs` (quarantined one-way `GACV v1 -> AMVT v2` / `Schema v3` promotion), `totp.rs`, `browser/` (`detector`, `fingerprint`, `geo`, `session`, `launcher/{mod,vault_sync}`), `proxy/`, `logger/` (`mod`, `sanitizer`, `rotation`, plus feature-gated `diagnostics`), `server/` (`mod`, `auth`, `routes`), `shim/` (`mod`, `windows`, `macos`), `commands.rs`, `paths.rs`, `constants.rs`. Production crates enforce `deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::panic_in_result_fn, clippy::todo, clippy::unimplemented)` and `unsafe_op_in_unsafe_fn = "deny"`.
- **User Runtime Data Boundary**: Vault files (`accounts*.vault`), logs (`app.log`, `events.jsonl`, `crash.log`), browser profiles, and `runtime_gateway.json` live under `%USERPROFILE%\.account_manager\` (legacy `.google_account_manager/` is archived once to `.google_account_manager.retired_v02` upon upgrade). Never store or commit real `*.vault` files in the repository.

## 2. R: Dev Drive Toolchain Alignment

- Host toolchain SSOT: `R:\devtools\toolchain-manifest.json` (`devtools status --json`).
- Rust/Cargo uses global `R:\cargo\config.toml` (`x86_64-pc-windows-gnu`, `sccache`, `lld`, `build-dir = "R:/cargo-build/{workspace-path-hash}"`) combined with `src-tauri/.cargo/config.toml` (`CARGO_INCREMENTAL = "0"`, `test-core`, `clippy-strict`).
- Keep all repo scripts path-portable (`$PSScriptRoot` / `import.meta.url`) with zero hardcoded drive letters, workstation paths, or host credentials; macOS builds run natively on macOS (`macos-latest` in CI).

## 3. Standard Commands & Quality Gates

- **Unit tests**: `npm test` (TS) and `cargo test --workspace --no-default-features --manifest-path src-tauri/Cargo.toml`
- **Zero-warning linters**: `npm run lint:web` (`oxlint src scripts tests`), `npm run lint:rust:fmt` (`cargo fmt --check`), `npm run lint:rust` (`cargo clippy --no-default-features --all-targets -- -D warnings`), and `npm run lint:rust:desktop` (`cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`)
- **Production purity gate**: `npm run verify:prod` (`scripts/qa/verify-prod.mjs`: PE32+ zero-COFF/DebugDir, zero `.pdb`, zero `console.*`/sourcemap in `dist/`, zero `diagnostics`/`testing` markers)
- **Docs & storefront gate**: `npm run docs:verify` (bilingual `*.md` / `*.zh-CN.md` parity, links, BOM/EOF, changelog sync, zero host leaks)
- **Frontend build**: `npm run build` (`vue-tsc && vite build`)
- **Full quality audit**: `npm run audit` / `npm run ci:local` (`scripts/qa/audit-all.mjs`, includes platform slicing)
- **Static review**: `npm run review` / `npm run review:gate`
- **Windows release, SBOM & shortcut sync**: `npm run build:w`, `npm run verify:prod`, `node scripts/build/generate-sbom.mjs --platform=windows`, and `npm run shortcut:update`
- **CI/CD**: `.github/workflows/{windows-ci,macos-ci,security-audit,release,labels-sync}.yml` (SHA-pinned actions, `cargo-deny`/`cargo-audit`/`zizmor`, native `macos-latest`, draft-first releases + CycloneDX SBOM + SLSA provenance)
- **Cache cleanup**: `npm run clean:cache` / `npm run clean:deep` (reclaims target/slice caches and prunes legacy binaries)
- **Git hooks**: `core.hooksPath = .githooks` (`pre-commit` + `commit-msg` Conventional Commits; install via `npm run hooks:install`)
