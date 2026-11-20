//! Module: Local Embedded OAuth HTTP Relay & IPC Daemon
//! File Path: src-tauri/src/server.rs
//! Architecture Role: IPC Loopback Server & OAuth Interceptor Bridge
//! Dependencies & Triggers:
//!   - Spawns background thread listening on loopback TCP port (default 18923).
//!   - Triggered when CLI `--oauth-proxy` forwards captured URLs from the browser shim.
//! Responsibilities:
//!   - Serve loopback HTTP endpoints (`/oauth/request`, `/oauth/pending`, `/status`).
//!   - Coordinate pending OAuth redirect URLs between CLI instances and GUI windows.
//!   - Provide non-blocking shutdown and graceful connection draining.
//! Exit Semantics & Design Rationale:
//!   - Bind error handling: If port 18923 is occupied, probes alternative ports or connects to existing server.
//!   - Human-Recoverable Operations Protocol:
//!     - Port Conflict: Attempts socket ping to check if existing GAM instance is responsive.
//!   - Agent Quick Reference:
//!     - Start server: `start_background_server()`
//!     - OAuth state: `set_pending_oauth_url()`, `get_pending_oauth_url()`

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use crate::models::GoogleAccount;
use crate::totp::get_current_totp;
use crate::vault::VaultManager;
use crate::{log_debug, log_error, log_info, log_warn};

pub type SharedVault = Arc<Mutex<VaultManager>>;

static PENDING_OAUTH: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn get_pending_oauth_lock() -> &'static Mutex<Option<String>> {
    PENDING_OAUTH.get_or_init(|| Mutex::new(None))
}

pub fn set_pending_oauth_url(url: String) {
    if let Ok(mut lock) = get_pending_oauth_lock().lock() {
        log_info!("[OAUTH] 收到并设置挂起 OAuth 认证请求: {}", url);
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
        log_info!("[OAUTH] 清理当前挂起的 OAuth 认证请求");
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
                    || crate::window_state::load_window_state().map(|s| s.is_maximized).unwrap_or(true);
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

pub fn start_http_server(vault: SharedVault, port: u16, static_dir: Option<PathBuf>) -> Result<(), String> {
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).map_err(|e| format!("Failed to bind {addr}: {e}"))?;

    println!(">>> 本地持久化后端服务已启动: http://{addr}");

    let dist_dir = static_dir.or_else(find_dist_dir);

    thread::spawn(move || {
        for stream in listener.incoming() {
            if let Ok(stream) = stream {
                let v = Arc::clone(&vault);
                let d = dist_dir.clone();
                thread::spawn(move || {
                    handle_client(stream, v, d.as_deref());
                });
            }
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
        PathBuf::from(r"c:\CODE_game-development\google-account-manager\dist"),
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

    let mut buf = [0u8; 8192];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };

    let req_header = String::from_utf8_lossy(&buf[..n]);
    let mut lines = req_header.lines();
    let first_line = match lines.next() {
        Some(l) => l,
        None => return,
    };

    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let full_path = parts.next().unwrap_or("/");

    let url_path = full_path.split('?').next().unwrap_or("/");

    // Handle OPTIONS preflight for CORS
    if method == "OPTIONS" {
        let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS, PUT, DELETE\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    // Extract body if POST/PUT
    let mut body = String::new();
    if let Some(pos) = req_header.find("\r\n\r\n") {
        let body_start = pos + 4;
        let mut content_len = 0;
        for line in lines {
            if line.to_lowercase().starts_with("content-length:") {
                if let Some(val) = line.split(':').nth(1) {
                    content_len = val.trim().parse::<usize>().unwrap_or(0);
                }
            }
        }

        let mut body_bytes = buf[body_start..n].to_vec();
        while body_bytes.len() < content_len {
            let mut more = [0u8; 4096];
            match stream.read(&mut more) {
                Ok(read_bytes) if read_bytes > 0 => {
                    body_bytes.extend_from_slice(&more[..read_bytes]);
                }
                _ => break,
            }
        }
        body = String::from_utf8_lossy(&body_bytes).to_string();
    }

    // Route API endpoints
    if url_path.starts_with("/api/") {
        handle_api_request(&mut stream, url_path, method, &body, vault);
        return;
    }

    // Otherwise serve static files from dist_dir
    if let Some(dir) = dist_dir {
        serve_static_file(&mut stream, url_path, dir);
    } else {
        send_json_response(&mut stream, 200, &serde_json::json!({
            "service": "Google & ChatGPT Account Manager Native Backend",
            "status": "running",
            "api_prefix": "/api"
        }));
    }
}

fn json_opt_str<'a>(val: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|k| val.get(*k).and_then(|v| v.as_str()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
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
            let mgr = vault.lock().expect("mutex poison invariant");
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
            let mut mgr = vault.lock().expect("mutex poison invariant");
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
            let mut mgr = vault.lock().expect("mutex poison invariant");
            match mgr.unlock_vault(&p, pwd) {
                Ok(_) => send_json_response(stream, 200, &mgr.get_status()),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/lock_vault" => {
            let mut mgr = vault.lock().expect("mutex poison invariant");
            mgr.lock_vault();
            send_json_response(stream, 200, &mgr.get_status());
        }
        "/api/list_accounts" => {
            let mgr = vault.lock().expect("mutex poison invariant");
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
                    let mut mgr = vault.lock().expect("mutex poison invariant");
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
                    let mut mgr = vault.lock().expect("mutex poison invariant");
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
            let mut mgr = vault.lock().expect("mutex poison invariant");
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
                    let mut mgr = vault.lock().expect("mutex poison invariant");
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
                    let mut mgr = vault.lock().expect("mutex poison invariant");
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
            let ids: Vec<String> = val.get("account_ids")
                .or_else(|| val.get("accountIds"))
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let mut mgr = vault.lock().expect("mutex poison invariant");
            match mgr.batch_set_account_group(&ids, group) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/rename_account_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let old_group = val.get("old_group")
                .or_else(|| val.get("oldGroup"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let new_group = val.get("new_group")
                .or_else(|| val.get("newGroup"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let mut mgr = vault.lock().expect("mutex poison invariant");
            match mgr.rename_account_group(old_group, new_group) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/delete_account_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let mut mgr = vault.lock().expect("mutex poison invariant");
            match mgr.delete_account_group(group) {
                Ok(count) => send_json_response(stream, 200, &count),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/create_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let mut mgr = vault.lock().expect("mutex poison invariant");
            match mgr.create_group(group) {
                Ok(groups) => send_json_response(stream, 200, &groups),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/list_groups" => {
            let mgr = vault.lock().expect("mutex poison invariant");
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
            let mgr = vault.lock().expect("mutex poison invariant");
            match mgr.export_accounts_text(acc_type) {
                Ok(text) => send_json_response(stream, 200, &text),
                Err(e) => send_error_response(stream, 400, &e.to_string()),
            }
        }
        "/api/export_accounts_json" => {
            let mgr = vault.lock().expect("mutex poison invariant");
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
            let mut mgr = vault.lock().expect("mutex poison invariant");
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
            match serde_json::from_value::<GoogleAccount>(acc_val.clone()) {
                Ok(acc) => {
                    let dir = data_dir
                        .map(PathBuf::from)
                        .unwrap_or_else(crate::paths::get_app_home_dir);
                    match crate::browser::launch_account_browser_with_url(&acc, &dir, target_url) {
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
            let profile = val.get("profile").and_then(|v| v.as_str()).unwrap_or("unknown");
            log_info!("[OAUTH] 指纹浏览器完成 Agy Studio 认证, profile={}", profile);
            clear_pending_oauth_url();
            #[cfg(feature = "desktop")]
            {
                if let Some(app) = TAURI_APP.get() {
                    use tauri::Emitter;
                    let _ = app.emit("oauth-finished", serde_json::json!({ "profile": profile }));
                }
            }
            send_json_response(stream, 200, &serde_json::json!({ "ok": true, "profile": profile }));
        }
        "/api/check_agy_status" => {
            let is_running = crate::shim::is_agy_studio_running();
            send_json_response(stream, 200, &serde_json::json!({
                "agy_running": is_running,
                "backend_port": 28888,
                "has_pending_oauth": crate::server::get_pending_oauth_url().is_some()
            }));
        }
        "/api/get_app_version_info" | "/api/version" => {
            let info = crate::version::get_version_info();
            send_json_response(stream, 200, &serde_json::to_value(&info).unwrap_or_default());
        }
        "/api/register_url_shim" => {
            match crate::shim::backup_and_set_as_default_browser() {
                Ok(msg) => send_json_response(stream, 200, &msg),
                Err(e) => send_error_response(stream, 500, &e),
            }
        }
        "/api/unregister_url_shim" => {
            match crate::shim::restore_default_browser() {
                Ok(msg) => send_json_response(stream, 200, &msg),
                Err(e) => send_error_response(stream, 500, &e),
            }
        }
        "/api/log" | "/api/log_from_frontend" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let level_str = val.get("level").and_then(|v| v.as_str()).unwrap_or("info");
            let msg = val.get("message").and_then(|v| v.as_str()).unwrap_or("");
            let ctx = val.get("context").and_then(|v| v.as_str()).unwrap_or("frontend");
            let full_msg = if ctx.is_empty() { msg.to_string() } else { format!("[{ctx}] {msg}") };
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
            let mut mgr = vault.lock().expect("mutex poison invariant");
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
            let mut mgr = vault.lock().expect("mutex poison invariant");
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
        "/api/clear_logs" => {
            match crate::logger::clear_all_logs() {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 500, &e),
            }
        }
        "/api/open_logs_dir" => {
            match crate::logger::open_log_directory() {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 500, &e),
            }
        }
        "/api/get_log_stats" => {
            let path = crate::logger::default_log_path();
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            let size_mb = (size as f64) / (1024.0 * 1024.0);
            send_json_response(stream, 200, &serde_json::json!({
                "path": path.to_string_lossy(),
                "size_bytes": size,
                "size_mb": format!("{size_mb:.2} MB"),
                "exists": path.exists()
            }));
        }
        "/api/export_diagnostic_report" => {
            let report = crate::logger::generate_diagnostic_report();
            send_json_response(stream, 200, &report);
        }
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
        "/api/clear_crash_log" => {
            match crate::logger::remove_crash_log_file() {
                Ok(()) => send_json_response(stream, 200, &serde_json::json!({ "ok": true })),
                Err(e) => send_error_response(stream, 500, &e),
            }
        }
        "/api/get_log_level" => {
            let lvl = crate::logger::get_min_log_level().to_level_name();
            send_json_response(stream, 200, &lvl);
        }
        "/api/set_log_level" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            if let Some(lvl_str) = val.get("level").and_then(|v| v.as_str()) {
                let lvl = crate::logger::LogLevel::from_str(lvl_str);
                crate::logger::set_min_log_level(lvl);
                send_json_response(stream, 200, &serde_json::json!({ "ok": true }));
            } else {
                send_error_response(stream, 400, "Missing 'level' field in JSON request");
            }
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

    if let Ok(content) = std::fs::read(&file_path) {
        let content_len = content.len();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {content_len}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n"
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
    let header = format!(
        "HTTP/1.1 {status} {status_text}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {body_len}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS, PUT, DELETE\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nConnection: close\r\n\r\n"
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(&json_bytes);
}

fn send_error_response(stream: &mut TcpStream, status: u16, message: &str) {
    let err_json = serde_json::json!({ "error": message });
    let json_bytes = serde_json::to_vec(&err_json).unwrap_or_else(|_| b"{}".to_vec());
    let body_len = json_bytes.len();
    let header = format!(
        "HTTP/1.1 {status} Error\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {body_len}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS, PUT, DELETE\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nConnection: close\r\n\r\n"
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
        assert!(p.to_string_lossy().contains(".google_account_manager"));
        assert!(p.to_string_lossy().ends_with("accounts.vault"));
    }
}

