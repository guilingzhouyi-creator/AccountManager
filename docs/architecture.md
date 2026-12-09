# System Architecture

> [English](architecture.md) · [简体中文](architecture.zh-CN.md) · [Docs Hub](README.md)

`Account Manager` pairs a reactive **Vue 3 + TypeScript** frontend with a modular **Rust** backend compiled into two complementary binaries:

1. **`AccountManager-w` / `AccountManager-m`** (`default = ["desktop", "mimalloc-alloc"]`): Tauri 2.13 WebView desktop shell with native IPC, Win32/macOS window-state persistence, single-instance mutex locking, and zero `diagnostics`/`testing` payload in release builds.
2. **`Account-Manager-w` / `Account-Manager-m`** (`am-launcher` crate in `src-tauri/launcher/src/main.rs`): Minimal standalone self-extracting bootstrapper embedding Zstd-compressed release payloads (`GAM_CORE_EXE_PATH`, `GAM_WEBVIEW2_LOADER_PATH`) decoded via pure-Rust `ruzstd`, with fast `--version` response and automatic post-exit hijack recovery.

---

## 1. Dual-Engine Frontend Communication (`src/api.ts`)

```mermaid
sequenceDiagram
    participant Vue as Vue 3 Components / Composables
    participant API as src/api.ts (Dual Engine)
    participant Tauri as Tauri Native IPC (commands.rs)
    participant HTTP as Loopback HTTP Gateway (127.0.0.1:28888)

    Vue->>API: invoke action (vault / accounts / browser / logs)
    alt Running inside Tauri WebView
        API->>Tauri: @tauri-apps/api/core::invoke()
        Tauri-->>API: JSON Result<T, String>
    else Fallback to external browser / standalone HTTP
        API->>HTTP: fetch + Authorization: Bearer <token>
        HTTP-->>API: JSON response (Origin checked)
    end
```

- **Frontend Modularity (`src/`)**:
  - `src/App.vue`: Root workspace orchestrator with lazy-loaded (`defineAsyncComponent`) modal views.
  - `src/components/`: UI views (`VaultUnlock`, `WorkspaceNavbar`, `FilterToolbar`, `VaultDiscoveryList`, `AccountCard`, `AccountTable`, `AccountGroupSelect`, `GroupBadge`) and unified modals (`BaseModal`, `ConfirmDialogModal`, plus 7 domain modals).
  - `src/composables/`: Reusable reactive state engines (`useVaultSettings`, `useAccountSelection`, `useAgyOAuthBridge`, `useTotpRegistry`, `useAccountActions`, `useConfirmDialog`).
  - `src/utils/`: Deterministic pure helpers (`parser`, `mask`, `sort`, `selection`, `popover`, `path`, `group-helper`, `group-color`, `clipboard`, `network`).
  - `src/assets/cdp/`: Isolated Chrome extension scripts (`inject.js`, `autologin.js`).

---

## 2. Rust Core Subsystems (`src-tauri/src/`)

| Subsystem | Files | Responsibilities |
| :--- | :--- | :--- |
| **Vault & Crypto** | `crypto.rs`, `vault.rs`, `legacy_upgrade.rs`, `totp.rs`, `models.rs` | AAD-bound `AMVT v2` container, `Argon2id` + `AES-256-GCM`, quarantined one-way `GACV v1 -> AMVT v2` / `Schema v3` promotion & anti-downgrade, RFC 6238 TOTP |
| **Paths & OS Integration** | `paths.rs`, `dialog.rs`, `window_state.rs`, `shim/{mod,windows,macos}.rs` | `~/.account_manager/` hierarchy (one-time archival of `.google_account_manager.retired_v02`), native file pickers, geometry restoration, Agy URL protocol shim |
| **Browser Isolation** | `browser/{mod,detector,fingerprint,geo,session}.rs`, `browser/launcher/{mod,vault_sync}.rs` | Chromium binary discovery, deterministic Metal/ANGLE stealth profiles, 25-region geo alignment, extension mounting, PID session tracking |
| **Proxy Orchestrator** | `proxy/{mod,types,discovery,controller,parser,allocator}.rs` | Live subscription & process/port sniffing (`proxy_db.json`), dynamic IP binding, Clash/Mihomo HTTP/NamedPipe/UnixSocket switching |
| **Logging System** | `logger/{mod,sanitizer,rotation}.rs` *(optional feature `diagnostics`)* | Dual-sink `app.log` + `events.jsonl`, log coalescing, `.gz` rotation, lock-free `crash.log` |
| **IPC & Gateway** | `commands.rs`, `server/{mod,auth,routes}.rs`, `main.rs`, `constants.rs`, `version.rs` | Tauri IPC commands, Bearer-protected loopback HTTP server, CLI `--oauth-proxy` / `--version` dispatch |
