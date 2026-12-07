# Custom Grouping & Commercial Logging Enhancement Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement commercial-grade custom account grouping (category/tagging with dynamic filter chips, creation/editing, card badges, and batch assignment) and elevate the logging system into an enterprise diagnostic suite (subsystem module tagging, error aggregation, high-speed streaming, single-line copy, and one-click diagnostic report export).

**Architecture:** 
1. **Grouping Engine:** Extends `AccountEntity` in Rust and `GoogleAccount` in TypeScript with an optional `group` field (`#[serde(default, alias = "category", alias = "tag")]`). Ensures 100% backward compatibility for existing `.vault` files (defaulting unassigned to `"默认分组"`). Dynamic aggregation on frontend computes distinct groups and live counts. Group selector in `AccountModal.vue` combines a quick-dropdown of existing groups with a custom-input field and preset suggestions.
2. **Commercial Diagnostic Suite:** Refactors log entries into structured subsystem tags (`[OAUTH]`, `[BROWSER]`, `[PROXY]`, `[VAULT]`, `[FE]`, `[SYSTEM]`). Extends `LogViewerModal.vue` with subsystem filtering, error metric badges, single-click line copying, and an enterprise diagnostic report export that bundles system environment state, proxy connectivity, and sanitized logs.

**Tech Stack:** Rust 2021, Tauri v2, Vue 3.5, TypeScript 5.7, Vite 6, Pinia-free reactive state, Win32 registry & APIs.

**Spec:** Requirement from user: "按商业通用规范性标准来，完善并且增加自定义分组设置功能，同时进一步完善日志系统".

---

## Global Constraints

- **Offline & Portable:** All features operate 100% locally with zero external telemetry, zero external CDNs, and zero third-party cloud analytics.
- **Backward Compatibility:** All existing `.vault` files with version 1 or 2 schema must deserialize without errors; missing `group` fields must smoothly map to empty string or `"默认分组"`.
- **Credential Sanitization:** The logging system must never expose passwords, 2FA keys, OAuth authorization codes, or bearer tokens in log output or diagnostic exports.
- **Human In The Loop:** Critical OAuth consent confirmations remain strictly manual; autologin only assists with credentials and TOTP.

---

## Review Focus

1. **Vault Deserialization Safety**: Vaults saved without the `group` field must load seamlessly without schema validation errors or data loss.
2. **Dynamic Group Cleanup**: When all accounts in a custom group are reassigned or deleted, that group should gracefully disappear from the active filter chips without dangling state.
3. **Empty/Whitespace Group Normalization**: Accounts created with empty or whitespace-only group strings must normalize to `"默认分组"` so they never become invisible ghost accounts.
4. **Log Module Filter Accuracy**: Filtering by subsystem tag (e.g. `[OAUTH]`) must only match entries tagged with that subsystem, ignoring unrelated lines containing the substring elsewhere in prose.
5. **Diagnostic Export Completeness**: Diagnostic report exports must include OS version, browser paths, proxy port status, and sanitized logs formatted clearly for troubleshooting.

---

### Task 1: Rust Model & Vault Layer - `group` Field Support

**Files:**
- Modify: `google-account-manager/src-tauri/src/models.rs`
- Modify: `google-account-manager/src-tauri/src/vault.rs`
- Test: `google-account-manager/src-tauri/src/vault.rs`

**Interfaces:**
- `AccountEntity`: add `pub group: String` with `#[serde(default, alias = "category", alias = "tag")]`
- `AccountEntity::default()`: initialize `group: String::new()`
- Unit tests: verify deserialization of records with and without `group`

- [ ] **Step 1: Write failing test in `src-tauri/src/vault.rs` for `group` field serialization and backward compatibility**
- [ ] **Step 2: Run test to verify failure**
- [ ] **Step 3: Add `group` field in `src-tauri/src/models.rs` and update defaults**
- [ ] **Step 4: Run test to verify all tests pass**

---

### Task 2: TypeScript Types & Parser - `group` Field Integration

**Files:**
- Modify: `google-account-manager/src/types.ts`
- Modify: `google-account-manager/src/utils/parser.ts`
- Test: `google-account-manager/tests/parser.test.ts`

**Interfaces:**
- `GoogleAccount`: add `group?: string;`
- `ParsedRecord`: add `group?: string;`
- Parser normalization: normalize group to trimmed string or undefined

- [ ] **Step 1: Update `GoogleAccount` in `src/types.ts` and `ParsedRecord` in `src/utils/parser.ts`**
- [ ] **Step 2: Add test case in `tests/parser.test.ts` to verify parsing with group**
- [ ] **Step 3: Run npm test to verify all parser tests pass**

---

### Task 3: UI Custom Grouping & Filtering Experience

**Files:**
- Modify: `google-account-manager/src/App.vue`
- Modify: `google-account-manager/src/components/AccountModal.vue`
- Modify: `google-account-manager/src/components/AccountCard.vue`
- Modify: `google-account-manager/src/components/AccountTable.vue`

**Interfaces:**
- `App.vue`:
  - `selectedGroup` ref (`'ALL'` or specific group name)
  - `availableGroups` computed: extracts distinct groups from `accounts`, sorted by count
  - Toolbar Chip row for 分组 (Group) filtering with count badges
  - `filteredAccounts` computed: filters by `selectedGroup`
- `AccountModal.vue`:
  - Group selection control: quick dropdown of existing groups + custom text input + preset quick tags (`个人常用`, `开发测试`, `Google Cloud`, `海外主号`, `AI 自动化`)
  - Batch import preset group selector
- `AccountCard.vue` & `AccountTable.vue`:
  - Display group badge with icon and distinct badge styling
  - Clicking group badge triggers filter by that group

- [ ] **Step 1: Update `AccountModal.vue` with group selector and preset suggestions**
- [ ] **Step 2: Update `AccountCard.vue` and `AccountTable.vue` to display and click group badges**
- [ ] **Step 3: Update `App.vue` with group filter chips and reactive filtering**
- [ ] **Step 4: Verify UI build via `npm run build`**

---

### Task 4: Commercial-grade Logging System Backend

**Files:**
- Modify: `google-account-manager/src-tauri/src/logger.rs`
- Modify: `google-account-manager/src-tauri/src/commands.rs`
- Modify: `google-account-manager/src-tauri/src/server.rs`
- Modify: `google-account-manager/src/api.ts`

**Interfaces:**
- Subsystem module tags: `[AUTH]`, `[OAUTH]`, `[BROWSER]`, `[PROXY]`, `[VAULT]`, `[FE]`, `[SYSTEM]`
- Diagnostic report export command: `export_diagnostic_report()` generates a comprehensive diagnostic summary with OS info, browser paths, proxy connection tests, and sanitized logs.
- Tauri command `export_diagnostic_report` & HTTP API endpoint `/api/export_diagnostic_report`

- [ ] **Step 1: Standardize subsystem tags in `logger.rs`, `browser.rs`, `server.rs`, `commands.rs`**
- [ ] **Step 2: Implement `export_diagnostic_report()` in `logger.rs` and expose command in `commands.rs` & `server.rs`**
- [ ] **Step 3: Expose `exportDiagnosticReport()` in `src/api.ts`**
- [ ] **Step 4: Run cargo tests to verify logger and diagnostic report generation**

---

### Task 5: Commercial-grade Log Viewer Enhancement

**Files:**
- Modify: `google-account-manager/src/components/LogViewerModal.vue`

**Interfaces:**
- Module subsystem filter dropdown: `ALL`, `OAUTH`, `BROWSER`, `PROXY`, `VAULT`, `SYSTEM`, `ERROR`
- Error badge indicator with error/warning counts
- Click-to-copy for individual log lines with tooltip notification
- One-click "导出排障报告 (Export Diagnostic Report)" button with file download
- Color-coded subsystem badges for enhanced terminal readability

- [ ] **Step 1: Implement subsystem filtering and stats in `LogViewerModal.vue`**
- [ ] **Step 2: Implement click-to-copy on log lines and syntax styling**
- [ ] **Step 3: Connect "导出排障报告" to `api.exportDiagnosticReport`**
- [ ] **Step 4: Run frontend build to verify zero compile errors**

---

### Task 6: Full Integration Build & Validation

- [ ] **Step 1: Run full Rust unit test suite (`cargo test --no-default-features`)**
- [ ] **Step 2: Run frontend build (`npm run build`)**
- [ ] **Step 3: Compile optimized release binary (`cargo build --release`)**
- [ ] **Step 4: Replace root `GoogleAccountManager.exe` with fresh binary**
- [ ] **Step 5: End-to-end verification report**

