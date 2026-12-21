# 账号管理器 (Account Manager)

> **纯离线、零知识单文件加密保险箱、毫秒级 RFC 6238 TOTP 动态口令引擎、多实例指纹浏览器隔离与代理节点协同调度器。**
>
> 最后验证：2026-12-09（`v0.3.1`）

[English](README.md) · [简体中文](README.zh-CN.md) · [文档中心](docs/README.zh-CN.md) · [Changelog (EN)](CHANGELOG.md) · [更新日志 (中文)](CHANGELOG.zh-CN.md) · [AI Agent 指南](AGENTS.md) · [系统架构](docs/architecture.zh-CN.md) · [安全与密码学](docs/security-and-cryptography.zh-CN.md) · [发布与打包](docs/release-and-packaging.zh-CN.md)

[![Windows CI](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/windows-ci.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/windows-ci.yml)
[![macOS CI](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/macos-ci.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/macos-ci.yml)
[![Security Audit](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/security-audit.yml/badge.svg?branch=main)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/security-audit.yml)
[![Release](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/release.yml/badge.svg)](https://github.com/guilingzhouyi-creator/AccountManager/actions/workflows/release.yml)
![Platform](https://img.shields.io/badge/platform-Windows%20x64%20%7C%20macOS%20Universal%202-0078D6?style=flat-square)
![Stack](https://img.shields.io/badge/stack-Vue%203%20%2B%20Tauri%202.13%20%2B%20Rust-DEA584?style=flat-square)
![Tests](https://img.shields.io/badge/tests-174%20passed%20(61%20TS%20%2B%20113%20Rust)-2EA043?style=flat-square)
[![License: MITNC-1.0](https://img.shields.io/badge/license-MITNC--1.0-red?style=flat-square)](LICENSE)

---

## 核心定位与解决的痛点

在多账号运营与研发场景下，依赖云端密码库或共用浏览器配置往往会带来集中泄密、Cookie/浏览器指纹串号关联、手动翻找 2FA 验证码及异构账号文本难整理等问题。

`账号管理器 (Account Manager)` 基于 **Vue 3 + TypeScript** 与 **Rust + Tauri 2.13**（`mimalloc` 内存分配器）安全内核构建，提供五项核心工程保障：

| 核心支柱 | 开箱即用能力 |
| :--- | :--- |
| **便携式单文件离线 `.vault`** | 零云端上报、零外部遥测。采用全新 **`AMVT v2`** 全头 AAD 容器与 **`Schema v3`** 格式（`%USERPROFILE%\.account_manager\accounts.vault`，支持一次性升迁旧 `GACV v1` 并固化封存，升级后不可退回旧版）。 |
| **银行级密码学防护** | **Argon2id**（`m=64 MiB`、`t=3`、`p=1`）强抗碰撞密钥派生 + **AES-256-GCM** 全头绑定 AAD 认证加密 + 锁库/析构时 `zeroize` 内存清零。 |
| **实时 RFC 6238 TOTP 引擎** | 本地毫秒级同步计算 6 位动态口令，支持 30 秒倒计时进度环与最后 5 秒临界变色预警。 |
| **防关联浏览器与代理隔离** | 为每个账号绑定独立 Chromium `User Data Dir` 与确定性指纹配置（WebGPU/Canvas/Audio/字体/时区对齐），自动清理非活跃配置凭据，并联动 Clash Verge / Mihomo / v2rayN 探活与一键切节点。 |
| **Agy Studio OAuth 接管分发** | 可选系统级 URL 协议接管（`--register-shim`），拦截 OAuth 授权跳转并无损唤醒最大化主窗口，自动置顶待认证账号并持久化双向认证状态。 |

---

## 系统架构

```mermaid
flowchart LR
    UI["Vue 3 + TypeScript UI<br/>(App.vue + composables/ + components/)"] -->|"Tauri IPC (主通道)"| Cmds["Rust IPC 命令分发<br/>(commands.rs)"]
    UI -->|"Loopback HTTP + Bearer Token (降级通道)"| Server["本地 HTTP 网关<br/>(server/{mod,auth,routes}.rs · 127.0.0.1:28888)"]
    Cmds --> Core["核心引擎 (account_manager_core)"]
    Server --> Core
    Core --> Vault["密码学与保险箱<br/>(crypto.rs · vault.rs · totp.rs)"]
    Core --> Browser["浏览器指纹隔离<br/>(browser/{detector,fingerprint,geo,session}.rs · launcher/)"]
    Core --> Proxy["代理嗅探与节点切换<br/>(proxy/{types,discovery,controller,parser,allocator}.rs)"]
    Core --> Logger["运行日志系统<br/>(logger/{mod,sanitizer,rotation}.rs)"]
    Vault --> Disk["~/.account_manager/*.vault"]
    Browser --> Chromium["独立 Chromium 沙箱 + CDP 注入"]
```

- **桌面端主程序（`AccountManager-w` / `AccountManager-m`）**：启用 `desktop` 与 `mimalloc-alloc` 的 Tauri v2 原生桌面应用，发行版严格剥离 COFF/调试目录（`DebugDirectory == 0`、零 `.pdb`）及所有测试/诊断代码。
- **独立便携启动器（`Account-Manager-w` / `Account-Manager-m`）**：独立 `am-launcher` 工作区 crate（`src-tauri/launcher/`），采用纯 Rust `ruzstd` 流式解压（`--version` 秒级输出 `v0.3.1w` / `v0.3.1m`）。

---

## 快速开始

### 方式一：下载与安装预编译发行版（`v0.3.1`）

- **最新正式版跳转页**：https://github.com/guilingzhouyi-creator/AccountManager/releases/latest
- **`v0.3.1` 发行归档与校验文件**：https://github.com/guilingzhouyi-creator/AccountManager/releases/tag/v0.3.1 · [`docs/releases/v0.3.1.md`](docs/releases/v0.3.1.md)

| 运行平台 | 发行形态 | 直接下载地址（`v0.3.1`） | 安装与系统适配说明 |
| :--- | :--- | :--- | :--- |
| **Windows x64** | **NSIS 安装向导** *（推荐）* | [`Account-Manager-v0.3.1-windows-x64-setup.exe`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-v0.3.1-windows-x64-setup.exe) | 安装至 `%LOCALAPPDATA%\Programs\Account Manager`（免管理员 UAC，支持 `/S` 静默升级与 WebView2 缺失自动下载引导） |
| **Windows x64** | **绿色便携包** | [`Account-Manager-v0.3.1-windows-x64.zip`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-v0.3.1-windows-x64.zip) | 解压后直接运行 `AccountManager-w.exe`，或运行 `快捷方式创建助手.bat`（支持 `/silent`） |
| **Windows x64** | **单文件启动器** | [`Account-Manager-w.exe`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-w.exe) | 内置 Zstd level-19 自解压与退出自愈，随处拷贝即用 |
| **macOS Universal 2** | **全量归档包（含安装脚本）** | [`Account-Manager-m.tar.gz`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/Account-Manager-m.tar.gz) | 解压后运行 `./install-macos.sh` 自动清理 Gatekeeper 隔离标记并安装至 `/Applications` |
| **macOS Universal 2** | **原生 `.app` 压缩包** | [`AccountManager-m-macOS.zip`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/AccountManager-m-macOS.zip) | 拖入 `/Applications` 后，如遇系统提示无法验证开发者，执行 `xattr -cr /Applications/AccountManager-m.app` |
| **完整性校验** | **SHA-256 哈希清单** | [`SHA256SUMS.txt`](https://github.com/guilingzhouyi-creator/AccountManager/releases/download/v0.3.1/SHA256SUMS.txt) | Windows：`Get-FileHash <文件> -Algorithm SHA256` · macOS：`shasum -a 256 -c SHA256SUMS.txt` |

完整产物矩阵、CycloneDX SBOM 与 SLSA 构建出处证明见 [`docs/release-and-packaging.zh-CN.md`](docs/release-and-packaging.zh-CN.md) 与 [`CHANGELOG.zh-CN.md`](CHANGELOG.zh-CN.md)。

### 方式二：源码编译与全量验证

```powershell
# 1. 安装前端依赖
npm install

# 2. 运行前后端单测、静态 Lint、文档门禁与前端构建
npm test
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml
cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
oxlint src scripts tests
npm run docs:verify
npm run build

# 3. 执行全仓质量综合审计看板（含平台切片验证）
npm run audit

# 4. 构建 Windows 全形态发行产物并同步桌面快捷方式
npm run build:w
npm run shortcut:update
```

---

## 仓库目录与文档索引

| 路径 | 职责说明 |
| :--- | :--- |
| `src/` | Vue 3 前端（`App.vue`、`composables/`、`components/`、`utils/`、`constants/`、`assets/cdp/`） |
| `src-tauri/` | Rust 安全核心（`crypto`、`vault`、`legacy_upgrade`、`totp`、`browser/`、`proxy/`、`logger/`、`server/`、`shim/`、`commands`、`launcher/`） |
| `scripts/` | 工程脚本域（`build/`、`ops/`、`qa/`、`lib/`、`assets/`） |
| `tests/` | Node.js 原生 TypeScript 测试套件（`npm test`） |
| [`docs/README.zh-CN.md`](docs/README.zh-CN.md) · [`docs/README.md`](docs/README.md) | **双语统一文档中心与按角色阅读地图** |
| [`CHANGELOG.zh-CN.md`](CHANGELOG.zh-CN.md) · [`CHANGELOG.md`](CHANGELOG.md) | **双语更新日志与版本演进记录（`v0.1.0` .. `v0.3.1`）** |
| [`AGENTS.md`](AGENTS.md) · [`docs/agent-guide.zh-CN.md`](docs/agent-guide.zh-CN.md) | **AI Agent 工作区导读与诊断协议**（[English](docs/agent-guide.md)） |
| [`CONTRIBUTING.zh-CN.md`](CONTRIBUTING.zh-CN.md) · [`SECURITY.zh-CN.md`](SECURITY.zh-CN.md) · [`SUPPORT.zh-CN.md`](SUPPORT.zh-CN.md) | **贡献规范、安全信任边界与问题支持路由** |

---

## 开源协议

本项目采用 [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)（`LicenseRef-MITNC-1.0`）协议发布（非 OSI 开源，禁止 Anthropic 及其关联方使用）。
