use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;

use crate::models::{GoogleAccount, TotpResult, VaultStatus};
use crate::totp::get_current_totp;
use crate::vault::VaultManager;
use crate::{log_debug, log_error, log_info, log_warn};

pub type AppState = Arc<Mutex<VaultManager>>;

#[tauri::command]
pub fn get_vault_status(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let mgr = state.lock().map_err(|e| e.to_string())?;
    Ok(mgr.get_status())
}

#[tauri::command]
pub fn get_default_vault_path() -> Result<String, String> {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(home).join(".google_account_manager");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("accounts.vault");
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn create_vault(
    state: State<'_, AppState>,
    path: String,
    password: String,
) -> Result<VaultStatus, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    let path_buf = PathBuf::from(&path);
    mgr.create_vault(&path_buf, &password)
        .map_err(|e| e.to_string())?;
    Ok(mgr.get_status())
}

#[tauri::command]
pub fn unlock_vault(
    state: State<'_, AppState>,
    path: String,
    password: String,
) -> Result<VaultStatus, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    let path_buf = PathBuf::from(&path);
    mgr.unlock_vault(&path_buf, &password)
        .map_err(|e| e.to_string())?;
    Ok(mgr.get_status())
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.lock_vault();
    Ok(mgr.get_status())
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Result<Vec<GoogleAccount>, String> {
    let mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.list_accounts().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_account(
    state: State<'_, AppState>,
    account: GoogleAccount,
) -> Result<GoogleAccount, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.create_account(account).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_account(
    state: State<'_, AppState>,
    account: GoogleAccount,
) -> Result<GoogleAccount, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.update_account(account).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_account(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.delete_account(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_totp(secret: String) -> Result<TotpResult, String> {
    get_current_totp(&secret).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn batch_import_accounts(
    state: State<'_, AppState>,
    records: Vec<GoogleAccount>,
) -> Result<usize, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.batch_import_accounts(records).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_accounts_text(
    state: State<'_, AppState>,
    account_type: String,
) -> Result<String, String> {
    let mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.export_accounts_text(&account_type).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_accounts_json(state: State<'_, AppState>) -> Result<String, String> {
    let mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.export_accounts_json().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_accounts_json(
    state: State<'_, AppState>,
    json_content: String,
) -> Result<usize, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.import_accounts_json(&json_content)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn launch_browser(
    account: GoogleAccount,
    data_dir: Option<String>,
    target_url: Option<String>,
) -> Result<crate::browser::LaunchResult, String> {
    let dir = match data_dir {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => {
            let home = std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_else(|_| ".".into());
            PathBuf::from(home).join(".google_account_manager")
        }
    };
    crate::browser::launch_account_browser_with_url(&account, &dir, target_url.as_deref())
}

#[tauri::command]
pub fn get_pending_oauth() -> Result<Option<String>, String> {
    Ok(crate::server::get_pending_oauth_url())
}

#[tauri::command]
pub fn clear_pending_oauth() -> Result<(), String> {
    crate::server::clear_pending_oauth_url();
    Ok(())
}

#[tauri::command]
pub fn submit_oauth_request(url: String) -> Result<(), String> {
    crate::server::set_pending_oauth_url(url);
    Ok(())
}

#[tauri::command]
pub fn log_from_frontend(level: String, message: String, context: Option<String>) -> Result<(), String> {
    let ctx = context.unwrap_or_else(|| "frontend".to_string());
    let full_msg = format!("[{}] {}", ctx, message);
    match level.to_lowercase().as_str() {
        "error" => log_error!("[FE] {}", full_msg),
        "warn" => log_warn!("[FE] {}", full_msg),
        "debug" => log_debug!("[FE] {}", full_msg),
        _ => log_info!("[FE] {}", full_msg),
    }
    Ok(())
}

#[tauri::command]
pub fn detect_proxy_environment(account_type: Option<String>) -> Result<crate::proxy::ProxyEnvironment, String> {
    Ok(crate::proxy::probe_proxy_environment(account_type.as_deref()))
}

#[tauri::command]
pub fn switch_clash_node(
    controller_port: u16,
    secret: Option<String>,
    group: String,
    node: String,
) -> Result<(), String> {
    crate::proxy::execute_switch_clash_node(controller_port, secret.as_deref(), &group, &node)
}

#[tauri::command]
pub fn bind_account_proxy_node(
    state: State<'_, AppState>,
    account_id: String,
    proxy_url: String,
    proxy_node: String,
    locked: bool,
) -> Result<GoogleAccount, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.bind_account_proxy_node(&account_id, &proxy_url, &proxy_node, locked)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_account_node_lock(
    state: State<'_, AppState>,
    account_id: String,
    locked: bool,
) -> Result<GoogleAccount, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.set_account_node_lock(&account_id, locked)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn register_url_shim() -> Result<String, String> {
    crate::shim::register_shim_protocol()
}

#[tauri::command]
pub fn unregister_url_shim() -> Result<String, String> {
    crate::shim::unregister_shim_protocol()
}

#[tauri::command]
pub fn check_agy_status() -> Result<serde_json::Value, String> {
    let is_running = crate::shim::is_process_running_windows("Antigravity Studio.exe");
    Ok(serde_json::json!({
        "agy_running": is_running,
        "backend_port": 28888,
        "has_pending_oauth": crate::server::get_pending_oauth_url().is_some()
    }))
}

#[tauri::command]
pub fn get_recent_logs(max_lines: Option<usize>) -> Result<Vec<String>, String> {
    let lines = max_lines.unwrap_or(200);
    Ok(crate::logger::read_recent_logs(lines))
}

#[tauri::command]
pub fn clear_logs() -> Result<(), String> {
    crate::logger::clear_all_logs()
}

#[tauri::command]
pub fn open_logs_dir() -> Result<(), String> {
    crate::logger::open_log_directory()
}

#[tauri::command]
pub fn get_log_stats() -> Result<serde_json::Value, String> {
    let path = crate::logger::default_log_path();
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(serde_json::json!({
        "path": path.to_string_lossy(),
        "size_bytes": size,
        "size_mb": format!("{:.2} MB", size as f64 / (1024.0 * 1024.0)),
        "exists": path.exists()
    }))
}
