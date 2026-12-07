# AGENTS.md — `google-account-manager`

Desktop offline-first encrypted vault, RFC 6238 TOTP engine, and anti-association browser/proxy launcher built with Vue 3 + TypeScript + Vite (`src/`) and Rust + Tauri v2 (`src-tauri/`), hosted on ReFS Dev Drive (`R:\CODE\google-account-manager`).

> Bilingual Documentation Hub: [`docs/README.md`](docs/README.md) · [`docs/README.zh-CN.md`](docs/README.zh-CN.md) · [`docs/agent-guide.md`](docs/agent-guide.md)

## 1. Architecture & Binaries

- **Core Desktop GUI (`GoogleAccountManager-w` / `-m`)**: `src-tauri/src/main.rs` (`default = ["desktop"]`, Tauri WebView container).
- **Standalone Portable Bootstrapper (`Google-Account-Manager-w` / `-m`)**: `src-tauri/src/bin/standalone.rs` (`--no-default-features`, embeds compressed release payloads at build time via `src-tauri/build.rs`).
- **Modular Subsystems**:
  - Frontend (`src/`): `App.vue`, `composables/` (`useVaultSettings`, `useAccountSelection`, `useAgyOAuthBridge`), `components/`, `utils/`, `constants/`, `assets/cdp/`.
  - Rust (`src-tauri/src/`): `crypto.rs`, `vault.rs`, `totp.rs`, `browser/`, `proxy/`, `logger/` (`mod`, `sanitizer`, `rotation`, `diagnostics`), `server.rs`, `shim.rs`, `commands.rs`, `paths.rs`, `constants.rs`.
- **User Runtime Data Boundary**: Vault files (`accounts*.vault`), logs (`app.log`, `events.jsonl`, `crash.log`), browser profiles, and `runtime_gateway.json` live strictly under `%USERPROFILE%\.google_account_manager\`. Never store or commit real `*.vault` files in the repository.

## 2. R: Dev Drive Toolchain Alignment

- Host toolchain SSOT: `R:\devtools\toolchain-manifest.json` (`devtools status --json`).
- Rust/Cargo uses global `R:\cargo\config.toml` (`x86_64-pc-windows-gnu`, `sccache`, `lld`, `build-dir = "R:/cargo-build/{workspace-path-hash}"`) combined with `src-tauri/.cargo/config.toml` (`CARGO_INCREMENTAL = "0"`, `test-core`, `clippy-strict`).
- Keep all repo scripts path-portable (`$PSScriptRoot` / `import.meta.url`) with zero hardcoded drive letters, workstation paths, or host credentials; macOS builds run natively on macOS (`macos-latest` in CI).

## 3. Standard Commands & Quality Gates

- **Unit tests**: `npm test` (TS) and `cargo test --no-default-features --manifest-path src-tauri/Cargo.toml`
- **Zero-warning linters**: `npm run lint:web` (`oxlint src scripts tests`), `npm run lint:rust:fmt` (`cargo fmt --check`), `npm run lint:rust` (`cargo clippy --no-default-features --all-targets -- -D warnings`), and `npm run lint:rust:desktop` (`cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`)
- **Docs & storefront gate**: `npm run docs:verify` (bilingual `*.md` / `*.zh-CN.md` parity, links, BOM/EOF, changelog sync, zero host leaks)
- **Frontend build**: `npm run build` (`vue-tsc && vite build`)
- **Full quality audit**: `npm run audit` / `npm run ci:local` (`scripts/qa/audit-all.mjs`, includes platform slicing)
- **Static review**: `npm run review` / `npm run review:gate`
- **Windows release, SBOM & shortcut sync**: `npm run build:w`, `node scripts/build/generate-sbom.mjs --platform=windows`, and `npm run shortcut:update`
- **CI/CD**: `.github/workflows/{windows-ci,macos-ci,security-audit,release,labels-sync}.yml` (SHA-pinned actions, `cargo-deny`/`cargo-audit`/`zizmor`, native `macos-latest`, draft-first releases + CycloneDX SBOM + SLSA provenance)
- **Cache cleanup**: `npm run clean:cache`
- **Git hooks**: `core.hooksPath = .githooks` (`pre-commit` + `commit-msg` Conventional Commits; install via `npm run hooks:install`)
