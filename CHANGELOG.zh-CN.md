# 更新日志（Changelog）

> [English Changelog](CHANGELOG.md) · [简体中文更新日志](CHANGELOG.zh-CN.md) · [项目主页 (中文)](README.zh-CN.md) · [README (EN)](README.md)

本文件以清晰可读的 Keep a Changelog 结构完整记录 **Account Manager (账号管理器)** 自 `v0.1.0` 起全部版本的**新增能力（Added）、安全加固（Security）、问题修复（Fixed）与架构变更（Changed）**。各版本完整制品与校验档案见 [`docs/releases/`](docs/releases/)。

## [Unreleased]

### 新增能力（Added）
- **双语开源门面、统一文档中心与版本档案**：补齐中英文成对的 `README*.md`、`CHANGELOG*.md`、`CONTRIBUTING*.md`、`SECURITY*.md`、`SUPPORT*.md`、`CODE_OF_CONDUCT*.md`、`LICENSE`、`deny.toml`、[`docs/`](docs/README.zh-CN.md) 技术指南、[`docs/releases/`](docs/releases/v0.2.3.md) 版本档案，以及自动化文档契约门禁 `npm run docs:verify`。
- **R 盘统一开发规范与可移植快捷方式工具**：完善 `.editorconfig`、`.vscode/settings.json`、`AGENTS.md` 与 `src-tauri/.cargo/config.toml` 配置，新增 `npm run shortcut:update`，并将 `scripts/ops/update-desktop-shortcut.ps1` 改造为无硬编码盘符的动态路径解析。
- **对标 Maint 的安全审计与可溯源发布流水线**：新增 `.github/workflows/security-audit.yml`（`cargo-audit`、`cargo-deny`、`zizmor` 与仓库卫生检查）与 `scripts/build/generate-sbom.mjs`（CycloneDX 1.5 SBOM）；全面升级 `windows-ci.yml`、`macos-ci.yml` 与 `release.yml`，引入全量 SHA 固定 Action、最小权限隔离、Tag/清单/更新日志一致性核验、草稿先行原子发布与 SLSA 构建出处证明。

### 架构与变更（Changed）
- **品牌统一为「账号管理器」、发行版零调试剥离与对标 Maint 性能/体积优化**：
  - 将应用名称、窗口标题、二进制与包名全面统一为**账号管理器 / Account Manager**（`AccountManager-w.exe`、`Account-Manager-w.exe`、`AccountManager-m.app`、`com.local.accountmanager`），前端合并账号管理视图并支持自定义 `login_url`，运行时数据目录迁至 `~/.account_manager/` 并支持从旧版 `~/.google_account_manager/` 自动无损兼容迁移；同时更新桌面 `.lnk` 快捷方式并清理旧版图标。
  - 对齐 `Maint` 工程基线：默认启用 `mimalloc` 全局分配器，强制非测试代码 `unwrap_used`/`expect_used`/`panic`/`unsafe_op_in_unsafe_fn = deny`；将诊断与测试封装迁至可选 Cargo Feature（`diagnostics` / `testing`），默认发行版严格仅保留运行日志系统；Vite 生产包全面剔除 `console.*`/`debugger` 与 sourcemap，链接阶段剥离符号（`-s` / `/DEBUG:NONE` / `-Wl,-dead_strip`），并新增 `npm run verify:prod`（PE32+ 零符号/零调试目录校验）与 `npm run clean:deep` 磁盘回收。
- **底层无头遥测全英文化与 CLI 凭据防泄露加固**：将全部底层运行日志（`app.log`、`events.jsonl`、`crash.log`、Panic 钩子、`log_from_frontend`）、`WindowState` 输出、`gam-agent-diagnostics/v1` 诊断异常建议与 `proxy.client_name` 以及无头 CLI 子命令统一规范为纯正 ASCII 英文与标准子系统标签（`PROXY`、`WINDOW`、`CLI`、`VERSION`、`SHIM`、`MAIN`、`PANIC`）；`list` 命令默认掩码密码并新增 `--reveal-secrets` 显式开关（同时保留桌面 GUI 本地化交互体验），并配套自动化回归单测防止非 ASCII 日志回流。
- **macOS 原生 Agy Studio 接管对齐、模块化拆分与静态零告警收口**：在 macOS 补齐与 Windows 等价的 Agy Studio OAuth 接管全链路（`CoreFoundation`/`CoreServices` Launch Services 默认浏览器备份/切换/退出还原、`lsregister` 注册、`Info.plist` `CFBundleURLTypes` `http`/`https` 声明、`tauri::RunEvent::Opened` 事件捕获、防自循环透传、`GoogleAccountManager-m` 桌面特性构建及单实例 `--oauth-url` 转发）；拆解 `logger.rs` 与 `src/App.vue`；移除失效远端 Linux SSH 工具并统一 `macos-latest` 原生 CI；补齐 `license = "MIT"` 并升级 `Cargo.lock` 修复上游依赖告警；消除包括 macOS `scutil` `manual_strip` 在内的全平台 Clippy `-D warnings`、`rustfmt` 与 Oxlint 告警。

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
