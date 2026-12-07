## Summary

Describe what changed and why. Link related issues (e.g., `Fixes #123`).

## Scope

- [ ] Frontend UI / Composables / Utils (`src/`)
- [ ] Rust Core / Crypto / Vault / Browser / Proxy (`src-tauri/`)
- [ ] Build / Ops / QA Scripts (`scripts/`)
- [ ] Bilingual Documentation & Changelog (`README*.md`, `CHANGELOG*.md`, `docs/`)

## Safety & Contracts

- [ ] No new unredacted credential logging, hardcoded personal paths, or leaked remote endpoints
- [ ] Bilingual `*.md` / `*.zh-CN.md` pairs updated if user-facing behavior or workflows changed
- [ ] User-facing changes documented under `CHANGELOG.md` and `CHANGELOG.zh-CN.md` `[Unreleased]`
- [ ] Commit messages and PR title follow Conventional Commits (`<type>(<scope>): <subject>`)

## Verification Gate

- [ ] `npm test` and `cargo test --no-default-features --manifest-path src-tauri/Cargo.toml` pass
- [ ] `cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings` and `oxlint src scripts tests` pass
- [ ] `npm run docs:verify` and `npm run audit` pass
- [ ] `npm run review:gate` passes
