# Contributing to `Account Manager`

[English](CONTRIBUTING.md) · [简体中文](CONTRIBUTING.zh-CN.md) · [AI Agent Guide](AGENTS.md) · [Docs Hub](docs/README.md)

Thank you for contributing to **Account Manager**. Because this repository handles encrypted local vaults, cryptographic key derivation, and browser credential isolation, every change is held to strict correctness, security, and hygiene standards.

---

## Engineering Guardrails

1. **Zero-Warning & Zero-Panic Rust/Web Static Gates**:
   - Rust code (`--no-default-features`, `--features diagnostics,testing`, and default `desktop,mimalloc-alloc`) enforces `deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::panic_in_result_fn, clippy::todo, clippy::unimplemented)` and `unsafe_op_in_unsafe_fn = "deny"`, and must pass `cargo clippy --all-targets -- -D warnings`.
   - Frontend and build/QA scripts must pass `oxlint src scripts tests`, `vue-tsc && vite build`, and `npm run verify:prod`.
   - Production releases must never enable `testing` or `diagnostics` features or ship `.pdb` / COFF debug symbols (`DebugDirectory == 0`).
2. **Cryptographic & Memory Hygiene**:
   - Preserve `Argon2id` (`64 MiB` / `t=3` / `p=1`) + `AES-256-GCM` parameters, `zeroize` key cleanup, `.tmp` + `sync_all` atomic persistence, and constant-time secret comparisons.
   - Never log unredacted passwords, 2FA secrets, Bearer tokens, cookies, or personal `.vault` contents.
3. **Host-Agnostic Scripts & Neutral Configs**:
   - Never hardcode personal drive letters, workstation paths, or host credentials in version-controlled files. Resolve repository paths dynamically (`$PSScriptRoot` / `import.meta.url`).
4. **Version Collision Protection & Release Discipline**:
   - Never overwrite an already tagged release artifact without bumping semver via `npm run version:bump` (or `version:bump:minor` / `version:bump:major`), which updates `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, and `dist-release/RELEASE_LEDGER.json` atomically.
5. **Bilingual Documentation & Contract Parity**:
   - Keep all Markdown documents UTF-8 without BOM, single EOF newline, free of `TODO`/`TBD`/`FIXME` placeholders and local `file:///` URIs.
   - Keep `*.md` and `*.zh-CN.md` pairs synchronized and update `CHANGELOG.md` / `CHANGELOG.zh-CN.md` under `[Unreleased]` for user-facing changes.

---

## Verification Checklist Before Opening a PR

Run all checks from the repository root:

```powershell
# 0. Enable repository Git hooks (.githooks/pre-commit & commit-msg)
npm run hooks:install

# 1. Unit tests & frontend production build
npm test
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml
npm run build

# 2. Zero-warning linters & documentation contract gate
cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
oxlint src scripts tests
npm run docs:verify

# 3. Full audit dashboard & Auto Review quality gate
npm run audit
npm run review:gate
```

PR titles and commit messages must follow Conventional Commits (`<type>(<scope>): <subject>`).
