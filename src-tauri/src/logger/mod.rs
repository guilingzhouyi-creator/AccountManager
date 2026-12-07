//! Module: Enterprise Logging & Agent Diagnostic Subsystem
//! File Path: src-tauri/src/logger/mod.rs
//! Architecture Role: Core Infrastructure & Agent-Ready Observability
//! Dependencies & Triggers:
//!   - Initialized at system startup via `init_logger()` from `main.rs` and `standalone.rs`.
//!   - Emits synchronized human-readable logs (`app.log`) and structured JSONL (`events.jsonl`).
//!   - Generates structured Agent diagnostics (`AgentDiagnosticReport`) & text bundles.
//!
//! Exit Semantics & Design Rationale:
//!   - Fail-soft & deadlock-free: panic hook uses `try_lock()`, UTF-8 safe redaction avoids panics.
//!   - Agent Quick Reference:
//!     - Primary artifacts: `app.log`, `events.jsonl`, `crash.log`
//!     - Diagnostics: `generate_agent_diagnostic_json()`, `generate_diagnostic_report()`

#[cfg(feature = "diagnostics")]
mod diagnostics;
mod rotation;
mod sanitizer;

#[cfg(test)]
mod tests;

#[cfg(feature = "diagnostics")]
pub use diagnostics::*;
pub use rotation::{
    clean_stale_logs, collect_log_dir_metrics, compress_uncompressed_backups,
    read_raw_lines_chronological, remove_backup_slot,
};
pub use sanitizer::sanitize_sensitive_data;

use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rotation::rotate_file_series_with_limit;

pub const MAX_LOG_SIZE: u64 = crate::constants::DEFAULT_LOG_ROTATION_SIZE_BYTES;
pub const MAX_BACKUP_FILES: usize = 5;
pub const MAX_RETENTION_DAYS: u64 = 14;
pub const CRASH_RETENTION_DAYS: u64 = 30;
pub const MAX_TOTAL_LOG_BYTES: u64 = 50 * 1024 * 1024;
pub const DEDUP_WINDOW_SECS: u64 = 60;
pub const DEDUP_FLUSH_THRESHOLD: u64 = 100;
pub const MAINTENANCE_INTERVAL_SECS: u64 = 3600;

pub(super) static LOGGER_INSTANCE: OnceLock<Mutex<FileLogger>> = OnceLock::new();
static SESSION_ID: OnceLock<String> = OnceLock::new();
static NEXT_TID: AtomicU64 = AtomicU64::new(1);
static MIN_LOG_LEVEL: AtomicU8 = AtomicU8::new(0); // 0=Debug, 1=Info, 2=Warn, 3=Error
pub(super) static SUPPRESSED_DUPLICATES_TOTAL: AtomicU64 = AtomicU64::new(0);

std::thread_local! {
    static LOCAL_TID: u64 = NEXT_TID.fetch_add(1, Ordering::Relaxed);
}

fn current_thread_id_num() -> u64 {
    LOCAL_TID.with(|id| *id)
}

/// 返回当前进程生命周期内唯一的 8 位十六进制会话标识，便于 Agent 区分并发/子进程日志
pub fn get_session_id() -> &'static str {
    SESSION_ID
        .get_or_init(|| {
            let now_nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            let pid = std::process::id() as u64;
            let mix = (now_nanos ^ pid.rotate_left(17)) as u32;
            format!("{mix:08x}")
        })
        .as_str()
}

pub(super) struct CoalesceState {
    level: LogLevel,
    file: String,
    line: u32,
    raw_message: String,
    sanitized_msg: String,
    first_ts: String,
    last_ts: String,
    started_at: Instant,
    repeat_count: u64,
}

/// High-throughput dual-sink logger handle (`app.log` + companion `events.jsonl` with gzip rotation & dedup)
pub struct FileLogger {
    pub(super) file_path: PathBuf,
    pub(super) current_file: Option<File>,
    pub(super) current_size: u64,
    pub(super) events_path: PathBuf,
    pub(super) events_file: Option<File>,
    pub(super) events_size: u64,
    pub(super) coalesce: Option<CoalesceState>,
    last_maintenance: Instant,
}

/// Standardized severity classification for application log entries
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Debug = 0,
    Info = 1,
    Warn = 2,
    Error = 3,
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

    pub fn to_level_name(&self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.to_uppercase().trim() {
            "DEBUG" => LogLevel::Debug,
            "WARN" | "WARNING" => LogLevel::Warn,
            "ERROR" | "FATAL" | "PANIC" => LogLevel::Error,
            _ => LogLevel::Info,
        }
    }
}

pub fn get_min_log_level() -> LogLevel {
    match MIN_LOG_LEVEL.load(Ordering::Relaxed) {
        0 => LogLevel::Debug,
        1 => LogLevel::Info,
        2 => LogLevel::Warn,
        3 => LogLevel::Error,
        _ => LogLevel::Debug,
    }
}

pub fn set_min_log_level(level: LogLevel) {
    MIN_LOG_LEVEL.store(level as u8, Ordering::Relaxed);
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

    pub fn with_threshold(
        name: &'static str,
        file: &'static str,
        line: u32,
        threshold_ms: u64,
    ) -> Self {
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
        let is_slow = self
            .threshold_ms
            .is_some_and(|limit| elapsed_ms > limit as f64);
        let level = if is_slow {
            LogLevel::Warn
        } else {
            LogLevel::Debug
        };
        let slow_tag = if is_slow {
            " [SLOW - EXCEEDED BUDGET]"
        } else {
            ""
        };
        let op_name = self.name;
        let msg = format!("[PERF] Operation '{op_name}' completed in {elapsed_ms:.2}ms{slow_tag}");
        log_entry(level, self.file, self.line, &msg);
    }
}

/// 获取高精度本地系统时间戳 (Windows 原生 GetLocalTime 精确对齐系统时钟，非 Windows 备选 Unix 纪元计算)
pub fn get_timestamp_string() -> String {
    #[cfg(target_os = "windows")]
    {
        #[repr(C)]
        struct SystemTimeWin {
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
                fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
            }
            let mut st: SystemTimeWin = std::mem::zeroed();
            GetLocalTime(&mut st);
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
                st.w_year,
                st.w_month,
                st.w_day,
                st.w_hour,
                st.w_minute,
                st.w_second,
                st.w_milliseconds
            )
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        format_timestamp(SystemTime::now())
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct LogEventRecord {
    pub ts: String,
    pub level: String,
    pub session: String,
    pub pid: u32,
    pub tid: u64,
    pub subsystem: String,
    pub src: String,
    pub msg: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_count: Option<u64>,
}

/// 根据主日志路径推导伴生结构化 JSONL 事件日志路径
pub fn companion_events_path(log_path: &Path) -> PathBuf {
    let file_name = log_path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if file_name == "app.log" {
        log_path
            .parent()
            .map(|p| p.join("events.jsonl"))
            .unwrap_or_else(crate::paths::get_events_log_path)
    } else {
        let stem = log_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("app");
        log_path
            .parent()
            .map(|p| p.join(format!("{stem}.events.jsonl")))
            .unwrap_or_else(|| PathBuf::from(format!("{stem}.events.jsonl")))
    }
}

fn shorten_src_path(file: &str) -> &str {
    let normalized = file.rsplit(&['/', '\\']).next().unwrap_or(file);
    if normalized.is_empty() {
        file
    } else {
        normalized
    }
}

/// 统一归类日志子系统标签（将 `[PROXIES]` 等兼容标签归一为标准域）
pub fn infer_subsystem(file: &str, message: &str) -> &'static str {
    let trimmed = message.trim_start();
    let tag_map: &[(&str, &str)] = &[
        ("[PROXIES]", "PROXY"),
        ("[PROXY]", "PROXY"),
        ("[BROWSER]", "BROWSER"),
        ("[OAUTH]", "OAUTH"),
        ("[VAULT]", "VAULT"),
        ("[CRYPTO]", "CRYPTO"),
        ("[SHIM]", "SHIM"),
        ("[MACOS-OPENED]", "SHIM"),
        ("[SERVER]", "SERVER"),
        ("[IPC]", "IPC"),
        ("[WATCHER]", "WATCHER"),
        ("[WINDOW]", "WINDOW"),
        ("[LOGGER]", "LOGGER"),
        ("[VERSION]", "VERSION"),
        ("[CLI]", "CLI"),
        ("[FE]", "FE"),
        ("[PERF]", "PERF"),
        ("[PANIC]", "PANIC"),
        ("[FATAL PANIC]", "PANIC"),
        ("[MAIN]", "MAIN"),
        ("[LIFECYCLE]", "MAIN"),
        ("[SYSTEM]", "SYSTEM"),
    ];
    for (prefix, subsystem) in tag_map {
        if trimmed.starts_with(prefix) || message.contains(prefix) {
            return subsystem;
        }
    }

    let lower = file.to_ascii_lowercase().replace('\\', "/");
    if lower == "panic_handler" {
        "PANIC"
    } else if lower.contains("proxy") {
        "PROXY"
    } else if lower.contains("browser") {
        "BROWSER"
    } else if lower.contains("oauth") {
        "OAUTH"
    } else if lower.contains("vault") {
        "VAULT"
    } else if lower.contains("crypto") {
        "CRYPTO"
    } else if lower.contains("shim") {
        "SHIM"
    } else if lower.contains("server") {
        "SERVER"
    } else if lower.contains("watcher") {
        "WATCHER"
    } else if lower.contains("commands") {
        "IPC"
    } else {
        "SYSTEM"
    }
}

fn write_bytes_to_slot(
    base_path: &Path,
    file_slot: &mut Option<File>,
    size_slot: &mut u64,
    bytes: &[u8],
) {
    if let Some(ref mut f) = file_slot {
        if f.write_all(bytes).is_ok() {
            let _ = f.flush();
            *size_slot += bytes.len() as u64;
            return;
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(base_path) {
        if f.write_all(bytes).is_ok() {
            let _ = f.flush();
            *size_slot += bytes.len() as u64;
        }
        *file_slot = Some(f);
    }
}

impl FileLogger {
    pub fn new(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
            let _ = compress_uncompressed_backups(parent);
            let _ = clean_stale_logs(parent);
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();

        let events_path = companion_events_path(&path);
        let events_size = fs::metadata(&events_path).map(|m| m.len()).unwrap_or(0);
        let events_file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&events_path)
            .ok();

        Self {
            file_path: path,
            current_file: file,
            current_size: size,
            events_path,
            events_file,
            events_size,
            coalesce: None,
            last_maintenance: Instant::now(),
        }
    }

    fn rotate_if_needed(&mut self) {
        self.rotate_if_needed_with_limit(MAX_LOG_SIZE);
    }

    pub(super) fn rotate_if_needed_with_limit(&mut self, max_size: u64) {
        rotate_file_series_with_limit(
            &self.file_path,
            &mut self.current_file,
            &mut self.current_size,
            "log",
            max_size,
        );
        rotate_file_series_with_limit(
            &self.events_path,
            &mut self.events_file,
            &mut self.events_size,
            "jsonl",
            max_size,
        );
    }

    fn write_raw_sinks(
        &mut self,
        level: LogLevel,
        timestamp: &str,
        file: &str,
        line: u32,
        sanitized: &str,
        repeat_count: Option<u64>,
    ) {
        let pid = std::process::id();
        let tid = current_thread_id_num();
        let session = get_session_id();
        let lvl = level.as_str();
        let formatted = format!("[{timestamp}] [{lvl}] [PID:{pid}] [{file}:{line}] {sanitized}\n");

        // 输出至终端（GUI模式下无控制台时自动静默）
        if level == LogLevel::Error {
            eprint!("{formatted}");
        } else {
            print!("{formatted}");
        }

        // 1. 写入人类可读主日志 (app.log) 并强制落盘
        write_bytes_to_slot(
            &self.file_path,
            &mut self.current_file,
            &mut self.current_size,
            formatted.as_bytes(),
        );

        // 2. 同步写入伴生结构化 JSONL 事件日志 (events.jsonl) 供 Agent 机器解析
        let event = LogEventRecord {
            ts: timestamp.to_string(),
            level: level.to_level_name().to_string(),
            session: session.to_string(),
            pid,
            tid,
            subsystem: infer_subsystem(file, sanitized).to_string(),
            src: format!("{}:{line}", shorten_src_path(file)),
            msg: sanitized.to_string(),
            repeat_count,
        };
        if let Ok(mut json_line) = serde_json::to_string(&event) {
            json_line.push('\n');
            write_bytes_to_slot(
                &self.events_path,
                &mut self.events_file,
                &mut self.events_size,
                json_line.as_bytes(),
            );
        }
    }

    /// 刷出累计的连续重复日志摘要，保证统计不丢失且消除刷屏冗余
    pub fn flush_coalesced(&mut self) -> bool {
        let Some(state) = self.coalesce.take() else {
            return false;
        };
        if state.repeat_count == 0 {
            return false;
        }
        self.rotate_if_needed();
        let summary = format!(
            "[LOGGER] [DEDUP x{}] ({}..{}) {}",
            state.repeat_count, state.first_ts, state.last_ts, state.sanitized_msg
        );
        self.write_raw_sinks(
            state.level,
            &state.last_ts,
            &state.file,
            state.line,
            &summary,
            Some(state.repeat_count),
        );
        true
    }

    fn maybe_run_periodic_maintenance(&mut self) {
        if self.last_maintenance.elapsed() < Duration::from_secs(MAINTENANCE_INTERVAL_SECS) {
            return;
        }
        self.last_maintenance = Instant::now();
        if let Some(parent) = self.file_path.parent() {
            let _ = compress_uncompressed_backups(parent);
            let _ = clean_stale_logs(parent);
        }
    }

    pub fn write_entry(&mut self, level: LogLevel, file: &str, line: u32, raw_message: &str) {
        self.maybe_run_periodic_maintenance();

        let is_panic = file == "panic_handler" || raw_message.contains("FATAL PANIC");
        let timestamp = get_timestamp_string();

        if !is_panic {
            if let Some(ref mut pending) = self.coalesce {
                if pending.level == level
                    && pending.file == file
                    && pending.line == line
                    && pending.raw_message == raw_message
                    && pending.started_at.elapsed() < Duration::from_secs(DEDUP_WINDOW_SECS)
                    && pending.repeat_count < DEDUP_FLUSH_THRESHOLD
                {
                    pending.repeat_count += 1;
                    pending.last_ts = timestamp;
                    SUPPRESSED_DUPLICATES_TOTAL.fetch_add(1, Ordering::Relaxed);
                    return;
                }
            }
            self.flush_coalesced();
        } else {
            self.flush_coalesced();
        }

        self.rotate_if_needed();

        let sanitized = sanitize_sensitive_data(raw_message);
        self.write_raw_sinks(level, &timestamp, file, line, &sanitized, None);

        if !is_panic {
            self.coalesce = Some(CoalesceState {
                level,
                file: file.to_string(),
                line,
                raw_message: raw_message.to_string(),
                sanitized_msg: sanitized,
                first_ts: timestamp.clone(),
                last_ts: timestamp,
                started_at: Instant::now(),
                repeat_count: 0,
            });
        }
    }
}

pub fn default_log_path() -> PathBuf {
    crate::paths::get_default_log_path()
}

pub fn default_log_dir() -> PathBuf {
    crate::paths::get_logs_dir()
}

#[cfg(feature = "diagnostics")]
pub(super) fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// 安装全局 Panic 崩溃捕获器：使用 `try_lock()` 防止在持有日志锁时发生 Panic 引发二次死锁，仅落盘应用数据目录的 `crash.log`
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
            let f = loc.file();
            let l = loc.line();
            format!("{f}:{l}")
        } else {
            "unknown_location".to_string()
        };

        let ver = crate::version::get_version_info();
        let ts = get_timestamp_string();
        let pid = std::process::id();
        let session = get_session_id();
        let backtrace = std::backtrace::Backtrace::capture();
        let panic_msg = format!(
            "[FATAL PANIC] time={ts} session={session} pid={pid} version={} git={}\n\
             payload={payload}\n\
             location={location}\n\
             backtrace:\n{backtrace}",
            ver.formatted_version, ver.git_hash
        );

        // 无锁竞争写入：仅在 try_lock 成功时写入双通道日志，避免持有锁时 Panic 导致死锁
        if let Some(lock) = LOGGER_INSTANCE.get() {
            if let Ok(mut logger) = lock.try_lock() {
                logger.write_entry(LogLevel::Error, "panic_handler", 0, &panic_msg);
            } else {
                eprintln!(
                    "[PANIC] LOGGER_INSTANCE lock busy; skipping file write to avoid deadlock:\n{panic_msg}"
                );
            }
        } else {
            eprintln!("{panic_msg}");
        }

        // 单独落盘至应用日志目录 crash.log（避免污染任意工作目录）
        let crash_path = crate::paths::get_crash_log_path();
        if let Some(parent) = crash_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&crash_path, &panic_msg);

        // 继续调用默认 hook 输出到终端/调试器
        default_hook(panic_info);
    }));
}

pub fn init_logger(custom_path: Option<PathBuf>) {
    let path = custom_path.unwrap_or_else(default_log_path);
    let logger = FileLogger::new(path);
    if LOGGER_INSTANCE.set(Mutex::new(logger)).is_ok() {
        install_panic_hook();
        let ver = crate::version::get_version_info();
        let banner = format!(
            "[SYSTEM] === Session Start session={} pid={} version={} git={} os={} arch={} ===",
            get_session_id(),
            std::process::id(),
            ver.formatted_version,
            ver.git_hash,
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        if let Some(lock) = LOGGER_INSTANCE.get() {
            if let Ok(mut logger_guard) = lock.lock() {
                logger_guard.write_entry(LogLevel::Info, file!(), line!(), &banner);
            }
        }
    }
}

pub fn log_entry(level: LogLevel, file: &str, line: u32, message: &str) {
    if level < get_min_log_level() {
        return;
    }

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

    // 标准控制台保底输出
    let timestamp = get_timestamp_string();
    let sanitized = sanitize_sensitive_data(message);
    let formatted = format!(
        "[{timestamp}] [{}] [{file}:{line}] {sanitized}\n",
        level.as_str()
    );
    print!("{formatted}");
}

/// 刷新当前全局 logger 中待合并的重复日志摘要（使用 try_lock 避免潜在死锁）
pub fn flush_logger_coalesced() -> bool {
    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.try_lock() {
            return logger.flush_coalesced();
        }
    }
    false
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

    format!("{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02}.{millis:03}")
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
        let _scoped_timer =
            $crate::logger::ScopedTimer::with_threshold($name, file!(), line!(), $threshold);
    };
}

/// Read recent N log lines across `.gz` archives, rotated backups, and active `app.log`.
pub fn read_recent_logs_from_path(main_log: &Path, max_lines: usize) -> Vec<String> {
    let mut lines = read_raw_lines_chronological(main_log, "log");
    if lines.len() > max_lines {
        lines.split_off(lines.len() - max_lines)
    } else {
        lines
    }
}

pub fn read_recent_logs(max_lines: usize) -> Vec<String> {
    flush_logger_coalesced();
    read_recent_logs_from_path(&default_log_path(), max_lines)
}

/// Read crash dump log (`crash.log`) when non-empty.
pub fn read_crash_log() -> Option<String> {
    let crash_path = crate::paths::get_crash_log_path();
    if crash_path.exists() {
        if let Ok(content) = fs::read_to_string(&crash_path) {
            if !content.trim().is_empty() {
                return Some(content);
            }
        }
    }
    None
}

/// Remove `crash.log` after inspection or clearing.
pub fn remove_crash_log_file() -> Result<(), String> {
    let crash_path = crate::paths::get_crash_log_path();
    if crash_path.exists() {
        fs::remove_file(&crash_path).map_err(|e| format!("Failed to remove crash.log: {e}"))?;
    }
    Ok(())
}

/// Clear all active/rotated logs (`app.log`, `events.jsonl`, `.gz`, `.tmp`, `crash.log`) and reopen logger handles.
pub fn clear_all_logs() -> Result<(), String> {
    let main_log = default_log_path();
    let events_log = companion_events_path(&main_log);
    let dir = default_log_dir();

    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.try_lock() {
            logger.coalesce = None;
            logger.current_file = None;
            logger.events_file = None;
        }
    }

    if let Ok(mut f) = OpenOptions::new()
        .write(true)
        .truncate(true)
        .create(true)
        .open(&main_log)
    {
        let _ = writeln!(
            f,
            "[{}] [INFO ] [PID:{}] [logger/mod.rs] [LOGGER] Logs cleared by user; restarted stream",
            get_timestamp_string(),
            std::process::id()
        );
    }

    let _ = OpenOptions::new()
        .write(true)
        .truncate(true)
        .create(true)
        .open(&events_log);

    for i in 1..=MAX_BACKUP_FILES {
        remove_backup_slot(&main_log, i, "log");
        remove_backup_slot(&events_log, i, "jsonl");
    }

    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.ends_with(".tmp")
                    || (name != "app.log"
                        && name != "events.jsonl"
                        && (name.contains(".log") || name.contains(".jsonl")))
                {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }

    let crash = crate::paths::get_crash_log_path();
    if crash.exists() {
        let _ = fs::remove_file(crash);
    }

    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.try_lock() {
            logger.current_file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&logger.file_path)
                .ok();
            logger.current_size = fs::metadata(&logger.file_path)
                .map(|m| m.len())
                .unwrap_or(0);
            logger.events_file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&logger.events_path)
                .ok();
            logger.events_size = fs::metadata(&logger.events_path)
                .map(|m| m.len())
                .unwrap_or(0);
        }
    }

    Ok(())
}

/// Read recent N structured JSONL events across `.jsonl.gz` archives and active `events.jsonl`.
pub fn read_recent_events_from_log(main_log: &Path, max_events: usize) -> Vec<LogEventRecord> {
    let events_path = companion_events_path(main_log);
    let raw_lines = read_raw_lines_chronological(&events_path, "jsonl");
    let mut records = Vec::with_capacity(raw_lines.len());

    for line in raw_lines {
        if let Ok(rec) = serde_json::from_str::<LogEventRecord>(line.trim()) {
            records.push(rec);
        }
    }

    if records.len() > max_events {
        records.split_off(records.len() - max_events)
    } else {
        records
    }
}

pub fn read_recent_events(max_events: usize) -> Vec<LogEventRecord> {
    flush_logger_coalesced();
    read_recent_events_from_log(&default_log_path(), max_events)
}

#[derive(Debug, Clone, Serialize)]
pub struct LogStatsSnapshot {
    pub path: String,
    pub size_bytes: u64,
    pub size_mb: String,
    pub exists: bool,
    pub events_path: String,
    pub events_size_bytes: u64,
    pub total_dir_bytes: u64,
    pub total_dir_mb: String,
    pub archive_count: usize,
    pub compressed_count: usize,
    pub suppressed_duplicates: u64,
    pub max_log_size_bytes: u64,
    pub max_total_bytes: u64,
    pub retention_days: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogMaintenanceReport {
    pub flushed_coalesced: bool,
    pub compressed_files: usize,
    pub saved_bytes: u64,
    pub deleted_stale_files: usize,
    pub total_dir_bytes: u64,
    pub archive_count: usize,
    pub compressed_count: usize,
}

pub fn get_log_stats_snapshot() -> LogStatsSnapshot {
    let _ = flush_logger_coalesced();
    let path = default_log_path();
    let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let events_path = companion_events_path(&path);
    let events_size_bytes = fs::metadata(&events_path).map(|m| m.len()).unwrap_or(0);
    let dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(default_log_dir);
    let (total_dir_bytes, archive_count, compressed_count) = collect_log_dir_metrics(&dir);

    LogStatsSnapshot {
        path: path.to_string_lossy().to_string(),
        size_bytes,
        size_mb: format!("{:.2} MB", (size_bytes as f64) / (1024.0 * 1024.0)),
        exists: path.exists(),
        events_path: events_path.to_string_lossy().to_string(),
        events_size_bytes,
        total_dir_bytes,
        total_dir_mb: format!("{:.2} MB", (total_dir_bytes as f64) / (1024.0 * 1024.0)),
        archive_count,
        compressed_count,
        suppressed_duplicates: SUPPRESSED_DUPLICATES_TOTAL.load(Ordering::Relaxed),
        max_log_size_bytes: MAX_LOG_SIZE,
        max_total_bytes: MAX_TOTAL_LOG_BYTES,
        retention_days: MAX_RETENTION_DAYS,
    }
}

/// Flush coalesced logs, compress rotated backups, and evict expired/over-quota archives.
pub fn run_log_maintenance_in_dir(dir: &Path) -> Result<LogMaintenanceReport, String> {
    let flushed_coalesced = flush_logger_coalesced();
    let (compressed_files, saved_bytes) = compress_uncompressed_backups(dir)?;
    let deleted_stale_files = clean_stale_logs(dir)?;
    let (total_dir_bytes, archive_count, compressed_count) = collect_log_dir_metrics(dir);

    Ok(LogMaintenanceReport {
        flushed_coalesced,
        compressed_files,
        saved_bytes,
        deleted_stale_files,
        total_dir_bytes,
        archive_count,
        compressed_count,
    })
}

pub fn run_log_maintenance() -> Result<LogMaintenanceReport, String> {
    run_log_maintenance_in_dir(&default_log_dir())
}

/// Open the active log directory in the host file manager.
pub fn open_log_directory() -> Result<(), String> {
    let dir = default_log_dir();
    let _ = fs::create_dir_all(&dir);

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Failed to open log directory: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Failed to open log directory: {e}"))?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&dir)
            .spawn()
            .map_err(|e| format!("Failed to open log directory: {e}"))?;
    }
    Ok(())
}
