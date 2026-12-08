//! Module: Windows Registry URL Shim & Browser Handler
//! File Path: src-tauri/src/shim/windows.rs
//! Architecture Role: Windows HKCU Browser Takeover & Restoration

use super::{check_and_recover_stale_hijack, get_hijack_state_file, BrowserHijackState};
use std::collections::HashMap;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

pub fn is_process_running_windows(target_name: &str) -> bool {
    let target_lower = target_name.to_lowercase();
    crate::proxy::get_running_process_names()
        .into_iter()
        .any(|p| p.to_lowercase() == target_lower)
}

pub fn register_shim_protocol_windows() -> Result<String, String> {
    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe_path.to_string_lossy().to_string();
    let shim_target = format!(r#""{}" shim "%1""#, exe_str);
    let icon_target = format!(r#""{}",0"#, exe_str);

    crate::log_info!(
        "[SHIM] Registering URL protocol handler and browser capabilities: exe={}",
        exe_str
    );

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 1. HKCU\Software\Classes\AccountManager.Url
    let (url_key, _) = hkcu
        .create_subkey(r#"Software\Classes\AccountManager.Url"#)
        .map_err(|e| format!("创建 AccountManager.Url 失败: {}", e))?;
    url_key
        .set_value("", &"Account Manager URL Handler")
        .map_err(|e| format!("设置 FriendlyName 失败: {}", e))?;

    // 2. HKCU\Software\Classes\AccountManager.Url\shell\open\command
    let (cmd_key, _) = hkcu
        .create_subkey(r#"Software\Classes\AccountManager.Url\shell\open\command"#)
        .map_err(|e| format!("创建 shell open command 失败: {}", e))?;
    cmd_key
        .set_value("", &shim_target)
        .map_err(|e| format!("设置 command 失败: {}", e))?;

    // 3. HKCU\Software\Clients\StartMenuInternet\AccountManager
    let (app_key, _) = hkcu
        .create_subkey(r#"Software\Clients\StartMenuInternet\AccountManager"#)
        .map_err(|e| format!("创建 StartMenuInternet 键失败: {}", e))?;
    app_key
        .set_value("", &"Account Manager")
        .map_err(|e| format!("设置应用名称失败: {}", e))?;

    // 4. DefaultIcon
    let (icon_key, _) = hkcu
        .create_subkey(r#"Software\Clients\StartMenuInternet\AccountManager\DefaultIcon"#)
        .map_err(|e| format!("创建 DefaultIcon 失败: {}", e))?;
    icon_key
        .set_value("", &icon_target)
        .map_err(|e| format!("设置 DefaultIcon 失败: {}", e))?;

    // 5. StartMenuInternet shell open command
    let (app_cmd_key, _) = hkcu
        .create_subkey(r#"Software\Clients\StartMenuInternet\AccountManager\shell\open\command"#)
        .map_err(|e| format!("创建 App Command 失败: {}", e))?;
    app_cmd_key
        .set_value("", &shim_target)
        .map_err(|e| format!("设置 App Command 失败: {}", e))?;

    // 6. Capabilities
    let (cap_key, _) = hkcu
        .create_subkey(r#"Software\Clients\StartMenuInternet\AccountManager\Capabilities"#)
        .map_err(|e| format!("创建 Capabilities 失败: {}", e))?;
    cap_key
        .set_value("ApplicationDescription", &"Account Manager OAuth Shim")
        .map_err(|e| format!("设置 Description 失败: {}", e))?;
    cap_key
        .set_value("ApplicationName", &"AccountManager")
        .map_err(|e| format!("设置 AppName 失败: {}", e))?;

    // 7. URLAssociations (http / https)
    let (url_assoc_key, _) = hkcu
        .create_subkey(
            r#"Software\Clients\StartMenuInternet\AccountManager\Capabilities\URLAssociations"#,
        )
        .map_err(|e| format!("创建 URLAssociations 失败: {}", e))?;
    url_assoc_key
        .set_value("http", &"AccountManager.Url")
        .map_err(|e| format!("设置 http 关联失败: {}", e))?;
    url_assoc_key
        .set_value("https", &"AccountManager.Url")
        .map_err(|e| format!("设置 https 关联失败: {}", e))?;

    // 8. RegisteredApplications
    let (reg_apps_key, _) = hkcu
        .create_subkey(r#"Software\RegisteredApplications"#)
        .map_err(|e| format!("创建 RegisteredApplications 失败: {}", e))?;
    reg_apps_key
        .set_value(
            "AccountManager",
            &r#"Software\Clients\StartMenuInternet\AccountManager\Capabilities"#,
        )
        .map_err(|e| format!("注册应用 Capabilities 失败: {}", e))?;

    crate::log_info!(
        "[SHIM] Registered URL protocol handler and browser capabilities: {}",
        exe_str
    );
    Ok("URL 分发器已成功在当前用户注册表中激活".to_string())
}

pub fn unregister_shim_protocol_windows() -> Result<String, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let _ = hkcu.delete_subkey_all(r#"Software\Classes\AccountManager.Url"#);
    let _ = hkcu.delete_subkey_all(r#"Software\Clients\StartMenuInternet\AccountManager"#);
    let _ = hkcu.delete_subkey_all(r#"Software\Classes\GoogleAccountManager.Url"#);
    let _ = hkcu.delete_subkey_all(r#"Software\Clients\StartMenuInternet\GoogleAccountManager"#);
    if let Ok(reg_apps_key) =
        hkcu.open_subkey_with_flags(r#"Software\RegisteredApplications"#, KEY_SET_VALUE)
    {
        let _ = reg_apps_key.delete_value("AccountManager");
        let _ = reg_apps_key.delete_value("GoogleAccountManager");
    }

    crate::log_info!("[SHIM] Unregistered URL handler registry keys");
    Ok("已成功从注册表移除 URL 分发器".to_string())
}

pub fn backup_and_set_as_default_browser_windows() -> Result<String, String> {
    let _ = check_and_recover_stale_hijack();
    let _ = register_shim_protocol_windows();

    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe_path.to_string_lossy().to_string();
    let shim_target = format!(r#""{}" shim "%1""#, exe_str);

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 读取 Windows 当前生效的 UserChoice ProgId (http 与 https)
    let mut progids = Vec::new();
    for proto in &["http", "https"] {
        let key_path = format!(
            r#"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{}\UserChoice"#,
            proto
        );
        if let Ok(key) = hkcu.open_subkey(&key_path) {
            if let Ok(progid) = key.get_value::<String, _>("ProgId") {
                let trimmed = progid.trim().to_string();
                if !trimmed.is_empty() && !progids.contains(&trimmed) {
                    progids.push(trimmed);
                }
            }
        }
    }

    let edge_progid = "MSEdgeHTM".to_string();
    if !progids.contains(&edge_progid) {
        progids.push(edge_progid);
    }

    let mut previous_commands = HashMap::new();
    let mut successfully_hijacked = Vec::new();

    for progid in &progids {
        let subkey_path = format!(r#"Software\Classes\{}\shell\open\command"#, progid);

        if let Ok(existing_key) = hkcu.open_subkey(&subkey_path) {
            if let Ok(val) = existing_key.get_value::<String, _>("") {
                if !val.contains("AccountManager")
                    && !val.contains("Account-Manager")
                    && !val.contains("GoogleAccountManager")
                    && !val.contains("Google-Account-Manager")
                {
                    previous_commands.insert(progid.clone(), val);
                }
            }
        }

        match hkcu.create_subkey(&subkey_path) {
            Ok((cmd_key, _)) => {
                if let Err(e) = cmd_key.set_value("", &shim_target) {
                    crate::log_warn!(
                        "[SHIM] Failed to set takeover command for ProgId [{}]: {}",
                        progid,
                        e
                    );
                } else {
                    crate::log_info!(
                        "[SHIM] Redirected ProgId [{}] URL dispatch to: {}",
                        progid,
                        shim_target
                    );
                    successfully_hijacked.push(progid.clone());
                }
            }
            Err(e) => {
                crate::log_warn!(
                    "[SHIM] Failed to create registry key for ProgId [{}]: {}",
                    progid,
                    e
                );
            }
        }
    }

    let state = BrowserHijackState {
        hijacked_progids: successfully_hijacked.clone(),
        previous_commands,
        registered_protocol: true,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };

    let state_path = get_hijack_state_file();
    if let Some(parent) = state_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json_str) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(&state_path, json_str);
    }

    let msg = format!(
        "✅ 成功将本程序注册为 Windows 默认浏览器 URL 调度器 (接管: {:?})",
        successfully_hijacked
    );
    crate::log_info!(
        "[SHIM] Registered default browser URL dispatcher on Windows (progids={:?})",
        successfully_hijacked
    );
    Ok(msg)
}

pub fn restore_default_browser_windows() -> Result<String, String> {
    crate::log_info!("[SHIM] Restoring Windows default browser settings (Microsoft Edge)");

    let state_path = get_hijack_state_file();
    let mut progids_to_clean = vec!["MSEdgeHTM".to_string()];
    let mut previous_commands = HashMap::new();

    if state_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&state_path) {
            if let Ok(state) = serde_json::from_str::<BrowserHijackState>(&content) {
                for p in state.hijacked_progids {
                    if !progids_to_clean.contains(&p) {
                        progids_to_clean.push(p);
                    }
                }
                previous_commands = state.previous_commands;
            }
        }
        let _ = std::fs::remove_file(&state_path);
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    for progid in progids_to_clean {
        let prog_class_path = format!(r#"Software\Classes\{}"#, progid);
        if let Some(prev_cmd) = previous_commands.get(&progid) {
            let cmd_path = format!(r#"Software\Classes\{}\shell\open\command"#, progid);
            if let Ok((cmd_key, _)) = hkcu.create_subkey(&cmd_path) {
                let _ = cmd_key.set_value("", prev_cmd);
                crate::log_info!(
                    "[SHIM] Restored ProgId [{}] previous command: {}",
                    progid,
                    prev_cmd
                );
            }
        } else {
            let _ = hkcu.delete_subkey_all(&prog_class_path);
            crate::log_info!(
                "[SHIM] Removed HKCU override for ProgId [{}]; reverted to system default (Microsoft Edge)",
                progid
            );
        }
    }

    let _ = unregister_shim_protocol_windows();

    crate::log_info!("[SHIM] Windows default browser restored to Microsoft Edge");
    Ok("Windows 默认浏览器已成功还原为 Microsoft Edge".to_string())
}

pub fn find_real_browser_command_windows(url: &str) -> Option<(String, Vec<String>)> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    // 1. 优先定位系统自带原生 Microsoft Edge 的标准可执行文件路径
    if let Some(p) = crate::browser::detector::find_windows_app_path_exe("msedge.exe") {
        return Some((p.to_string_lossy().to_string(), vec![url.to_string()]));
    }

    // 2. 检查常见 Microsoft Edge 安装目录
    let prog_files_x86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r#"C:\Program Files (x86)"#.into());
    let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r#"C:\Program Files"#.into());
    let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();

    let edge_candidates = [
        format!(
            r#"{}\Microsoft\Edge\Application\msedge.exe"#,
            prog_files_x86
        ),
        format!(r#"{}\Microsoft\Edge\Application\msedge.exe"#, prog_files),
        format!(
            r#"{}\Microsoft\Edge\Application\msedge.exe"#,
            local_app_data
        ),
    ];

    for cand in &edge_candidates {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return Some((cand.clone(), vec![url.to_string()]));
        }
    }

    // 3. 次优检查 Google Chrome
    if let Some(p) = crate::browser::detector::find_windows_app_path_exe("chrome.exe") {
        return Some((p.to_string_lossy().to_string(), vec![url.to_string()]));
    }

    let chrome_candidates = [
        format!(r#"{}\Google\Chrome\Application\chrome.exe"#, prog_files),
        format!(r#"{}\Google\Chrome\Application\chrome.exe"#, prog_files_x86),
        format!(r#"{}\Google\Chrome\Application\chrome.exe"#, local_app_data),
    ];

    for cand in &chrome_candidates {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return Some((cand.clone(), vec![url.to_string()]));
        }
    }

    // 4. 从 HKLM 注册表提取系统级原生注册的 Edge 命令行
    if let Ok(edge_cmd_key) = hklm.open_subkey(r#"Software\Classes\MSEdgeHTM\shell\open\command"#) {
        if let Ok(raw_cmd) = edge_cmd_key.get_value::<String, _>("") {
            if let Some(first_quote) = raw_cmd.find('"') {
                if let Some(second_quote) = raw_cmd[first_quote + 1..].find('"') {
                    let extracted = &raw_cmd[first_quote + 1..first_quote + 1 + second_quote];
                    if PathBuf::from(extracted).is_file() {
                        return Some((extracted.to_string(), vec![url.to_string()]));
                    }
                }
            }
        }
    }

    None
}
