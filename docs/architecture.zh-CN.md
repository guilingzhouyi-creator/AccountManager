# 系统架构详解

> [English](architecture.md) · [简体中文](architecture.zh-CN.md) · [文档中心](README.zh-CN.md)

**Google Account Manager** 采用 **Vue 3 + TypeScript** 响应式前端与模块化 **Rust** 核心引擎分离设计，并编译为两种互补产物形态：

1. **桌面主程序（`GoogleAccountManager-w` / `GoogleAccountManager-m`）**：启用 `desktop` 默认 feature 的 Tauri 2.1 原生桌面容器，负责原生 IPC、窗口几何状态记忆与单实例互斥锁。
2. **独立便携启动器（`Google-Account-Manager-w` / `Google-Account-Manager-m`）**：关闭桌面特性的 `--no-default-features` 自解压单文件引导器（`src-tauri/src/bin/standalone.rs`），在编译期压缩内嵌核心程序与 `WebView2Loader.dll`，支持免解压毫秒级 `--version` 自检。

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
  - `src/App.vue`：主工作区排版、筛选渲染与弹窗编排。
  - `src/composables/`：领域状态组合层（`useVaultSettings`、`useAccountSelection`、`useAgyOAuthBridge`）。
  - `src/utils/`：纯函数工具域（`parser`、`mask`、`sort`、`selection`、`popover`、`path`、`group-helper`、`group-color`、`clipboard`）。
  - `src/assets/cdp/`：注入至独立沙箱扩展的防关联与辅助填入脚本（`inject.js`、`autologin.js`）。

---

## 2. Rust 核心子系统矩阵（`src-tauri/src/`）

| 子系统 | 模块路径 | 核心职责 |
| :--- | :--- | :--- |
| **保险箱与密码学** | `crypto.rs`、`vault.rs`、`totp.rs`、`models.rs` | `GACV` 二进制加解密、`Argon2id` + `AES-256-GCM`、`V1 -> V2` 模型迁移、RFC 6238 TOTP 计算 |
| **路径与系统集成** | `paths.rs`、`dialog.rs`、`window_state.rs`、`shim.rs` | `~/.google_account_manager/` 路径体系、原生文件选择框、窗口状态恢复、Agy URL 协议分发器 |
| **浏览器指纹沙箱** | `browser/{mod,detector,fingerprint,geo,launcher,session}.rs` | Chromium 探测、确定性硬件指纹与时区对齐、扩展装配、活跃浏览器 PID 会话注册 |
| **代理嗅探与调度** | `proxy/{mod,types,discovery,controller,parser,allocator}.rs` | 代理客户端进程/端口嗅探（`proxy_db.json`）、Clash/Mihomo HTTP/NamedPipe/UnixSocket 节点切换 |
| **双通道日志与诊断** | `logger/{mod,sanitizer,rotation,diagnostics}.rs` | `app.log` + `events.jsonl` 同步输出、重复日志折叠、`.gz` 轮转、`gam-agent-diagnostics/v1` 报告 |
| **IPC 与本地网关** | `commands.rs`、`server.rs`、`main.rs`、`constants.rs`、`version.rs` | Tauri IPC 命令路由、Bearer 鉴权回环网关、CLI 调度与编译期版本注入 |
