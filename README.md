# Google 账号管理保险箱 (Local Offline Google Account Vault)

轻量化、纯离线、零网络外联的本地谷歌账号管理系统，支持多账号完整 CRUD、单文件便携式加密保险箱（`.vault`）以及 RFC 6238 2FA / TOTP 动态口令实时解密计算。

---

## 一、 核心功能与字段契约

每个账号包含完整 7 维管理字段：

| 字段名称 | 英文键名 | 说明 |
| :--- | :--- | :--- |
| **账号邮箱** | `account_email` | Google 登录邮箱（如 `user@gmail.com`），支持一键复制 |
| **账号名称** | `account_name` | 自定义显示名称 / 备注别名（如 `个人主号`、`Google Cloud 开发者`） |
| **账号密码** | `password` | 登录密码，支持隐藏/明文切换、一键复制与随机高强密码生成器 |
| **辅助邮箱** | `recovery_email` | 绑定的安全救援邮箱，支持一键复制 |
| **辅助电话** | `recovery_phone` | 绑定的安全救援手机号，支持一键复制 |
| **2FA 密钥** | `two_factor_secret` | Google Authenticator 的 Base32 密钥（自动转大写、去除空格与连字符） |
| **补充备注** | `notes` | 备用恢复验证码（8位数字码）、安全问题答案、注册日期与 IP 记录 |

---

## 二、 密码学与安全架构

### 1. 便携式单文件加密格式 (`*.vault`)
保险箱采用免安装的单一二进制文件存储，格式拓扑如下：

```
+---------------+----------------+----------------+----------------+------------------------+
| MAGIC (4B)    | VERSION (2B)   | SALT (32B)     | NONCE (12B)    | CIPHERTEXT + TAG (var) |
| b"GACV"       | 0x0001         | Argon2id 随机盐| AES-GCM Nonce  | 密文 JSON + 16B 认证标签|
+---------------+----------------+----------------+----------------+------------------------+
```

- **主密码密钥派生**：通过 **Argon2id**（内存 64MB，迭代 3 次，并行度 1）派生 256 位加密主密钥，强抗 GPU/ASIC 离线暴力破解；
- **认证加密**：通过 **AES-256-GCM** 进行对称加密，任何对文件的篡改或密码错误均会在解密阶段被认证标签校验拦截（返回确定性解密失败）；
- **崩溃安全原子落盘**：每次保存先写入 `*.tmp` 临时文件并同步刷盘（`sync_all`），再原子重命名替换，防止突然断电或程序崩溃导致数据损坏；
- **内存安全（Zeroize）**：敏感派生密钥与主密码在用毕或锁定保险箱时立即零化清空，防止内存 Dump 泄露。

---

## 三、 2FA (RFC 6238 TOTP) 解密算法

基于 RFC 6238 (TOTP) 与 RFC 4226 (HOTP) 标准实现：
1. **输入归一化**：清洗 Base32 字符串，移除空格与 `-`，统一转大写并按 8 字节边界自动补齐 `=`；
2. **时间步长计算**：取当前 Unix 秒级时间戳 $T = \lfloor \frac{\text{now}}{30} \rfloor$，转为 8 字节大端整数；
3. **散列计算**：使用 Base32 解码后的二进制密钥对时间步长进行 **HMAC-SHA1** 签名；
4. **动态截断 (Dynamic Truncation)**：取哈希值末字节的低 4 位作为偏移量，提取 4 字节生成 31 位无符号整数；
5. **取模输出**：$\text{Code} = (\text{Truncated} \bmod 10^6)$，前置补零输出 6 位数字验证码；
6. **倒计时环**：计算当前周期剩余秒数 $30 - (\text{now} \bmod 30)$，前端每秒动态刷新倒计时环并在剩余时间 $\le 5$ 秒时发出变色警示。

---

## 四、 编译与测试验证

### 1. 核心 Rust 引擎单元测试
```powershell
cd google-account-manager/src-tauri
cargo test
```
全部 8 个单测（RFC 6238 标准测试矢量、加解密等价性、防篡改断言、密码错误校验、CRUD 生命周期与原子写入）100% 通过。

### 2. CLI 命令行使用方式
编译产物位于 `google-account-manager/src-tauri/target/debug/google-account-manager-core.exe`：

```powershell
$exe = ".\target\debug\google-account-manager-core.exe"

# 1. 实时计算任意 2FA 动态码
& $exe totp JBSWY3DPEHPK3PXP

# 2. 创建新加密保险箱
& $exe create accounts.vault "MyMasterPassword!2026"

# 3. 添加账号
& $exe add accounts.vault "MyMasterPassword!2026" "work@gmail.com" "工作号" "Pass123!" "rec@outlook.com" "+123456789" "JBSWY3DPEHPK3PXP"

# 4. 列出保险箱内所有账号及实时 2FA 动态码
& $exe list accounts.vault "MyMasterPassword!2026"
```

### 3. 前端 Web / 桌面界面构建
```powershell
cd google-account-manager
npm run build    # 生产构建（仅 93KB，极速启动）
npm run dev      # 启动本地开发预览服务器 (http://localhost:5173)
```

---

## 五、 离线与便携性

- **零外部服务依赖**：不连接任何外部网络、不发送任何遥测数据，支持在物理断网环境中完整运行；
- **绿色免安装**：单个 `.vault` 加密文件与单个可执行程序即可随 U 盘或移动硬盘迁移。
