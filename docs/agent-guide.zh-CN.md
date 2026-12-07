# AI Agent 操作与诊断指南

> [English](agent-guide.md) · [简体中文](agent-guide.zh-CN.md) · [根目录 AGENTS.md](../AGENTS.md) · [文档中心](README.zh-CN.md)

本指南面向在 **账号管理器 (Account Manager)** 仓库中协作的 AI Coding Agent，说明运行期日志契约、发行版纯净门禁、数据隐私边界与全链路验证命令。

---

## 1. 运行期数据与隐私红线

- **严禁提交用户数据**：真实密码箱（`*.vault`）、浏览器指纹配置目录（`browsers/`）、运行日志（`logs/`）与 `runtime_gateway.json` 存放于 `%USERPROFILE%\.account_manager\`（或 `~/.account_manager/`，启动时自动无损迁移旧 `.google_account_manager/` 数据）。
- **严禁提交构建缓存**：`dist/`、`dist-packages/`、`src-tauri/target/` 与 `node_modules/` 保持忽略；`dist-release/` 下仅追踪版本台账 `RELEASE_LEDGER.json`。
- **脚本去硬编码**：所有工具脚本必须通过 `$PSScriptRoot` / `import.meta.url` 相对定位，严禁硬编码盘符、个人工作站路径或远端凭据。

---

## 2. 无头日志契约与发行版纯净红线

全部底层无头遥测（`app.log`、`events.jsonl`、`crash.log`）及独立 CLI 子命令（`--help`、`list`、`totp`、`server`、`create`、`add`、`register-shim`、`unregister-shim`、`--version`）统一采用**纯正 ASCII 英文**（无中文字符与装饰 Emoji），并使用规范子系统标签（`MAIN`、`SERVER`、`OAUTH`、`SHIM`、`BROWSER`、`PROXY`、`VAULT`、`WINDOW`、`LOGGER`、`CLI`、`VERSION`、`PANIC`）；前端桌面 GUI 弹窗与交互提示保留面向终端用户的本地化显示。

默认发行版严格剥离可选的 `diagnostics` 与 `testing` 特性，要求零 COFF/DebugDirectory 调试符号、零 `.pdb`、`dist/` 零 `console.*` 与 sourcemap（通过 `npm run verify:prod` 自动核验）。

`list` 子命令默认屏蔽账户密码（`password`）与 TOTP 密钥（`two_factor_secret`），仅在显式传入 `--reveal-secrets` 时回显明文密码。

| 观测产物 | 数据格式 | 用途说明 |
| :--- | :--- | :--- |
| `~/.account_manager/logs/app.log` | 文本流（含 `[DEDUP xN]` 折叠） | 脱敏后可读运行日志，单文件达 `10 MiB` 自动 `.gz` 轮转（保留 5 档） |
| `~/.account_manager/logs/events.jsonl` | JSON Lines（`LogEventRecord`） | 机器可解析事件流，含 `session`、`pid`、`tid`、`subsystem`、`src`、`repeat_count` |
| `~/.account_manager/logs/crash.log` | 文本 | 无死锁 Panic Hook 捕获的崩溃现场与堆栈 |
| `~/.account_manager/runtime_gateway.json` | JSON | 本地回环网关端口、一次性 Bearer Token 与进程 PID |
| `--features diagnostics` *(仅开发/排障可选)* | JSON（`gam-agent-diagnostics/v1`） | 可选诊断快照（`generate_agent_diagnostic_json()`），默认发行版已彻底剔除 |

---

## 3. 标准验证命令矩阵

```powershell
# 快速回归（单测 + 前端构建 + 版本台账 + 文档门禁）
npm test
cargo test --no-default-features --manifest-path src-tauri/Cargo.toml
npm run build
npm run docs:verify

# 零告警静态门禁
cargo clippy --no-default-features --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
oxlint src scripts tests

# 全仓审计与 Auto Review 门禁
npm run audit
npm run review:gate
```
