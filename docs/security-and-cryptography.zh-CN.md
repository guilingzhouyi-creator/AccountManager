# 安全与密码学规范

> [English](security-and-cryptography.md) · [简体中文](security-and-cryptography.zh-CN.md) · [文档中心](README.zh-CN.md)

## 1. 单文件 `.vault` 二进制封装格式（`GACV`）

所有账号凭据均以单文件离线密文容器存储（默认路径：`~/.account_manager/accounts.vault`，并自动兼容无损迁移旧 `~/.google_account_manager/`）：

```text
+-------------------+--------------------+--------------------+--------------------+----------------------------+
| MAGIC (4 Bytes)   | VERSION (2 Bytes)  | SALT (32 Bytes)    | NONCE (12 Bytes)   | CIPHERTEXT + TAG (var)     |
| b"GACV"           | 0x0001 (大端序)    | CSPRNG 随机 Salt   | AES-GCM Nonce      | 密文 JSON + 16B 认证 Tag   |
+-------------------+--------------------+--------------------+--------------------+----------------------------+
```

- **密钥派生（KDF）**：采用 **Argon2id**（`m_cost = 65536 KiB`、`t_cost = 3`、`p_cost = 1`）派生 256 位加密主密钥（`ARGON2_SALT_LENGTH = 32` 由 `constants.rs` 统一约束）。
- **认证加密（AEAD）**：采用 **AES-256-GCM**（`AES_GCM_NONCE_LENGTH = 12`）。文件头、密文或 16 字节认证标签发生任何字节篡改均会在解密阶段被确定性拦截。
- **内存清零（`zeroize`）**：锁库或 `VaultManager::drop` 时对主密码、派生主密钥及中间缓冲执行内存覆写清零。
- **崩溃安全原子落盘**：保存先写入 `.tmp` 临时文件并执行 `sync_all` 物理刷盘，随后轮转备份并原子重命名替换目标 `.vault` 文件。

---

## 2. 本地回环 HTTP 网关防护（`src-tauri/src/server.rs`）

当应用运行在本地 HTTP 降级模式（默认 `127.0.0.1:28888`）时：

- **回环绑定与并发封顶**：仅监听 `127.0.0.1`，并受 `MAX_CONCURRENT_HTTP_CONNS` 并发连接上限保护。
- **进程级一次性 Bearer Token**：启动时生成 256 位随机密钥写入 `runtime_gateway.json`，并通过常量时间比对函数 `constant_time_str_eq` 鉴权。
- **严格 Origin 白名单**：`is_trusted_origin()` 仅放行 `tauri://localhost`、`http(s)://tauri.localhost`、`127.0.0.1`、`localhost` 与 `[::1]` 来源，阻断第三方网页跨域探测。

---

## 3. 浏览器沙箱隔离与日志脱敏

- **沙箱与网络防泄漏**：每个账号绑定独立 `User Data Dir`，强制注入 `--disable-quic`、`--force-webrtc-ip-handling-policy=disable_non_proxied_udp`、`--enable-features=WebRtcHideLocalIpsWithMdns` 与节点地理/语言/时区对齐。
- **非活跃凭据擦除**：拉起浏览器前调用 `scrub_inactive_profile_credentials` 清理非活跃配置残留的自动填充或 MSA 凭据。
- **日志脱敏引擎（`logger/sanitizer.rs`）**：`sanitize_sensitive_data()` 在落盘前按 UTF-8 安全边界屏蔽 JSON 敏感键、URL Query 凭据参数、`Bearer`/`Basic` 认证头与 `Cookie` 内容，同时保留 `exit_code` / `status_code` 等排障字段。
