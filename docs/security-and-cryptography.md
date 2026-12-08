# Security & Cryptography Specification

> [English](security-and-cryptography.md) · [简体中文](security-and-cryptography.zh-CN.md) · [Docs Hub](README.md)

## 1. Single-File `.vault` Binary Format (`AMVT` v2 — Non-Downgradable)

All credentials persist offline inside a single authenticated binary container (default `~/.account_manager/accounts.vault`; legacy `~/.google_account_manager` is retired into `.google_account_manager.retired_v02` on first launch and legacy `GACV v1` vaults are promoted one-way into `AMVT v2` after writing a `<vault>.v02_archive.bak` snapshot):

```text
+-------------+------------+----------+---------------+------------+-------------+-------------+------------------+
| MAGIC (4B)  | VER (2B)   | FLAGS(2) | MIN_APP (4B)  | SALT (32B) | NONCE (12B) | RESERVED(8) | CIPHERTEXT + TAG |
| b"AMVT"     | 0x0002 BE  | 0x0001   | [0, 3, 0, 0]  | Argon2id   | AES-GCM IV  | 0x00...     | JSON + 16B Tag   |
+-------------+------------+----------+---------------+------------+-------------+-------------+------------------+
\___________________________ 64-Byte Authenticated Associated Data (AES-256-GCM AAD) ___________________________/
```

- **Key Derivation (KDF)**: **Argon2id** (`m_cost = 65536 KiB`, `t_cost = 3`, `p_cost = 1`) producing a 256-bit key (`SALT_LEN = 32` defined in `constants.rs` / `crypto.rs`).
- **Authenticated Encryption + Header AAD Binding**: **AES-256-GCM** (`NONCE_LEN = 12`) authenticates the full 64-byte header as AAD. Any header tampering, downgrade flag modification, or minimum-version rollback fails deterministically.
- **Anti-Downgrade Enforcement**: Older releases (`<= v0.2.4`) reject `AMVT v2` headers; newer vaults also embed `Schema v3` (`min_app_version`), causing `VaultError::DowngradeBlocked` / `CryptoError::MinimumAppVersionRequired` if opened by an older build.
- **Memory Scrubbing & Atomic Persistence**: Master keys and plaintext buffers implement `zeroize` on lock/drop; writes use `.tmp` + `fs::File::sync_all` + rolling backups + atomic rename.

---

## 2. Loopback HTTP Gateway Security (`src-tauri/src/server/`)

When the UI falls back to HTTP mode (port `28888` or dynamic loopback port):

- **Bind Scope**: Listens exclusively on `127.0.0.1` with a bounded concurrent connection cap (`MAX_CONCURRENT_HTTP_CONNS`).
- **Ephemeral Session Token**: Generates a 256-bit CSPRNG hex Bearer token per process start (`runtime_gateway.json`) and validates headers using `constant_time_str_eq`.
- **Strict Origin Allowlist**: `is_trusted_origin()` permits only `tauri://localhost`, `http(s)://tauri.localhost`, `http(s)://127.0.0.1[:port]`, `http(s)://localhost[:port]`, and `http(s)://[::1][:port]`.

---

## 3. Browser Sandbox Isolation & Log Redaction

- **Profile & Network Isolation**: Each account uses an isolated `User Data Dir` with `--disable-quic`, `--force-webrtc-ip-handling-policy=disable_non_proxied_udp`, `--enable-features=WebRtcHideLocalIpsWithMdns`, and per-account proxy/geo alignment.
- **Inactive Profile Scrubbing**: Before launching a profile, `scrub_inactive_profile_credentials` removes leftover browser autologin/MSA artifacts to avoid cross-account credential reuse.
- **Log Redaction (`logger/sanitizer.rs`)**: `sanitize_sensitive_data()` masks JSON fields (`password`, `two_factor_secret`, `token`, `master_key`, `recovery_email`, etc.), URL query parameters (`code=`, `client_secret=`, `api_key=`, etc.), `Authorization: Bearer/Basic`, and `Cookie:` headers using UTF-8 char-boundary safe scanning.
