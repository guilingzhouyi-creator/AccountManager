# Security Policy

[English](SECURITY.md) · [简体中文](SECURITY.zh-CN.md) · [Architecture](docs/security-and-cryptography.md)

## Architectural Trust Boundaries

`Account Manager` enforces strict offline isolation, authenticated cryptography, and local privilege boundaries:

1. **Zero Cloud Egress & Zero-Knowledge `.vault` Storage**:
   - All account credentials are encrypted locally using **Argon2id** (`m_cost = 65536 KiB`, `t_cost = 3`, `p_cost = 1`) and **AES-256-GCM** (`AMVT` v2 64-byte AAD-bound binary envelope: `Magic[4] + Version[2] + Flags[2] + MinApp[4] + Salt[32] + Nonce[12] + Reserved[8] + Ciphertext + Tag[16]`), with one-way upgrade from legacy `GACV v1` and strict anti-downgrade rejection.
   - Decrypted keys and master passwords implement `zeroize` scrubbing on lock and drop (`VaultManager::drop`).
   - Disk persistence writes to a temporary file + `fs::File::sync_all` + atomic rename with rolling backup rotation.
2. **Loopback HTTP Gateway Defense (`server/{mod,auth,routes}.rs`)**:
   - Binds strictly to `127.0.0.1` (default port `28888`, fallback dynamic port) for browser fallback mode.
   - Authenticates requests with an ephemeral per-session CSPRNG Bearer token (`runtime_gateway.json`) validated via constant-time string comparison (`constant_time_str_eq`) and strict `Origin` allowlisting (`tauri://localhost`, `127.0.0.1`, `localhost`, `[::1]`).
3. **Browser Sandbox & Credential Hygiene**:
   - Each account launches into an isolated `User Data Dir` under `~/.account_manager/browsers/` with explicit WebRTC non-proxied UDP blocking, QUIC disabling, and deterministic fingerprint stealth.
   - Inactive profile credentials are scrubbed before relaunch (`scrub_inactive_profile_credentials`) and sensitive clipboard entries auto-clear after timeout.
4. **Release Stripping & Log Redaction (`logger/sanitizer.rs`)**:
   - Runtime logs (`app.log`), structured JSONL (`events.jsonl`), and `crash.log` scrub passwords, 2FA secrets, Bearer/Basic headers, cookies, and query tokens on UTF-8 boundaries before persistence.
   - Production binaries exclude optional `diagnostics` and `testing` features, drop `console.*` / `debugger` from Web assets, and strip PE32+ COFF/DebugDirectory symbols (`npm run verify:prod`).

---

## Reporting a Vulnerability

Please **do not** open public GitHub issues for security vulnerabilities.

Report cryptographic flaws, loopback gateway bypasses, XSS/CSP escapes, path traversal, or credential leakage privately via **GitHub Security Advisories** at `https://github.com/guilingzhouyi-creator/AccountManager/security/advisories/new`. Please include:

- Application version (`vX.Y.Zw` / `vX.Y.Zm`) and commit hash
- OS platform (Windows 10/11 or macOS) and runtime mode (Desktop Tauri vs Standalone HTTP fallback)
- Minimal reproduction steps and observed vs expected security boundary behavior
