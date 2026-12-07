# Security & Cryptography Specification

> [English](security-and-cryptography.md) · [简体中文](security-and-cryptography.zh-CN.md) · [Docs Hub](README.md)

## 1. Single-File `.vault` Binary Format (`GACV`)

All credentials persist offline inside a single authenticated binary container (default `~/.account_manager/accounts.vault`, automatically migrated from legacy `~/.google_account_manager/`):

```text
+-------------------+--------------------+--------------------+--------------------+----------------------------+
| MAGIC (4 Bytes)   | VERSION (2 Bytes)  | SALT (32 Bytes)    | NONCE (12 Bytes)   | CIPHERTEXT + TAG (var)     |
| b"GACV"           | 0x0001 (big-endian)| CSPRNG Argon2 Salt | AES-GCM Nonce      | Encrypted JSON + 16B Tag   |
+-------------------+--------------------+--------------------+--------------------+----------------------------+
```

- **Key Derivation (KDF)**: **Argon2id** (`m_cost = 65536 KiB`, `t_cost = 3`, `p_cost = 1`) producing a 256-bit key (`SALT_LEN = 32` defined in `constants.rs` / `crypto.rs`).
- **Authenticated Encryption (AEAD)**: **AES-256-GCM** (`NONCE_LEN = 12`). Any tampering with header bytes, ciphertext, or authentication tag fails deterministically at decryption.
- **Memory Scrubbing (`zeroize`)**: Master keys, temporary buffers, and password strings are scrubbed via `zeroize` on vault lock and `VaultManager::drop`.
- **Crash-Safe Atomic Persistence**: Writes target a `.tmp` sibling file, call `sync_all()`, rotate `.bak` archives, and atomically rename onto the active `.vault` path.

---

## 2. Loopback HTTP Gateway Security (`src-tauri/src/server.rs`)

When the UI falls back to HTTP mode (port `28888` or dynamic loopback port):

- **Bind Scope**: Listens exclusively on `127.0.0.1` with a bounded concurrent connection cap (`MAX_CONCURRENT_HTTP_CONNS`).
- **Ephemeral Session Token**: Generates a 256-bit CSPRNG hex Bearer token per process start (`runtime_gateway.json`) and validates headers using `constant_time_str_eq`.
- **Strict Origin Allowlist**: `is_trusted_origin()` permits only `tauri://localhost`, `http(s)://tauri.localhost`, `http(s)://127.0.0.1[:port]`, `http(s)://localhost[:port]`, and `http(s)://[::1][:port]`.

---

## 3. Browser Sandbox Isolation & Log Redaction

- **Profile & Network Isolation**: Each account uses an isolated `User Data Dir` with `--disable-quic`, `--force-webrtc-ip-handling-policy=disable_non_proxied_udp`, `--enable-features=WebRtcHideLocalIpsWithMdns`, and per-account proxy/geo alignment.
- **Inactive Profile Scrubbing**: Before launching a profile, `scrub_inactive_profile_credentials` removes leftover browser autologin/MSA artifacts to avoid cross-account credential reuse.
- **Log Redaction (`logger/sanitizer.rs`)**: `sanitize_sensitive_data()` masks JSON fields (`password`, `two_factor_secret`, `token`, `master_key`, `recovery_email`, etc.), URL query parameters (`code=`, `client_secret=`, `api_key=`, etc.), `Authorization: Bearer/Basic`, and `Cookie:` headers using UTF-8 char-boundary safe scanning.
