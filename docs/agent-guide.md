# AI Agent Operating Guide

> [English](agent-guide.md) · [简体中文](agent-guide.zh-CN.md) · [Root AGENTS.md](../AGENTS.md) · [Docs Hub](README.md)

This guide defines the logging artifacts, runtime boundaries, and verification commands for AI coding agents working in `Account Manager`.

---

## 1. Runtime Data & Privacy Boundaries

- **Never commit user data**: Real vaults (`*.vault`), browser profiles (`browsers/`), runtime logs (`logs/`), and `runtime_gateway.json` live under `%USERPROFILE%\.account_manager\` (or `~/.account_manager/`, automatically migrated from legacy `.google_account_manager/`).
- **Never commit build artifacts**: Keep `dist/`, `dist-packages/`, `src-tauri/target/`, and `node_modules/` untracked. Only `dist-release/RELEASE_LEDGER.json` is tracked under `dist-release/`.
- **Host-agnostic scripts**: Never hardcode drive letters, workstation paths, or host credentials inside scripts. Use `$PSScriptRoot` / `import.meta.url` relative resolution.

---

## 2. Headless Telemetry & Release Purity

All headless runtime telemetry (`app.log`, `events.jsonl`, `crash.log`) and standalone CLI subcommands (`--help`, `list`, `totp`, `server`, `create`, `add`, `register-shim`, `unregister-shim`, `--version`) emit **strict ASCII English** (zero CJK characters, zero decorative emojis) with stable subsystem tags (`MAIN`, `SERVER`, `OAUTH`, `SHIM`, `BROWSER`, `PROXY`, `VAULT`, `WINDOW`, `LOGGER`, `CLI`, `VERSION`, `PANIC`). Desktop GUI modals and toasts remain localized separately for interactive users.

Production release binaries exclude the optional `diagnostics` and `testing` Cargo features, strip COFF/DebugDirectory symbols (`PointerToSymbolTable == 0`, `DebugDirectory == 0`, zero `.pdb`), and drop `console.*` / `debugger` / sourcemaps from `dist/` (`npm run verify:prod`).

`list` masks account `password` and 2FA secrets (`two_factor_secret`) by default; pass `--reveal-secrets` explicitly only when plaintext password inspection is required.

| Artifact / Endpoint | Format | Purpose |
| :--- | :--- | :--- |
| `~/.account_manager/logs/app.log` | Text (`[ts] [LVL] [PID:n] [file:line] msg`) | Human-readable sanitized log with gzip rotation (`MAX_LOG_SIZE = 10 MiB`, 5 backups) |
| `~/.account_manager/logs/events.jsonl` | JSON Lines (`LogEventRecord`) | Machine-parseable events with `session`, `pid`, `tid`, `subsystem`, `src`, `repeat_count` |
| `~/.account_manager/logs/crash.log` | Text | Lock-free panic dump (`try_lock()`) captured on unhandled Rust panics |
| `~/.account_manager/runtime_gateway.json` | JSON | Active loopback gateway `{ port, token, pid }` |
| `--features diagnostics` *(dev-only)* | JSON (`gam-agent-diagnostics/v1`) | Optional diagnostic snapshot (`generate_agent_diagnostic_json()`), stripped from production release |

---

## 3. Standard Verification Matrix

```powershell
# Fast verification (tests + build + version check + docs contract)
npm test
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml
npm run build
npm run docs:verify

# Zero-warning static gates
cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
oxlint src scripts tests

# Full pre-release dashboard (includes Windows/macOS source slicing)
npm run audit
npm run review:gate
```
