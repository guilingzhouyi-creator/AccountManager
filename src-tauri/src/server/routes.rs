//! Module: Local HTTP Gateway API Route Handlers
//! File Path: src-tauri/src/server/routes.rs

use super::{
    clear_pending_oauth_url, emit_oauth_finished, get_agy_status_snapshot, get_pending_oauth_url,
    json_opt_str, lock_vault_or_500, notify_oauth_request, record_finished_oauth,
    send_error_response, send_json_response, SharedVault,
};
use crate::models::AccountEntity;
use crate::totp::get_current_totp;
use crate::{log_debug, log_error, log_info, log_warn};
use std::net::TcpStream;
use std::path::PathBuf;

pub(super) fn handle_api_request(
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
            match serde_json::from_value::<AccountEntity>(acc_val.clone()) {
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
            match serde_json::from_value::<AccountEntity>(acc_val.clone()) {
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
            match serde_json::from_value::<Vec<AccountEntity>>(records_val.clone()) {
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
            match serde_json::from_value::<Vec<AccountEntity>>(accounts_val.clone()) {
                Ok(accounts) => {
                    let Some(mut mgr) = lock_vault_or_500(stream, &vault) else {
                        return;
                    };
                    match mgr.batch_update_accounts(accounts) {
                        Ok(count) => send_json_response(stream, 200, &count),
                        Err(e) => send_error_response(stream, 400, &e.to_string()),
                    }
                }
                Err(e) => {
                    send_error_response(stream, 400, &format!("Invalid accounts payload: {e}"))
                }
            }
        }
        "/api/batch_set_account_group" => {
            let val: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
            let ids_val = val
                .get("account_ids")
                .or_else(|| val.get("accountIds"))
                .cloned()
                .unwrap_or(serde_json::Value::Array(Vec::new()));
            let group = val.get("group").and_then(|v| v.as_str()).unwrap_or("");
            let ids: Vec<String> = serde_json::from_value(ids_val).unwrap_or_default();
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
            match serde_json::from_value::<AccountEntity>(acc_val.clone()) {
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
                        Ok(res) => {
                            if res.ok && res.proxy_rebound {
                                if let Ok(mut mgr) = vault.lock() {
                                    let eff_url = res.effective_proxy_url.as_deref().unwrap_or("");
                                    let eff_node =
                                        res.effective_proxy_node.as_deref().unwrap_or("");
                                    let _ = mgr.bind_account_proxy_node(
                                        &acc.id,
                                        eff_url,
                                        eff_node,
                                        acc.node_locked,
                                    );
                                }
                            }
                            send_json_response(stream, 200, &res);
                        }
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
            let account_id = json_opt_str(&val, &["accountId", "account_id"]).unwrap_or("");
            log_info!(
                "[OAUTH] Isolated browser completed Agy Studio authentication: profile={}, has_account_id={}",
                profile,
                !account_id.is_empty()
            );
            record_finished_oauth(profile, account_id);
            clear_pending_oauth_url();
            if !account_id.is_empty() {
                if let Ok(mut mgr) = vault.lock() {
                    if let Ok(accounts) = mgr.list_accounts() {
                        if let Some(mut acc) = accounts.into_iter().find(|a| a.id == account_id) {
                            acc.oauth_authorized = true;
                            acc.oauth_authorized_at = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis() as i64)
                                .unwrap_or(0);
                            let _ = mgr.update_account(acc);
                        }
                    }
                }
            }
            emit_oauth_finished(profile, account_id);
            send_json_response(
                stream,
                200,
                &serde_json::json!({ "ok": true, "profile": profile, "account_id": account_id }),
            );
        }
        "/api/check_agy_status" => {
            send_json_response(stream, 200, &get_agy_status_snapshot());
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
