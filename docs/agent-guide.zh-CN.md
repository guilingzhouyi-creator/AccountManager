# AI Agent 操作与诊断指南

> [English](agent-guide.md) · [简体中文](agent-guide.zh-CN.md) · [根目录 AGENTS.md](../AGENTS.md) · [文档中心](README.zh-CN.md)

本指南面向在 **Google Account Manager** 仓库中协作的 AI Coding Agent，说明运行期遥测格式、数据隐私边界与全链路验证命令。

---

## 1. 运行期数据与隐私红线

- **严禁提交用户数据**：真实密码箱（`*.vault`）、浏览器指纹配置目录（`browsers/`）、运行日志（`logs/`）与 `runtime_gateway.json` 一律存放于 `%USERPROFILE%\.google_account_manager\`（或 `~/.google_account_manager/`）。
- **严禁提交构建缓存**：`dist/`、`dist-packages/`、`src-tauri/target/` 与 `node_modules/` 保持忽略；`dist-release/` 下仅追踪版本台账 `RELEASE_LEDGER.json`。
- **脚本去硬编码**：所有工具脚本必须通过 `$PSScriptRoot` / `import.meta.url` 相对定位，严禁硬编码盘符、个人工作站路径或远端凭据。

---

## 2. 结构化 Agent 诊断契约（`gam-agent-diagnostics/v1`）

全部底层无头遥测（`app.log`、`events.jsonl`、`crash.log`）、结构化诊断输出（`gam-agent-diagnostics/v1` 中的 `anomalies` 与 `proxy.client_name`）及独立 CLI 子命令（`--help`、`list`、`totp`、`server`、`create`、`add`、`register-shim`、`unregister-shim`、`--version`）统一采用**纯正 ASCII 英文**（无中文字符与装饰 Emoji），并使用规范子系统标签（`MAIN`、`SERVER`、`OAUTH`、`SHIM`、`BROWSER`、`PROXY`、`VAULT`、`WINDOW`、`LOGGER`、`CLI`、`VERSION`、`PANIC`）；前端桌面 GUI 弹窗与交互提示保留面向终端用户的本地化显示。

`list` 子命令默认屏蔽账户密码（`password`）与 TOTP 密钥（`two_factor_secret`），仅在显式传入 `--reveal-secrets` 时回显明文密码。

| 观测产物 | 数据格式 | 用途说明 |
| :--- | :--- | :--- |
| `~/.google_account_manager/logs/app.log` | 文本流（含 `[DEDUP xN]` 折叠） | 脱敏后可读运行日志，单文件达 `10 MiB` 自动 `.gz` 轮转（保留 5 档） |
| `~/.google_account_manager/logs/events.jsonl` | JSON Lines（`LogEventRecord`） | 机器可解析事件流，含 `session`、`pid`、`tid`、`subsystem`、`src`、`repeat_count` |
| `~/.google_account_manager/logs/crash.log` | 文本 | 无死锁 Panic Hook 捕获的崩溃现场与堆栈 |
| `~/.google_account_manager/runtime_gateway.json` | JSON | 本地回环网关端口、一次性 Bearer Token 与进程 PID |
| `generate_agent_diagnostic_json()` | JSON（`gam-agent-diagnostics/v1`） | 一键诊断快照，覆盖 `version`、`system`、`browser`、`proxy`、`shim`、`storage` 与 `anomalies` |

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
