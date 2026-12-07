# macOS 跨平台适配与全功能改造实现计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 针对 macOS (Apple Silicon / Intel) 进行系统级跨平台改造与适配，提供地道的 macOS 桌面体验（原生 AppleScript Aqua 文件选择/保存面板、`open -R` 访达高亮、POSIX `flock` 文件锁单实例保护、Mac 原生 Chromium 发现链）与完整的代理联动生态（ClashX / Clash Verge Rev for Mac、Unix Domain Sockets、`pgrep` 进程嗅探），并在 Windows 开发机上通过严格的 `#[cfg]` 条件编译保证双端零退化、零冲突。

**Architecture:**
- **原生文件交互与窗口层 (`dialog.rs`, `main.rs`)**：抽象跨平台文件选择面板与文件夹定位（Windows Win32 `GetOpenFileNameW` vs macOS AppleScript / `open -R`）；抽象单实例检测（Windows Win32 Mutex vs macOS POSIX `flock`）；抽象窗口激活（Windows `SetForegroundWindow` vs macOS `osascript activate` / Tauri `set_focus`）。
- **浏览器与指纹沙箱层 (`browser.rs`)**：统一多平台 Chromium 探测体系，为 macOS 增加 Chrome, Edge, Brave, Arc 的标准 `/Applications` 及 `~/Applications` 路径扫描，沙箱 CDP 与隔离参数零差异复用。
- **代理特征库与嗅探引擎 (`proxy.rs`, `proxy_db.json`)**：扩充 macOS 版 Clash Verge Rev 与 ClashX / ClashX Pro 专属配置路径、默认控制端口与 Unix Domain Socket 路径，利用跨平台 `pgrep`/`ps` 替代 Win32 Toolhelp 快照。
- **协议分发与 OAuth 拦截层 (`shim.rs`, `tauri.conf.json`)**：实现 macOS 下的 URL 分流（OAuth 认证流量投递至本地 28888 端口 vs 常规网页 `open <url>` 原生直传）；在 `tauri.conf.json` 注册 macOS `CFBundleURLTypes` 协议声明与 `.app` / `.dmg` 打包规范。

**Tech Stack:** Rust (2021), Tauri 2.1, POSIX `flock`, AppleScript `osascript`, Unix Domain Sockets, Vue 3.5, TypeScript 5.7.

---

## 阶段一：系统基建、文件选择器与单实例跨平台改造

### Task 1.1: 跨平台文件选择器与访达定位联动 (`dialog.rs`)
- **Files:** `google-account-manager/src-tauri/src/dialog.rs`
- **Steps:**
  - [x] 1.1.1 编写 `dialog.rs` 的 macOS 分支：
    - `pick_vault_file_native`: 在 `target_os = "macos"` 下调用 `osascript` 唤起原生 Aqua 打开面板（限制 `.vault` 文件类型并设置默认目录）。
    - `save_vault_file_native`: 在 `target_os = "macos"` 下调用 `osascript` 唤起原生 Aqua 保存面板。
    - `reveal_in_explorer`: 在 `target_os = "macos"` 下执行 `open -R "<path>"`，在 Finder 中精确高亮文件。
  - [x] 1.1.2 保持通用 POSIX 路径与 `discover_vault_files()` 的跨平台兼容性。
  - [x] 1.1.3 编写单元测试验证跨平台逻辑。

### Task 1.2: 跨平台单实例互斥机制与窗口前置唤醒 (`main.rs`)
- **Files:** `google-account-manager/src-tauri/src/main.rs`
- **Steps:**
  - [x] 1.2.1 在 `main.rs` 中为 macOS / Unix 平台实现 `SingleInstanceFileLock`：通过 `~/.google_account_manager/app.lock` 执行非阻塞文件锁 `flock(LOCK_EX | LOCK_NB)`。
  - [x] 1.2.2 在 macOS 下实现 `bring_main_window_to_front()`：调用 `osascript -e 'tell application "Google Account Manager" to activate'` 保证多开或 OAuth 回调时秒级激活窗口。
  - [x] 1.2.3 规范 `windows_subsystem = "windows"` 仅在 Windows 下生效，避免影响 macOS 编译。

---

## 阶段二：macOS 原生 Chromium 发现链与指纹沙箱

### Task 2.1: 浏览器探测与启动器适配 (`browser.rs`)
- **Files:** `google-account-manager/src-tauri/src/browser.rs`
- **Steps:**
  - [x] 2.1.1 在 `find_chromium_executable` 中增加 macOS 原生浏览器应用扫描：
    - `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`
    - `/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge`
    - `/Applications/Brave Browser.app/Contents/MacOS/Brave Browser`
    - `/Applications/Arc.app/Contents/MacOS/Arc`
    - `/Applications/Chromium.app/Contents/MacOS/Chromium`
    - 以及用户主目录下对应的 `~/Applications/...` 路径。
  - [x] 2.1.2 在 `get_windows_default_browser` 重构为 `get_system_default_browser`，为 macOS 增加通过 `defaults read` / AppleScript 识别当前默认浏览器的逻辑。
  - [x] 2.1.3 保证 `launch_isolated_browser` 在 macOS 下正确生成隔离目录 `~/.google_account_manager/browsers/acc_{id}/` 并设置标准权限。
  - [x] 2.1.4 编写跨平台测试覆盖路径识别逻辑。

---

## 阶段三：代理特征知识库与嗅探引擎 macOS 扩展

### Task 3.1: 扩充代理规则库 (`proxy_db.json`)
- **Files:** `google-account-manager/src-tauri/src/proxy_db.json`
- **Steps:**
  - [x] 3.1.1 为 `clash-verge-rev` 补充 macOS 进程名与路径：
    - `processes`: 追加 `"verge-mihomo"`, `"clash-verge"`.
    - `config_dirs`: 追加 `~/Library/Application Support/io.github.clash-verge-rev.clash-verge-rev`, `~/Library/Application Support/clash-verge`.
    - `unix_sockets`: 追加 `["/tmp/verge-mihomo.sock", "/tmp/verge-mihomo-sidecar.sock"]`.
  - [x] 3.1.2 新增 `clashx` 客户端特征项：
    - `name`: "ClashX / ClashX Pro"
    - `processes`: `["ClashX", "ClashX Pro", "clash"]`
    - `config_dirs`: `["~/Library/Application Support/com.west2online.ClashX", "~/.config/clash"]`
    - `controller.default_ports`: `[9090]`

### Task 3.2: 跨平台进程嗅探与 Unix Domain Sockets 交互 (`proxy.rs`)
- **Files:** `google-account-manager/src-tauri/src/proxy.rs`
- **Steps:**
  - [x] 3.2.1 在 `is_process_running_windows` 泛化为跨平台 `is_process_running`，在 macOS 下通过 `pgrep` / `ps` 快速检查运行状态。
  - [x] 3.2.2 增加对 macOS Unix Domain Sockets (`/tmp/*.sock`) 的检测与 REST API 交互支持。
  - [x] 3.2.3 运行单元测试验证跨平台代理特征解析正确。

---

## 阶段四：macOS 协议分发、OAuth 拦截与打包配置

### Task 4.1: URL 协议分发器跨平台适配 (`shim.rs`)
- **Files:** `google-account-manager/src-tauri/src/shim.rs`
- **Steps:**
  - [x] 4.1.1 在 macOS 下完善 `passthrough_to_real_browser`：使用标准 `open <url>` 执行常规网页直传。
  - [x] 4.1.2 在 `find_real_browser_command` 中返回 macOS 的 `/usr/bin/open` 或已安装浏览器路径。
  - [x] 4.1.3 为 `backup_and_set_as_default_browser` 与 `restore_default_browser` 提供安全的 macOS 平台空载保护与日志提示。

### Task 4.2: Tauri macOS 打包规范与协议声明 (`tauri.conf.json`)
- **Files:** `google-account-manager/src-tauri/tauri.conf.json`
- **Steps:**
  - [x] 4.2.1 在 `tauri.conf.json` 的 `bundle` 区域增加 macOS Bundle 配置：
    - `targets`: `["app", "dmg"]` (当在 macOS 构建时生效).
    - `macOS.minimumSystemVersion`: `"10.15"`.
  - [x] 4.2.2 配置 `CFBundleURLTypes` 声明处理 `http` 与 `https` 协议。

---

## 阶段五：跨平台构建验证与端到端测试

### Task 5.1: 编译与质量保障
- **Files:** 全工程
- **Steps:**
  - [x] 5.1.1 运行 `cargo test --no-default-features --manifest-path google-account-manager/src-tauri/Cargo.toml` 验证所有单元测试 100% 通过。
  - [x] 5.1.2 运行 `npm test --prefix google-account-manager` 验证前端测试 100% 通过。
  - [x] 5.1.3 运行 `npm run build:single` 验证 Windows 端产物编译生成无误。
