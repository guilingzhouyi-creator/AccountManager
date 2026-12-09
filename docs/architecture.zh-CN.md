# 系统架构详解

> [English](architecture.md) · [简体中文](architecture.zh-CN.md) · [文档中心](README.zh-CN.md)

**账号管理器 (Account Manager)** 采用 **Vue 3 + TypeScript** 响应式前端与模块化 **Rust** 核心引擎分离设计，并编译为两种互补产物形态：

1. **桌面主程序（`AccountManager-w` / `AccountManager-m`）**：启用 `desktop` 与 `mimalloc-alloc` 的 Tauri 2.13 原生桌面容器，负责原生 IPC、窗口几何状态记忆与单实例互斥锁，并在发行版彻底剥离调试符号与诊断/测试封装。
2. **独立便携启动器（`Account-Manager-w` / `Account-Manager-m`）**：独立轻量工作区 crate `am-launcher`（`src-tauri/launcher/src/main.rs`），与 Tauri/加密/mimalloc 解耦，编译期通过 Zstd（level 19）内嵌核心程序与 `WebView2Loader.dll` 并以纯 Rust `ruzstd` 流式解压，支持毫秒级 `--version` 自检与退出异常自愈。

---

## 1. 前端双通道通信与组合式分层（`src/api.ts`）

```mermaid
sequenceDiagram
    participant Vue as Vue 3 组件与 Composables
    participant API as src/api.ts（双引擎分发）
    participant Tauri as Tauri 原生 IPC (commands.rs)
    participant HTTP as 本地回环 HTTP 网关 (127.0.0.1:28888)

    Vue->>API: 发起业务调用（保险箱 / 账号 / 浏览器 / 日志）
    alt 运行于 Tauri 桌面容器
        API->>Tauri: @tauri-apps/api/core::invoke()
        Tauri-->>API: Result<T, String>
    else 降级至本地浏览器 / 独立 HTTP 模式
        API->>HTTP: fetch + Authorization: Bearer <token>
        HTTP-->>API: 经 Origin 白名单校验后的 JSON 响应
    end
```

- **前端分层（`src/`）**：
  - `src/App.vue`：顶层工作区编排，并将 7 个重量级业务弹窗通过 `defineAsyncComponent` 异步分包按需加载。
  - `src/components/`：核心视图组件（`VaultUnlock`、`WorkspaceNavbar`、`FilterToolbar`、`VaultDiscoveryList`、`AccountCard`、`AccountTable`、`AccountGroupSelect`、`GroupBadge`）及统一弹窗体系（`BaseModal`、`ConfirmDialogModal` 与各领域弹窗）。
  - `src/composables/`：领域状态与行为组合层（`useVaultSettings`、`useAccountSelection`、`useAgyOAuthBridge`、`useTotpRegistry`、`useAccountActions`、`useConfirmDialog`）。
  - `src/utils/`：纯函数工具域（`parser`、`mask`、`sort`、`selection`、`popover`、`path`、`group-helper`、`group-color`、`clipboard`、`network`）。
  - `src/assets/cdp/`：注入至独立沙箱扩展的防关联与辅助填入脚本（`inject.js`、`autologin.js`）。

---

## 2. Rust 核心子系统矩阵（`src-tauri/src/`）

| 子系统 | 模块路径 | 核心职责 |
| :--- | :--- | :--- |
| **保险箱与密码学** | `crypto.rs`、`vault.rs`、`legacy_upgrade.rs`、`totp.rs`、`models.rs` | 全头 AAD 绑定 `AMVT v2` 容器、`Argon2id` + `AES-256-GCM`、隔离式单向升迁（`GACV v1 -> AMVT v2` / `Schema v3`）与防降级校验、RFC 6238 TOTP |
| **路径与系统集成** | `paths.rs`、`dialog.rs`、`window_state.rs`、`shim/{mod,windows,macos}.rs` | `~/.account_manager/` 路径体系（一次性迁入并将旧目录封存至 `.google_account_manager.retired_v02`）、原生文件选择框、窗口状态恢复、Agy URL 协议分发器 |
| **浏览器指纹沙箱** | `browser/{mod,detector,fingerprint,geo,session}.rs`、`browser/launcher/{mod,vault_sync}.rs` | Chromium 探测、Metal/ANGLE 确定性硬件指纹、25 区时区/地理对齐、扩展装配、活跃浏览器 PID 会话注册 |
| **代理嗅探与调度** | `proxy/{mod,types,discovery,controller,parser,allocator}.rs` | 本机订阅与代理客户端嗅探（`proxy_db.json`）、动态 IP 绑定、Clash/Mihomo HTTP/NamedPipe/UnixSocket 节点切换 |
| **运行日志系统** | `logger/{mod,sanitizer,rotation}.rs` *(可选 `diagnostics` feature)* | `app.log` + `events.jsonl` 同步输出、重复日志折叠、`.gz` 轮转、无死锁 `crash.log` |
| **IPC 与本地网关** | `commands.rs`、`server/{mod,auth,routes}.rs`、`main.rs`、`constants.rs`、`version.rs` | Tauri IPC 命令路由、Bearer 鉴权回环网关、CLI 调度与编译期版本注入 |
