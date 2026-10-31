use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::State;

use crate::models::{GoogleAccount, TotpResult, VaultStatus};
use crate::totp::get_current_totp;
use crate::vault::VaultManager;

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
    crate::browser::launch_account_browser(&account, &dir)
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
