//! Module: Tauri IPC Command Dispatcher
//! File Path: src-tauri/src/commands.rs
//! Architecture Role: Presentation-to-Core Bridge / Tauri IPC Interface
//! Dependencies & Triggers:
//!   - Invoked directly by Vue 3 frontend via `@tauri-apps/api/core::invoke`.
//!   - Delegates to `vault`, `crypto`, `proxy`, `browser`, `dialog`, `logger`, `version`.
//!
//! Responsibilities:
//!   - Validate incoming IPC arguments from the frontend UI.
//!   - Manage thread-safe access to application state (`AppState = Arc<Mutex<VaultManager>>`).
//!   - Provide file picker, vault management, TOTP, proxy detection, and diagnostic endpoints.
//!
//! Exit Semantics & Design Rationale:
//!   - Every command returns `Result<T, String>` to conform to Tauri IPC serialization contract.
//!   - Errors are stringified cleanly without exposing raw system pointers or unredacted keys.
//!   - Human-Recoverable Operations Protocol:
//!     - State Poisoning: Returns explicit mutex lock error messages rather than panicking.
//!   - Agent Quick Reference:
//!     - Key entrypoints: `get_vault_status`, `unlock_vault`, `save_vault`, `export_diagnostic_file`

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
    let path = crate::paths::get_default_vault_path_buf();
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn pick_vault_file(initial_dir: Option<String>) -> Result<Option<String>, String> {
    Ok(crate::dialog::pick_vault_file_dialog(
        initial_dir.as_deref(),
    ))
}

#[tauri::command]
pub fn save_vault_file(
    default_name: Option<String>,
    initial_dir: Option<String>,
) -> Result<Option<String>, String> {
    Ok(crate::dialog::save_vault_file_dialog(
        default_name.as_deref(),
        initial_dir.as_deref(),
    ))
}

#[tauri::command]
pub fn get_vault_metadata(path: String) -> Result<crate::dialog::VaultFileMetadata, String> {
    Ok(crate::dialog::get_vault_file_metadata(&path))
}

#[tauri::command]
pub fn reveal_vault_in_explorer(path: String) -> Result<(), String> {
    crate::dialog::reveal_in_explorer(&path)
}

#[tauri::command]
pub fn list_discovered_vault_files() -> Result<Vec<crate::dialog::VaultFileMetadata>, String> {
    Ok(crate::dialog::discover_vault_files())
}

#[tauri::command]
pub fn create_vault(
    state: State<'_, AppState>,
    path: String,
    password: String,
) -> Result<VaultStatus, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    let path_buf = crate::dialog::resolve_vault_path(&path);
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
    let path_buf = crate::dialog::resolve_vault_path(&path);
    mgr.unlock_vault(&path_buf, &password)
        .map_err(|e| e.to_string())?;
    Ok(mgr.get_status())
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> Result<VaultStatus, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.lock_vault();
    crate::browser::scrub_inactive_profile_credentials(&crate::paths::get_app_home_dir());
    Ok(mgr.get_status())
}

#[tauri::command]
pub fn change_vault_password(
    state: State<'_, AppState>,
    current_password: String,
    new_password: String,
) -> Result<(), String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.change_master_password(&current_password, &new_password)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_http_bridge_info() -> Result<crate::server::RuntimeGatewayInfo, String> {
    Ok(crate::server::get_runtime_gateway_info())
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
    mgr.batch_import_accounts(records)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn batch_update_accounts(
    state: State<'_, AppState>,
    accounts: Vec<GoogleAccount>,
) -> Result<usize, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.batch_update_accounts(accounts)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn batch_set_account_group(
    state: State<'_, AppState>,
    account_ids: Vec<String>,
    group: String,
) -> Result<usize, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.batch_set_account_group(&account_ids, &group)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn rename_account_group(
    state: State<'_, AppState>,
    old_group: String,
    new_group: String,
) -> Result<usize, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.rename_account_group(&old_group, &new_group)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_account_group(state: State<'_, AppState>, group: String) -> Result<usize, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.delete_account_group(&group).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_group(state: State<'_, AppState>, group: String) -> Result<Vec<String>, String> {
    let mut mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.create_group(&group).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_groups(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.list_groups().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_accounts_text(
    state: State<'_, AppState>,
    account_type: String,
) -> Result<String, String> {
    let mgr = state.lock().map_err(|e| e.to_string())?;
    mgr.export_accounts_text(&account_type)
        .map_err(|e| e.to_string())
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
    state: State<'_, AppState>,
    account: GoogleAccount,
    data_dir: Option<String>,
    target_url: Option<String>,
    sync_host_passwords: Option<bool>,
) -> Result<crate::browser::LaunchResult, String> {
    let dir = match data_dir {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => crate::paths::get_app_home_dir(),
    };
    let res = crate::browser::launch_account_browser_with_options(
        &account,
        &dir,
        target_url.as_deref(),
        sync_host_passwords.unwrap_or(true),
    )?;
    if res.ok && res.proxy_rebound {
        if let Ok(mut mgr) = state.lock() {
            let eff_url = res.effective_proxy_url.as_deref().unwrap_or("");
            let eff_node = res.effective_proxy_node.as_deref().unwrap_or("");
            let _ =
                mgr.bind_account_proxy_node(&account.id, eff_url, eff_node, account.node_locked);
        }
    }
    Ok(res)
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
pub fn log_from_frontend(
    level: String,
    message: String,
    context: Option<String>,
) -> Result<(), String> {
    let ctx = context.unwrap_or_else(|| "frontend".to_string());
    let full_msg = format!("[{ctx}] {message}");
    match level.to_lowercase().as_str() {
        "error" => log_error!("[FE] {full_msg}"),
        "warn" => log_warn!("[FE] {full_msg}"),
        "debug" => log_debug!("[FE] {full_msg}"),
        _ => log_info!("[FE] {full_msg}"),
    }
    Ok(())
}

#[tauri::command]
pub fn detect_proxy_environment(
    account_type: Option<String>,
) -> Result<crate::proxy::ProxyEnvironment, String> {
    Ok(crate::proxy::probe_proxy_environment(
        account_type.as_deref(),
    ))
}

#[tauri::command]
pub fn resolve_geo_preview(
    proxy_node: Option<String>,
    proxy_url: Option<String>,
    probe_online: Option<bool>,
) -> Result<crate::browser::geo::GeoProfile, String> {
    Ok(crate::browser::geo::preview_geo_profile(
        proxy_node.as_deref().unwrap_or(""),
        proxy_url.as_deref().unwrap_or(""),
        probe_online.unwrap_or(false),
    ))
}

#[tauri::command]
pub fn switch_clash_node(
    controller_port: Option<u16>,
    secret: Option<String>,
    group: Option<String>,
    node: String,
) -> Result<(), String> {
    crate::proxy::execute_switch_clash_node(
        controller_port,
        secret.as_deref(),
        group.as_deref(),
        &node,
    )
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
    let updated = mgr
        .bind_account_proxy_node(&account_id, &proxy_url, &proxy_node, locked)
        .map_err(|e| e.to_string())?;

    // 自动联动并将 Clash 策略组切换映射到选定的目标节点
    if !proxy_node.trim().is_empty() {
        let _ = crate::proxy::execute_switch_clash_node_auto(&proxy_node);
    }

    Ok(updated)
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
    crate::shim::backup_and_set_as_default_browser()
}

#[tauri::command]
pub fn unregister_url_shim() -> Result<String, String> {
    crate::shim::restore_default_browser()
}

#[tauri::command]
pub fn check_agy_status() -> Result<serde_json::Value, String> {
    Ok(crate::server::get_agy_status_snapshot())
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
pub fn get_log_stats() -> Result<crate::logger::LogStatsSnapshot, String> {
    Ok(crate::logger::get_log_stats_snapshot())
}

#[tauri::command]
pub fn maintain_logs() -> Result<crate::logger::LogMaintenanceReport, String> {
    crate::logger::run_log_maintenance()
}

#[cfg(feature = "diagnostics")]
#[tauri::command]
pub fn export_diagnostic_report() -> Result<String, String> {
    Ok(crate::logger::generate_diagnostic_report())
}

#[cfg(feature = "diagnostics")]
#[tauri::command]
pub fn export_diagnostic_file(target_path: Option<String>) -> Result<String, String> {
    let path =
        crate::logger::export_diagnostic_bundle_file(target_path.map(std::path::PathBuf::from))?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn get_crash_log() -> Result<Option<String>, String> {
    Ok(crate::logger::read_crash_log())
}

#[tauri::command]
pub fn clear_crash_log() -> Result<(), String> {
    crate::logger::remove_crash_log_file()
}

#[tauri::command]
pub fn get_log_level() -> Result<String, String> {
    Ok(crate::logger::get_min_log_level()
        .to_level_name()
        .to_string())
}

#[tauri::command]
pub fn set_log_level(level: String) -> Result<(), String> {
    let lvl = crate::logger::LogLevel::parse(&level);
    crate::logger::set_min_log_level(lvl);
    Ok(())
}

#[tauri::command]
pub fn get_app_version_info() -> Result<crate::version::AppVersionInfo, String> {
    Ok(crate::version::get_version_info())
}

#[cfg(feature = "diagnostics")]
#[tauri::command]
pub fn get_agent_diagnostics() -> Result<crate::logger::AgentDiagnosticReport, String> {
    Ok(crate::logger::generate_agent_diagnostic_json())
}

#[tauri::command]
pub fn get_recent_events(
    max_events: Option<usize>,
) -> Result<Vec<crate::logger::LogEventRecord>, String> {
    Ok(crate::logger::read_recent_events(max_events.unwrap_or(200)))
}
