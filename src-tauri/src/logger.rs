//! Module: Enterprise Logging & Agent Diagnostic Subsystem
//! File Path: src-tauri/src/logger.rs
//! Architecture Role: Core Infrastructure & Agent-Ready Observability
//! Dependencies & Triggers:
//!   - Initialized at system startup via `init_logger()` from `main.rs` and `standalone.rs`.
//!   - Emits synchronized human-readable logs (`app.log`) and structured JSONL (`events.jsonl`).
//!   - Generates structured Agent diagnostics (`AgentDiagnosticReport`) & text bundles.
//! Exit Semantics & Design Rationale:
//!   - Fail-soft & deadlock-free: panic hook uses `try_lock()`, UTF-8 safe redaction avoids panics.
//!   - Agent Quick Reference:
//!     - Primary artifacts: `app.log`, `events.jsonl`, `crash.log`
//!     - Diagnostics: `generate_agent_diagnostic_json()`, `generate_diagnostic_report()`

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::Serialize;

pub const MAX_LOG_SIZE: u64 = 10 * 1024 * 1024; // 10MB per active log/events file before gzip rotation
pub const MAX_BACKUP_FILES: usize = 5;
pub const MAX_RETENTION_DAYS: u64 = 14;
pub const CRASH_RETENTION_DAYS: u64 = 30;
pub const MAX_TOTAL_LOG_BYTES: u64 = 50 * 1024 * 1024;
pub const DEDUP_WINDOW_SECS: u64 = 60;
pub const DEDUP_FLUSH_THRESHOLD: u64 = 100;
pub const MAINTENANCE_INTERVAL_SECS: u64 = 3600;

static LOGGER_INSTANCE: OnceLock<Mutex<FileLogger>> = OnceLock::new();
static SESSION_ID: OnceLock<String> = OnceLock::new();
static NEXT_TID: AtomicU64 = AtomicU64::new(1);
static MIN_LOG_LEVEL: AtomicU8 = AtomicU8::new(0); // 0=Debug, 1=Info, 2=Warn, 3=Error
static SUPPRESSED_DUPLICATES_TOTAL: AtomicU64 = AtomicU64::new(0);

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

struct CoalesceState {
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
    file_path: PathBuf,
    current_file: Option<File>,
    current_size: u64,
    events_path: PathBuf,
    events_file: Option<File>,
    events_size: u64,
    coalesce: Option<CoalesceState>,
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

    pub fn from_str(s: &str) -> Self {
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
        let slow_tag = if is_slow { " [SLOW - EXCEEDED BUDGET]" } else { "" };
        let op_name = self.name;
        let msg = format!("[PERF] Operation '{op_name}' completed in {elapsed_ms:.2}ms{slow_tag}");
        log_entry(level, self.file, self.line, &msg);
    }
}

fn find_ascii_ci(haystack: &str, needle_lower_ascii: &[u8], start: usize) -> Option<usize> {
    let bytes = haystack.as_bytes();
    if needle_lower_ascii.is_empty() || bytes.len().saturating_sub(start) < needle_lower_ascii.len() {
        return None;
    }
    let last = bytes.len() - needle_lower_ascii.len();
    for i in start..=last {
        if !haystack.is_char_boundary(i) {
            continue;
        }
        let mut matched = true;
        for (j, &nb) in needle_lower_ascii.iter().enumerate() {
            if bytes[i + j].to_ascii_lowercase() != nb {
                matched = false;
                break;
            }
        }
        if matched {
            return Some(i);
        }
    }
    None
}

fn find_char_after(s: &str, start: usize, pred: impl Fn(char) -> bool) -> usize {
    for (rel, ch) in s[start..].char_indices() {
        if pred(ch) {
            return start + rel;
        }
    }
    s.len()
}

/// 敏感信息脱敏过滤器（严格 UTF-8 字节边界安全，防止中文/Emoji 触发切片 Panic，保留非敏感状态码）
pub fn sanitize_sensitive_data(message: &str) -> String {
    let mut result = message.to_string();

    // 1. JSON 键值脱敏 (ASCII 大小写不敏感)
    let sensitive_json_keys = [
        "\"password\"",
        "\"two_factor_secret\"",
        "\"initial_two_factor_secret\"",
        "\"client_secret\"",
        "\"access_token\"",
        "\"refresh_token\"",
        "\"token\"",
        "\"secret\"",
        "\"private_key\"",
        "\"master_key\"",
        "\"salt\"",
        "\"salt_hex\"",
        "\"encrypted_data\"",
        "\"recovery_code\"",
        "\"recovery_email\"",
        "\"totp\"",
        "\"api_key\"",
        "\"apikey\"",
    ];

    for key in &sensitive_json_keys {
        let mut search_idx = 0;
        while let Some(pos) = find_ascii_ci(&result, key.as_bytes(), search_idx) {
            let actual_pos = pos + key.len();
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

    // 2. URL Query / 键值对敏感参数脱敏 (强制键边界匹配，避免误伤 exit_code / profile_code / status_code)
    let sensitive_query_params = [
        "password=",
        "pwd=",
        "code=",
        "client_secret=",
        "refresh_token=",
        "access_token=",
        "id_token=",
        "token=",
        "two_factor_secret=",
        "initial_secret=",
        "secret=",
        "recovery_code=",
        "totp=",
        "twofa=",
        "key=",
        "api_key=",
        "apikey=",
        "auth=",
    ];

    for param in &sensitive_query_params {
        let mut search_idx = 0;
        while let Some(pos) = find_ascii_ci(&result, param.as_bytes(), search_idx) {
            let boundary_ok = if pos == 0 {
                true
            } else {
                let prev = result.as_bytes()[pos - 1];
                matches!(prev, b'?' | b'&' | b';' | b' ' | b'\t' | b'\n' | b'\r' | b',' | b'(' | b'[')
            };
            let val_start = pos + param.len();
            if !boundary_ok {
                search_idx = val_start;
                continue;
            }
            let end_pos = find_char_after(&result, val_start, |c| {
                matches!(c, '&' | ' ' | '"' | '\'' | '\n' | '\r' | ',' | ')' | ']')
            });

            if end_pos > val_start {
                result.replace_range(val_start..end_pos, "[REDACTED]");
                search_idx = val_start + 10;
                continue;
            }
            search_idx = val_start;
        }
    }

    // 3. Authorization Bearer / Basic Token 脱敏
    let auth_headers = [b"bearer ".as_slice(), b"basic ".as_slice()];
    for auth in &auth_headers {
        let mut search_idx = 0;
        while let Some(pos) = find_ascii_ci(&result, auth, search_idx) {
            let val_start = pos + auth.len();
            let end_pos = find_char_after(&result, val_start, |c| {
                matches!(c, ' ' | '"' | '\'' | '\n' | '\r' | ',')
            });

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
    while let Some(pos) = find_ascii_ci(&result, b"cookie:", search_idx) {
        let val_start = pos + 7;
        let end_pos = find_char_after(&result, val_start, |c| matches!(c, '\n' | '\r'));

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
        let stem = log_path.file_stem().and_then(|s| s.to_str()).unwrap_or("app");
        log_path
            .parent()
            .map(|p| p.join(format!("{stem}.events.jsonl")))
            .unwrap_or_else(|| PathBuf::from(format!("{stem}.events.jsonl")))
    }
}

fn shorten_src_path(file: &str) -> &str {
    let normalized = file.rsplit(&['/', '\\']).next().unwrap_or(file);
    if normalized.is_empty() { file } else { normalized }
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
        ("[SERVER]", "SERVER"),
        ("[IPC]", "IPC"),
        ("[WATCHER]", "WATCHER"),
        ("[FE]", "FE"),
        ("[PERF]", "PERF"),
        ("[PANIC]", "PANIC"),
        ("💥 [FATAL PANIC]", "PANIC"),
        ("[MAIN]", "MAIN"),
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

/// 将单个历史日志文件流式压缩为 `.gz`（原子写入临时文件再重命名，随后移除源文件），返回 `(原始字节, 压缩后字节)`
fn compress_file_to_gz(src: &Path, gz_dst: &Path) -> std::io::Result<(u64, u64)> {
    let raw_size = fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    let tmp_dst = gz_dst.with_extension("gz.tmp");

    {
        let input = File::open(src)?;
        let mut reader = BufReader::new(input);
        let output = File::create(&tmp_dst)?;
        let mut encoder = GzEncoder::new(output, Compression::default());
        std::io::copy(&mut reader, &mut encoder)?;
        let out_file = encoder.finish()?;
        out_file.sync_all()?;
    }

    if gz_dst.exists() {
        let _ = fs::remove_file(gz_dst);
    }
    fs::rename(&tmp_dst, gz_dst)?;
    let gz_size = fs::metadata(gz_dst).map(|m| m.len()).unwrap_or(0);
    let _ = fs::remove_file(src);
    Ok((raw_size, gz_size))
}

fn shift_backup_slot(base_path: &Path, from_idx: usize, to_idx: usize, ext: &str) {
    for suffix in [format!("{ext}.gz"), ext.to_string()] {
        let from = base_path.with_extension(format!("{from_idx}.{suffix}"));
        let to = base_path.with_extension(format!("{to_idx}.{suffix}"));
        if from.exists() {
            let _ = fs::rename(&from, &to);
        }
    }
}

fn remove_backup_slot(base_path: &Path, idx: usize, ext: &str) {
    for suffix in [format!("{ext}.gz"), ext.to_string()] {
        let target = base_path.with_extension(format!("{idx}.{suffix}"));
        if target.exists() {
            let _ = fs::remove_file(target);
        }
    }
}

fn rotate_file_series_with_limit(
    base_path: &Path,
    file_slot: &mut Option<File>,
    size_slot: &mut u64,
    ext: &str,
    max_size: u64,
) {
    if *size_slot < max_size {
        return;
    }

    // 先释放当前文件句柄，避免 Windows 文件锁阻止重命名或压缩
    *file_slot = None;

    // 清理溢出最老备份槽位，并依次顺延 app.4.log.gz -> app.5.log.gz ...
    remove_backup_slot(base_path, MAX_BACKUP_FILES, ext);
    for i in (1..MAX_BACKUP_FILES).rev() {
        shift_backup_slot(base_path, i, i + 1, ext);
    }

    // 优先流式压缩主文件为 app.1.log.gz / events.1.jsonl.gz；若异常则回退直接重命名，确保日志绝不丢失
    let first_gz = base_path.with_extension(format!("1.{ext}.gz"));
    if base_path.exists() {
        if let Err(e) = compress_file_to_gz(base_path, &first_gz) {
            eprintln!("[LOGGER] 轮转压缩失败 ({}): {e}，回退为普通轮转", base_path.display());
            let first_raw = base_path.with_extension(format!("1.{ext}"));
            if let Err(re) = fs::rename(base_path, &first_raw) {
                eprintln!("[LOGGER] 日志文件轮转重命名异常 ({}): {re}", base_path.display());
            }
        }
    }

    if let Some(parent) = base_path.parent() {
        let _ = compress_uncompressed_backups(parent);
        let _ = clean_stale_logs(parent);
    }

    *file_slot = OpenOptions::new()
        .create(true)
        .append(true)
        .open(base_path)
        .ok();
    *size_slot = fs::metadata(base_path).map(|m| m.len()).unwrap_or(0);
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

    fn rotate_if_needed_with_limit(&mut self, max_size: u64) {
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
        let formatted = format!(
            "[{timestamp}] [{lvl}] [PID:{pid}] [{file}:{line}] {sanitized}\n"
        );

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

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn is_active_primary_log(file_name: &str) -> bool {
    file_name == "app.log" || file_name == "events.jsonl"
}

fn is_managed_log_artifact(file_name: &str) -> bool {
    file_name.ends_with(".log")
        || file_name.contains(".log.")
        || file_name.ends_with(".jsonl")
        || file_name.contains(".jsonl.")
}

/// 将遗留的未压缩历史轮转文件（如 `app.1.log`、`events.1.jsonl`）补压为 `.gz`，跳过当前活跃主文件
pub fn compress_uncompressed_backups(dir: &Path) -> Result<(usize, u64), String> {
    if !dir.exists() {
        return Ok((0, 0));
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("读取日志目录失败: {e}"))?;
    let mut compressed_files = 0usize;
    let mut saved_bytes = 0u64;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if is_active_primary_log(file_name) || file_name == "crash.log" || file_name.ends_with(".gz") || file_name.ends_with(".tmp") {
            continue;
        }
        let is_rotated_plain = (file_name.ends_with(".log") && file_name.contains('.'))
            || (file_name.ends_with(".jsonl") && file_name.contains('.'));
        if !is_rotated_plain {
            continue;
        }

        let gz_path = PathBuf::from(format!("{}.gz", path.display()));
        if gz_path.exists() {
            continue;
        }
        if let Ok((raw_bytes, gz_bytes)) = compress_file_to_gz(&path, &gz_path) {
            compressed_files += 1;
            saved_bytes += raw_bytes.saturating_sub(gz_bytes);
        }
    }

    Ok((compressed_files, saved_bytes))
}

/// 自动清理超期日志（14 天）、遗留临时文件与超出配额（50MB）的旧归档
pub fn clean_stale_logs(dir: &Path) -> Result<usize, String> {
    if !dir.exists() {
        return Ok(0);
    }

    let mut deleted_count = 0;
    let now = SystemTime::now();
    let retention_duration = Duration::from_secs(MAX_RETENTION_DAYS * 86400);
    let crash_retention_duration = Duration::from_secs(CRASH_RETENTION_DAYS * 86400);
    let stale_tmp_duration = Duration::from_secs(300);

    let entries = fs::read_dir(dir).map_err(|e| format!("读取日志目录失败: {e}"))?;
    let mut log_files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size = meta.len();
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);

        if file_name.ends_with(".tmp") {
            if let Ok(age) = now.duration_since(modified) {
                if age > stale_tmp_duration && fs::remove_file(&path).is_ok() {
                    deleted_count += 1;
                }
            }
            continue;
        }

        if is_managed_log_artifact(file_name) {
            let is_active_main = is_active_primary_log(file_name);
            let max_age = if file_name == "crash.log" {
                crash_retention_duration
            } else {
                retention_duration
            };

            if let Ok(age) = now.duration_since(modified) {
                if age > max_age && !is_active_main {
                    if fs::remove_file(&path).is_ok() {
                        deleted_count += 1;
                        continue;
                    }
                }
            }
            log_files.push((path, size, modified));
        }
    }

    // 检查总大小是否超过 MAX_TOTAL_LOG_BYTES，按最旧归档优先淘汰（始终保护活跃主日志）
    let total_size: u64 = log_files.iter().map(|(_, size, _)| *size).sum();
    if total_size > MAX_TOTAL_LOG_BYTES {
        log_files.sort_by_key(|(_, _, m)| *m);
        let mut current_size = total_size;
        for (path, size, _) in log_files {
            if current_size <= MAX_TOTAL_LOG_BYTES {
                break;
            }
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !is_active_primary_log(file_name) && fs::remove_file(&path).is_ok() {
                current_size = current_size.saturating_sub(size);
                deleted_count += 1;
            }
        }
    }

    Ok(deleted_count)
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
            "💥 [FATAL PANIC] time={ts} session={session} pid={pid} version={} git={}\n\
             触发未捕获异常: {payload}\n\
             位置: {location}\n\
             堆栈回溯:\n{backtrace}",
            ver.formatted_version, ver.git_hash
        );

        // 无锁竞争写入：仅在 try_lock 成功时写入双通道日志，避免持有锁时 Panic 导致死锁
        if let Some(lock) = LOGGER_INSTANCE.get() {
            if let Ok(mut logger) = lock.try_lock() {
                logger.write_entry(LogLevel::Error, "panic_handler", 0, &panic_msg);
            } else {
                eprintln!("[PANIC] LOGGER_INSTANCE 锁已被占用，跳过日志文件写入以防死锁:\n{panic_msg}");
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

fn read_lines_from_archive_or_plain(path: &Path, is_gzip: bool, out: &mut Vec<String>) {
    let Ok(file) = File::open(path) else {
        return;
    };
    if is_gzip {
        let decoder = GzDecoder::new(file);
        let reader = BufReader::new(decoder);
        for line in reader.lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                out.push(line);
            }
        }
    } else {
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                out.push(line);
            }
        }
    }
}

/// 按时间升序读取主日志及其轮转历史（透明解压 `.gz` 归档与未压缩备份）
fn read_raw_lines_chronological(base_path: &Path, ext: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for i in (1..=MAX_BACKUP_FILES).rev() {
        let gz_backup = base_path.with_extension(format!("{i}.{ext}.gz"));
        if gz_backup.exists() {
            read_lines_from_archive_or_plain(&gz_backup, true, &mut lines);
            continue;
        }
        let plain_backup = base_path.with_extension(format!("{i}.{ext}"));
        if plain_backup.exists() {
            read_lines_from_archive_or_plain(&plain_backup, false, &mut lines);
        }
    }
    if base_path.exists() {
        read_lines_from_archive_or_plain(base_path, false, &mut lines);
    }
    lines
}

/// 读取近期 N 行日志（支持跨 `.gz` 压缩归档、普通备份与当前主日志），供界面诊断与自检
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

/// 读取最近的系统崩溃日志（仅检查应用日志目录中的 crash.log）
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

/// 清理历史崩溃记录 (crash.log)
pub fn remove_crash_log_file() -> Result<(), String> {
    let crash_path = crate::paths::get_crash_log_path();
    if crash_path.exists() {
        fs::remove_file(&crash_path).map_err(|e| format!("清理 crash.log 失败: {e}"))?;
    }
    Ok(())
}

/// 清空所有日志文件（含 app.log、events.jsonl、.gz 压缩归档、普通轮转备份、.tmp 与 crash.log，同时同步重置打开的句柄）
pub fn clear_all_logs() -> Result<(), String> {
    let main_log = default_log_path();
    let events_log = companion_events_path(&main_log);
    let dir = default_log_dir();

    // 若全局 FileLogger 已初始化，先通过 try_lock 释放句柄与重置去重状态，防止 Windows 文件句柄占用截断失败
    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.try_lock() {
            logger.coalesce = None;
            logger.current_file = None;
            logger.events_file = None;
        }
    }

    if let Ok(mut f) = OpenOptions::new().write(true).truncate(true).create(true).open(&main_log) {
        let _ = writeln!(f, "[{}] [INFO ] [PID:{}] [logger.rs] --- 日志已被用户清空，重新开始记录 ---", get_timestamp_string(), std::process::id());
    }

    let _ = OpenOptions::new().write(true).truncate(true).create(true).open(&events_log);

    for i in 1..=MAX_BACKUP_FILES {
        remove_backup_slot(&main_log, i, "log");
        remove_backup_slot(&events_log, i, "jsonl");
    }

    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.ends_with(".tmp") || (name != "app.log" && name != "events.jsonl" && (name.contains(".log") || name.contains(".jsonl"))) {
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
            logger.current_file = OpenOptions::new().create(true).append(true).open(&logger.file_path).ok();
            logger.current_size = fs::metadata(&logger.file_path).map(|m| m.len()).unwrap_or(0);
            logger.events_file = OpenOptions::new().create(true).append(true).open(&logger.events_path).ok();
            logger.events_size = fs::metadata(&logger.events_path).map(|m| m.len()).unwrap_or(0);
        }
    }

    Ok(())
}

/// 读取最近 N 条结构化 JSONL 事件（透明解压 `.jsonl.gz` 与普通轮转归档，按时间升序）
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

fn collect_log_dir_metrics(dir: &Path) -> (u64, usize, usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0, 0);
    };
    let mut total_bytes = 0u64;
    let mut archive_count = 0usize;
    let mut compressed_count = 0usize;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !is_managed_log_artifact(name) {
            continue;
        }
        total_bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
        if !is_active_primary_log(name) && name != "crash.log" {
            archive_count += 1;
            if name.ends_with(".gz") {
                compressed_count += 1;
            }
        }
    }

    (total_bytes, archive_count, compressed_count)
}

pub fn get_log_stats_snapshot() -> LogStatsSnapshot {
    let _ = flush_logger_coalesced();
    let path = default_log_path();
    let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let events_path = companion_events_path(&path);
    let events_size_bytes = fs::metadata(&events_path).map(|m| m.len()).unwrap_or(0);
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(default_log_dir);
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

/// 立即执行日志维护：刷出冗余折叠摘要 -> 补压未压缩备份 -> 清理过期与超配额归档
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

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticAnomaly {
    pub severity: String,
    pub code: String,
    pub subsystem: String,
    pub message: String,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticVersion {
    pub version: String,
    pub formatted_version: String,
    pub git_hash: String,
    pub build_time: String,
    pub platform: String,
    pub vault_schema_version: u32,
    pub container_version: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticSystem {
    pub os: String,
    pub arch: String,
    pub pid: u32,
    pub session_id: String,
    pub app_home_dir: String,
    pub min_log_level: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticBrowser {
    pub detected_chromium_path: Option<String>,
    pub system_default_browser: Option<String>,
    pub active_sessions_count: usize,
    pub active_sessions: Vec<crate::browser::ActiveBrowserSession>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticProxy {
    pub client_name: String,
    pub controller_online: bool,
    pub system_proxy_enabled: bool,
    pub system_proxy_server: String,
    pub system_proxy_pac_url: Option<String>,
    pub ports: Vec<crate::proxy::ProxyPortInfo>,
    pub active_node: String,
    pub nodes_count: usize,
    pub detected_clients: Vec<crate::proxy::DetectedClientInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticShim {
    pub agy_studio_running: bool,
    pub hijack_active_file_exists: bool,
    pub hijack_active_state: Option<serde_json::Value>,
    pub has_pending_oauth: bool,
    pub pending_oauth_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticStorage {
    pub default_vault_path: String,
    pub default_vault_exists: bool,
    pub discovered_vault_count: usize,
    pub log_file_path: String,
    pub log_size_bytes: u64,
    pub events_file_path: String,
    pub events_size_bytes: u64,
    pub crash_log_path: String,
    pub has_crash_log: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentDiagnosticReport {
    pub schema: String,
    pub generated_at: String,
    pub session_id: String,
    pub version: AgentDiagnosticVersion,
    pub system: AgentDiagnosticSystem,
    pub browser: AgentDiagnosticBrowser,
    pub proxy: AgentDiagnosticProxy,
    pub shim: AgentDiagnosticShim,
    pub storage: AgentDiagnosticStorage,
    pub anomalies: Vec<DiagnosticAnomaly>,
    pub recent_errors: Vec<String>,
    pub recent_warnings: Vec<String>,
    pub recent_events: Vec<LogEventRecord>,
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

/// 生成高度结构化的 Agent 诊断 JSON 快照（`gam-agent-diagnostics/v1`）
pub fn generate_agent_diagnostic_json() -> AgentDiagnosticReport {
    let now = get_timestamp_string();
    let session_id = get_session_id().to_string();
    let ver_info = crate::version::get_version_info();

    let detected_chromium = crate::browser::find_chromium_executable()
        .map(|p| p.to_string_lossy().to_string());
    let default_browser = crate::browser::get_system_default_browser()
        .map(|p| p.to_string_lossy().to_string());
    let active_sessions = crate::browser::prune_and_get_active_sessions();

    let proxy_env = crate::proxy::probe_proxy_environment(None);
    let nodes_count = proxy_env.nodes.len();

    let agy_studio_running = crate::shim::is_agy_studio_running();
    let hijack_path = crate::paths::get_browser_hijack_state_path();
    let hijack_active_file_exists = hijack_path.exists();
    let hijack_active_state = if hijack_active_file_exists {
        fs::read_to_string(&hijack_path)
            .ok()
            .map(|raw| sanitize_sensitive_data(&raw))
            .and_then(|clean| serde_json::from_str::<serde_json::Value>(&clean).ok())
    } else {
        None
    };

    let pending_oauth_raw = crate::server::get_pending_oauth_url();
    let has_pending_oauth = pending_oauth_raw.is_some();
    let pending_oauth_url = pending_oauth_raw.map(|u| sanitize_sensitive_data(&u));

    let default_vault_path = crate::paths::get_default_vault_path_buf();
    let discovered_vault_count = crate::dialog::discover_vault_files().len();
    let log_path = default_log_path();
    let log_size_bytes = fs::metadata(&log_path).map(|m| m.len()).unwrap_or(0);
    let events_path = companion_events_path(&log_path);
    let events_size_bytes = fs::metadata(&events_path).map(|m| m.len()).unwrap_or(0);
    let crash_path = crate::paths::get_crash_log_path();
    let has_crash_log = crash_path.exists()
        && fs::metadata(&crash_path).map(|m| m.len() > 0).unwrap_or(false);

    let recent_lines = read_recent_logs(300);
    let mut recent_errors: Vec<String> = recent_lines
        .iter()
        .filter(|l| l.contains("[ERROR]") || l.contains("FATAL PANIC"))
        .cloned()
        .collect();
    if recent_errors.len() > 30 {
        recent_errors = recent_errors.split_off(recent_errors.len() - 30);
    }

    let mut recent_warnings: Vec<String> = recent_lines
        .iter()
        .filter(|l| l.contains("[WARN") && !l.contains("[ERROR]"))
        .cloned()
        .collect();
    if recent_warnings.len() > 30 {
        recent_warnings = recent_warnings.split_off(recent_warnings.len() - 30);
    }

    let recent_events = read_recent_events(120);

    let mut anomalies = Vec::new();
    if has_crash_log {
        anomalies.push(DiagnosticAnomaly {
            severity: "critical".to_string(),
            code: "CRASH_LOG_PRESENT".to_string(),
            subsystem: "PANIC".to_string(),
            message: "检测到非空的 crash.log 崩溃现场记录".to_string(),
            hint: "检查 crash_log_path 内容或调用 get_crash_log 获取 panic 堆栈。".to_string(),
        });
    }
    if detected_chromium.is_none() {
        anomalies.push(DiagnosticAnomaly {
            severity: "critical".to_string(),
            code: "CHROMIUM_NOT_FOUND".to_string(),
            subsystem: "BROWSER".to_string(),
            message: "未能探测到 Chrome/Edge/Brave 等 Chromium 内核浏览器可执行文件".to_string(),
            hint: "确认系统安装有 Chrome 或 Edge，或检查注册表 App Paths。".to_string(),
        });
    }
    if proxy_env.system_proxy.enabled && !proxy_env.controller_online && proxy_env.ports.is_empty() {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "SYSTEM_PROXY_NO_CONTROLLER".to_string(),
            subsystem: "PROXY".to_string(),
            message: "系统代理已启用，但未探测到可用本地代理端口或控制器".to_string(),
            hint: "检查代理客户端是否真正启动并监听预期本地端口。".to_string(),
        });
    }
    if !proxy_env.controller_online && proxy_env.detected_clients.iter().any(|c| c.is_running) {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "PROXY_CONTROLLER_UNREACHABLE".to_string(),
            subsystem: "PROXY".to_string(),
            message: "检测到代理客户端进程正在运行，但 External Controller REST/NamedPipe 不可达".to_string(),
            hint: "检查代理客户端 External Controller 配置、端口或 secret 是否启用。".to_string(),
        });
    }
    if proxy_env.controller_online
        && proxy_env.active_node.eq_ignore_ascii_case("DIRECT")
        && nodes_count > 0
    {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "PROXY_ACTIVE_NODE_DIRECT".to_string(),
            subsystem: "PROXY".to_string(),
            message: "当前代理出站主节点处于 DIRECT 直连状态".to_string(),
            hint: "确认代理分组是否误切到 DIRECT（如需要跨境访问 Google/OAuth，应切换至代理节点）。".to_string(),
        });
    }
    if proxy_env.controller_online && nodes_count == 0 {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "PROXY_NO_SELECTABLE_NODES".to_string(),
            subsystem: "PROXY".to_string(),
            message: "代理控制器在线但可用节点列表为空".to_string(),
            hint: "检查当前代理订阅与 Rule/Global 模式或 Selector 组映射。".to_string(),
        });
    }
    if !recent_errors.is_empty() {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "RECENT_RUNTIME_ERRORS".to_string(),
            subsystem: "SYSTEM".to_string(),
            message: format!("最近日志中存在 {} 条 [ERROR] 记录", recent_errors.len()),
            hint: "优先查看 recent_errors 与 events.jsonl 中对应时间段的上下文。".to_string(),
        });
    }

    AgentDiagnosticReport {
        schema: "gam-agent-diagnostics/v1".to_string(),
        generated_at: now,
        session_id: session_id.clone(),
        version: AgentDiagnosticVersion {
            version: ver_info.version,
            formatted_version: ver_info.formatted_version,
            git_hash: ver_info.git_hash,
            build_time: ver_info.build_time,
            platform: ver_info.platform,
            vault_schema_version: ver_info.vault_schema_version,
            container_version: ver_info.container_version,
        },
        system: AgentDiagnosticSystem {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            pid: std::process::id(),
            session_id,
            app_home_dir: crate::paths::get_app_home_dir().to_string_lossy().to_string(),
            min_log_level: get_min_log_level().to_level_name().to_string(),
        },
        browser: AgentDiagnosticBrowser {
            detected_chromium_path: detected_chromium,
            system_default_browser: default_browser,
            active_sessions_count: active_sessions.len(),
            active_sessions,
        },
        proxy: AgentDiagnosticProxy {
            client_name: proxy_env.client_name,
            controller_online: proxy_env.controller_online,
            system_proxy_enabled: proxy_env.system_proxy.enabled,
            system_proxy_server: proxy_env.system_proxy.server,
            system_proxy_pac_url: proxy_env.system_proxy.pac_url,
            ports: proxy_env.ports,
            active_node: proxy_env.active_node,
            nodes_count,
            detected_clients: proxy_env.detected_clients,
        },
        shim: AgentDiagnosticShim {
            agy_studio_running,
            hijack_active_file_exists,
            hijack_active_state,
            has_pending_oauth,
            pending_oauth_url,
        },
        storage: AgentDiagnosticStorage {
            default_vault_path: default_vault_path.to_string_lossy().to_string(),
            default_vault_exists: default_vault_path.exists(),
            discovered_vault_count,
            log_file_path: log_path.to_string_lossy().to_string(),
            log_size_bytes,
            events_file_path: events_path.to_string_lossy().to_string(),
            events_size_bytes,
            crash_log_path: crash_path.to_string_lossy().to_string(),
            has_crash_log,
        },
        anomalies,
        recent_errors,
        recent_warnings,
        recent_events,
    }
}

/// 生成商业规范级系统诊断报告包（包含脱敏日志与环境参数）
pub fn generate_diagnostic_report() -> String {
    let diag = generate_agent_diagnostic_json();
    let ver_info = crate::version::get_version_info();
    let mut report = String::with_capacity(32 * 1024);

    report.push_str("================================================================================\n");
    report.push_str("          GOOGLE ACCOUNT MANAGER - ENTERPRISE DIAGNOSTIC REPORT         \n");
    report.push_str("================================================================================\n\n");
    report.push_str(&format!("Schema: {}\n", diag.schema));
    report.push_str(&format!("Generated Time: {}\n", diag.generated_at));
    report.push_str(&format!("Session ID: {}\n", diag.session_id));
    report.push_str(&format!("App Version: {} (Base: {})\n", diag.version.formatted_version, diag.version.version));
    report.push_str(&format!("Git Commit: {}\n", diag.version.git_hash));
    report.push_str(&format!("Build Timestamp: {}\n", diag.version.build_time));
    report.push_str(&format!("Vault Schema Version: v{}\n", diag.version.vault_schema_version));
    report.push_str(&format!("Container Version: v{}\n", diag.version.container_version));
    report.push_str(&format!("Platform: {} (Suffix: '{}')\n", ver_info.platform, ver_info.platform_suffix));
    report.push_str(&format!("Capabilities: {}\n", ver_info.capabilities.join(", ")));
    report.push_str(&format!("Process ID: {}\n", diag.system.pid));

    // Detected Anomalies Summary (Agent First-Look)
    report.push_str("\n--- [DETECTED ANOMALIES] ---\n");
    if diag.anomalies.is_empty() {
        report.push_str("No automated runtime anomalies detected.\n");
    } else {
        for a in &diag.anomalies {
            report.push_str(&format!(
                "[{}] [{}] {}: {} | Hint: {}\n",
                a.severity.to_uppercase(),
                a.subsystem,
                a.code,
                a.message,
                a.hint
            ));
        }
    }

    // System Environment
    report.push_str("\n--- [SYSTEM ENVIRONMENT] ---\n");
    report.push_str(&format!("Target OS: {}\n", diag.system.os));
    report.push_str(&format!("Target Arch: {}\n", diag.system.arch));
    report.push_str(&format!("App Home Dir: {}\n", diag.system.app_home_dir));
    report.push_str(&format!("Min Log Level: {}\n", diag.system.min_log_level));

    #[cfg(target_os = "windows")]
    {
        let win_dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        report.push_str(&format!("Windows Directory: {}\n", win_dir));
    }

    // Detected Browser Executable & Active Sessions
    report.push_str("\n--- [BROWSER RUNTIME] ---\n");
    report.push_str(&format!(
        "Detected Chromium Browser: {}\n",
        diag.browser.detected_chromium_path.as_deref().unwrap_or("NONE (Not found)")
    ));
    report.push_str(&format!(
        "System Default Browser: {}\n",
        diag.browser.system_default_browser.as_deref().unwrap_or("Unresolved")
    ));
    report.push_str(&format!("Active Sandbox Sessions: {}\n", diag.browser.active_sessions_count));
    for s in &diag.browser.active_sessions {
        report.push_str(&format!(
            "  - pid={} email={} port={:?} node={}\n",
            s.pid, s.account_email, s.proxy_port, s.proxy_node
        ));
    }

    // Proxy Runtime
    report.push_str("\n--- [PROXY RUNTIME] ---\n");
    report.push_str(&format!("Detected Client Label: {}\n", diag.proxy.client_name));
    report.push_str(&format!("Controller Online: {}\n", diag.proxy.controller_online));
    report.push_str(&format!("Active Node: {}\n", diag.proxy.active_node));
    report.push_str(&format!("Selectable Nodes Count: {}\n", diag.proxy.nodes_count));
    report.push_str(&format!(
        "System Proxy: enabled={}, server='{}', pac={:?}\n",
        diag.proxy.system_proxy_enabled,
        diag.proxy.system_proxy_server,
        diag.proxy.system_proxy_pac_url
    ));
    report.push_str(&format!("Local Proxy Ports ({}): ", diag.proxy.ports.len()));
    let port_desc: Vec<String> = diag.proxy.ports.iter().map(|p| format!("{}:{}", p.label, p.port)).collect();
    report.push_str(&format!("{}\n", port_desc.join(", ")));

    // Agy Studio Integration Status
    report.push_str("\n--- [AGY STUDIO INTEGRATION] ---\n");
    report.push_str(&format!("Antigravity Studio Running: {}\n", diag.shim.agy_studio_running));
    report.push_str(&format!("Hijack Active File Exists: {}\n", diag.shim.hijack_active_file_exists));
    report.push_str(&format!("Has Pending OAuth Request: {}\n", diag.shim.has_pending_oauth));
    if let Some(ref url) = diag.shim.pending_oauth_url {
        report.push_str(&format!("Pending OAuth Target: {}\n", url));
    }

    // Local Storage & Log Stats
    report.push_str("\n--- [LOGGING & STORAGE HEALTH] ---\n");
    report.push_str(&format!(
        "Default Vault: {} (exists={}, total_discovered={})\n",
        diag.storage.default_vault_path,
        diag.storage.default_vault_exists,
        diag.storage.discovered_vault_count
    ));
    report.push_str(&format!("Log File Path: {}\n", diag.storage.log_file_path));
    report.push_str(&format!(
        "Log File Size: {} bytes ({:.2} MB)\n",
        diag.storage.log_size_bytes,
        (diag.storage.log_size_bytes as f64) / (1024.0 * 1024.0)
    ));
    report.push_str(&format!(
        "Structured Events File: {} ({} bytes)\n",
        diag.storage.events_file_path,
        diag.storage.events_size_bytes
    ));
    report.push_str(&format!(
        "Crash Log Path: {} (present={})\n",
        diag.storage.crash_log_path,
        diag.storage.has_crash_log
    ));

    if !diag.recent_errors.is_empty() {
        report.push_str("\n--- [RECENT SANITIZED ERRORS] ---\n");
        for err in &diag.recent_errors {
            report.push_str(err);
            report.push('\n');
        }
    }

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

        let deep_vault_json = r#"{"master_key":"mk_topsecret","salt_hex":"001122aabb","totp":"654321","recovery_email":"rec@example.com"}"#;
        let sanitized_vault = sanitize_sensitive_data(deep_vault_json);
        assert!(!sanitized_vault.contains("mk_topsecret"));
        assert!(!sanitized_vault.contains("001122aabb"));
        assert!(!sanitized_vault.contains("654321"));
        assert!(!sanitized_vault.contains("rec@example.com"));
        assert!(sanitized_vault.contains("\"master_key\":\"******\""));
        assert!(sanitized_vault.contains("\"salt_hex\":\"******\""));
        assert!(sanitized_vault.contains("\"totp\":\"******\""));
        assert!(sanitized_vault.contains("\"recovery_email\":\"******\""));

        let deep_query = "https://api.internal/verify?totp=123456&api_key=sk_live_99999&auth=xyz";
        let sanitized_deep_q = sanitize_sensitive_data(deep_query);
        assert!(!sanitized_deep_q.contains("123456"));
        assert!(!sanitized_deep_q.contains("sk_live_99999"));
        assert!(!sanitized_deep_q.contains("xyz"));
        assert!(sanitized_deep_q.contains("totp=[REDACTED]"));
        assert!(sanitized_deep_q.contains("api_key=[REDACTED]"));
        assert!(sanitized_deep_q.contains("auth=[REDACTED]"));
    }

    #[test]
    fn test_log_level_ordering_and_filtering() {
        assert!(LogLevel::Debug < LogLevel::Info);
        assert!(LogLevel::Info < LogLevel::Warn);
        assert!(LogLevel::Warn < LogLevel::Error);

        set_min_log_level(LogLevel::Warn);
        assert_eq!(get_min_log_level(), LogLevel::Warn);

        set_min_log_level(LogLevel::Debug);
        assert_eq!(get_min_log_level(), LogLevel::Debug);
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
        let pid = std::process::id();
        let temp_dir = std::env::temp_dir().join(format!("gam_retention_test_{pid}"));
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

    #[test]
    fn test_sanitize_utf8_and_diagnostic_code_preservation() {
        // Unicode lowercase expansion characters (like İ -> i\u{307}) must not trigger slice panics
        let msg = "账号 İ 状态 exit_code=0 status_code=200 profile_code=p123 access_token=tok_abc_123";
        let clean = sanitize_sensitive_data(msg);
        assert!(clean.contains("exit_code=0"));
        assert!(clean.contains("status_code=200"));
        assert!(clean.contains("profile_code=p123"));
        assert!(!clean.contains("tok_abc_123"));
        assert!(clean.contains("access_token=[REDACTED]"));
    }

    #[test]
    fn test_dual_sink_events_jsonl_and_subsystem_inference() {
        let temp_dir = std::env::temp_dir().join(format!("gam_events_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let log_file = temp_dir.join("app.log");

        let mut logger = FileLogger::new(log_file.clone());
        logger.write_entry(LogLevel::Warn, "proxy/controller.rs", 12, "[PROXIES] 控制器 fallback token=sec_99");
        logger.write_entry(LogLevel::Info, "browser/launcher.rs", 88, "[BROWSER] 启动完成 exit_code=0");

        let events_file = temp_dir.join("events.jsonl");
        assert!(events_file.exists());
        let events = read_recent_events_from_log(&log_file, 50);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].subsystem, "PROXY");
        assert_eq!(events[0].level, "WARN");
        assert!(!events[0].msg.contains("sec_99"));
        assert!(events[0].msg.contains("token=[REDACTED]"));
        assert_eq!(events[1].subsystem, "BROWSER");
        assert!(events[1].msg.contains("exit_code=0"));
        assert_eq!(events[0].session.len(), 8);
        assert!(events[0].tid >= 1);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_clean_stale_logs_handles_jsonl_backups() {
        let temp_dir = std::env::temp_dir().join(format!("gam_jsonl_clean_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let _ = fs::write(temp_dir.join("app.log"), "active log");
        let _ = fs::write(temp_dir.join("events.jsonl"), "{\"msg\":\"ok\"}\n");
        let _ = fs::write(temp_dir.join("events.1.jsonl"), "{\"msg\":\"old\"}\n");

        let cleaned = clean_stale_logs(&temp_dir).expect("clean_stale_logs should pass");
        assert_eq!(cleaned, 0);
        assert!(temp_dir.join("app.log").exists());
        assert!(temp_dir.join("events.jsonl").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_generate_agent_diagnostic_json_structure() {
        let report = generate_agent_diagnostic_json();
        assert_eq!(report.schema, "gam-agent-diagnostics/v1");
        assert_eq!(report.session_id.len(), 8);
        assert!(!report.version.version.is_empty());
        assert!(!report.system.os.is_empty());
        assert!(report.storage.log_file_path.contains("app.log"));
        assert!(report.storage.events_file_path.contains("events.jsonl"));
    }

    #[test]
    fn test_runtime_log_coalescing_and_flush() {
        let temp_dir = std::env::temp_dir().join(format!("gam_coalesce_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let log_file = temp_dir.join("app.log");

        let mut logger = FileLogger::new(log_file.clone());
        let before_suppressed = SUPPRESSED_DUPLICATES_TOTAL.load(Ordering::Relaxed);
        for _ in 0..5 {
            logger.write_entry(LogLevel::Info, "proxy/probe.rs", 10, "[PROXY] poll ok");
        }
        // Changing message flushes the coalesced x4 repeat summary
        logger.write_entry(LogLevel::Info, "proxy/probe.rs", 11, "[PROXY] state changed");
        assert!(logger.flush_coalesced() == false);

        let lines = read_recent_logs_from_path(&log_file, 50);
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("[PROXY] poll ok"));
        assert!(lines[1].contains("[DEDUP x4]"));
        assert!(lines[2].contains("[PROXY] state changed"));

        let events = read_recent_events_from_log(&log_file, 50);
        assert_eq!(events.len(), 3);
        assert_eq!(events[1].repeat_count, Some(4));
        assert!(SUPPRESSED_DUPLICATES_TOTAL.load(Ordering::Relaxed) >= before_suppressed + 4);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_gzip_rotation_and_transparent_archive_reading() {
        let temp_dir = std::env::temp_dir().join(format!("gam_gzip_rotate_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let log_file = temp_dir.join("app.log");

        let mut logger = FileLogger::new(log_file.clone());
        // 8 entries * ~145 bytes -> rotates within MAX_BACKUP_FILES=5 without evicting entry 0
        for i in 0..8 {
            logger.write_entry(
                LogLevel::Info,
                "browser/launcher.rs",
                100 + i,
                &format!("[BROWSER] 启动第 {i} 个沙盒配置并填充长消息文本用于触发测试轮转压缩边界"),
            );
            logger.rotate_if_needed_with_limit(256);
        }
        logger.flush_coalesced();

        let gz_app_1 = temp_dir.join("app.1.log.gz");
        let gz_events_1 = temp_dir.join("events.1.jsonl.gz");
        assert!(gz_app_1.exists(), "app.1.log.gz should be created upon rotation");
        assert!(gz_events_1.exists(), "events.1.jsonl.gz should be created upon rotation");

        let restored_logs = read_recent_logs_from_path(&log_file, 500);
        assert!(
            restored_logs.iter().any(|l| l.contains("启动第 0 个沙盒"))
                && restored_logs.iter().any(|l| l.contains("启动第 7 个沙盒")),
            "transparent reader must reconstruct rotated .gz archives in order"
        );

        let restored_events = read_recent_events_from_log(&log_file, 500);
        assert!(restored_events.iter().any(|e| e.msg.contains("启动第 0 个沙盒")));
        assert!(restored_events.iter().any(|e| e.msg.contains("启动第 7 个沙盒")));

        // Verify overflow beyond MAX_BACKUP_FILES (5) caps backup slots cleanly
        for i in 8..14 {
            logger.write_entry(
                LogLevel::Info,
                "browser/launcher.rs",
                100 + i,
                &format!("[BROWSER] 启动第 {i} 个沙盒配置并填充长消息文本用于触发测试轮转压缩边界"),
            );
            logger.rotate_if_needed_with_limit(256);
        }
        assert!(temp_dir.join("app.5.log.gz").exists());
        assert!(!temp_dir.join("app.6.log.gz").exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_log_maintenance_compresses_backups_and_cleans_tmp() {
        let temp_dir = std::env::temp_dir().join(format!("gam_maint_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        let _ = fs::create_dir_all(&temp_dir);

        let _ = fs::write(temp_dir.join("app.log"), "[2026-11-20 00:00:00.000] [INFO ] active\n");
        let _ = fs::write(temp_dir.join("events.jsonl"), "{}\n");
        // Legacy uncompressed backup waiting to be gzipped by maintenance
        let _ = fs::write(temp_dir.join("app.1.log"), "repeated line ".repeat(64));
        let _ = fs::write(temp_dir.join("events.1.jsonl"), "{\"ts\":\"t\"}\n".repeat(32));

        let report = run_log_maintenance_in_dir(&temp_dir).expect("maintenance should succeed");
        assert_eq!(report.compressed_files, 2);
        assert!(report.saved_bytes > 0);
        assert!(!temp_dir.join("app.1.log").exists());
        assert!(!temp_dir.join("events.1.jsonl").exists());
        assert!(temp_dir.join("app.1.log.gz").exists());
        assert!(temp_dir.join("events.1.jsonl.gz").exists());
        assert_eq!(report.compressed_count, 2);
        assert_eq!(report.archive_count, 2);

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

