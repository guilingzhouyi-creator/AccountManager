//! Module: Agent Diagnostics & Log Inspection Facade
//! File Path: src-tauri/src/logger/diagnostics.rs
//! Architecture Role: Structured Telemetry Aggregation & Troubleshooting Bundles
//!
//! Responsibilities:
//!   - Read recent log lines, structured JSONL events, and crash dumps.
//!   - Compute log storage health snapshots and trigger manual log maintenance.
//!   - Assemble `gam-agent-diagnostics/v1` JSON and human-readable text bundles.
//!
//! Exit Semantics & Design Rationale:
//!   - Read-only telemetry assembly; sensitive tokens are scrubbed before export.

use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use super::rotation::{
    clean_stale_logs, compress_uncompressed_backups, is_active_primary_log,
    is_managed_log_artifact, read_raw_lines_chronological, remove_backup_slot,
};
use super::sanitizer::sanitize_sensitive_data;
use super::{
    companion_events_path, default_log_dir, default_log_path, dirs_home, flush_logger_coalesced,
    get_min_log_level, get_session_id, get_timestamp_string, LogEventRecord, LOGGER_INSTANCE,
    MAX_BACKUP_FILES, MAX_LOG_SIZE, MAX_RETENTION_DAYS, MAX_TOTAL_LOG_BYTES,
    SUPPRESSED_DUPLICATES_TOTAL,
};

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
        fs::remove_file(&crash_path).map_err(|e| format!("Failed to remove crash.log: {e}"))?;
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

    if let Ok(mut f) = OpenOptions::new()
        .write(true)
        .truncate(true)
        .create(true)
        .open(&main_log)
    {
        let _ = writeln!(
            f,
            "[{}] [INFO ] [PID:{}] [logger.rs] --- 日志已被用户清空，重新开始记录 ---",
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

fn normalize_diagnostic_client_name(proxy_env: &crate::proxy::ProxyEnvironment) -> String {
    if proxy_env.client_name.is_ascii() && !proxy_env.client_name.trim().is_empty() {
        return proxy_env.client_name.clone();
    }
    let running_clients: Vec<&str> = proxy_env
        .detected_clients
        .iter()
        .filter(|c| c.is_running)
        .map(|c| c.name.as_str())
        .collect();
    if proxy_env.controller_online {
        let base = running_clients.first().copied().unwrap_or("Clash/Mihomo");
        return format!("{base} controller online");
    }
    if !running_clients.is_empty() && !proxy_env.ports.is_empty() {
        return format!(
            "Detected {} running (proxy ports reachable)",
            running_clients.join(", ")
        );
    }
    if !proxy_env.ports.is_empty() {
        return "Local proxy ports reachable".to_string();
    }
    if proxy_env.system_proxy.enabled && !proxy_env.system_proxy.server.is_empty() {
        return format!("System proxy ({})", proxy_env.system_proxy.server);
    }
    "No local proxy client detected".to_string()
}

/// 生成高度结构化的 Agent 诊断 JSON 快照（`gam-agent-diagnostics/v1`）
pub fn generate_agent_diagnostic_json() -> AgentDiagnosticReport {
    let now = get_timestamp_string();
    let session_id = get_session_id().to_string();
    let ver_info = crate::version::get_version_info();

    let detected_chromium =
        crate::browser::find_chromium_executable().map(|p| p.to_string_lossy().to_string());
    let default_browser =
        crate::browser::get_system_default_browser().map(|p| p.to_string_lossy().to_string());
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
        && fs::metadata(&crash_path)
            .map(|m| m.len() > 0)
            .unwrap_or(false);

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
            message: "Non-empty crash.log file detected".to_string(),
            hint: "Inspect crash_log_path or invoke get_crash_log to review the panic backtrace."
                .to_string(),
        });
    }
    if detected_chromium.is_none() {
        anomalies.push(DiagnosticAnomaly {
            severity: "critical".to_string(),
            code: "CHROMIUM_NOT_FOUND".to_string(),
            subsystem: "BROWSER".to_string(),
            message: "No supported Chromium browser executable (Chrome/Edge/Brave/Arc) detected"
                .to_string(),
            hint: "Verify Chrome or Edge installation, App Paths registry entries, or standard /Applications bundles.".to_string(),
        });
    }
    if proxy_env.system_proxy.enabled && !proxy_env.controller_online && proxy_env.ports.is_empty()
    {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "SYSTEM_PROXY_NO_CONTROLLER".to_string(),
            subsystem: "PROXY".to_string(),
            message: "System proxy is enabled, but no local proxy port or controller is reachable"
                .to_string(),
            hint: "Verify the proxy client is running and listening on the expected local port."
                .to_string(),
        });
    }
    if !proxy_env.controller_online && proxy_env.detected_clients.iter().any(|c| c.is_running) {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "PROXY_CONTROLLER_UNREACHABLE".to_string(),
            subsystem: "PROXY".to_string(),
            message: "Proxy client process is running, but external controller REST/IPC endpoint is unreachable".to_string(),
            hint: "Verify external-controller address, port, socket permissions, or controller secret configuration.".to_string(),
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
            message: "Active outbound proxy node is currently set to DIRECT".to_string(),
            hint: "Confirm whether selector group routing should use a proxy node for Google/OAuth traffic.".to_string(),
        });
    }
    if proxy_env.controller_online && nodes_count == 0 {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "PROXY_NO_SELECTABLE_NODES".to_string(),
            subsystem: "PROXY".to_string(),
            message: "Proxy controller is online, but selectable outbound nodes list is empty"
                .to_string(),
            hint: "Check proxy subscription state, rule/global mode, and selector group mappings."
                .to_string(),
        });
    }
    if !recent_errors.is_empty() {
        anomalies.push(DiagnosticAnomaly {
            severity: "warning".to_string(),
            code: "RECENT_RUNTIME_ERRORS".to_string(),
            subsystem: "SYSTEM".to_string(),
            message: format!(
                "{} recent [ERROR] log entries recorded",
                recent_errors.len()
            ),
            hint: "Inspect recent_errors and corresponding timestamps in events.jsonl.".to_string(),
        });
    }

    let diagnostic_client_name = normalize_diagnostic_client_name(&proxy_env);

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
            app_home_dir: crate::paths::get_app_home_dir()
                .to_string_lossy()
                .to_string(),
            min_log_level: get_min_log_level().to_level_name().to_string(),
        },
        browser: AgentDiagnosticBrowser {
            detected_chromium_path: detected_chromium,
            system_default_browser: default_browser,
            active_sessions_count: active_sessions.len(),
            active_sessions,
        },
        proxy: AgentDiagnosticProxy {
            client_name: diagnostic_client_name,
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

    report.push_str(
        "================================================================================\n",
    );
    report.push_str("          GOOGLE ACCOUNT MANAGER - ENTERPRISE DIAGNOSTIC REPORT         \n");
    report.push_str(
        "================================================================================\n\n",
    );
    report.push_str(&format!("Schema: {}\n", diag.schema));
    report.push_str(&format!("Generated Time: {}\n", diag.generated_at));
    report.push_str(&format!("Session ID: {}\n", diag.session_id));
    report.push_str(&format!(
        "App Version: {} (Base: {})\n",
        diag.version.formatted_version, diag.version.version
    ));
    report.push_str(&format!("Git Commit: {}\n", diag.version.git_hash));
    report.push_str(&format!("Build Timestamp: {}\n", diag.version.build_time));
    report.push_str(&format!(
        "Vault Schema Version: v{}\n",
        diag.version.vault_schema_version
    ));
    report.push_str(&format!(
        "Container Version: v{}\n",
        diag.version.container_version
    ));
    report.push_str(&format!(
        "Platform: {} (Suffix: '{}')\n",
        ver_info.platform, ver_info.platform_suffix
    ));
    report.push_str(&format!(
        "Capabilities: {}\n",
        ver_info.capabilities.join(", ")
    ));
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
        report.push_str(&format!("Windows Directory: {win_dir}\n"));
    }

    // Detected Browser Executable & Active Sessions
    report.push_str("\n--- [BROWSER RUNTIME] ---\n");
    report.push_str(&format!(
        "Detected Chromium Browser: {}\n",
        diag.browser
            .detected_chromium_path
            .as_deref()
            .unwrap_or("NONE (Not found)")
    ));
    report.push_str(&format!(
        "System Default Browser: {}\n",
        diag.browser
            .system_default_browser
            .as_deref()
            .unwrap_or("Unresolved")
    ));
    report.push_str(&format!(
        "Active Sandbox Sessions: {}\n",
        diag.browser.active_sessions_count
    ));
    for s in &diag.browser.active_sessions {
        report.push_str(&format!(
            "  - pid={} email={} port={:?} node={}\n",
            s.pid, s.account_email, s.proxy_port, s.proxy_node
        ));
    }

    // Proxy Runtime
    report.push_str("\n--- [PROXY RUNTIME] ---\n");
    report.push_str(&format!(
        "Detected Client Label: {}\n",
        diag.proxy.client_name
    ));
    report.push_str(&format!(
        "Controller Online: {}\n",
        diag.proxy.controller_online
    ));
    report.push_str(&format!("Active Node: {}\n", diag.proxy.active_node));
    report.push_str(&format!(
        "Selectable Nodes Count: {}\n",
        diag.proxy.nodes_count
    ));
    report.push_str(&format!(
        "System Proxy: enabled={}, server='{}', pac={:?}\n",
        diag.proxy.system_proxy_enabled,
        diag.proxy.system_proxy_server,
        diag.proxy.system_proxy_pac_url
    ));
    report.push_str(&format!("Local Proxy Ports ({}): ", diag.proxy.ports.len()));
    let port_desc: Vec<String> = diag
        .proxy
        .ports
        .iter()
        .map(|p| format!("{}:{}", p.label, p.port))
        .collect();
    report.push_str(&format!("{}\n", port_desc.join(", ")));

    // Agy Studio Integration Status
    report.push_str("\n--- [AGY STUDIO INTEGRATION] ---\n");
    report.push_str(&format!(
        "Antigravity Studio Running: {}\n",
        diag.shim.agy_studio_running
    ));
    report.push_str(&format!(
        "Hijack Active File Exists: {}\n",
        diag.shim.hijack_active_file_exists
    ));
    report.push_str(&format!(
        "Has Pending OAuth Request: {}\n",
        diag.shim.has_pending_oauth
    ));
    if let Some(ref url) = diag.shim.pending_oauth_url {
        report.push_str(&format!("Pending OAuth Target: {url}\n"));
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
        diag.storage.events_file_path, diag.storage.events_size_bytes
    ));
    report.push_str(&format!(
        "Crash Log Path: {} (present={})\n",
        diag.storage.crash_log_path, diag.storage.has_crash_log
    ));

    if !diag.recent_errors.is_empty() {
        report.push_str("\n--- [RECENT SANITIZED ERRORS] ---\n");
        for err in &diag.recent_errors {
            report.push_str(err);
            report.push('\n');
        }
    }

    // Recent Tail Logs (Up to 500 lines)
    report.push_str(
        "\n================================================================================\n",
    );
    report.push_str(
        "                       RECENT SANITIZED RUNTIME LOGS                            \n",
    );
    report.push_str(
        "================================================================================\n\n",
    );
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
        target_dir.join(format!("GAM_Diagnostic_Report_{ts_clean}.txt"))
    };

    if let Some(parent) = file_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    fs::write(&file_path, report)
        .map_err(|e| format!("Failed to write diagnostic report file: {e}"))?;
    Ok(file_path)
}
