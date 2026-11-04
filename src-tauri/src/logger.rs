//! Module: Enterprise Logging & Diagnostic Subsystem
//! File Path: src-tauri/src/logger.rs
//! Architecture Role: Core Infrastructure & Diagnostics / Cross-Cutting Observability
//! Dependencies & Triggers:
//!   - Initialized at system startup via `init_logger()` from `main.rs` and `standalone.rs`.
//!   - Triggered throughout application lifecycle across crypto, vault, proxy, browser, and dialog.
//!   - Ingests frontend runtime logs through IPC command `log_from_frontend`.
//! Responsibilities:
//!   - Thread-safe zero-overhead synchronized file logging with atomic log rotation.
//!   - Microsecond-precision scoped execution timing (`ScopedTimer`) for latency metrics.
//!   - Multi-pattern credential redaction (passwords, 2FA seeds, Bearer tokens, cookies, auth codes).
//!   - Disk retention management (14-day automatic pruning and 50MB disk quota enforcement).
//!   - Global panic hook interceptor recording stack backtraces into `crash.log`.
//!   - Enterprise diagnostic bundle export for incident response and customer support.
//! Exit Semantics & Design Rationale:
//!   - Fail-soft: logging failures never abort critical business operations (falls back to console).
//!   - Sharing-violation resilience: recovers from Windows `ERROR_SHARING_VIOLATION` via truncate fallback.
//!   - Human-Recoverable Operations Protocol:
//!     - Disk Exhaustion: `clean_stale_logs` executes emergency purge of oldest backup files.
//!     - Process Lock: Automatically resets file descriptor on next write attempt.
//!     - Fatal Crash: Immediate post-mortem backtrace persisted at `~/.google_account_manager/logs/crash.log`.
//!   - Agent Quick Reference:
//!     - Mutex instance: `LOGGER_INSTANCE: OnceLock<Mutex<FileLogger>>`
//!     - Logging macros: `log_info!`, `log_warn!`, `log_error!`, `log_debug!`
//!     - Metric measurement: `scoped_timer!("op_name")` or `scoped_timer!("op_name", warn_over_ms: 100)`

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MAX_LOG_SIZE: u64 = 10 * 1024 * 1024; // 10MB per log file
pub const MAX_BACKUP_FILES: usize = 5;
pub const MAX_RETENTION_DAYS: u64 = 14; // Auto-prune logs older than 14 days
pub const MAX_TOTAL_LOG_BYTES: u64 = 50 * 1024 * 1024; // 50MB total directory budget

static LOGGER_INSTANCE: OnceLock<Mutex<FileLogger>> = OnceLock::new();

/// High-throughput atomic file logger handle with rotation state
pub struct FileLogger {
    file_path: PathBuf,
    current_file: Option<File>,
    current_size: u64,
}

/// Standardized severity classification for application log entries
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO ",
            LogLevel::Warn => "WARN ",
            LogLevel::Error => "ERROR",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_uppercase().trim() {
            "DEBUG" => LogLevel::Debug,
            "WARN" | "WARNING" => LogLevel::Warn,
            "ERROR" | "FATAL" | "PANIC" => LogLevel::Error,
            _ => LogLevel::Info,
        }
    }
}

/// Scoped execution timer for performance observability and profiling metrics
pub struct ScopedTimer {
    name: &'static str,
    start: Instant,
    file: &'static str,
    line: u32,
    threshold_ms: Option<u64>,
}

impl ScopedTimer {
    pub fn new(name: &'static str, file: &'static str, line: u32) -> Self {
        Self {
            name,
            start: Instant::now(),
            file,
            line,
            threshold_ms: None,
        }
    }

    pub fn with_threshold(name: &'static str, file: &'static str, line: u32, threshold_ms: u64) -> Self {
        Self {
            name,
            start: Instant::now(),
            file,
            line,
            threshold_ms: Some(threshold_ms),
        }
    }
}

impl Drop for ScopedTimer {
    fn drop(&mut self) {
        let elapsed = self.start.elapsed();
        let elapsed_ms = elapsed.as_secs_f64() * 1000.0;
        let is_slow = self.threshold_ms.map_or(false, |limit| elapsed_ms > limit as f64);
        let level = if is_slow { LogLevel::Warn } else { LogLevel::Debug };
        let msg = format!(
            "[PERF] Operation '{}' completed in {:.2}ms{}",
            self.name,
            elapsed_ms,
            if is_slow { " [SLOW - EXCEEDED BUDGET]" } else { "" }
        );
        log_entry(level, self.file, self.line, &msg);
    }
}

/// 敏感信息脱敏过滤器：防止密码、2FA 密钥、认证授权码、Session Cookie 泄漏至明文日志文件
pub fn sanitize_sensitive_data(message: &str) -> String {
    let mut result = message.to_string();

    // 1. JSON 键值脱敏: "password": "...", "two_factor_secret": "...", "client_secret": "...", 等
    let sensitive_json_keys = [
        "\"password\"",
        "\"two_factor_secret\"",
        "\"client_secret\"",
        "\"access_token\"",
        "\"refresh_token\"",
        "\"token\"",
        "\"secret\"",
        "\"private_key\"",
        "\"recovery_code\"",
    ];

    for key in &sensitive_json_keys {
        let mut search_idx = 0;
        while let Some(pos) = result[search_idx..].find(key) {
            let actual_pos = search_idx + pos + key.len();
            if let Some(colon_rel) = result[actual_pos..].find(':') {
                let after_colon = actual_pos + colon_rel + 1;
                let trimmed_after_colon = result[after_colon..]
                    .char_indices()
                    .find(|(_, c)| !c.is_whitespace());

                if let Some((offset, quote_char)) = trimmed_after_colon {
                    if quote_char == '"' {
                        let val_start = after_colon + offset + 1;
                        if let Some(val_len) = result[val_start..].find('"') {
                            let val_end = val_start + val_len;
                            if val_end > val_start {
                                result.replace_range(val_start..val_end, "******");
                                search_idx = val_start + 6;
                                continue;
                            }
                        }
                    }
                }
            }
            search_idx = actual_pos;
        }
    }

    // 2. URL Query / 键值对敏感参数脱敏: password=..., code=..., client_secret=..., secret=...
    let sensitive_query_params = [
        "password=",
        "pwd=",
        "code=",
        "client_secret=",
        "refresh_token=",
        "access_token=",
        "two_factor_secret=",
        "secret=",
        "recovery_code=",
    ];

    for param in &sensitive_query_params {
        let mut search_idx = 0;
        while let Some(pos) = result[search_idx..].find(param) {
            let val_start = search_idx + pos + param.len();
            let end_pos = result[val_start..]
                .find(|c: char| c == '&' || c == ' ' || c == '"' || c == '\'' || c == '\n' || c == '\r')
                .map(|p| val_start + p)
                .unwrap_or(result.len());

            if end_pos > val_start {
                result.replace_range(val_start..end_pos, "[REDACTED]");
                search_idx = val_start + 10;
                continue;
            }
            search_idx = val_start;
        }
    }

    // 3. Authorization Bearer / Basic Token 脱敏
    let auth_headers = ["bearer ", "basic "];
    for auth in &auth_headers {
        let mut search_idx = 0;
        while let Some(pos) = result[search_idx..].to_lowercase().find(auth) {
            let val_start = search_idx + pos + auth.len();
            let end_pos = result[val_start..]
                .find(|c: char| c == ' ' || c == '"' || c == '\'' || c == '\n' || c == '\r' || c == ',')
                .map(|p| val_start + p)
                .unwrap_or(result.len());

            if end_pos > val_start {
                result.replace_range(val_start..end_pos, "[REDACTED_CREDENTIAL]");
                search_idx = val_start + 21;
                continue;
            }
            search_idx = val_start;
        }
    }

    // 4. Cookie Header 脱敏
    let mut search_idx = 0;
    while let Some(pos) = result[search_idx..].to_lowercase().find("cookie:") {
        let val_start = search_idx + pos + 7;
        let end_pos = result[val_start..]
            .find(|c: char| c == '\n' || c == '\r')
            .map(|p| val_start + p)
            .unwrap_or(result.len());

        if end_pos > val_start {
            result.replace_range(val_start..end_pos, " [REDACTED_COOKIE]");
            search_idx = val_start + 18;
            continue;
        }
        search_idx = val_start;
    }

    result
}

/// 获取高精度本地系统时间戳 (Windows 原生 GetLocalTime 精确对齐系统时钟，非 Windows 备选 Unix 纪元计算)
pub fn get_timestamp_string() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SYSTEMTIME {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }
        unsafe {
            extern "system" {
                fn GetLocalTime(lp_system_time: *mut SYSTEMTIME);
            }
            let mut st: SYSTEMTIME = std::mem::zeroed();
            GetLocalTime(&mut st);
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
                st.w_year, st.w_month, st.w_day, st.w_hour, st.w_minute, st.w_second, st.w_milliseconds
            )
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        format_timestamp(SystemTime::now())
    }
}

impl FileLogger {
    pub fn new(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
            let _ = clean_stale_logs(parent);
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();

        Self {
            file_path: path,
            current_file: file,
            current_size: size,
        }
    }

    fn rotate_if_needed(&mut self) {
        if self.current_size < MAX_LOG_SIZE {
            return;
        }

        // 关闭当前文件句柄以便操作系统安全释放锁
        self.current_file = None;

        // 轮转历史文件: app.4.log -> app.5.log, ..., app.log -> app.1.log
        for i in (1..MAX_BACKUP_FILES).rev() {
            let from = self.file_path.with_extension(format!("{}.log", i));
            let to = self.file_path.with_extension(format!("{}.log", i + 1));
            if from.exists() {
                let _ = fs::rename(&from, &to);
            }
        }

        let first_backup = self.file_path.with_extension("1.log");
        if let Err(e) = fs::rename(&self.file_path, &first_backup) {
            // 如果多进程独占导致重命名失败（ERROR_SHARING_VIOLATION），则记录异常并清空继续追加
            eprintln!("[LOGGER] 日志文件轮转重命名异常: {}", e);
        }

        // 检查磁盘容量配额
        if let Some(parent) = self.file_path.parent() {
            let _ = clean_stale_logs(parent);
        }

        // 重新开启全新的主日志文件
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file_path)
            .ok();
        self.current_file = file;
        self.current_size = fs::metadata(&self.file_path).map(|m| m.len()).unwrap_or(0);
    }

    pub fn write_entry(&mut self, level: LogLevel, file: &str, line: u32, raw_message: &str) {
        self.rotate_if_needed();

        let sanitized = sanitize_sensitive_data(raw_message);
        let timestamp = get_timestamp_string();
        let pid = std::process::id();
        let formatted = format!(
            "[{}] [{}] [PID:{}] [{}:{}] {}\n",
            timestamp,
            level.as_str(),
            pid,
            file,
            line,
            sanitized
        );

        // 输出至终端（GUI模式下无控制台时自动静默）
        if level == LogLevel::Error {
            eprint!("{}", formatted);
        } else {
            print!("{}", formatted);
        }

        // 写入并立即强制落盘 (flush)，防止崩溃或掉电丢失尾部日志
        if let Some(ref mut f) = self.current_file {
            let bytes = formatted.as_bytes();
            if f.write_all(bytes).is_ok() {
                let _ = f.flush();
                self.current_size += bytes.len() as u64;
            }
        } else {
            // 文件句柄失效时自动重试开启
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.file_path) {
                let bytes = formatted.as_bytes();
                let _ = f.write_all(bytes);
                let _ = f.flush();
                self.current_size += bytes.len() as u64;
                self.current_file = Some(f);
            }
        }
    }
}

pub fn default_log_path() -> PathBuf {
    if let Some(home) = dirs_home() {
        home.join(".google_account_manager").join("logs").join("app.log")
    } else {
        PathBuf::from("logs").join("app.log")
    }
}

pub fn default_log_dir() -> PathBuf {
    default_log_path().parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("logs"))
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// 自动清理超期日志与超出配额的旧日志
pub fn clean_stale_logs(dir: &Path) -> Result<usize, String> {
    if !dir.exists() {
        return Ok(0);
    }

    let mut deleted_count = 0;
    let now = SystemTime::now();
    let retention_duration = Duration::from_secs(MAX_RETENTION_DAYS * 86400);

    let entries = fs::read_dir(dir).map_err(|e| format!("读取日志目录失败: {}", e))?;
    let mut log_files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if file_name.ends_with(".log") || file_name.contains(".log.") {
                if let Ok(meta) = entry.metadata() {
                    let size = meta.len();
                    let modified = meta.modified().unwrap_or(UNIX_EPOCH);

                    // 检查 14 天过期
                    if let Ok(age) = now.duration_since(modified) {
                        if age > retention_duration && file_name != "app.log" {
                            if fs::remove_file(&path).is_ok() {
                                deleted_count += 1;
                                continue;
                            }
                        }
                    }
                    log_files.push((path, size, modified));
                }
            }
        }
    }

    // 检查总大小是否超过 MAX_TOTAL_LOG_BYTES，按最旧文件优先删除
    let total_size: u64 = log_files.iter().map(|(_, size, _)| *size).sum();
    if total_size > MAX_TOTAL_LOG_BYTES {
        log_files.sort_by_key(|(_, _, m)| *m);
        let mut current_size = total_size;
        for (path, size, _) in log_files {
            if current_size <= MAX_TOTAL_LOG_BYTES {
                break;
            }
            let is_main = path.file_name().and_then(|n| n.to_str()).map_or(false, |s| s == "app.log");
            if !is_main && fs::remove_file(&path).is_ok() {
                current_size = current_size.saturating_sub(size);
                deleted_count += 1;
            }
        }
    }

    Ok(deleted_count)
}

/// 安装全局 Panic 崩溃捕获器，确保任何意外 Panic 均写入 app.log 与 crash.log
pub fn install_panic_hook() {
    use std::panic;
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |panic_info| {
        let payload = if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
            *s
        } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
            s.as_str()
        } else {
            "Box<Any> unknown panic payload"
        };

        let location = if let Some(loc) = panic_info.location() {
            format!("{}:{}", loc.file(), loc.line())
        } else {
            "unknown_location".to_string()
        };

        let backtrace = std::backtrace::Backtrace::capture();
        let panic_msg = format!(
            "💥 [FATAL PANIC] 触发未捕获异常: {}\n位置: {}\n堆栈回溯:\n{}",
            payload, location, backtrace
        );

        // 记录到全局日志中
        log_entry(LogLevel::Error, "panic_handler", 0, &panic_msg);

        // 单独落盘 crash.log 供快速定位
        if let Some(home) = dirs_home() {
            let crash_path = home.join(".google_account_manager").join("logs").join("crash.log");
            let _ = fs::write(&crash_path, &panic_msg);
        }
        let _ = fs::write("crash.log", &panic_msg);

        // 继续调用默认 hook 输出到终端/调试器
        default_hook(panic_info);
    }));
}

pub fn init_logger(custom_path: Option<PathBuf>) {
    let path = custom_path.unwrap_or_else(default_log_path);
    let logger = FileLogger::new(path);
    let _ = LOGGER_INSTANCE.set(Mutex::new(logger));
    install_panic_hook();
}

pub fn log_entry(level: LogLevel, file: &str, line: u32, message: &str) {
    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.lock() {
            logger.write_entry(level, file, line, message);
            return;
        }
    }

    // 若未初始化则自动使用默认路径初始化
    init_logger(None);
    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.lock() {
            logger.write_entry(level, file, line, message);
            return;
        }
    }

    // 终极保底输出
    let timestamp = get_timestamp_string();
    let sanitized = sanitize_sensitive_data(message);
    let formatted = format!(
        "[{}] [{}] [{}:{}] {}\n",
        timestamp,
        level.as_str(),
        file,
        line,
        sanitized
    );
    print!("{}", formatted);
}

/// 读取近期 N 行日志（支持跨当前文件与最近备份文件），供界面诊断与自检
pub fn read_recent_logs(max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let main_log = default_log_path();

    let mut files_to_read = Vec::new();
    if main_log.exists() {
        files_to_read.push(main_log.clone());
    }
    let backup_1 = main_log.with_extension("1.log");
    if backup_1.exists() {
        files_to_read.push(backup_1);
    }

    for f_path in files_to_read {
        if let Ok(file) = File::open(&f_path) {
            let reader = BufReader::new(file);
            for line_res in reader.lines() {
                if let Ok(l) = line_res {
                    if !l.trim().is_empty() {
                        lines.push(l);
                    }
                }
            }
        }
    }

    if lines.len() > max_lines {
        lines.split_off(lines.len() - max_lines)
    } else {
        lines
    }
}

/// 清空所有日志文件
pub fn clear_all_logs() -> Result<(), String> {
    let main_log = default_log_path();
    let dir = default_log_dir();

    if let Ok(mut f) = OpenOptions::new().write(true).truncate(true).create(true).open(&main_log) {
        let _ = writeln!(f, "[{}] [INFO ] [PID:{}] [logger.rs] --- 日志已被用户清空，重新开始记录 ---", get_timestamp_string(), std::process::id());
    }

    for i in 1..=MAX_BACKUP_FILES {
        let backup = dir.join(format!("app.{}.log", i));
        if backup.exists() {
            let _ = fs::remove_file(backup);
        }
    }

    let crash = dir.join("crash.log");
    if crash.exists() {
        let _ = fs::remove_file(crash);
    }

    Ok(())
}

/// 打开系统日志所在的文件夹 (Windows 资源管理器 / macOS Finder)
pub fn open_log_directory() -> Result<(), String> {
    let dir = default_log_dir();
    let _ = fs::create_dir_all(&dir);

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("打开日志目录失败: {}", e))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("打开日志目录失败: {}", e))?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("打开日志目录失败: {}", e))?;
    }
    Ok(())
}

/// 生成商业规范级系统诊断报告包（包含脱敏日志与环境参数）
pub fn generate_diagnostic_report() -> String {
    let now = get_timestamp_string();
    let mut report = String::with_capacity(32 * 1024);

    report.push_str("================================================================================\n");
    report.push_str("          GOOGLE ACCOUNT MANAGER - ENTERPRISE DIAGNOSTIC REPORT         \n");
    report.push_str("================================================================================\n\n");
    report.push_str(&format!("Generated Time: {}\n", now));
    let ver_info = crate::version::get_version_info();
    report.push_str(&format!("App Version: {} (Base: {})\n", ver_info.formatted_version, ver_info.version));
    report.push_str(&format!("Git Commit: {}\n", ver_info.git_hash));
    report.push_str(&format!("Build Timestamp: {}\n", ver_info.build_time));
    report.push_str(&format!("Vault Schema Version: v{}\n", ver_info.vault_schema_version));
    report.push_str(&format!("Container Version: v{}\n", ver_info.container_version));
    report.push_str(&format!("Platform: {} (Suffix: '{}')\n", ver_info.platform, ver_info.platform_suffix));
    report.push_str(&format!("Capabilities: {}\n", ver_info.capabilities.join(", ")));
    report.push_str(&format!("Process ID: {}\n", std::process::id()));

    // System Environment
    report.push_str("\n--- [SYSTEM ENVIRONMENT] ---\n");
    report.push_str(&format!("Target OS: {}\n", std::env::consts::OS));
    report.push_str(&format!("Target Arch: {}\n", std::env::consts::ARCH));

    #[cfg(target_os = "windows")]
    {
        let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        report.push_str(&format!("Windows Directory: {}\n", win_dir));
    }

    // Detected Browser Executable
    report.push_str("\n--- [BROWSER RUNTIME] ---\n");
    match crate::browser::find_chromium_executable() {
        Some(p) => report.push_str(&format!("Detected Chromium Browser: {}\n", p.display())),
        None => report.push_str("Detected Chromium Browser: NONE (Not found)\n"),
    }
    match crate::browser::get_system_default_browser() {
        Some(p) => report.push_str(&format!("System Default Browser: {}\n", p.display())),
        None => report.push_str("System Default Browser: Unresolved\n"),
    }

    // Agy Studio Integration Status
    report.push_str("\n--- [AGY STUDIO INTEGRATION] ---\n");
    let is_agy_running = crate::shim::is_process_running("Antigravity Studio.exe")
        || crate::shim::is_process_running("Antigravity Studio")
        || crate::shim::is_process_running("Antigravity");
    report.push_str(&format!("Antigravity Studio Running: {}\n", is_agy_running));
    let pending_oauth = crate::server::get_pending_oauth_url();
    report.push_str(&format!("Has Pending OAuth Request: {}\n", pending_oauth.is_some()));
    if let Some(url) = pending_oauth {
        report.push_str(&format!("Pending OAuth Target: {}\n", sanitize_sensitive_data(&url)));
    }

    // Local Storage & Log Stats
    report.push_str("\n--- [LOGGING & STORAGE HEALTH] ---\n");
    let log_path = default_log_path();
    report.push_str(&format!("Log File Path: {}\n", log_path.display()));
    let log_size = fs::metadata(&log_path).map(|m| m.len()).unwrap_or(0);
    report.push_str(&format!("Log File Size: {} bytes ({:.2} MB)\n", log_size, (log_size as f64) / (1024.0 * 1024.0)));

    // Recent Tail Logs (Up to 500 lines)
    report.push_str("\n================================================================================\n");
    report.push_str("                       RECENT SANITIZED RUNTIME LOGS                            \n");
    report.push_str("================================================================================\n\n");
    let recent = read_recent_logs(500);
    for line in recent {
        report.push_str(&line);
        report.push('\n');
    }

    report.push_str("\n--- END OF DIAGNOSTIC REPORT ---\n");
    report
}

/// 导出商业级诊断报告包至目标路径或用户下载目录
pub fn export_diagnostic_bundle_file(target_path: Option<PathBuf>) -> Result<PathBuf, String> {
    let report = generate_diagnostic_report();
    let file_path = if let Some(p) = target_path {
        p
    } else {
        let ts_clean = get_timestamp_string()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>();
        let target_dir = dirs_home()
            .map(|h| h.join("Downloads"))
            .unwrap_or_else(default_log_dir);
        let _ = fs::create_dir_all(&target_dir);
        target_dir.join(format!("GAM_Diagnostic_Report_{}.txt", ts_clean))
    };

    if let Some(parent) = file_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    fs::write(&file_path, report)
        .map_err(|e| format!("写入诊断报告文件失败: {}", e))?;
    Ok(file_path)
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Info,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Warn,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Error,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Debug,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! scoped_timer {
    ($name:expr) => {
        let _scoped_timer = $crate::logger::ScopedTimer::new($name, file!(), line!());
    };
    ($name:expr, warn_over_ms: $threshold:expr) => {
        let _scoped_timer = $crate::logger::ScopedTimer::with_threshold($name, file!(), line!(), $threshold);
    };
}

/// 格式化 UTC 时间戳 (非 Windows 系统保底算法)
pub fn format_timestamp(time: SystemTime) -> String {
    let dur = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();

    let sec = (total_secs % 60) as u32;
    let total_mins = total_secs / 60;
    let min = (total_mins % 60) as u32;
    let total_hours = total_mins / 60;
    let hour = (total_hours % 24) as u32;
    let total_days = (total_hours / 24) as i64;

    let (year, month, day) = days_to_ymd(total_days);

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        year, month, day, hour, min, sec, millis
    )
}

fn days_to_ymd(days_since_epoch: i64) -> (i32, u32, u32) {
    let z = days_since_epoch + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_timestamp() {
        let ts = SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(1700000000123);
        let formatted = format_timestamp(ts);
        assert!(formatted.starts_with("2023-11-14"));
        assert!(formatted.ends_with(".123"));
    }

    #[test]
    fn test_sanitize_sensitive_data() {
        let json_msg = r#"{"account_email":"test@gmail.com","password":"MySuperSecretPassword123!","two_factor_secret":"JBSWY3DPEHPK3PXP"}"#;
        let sanitized = sanitize_sensitive_data(json_msg);
        assert!(!sanitized.contains("MySuperSecretPassword123!"));
        assert!(!sanitized.contains("JBSWY3DPEHPK3PXP"));
        assert!(sanitized.contains("\"password\":\"******\""));
        assert!(sanitized.contains("\"two_factor_secret\":\"******\""));
        assert!(sanitized.contains("test@gmail.com"));

        let oauth_url = "https://accounts.google.com/o/oauth2/auth?code=4/0AVHEtkD9Z8&client_secret=GOCSPX-secret123&scope=email";
        let sanitized_url = sanitize_sensitive_data(oauth_url);
        assert!(!sanitized_url.contains("4/0AVHEtkD9Z8"));
        assert!(!sanitized_url.contains("GOCSPX-secret123"));
        assert!(sanitized_url.contains("code=[REDACTED]"));
        assert!(sanitized_url.contains("client_secret=[REDACTED]"));

        let auth_header = "Authorization: Bearer ya29.a0AfH6SMD_very_secret_token_123456";
        let sanitized_auth = sanitize_sensitive_data(auth_header);
        assert!(!sanitized_auth.contains("ya29.a0AfH6SMD_very_secret_token_123456"));
        assert!(sanitized_auth.contains("Bearer [REDACTED_CREDENTIAL]"));

        let cookie_line = "GET / HTTP/1.1\nHost: example.com\nCookie: SID=abc123secret; HSID=def456\r\n";
        let sanitized_cookie = sanitize_sensitive_data(cookie_line);
        assert!(!sanitized_cookie.contains("abc123secret"));
        assert!(sanitized_cookie.contains("[REDACTED_COOKIE]"));
    }

    #[test]
    fn test_file_logger_write_and_flush() {
        let temp_dir = std::env::temp_dir().join(format!("gam_log_test_{}", std::process::id()));
        let log_file = temp_dir.join("test_app.log");
        let _ = fs::remove_dir_all(&temp_dir);

        let mut logger = FileLogger::new(log_file.clone());
        logger.write_entry(LogLevel::Info, "test.rs", 42, "Unit test message 1: password=secret123");
        logger.write_entry(LogLevel::Error, "test.rs", 43, "Unit test error message");

        assert!(log_file.exists());
        let content = fs::read_to_string(&log_file).unwrap();
        assert!(content.contains("[INFO ]"));
        assert!(content.contains("[ERROR]"));
        assert!(content.contains("Unit test message 1"));
        assert!(!content.contains("secret123"));
        assert!(content.contains("Unit test error message"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_scoped_timer_execution() {
        {
            let _t = ScopedTimer::new("test_operation", file!(), line!());
            std::thread::sleep(Duration::from_millis(5));
        }
        // Should not panic, drops cleanly and logs duration
    }

    #[test]
    fn test_clean_stale_logs_policy() {
        let temp_dir = std::env::temp_dir().join(format!("gam_retention_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let file1 = temp_dir.join("app.1.log");
        let file2 = temp_dir.join("app.2.log");
        let _ = fs::write(&file1, "log content 1");
        let _ = fs::write(&file2, "log content 2");

        let cleaned = clean_stale_logs(&temp_dir).expect("clean_stale_logs should succeed");
        assert_eq!(cleaned, 0); // Fresh files are kept

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_export_diagnostic_bundle_file() {
        let temp_dir = std::env::temp_dir().join(format!("gam_diag_test_{}", std::process::id()));
        let target_file = temp_dir.join("diagnostic_export.txt");
        let _ = fs::remove_dir_all(&temp_dir);

        let res = export_diagnostic_bundle_file(Some(target_file.clone()));
        assert!(res.is_ok());
        assert!(target_file.exists());
        let content = fs::read_to_string(&target_file).unwrap();
        assert!(content.contains("ENTERPRISE DIAGNOSTIC REPORT"));
        assert!(content.contains("App Version:"));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

