# Google & ChatGPT 智能账号管理保险箱

[![CI](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/release.yml/badge.svg)](https://github.com/guilingzhouyi-creator/GoogleAccountManager/actions/workflows/release.yml)
[![Tests](https://img.shields.io/badge/tests-86%20passed-brightgreen.svg)](tests/)
[![Rust](https://img.shields.io/badge/rust-2021%20edition-orange.svg)](src-tauri/)
[![Vue 3](https://img.shields.io/badge/vue-3.5%20%2B%20typescript-blue.svg)](src/)
[![Tauri](https://img.shields.io/badge/tauri-v2.1-informational.svg)](src-tauri/)
[![Quality Gate](https://img.shields.io/badge/code%20quality-auto%20review%20passed-success.svg)](.auto-refactor/)

轻量化、纯离线、零网络外联的工业级谷歌与 ChatGPT 账号管理系统。支持多账号完整凭据管理、单文件便携式加密保险箱（`.vault`）、RFC 6238 2FA / TOTP 动态口令实时解密计算、多实例浏览器指纹隔离与代理客户端自动联动。

---

## 一、 核心功能与特性

- 🛡️ **单文件离线加密存储**：零云端上报、零知识主密码派生，单文件 `.vault` 即为完整密码箱，支持随时跨机迁移。
- 🔐 **银行级安全密码学**：**Argon2id** 内存强抗碰撞算法密钥派生 + **AES-256-GCM** 认证加密 + 内存敏感情报强制清零 (**Zeroize**) + 断电原子落盘保护。
- ⚡ **RFC 6238 TOTP 实时引擎**：精确毫秒级同步计算 6 位动态口令，提供动态倒计时进度环与 5 秒变色临界预警。
- 🌐 **代理探测与多实例环境隔离**：自动识别 Clash Verge Rev 与 Mihomo Party 本地代理端口，支持为每个账号绑定独立浏览器配置（User Data Dir）与出口节点。
- 📋 **智能多格式粘贴解析**：自动解构异构文本（支持 `----`、`|`、键值对标签等任意格式混合粘贴），智能提取账号、密码、2FA 密钥与辅助邮箱。
- 🖥️ **响应式多视图与几何自愈**：紧凑卡片、完整卡片、密集表格三模式无缝切换，应用启动时自适应全屏并记忆窗口几何尺寸。
- 🚀 **Agy Studio 联动调度器**：支持一键注册系统级浏览器 Shim 分发器，自动拦截 Google OAuth 授权跳转并指派环境。

---

## 二、 密码学与安全架构

### 1. 便携式单文件加密格式 (`*.vault`)
保险箱采用免安装的单一二进制文件存储，文件拓扑结构如下：

```text
+---------------+----------------+----------------+----------------+------------------------+
| MAGIC (4B)    | VERSION (2B)   | SALT (32B)     | NONCE (12B)    | CIPHERTEXT + TAG (var) |
| b"GACV"       | 0x0001         | Argon2id 随机盐| AES-GCM Nonce  | 密文 JSON + 16B 认证标签|
+---------------+----------------+----------------+----------------+------------------------+
```

- **主密码密钥派生**：通过 **Argon2id**（内存 64MB，迭代 3 次，并行度 1）派生 256 位加密主密钥，强抗 GPU/ASIC 离线暴力破解；
- **认证加密**：通过 **AES-256-GCM** 进行对称加密，任何对文件的篡改或密码错误均会在解密阶段被认证标签校验拦截（返回确定性解密失败）；
- **崩溃安全原子落盘**：每次保存先写入 `*.tmp` 临时文件并同步刷盘（`sync_all`），再原子重命名替换，防止突然断电或程序崩溃导致数据损坏；
- **内存安全（Zeroize）**：敏感派生密钥与主密码在用毕或锁定保险箱时立即零化清空，防止内存 Dump 泄露。

### 2. 账号字段管理契约

| 字段名称 | 英文键名 | 说明 |
| :--- | :--- | :--- |
| **账号邮箱** | `account_email` | Google / OpenAI 登录邮箱，格式校验与一键复制 |
| **账号名称** | `account_name` | 自定义业务别名（支持自然数排序，如“学生组2 < 学生组10”） |
| **账号密码** | `password` | 登录密码，默认脱敏掩码，支持悬浮明文查看与密码生成器 |
| **2FA 密钥** | `two_factor_secret` | RFC 6238 Base32 密钥，自动去除空格和破折号并实时计算动态码 |
| **辅助邮箱** | `recovery_email` | 绑定的安全救援邮箱，支持快捷复制 |
| **辅助电话** | `recovery_phone` | 绑定的救援电话，支持国际区号 |
| **代理节点** | `proxy_node` | 绑定的出海代理节点，启动环境时自动注入代理参数 |
| **补充备注** | `notes` | 备用恢复码、安全问题答案、创建日期及其他元数据 |

---

## 三、 下载与安装

请参阅完整 **[产品发布介绍文档 (RELEASE.md)](RELEASE.md)** 获取各平台制品详情与使用指南。

### 🪟 Windows (x64)
- **官方安装向导（推荐日常使用）**: `Google-Account-Manager-v0.1.0-windows-x64-setup.exe`
  - 双击安装至标准应用目录，自动生成开始菜单与桌面快捷方式，支持控制面板干净卸载，无需管理员 UAC 提权。
- **全量绿色便携包（推荐移动办公）**: `Google-Account-Manager-v0.1.0-windows-x64.zip`
  - 解压即用，内附 `快捷方式创建助手.bat`、`卸载快捷方式.bat` 与说明书。
- **单文件免安装启动器**: `Google-Account-Manager-w.exe`
  - 零外部依赖单文件自解压自愈启动器。

### 🍏 macOS (Universal 2 - Apple Silicon & Intel)
- **原生应用安装包**: `GoogleAccountManager-m-macOS.zip`
  - 解压后将 `GoogleAccountManager-m.app` 拖移至 `/Applications` 即可运行。
- **命令行与应用综合包**: `Google-Account-Manager-m.tar.gz`

---

## 四、 本地编译与质量验证

### 1. 安装依赖
```bash
npm install
```

### 2. 执行全量自动化测试套件
```bash
# 1. 运行前端 21 项单元测试 (邮箱脱敏、剪贴板解析、自然排序、路径规范化)
npm test

# 2. 运行 Rust 核心 65 项加密与保险箱测试 (RFC 6238、Argon2id+AES-GCM、防篡改、并发)
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml

# 3. 运行 Auto Review 工业级代码质量门禁 (Exit Code 0)
npm run review:gate
```

### 3. 本地打包发布
```bash
# Windows 全形态制品打包 (生成 NSIS 安装包、便携 Zip、独立启动器与 SHA-256 清单)
npm run build:w

# macOS 平台源码切分与打包
npm run build:m
```

---

## 五、 GitHub Actions CI/CD 自动化发包

项目已配置 `.github/workflows/release.yml` 自动化流水线：
- **触发条件**：向仓库推送 `v*` 格式版本标签（例如 `v0.1.0`）；
- **执行流程**：
  1. `quality-gate`：运行 Auto Review 代码规范检查 + 86 项自动化测试；
  2. `build-windows`：自动编译 Vite 前端、Tauri NSIS 安装包、便携 Zip 与启动器；
  3. `build-macos`：在 Apple Silicon 虚拟机编译 aarch64 + x86_64 二进制并生成 Universal 2 `.app`；
  4. `publish-release`：汇聚全部资产，生成全量 `SHA256SUMS.txt` 校验和，并自动发布至 GitHub Releases。

---

## 六、 开源协议

本项目遵循 [MIT License](LICENSE) 商业友好开源协议。
