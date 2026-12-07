# 版本管理内核 (Version Management Core) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 建立统一的版本管理内核体系，支持规范的 `vx.x.x[w|m]` 跨平台版本命名（Windows 标记为 `w`，macOS 标记为 `m` 并作好架构占位），移除所有“单体版”字样，提供构建期元数据注入、`.vault` 数据版本迁移管道与向下兼容防护、单体启动器指纹防滞后、`/api/version` 通信协商与前端轻量科技感展示。

**Architecture:**
- **构建层 (`build.rs`)**：在编译期提取 Git SHA、UTC 时间戳、目标架构，注入 `CARGO_PKG_VERSION` 及平台标识符，配置 Windows PE 资源版本元数据。
- **内核层 (`version.rs`)**：统一封装 `AppVersionInfo`，实现平台标识 `w` (Windows) / `m` (macOS) 的动态与静态映射，提供标准化 `get_formatted_version()`。
- **持久化层 (`vault.rs` / `models.rs`)**：实现 `migrate_vault_schema` 管道（兼容 v1 -> v2 及未来扩展），增加高版本数据防降级覆写安全屏障。
- **自解压层 (`standalone.rs`)**：绑定版本特征指纹，淘汰单一文件大小对比，保证版本迭代时 100% 自动解压更新。
- **协议与表现层 (`server.rs` / `commands.rs` / `App.vue` / `VaultUnlock.vue`)**：提供 `/api/version` 与 Tauri IPC，在前端导航栏与登录页展示清爽的 `vx.x.x[w|m]` 版本徽标（绝不出现“单体版”字样）。

**Tech Stack:** Rust (2021), Tauri 2.1, winreg, Vue 3.5, TypeScript 5.7, Vite 6.

## Global Constraints
- 版本号格式必须严格遵循 `vx.x.x[w|m]`（如当前版本在 Windows 上为 `v0.1.0w`，在 macOS 上为 `v0.1.0m`）。
- 严禁在界面或输出中使用“单体版”字样，一律使用统一的标准版本号表达。
- macOS (`m`) 相关代码必须预留好平台条件编译占位（`#[cfg(target_os = "macos")]`），确保未来 macOS 移植无侵入性。
- 绝不破坏现有 43 个 Rust 测试与 16 个前端测试，代码提交前所有测试必须全绿。

---

### Task 1: 创建版本管理内核模块与构建期元数据注入

**Files:**
- Create: `google-account-manager/src-tauri/src/version.rs`
- Modify: `google-account-manager/src-tauri/build.rs`
- Modify: `google-account-manager/src-tauri/src/lib.rs`
- Test: `google-account-manager/src-tauri/src/version.rs` (unit tests)

**Steps:**
- [ ] 1.1 在 `build.rs` 中增加 Git 短哈希、构建时间戳（UTC）和目标平台的编译期环境变量注入（`GAM_BUILD_GIT_HASH`, `GAM_BUILD_TIME`, `GAM_TARGET_TRIPLE`），并在 Windows 下设置 PE 资源 `FileVersion` 和 `ProductVersion`。
- [ ] 1.2 创建 `src-tauri/src/version.rs`：
  - 定义 `AppVersionInfo` 结构体（包含 `version`, `formatted_version`, `git_hash`, `build_time`, `platform`, `platform_suffix`, `container_version`, `vault_schema_version`, `capabilities`）。
  - 实现 `get_platform_suffix() -> char`：Windows 返回 `'w'`，macOS 返回 `'m'`，其他返回 `'l'`。
  - 实现 `get_formatted_version() -> String`（如 `v0.1.0w`）。
  - 实现 `get_version_info() -> AppVersionInfo`。
  - 编写单元测试验证版本格式、平台后缀及元数据生成。
- [ ] 1.3 在 `src-tauri/src/lib.rs` 中导出 `pub mod version; pub use version::*;`。
- [ ] 1.4 运行 `cargo test --no-default-features --manifest-path google-account-manager/src-tauri/Cargo.toml` 验证测试通过。

---

### Task 2: 保险箱 Schema 版本迁移管道与防降级安全屏障

**Files:**
- Modify: `google-account-manager/src-tauri/src/models.rs`
- Modify: `google-account-manager/src-tauri/src/vault.rs`
- Test: `google-account-manager/src-tauri/src/vault.rs` (unit tests)

**Steps:**
- [ ] 2.1 在 `models.rs` 中定义 `CURRENT_VAULT_SCHEMA_VERSION: u32 = 2`。在 `VaultError` 中增加 `UnsupportedSchemaVersion(u32)` 错误类型。
- [ ] 2.2 在 `vault.rs` 中实现 `migrate_vault_schema(raw: &mut serde_json::Value) -> Result<bool, VaultError>`：
  - 若 `version == 1`（缺少 `groups` 或新字段）：自动升阶至 `version = 2`，为每个账号补全缺失的默认字段，初始化空 `groups` 数组。
  - 若 `version > CURRENT_VAULT_SCHEMA_VERSION`：返回 `VaultError::UnsupportedSchemaVersion`，阻止意外覆盖降级，保护高版本数据安全。
- [ ] 2.3 在 `unlock_vault` 与 `create_vault` 中串联迁移逻辑与版本检测。
- [ ] 2.4 在 `vault.rs` 编写单元测试验证：
  - v1 格式测试数据解密解锁时自动迁移为 v2；
  - 迁移后数据包含完整的 groups 与账号字段；
  - 超出当前最大支持版本的保险箱文件被安全拒绝。
- [ ] 2.5 运行 `cargo test --no-default-features --manifest-path google-account-manager/src-tauri/Cargo.toml` 确保测试通过。

---

### Task 3: 升级单体启动器 (`standalone.rs`) 版本指纹与防滞后覆盖

**Files:**
- Modify: `google-account-manager/src-tauri/src/bin/standalone.rs`

**Steps:**
- [ ] 3.1 在 `standalone.rs` 中引入内嵌二进制的编译指纹校验（基于版本号、二进制头部与文件长度的组合签名）。
- [ ] 3.2 替换单一的 `metadata.len() == CORE_EXE.len()` 比较，增加版本与签名一致性判定，确保当版本号或核心发生变化时 100% 自动解压更新。
- [ ] 3.3 保持 macOS 平台条件编译分支占位（`#[cfg(target_os = "macos")]`），为后续 macOS 打包提供统一接口架构。

---

### Task 4: 暴露 `/api/version` 路由与 Tauri IPC 接口

**Files:**
- Modify: `google-account-manager/src-tauri/src/commands.rs`
- Modify: `google-account-manager/src-tauri/src/server.rs`
- Modify: `google-account-manager/src-tauri/src/main.rs`
- Modify: `google-account-manager/src-tauri/src/logger.rs`

**Steps:**
- [ ] 4.1 在 `src-tauri/src/commands.rs` 中新增 `#[tauri::command] pub fn get_app_version_info() -> Result<version::AppVersionInfo, String>`。
- [ ] 4.2 在 `src-tauri/src/server.rs` 中增加 `/api/version` HTTP GET 路由，返回 `AppVersionInfo` JSON。
- [ ] 4.3 在 `src-tauri/src/main.rs` 的 Tauri invoke_handler 注册 `get_app_version_info`。
- [ ] 4.4 在 `src-tauri/src/logger.rs` 中的诊断报告生成器中使用 `version::get_version_info()` 替换原有单一版本号，打印完整规范信息。
- [ ] 4.5 运行 `cargo check` 确保编译通过。

---

### Task 5: 前端 UI 规范化呈现与去除“单体版”字样

**Files:**
- Modify: `google-account-manager/src/types.ts`
- Modify: `google-account-manager/src/api.ts`
- Modify: `google-account-manager/src/components/VaultUnlock.vue`
- Modify: `google-account-manager/src/App.vue`
- Modify: `google-account-manager/src-tauri/tauri.conf.json`

**Steps:**
- [ ] 5.1 在 `src/types.ts` 中定义 `AppVersionInfo` 接口。
- [ ] 5.2 在 `src/api.ts` 中封装 `getAppVersion(): Promise<AppVersionInfo>` 方法（优先调用 Tauri IPC，降级 HTTP `/api/version`）。
- [ ] 5.3 检查所有前端文件，清除所有“单体版”字样：
  - `src-tauri/tauri.conf.json`: 将窗口标题统一更新为 `"Google 账号管理保险箱"`，去除 `(离线版)` 或其他多余后缀。
  - `src/components/VaultUnlock.vue`: 在底部展示优雅的版本徽章（如 `v0.1.0w`），鼠标悬浮展示构建时间与 Git 摘要。
  - `src/App.vue`: 在顶栏标题右侧增加 `v0.1.0w` 科技蓝小胶囊徽章。
- [ ] 5.4 运行 `npm test` 验证前端测试全绿。
- [ ] 5.5 运行 `npm run build` 确保前端构建无告警。

---

### Task 6: 完整构建验证与端到端测试

**Files:**
- Target binaries: `Google-Account-Manager.exe`, `GoogleAccountManager.exe`

**Steps:**
- [ ] 6.1 运行完整的 `cargo test --no-default-features --manifest-path google-account-manager/src-tauri/Cargo.toml`。
- [ ] 6.2 运行 `npm run build:single` 重新打包两个可执行文件至根目录。
- [ ] 6.3 运行 CLI 测试：执行 `GoogleAccountManager.exe --version` 或启动并查询 `/api/version` 验证输出格式为 `v0.1.0w`。
- [ ] 6.4 验证启动器解压、版本显示与退出还原全部正常。

