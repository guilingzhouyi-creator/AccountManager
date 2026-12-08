//! Module: Local Embedded OAuth HTTP Relay & IPC Daemon
//! File Path: src-tauri/src/server/mod.rs
//! Architecture Role: IPC Loopback Server & OAuth Interceptor Bridge
//! Dependencies & Triggers:
//!   - Spawns background thread listening on loopback TCP port (default 28888).
//!   - Coordinates pending/completed OAuth state between CLI shim, isolated browsers, and GUI.
//!
//! Exit Semantics & Design Rationale:
//!   - Modularized into `auth.rs` (gateway token & CORS), `routes.rs` (API dispatch), and `mod.rs` (TCP listener & static assets).

pub mod auth;
mod routes;
#[cfg(test)]
mod tests;

pub use auth::*;

use crate::vault::VaultManager;
use crate::{log_error, log_info, log_warn};
use auth::{cors_headers_for_current_request, ActiveConnGuard, ScopedOriginGuard};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

pub type SharedVault = Arc<Mutex<VaultManager>>;

static PENDING_OAUTH: OnceLock<Mutex<Option<String>>> = OnceLock::new();

#[derive(Default, Clone)]
struct FinishedOAuthState {
    timestamp_ms: u64,
    profile: String,
    account_id: String,
}

static LAST_FINISHED_OAUTH: OnceLock<Mutex<FinishedOAuthState>> = OnceLock::new();

#[cfg(feature = "desktop")]
static TAURI_APP: OnceLock<tauri::AppHandle> = OnceLock::new();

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

pub(super) fn record_finished_oauth(profile: &str, account_id: &str) {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let cell = LAST_FINISHED_OAUTH.get_or_init(|| Mutex::new(FinishedOAuthState::default()));
    if let Ok(mut lock) = cell.lock() {
        *lock = FinishedOAuthState {
            timestamp_ms: now_ms,
            profile: profile.to_string(),
            account_id: account_id.to_string(),
        };
    }
}

pub fn get_agy_status_snapshot() -> serde_json::Value {
    let is_running = crate::shim::is_agy_studio_running();
    let gw = get_runtime_gateway_info();
    let finished = LAST_FINISHED_OAUTH
        .get()
        .and_then(|m| m.lock().ok())
        .map(|g| g.clone())
        .unwrap_or_default();
    serde_json::json!({
        "agy_running": is_running,
        "backend_port": gw.port,
        "has_pending_oauth": get_pending_oauth_url().is_some(),
        "last_finished_at": finished.timestamp_ms,
        "last_finished_profile": finished.profile,
        "last_finished_account_id": finished.account_id
    })
}

#[cfg(feature = "desktop")]
pub fn set_tauri_app(app: tauri::AppHandle) {
    let _ = TAURI_APP.set(app);
}

#[allow(unused_variables)]
pub(super) fn emit_oauth_finished(profile: &str, account_id: &str) {
    #[cfg(feature = "desktop")]
    {
        if let Some(app) = TAURI_APP.get() {
            use tauri::Emitter;
            let _ = app.emit(
                "oauth-finished",
                serde_json::json!({ "profile": profile, "account_id": account_id }),
            );
        }
    }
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
                last_err = format!("Port {p} bind error: {e}");
            }
        }
    }

    let Some((listener, actual_port)) = bound_listener else {
        return Err(format!("Failed to bind local gateway server: {last_err}"));
    };

    ACTIVE_GATEWAY_PORT.store(actual_port, Ordering::Release);
    let gw_info = get_runtime_gateway_info();
    let gw_path = crate::paths::get_runtime_gateway_path();
    if let Some(parent) = gw_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json_str) = serde_json::to_string_pretty(&gw_info) {
        let _ = std::fs::write(&gw_path, json_str);
    }

    log_info!(
        "[SERVER] Local HTTP gateway started cleanly: http://127.0.0.1:{}",
        actual_port
    );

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

pub(super) fn handle_client(mut stream: TcpStream, vault: SharedVault, dist_dir: Option<&Path>) {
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
    let Some(first_line) = lines.next() else {
        return;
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

    if url_path.starts_with("/api/") {
        routes::handle_api_request(&mut stream, url_path, method, &body, vault);
        return;
    }

    if let Some(dir) = dist_dir {
        serve_static_file(&mut stream, url_path, dir);
    } else {
        send_json_response(
            &mut stream,
            200,
            &serde_json::json!({
                "service": "Account Manager Native Backend",
                "status": "running",
                "api_prefix": "/api"
            }),
        );
    }
}

pub(super) fn json_opt_str<'a>(val: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| val.get(*k).and_then(|v| v.as_str()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(super) fn lock_vault_or_500<'a>(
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

fn serve_static_file(stream: &mut TcpStream, path: &str, dist_dir: &Path) {
    let clean_path = path.trim_start_matches('/');
    let file_path = if clean_path.is_empty() {
        dist_dir.join("index.html")
    } else {
        let p = dist_dir.join(clean_path);
        if p.exists() && p.is_file() {
            p
        } else {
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

pub(super) fn send_json_response<T: serde::Serialize>(
    stream: &mut TcpStream,
    status: u16,
    data: &T,
) {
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

pub(super) fn send_error_response(stream: &mut TcpStream, status: u16, message: &str) {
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
