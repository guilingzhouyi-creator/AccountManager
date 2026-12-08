//! Module: macOS Launch Services URL Shim & Browser Handler
//! File Path: src-tauri/src/shim/macos.rs
//! Architecture Role: macOS CoreServices Default Browser Takeover & Restoration

use super::{check_and_recover_stale_hijack, get_hijack_state_file, BrowserHijackState};
use std::collections::HashMap;
use std::path::PathBuf;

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
                // SAFETY: `self.0` is an owned CFString returned by CoreFoundation/CoreServices APIs.
                unsafe { CFRelease(self.0) };
            }
        }
    }

    fn create_cf_string(input: &str) -> Option<OwnedCfString> {
        let c_str = CString::new(input).ok()?;
        // SAFETY: `c_str` is null-terminated UTF-8 and valid for the duration of the call.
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
        // SAFETY: `cf` is non-null and `buf` provides valid writable UTF-8 storage of `buf.len()`.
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
        // SAFETY: `CFStringGetCString` succeeded and guarantees NUL termination within `buf`.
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
        // SAFETY: `cf_scheme` wraps a valid CFStringRef for the URL scheme.
        let handler_ref = unsafe { LSCopyDefaultHandlerForURLScheme(cf_scheme.0) };
        let _owned = OwnedCfString(handler_ref);
        cf_string_to_string(handler_ref)
    }

    pub fn set_default_handler(scheme: &str, bundle_id: &str) -> Result<(), String> {
        let cf_scheme = create_cf_string(scheme)
            .ok_or_else(|| format!("构建 CFString scheme 失败: {scheme}"))?;
        let cf_bundle = create_cf_string(bundle_id)
            .ok_or_else(|| format!("构建 CFString bundle_id 失败: {bundle_id}"))?;
        // SAFETY: Both `cf_scheme` and `cf_bundle` are valid CFStringRefs.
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

pub fn register_shim_protocol_macos() -> Result<String, String> {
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

pub fn backup_and_set_as_default_browser_macos() -> Result<String, String> {
    let _ = check_and_recover_stale_hijack();
    let Some(app_bundle) = macos_ls::resolve_enclosing_app_bundle() else {
        crate::log_info!(
            "[SHIM] Not running inside an .app bundle; skipping macOS Launch Services registration"
        );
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

pub fn restore_default_browser_macos() -> Result<String, String> {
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

pub fn find_real_browser_command_macos(url: &str) -> Option<(String, Vec<String>)> {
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
