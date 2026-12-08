# 安全与密码学规范

> [English](security-and-cryptography.md) · [简体中文](security-and-cryptography.zh-CN.md) · [文档中心](README.zh-CN.md)

## 1. 单文件 `.vault` 二进制封装格式（`AMVT` v2 · 全头 AAD 防降级容器）

所有账号凭据均以单文件离线密文容器存储（默认路径：`~/.account_manager/accounts.vault`；旧目录在首次迁入后自动归档退役至 `~/.google_account_manager.retired_v02`，旧 `GACV v1` 库经一次性冷备份 `<vault>.v02_archive.bak` 后单向升迁至 `AMVT v2`，不可逆回退）：

```text
+-------------+------------+----------+---------------+------------+-------------+-------------+------------------+
| MAGIC (4B)  | VER (2B)   | FLAGS(2) | MIN_APP (4B)  | SALT (32B) | NONCE (12B) | RESERVED(8) | 密文 + TAG (var) |
| b"AMVT"     | 0x0002 BE  | 0x0001   | [0, 3, 0, 0]  | Argon2id   | AES-GCM IV  | 0x00...     | JSON + 16B Tag   |
+-------------+------------+----------+---------------+------------+-------------+-------------+------------------+
\__________________________________ 64 字节全头绑定 AES-256-GCM AAD 认证数据 __________________________________/
```

- **密钥派生（KDF）**：采用 **Argon2id**（`m_cost = 65536 KiB`、`t_cost = 3`、`p_cost = 1`）派生 256 位加密主密钥（`ARGON2_SALT_LENGTH = 32` 由 `constants.rs` 统一约束）。
- **全头 AAD 认证加密（AEAD）**：采用 **AES-256-GCM**（`AES_GCM_NONCE_LENGTH = 12`），将 64 字节文件头作为 Associated Data 绑定加密；文件头标志位、版本号或密文认证标签任何字节篡改均会被确定的校验拦阻。
- **双层不可逆防降级**：`<= v0.2.4` 旧版本无法解析 `AMVT v2` 魔数头；同时结构内封存 `Schema v3`（含 `min_app_version`），低版本程序拒绝降级打开（`MinimumAppVersionRequired` / `DowngradeBlocked`）。
- **内存清零与崩溃安全原子落盘**：主密码、密钥及解密明文在锁库和析构时执行 `zeroize` 擦除；写入采用 `.tmp` + `sync_all` + 滚动备份与原子重命名。

---

## 2. 本地回环 HTTP 网关防护（`src-tauri/src/server/`）

当应用运行在本地 HTTP 降级模式（默认 `127.0.0.1:28888`）时：

- **回环绑定与并发封顶**：仅监听 `127.0.0.1`，并受 `MAX_CONCURRENT_HTTP_CONNS` 并发连接上限保护。
- **进程级一次性 Bearer Token**：启动时生成 256 位随机密钥写入 `runtime_gateway.json`，并通过常量时间比对函数 `constant_time_str_eq` 鉴权。
- **严格 Origin 白名单**：`is_trusted_origin()` 仅放行 `tauri://localhost`、`http(s)://tauri.localhost`、`127.0.0.1`、`localhost` 与 `[::1]` 来源，阻断第三方网页跨域探测。

---

## 3. 浏览器沙箱隔离与日志脱敏

- **沙箱与网络防泄漏**：每个账号绑定独立 `User Data Dir`，强制注入 `--disable-quic`、`--force-webrtc-ip-handling-policy=disable_non_proxied_udp`、`--enable-features=WebRtcHideLocalIpsWithMdns` 与节点地理/语言/时区对齐。
- **非活跃凭据擦除**：拉起浏览器前调用 `scrub_inactive_profile_credentials` 清理非活跃配置残留的自动填充或 MSA 凭据。
- **日志脱敏引擎（`logger/sanitizer.rs`）**：`sanitize_sensitive_data()` 在落盘前按 UTF-8 安全边界屏蔽 JSON 敏感键、URL Query 凭据参数、`Bearer`/`Basic` 认证头与 `Cookie` 内容，同时保留 `exit_code` / `status_code` 等排障字段。
