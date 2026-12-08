# 安全策略（Security Policy）

[English](SECURITY.md) · [简体中文](SECURITY.zh-CN.md) · [安全与密码学详解](docs/security-and-cryptography.zh-CN.md)

## 架构信任边界

`账号管理器 (Account Manager)` 严格践行纯离线隔离、认证加密与本地最小暴露面原则：

1. **零云端外联与零知识 `.vault` 存储**：
   - 所有账号凭据均通过 **Argon2id**（`m_cost = 65536 KiB`、`t_cost = 3`、`p_cost = 1`）与 **AES-256-GCM** 在本地加密存储（`AMVT` v2 64 字节全头 AAD 封装：`Magic[4] + Version[2] + Flags[2] + MinApp[4] + Salt[32] + Nonce[12] + Reserved[8] + Ciphertext + Tag[16]`），支持旧 `GACV v1` 一次性冷备份后单向升迁并阻断降级退回。
   - 派生主密钥与主密码在锁库或对象销毁时通过 `zeroize` 强制清零。
   - 落盘写入严格采用 `.tmp` 临时文件 + `sync_all` 物理刷盘 + 原子重命名覆盖与备份轮转。
2. **本地回环 HTTP 网关防护（`server/{mod,auth,routes}.rs`）**：
   - 仅绑定 `127.0.0.1`（默认 `28888` 端口，冲突时自动探测回落），绝不暴露公网监听接口。
   - 每次启动通过密码学安全随机数生成一次性会话 Bearer Token（`runtime_gateway.json`），结合常量时间比对（`constant_time_str_eq`）与严格 `Origin` 白名单（`tauri://localhost`、`127.0.0.1`、`localhost`、`[::1]`）阻断跨站拖库。
3. **浏览器指纹沙箱与凭据擦除**：
   - 每个账号运行于 `~/.account_manager/browsers/` 下独立 `User Data Dir`，强制拦截非代理 UDP WebRTC 泄漏并禁用 QUIC。
   - 启动前自动清理非活跃配置的遗留自动填充凭据，剪贴板敏感字段支持定时自动清除。
4. **发行版脱敏与无调试剥离（`logger/sanitizer.rs` & `verify:prod`）**：
   - 主日志（`app.log`）、事件流（`events.jsonl`）与崩溃转储（`crash.log`）在落盘前均按 UTF-8 安全边界自动掩码密码、2FA 密钥、Bearer/Basic Token、Cookie 及 URL 敏感参数。
   - 默认发行产物剔除 `diagnostics` 与 `testing` 代码封装，Web 包丢弃 `console.*`/`debugger`，二进制剥离 COFF 与调试目录（`DebugDirectory == 0`）。

---

## 漏洞披露渠道

请**不要**在公开 GitHub Issue 中披露未修复的安全漏洞。

如发现密码学缺陷、回环网关鉴权绕过、CSP/XSS 逃逸、路径遍历或凭据残留问题，请通过 **GitHub Security Advisories**（`https://github.com/guilingzhouyi-creator/AccountManager/security/advisories/new`）私密提交报告，并附带：

- 软件版本号（`vX.Y.Zw` / `vX.Y.Zm`）与 Git Commit
- 操作系统及运行形态（Tauri 桌面容器 vs 独立启动器 HTTP 模式）
- 最小复现步骤及预期与实际行为差异
