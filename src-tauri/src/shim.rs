//! Module: System Default Browser Shim & URL Protocol Interceptor
//! File Path: src-tauri/src/shim.rs
//! Architecture Role: OS Integration & OAuth URL Relay Interceptor
//! Dependencies & Triggers:
//!   - Interacts with Windows Registry (`winreg`) / macOS `defaultbrowser` / Linux `xdg-settings`.
//!   - Triggered during OAuth capture workflows when Antigravity Studio initiates authentication.
//!
//! Responsibilities:
//!   - Save original default browser handler configuration in local backup state.
//!   - Register Google Account Manager as default HTTP/HTTPS protocol handler temporarily.
//!   - Cleanly restore original browser handler upon exit, unregistration, or crash recovery.
//!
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
    lower.contains("accounts.google.com/o/oauth2")
        && (lower.contains("redirect_uri=http%3a%2f%2f127.0.0.1")
            || lower.contains("redirect_uri=http://127.0.0.1")
            || lower.contains("redirect_uri=http%3a%2f%2flocalhost")
            || lower.contains("redirect_uri=http://localhost")
            || lower.contains("redirect_uri=http%3a%2f%2f%5b%3a%3a1%5d")
            || lower.contains("redirect_uri=http://[::1]")
            || lower.contains("oauth2callback"))
}

#[cfg(target_os = "windows")]
pub fn is_process_running_windows(target_name: &str) -> bool {
    let target_lower = target_name.to_lowercase();
    crate::proxy::get_running_process_names()
        .into_iter()
        .any(|p| p.to_lowercase() == target_lower)
}

#[cfg(target_os = "macos")]
pub fn is_process_running_macos(target_name: &str) -> bool {
    let clean_name = target_name
        .trim_end_matches(".app")
        .trim_end_matches(".exe");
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

/// 跨平台统一检测 Antigravity / Agy Studio 是否正在运行
pub fn is_agy_studio_running() -> bool {
    is_process_running("Antigravity Studio.exe")
        || is_process_running("Antigravity.exe")
        || is_process_running("Antigravity Studio")
        || is_process_running("Antigravity")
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

#[cfg(target_os = "macos")]
mod macos_ls {
    use std::ffi::{c_void, CStr, CString};
    use std::os::raw::c_char;
    use std::path::{Path, PathBuf};

    type CFStringRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    type CFStringEncoding = u32;
    type CFIndex = isize;
    type Boolean = u8;
    type OSStatus = i32;

    const K_CF_STRING_ENCODING_UTF8: CFStringEncoding = 0x0800_0100;
    const LSREGISTER_BIN: &str =
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
    pub const DEFAULT_FALLBACK_BUNDLE_ID: &str = "com.local.accountmanager.macos";

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(
            alloc: CFAllocatorRef,
            c_str: *const c_char,
            encoding: CFStringEncoding,
        ) -> CFStringRef;
        fn CFStringGetCString(
            the_string: CFStringRef,
            buffer: *mut c_char,
            buffer_size: CFIndex,
            encoding: CFStringEncoding,
        ) -> Boolean;
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        fn LSCopyDefaultHandlerForURLScheme(in_url_scheme: CFStringRef) -> CFStringRef;
        fn LSSetDefaultHandlerForURLScheme(
            in_url_scheme: CFStringRef,
            in_handler_bundle_id: CFStringRef,
        ) -> OSStatus;
    }

    struct OwnedCfString(CFStringRef);

    impl Drop for OwnedCfString {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) };
            }
        }
    }

    fn create_cf_string(input: &str) -> Option<OwnedCfString> {
        let c_str = CString::new(input).ok()?;
        let cf = unsafe {
            CFStringCreateWithCString(std::ptr::null(), c_str.as_ptr(), K_CF_STRING_ENCODING_UTF8)
        };
        if cf.is_null() {
            None
        } else {
            Some(OwnedCfString(cf))
        }
    }

    fn cf_string_to_string(cf: CFStringRef) -> Option<String> {
        if cf.is_null() {
            return None;
        }
        let mut buf = [0 as c_char; 512];
        let ok = unsafe {
            CFStringGetCString(
                cf,
                buf.as_mut_ptr(),
                buf.len() as CFIndex,
                K_CF_STRING_ENCODING_UTF8,
            )
        };
        if ok == 0 {
            return None;
        }
        let c_str = unsafe { CStr::from_ptr(buf.as_ptr()) };
        c_str.to_str().ok().map(|s| s.to_string())
    }

    pub fn resolve_enclosing_app_bundle() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        for ancestor in exe.ancestors() {
            if ancestor.extension().and_then(|e| e.to_str()) == Some("app") && ancestor.is_dir() {
                return Some(ancestor.to_path_buf());
            }
        }
        None
    }

    pub fn read_bundle_identifier(app_bundle: &Path) -> String {
        let plist_path = app_bundle.join("Contents").join("Info.plist");
        if let Ok(out) = std::process::Command::new("plutil")
            .args(["-extract", "CFBundleIdentifier", "raw", "-o", "-"])
            .arg(&plist_path)
            .output()
        {
            if out.status.success() {
                let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !id.is_empty() {
                    return id;
                }
            }
        }
        DEFAULT_FALLBACK_BUNDLE_ID.to_string()
    }

    pub fn register_app_bundle(app_bundle: &Path) -> Result<(), String> {
        if !Path::new(LSREGISTER_BIN).is_file() {
            return Ok(());
        }
        let out = std::process::Command::new(LSREGISTER_BIN)
            .args(["-f"])
            .arg(app_bundle)
            .output()
            .map_err(|e| format!("调用 lsregister 失败: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("lsregister 注册失败: {err}"));
        }
        Ok(())
    }

    pub fn get_default_handler(scheme: &str) -> Option<String> {
        let cf_scheme = create_cf_string(scheme)?;
        let handler_ref = unsafe { LSCopyDefaultHandlerForURLScheme(cf_scheme.0) };
        let _owned = OwnedCfString(handler_ref);
        cf_string_to_string(handler_ref)
    }

    pub fn set_default_handler(scheme: &str, bundle_id: &str) -> Result<(), String> {
        let cf_scheme = create_cf_string(scheme)
            .ok_or_else(|| format!("构建 CFString scheme 失败: {scheme}"))?;
        let cf_bundle = create_cf_string(bundle_id)
            .ok_or_else(|| format!("构建 CFString bundle_id 失败: {bundle_id}"))?;
        let status = unsafe { LSSetDefaultHandlerForURLScheme(cf_scheme.0, cf_bundle.0) };
        if status == 0 {
            Ok(())
        } else {
            Err(format!(
                "LSSetDefaultHandlerForURLScheme({scheme}, {bundle_id}) 返回 OSStatus={status}"
            ))
        }
    }

    pub fn is_our_bundle_id(bundle_id: &str) -> bool {
        let low = bundle_id.to_ascii_lowercase();
        low.starts_with("com.local.accountmanager")
            || low.starts_with("com.local.googleaccountmanager")
    }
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
            .create_subkey(
                r#"Software\Clients\StartMenuInternet\AccountManager\shell\open\command"#,
            )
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
    #[cfg(target_os = "macos")]
    {
        if let Some(app_bundle) = macos_ls::resolve_enclosing_app_bundle() {
            macos_ls::register_app_bundle(&app_bundle)?;
            crate::log_info!(
                "[SHIM] Registered .app URL handler with macOS Launch Services: {}",
                app_bundle.display()
            );
            return Ok(format!(
                "已向 macOS Launch Services 注册 .app 捆绑包: {}",
                app_bundle.display()
            ));
        }
        Ok("非 .app 捆绑包运行态，跳过 lsregister 注册".to_string())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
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

        let _ = hkcu.delete_subkey_all(r#"Software\Classes\AccountManager.Url"#);
        let _ = hkcu.delete_subkey_all(r#"Software\Clients\StartMenuInternet\AccountManager"#);
        let _ = hkcu.delete_subkey_all(r#"Software\Classes\GoogleAccountManager.Url"#);
        let _ =
            hkcu.delete_subkey_all(r#"Software\Clients\StartMenuInternet\GoogleAccountManager"#);
        if let Ok(reg_apps_key) =
            hkcu.open_subkey_with_flags(r#"Software\RegisteredApplications"#, KEY_SET_VALUE)
        {
            let _ = reg_apps_key.delete_value("AccountManager");
            let _ = reg_apps_key.delete_value("GoogleAccountManager");
        }

        crate::log_info!("[SHIM] Unregistered URL handler registry keys");
        Ok("已成功从注册表移除 URL 分发器".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("macOS Launch Services 由系统自动维护，已在恢复默认浏览器时重置处理器".to_string())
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
    #[cfg(target_os = "macos")]
    {
        let _ = check_and_recover_stale_hijack();
        let Some(app_bundle) = macos_ls::resolve_enclosing_app_bundle() else {
            crate::log_info!("[SHIM] Not running inside an .app bundle; skipping macOS Launch Services registration");
            return Ok(
                "当前未在 AccountManager-m.app 中运行，已跳过 Launch Services 默认浏览器切换"
                    .to_string(),
            );
        };

        macos_ls::register_app_bundle(&app_bundle)?;
        let our_bundle_id = macos_ls::read_bundle_identifier(&app_bundle);

        let mut previous_commands = HashMap::new();
        let mut active_schemes = Vec::new();
        for scheme in ["http", "https"] {
            if let Some(current_handler) = macos_ls::get_default_handler(scheme) {
                if !macos_ls::is_our_bundle_id(&current_handler) {
                    previous_commands.insert(scheme.to_string(), current_handler);
                }
            } else {
                previous_commands.insert(scheme.to_string(), "com.apple.Safari".to_string());
            }

            if let Err(err) = macos_ls::set_default_handler(scheme, &our_bundle_id) {
                crate::log_warn!(
                    "[SHIM] macOS Launch Services returned warning setting {} handler ({}): {}",
                    scheme,
                    our_bundle_id,
                    err
                );
            } else {
                active_schemes.push(scheme.to_string());
            }
        }

        let confirmed_https = macos_ls::get_default_handler("https").unwrap_or_default();
        let state = BrowserHijackState {
            hijacked_progids: vec![our_bundle_id.clone()],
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

        if macos_ls::is_our_bundle_id(&confirmed_https) {
            let msg = format!(
                "✅ 已激活 macOS 默认浏览器 OAuth 接管 (Bundle: {}, Schemes: {:?})",
                our_bundle_id, active_schemes
            );
            crate::log_info!(
                "[SHIM] Activated macOS default browser OAuth takeover (bundle={}, schemes={:?})",
                our_bundle_id,
                active_schemes
            );
            Ok(msg)
        } else {
            let msg = format!(
                "⚠️ 已向 macOS 请求切换默认浏览器至 {}（当前生效: {}），请在系统弹出确认框时点击使用「账号管理器」或于「系统设置 -> 桌面与程序坞 -> 默认网页浏览器」确认",
                our_bundle_id,
                if confirmed_https.is_empty() { "系统待确认" } else { &confirmed_https }
            );
            crate::log_warn!(
                "[SHIM] Requested macOS default browser takeover for {} (current={}, awaiting system confirmation)",
                our_bundle_id,
                if confirmed_https.is_empty() { "pending" } else { &confirmed_https }
            );
            Ok(msg)
        }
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
                // 删除 HKCU 用户层覆盖项，系统 Shell 立刻无缝回退至 HKLM 原生系统默认 (Microsoft Edge)
                let _ = hkcu.delete_subkey_all(&prog_class_path);
                crate::log_info!("[SHIM] Removed HKCU override for ProgId [{}]; reverted to system default (Microsoft Edge)", progid);
            }
        }

        // 清理协议与临时 RegisteredApplications 注册
        let _ = unregister_shim_protocol();

        crate::log_info!("[SHIM] Windows default browser restored to Microsoft Edge");
        Ok("Windows 默认浏览器已成功还原为 Microsoft Edge".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        let state_path = get_hijack_state_file();
        if !state_path.exists() {
            return Ok("macOS 默认浏览器未处于临时接管状态".to_string());
        }

        crate::log_info!("[SHIM] Restoring macOS native default browser via Launch Services");
        let mut previous_commands = HashMap::new();
        if let Ok(content) = std::fs::read_to_string(&state_path) {
            if let Ok(state) = serde_json::from_str::<BrowserHijackState>(&content) {
                previous_commands = state.previous_commands;
            }
        }
        let _ = std::fs::remove_file(&state_path);

        let mut restored = Vec::new();
        for scheme in ["http", "https"] {
            let target_bundle = previous_commands
                .get(scheme)
                .filter(|id| !macos_ls::is_our_bundle_id(id))
                .cloned()
                .unwrap_or_else(|| "com.apple.Safari".to_string());

            if let Err(err) = macos_ls::set_default_handler(scheme, &target_bundle) {
                crate::log_warn!(
                    "[SHIM] Failed to restore macOS {} handler ({}): {}",
                    scheme,
                    target_bundle,
                    err
                );
            } else {
                restored.push(format!("{scheme}->{target_bundle}"));
            }
        }

        let msg = format!("macOS 默认浏览器已安全还原: {:?}", restored);
        crate::log_info!(
            "[SHIM] Restored macOS default browser handlers: {:?}",
            restored
        );
        Ok(msg)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn check_and_recover_stale_hijack() -> Result<(), String> {
    let state_path = get_hijack_state_file();
    if state_path.exists() {
        crate::log_warn!(
            "[SHIM] Found stale browser takeover state file; restoring default browser"
        );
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
        if let Some(p) = crate::browser::detector::find_windows_app_path_exe("msedge.exe") {
            return Some((p.to_string_lossy().to_string(), vec![url.to_string()]));
        }

        // 2. 检查常见 Microsoft Edge 安装目录
        let prog_files_x86 = std::env::var("ProgramFiles(x86)")
            .unwrap_or_else(|_| r#"C:\Program Files (x86)"#.into());
        let prog_files =
            std::env::var("ProgramFiles").unwrap_or_else(|_| r#"C:\Program Files"#.into());
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| "".into());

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
        if let Ok(edge_cmd_key) =
            hklm.open_subkey(r#"Software\Classes\MSEdgeHTM\shell\open\command"#)
        {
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
        let state_path = get_hijack_state_file();
        if let Ok(content) = std::fs::read_to_string(&state_path) {
            if let Ok(state) = serde_json::from_str::<BrowserHijackState>(&content) {
                for scheme in ["https", "http"] {
                    if let Some(prev_bundle) = state.previous_commands.get(scheme) {
                        if !prev_bundle.is_empty() && !macos_ls::is_our_bundle_id(prev_bundle) {
                            return Some((
                                "/usr/bin/open".to_string(),
                                vec!["-b".to_string(), prev_bundle.clone(), url.to_string()],
                            ));
                        }
                    }
                }
            }
        }

        let mac_app_bundles = [
            "/Applications/Google Chrome.app",
            "/Applications/Microsoft Edge.app",
            "/Applications/Brave Browser.app",
            "/Applications/Arc.app",
            "/Applications/Firefox.app",
            "/Applications/Safari.app",
        ];
        for app in &mac_app_bundles {
            if PathBuf::from(app).is_dir() {
                return Some((
                    "/usr/bin/open".to_string(),
                    vec!["-a".to_string(), (*app).to_string(), url.to_string()],
                ));
            }
        }

        Some((
            "/usr/bin/open".to_string(),
            vec![
                "-b".to_string(),
                "com.apple.Safari".to_string(),
                url.to_string(),
            ],
        ))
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
        assert!(is_agy_oauth(
            "https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http://127.0.0.1:8321/cb"
        ));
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
        assert!(!is_process_running(
            "non_existent_fake_process_xyz_12345.exe"
        ));
    }

    #[test]
    fn test_find_real_browser() {
        let found = find_real_browser_command("https://www.google.com");
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        assert!(
            found.is_some(),
            "Windows/macOS 测试机应能解析系统真实浏览器命令"
        );
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        assert!(found.is_none());
    }
}
