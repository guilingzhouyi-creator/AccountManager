//! Module: Local Embedded OAuth HTTP Relay & IPC Daemon
//! File Path: src-tauri/src/server.rs
//! Architecture Role: IPC Loopback Server & OAuth Interceptor Bridge
//! Dependencies & Triggers:
//!   - Spawns background thread listening on loopback TCP port (default 18923).
//!   - Triggered when CLI `--oauth-proxy` forwards captured URLs from the browser shim.
//!
//! Responsibilities:
//!   - Serve loopback HTTP endpoints (`/oauth/request`, `/oauth/pending`, `/status`).
//!   - Coordinate pending OAuth redirect URLs between CLI instances and GUI windows.
//!   - Provide non-blocking shutdown and graceful connection draining.
//!
//! Exit Semantics & Design Rationale:
//!   - Bind error handling: If port 18923 is occupied, probes alternative ports or connects to existing server.
//!   - Human-Recoverable Operations Protocol:
//!     - Port Conflict: Attempts socket ping to check if existing GAM instance is responsive.
//!   - Agent Quick Reference:
//!     - Start server: `start_background_server()`
//!     - OAuth state: `set_pending_oauth_url()`, `get_pending_oauth_url()`

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::models::GoogleAccount;
use crate::totp::get_current_totp;
use crate::vault::VaultManager;
use crate::{log_debug, log_error, log_info, log_warn};

const MAX_HTTP_HEADER_BYTES: usize = 64 * 1024;
const MAX_HTTP_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_CONCURRENT_HTTP_CONNS: usize = 64;

static ACTIVE_HTTP_CONNS: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_GATEWAY_PORT: AtomicU16 = AtomicU16::new(28888);
static GATEWAY_SESSION_TOKEN: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeGatewayInfo {
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

fn generate_gateway_token_hex() -> String {
    let mut raw = [0u8; 32];
    if crate::crypto::fill_random_bytes(&mut raw).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (i, b) in raw.iter_mut().enumerate() {
            *b = ((nanos >> ((i % 16) * 8)) as u8) ^ (std::process::id() as u8) ^ (i as u8);
        }
    }
    let mut hex = String::with_capacity(64);
    for b in raw {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn get_or_init_gateway_token() -> &'static str {
    GATEWAY_SESSION_TOKEN
        .get_or_init(generate_gateway_token_hex)
        .as_str()
}

pub fn get_runtime_gateway_info() -> RuntimeGatewayInfo {
    RuntimeGatewayInfo {
        port: ACTIVE_GATEWAY_PORT.load(Ordering::Acquire),
        token: get_or_init_gateway_token().to_string(),
        pid: std::process::id(),
    }
}

pub fn read_runtime_gateway_info() -> Option<RuntimeGatewayInfo> {
    let path = crate::paths::get_runtime_gateway_path();
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<RuntimeGatewayInfo>(&raw).ok()
}

pub fn cleanup_runtime_gateway_file() {
    let path = crate::paths::get_runtime_gateway_path();
    if let Some(info) = read_runtime_gateway_info() {
        if info.pid == std::process::id() {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let max_len = ab.len().max(bb.len());
    let mut diff: u8 = (ab.len() != bb.len()) as u8;
    for i in 0..max_len {
        let x = ab.get(i).copied().unwrap_or(0);
        let y = bb.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0
}

pub fn is_bearer_token_valid(auth_header: Option<&str>, expected_token: &str) -> bool {
    let Some(hdr) = auth_header else {
        return false;
    };
    let trimmed = hdr.trim();
    if trimmed.len() <= 7 || !trimmed[..7].eq_ignore_ascii_case("bearer ") {
        return false;
    }
    let supplied = trimmed[7..].trim();
    !supplied.is_empty() && constant_time_str_eq(supplied, expected_token)
}

thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static CURRENT_TRUSTED_ORIGIN: RefCell<Option<String>> = const { RefCell::new(None) };
}

struct ScopedOriginGuard;

impl ScopedOriginGuard {
    fn set(origin: Option<String>) -> Self {
        CURRENT_TRUSTED_ORIGIN.with(|slot| *slot.borrow_mut() = origin);
        Self
    }
}

impl Drop for ScopedOriginGuard {
    fn drop(&mut self) {
        CURRENT_TRUSTED_ORIGIN.with(|slot| *slot.borrow_mut() = None);
    }
}

struct ActiveConnGuard;

impl Drop for ActiveConnGuard {
    fn drop(&mut self) {
        ACTIVE_HTTP_CONNS.fetch_sub(1, Ordering::AcqRel);
    }
}

/// 严格校验 Origin 是否来自受信任的本地桌面容器或本机回环页，阻断任意外部网站跨域拖库
pub fn is_trusted_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    if trimmed.eq_ignore_ascii_case("tauri://localhost")
        || trimmed.eq_ignore_ascii_case("https://tauri.localhost")
        || trimmed.eq_ignore_ascii_case("http://tauri.localhost")
    {
        return true;
    }

    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else {
        return false;
    };

    if rest.contains('/') || rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return false;
    }

    if let Some(after_bracket) = rest.strip_prefix("[::1]") {
        return after_bracket.is_empty()
            || after_bracket
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    }

    let host = if let Some((h, port)) = rest.split_once(':') {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        h
    } else {
        rest
    };

    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}

fn cors_headers_for_current_request() -> String {
    CURRENT_TRUSTED_ORIGIN.with(|slot| {
        if let Some(ref origin) = *slot.borrow() {
            format!(
                "Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS, PUT, DELETE\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\n"
            )
        } else {
            String::new()
        }
    })
}

pub type SharedVault = Arc<Mutex<VaultManager>>;

static PENDING_OAUTH: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn get_pending_oauth_lock() -> &'static Mutex<Option<String>> {
    PENDING_OAUTH.get_or_init(|| Mutex::new(None))
}

pub fn set_pending_oauth_url(url: String) {
    if let Ok(mut lock) = get_pending_oauth_lock().lock() {
        log_info!("[OAUTH] Queued pending OAuth request: url={}", url);
        *lock = Some(url);
    }
}

pub fn get_pending_oauth_url() -> Option<String> {
    if let Ok(lock) = get_pending_oauth_lock().lock() {
        lock.clone()
    } else {
        None
    }
}

pub fn clear_pending_oauth_url() {
    if let Ok(mut lock) = get_pending_oauth_lock().lock() {
        log_info!("[OAUTH] Cleared pending OAuth request");
        *lock = None;
    }
}

#[cfg(feature = "desktop")]
static TAURI_APP: OnceLock<tauri::AppHandle> = OnceLock::new();

#[cfg(feature = "desktop")]
pub fn set_tauri_app(app: tauri::AppHandle) {
    let _ = TAURI_APP.set(app);
}

pub fn notify_oauth_request(url: &str) {
    set_pending_oauth_url(url.to_string());
    #[cfg(feature = "desktop")]
    {
        if let Some(app) = TAURI_APP.get() {
            use tauri::{Emitter, Manager};
            let _ = app.emit("oauth-request", url);
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let should_be_maximized = window.is_maximized().unwrap_or(false)
                    || crate::window_state::load_window_state()
                        .map(|s| s.is_maximized)
                        .unwrap_or(true);
                if window.is_minimized().unwrap_or(false) {
                    let _ = window.unminimize();
                }
                if should_be_maximized {
                    let _ = window.maximize();
                }
                let _ = window.set_focus();
            }
        }
    }
}

pub fn get_default_vault_file_path() -> PathBuf {
    crate::paths::get_default_vault_path_buf()
}

pub fn start_http_server(
    vault: SharedVault,
    port: u16,
    static_dir: Option<PathBuf>,
) -> Result<(), String> {
    let mut candidate_ports = vec![port];
    if port == 28888 {
        for p in 28889..=28898 {
            candidate_ports.push(p);
        }
    }

    let mut bound_listener: Option<(TcpListener, u16)> = None;
    let mut last_err = String::new();
    for p in candidate_ports {
        let addr = format!("127.0.0.1:{p}");
        match TcpListener::bind(&addr) {
            Ok(l) => {
                bound_listener = Some((l, p));
                break;
            }
            Err(e) => {
                last_err = format!("Failed to bind {addr}: {e}");
            }
        }
    }

    let (listener, actual_port) = bound_listener.ok_or(last_err)?;
    ACTIVE_GATEWAY_PORT.store(actual_port, Ordering::Release);
    let token = get_or_init_gateway_token().to_string();
    let gw_info = RuntimeGatewayInfo {
        port: actual_port,
        token,
        pid: std::process::id(),
    };
    if let Ok(json_str) = serde_json::to_string(&gw_info) {
        let _ = std::fs::write(crate::paths::get_runtime_gateway_path(), json_str);
    }

    println!("[SERVER] Headless HTTP backend listening: http://127.0.0.1:{actual_port}");

    let dist_dir = static_dir.or_else(find_dist_dir);

    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let prev = ACTIVE_HTTP_CONNS.fetch_add(1, Ordering::AcqRel);
            if prev >= MAX_CONCURRENT_HTTP_CONNS {
                ACTIVE_HTTP_CONNS.fetch_sub(1, Ordering::AcqRel);
                send_error_response(&mut stream, 503, "Too many concurrent local connections");
                continue;
            }
            let v = Arc::clone(&vault);
            let d = dist_dir.clone();
            thread::spawn(move || {
                let _conn_guard = ActiveConnGuard;
                handle_client(stream, v, d.as_deref());
            });
        }
    });

    Ok(())
}

fn find_dist_dir() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from("dist"),
        PathBuf::from("google-account-manager/dist"),
        PathBuf::from("../dist"),
        PathBuf::from("../../dist"),
    ];

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("dist"));
            candidates.push(exe_dir.join("../dist"));
            candidates.push(exe_dir.join("../../dist"));
            candidates.push(exe_dir.join("../../../dist"));
        }
    }

    for cand in &candidates {
        if cand.exists() && cand.join("index.html").exists() {
            return Some(cand.clone());
        }
    }
    None
}

fn handle_client(mut stream: TcpStream, vault: SharedVault, dist_dir: Option<&Path>) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(5)));

    let mut raw_buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;

    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                raw_buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = raw_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = Some(pos);
                    break;
                }
                if raw_buf.len() >= MAX_HTTP_HEADER_BYTES {
                    send_error_response(&mut stream, 431, "Request headers too large");
                    return;
                }
            }
            Err(_) => return,
        }
    }

    let Some(hdr_end) = header_end else {
        return;
    };

    let req_header = String::from_utf8_lossy(&raw_buf[..hdr_end]);
    let mut lines = req_header.lines();
    let first_line = match lines.next() {
        Some(l) => l,
        None => return,
    };

    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let full_path = parts.next().unwrap_or("/");
    let url_path = full_path.split('?').next().unwrap_or("/");

    let mut content_len: usize = 0;
    let mut origin_header: Option<String> = None;
    let mut auth_header: Option<String> = None;
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            let trimmed_name = name.trim();
            if trimmed_name.eq_ignore_ascii_case("content-length") {
                content_len = val.trim().parse::<usize>().unwrap_or(0);
            } else if trimmed_name.eq_ignore_ascii_case("origin") {
                let o = val.trim();
                if !o.is_empty() {
                    origin_header = Some(o.to_string());
                }
            } else if trimmed_name.eq_ignore_ascii_case("authorization") {
                let a = val.trim();
                if !a.is_empty() {
                    auth_header = Some(a.to_string());
                }
            }
        }
    }

    if let Some(ref origin) = origin_header {
        if !is_trusted_origin(origin) {
            log_warn!(
                "[SERVER] Rejected untrusted cross-origin request: origin={} path={}",
                origin,
                url_path
            );
            send_error_response(&mut stream, 403, "Untrusted cross-origin request rejected");
            return;
        }
    }

    let _origin_guard = ScopedOriginGuard::set(origin_header);

    // Handle OPTIONS preflight for trusted CORS
    if method == "OPTIONS" {
        let cors = cors_headers_for_current_request();
        let resp = format!("HTTP/1.1 204 No Content\r\n{cors}Connection: close\r\n\r\n");
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if url_path.starts_with("/api/") {
        let expected = get_or_init_gateway_token();
        if !is_bearer_token_valid(auth_header.as_deref(), expected) {
            log_warn!(
                "[SERVER] Rejected unauthorized local API request (missing/invalid Bearer token): path={}",
                url_path
            );
            send_error_response(
                &mut stream,
                401,
                "Missing or invalid local gateway authorization token",
            );
            return;
        }
    }

    if content_len > MAX_HTTP_BODY_BYTES {
        send_error_response(&mut stream, 413, "Payload exceeds 16 MB limit");
        return;
    }

    let body_start = hdr_end + 4;
    let mut body_bytes = raw_buf[body_start..].to_vec();
    while body_bytes.len() < content_len {
        let mut more = [0u8; 8192];
        match stream.read(&mut more) {
            Ok(read_bytes) if read_bytes > 0 => {
                let remaining = content_len.saturating_sub(body_bytes.len());
                let take = read_bytes.min(remaining);
                body_bytes.extend_from_slice(&more[..take]);
            }
            _ => break,
        }
    }
    body_bytes.truncate(content_len);
    let body = String::from_utf8_lossy(&body_bytes).to_string();

    // Route API endpoints
    if url_path.starts_with("/api/") {
        handle_api_request(&mut stream, url_path, method, &body, vault);
        return;
    }

    // Otherwise serve static files from dist_dir
    if let Some(dir) = dist_dir {
        serve_static_file(&mut stream, url_path, dir);
    } else {
        send_json_response(
            &mut stream,
            200,
            &serde_json::json!({
                "service": "Google & ChatGPT Account Manager Native Backend",
                "status": "running",
                "api_prefix": "/api"
            }),
        );
    }
}

fn json_opt_str<'a>(val: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| val.get(*k).and_then(|v| v.as_str()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn lock_vault_or_500<'a>(
    stream: &mut TcpStream,
    vault: &'a SharedVault,
) -> Option<std::sync::MutexGuard<'a, VaultManager>> {
    match vault.lock() {
        Ok(guard) => Some(guard),
        Err(e) => {
            log_error!("[SERVER] Vault mutex lock poisoned: {e}");
            send_error_response(stream, 500, "Vault state lock poisoned");
            None
        }
    }
}

fn handle_api_request(
    stream: &mut TcpStream,
    path: &str,
    _method: &str,
    body: &str,
    vault: SharedVault,
) {
    match path {
        "/api/get_vault_status" => {
            let Some(mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            send_json_response(stream, 200, &mgr.get_status());
        }
        "/api/get_default_vault_path" => {
            let p = crate::paths::get_default_vault_path_buf();
            send_json_response(stream, 200, &p.to_string_lossy().to_string());
        }
        "/api/pick_vault_file" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let initial_dir = json_opt_str(&val, &["initialDir", "initial_dir"]);
            let selected = crate::dialog::pick_vault_file_dialog(initial_dir);
            send_json_response(stream, 200, &selected);
        }
        "/api/save_vault_file" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let def_name = json_opt_str(&val, &["defaultName", "default_name"]);
            let initial_dir = json_opt_str(&val, &["initialDir", "initial_dir"]);
            let selected = crate::dialog::save_vault_file_dialog(def_name, initial_dir);
            send_json_response(stream, 200, &selected);
        }
        "/api/get_vault_metadata" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let path_str = val.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let meta = crate::dialog::get_vault_file_metadata(path_str);
            send_json_response(stream, 200, &meta);
        }
        "/api/reveal_vault_in_explorer" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let path_str = val.get("path").and_then(|v| v.as_str()).unwrap_or("");
            match crate::dialog::reveal_in_explorer(path_str) {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 400, &e),
            }
        }
        "/api/list_discovered_vault_files" => {
            let files = crate::dialog::discover_vault_files();
            send_json_response(stream, 200, &files);
        }
        "/api/create_vault" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let p_str = val.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let pwd = val.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let p = crate::dialog::resolve_vault_path(p_str);
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.create_vault(&p, pwd) {
                Ok(()) => send_json_response(stream, 200, &mgr.get_status()),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/unlock_vault" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let p_str = val.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let pwd = val.get("password").and_then(|v| v.as_str()).unwrap_or("");
            let p = crate::dialog::resolve_vault_path(p_str);
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.unlock_vault(&p, pwd) {
                Ok(_) => send_json_response(stream, 200, &mgr.get_status()),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/lock_vault" => {
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            mgr.lock_vault();
            crate::browser::scrub_inactive_profile_credentials(&crate::paths::get_app_home_dir());
            send_json_response(stream, 200, &mgr.get_status());
        }
        "/api/change_vault_password" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let current_pwd = val
                .get("currentPassword")
                .or_else(|| val.get("current_password"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let new_pwd = val
                .get("newPassword")
                .or_else(|| val.get("new_password"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.change_master_password(current_pwd, new_pwd) {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/list_accounts" => {
            let Some(mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.list_accounts() {
                Ok(accs) => send_json_response(stream, 200, &accs),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/create_account" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let acc_val = val.get("account").unwrap_or(&val);
            match serde_json::from_value::<GoogleAccount>(acc_val.clone()) {
                Ok(acc) => {
                    let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                        return;
                    };
                    match mgr.create_account(acc) {
                        Ok(saved) => send_json_response(stream, 200, &saved),
                        Err(e) => send_error_response(stream, 400, &e.to_string()),
                    }
                }
                Err(e) => send_error_response(stream, 400, &format!("Invalid account data: {e}")),
            }
        }
        "/api/update_account" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let acc_val = val.get("account").unwrap_or(&val);
            match serde_json::from_value::<GoogleAccount>(acc_val.clone()) {
                Ok(acc) => {
                    let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                        return;
                    };
                    match mgr.update_account(acc) {
                        Ok(saved) => send_json_response(stream, 200, &saved),
                        Err(e) => send_error_response(stream, 400, &e.to_string()),
                    }
                }
                Err(e) => send_error_response(stream, 400, &format!("Invalid account data: {e}")),
            }
        }
        "/api/delete_account" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let id = val.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.delete_account(id) {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/batch_import_accounts" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let records_val = val.get("records").unwrap_or(&val);
            match serde_json::from_value::<Vec<GoogleAccount>>(records_val.clone()) {
                Ok(records) => {
                    let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                        return;
                    };
                    match mgr.batch_import_accounts(records) {
                        Ok(count) => send_json_response(stream, 200, &count),
                        Err(e) => send_error_response(stream, 400, &e.to_string()),
                    }
                }
                Err(e) => send_error_response(stream, 400, &format!("Invalid batch data: {e}")),
            }
        }
        "/api/batch_update_accounts" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let accounts_val = val.get("accounts").unwrap_or(&val);
            match serde_json::from_value::<Vec<GoogleAccount>>(accounts_val.clone()) {
                Ok(records) => {
                    let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                        return;
                    };
                    match mgr.batch_update_accounts(records) {
                        Ok(count) => send_json_response(stream, 200, &count),
                        Err(e) => send_error_response(stream, 400, &e.to_string()),
                    }
                }
                Err(e) => send_error_response(stream, 400, &format!("Invalid accounts data: {e}")),
            }
        }
        "/api/batch_set_account_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let ids: Vec<String> = val
                .get("account_ids")
                .or_else(|| val.get("accountIds"))
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.batch_set_account_group(&ids, group) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/rename_account_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let old_group = val
                .get("old_group")
                .or_else(|| val.get("oldGroup"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let new_group = val
                .get("new_group")
                .or_else(|| val.get("newGroup"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.rename_account_group(old_group, new_group) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/delete_account_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.delete_account_group(group) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/create_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.create_group(group) {
                Ok(groups) => send_json_response(stream, 200, &groups),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/list_groups" => {
            let Some(mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.list_groups() {
                Ok(groups) => send_json_response(stream, 200, &groups),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/export_accounts_text" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let acc_type = val
                .get("accountType")
                .or_else(|| val.get("account_type"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.export_accounts_text(acc_type) {
                Ok(text) => send_json_response(stream, 200, &text),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/export_accounts_json" => {
            let Some(mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.export_accounts_json() {
                Ok(text) => send_json_response(stream, 200, &text),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/import_accounts_json" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let text = val
                .get("jsonContent")
                .or_else(|| val.get("json_content"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.import_accounts_json(text) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/get_totp" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let secret = val.get("secret").and_then(|v| v.as_str()).unwrap_or("");
            match get_current_totp(secret) {
                Ok(res) => send_json_response(stream, 200, &res),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/launch_browser" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let acc_val = val.get("account").unwrap_or(&val);
            let data_dir = json_opt_str(&val, &["dataDir", "data_dir"]);
            let target_url = json_opt_str(&val, &["targetUrl", "target_url"]);
            let sync_host_passwords = val
                .get("syncHostPasswords")
                .or_else(|| val.get("sync_host_passwords"))
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            match serde_json::from_value::<GoogleAccount>(acc_val.clone()) {
                Ok(acc) => {
                    let dir = data_dir
                        .map(PathBuf::from)
                        .unwrap_or_else(crate::paths::get_app_home_dir);
                    match crate::browser::launch_account_browser_with_options(
                        &acc,
                        &dir,
                        target_url,
                        sync_host_passwords,
                    ) {
                        Ok(res) => send_json_response(stream, 200, &res),
                        Err(e) => send_error_response(stream, 400, &e),
                    }
                }
                Err(e) => send_error_response(stream, 400, &format!("Invalid account data: {e}")),
            }
        }
        "/api/get_pending_oauth" => {
            let pending = get_pending_oauth_url();
            send_json_response(stream, 200, &pending);
        }
        "/api/oauth_request" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            if let Some(url) = val.get("url").and_then(|v| v.as_str()) {
                notify_oauth_request(url);
                send_json_response(stream, 200, &serde_json::json!({ "ok": true, "url": url }));
            } else {
                send_error_response(stream, 400, "Missing 'url' in request body");
            }
        }
        "/api/clear_pending_oauth" => {
            clear_pending_oauth_url();
            send_json_response(stream, 200, &serde_json::json!({ "ok": true }));
        }
        "/api/browser_oauth_finished" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let profile = val
                .get("profile")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            log_info!(
                "[OAUTH] Isolated browser completed Agy Studio authentication: profile={}",
                profile
            );
            clear_pending_oauth_url();
            #[cfg(feature = "desktop")]
            {
                if let Some(app) = TAURI_APP.get() {
                    use tauri::Emitter;
                    let _ = app.emit("oauth-finished", serde_json::json!({ "profile": profile }));
                }
            }
            send_json_response(
                stream,
                200,
                &serde_json::json!({ "ok": true, "profile": profile }),
            );
        }
        "/api/check_agy_status" => {
            let is_running = crate::shim::is_agy_studio_running();
            send_json_response(
                stream,
                200,
                &serde_json::json!({
                    "agy_running": is_running,
                    "backend_port": 28888,
                    "has_pending_oauth": crate::server::get_pending_oauth_url().is_some()
                }),
            );
        }
        "/api/get_app_version_info" | "/api/version" => {
            let info = crate::version::get_version_info();
            send_json_response(
                stream,
                200,
                &serde_json::to_value(&info).unwrap_or_default(),
            );
        }
        "/api/register_url_shim" => match crate::shim::backup_and_set_as_default_browser() {
            Ok(msg) => send_json_response(stream, 200, &msg),
            Err(e) => send_error_response(stream, 500, &e),
        },
        "/api/unregister_url_shim" => match crate::shim::restore_default_browser() {
            Ok(msg) => send_json_response(stream, 200, &msg),
            Err(e) => send_error_response(stream, 500, &e),
        },
        "/api/log" | "/api/log_from_frontend" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let level_str = val.get("level").and_then(|v| v.as_str()).unwrap_or("info");
            let msg = val.get("message").and_then(|v| v.as_str()).unwrap_or("");
            let ctx = val
                .get("context")
                .and_then(|v| v.as_str())
                .unwrap_or("frontend");
            let full_msg = if ctx.is_empty() {
                msg.to_string()
            } else {
                format!("[{ctx}] {msg}")
            };
            match level_str.to_lowercase().as_str() {
                "error" => log_error!("[FE] {}", full_msg),
                "warn" => log_warn!("[FE] {}", full_msg),
                "debug" => log_debug!("[FE] {}", full_msg),
                _ => log_info!("[FE] {}", full_msg),
            }
            send_json_response(stream, 200, &serde_json::json!({ "ok": true }));
        }
        "/api/detect_proxy_environment" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let acc_type = json_opt_str(&val, &["accountType", "account_type"]);
            let res = crate::proxy::probe_proxy_environment(acc_type);
            send_json_response(stream, 200, &res);
        }
        "/api/resolve_geo_preview" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let proxy_node = json_opt_str(&val, &["proxyNode", "proxy_node"]).unwrap_or("");
            let proxy_url = json_opt_str(&val, &["proxyUrl", "proxy_url"]).unwrap_or("");
            let probe_online = val
                .get("probeOnline")
                .or_else(|| val.get("probe_online"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let res = crate::browser::geo::preview_geo_profile(proxy_node, proxy_url, probe_online);
            send_json_response(stream, 200, &res);
        }
        "/api/switch_clash_node" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let port = val
                .get("controllerPort")
                .or_else(|| val.get("controller_port"))
                .and_then(|v| v.as_u64())
                .and_then(|p| u16::try_from(p).ok());
            let secret = val.get("secret").and_then(|v| v.as_str());
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let node = val.get("node").and_then(|v| v.as_str()).unwrap_or("");
            let group_opt = if group.is_empty() { None } else { Some(group) };
            match crate::proxy::execute_switch_clash_node(port, secret, group_opt, node) {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 400, &e),
            }
        }
        "/api/bind_account_proxy_node" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let id = json_opt_str(&val, &["accountId", "account_id"]).unwrap_or("");
            let p_url = json_opt_str(&val, &["proxyUrl", "proxy_url"]).unwrap_or("");
            let p_node = json_opt_str(&val, &["proxyNode", "proxy_node"]).unwrap_or("");
            let locked = val.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.bind_account_proxy_node(id, p_url, p_node, locked) {
                Ok(acc) => {
                    if !p_node.trim().is_empty() {
                        let _ = crate::proxy::execute_switch_clash_node_auto(p_node);
                    }
                    send_json_response(stream, 200, &acc)
                }
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/set_account_node_lock" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let id = json_opt_str(&val, &["accountId", "account_id"]).unwrap_or("");
            let locked = val.get("locked").and_then(|v| v.as_bool()).unwrap_or(false);
            let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                return;
            };
            match mgr.set_account_node_lock(id, locked) {
                Ok(acc) => send_json_response(stream, 200, &acc),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/get_recent_logs" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let lines = val
                .get("maxLines")
                .or_else(|| val.get("max_lines"))
                .or_else(|| val.get("lines"))
                .and_then(|v| v.as_u64())
                .and_then(|l| usize::try_from(l).ok())
                .unwrap_or(200);
            let logs = crate::logger::read_recent_logs(lines);
            send_json_response(stream, 200, &logs);
        }
        "/api/clear_logs" => match crate::logger::clear_all_logs() {
            Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
            Err(e) => send_error_response(stream, 500, &e),
        },
        "/api/open_logs_dir" => match crate::logger::open_log_directory() {
            Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
            Err(e) => send_error_response(stream, 500, &e),
        },
        "/api/get_log_stats" => {
            let stats = crate::logger::get_log_stats_snapshot();
            send_json_response(stream, 200, &stats);
        }
        "/api/maintain_logs" => match crate::logger::run_log_maintenance() {
            Ok(report) => send_json_response(stream, 200, &report),
            Err(e) => send_error_response(stream, 500, &e),
        },
        #[cfg(feature = "diagnostics")]
        "/api/export_diagnostic_report" => {
            let report = crate::logger::generate_diagnostic_report();
            send_json_response(stream, 200, &report);
        }
        #[cfg(feature = "diagnostics")]
        "/api/export_diagnostic_file" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let target_path = json_opt_str(&val, &["targetPath", "target_path"]).map(PathBuf::from);
            match crate::logger::export_diagnostic_bundle_file(target_path) {
                Ok(p) => send_json_response(stream, 200, &p.to_string_lossy().to_string()),
                Err(e) => send_error_response(stream, 500, &e),
            }
        }
        "/api/get_crash_log" => {
            let crash = crate::logger::read_crash_log();
            send_json_response(stream, 200, &crash);
        }
        "/api/clear_crash_log" => match crate::logger::remove_crash_log_file() {
            Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
            Err(e) => send_error_response(stream, 500, &e),
        },
        "/api/get_log_level" => {
            let lvl = crate::logger::get_min_log_level().to_level_name();
            send_json_response(stream, 200, &lvl);
        }
        "/api/set_log_level" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            if let Some(lvl_str) = val.get("level").and_then(|v| v.as_str()) {
                let lvl = crate::logger::LogLevel::parse(lvl_str);
                crate::logger::set_min_log_level(lvl);
                send_json_response(stream, 200, &serde_json::json!({ "ok": true }));
            } else {
                send_error_response(stream, 400, "Missing 'level' field in JSON request");
            }
        }
        #[cfg(feature = "diagnostics")]
        "/api/get_agent_diagnostics" => {
            let report = crate::logger::generate_agent_diagnostic_json();
            send_json_response(stream, 200, &report);
        }
        "/api/get_recent_events" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let max_events = val
                .get("maxEvents")
                .or_else(|| val.get("max_events"))
                .and_then(|v| v.as_u64())
                .map(|n| n as usize)
                .unwrap_or(200);
            let events = crate::logger::read_recent_events(max_events);
            send_json_response(stream, 200, &events);
        }
        _ => {
            send_error_response(stream, 404, &format!("API endpoint not found: {path}"));
        }
    }
}

fn serve_static_file(stream: &mut TcpStream, path: &str, dist_dir: &Path) {
    let clean_path = path.trim_start_matches('/');
    let file_path = if clean_path.is_empty() {
        dist_dir.join("index.html")
    } else {
        let p = dist_dir.join(clean_path);
        if p.exists() && p.is_file() {
            p
        } else {
            // SPA fallback
            dist_dir.join("index.html")
        }
    };

    if !file_path.exists() {
        send_error_response(stream, 404, "File not found");
        return;
    }

    let ext = file_path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let mime = match ext {
        "html" => "text/html; charset=utf-8",
        "js" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    };

    if let Ok(mut content) = std::fs::read(&file_path) {
        let mut extra_headers = String::new();
        if ext == "html" {
            let gw = get_runtime_gateway_info();
            let meta_tags = format!(
                "<meta name=\"gam-gateway-port\" content=\"{}\"><meta name=\"gam-gateway-token\" content=\"{}\">",
                gw.port, gw.token
            );
            let html = String::from_utf8_lossy(&content);
            let patched = if let Some(idx) = html.find("</head>") {
                format!("{}{meta_tags}{}", &html[..idx], &html[idx..])
            } else {
                format!("{meta_tags}{html}")
            };
            content = patched.into_bytes();
            extra_headers.push_str("X-Frame-Options: DENY\r\nCache-Control: no-store\r\n");
        }
        let content_len = content.len();
        let cors = cors_headers_for_current_request();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {content_len}\r\n{extra_headers}{cors}Connection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        let _ = stream.write_all(&content);
    } else {
        send_error_response(stream, 500, "Failed to read file");
    }
}

fn send_json_response<T: serde::Serialize>(stream: &mut TcpStream, status: u16, data: &T) {
    let json_bytes = serde_json::to_vec(data).unwrap_or_else(|_| b"{}".to_vec());
    let status_text = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        _ => "Status",
    };
    let body_len = json_bytes.len();
    let cors = cors_headers_for_current_request();
    let header = format!(
        "HTTP/1.1 {status} {status_text}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {body_len}\r\n{cors}Connection: close\r\n\r\n"
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&json_bytes);
}

fn send_error_response(stream: &mut TcpStream, status: u16, message: &str) {
    let err_json = serde_json::json!({ "error": message });
    let json_bytes = serde_json::to_vec(&err_json).unwrap_or_else(|_| b"{}".to_vec());
    let body_len = json_bytes.len();
    let cors = cors_headers_for_current_request();
    let header = format!(
        "HTTP/1.1 {status} Error\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {body_len}\r\n{cors}Connection: close\r\n\r\n"
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&json_bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_vault_file_path() {
        let p = get_default_vault_file_path();
        assert!(p.to_string_lossy().contains(".account_manager"));
        assert!(p.to_string_lossy().ends_with("accounts.vault"));
    }

    #[test]
    fn test_is_trusted_origin_blocks_external_and_allows_loopback() {
        assert!(is_trusted_origin("tauri://localhost"));
        assert!(is_trusted_origin("https://tauri.localhost"));
        assert!(is_trusted_origin("http://tauri.localhost"));
        assert!(is_trusted_origin("http://127.0.0.1:28888"));
        assert!(is_trusted_origin("http://localhost:5173"));
        assert!(is_trusted_origin("http://[::1]:28888"));

        assert!(!is_trusted_origin("https://evil.com"));
        assert!(!is_trusted_origin("http://127.0.0.1.evil.com"));
        assert!(!is_trusted_origin("http://localhost.attacker.org"));
        assert!(!is_trusted_origin("http://127.0.0.1:80@evil.com"));
        assert!(!is_trusted_origin("null"));
    }

    #[test]
    fn test_is_bearer_token_valid_constant_time() {
        let token = "abcdef0123456789";
        assert!(is_bearer_token_valid(
            Some("Bearer abcdef0123456789"),
            token
        ));
        assert!(is_bearer_token_valid(
            Some("bearer   abcdef0123456789  "),
            token
        ));
        assert!(!is_bearer_token_valid(None, token));
        assert!(!is_bearer_token_valid(
            Some("Basic abcdef0123456789"),
            token
        ));
        assert!(!is_bearer_token_valid(Some("Bearer wrong"), token));
        assert!(!is_bearer_token_valid(Some("Bearer "), token));
    }

    #[test]
    fn test_http_gateway_auth_cors_and_large_body_e2e() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let vault = Arc::new(Mutex::new(VaultManager::new()));
        let expected_token = get_or_init_gateway_token().to_string();

        let send_raw = |raw_req: String| -> String {
            let mut client = TcpStream::connect(addr).unwrap();
            client.write_all(raw_req.as_bytes()).unwrap();
            let mut out = Vec::new();
            let _ = client.read_to_end(&mut out);
            String::from_utf8_lossy(&out).to_string()
        };

        // Spawn a 3-request server loop
        let v_srv = Arc::clone(&vault);
        let srv_handle = thread::spawn(move || {
            for _ in 0..3 {
                if let Ok((stream, _)) = listener.accept() {
                    handle_client(stream, Arc::clone(&v_srv), None);
                }
            }
        });

        // 1. External origin -> 403 Forbidden (no CORS wildcard)
        let resp_403 = send_raw(
            "POST /api/get_vault_status HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://evil.com\r\nContent-Length: 2\r\n\r\n{}".to_string(),
        );
        assert!(resp_403.starts_with("HTTP/1.1 403"));
        assert!(!resp_403.contains("Access-Control-Allow-Origin: *"));

        // 2. Trusted origin without Bearer token -> 401 Unauthorized
        let resp_401 = send_raw(
            "POST /api/get_vault_status HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://localhost:5173\r\nContent-Length: 2\r\n\r\n{}".to_string(),
        );
        assert!(resp_401.starts_with("HTTP/1.1 401"));

        // 3. Trusted origin + valid Bearer + >8KB JSON payload -> 200 OK
        let large_pad = "x".repeat(12 * 1024);
        let large_body = format!("{{\"note\":\"{large_pad}\"}}");
        let resp_200 = send_raw(format!(
            "POST /api/get_vault_status HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://localhost:5173\r\nAuthorization: Bearer {expected_token}\r\nContent-Length: {}\r\n\r\n{large_body}",
            large_body.len()
        ));
        assert!(resp_200.starts_with("HTTP/1.1 200 OK"));
        assert!(resp_200.contains("Access-Control-Allow-Origin: http://localhost:5173"));
        assert!(resp_200.contains("\"is_unlocked\":false"));

        let _ = srv_handle.join();
    }
}
