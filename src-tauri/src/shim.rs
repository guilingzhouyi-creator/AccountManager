pub fn is_agy_oauth(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("accounts.google.com/o/oauth2") &&
    (lower.contains("redirect_uri=http%3a%2f%2f127.0.0.1") ||
     lower.contains("redirect_uri=http://127.0.0.1") ||
     lower.contains("redirect_uri=http%3a%2f%2flocalhost") ||
     lower.contains("redirect_uri=http://localhost"))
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

#[cfg(not(target_os = "windows"))]
pub fn is_process_running_windows(_target_name: &str) -> bool {
    false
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

        crate::log_info!("[SHIM] 正在通过 Win32 原生注册表 API 注册协议分发器: exe={}", exe_str);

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

        crate::log_info!("[SHIM] ✅ 已成功通过 Win32 原生内存接口注册 URL 分发器与浏览器服务: {}", exe_str);
        Ok("URL 分发器已成功在当前用户注册表中激活，可在 Windows「默认应用」中选择".to_string())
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

        crate::log_info!("[SHIM] 已通过 Win32 原生 API 注销 URL 分发器注册表项");
        Ok("已成功从注册表移除 URL 分发器".to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("Non-windows platform".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_agy_oauth() {
        assert!(is_agy_oauth("https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http://127.0.0.1:8321/cb"));
        assert!(is_agy_oauth("https://accounts.google.com/o/oauth2/auth?redirect_uri=http%3A%2F%2F127.0.0.1%3A8321%2Fcb"));
        assert!(!is_agy_oauth("https://google.com/search"));
    }

    #[test]
    fn test_register_and_unregister_shim() {
        let res = register_shim_protocol();
        assert!(res.is_ok());
        let unres = unregister_shim_protocol();
        assert!(unres.is_ok());
    }
}
