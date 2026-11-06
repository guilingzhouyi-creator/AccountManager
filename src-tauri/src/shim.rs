//! Module: System Default Browser Shim & URL Protocol Interceptor
//! File Path: src-tauri/src/shim.rs
//! Architecture Role: OS Integration & OAuth URL Relay Interceptor
//! Dependencies & Triggers:
//!   - Interacts with Windows Registry (`winreg`) / macOS `defaultbrowser` / Linux `xdg-settings`.
//!   - Triggered during OAuth capture workflows when Antigravity Studio initiates authentication.
//! Responsibilities:
//!   - Save original default browser handler configuration in local backup state.
//!   - Register Google Account Manager as default HTTP/HTTPS protocol handler temporarily.
//!   - Cleanly restore original browser handler upon exit, unregistration, or crash recovery.
//! Exit Semantics & Design Rationale:
//!   - Idempotent and failsafe: system default browser is always restored on process exit.
//!   - Human-Recoverable Operations Protocol:
//!     - Abnormal Crash: State file `browser_backup.json` preserves previous browser for restoration.
//!   - Agent Quick Reference:
//!     - Registration: `register_as_default_browser()`
//!     - Restoration: `restore_default_browser()`

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn is_agy_oauth(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("accounts.google.com/o/oauth2") &&
    (lower.contains("redirect_uri=http%3a%2f%2f127.0.0.1") ||
     lower.contains("redirect_uri=http://127.0.0.1") ||
     lower.contains("redirect_uri=http%3a%2f%2flocalhost") ||
     lower.contains("redirect_uri=http://localhost") ||
     lower.contains("redirect_uri=http%3a%2f%2f%5b%3a%3a1%5d") ||
     lower.contains("redirect_uri=http://[::1]") ||
     lower.contains("oauth2callback"))
}

#[cfg(target_os = "windows")]
pub fn is_process_running_windows(target_name: &str) -> bool {
    use std::mem::size_of;
    #[repr(C)]
    struct PROCESSENTRY32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    unsafe {
        extern "system" {
            fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> isize;
            fn Process32FirstW(hSnapshot: isize, lppe: *mut PROCESSENTRY32W) -> i32;
            fn Process32NextW(hSnapshot: isize, lppe: *mut PROCESSENTRY32W) -> i32;
            fn CloseHandle(hObject: isize) -> i32;
        }

        const TH32CS_SNAPPROCESS: u32 = 0x00000002;
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == -1 || snap == 0 {
            return false;
        }

        let mut entry = PROCESSENTRY32W {
            dw_size: size_of::<PROCESSENTRY32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };

        let target_lower = target_name.to_lowercase();
        let mut found = false;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(entry.sz_exe_file.len());
                let exe_name = String::from_utf16_lossy(&entry.sz_exe_file[..len]).to_lowercase();
                if exe_name == target_lower {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snap);
        found
    }
}

#[cfg(target_os = "macos")]
pub fn is_process_running_macos(target_name: &str) -> bool {
    let clean_name = target_name.trim_end_matches(".app").trim_end_matches(".exe");
    if let Ok(output) = std::process::Command::new("pgrep")
        .arg("-x")
        .arg(clean_name)
        .output()
    {
        if output.status.success() && !output.stdout.is_empty() {
            return true;
        }
    }
    if let Ok(output) = std::process::Command::new("pgrep")
        .arg("-if")
        .arg(clean_name)
        .output()
    {
        if output.status.success() && !output.stdout.is_empty() {
            return true;
        }
    }
    false
}

pub fn is_process_running(target_name: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        is_process_running_windows(target_name)
    }
    #[cfg(target_os = "macos")]
    {
        is_process_running_macos(target_name)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(output) = std::process::Command::new("pgrep")
            .arg("-f")
            .arg(target_name)
            .output()
        {
            output.status.success() && !output.stdout.is_empty()
        } else {
            false
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn is_process_running_windows(target_name: &str) -> bool {
    is_process_running(target_name)
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BrowserHijackState {
    pub hijacked_progids: Vec<String>,
    pub previous_commands: HashMap<String, String>,
    pub registered_protocol: bool,
    pub timestamp: u64,
}

pub fn get_hijack_state_file() -> PathBuf {
    crate::paths::get_browser_hijack_state_path()
}

pub fn register_shim_protocol() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe_path.to_string_lossy().to_string();
        let shim_target = format!(r#""{}" shim "%1""#, exe_str);
        let icon_target = format!(r#""{}",0"#, exe_str);

        crate::log_info!("[SHIM] 正在注册协议分发器与系统浏览器能力: exe={}", exe_str);

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        // 1. HKCU\Software\Classes\GoogleAccountManager.Url
        let (url_key, _) = hkcu.create_subkey(r#"Software\Classes\GoogleAccountManager.Url"#)
            .map_err(|e| format!("创建 GoogleAccountManager.Url 失败: {}", e))?;
        url_key.set_value("", &"Google Account Manager URL Handler")
            .map_err(|e| format!("设置 FriendlyName 失败: {}", e))?;

        // 2. HKCU\Software\Classes\GoogleAccountManager.Url\shell\open\command
        let (cmd_key, _) = hkcu.create_subkey(r#"Software\Classes\GoogleAccountManager.Url\shell\open\command"#)
            .map_err(|e| format!("创建 shell open command 失败: {}", e))?;
        cmd_key.set_value("", &shim_target)
            .map_err(|e| format!("设置 command 失败: {}", e))?;

        // 3. HKCU\Software\Clients\StartMenuInternet\GoogleAccountManager
        let (app_key, _) = hkcu.create_subkey(r#"Software\Clients\StartMenuInternet\GoogleAccountManager"#)
            .map_err(|e| format!("创建 StartMenuInternet 键失败: {}", e))?;
        app_key.set_value("", &"Google Account Manager")
            .map_err(|e| format!("设置应用名称失败: {}", e))?;

        // 4. DefaultIcon
        let (icon_key, _) = hkcu.create_subkey(r#"Software\Clients\StartMenuInternet\GoogleAccountManager\DefaultIcon"#)
            .map_err(|e| format!("创建 DefaultIcon 失败: {}", e))?;
        icon_key.set_value("", &icon_target)
            .map_err(|e| format!("设置 DefaultIcon 失败: {}", e))?;

        // 5. StartMenuInternet shell open command
        let (app_cmd_key, _) = hkcu.create_subkey(r#"Software\Clients\StartMenuInternet\GoogleAccountManager\shell\open\command"#)
            .map_err(|e| format!("创建 App Command 失败: {}", e))?;
        app_cmd_key.set_value("", &shim_target)
            .map_err(|e| format!("设置 App Command 失败: {}", e))?;

        // 6. Capabilities
        let (cap_key, _) = hkcu.create_subkey(r#"Software\Clients\StartMenuInternet\GoogleAccountManager\Capabilities"#)
            .map_err(|e| format!("创建 Capabilities 失败: {}", e))?;
        cap_key.set_value("ApplicationDescription", &"Google & ChatGPT Account Manager OAuth Shim")
            .map_err(|e| format!("设置 Description 失败: {}", e))?;
        cap_key.set_value("ApplicationName", &"GoogleAccountManager")
            .map_err(|e| format!("设置 AppName 失败: {}", e))?;

        // 7. URLAssociations (http / https)
        let (url_assoc_key, _) = hkcu.create_subkey(r#"Software\Clients\StartMenuInternet\GoogleAccountManager\Capabilities\URLAssociations"#)
            .map_err(|e| format!("创建 URLAssociations 失败: {}", e))?;
        url_assoc_key.set_value("http", &"GoogleAccountManager.Url")
            .map_err(|e| format!("设置 http 关联失败: {}", e))?;
        url_assoc_key.set_value("https", &"GoogleAccountManager.Url")
            .map_err(|e| format!("设置 https 关联失败: {}", e))?;

        // 8. RegisteredApplications
        let (reg_apps_key, _) = hkcu.create_subkey(r#"Software\RegisteredApplications"#)
            .map_err(|e| format!("创建 RegisteredApplications 失败: {}", e))?;
        reg_apps_key.set_value("GoogleAccountManager", &r#"Software\Clients\StartMenuInternet\GoogleAccountManager\Capabilities"#)
            .map_err(|e| format!("注册应用 Capabilities 失败: {}", e))?;

        crate::log_info!("[SHIM] ✅ 已成功注册 URL 协议分发器与系统浏览器能力: {}", exe_str);
        Ok("URL 分发器已成功在当前用户注册表中激活".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn unregister_shim_protocol() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        let _ = hkcu.delete_subkey_all(r#"Software\Classes\GoogleAccountManager.Url"#);
        let _ = hkcu.delete_subkey_all(r#"Software\Clients\StartMenuInternet\GoogleAccountManager"#);
        if let Ok(reg_apps_key) = hkcu.open_subkey_with_flags(r#"Software\RegisteredApplications"#, KEY_SET_VALUE) {
            let _ = reg_apps_key.delete_value("GoogleAccountManager");
        }

        crate::log_info!("[SHIM] 已注销 URL 分发器注册表项");
        Ok("已成功从注册表移除 URL 分发器".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn backup_and_set_as_default_browser() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        // 1. 若此前有异常退出的残留状态，先执行无损安全清理
        let _ = check_and_recover_stale_hijack();

        // 2. 注册本程序的浏览器协议与 StartMenuInternet 服务能力
        let _ = register_shim_protocol();

        let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe_path.to_string_lossy().to_string();
        let shim_target = format!(r#""{}" shim "%1""#, exe_str);

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        // 3. 读取 Windows 当前生效的 UserChoice ProgId (http 与 https)
        let mut progids = Vec::new();
        for proto in &["http", "https"] {
            let key_path = format!(r#"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{}\UserChoice"#, proto);
            if let Ok(key) = hkcu.open_subkey(&key_path) {
                if let Ok(progid) = key.get_value::<String, _>("ProgId") {
                    let trimmed = progid.trim().to_string();
                    if !trimmed.is_empty() && !progids.contains(&trimmed) {
                        progids.push(trimmed);
                    }
                }
            }
        }

        // 确保包含 Windows 默认的 Microsoft Edge (MSEdgeHTM)
        let edge_progid = "MSEdgeHTM".to_string();
        if !progids.contains(&edge_progid) {
            progids.push(edge_progid);
        }

        let mut previous_commands = HashMap::new();
        let mut successfully_hijacked = Vec::new();

        // 4. 在 HKCU\Software\Classes\<ProgId>\shell\open\command 挂载用户层劫持分发器
        // 机制：Windows 优先解析 HKCU，无缝接管 Shell 启动请求，绝不触发系统 Hash 告警
        for progid in &progids {
            let subkey_path = format!(r#"Software\Classes\{}\shell\open\command"#, progid);

            // 检查 HKCU 中是否已经存在非本程序的自定义指令
            if let Ok(existing_key) = hkcu.open_subkey(&subkey_path) {
                if let Ok(val) = existing_key.get_value::<String, _>("") {
                    if !val.contains("GoogleAccountManager") && !val.contains("Google-Account-Manager") {
                        previous_commands.insert(progid.clone(), val);
                    }
                }
            }

            match hkcu.create_subkey(&subkey_path) {
                Ok((cmd_key, _)) => {
                    if let Err(e) = cmd_key.set_value("", &shim_target) {
                        crate::log_warn!("[SHIM] 设置 ProgId [{}] 劫持分发指令失败: {}", progid, e);
                    } else {
                        crate::log_info!("[SHIM] 🎯 成功自动接管 ProgId [{}] URL 调度至: {}", progid, shim_target);
                        successfully_hijacked.push(progid.clone());
                    }
                }
                Err(e) => {
                    crate::log_warn!("[SHIM] 创建 ProgId [{}] 注册表项失败: {}", progid, e);
                }
            }
        }

        // 5. 持久化记录本次活跃接管状态，供退出还原与意外崩溃自愈使用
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

        let msg = format!("✅ 成功将本程序注册为 Windows 默认浏览器 URL 调度器 (接管: {:?})", successfully_hijacked);
        crate::log_info!("[SHIM] {}", msg);
        Ok(msg)
    }
    #[cfg(target_os = "macos")]
    {
        crate::log_info!("[SHIM] macOS 下 URL 处理由 CFBundleURLTypes 与 Launch Services 管理");
        Ok("macOS URL 调度模式已就绪 (通过 Launch Services 与 CFBundleURLTypes)".to_string())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn restore_default_browser() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        crate::log_info!("[SHIM] 🔄 正在恢复 Windows 默认浏览器为系统原生设置 (Microsoft Edge)...");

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
                    crate::log_info!("[SHIM] 🔄 ProgId [{}] 已恢复为原有指定指令: {}", progid, prev_cmd);
                }
            } else {
                // 删除 HKCU 用户层覆盖项，系统 Shell 立刻无缝回退至 HKLM 原生系统默认 (Microsoft Edge)
                let _ = hkcu.delete_subkey_all(&prog_class_path);
                crate::log_info!("[SHIM] 🔄 ProgId [{}] HKCU 覆盖项已纯净清理，系统已回归原生默认浏览器 (Microsoft Edge)", progid);
            }
        }

        // 清理协议与临时 RegisteredApplications 注册
        let _ = unregister_shim_protocol();

        crate::log_info!("[SHIM] ✅ Windows 默认浏览器已成功纯净还原为 Microsoft Edge");
        Ok("Windows 默认浏览器已成功还原为 Microsoft Edge".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        crate::log_info!("[SHIM] macOS 系统状态已保持原生");
        Ok("macOS 系统状态已保持原生".to_string())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn check_and_recover_stale_hijack() -> Result<(), String> {
    let state_path = get_hijack_state_file();
    if state_path.exists() {
        crate::log_warn!("[SHIM] ⚠️ 发现此前残留的浏览器接管标记文件，正在执行安全自愈清理...");
        let _ = restore_default_browser();
    }
    Ok(())
}

pub fn find_real_browser_command(url: &str) -> Option<(String, Vec<String>)> {
    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

        // 1. 优先定位系统自带原生 Microsoft Edge 的标准可执行文件路径
        if let Ok(app_path_key) = hklm.open_subkey(r#"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe"#) {
            if let Ok(path_str) = app_path_key.get_value::<String, _>("") {
                let p = PathBuf::from(&path_str);
                if p.is_file() {
                    return Some((p.to_string_lossy().to_string(), vec![url.to_string()]));
                }
            }
        }

        // 2. 检查常见 Microsoft Edge 安装目录
        let prog_files_x86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r#"C:\Program Files (x86)"#.into());
        let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r#"C:\Program Files"#.into());
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "".into());

        let edge_candidates = [
            format!(r#"{}\Microsoft\Edge\Application\msedge.exe"#, prog_files_x86),
            format!(r#"{}\Microsoft\Edge\Application\msedge.exe"#, prog_files),
            format!(r#"{}\Microsoft\Edge\Application\msedge.exe"#, local_app_data),
        ];

        for cand in &edge_candidates {
            let p = PathBuf::from(cand);
            if p.is_file() {
                return Some((cand.clone(), vec![url.to_string()]));
            }
        }

        // 3. 次优检查 Google Chrome
        if let Ok(app_path_key) = hklm.open_subkey(r#"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe"#) {
            if let Ok(path_str) = app_path_key.get_value::<String, _>("") {
                let p = PathBuf::from(&path_str);
                if p.is_file() {
                    return Some((p.to_string_lossy().to_string(), vec![url.to_string()]));
                }
            }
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
    #[cfg(target_os = "macos")]
    {
        if PathBuf::from("/usr/bin/open").exists() {
            return Some(("/usr/bin/open".to_string(), vec![url.to_string()]));
        }
        let mac_browsers = [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "/Applications/Arc.app/Contents/MacOS/Arc",
            "/Applications/Safari.app/Contents/MacOS/Safari",
        ];
        for b in &mac_browsers {
            let p = PathBuf::from(b);
            if p.is_file() {
                return Some((b.to_string(), vec![url.to_string()]));
            }
        }
        Some(("open".to_string(), vec![url.to_string()]))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = url;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_agy_oauth() {
        assert!(is_agy_oauth("https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http://127.0.0.1:8321/cb"));
        assert!(is_agy_oauth("https://accounts.google.com/o/oauth2/auth?redirect_uri=http%3A%2F%2F127.0.0.1%3A8321%2Fcb"));
        assert!(is_agy_oauth("https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http%3A%2F%2F%5B%3A%3A1%5D%3A41321%2Foauth2callback"));
        assert!(!is_agy_oauth("https://google.com/search"));
    }

    #[test]
    fn test_register_and_unregister_shim() {
        let res = register_shim_protocol();
        assert!(res.is_ok());
        let unres = unregister_shim_protocol();
        assert!(unres.is_ok());
    }

    #[test]
    fn test_backup_and_restore_default_browser() {
        let set_res = backup_and_set_as_default_browser();
        assert!(set_res.is_ok());
        let restore_res = restore_default_browser();
        assert!(restore_res.is_ok());
    }

    #[test]
    fn test_is_process_running_general() {
        // A non-existent bogus process name should safely return false without crashing
        assert!(!is_process_running("non_existent_fake_process_xyz_12345.exe"));
    }

    #[test]
    fn test_find_real_browser() {
        let found = find_real_browser_command("https://www.google.com");
        #[cfg(target_os = "windows")]
        assert!(found.is_some(), "Windows 测试机应能找到 Edge 或 Chrome 浏览器");
        #[cfg(not(target_os = "windows"))]
        assert!(found.is_none());
    }
}

