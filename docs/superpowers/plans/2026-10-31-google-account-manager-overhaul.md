# Google Account Manager Overhaul Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Overhaul `google-account-manager` into a high-security, anti-association desktop account vault by integrating KeyVault's intelligent courier-style paste parser, fingerprint browser CDP launcher, Clash/Mihomo proxy probe & node locker, and 3-mode UI, while preserving the native Argon2id + AES-256-GCM encrypted `.vault` engine under Tauri v2 + Rust + Vue 3.

**Architecture:** Tauri v2 desktop application with Rust core handling AES-256-GCM / Argon2id encryption, RFC 6238 TOTP, browser process orchestration with CDP WebSockets, and Clash/Mihomo proxy controller polling. Fronted by a modern Vue 3 + TypeScript SPA with zero external CDNs, 3 view modes (compact card, full card, data table), courier smart paste parser, and 30-second epoch zero-CPU countdown rings.

**Tech Stack:** Rust 2021, Tauri v2, Vue 3.5, TypeScript 5.7, Vite 6, `aes-gcm`, `argon2`, `zeroize`, Chromium CDP, WebSocket.

**Spec:** `file:///C:/Users/guiling/.gemini/antigravity/brain/7842de9d-8554-4c61-ae58-4004a9f72275/google-account-manager-transformation-plan.md`

---

## Global Constraints

- Storage: All account data and credentials must remain encrypted inside single-file portable `.vault` containers via Argon2id (64MB memory, 3 iterations) + AES-256-GCM with atomic writes (`.tmp` + `sync_all`) and memory zeroization.
- Backward Compatibility: The V2 engine must seamlessly deserialize existing V1 `.vault` files and auto-upgrade them to V2 upon save.
- Offline & Zero-CDN: Zero external network telemetry; all SVG icons, CSS styles, and scripts must be 100% self-contained locally.
- Masking:
  - Email: `local[:3] + "***" + local[-2:] + "@" + domain` for `len(local) > 5`.
  - Password: Always `"••••••••"`.
  - 2FA Secret: `secret[:4] + "****" + secret[-4:]` for `len(secret) > 8`.
- Anti-Association: Each account must launch Chromium with an isolated `--user-data-dir=data/browsers/acc_{id}`, deterministic hardware fingerprint (`FP-xxx`), and WebRTC UDP protection (`--force-webrtc-ip-handling-policy=disable_non_proxied_udp`).
- Anti-BotGuard CDP: Never call `Runtime.enable` during CDP injection to avoid triggering Cloudflare Turnstile or Google BotGuard.
- Zero Idle CPU: TOTP generation runs strictly on 30s epoch boundaries (`epoch % 30 == 0`) or account creation; intermediate per-second countdown rings run via client timestamp math.

---

## Review Focus

1. **Multiline Broken Paste Strings**: Pasted text with newlines before or after `----` (e.g. `\n----` or `----\n`) must be stitched into single records rather than creating malformed ghost accounts.
2. **Corrupted or Dirty 2FA Base32 Secrets**: Secrets with spaces, hyphens, lowercase letters, or missing `=` padding must be normalized; invalid keys must return `valid: false` without panicking or throwing exceptions.
3. **Identical-Prefix Account Distinction**: Email masking must retain both first 3 and last 2 characters before `@` so `alice_demo.15+nxuw@...` and `alice_demo.15+abcd@...` remain visually distinguishable.
4. **CDP Port Collisions & Process Resiliency**: If base debug port (29000 + id % 5000) is occupied by a non-CDP process, fallback to an ephemeral free port without crashing browser launch.
5. **Clash/Mihomo Controller Unavailability**: If local proxy clients are not running or refuse connections, proxy detection must fail gracefully with a clear message and allow direct connection mode without blocking normal app usage.

---

### Task 1: V2 Data Model & Vault Schema Migration (`src-tauri/src/models.rs`, `vault.rs`)

**Files:**
- Modify: `google-account-manager/src-tauri/src/models.rs`
- Modify: `google-account-manager/src-tauri/src/vault.rs`
- Test: `google-account-manager/src-tauri/src/vault.rs` (unit tests)

**Interfaces:**
- Produces:
  - `pub struct AccountEntity` with 18 fields:
    `id, account_type, account_email, account_name, password, password_modified, recovery_email, recovery_phone, two_factor_secret, initial_two_factor_secret, twofa_modified, purchase_date, deactivated_date, reg_year, reg_region, notes, proxy_url, proxy_node, node_locked, created_at, updated_at`
  - `pub struct VaultDataV2` (version 2) with backwards-compatible deserializer for V1 (`GoogleAccount`)

- [ ] **Step 1: Write the failing tests in `src-tauri/src/vault.rs` for V2 schema & V1 migration**

```rust
#[test]
fn test_v1_to_v2_vault_migration_compatibility() {
    let old_v1_json = r#"{
        "version": 1,
        "accounts": [{
            "id": "old-1",
            "account_email": "legacy@gmail.com",
            "account_name": "老号",
            "password": "old_pass_123",
            "recovery_email": "rec@gmail.com",
            "recovery_phone": "+12345",
            "two_factor_secret": "JBSWY3DPEHPK3PXP",
            "notes": "legacy notes",
            "created_at": 1000,
            "updated_at": 2000
        }]
    }"#;
    let data: VaultData = serde_json::from_str(old_v1_json).expect("Must parse legacy V1");
    assert_eq!(data.accounts.len(), 1);
    let acc = &data.accounts[0];
    assert_eq!(acc.account_type, "Google");
    assert_eq!(acc.password_modified, false);
    assert_eq!(acc.twofa_modified, false);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd google-account-manager/src-tauri; cargo test test_v1_to_v2_vault_migration_compatibility`
Expected: FAIL (missing fields/enum variants on `GoogleAccount`/`AccountEntity`)

- [ ] **Step 3: Implement V2 `AccountEntity` and flexible serde deserialization**

In `models.rs`, define `AccountEntity` with default annotations for all newly added fields (`#[serde(default)]`). Support aliases so `account` maps to `account_email`. Update `VaultData` to default version 2.

- [ ] **Step 4: Run tests to verify all vault tests pass**

Run: `cd google-account-manager/src-tauri; cargo test`
Expected: PASS (all tests pass)

---

### Task 2: Courier-Style Heuristic Parser & Utilities (`src/utils/parser.ts`)

**Files:**
- Create: `google-account-manager/src/utils/parser.ts`
- Create: `google-account-manager/src/utils/mask.ts`
- Create: `google-account-manager/tests/parser.test.ts`

**Interfaces:**
- Produces:
  - `parseAccountText(rawText: string): ParsedRecord[]`
  - `parseSingleLine(line: string): ParsedRecord | null`
  - `normalizeDateStr(val: string): string`
  - `computeUsageInfo(purchaseDate: string, deactivatedDate: string): UsageInfo`
  - `maskEmail(email: string): string`
  - `maskPassword(password: string): string`
  - `maskSecret(secret: string): string`

- [ ] **Step 1: Write test suite for parser in `tests/parser.test.ts`**

Test cases for:
1. 3-segment ChatGPT (`email----pass----secret`)
2. 6-segment Google (`email----pass----recovery----secret----year----region`)
3. Multiline broken paste with `\n----` stitching
4. Dates normalization (`1021` -> current year `YYYY-10-21`, `1019----1029` start/deactivated)
5. `新2FA----...` detection moving existing to `initial_secret_key` and flagging `twofa_modified = true`
6. Distinguishable email masking (`alice_demo.15+nxuw@gmail.com` -> `ali***uw@gmail.com`)

- [ ] **Step 2: Run tests to verify failure**

Run: `cd google-account-manager; npx tsx tests/parser.test.ts` or `npm test`
Expected: FAIL (files do not exist yet)

- [ ] **Step 3: Implement `src/utils/mask.ts` and `src/utils/parser.ts`**

Implement full delimiter support (`----`, `---`, `|`, `\t`, space blocks), Base32 regex recognition, year recognition (1990-2035), date normalization, multiline continuation block stitching, and usage calculation.

- [ ] **Step 4: Run tests to verify all parser tests pass**

Run: `cd google-account-manager; npx tsx tests/parser.test.ts`
Expected: PASS

---

### Task 3: Tauri v2 Desktop Bridge & Commands (`src-tauri/Cargo.toml`, `main.rs`, `commands.rs`)

**Files:**
- Modify: `google-account-manager/src-tauri/Cargo.toml`
- Modify: `google-account-manager/src-tauri/src/commands.rs`
- Modify: `google-account-manager/src-tauri/src/main.rs`
- Modify: `google-account-manager/src-tauri/src/lib.rs`
- Modify: `google-account-manager/src-tauri/tauri.conf.json`

**Interfaces:**
- Produces:
  - Desktop executable with Tauri v2 runtime
  - IPC commands:
    - `get_vault_status`, `create_vault`, `unlock_vault`, `lock_vault`
    - `list_accounts`, `create_account`, `update_account`, `delete_account`
    - `batch_import_accounts(records: Vec<AccountEntity>) -> usize`
    - `get_totp(secret: String) -> TotpResult`
    - `export_accounts_text(account_type: String) -> String`
    - `launch_browser(account_id: String) -> BrowserLaunchResult`
    - `get_proxy_nodes() -> ProxyDetectResult`
    - `bind_proxy_node(account_id: String, proxy_url: String, node_name: String, locked: bool)`

- [ ] **Step 1: Update `src-tauri/Cargo.toml` with `tauri` v2 dependencies**

Add `tauri = { version = "2.1", features = [] }` and `tauri-build = { version = "2.0" }` build dependency.

- [ ] **Step 2: Update `src-tauri/src/lib.rs` and `commands.rs`**

Expose `commands` module and implement all Tauri command signatures returning `Result<T, String>`.

- [ ] **Step 3: Update `src-tauri/src/main.rs` with dual mode (GUI Tauri builder vs CLI fallback)**

If args > 1 and arg[1] is one of `totp|create|list|add`, run CLI subcommands; otherwise invoke `tauri::Builder::default().invoke_handler(...).run(...)`.

- [ ] **Step 4: Verify Tauri build and commands compile cleanly**

Run: `cd google-account-manager/src-tauri; cargo check`
Expected: Finished with 0 errors.

---

### Task 4: Anti-Association Fingerprint Browser & CDP Injector (`src-tauri/src/browser.rs`)

**Files:**
- Create: `google-account-manager/src-tauri/src/browser.rs`
- Create: `google-account-manager/src/assets/cdp/autologin.js`
- Create: `google-account-manager/src/assets/cdp/inject.js`
- Test: `google-account-manager/src-tauri/src/browser.rs` (unit tests)

**Interfaces:**
- Produces:
  - `pub fn generate_fingerprint(account_id: &str, email: &str, salt: &str) -> FingerprintConfig`
  - `pub fn launch_account_browser(account: &AccountEntity, data_dir: &Path) -> Result<LaunchResult, String>`
  - `pub fn build_launch_args(...) -> Vec<String>`

- [ ] **Step 1: Write test in `src-tauri/src/browser.rs` for deterministic fingerprint generation**

Test that same `account_id` + `email` produces identical WebGL renderer, CPU cores, screen dimensions, and UA, while different salt/id creates distinct hardware profiles.

- [ ] **Step 2: Run test to verify failure**

Run: `cd google-account-manager/src-tauri; cargo test test_fingerprint_generation`
Expected: FAIL (module not defined)

- [ ] **Step 3: Implement `browser.rs` & CDP JS payload templates**

Implement GPU profiles (12 discrete GPUs), CPU/Memory/Screen options, Chrome version rotation, WebSocket CDP port connection with `Page.addScriptToEvaluateOnNewDocument`, and closed Shadow DOM floating HUD (`#__kv_autologin_host`).

- [ ] **Step 4: Run browser module unit tests**

Run: `cd google-account-manager/src-tauri; cargo test browser::`
Expected: PASS

---

### Task 5: Clash / Mihomo Local Proxy Detection & Node Locking (`src-tauri/src/proxy.rs`)

**Files:**
- Create: `google-account-manager/src-tauri/src/proxy.rs`
- Test: `google-account-manager/src-tauri/src/proxy.rs` (unit tests)

**Interfaces:**
- Produces:
  - `pub fn detect_proxy_environment() -> ProxyDetectionResult`
  - `pub fn switch_clash_node(api_base: &str, secret: Option<&str>, group: &str, node: &str) -> Result<(), String>`
  - `pub fn filter_and_classify_nodes(raw_nodes: &[String]) -> Vec<CategorizedNode>`

- [ ] **Step 1: Write unit test for proxy node filtering and country classification**

Ensure invalid patterns (`剩余流量`, `到期`, `direct`, `reject`) are discarded, and SG/US/JP/TW/HK/KR flag emojis and country names are correctly assigned.

- [ ] **Step 2: Run test to verify failure**

Run: `cd google-account-manager/src-tauri; cargo test test_proxy_filter_and_classify`
Expected: FAIL

- [ ] **Step 3: Implement `proxy.rs`**

Scan common ports (9090, 9097, 7890, 10808) and query `http://127.0.0.1:<port>/proxies` or Windows Named Pipes. Classify and group nodes by country. Provide REST client to switch proxy group selector to the locked node before browser launch.

- [ ] **Step 4: Run proxy unit tests**

Run: `cd google-account-manager/src-tauri; cargo test proxy::`
Expected: PASS

---

### Task 6: Modern UI Overhaul (3 View Modes, Smart Modal, Proxy Selector) (`src/*`)

**Files:**
- Modify: `google-account-manager/src/types.ts`
- Modify: `google-account-manager/src/api.ts`
- Modify: `google-account-manager/src/App.vue`
- Modify: `google-account-manager/src/components/AccountCard.vue`
- Create: `google-account-manager/src/components/AccountTable.vue`
- Modify: `google-account-manager/src/components/AccountModal.vue`
- Create: `google-account-manager/src/components/ProxyNodeModal.vue`
- Modify: `google-account-manager/src/components/ExportImportModal.vue`

**Interfaces:**
- Produces:
  - 3 view modes: `compact` (clean cards), `full` (detailed cards), `table` (dense table)
  - Courier-style smart paste box in `AccountModal.vue` with real-time field preview and batch import banner
  - Account lifecycle pill (`使用中 · 已使用 X 天` / `已停用 · 共使用 Y 天`)
  - Proxy node selector with search, region filter, lock status, and one-click launch button
  - Distinguishable email masking and global 30-second zero-CPU ring indicator

- [ ] **Step 1: Update TypeScript interfaces in `src/types.ts` and API wrapper in `src/api.ts`**

Define `AccountEntity`, `ProxyNode`, `UsageInfo`, `FingerprintConfig`, and wire API methods to Tauri invoke with mock fallbacks for web preview.

- [ ] **Step 2: Update `AccountModal.vue` with Courier-Style Smart Paste & Batch Banner**

Add `textarea` with `onSmartPasteInput` calling `parseAccountText`. If single record, fill form; if multiple records, reveal batch import banner with count and 1-click import.

- [ ] **Step 3: Update `AccountCard.vue` and create `AccountTable.vue` with 3 View Modes**

Render compact card, expanded full card, or dense table row according to active `viewMode`. Include 1-click copy for email, password, TOTP code, and browser launch button.

- [ ] **Step 4: Create `ProxyNodeModal.vue`**

Display detected ports, custom proxy URL, region tabs, node list with latency/flags, and "🔒 锁定节点" / "🚀 锁定并启动指纹浏览器" buttons.

- [ ] **Step 5: Verify frontend compile & type-check**

Run: `cd google-account-manager; npm run build`
Expected: `vue-tsc` passes without errors and Vite builds clean production bundle.

---

### Task 7: Full System Integration & Verification

**Files:**
- Test: Whole system verification across Rust core + Frontend build

- [ ] **Step 1: Run all Rust backend tests**

Run: `cd google-account-manager/src-tauri; cargo test`
Expected: 100% tests pass (crypto, totp, vault v1->v2 migration, browser args, proxy classification).

- [ ] **Step 2: Run frontend production build**

Run: `cd google-account-manager; npm run build`
Expected: Build passes with 0 type errors.

- [ ] **Step 3: End-to-end functionality verification with sample account data**

Create test vault, add account via courier paste (`demo@gmail.com----Password123!----rec@outlook.com----JBSWY3DPEHPK3PXP----2024----US`), verify 2FA TOTP code generation, verify export to `----` format, and confirm data encrypted on disk in `.vault` format.
