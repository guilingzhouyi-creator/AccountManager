# 更新日志（Changelog）

> [English Changelog](CHANGELOG.md) · [简体中文更新日志](CHANGELOG.zh-CN.md) · [项目主页 (中文)](README.zh-CN.md) · [README (EN)](README.md)

本文件以清晰可读的 Keep a Changelog 结构完整记录 **Account Manager (账号管理器)** 自 `v0.1.0` 起全部版本的**新增能力（Added）、安全加固（Security）、问题修复（Fixed）与架构变更（Changed）**。各版本完整制品与校验档案见 [`docs/releases/`](docs/releases/)。

## [Unreleased]

_暂无未发布变更。_

---

## [0.3.1] - 2026-12-09

### 架构与重构（Changed）
- **Vue 3 上层前端深度精简与模块化拆分（`src/` 总行数 `18,100` → `16,672`）**：
  - 将巨型 [`src/App.vue`](src/App.vue)（`2,213` → `1,047` 行）拆分为 [`WorkspaceNavbar.vue`](src/components/WorkspaceNavbar.vue) 与 [`FilterToolbar.vue`](src/components/FilterToolbar.vue)，并将 [`VaultUnlock.vue`](src/components/VaultUnlock.vue)（`1,666` → `1,275` 行）中的密码箱列表抽离为 [`VaultDiscoveryList.vue`](src/components/VaultDiscoveryList.vue)。
  - 将 `App.vue` 内 7 个重量级业务弹窗全部改造为 `defineAsyncComponent` 异步按需分包加载，降低首屏解库包体积。
- **统一基础弹窗壳体与深色非阻塞确认弹窗**：
  - 将通用 `.modal-overlay` / `.modal-content` / `.modal-header` / `.close-btn` 与 `@keyframes spin` 统一收口至 [`src/styles.css`](src/styles.css)，新增 [`BaseModal.vue`](src/components/BaseModal.vue) 提供弹窗堆栈式 `Esc` 响应与背景滚动锁定；引入 Promise 驱动的 [`useConfirmDialog.ts`](src/composables/useConfirmDialog.ts) 与 [`ConfirmDialogModal.vue`](src/components/ConfirmDialogModal.vue)，彻底替代全项目 13 处原生阻塞式 `window.confirm()` / `alert()` 白框。
  - 抽离全局单例 [`useTotpRegistry.ts`](src/composables/useTotpRegistry.ts)（共享单一定时器 + 按密钥去重及在途请求合流）、[`useAccountActions.ts`](src/composables/useAccountActions.ts) 以及 [`src/utils/network.ts`](src/utils/network.ts)（`isLoopbackProxyUrl` 回环地址检测，附带 [`tests/network.test.ts`](tests/network.test.ts) 单测）。

### 清理与退役（Removed）
- **无效类型契约、虚假探测占位体与过期样式清理**：
  - 删除 [`src/types.ts`](src/types.ts) 中未使用的 `DiagnosticAnomaly` 与 `AgentDiagnosticReport` 接口并将 `UsageInfo` 与 [`src/utils/parser.ts`](src/utils/parser.ts) 统一；移除 `openProxyEnvModal()` 内伪造的 24 字段 `AccountEntity` 并使 `ProxyNodeModal.vue` 原生支持空账号只读探测模式；移除 `ExportImportModal.vue` 空 `exportPlatform` 下拉框、清理 `GroupBadge.vue` 冗余分支与 `useAgyOAuthBridge.ts` 噪声调试输出，清除卡片/表格内残留的 `.google` / `.chatgpt` / `.other` 样式规则。

---

## [0.3.0] - 2026-12-08

> **不可逆向前存储架构换代说明**：从旧版本升级至 `v0.3.0`（`AMVT v2` 容器 + `Schema v3`）后将**单向固化且严禁退回旧版本**，所有 `<= v0.2.4` 旧版程序均无法识别或读取新版 `.vault` 存储文件；升迁任何旧版 `GACV v1` 保险箱前系统都会自动生成冷备份快照 `<vault>.v02_archive.bak`。

### 破坏性变更与旧兼容层退役（Breaking & Removed）
- **全新 `AMVT v2` 全头 AAD 认证加密容器（`crypto.rs`、`constants.rs`）**：正式退役历史 `GACV v1` 容器写入，启用 64 字节强绑定容器头（`AMVT[4] + Version=2[2] + Flags[2] + MinAppVersion[4] + Salt[32] + Nonce[12] + Reserved[8]`）并将 Header 全文绑定至 AES-256-GCM AAD 认证；常规解密路径严格拒收旧版 `GACV`、降级版本号及高版本要求头。
- **彻底退役旧别名、僵尸探测与历史注册表兼容**：
  - 前后端全面移除 `GoogleAccount` 与 `AccountRecord` 兼容别名，统一模型为标准 `AccountEntity`；清除 `AccountEntity` 上的 `account`/`secret_key`/`note`/`category`/`tag` 等历史 Serde 字段别名。
  - 修复并退役 `dialog.rs` 中陈旧的 `GAMV2 || n >= 48` 宽泛判定与 `"Google 账号保险箱"` 弹窗文案，改为调用 `inspect_vault_header()` 精确鉴别 `AMVT v2` 与待升迁 `GACV v1`。
  - 移除 `shim/windows.rs` 中的 `GoogleAccountManager` 注册表遗留键及路径清理冗余。

### 新增与升迁机制（Added）
- **隔离式单向升迁管道（`src-tauri/src/legacy_upgrade.rs`）与 `Schema v3`**：
  - 引入 `Schema v3`（新增 `vault_id`、`min_app_version`、`upgraded_from_version`、`upgraded_at`）与双层防降级屏障（容器头 `MinimumAppVersionRequired` + Schema 层 `DowngradeBlocked`）。
  - 解锁旧版 `GACV v1` 保险箱时，校验主密码后自动落盘冷备份 `<vault>.v02_archive.bak`，自动转写旧键名、补全缺失 UUID/时间戳与由 `account_type` 导出的显式 `login_url`，并以全新 Argon2id 随机盐重加密固化为不可逆 `AMVT v2`。
- **一次性目录升迁封存退役（`paths.rs`）**：迁入 `~/.account_manager/` 后立即写入 `.migrated_from_legacy_v3` 封条并将旧目录归档重命名为 `~/.google_account_manager.retired_v02`，彻底终止运行期多目录混用分叉。
- **GitHub 仓库门面与规范路径对齐**：配置 `AccountManager` 线上简介、主页直链、Discussions 与 17 个 Topics 标签，并将全仓链接统一对齐至 `guilingzhouyi-creator/AccountManager`。

---

## [0.2.4] - 2026-12-08

### 新增能力（Added）
- **双语开源门面、统一文档中心与版本档案**：补齐中英文成对的 `README*.md`、`CHANGELOG*.md`、`CONTRIBUTING*.md`、`SECURITY*.md`、`SUPPORT*.md`、`CODE_OF_CONDUCT*.md`、`LICENSE`、`deny.toml`、[`docs/`](docs/README.zh-CN.md) 技术指南、[`docs/releases/v0.2.4.md`](docs/releases/v0.2.4.md) 版本档案，以及自动化文档契约门禁 `npm run docs:verify`。
- **指纹浏览器一致性加固与 25 国/区 Geo 对齐**：深度加固 `src/assets/cdp/inject.js`（Metal/ANGLE WebGPU 对齐、Canvas/Audio/硬件指纹与原型链防护并自动豁免 Google 认证域）、扩展浏览器系统预设（`src-tauri/src/browser/fingerprint.rs`），并将 IP 时区/语言/地理位置映射扩展至 25 个常用地区（`src-tauri/src/browser/geo.rs`）。
- **动态代理订阅 IP 绑定与 Agy Studio OAuth 状态持久化**：Agy Studio 联动 IP 绑定彻底取消硬编码，改为实时嗅探本机代理订阅节点与 Clash/Mihomo 控制器真实状态（`src-tauri/src/proxy/`），并持久化双向 `oauth_authorized` 认证记录（`c3d4265`）。
- **双端安装适配与一键脚本增强**：在 `src-tauri/tauri.conf.json` 显式配置 Windows NSIS 用户级安装（`currentUser`）与 WebView2 自动下载引导（`downloadBootstrapper` 静默回退）；强化 `快捷方式创建助手.bat` / `卸载快捷方式.bat`（支持 `/silent`）与 `使用与安装说明.txt`；在 macOS `Account-Manager-m.tar.gz` 内置 `INSTALL-macOS.txt` 与 `install-macos.sh`（自动移除 Gatekeeper `com.apple.quarantine`、安装至 `/Applications` 并刷新 Launch Services）。
- **对标 Maint 的安全审计与可溯源发布流水线**：统一 `.editorconfig`、`.vscode/settings.json`、`AGENTS.md` 与 `src-tauri/.cargo/config.toml`，新增 `npm run shortcut:update` 动态快捷方式脚本、`.github/workflows/security-audit.yml`（`cargo-audit`、`cargo-deny`、`zizmor`）、`scripts/build/generate-sbom.mjs`（CycloneDX 1.5 SBOM），以及草稿先行原子发布与 SLSA 构建出处证明流水线（`release.yml`）。

### 架构与变更（Changed）
- **品牌统一为「账号管理器」、独立 `am-launcher` 解压器与发行版零调试剥离**：
  - 全面统一应用名称、窗口标题、快捷键与包名为**账号管理器 / Account Manager**（`AccountManager-w.exe`、`Account-Manager-w.exe`、`AccountManager-m.app`、`com.local.accountmanager`），支持统一多账号视图与自定义 `login_url`，数据目录迁至 `~/.account_manager/` 并兼容无损迁移旧 `~/.google_account_manager/`。
  - 将 `Account-Manager-w` / `Account-Manager-m` 拆出至独立工作区 crate `src-tauri/launcher/`（`am-launcher`，Zstd level-19 与纯 Rust `ruzstd` 流式解压，零 Tauri/加密/mimalloc 体积耦合）；主核心默认启用 `mimalloc-alloc`，非测试代码全面启用 `unwrap_used`/`expect_used`/`panic`/`unsafe_op_in_unsafe_fn = deny`，剥离前端 `console.*`/sourcemap 与二进制符号（`npm run verify:prod`），并在版本递增时同步刷新 `Cargo.lock`。
- **底层无头遥测全英文化与 CLI 凭据防泄露加固**：全部底层运行日志（`app.log`、`events.jsonl`、`crash.log`）、`WindowState`、`gam-agent-diagnostics/v1` 及 CLI 子命令统一规范为纯 ASCII 英文与标准子系统标签（`PROXY`、`WINDOW`、`CLI`、`VERSION`、`SHIM`、`MAIN`、`PANIC`）；`list` 命令默认掩码密码并提供 `--reveal-secrets` 开关（桌面 UI 保持中文体验）。
- **核心模块细粒度拆分、macOS 原生 OAuth 接管与依赖升级**：将 Rust 单体文件拆解为 `browser/launcher/{mod,vault_sync,tests}.rs`、`server/{mod,auth,routes,tests}.rs`、`shim/{mod,windows,macos,tests}.rs` 与 `logger/{mod,sanitizer,rotation,diagnostics,tests}.rs`；提取 Vue Composables（`useVaultSettings`、`useAccountSelection`、`useAgyOAuthBridge`）；补齐 macOS Launch Services 协议接管（`shim/macos.rs`）；移除失效远端 Linux SSH 工具；升级 `argon2`（`0.6.0`）、`@vitejs/plugin-vue`（`6.1.1`）与 `vue-tsc`（`3.4.0`），通过 0 告警静态门禁及全部 166 项测试（`59 TS + 107 Rust`）。

---

## [0.2.3] - 2026-11-20

### 新增能力（Added）
- **脚本域分层治理与日志诊断增强**：按 `scripts/{build,ops,qa}/` 分层整理工程脚本，引入 `clean-cache.mjs` 缓存回收工具，并在 `LogViewerModal.vue` 中增强结构化 Agent 诊断包导出与日志压缩维护功能（`1cb93cc`）。

### 问题修复（Fixed）
- **剪贴板自动清除、本地网关与保险箱落盘加固**：强化回环 HTTP 网关鉴权（`server.rs`）、敏感剪贴板清理（`clipboard.ts`）与浏览器/代理会话持久化稳定性（`vault.rs`、`browser/launcher.rs`）。

## [0.2.2] - 2026-11-11

### 新增能力（Added）
- **批量选区交互与视口自适应浮窗**：新增 Shift 连选、反选（`selection.ts`）、Teleport 视口防溢出弹出菜单定位（`popover.ts`）以及隐藏已选计数提示（`1942387`、`612db6c`）。

## [0.2.1] - 2026-11-06

### 新增能力（Added）
- **密集表格备注列展示**：在 `AccountTable.vue` 中新增备注（`notes`）展示与快速浏览体验，并发布对应 Windows 安装与便携制品（`025b650`）。

## [0.2.0] - 2026-11-06

### 新增能力（Added）
- **OAuth 接管弹窗模糊搜索与紧凑排版**：在 `OAuthModal.vue` 支持邮箱、别名、代理节点与备注全字段实时模糊检索，并优先置顶待认证账号（`ba57e95`）。

## [0.1.7] - 2026-11-06

### 问题修复（Fixed）
- **Edge 智能填充助手恢复与启动参数净身**：恢复 Microsoft Edge 下的智能辅助填入能力并移除会引发警告弹窗的冗余启动参数（`a4ecacb`）。

## [0.1.6] - 2026-11-06

### 新增能力（Added）
- **默认手动触发的安全填充助手**：在 `autologin.js` 中恢复显式手动触发凭据填充控制，杜绝未授权自动提交（`fe5bd35`）。

## [0.1.5] - 2026-11-06

### 问题修复（Fixed）
- **Google OAuth 登录抗 Botguard 拦截优化**：加固浏览器启动参数与 CDP 注入时机，解决 Google 登录风控拦截问题（`c99057e`、`f47108f`）。

## [0.1.4] - 2026-11-06

### 新增能力（Added）
- **批量重命名、分组递增规则与桌面快捷方式助手**：新增 `BatchRenameModal.vue` 与「`XX1, XX2...`」递增别名规则，修复首屏窗口拉伸闪烁并引入 `update-desktop-shortcut.ps1`（`2803578`、`96c521d`、`1a94ce7`、`f753443`）。

## [0.1.3] - 2026-11-06

### 安全加固（Security）
- **浏览器指纹隐身深度对齐（`inject.js`）**：补齐 WebGL `readPixels`、OffscreenCanvas、AudioContext、ClientRects、TextMetrics、字体与语音合成探针、macOS Metal WebGPU 对齐、动态 iframe Realm 同步及 Worker 作用域一致性（`8e670db`、`4f3d376`、`3b3722b`、`90ea793`、`0959fa9`、`6f361b1`、`fddccdc`）。

## [0.1.2] - 2026-11-05

### 安全加固（Security）
- **防 DNS 泄漏、闭包隔离与双通道结构化日志**：禁用非代理 UDP/QUIC 防泄漏、封堵全局 `window` 凭据挂载、引入 UTF-8 安全脱敏与伴生 `events.jsonl` 日志、强化 WebRTC 原型链与 Windows 时区对齐（`b24dd66`、`46744c8`、`e3b971b`、`34b1b00`、`a44f547`、`4da6095`、`cb54d62`）。

## [0.1.1] - 2026-11-05

### 新增能力（Added）
- **四维版本防碰撞守卫与 macOS CI 对齐**：上线 `version-tracker.mjs` 与 `RELEASE_LEDGER.json` 发布台账防撞机制，修复 NSIS 安装包版本号精确匹配并打通 macOS Universal 2 CI（`d0ae6f2`、`5b3fa49`、`eccab6f`）。

## [0.1.0] - 2026-11-04

### 新增能力（Added）
- **首个正式生产版本发布**：上线纯离线 `.vault` 加密保险箱（`Argon2id` + `AES-256-GCM` + `zeroize`）、RFC 6238 TOTP 动态口令、多格式剪贴板智能解析、Clash/Mihomo 代理探测、模块化 `browser/` 与 `proxy/` Rust 子系统、Agy Studio OAuth 分发器、Windows NSIS/便携包封装及 macOS 平台切分流水线（`ef36852`、`ec834fd`、`66ec7db`、`da60eed`）。
