# AGENTS.md — `google-account-manager`

Desktop secure vault & anti-association browser/proxy launcher built with Vue 3 + TypeScript + Vite (`src/`) and Rust + Tauri v2 (`src-tauri/`), hosted on ReFS Dev Drive (`R:\CODE\google-account-manager`).

## 1. Architecture & Binaries

- **Core Desktop GUI (`GoogleAccountManager-w`)**: `src-tauri/src/main.rs` (`default` feature = `["desktop"]`, embeds Tauri WebView2 UI from `dist/`).
- **Standalone Portable Bootstrapper (`Google-Account-Manager-w`)**: `src-tauri/src/bin/standalone.rs` (`--no-default-features`, compresses and embeds `GoogleAccountManager-w.exe` + `WebView2Loader.dll` at build time via `src-tauri/build.rs`).
- **User Runtime Data Boundary**: Vault files (`accounts*.vault`), logs, browser profiles, and `window_state.json` live under `%USERPROFILE%\.google_account_manager\` (managed by `src-tauri/src/paths.rs`). Never store or commit real `*.vault` files in the repository.

## 2. R: Dev Drive Toolchain Alignment

- Host toolchain SSOT: `R:\devtools\toolchain-manifest.json` (verify via `devtools status --json`).
- Rust/Cargo uses global `R:\cargo\config.toml` (`x86_64-pc-windows-gnu`, `sccache`, `lld`, `build-dir = "R:/cargo-build/{workspace-path-hash}"`) combined with `src-tauri/.cargo/config.toml` (`CARGO_INCREMENTAL = "0"`).
- JS/NPM caches live on `R:\npm-cache`; Vite cache stays local in `.vite_cache/`.
- Keep all repo scripts path-portable (resolve from `$PSScriptRoot` / `import.meta.url` — never hardcode drive letters or `C:\CODE_game-development`).

## 3. Standard Commands

- **Unit tests**: `npm test` (Node TS tests) and `cargo test --no-default-features --manifest-path src-tauri/Cargo.toml`
- **Frontend build**: `npm run build` (`vue-tsc && vite build`)
- **Full quality audit**: `npm run audit` (or `node scripts/qa/audit-all.mjs --fast`)
- **Static review**: `npm run review` / `npm run review:gate` (uses sibling `../vscode-extensions/auto-refactor/dist/index.js`)
- **Windows release build**: `npm run build:w` -> outputs to `dist-release/windows/`
- **Desktop shortcut sync**: `npm run shortcut:update` -> updates `[Desktop]\Google 账号管理保险箱.lnk` to `dist-release/windows/GoogleAccountManager-w.exe`
- **Cache cleanup**: `npm run clean:cache`
- **Git hooks**: `core.hooksPath = .githooks` (`pre-commit` + `commit-msg` Conventional Commits; install via `npm run hooks:install`)
