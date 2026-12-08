//! Module: Browser Vault Sync & Profile Credential Hygiene
//! File Path: src-tauri/src/browser/launcher/vault_sync.rs
//! Architecture Role: Host Password Sync & Plaintext Autologin Sanitization
//! Dependencies & Triggers:
//!   - Synchronizes host Chromium password databases (Local State / Login Data / Web Data) when permitted.
//!   - Scrubs leftover plaintext secrets from inactive sandbox `fp_ext/autologin.js` files.

use super::super::session::prune_and_get_active_sessions;
use crate::{log_debug, log_info};
use std::path::{Path, PathBuf};

const DIR_USER_DATA: &str = "User Data";
const DIR_GOOGLE: &str = "Google";
const DIR_CHROME: &str = "Chrome";
const DIR_MICROSOFT: &str = "Microsoft";
const DIR_MICROSOFT_EDGE: &str = "Microsoft Edge";
const DIR_EDGE: &str = "Edge";
const DIR_BRAVE_SOFTWARE: &str = "BraveSoftware";
const DIR_BRAVE_BROWSER: &str = "Brave-Browser";
const DIR_CHROMIUM: &str = "Chromium";
const DIR_ARC: &str = "Arc";
const DIR_VIVALDI: &str = "Vivaldi";
const DIR_OPERA: &str = "com.operasoftware.Opera";
const DIR_OPERA_GX: &str = "com.operasoftware.OperaGX";

/// 解析 Linux 系统下的宿主浏览器数据目录（支持 google-chrome、chromium 与 microsoft-edge）
pub fn resolve_linux_user_data(
    home: &Path,
    xdg_config: Option<&Path>,
    is_edge: bool,
    is_chrome: bool,
) -> Option<PathBuf> {
    let config_dir = xdg_config
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));

    if is_edge {
        return Some(config_dir.join("microsoft-edge"));
    }
    if is_chrome {
        let google_chrome = config_dir.join("google-chrome");
        if google_chrome.exists() {
            return Some(google_chrome);
        }
        let chromium = config_dir.join("chromium");
        if chromium.exists() {
            return Some(chromium);
        }
        return Some(google_chrome);
    }
    None
}

/// 解析 macOS 系统下的宿主浏览器数据目录（支持 Chrome、Edge、Brave、Arc、Chromium、Vivaldi、Opera）
pub fn resolve_macos_user_data(home: &Path, exe_name: &str) -> Option<PathBuf> {
    let base = home.join("Library").join("Application Support");
    let lower = exe_name.to_lowercase();

    if lower.contains("edge") || lower.contains("msedge") {
        return Some(base.join(DIR_MICROSOFT_EDGE));
    }
    if lower.contains("brave") {
        return Some(base.join(DIR_BRAVE_SOFTWARE).join(DIR_BRAVE_BROWSER));
    }
    if lower.contains("arc") {
        return Some(base.join(DIR_ARC).join(DIR_USER_DATA));
    }
    if lower.contains("chromium") {
        return Some(base.join(DIR_CHROMIUM));
    }
    if lower.contains("vivaldi") {
        return Some(base.join(DIR_VIVALDI));
    }
    if lower.contains("opera gx") || lower.contains("operagx") {
        return Some(base.join(DIR_OPERA_GX));
    }
    if lower.contains("opera") {
        return Some(base.join(DIR_OPERA));
    }
    if lower.contains("chrome") {
        return Some(base.join(DIR_GOOGLE).join(DIR_CHROME));
    }

    let candidates = [
        base.join(DIR_GOOGLE).join(DIR_CHROME),
        base.join(DIR_MICROSOFT_EDGE),
        base.join(DIR_BRAVE_SOFTWARE).join(DIR_BRAVE_BROWSER),
        base.join(DIR_ARC).join(DIR_USER_DATA),
        base.join(DIR_CHROMIUM),
    ];
    if let Some(existing) = candidates.into_iter().find(|p| p.exists()) {
        return Some(existing);
    }
    Some(base.join(DIR_GOOGLE).join(DIR_CHROME))
}

/// 解析 Windows 系统下的宿主浏览器数据目录
pub fn resolve_windows_user_data(local_app: &Path, exe_name: &str) -> Option<PathBuf> {
    let lower = exe_name.to_lowercase();
    if lower.contains("edge") || lower.contains("msedge") {
        return Some(
            local_app
                .join(DIR_MICROSOFT)
                .join(DIR_EDGE)
                .join(DIR_USER_DATA),
        );
    }
    if lower.contains("brave") {
        return Some(
            local_app
                .join(DIR_BRAVE_SOFTWARE)
                .join(DIR_BRAVE_BROWSER)
                .join(DIR_USER_DATA),
        );
    }
    if lower.contains("chromium") {
        return Some(local_app.join(DIR_CHROMIUM).join(DIR_USER_DATA));
    }
    if lower.contains("vivaldi") {
        return Some(local_app.join(DIR_VIVALDI).join(DIR_USER_DATA));
    }
    if lower.contains("chrome") {
        return Some(
            local_app
                .join(DIR_GOOGLE)
                .join(DIR_CHROME)
                .join(DIR_USER_DATA),
        );
    }

    let candidates = [
        local_app
            .join(DIR_GOOGLE)
            .join(DIR_CHROME)
            .join(DIR_USER_DATA),
        local_app
            .join(DIR_MICROSOFT)
            .join(DIR_EDGE)
            .join(DIR_USER_DATA),
        local_app
            .join(DIR_BRAVE_SOFTWARE)
            .join(DIR_BRAVE_BROWSER)
            .join(DIR_USER_DATA),
        local_app.join(DIR_CHROMIUM).join(DIR_USER_DATA),
    ];
    if let Some(existing) = candidates.into_iter().find(|p| p.exists()) {
        return Some(existing);
    }
    Some(
        local_app
            .join(DIR_GOOGLE)
            .join(DIR_CHROME)
            .join(DIR_USER_DATA),
    )
}

#[cfg_attr(
    not(any(target_os = "windows", target_os = "macos")),
    allow(unused_variables)
)]
fn detect_host_user_data(exe_name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            return resolve_windows_user_data(Path::new(&local_app), exe_name);
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return resolve_macos_user_data(Path::new(&home), exe_name);
        }
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let xdg = std::env::var("XDG_CONFIG_HOME").ok().map(PathBuf::from);
            let lower = exe_name.to_lowercase();
            return resolve_linux_user_data(
                Path::new(&home),
                xdg.as_deref(),
                lower.contains("edge") || lower.contains("msedge"),
                lower.contains("chrome") || lower.contains("chromium"),
            );
        }
    }

    None
}

/// 清理并阻断沙箱中残存的 `Login Data For Account*`（防止 Edge/Chrome 联网触发 MSA 云同步异常）
fn cleanup_msa_account_files(default_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(default_dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name();
            if fname
                .to_string_lossy()
                .starts_with("Login Data For Account")
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// 挂载并同步宿主浏览器的密码库 (Login Data) 与表单辅助数据至独立沙箱，打通微软 Edge 密码箱 / Chrome 密码库
pub fn sync_browser_password_vault(profile_dir: &Path, exe_path: &Path) {
    let default_dir = profile_dir.join("Default");
    let _ = std::fs::create_dir_all(&default_dir);

    // 无论宿主是否存在 Chromium 用户数据，均先清阻沙箱自身残余 MSA 同步文件
    cleanup_msa_account_files(&default_dir);

    let exe_name = exe_path.to_string_lossy();
    let Some(src_data) = detect_host_user_data(&exe_name) else {
        return;
    };
    if !src_data.exists() {
        return;
    }

    // 1. 拷贝 Local State (包含 DPAPI 认证加密的主密钥，与当前 Windows 登录会话绑定)
    let src_local_state = src_data.join("Local State");
    let dst_local_state = profile_dir.join("Local State");
    if src_local_state.exists() && !dst_local_state.exists() {
        let _ = std::fs::copy(&src_local_state, &dst_local_state);
    }

    // 2. 拷贝 Login Data (原生密码库 SQLite 数据库)
    // 关键加固 (SEC-01)：若沙箱内已存在 Login Data，禁止外部覆盖，避免擦除用户在沙箱内新保存的凭据，杜绝宿主个人凭据持续污染沙箱
    let src_login_data = src_data.join("Default").join("Login Data");
    let dst_login_data = default_dir.join("Login Data");
    if src_login_data.exists() && dst_login_data.exists() {
        log_debug!(
            "[BROWSER] Isolated sandbox already has Login Data; skipping host copy to preserve sandbox credentials"
        );
    } else if src_login_data.exists() && std::fs::copy(&src_login_data, &dst_login_data).is_ok() {
        log_info!("[BROWSER] Mounted host browser Login Data into isolated sandbox for initial password autofill");
    }

    // 3. 拷贝 Web Data (表单辅助、通行密钥 Passkey 元数据)
    let src_web_data = src_data.join("Default").join("Web Data");
    let dst_web_data = default_dir.join("Web Data");
    if src_web_data.exists() && !dst_web_data.exists() {
        let _ = std::fs::copy(&src_web_data, &dst_web_data);
    }
}

/// 日志脱敏邮箱展示（保留前两字符与域名，防止明文 PII 暴露于日志）
pub fn mask_email_for_log(email: &str) -> String {
    let trimmed = email.trim();
    if let Some((local, domain)) = trimmed.split_once('@') {
        let head: String = local.chars().take(2).collect();
        format!("{head}***@{domain}")
    } else if trimmed.is_empty() {
        String::new()
    } else {
        "***".to_string()
    }
}

/// 清理单个沙箱目录内 `fp_ext/autologin.js` 的明文凭据，还原为无密码模板（保留完整脚本结构）
pub fn scrub_profile_autologin(profile_dir: &Path) {
    let autologin_path = profile_dir.join("fp_ext").join("autologin.js");
    if !autologin_path.is_file() {
        return;
    }
    let clean_template = include_str!(env!("AM_CDP_AUTOLOGIN_PATH"));
    let _ = std::fs::write(&autologin_path, clean_template);
}

/// 若对应账号沙箱无活跃运行进程，则擦除其 `fp_ext/autologin.js` 中的残留明文凭据
pub fn scrub_profile_autologin_if_inactive(profile_dir: &Path, account_id: &str) {
    let active = prune_and_get_active_sessions();
    if !active.iter().any(|s| s.account_id == account_id) {
        scrub_profile_autologin(profile_dir);
    }
}

/// 扫描并擦除所有非活跃沙箱目录中遗留的明文自动登录凭据（锁库、启动、退出时调用）
pub fn scrub_inactive_profile_credentials(data_dir: &Path) -> usize {
    let browsers_dir = data_dir.join("browsers");
    if !browsers_dir.exists() {
        return 0;
    }
    let active = prune_and_get_active_sessions();
    let active_folder_names: std::collections::HashSet<String> = active
        .iter()
        .map(|s| {
            let clean_id: String = s
                .account_id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            format!("acc_{clean_id}")
        })
        .collect();

    let mut scrubbed = 0usize;
    if let Ok(entries) = std::fs::read_dir(&browsers_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let dir_name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !dir_name.starts_with("acc_") || active_folder_names.contains(dir_name) {
                continue;
            }
            let autologin_path = p.join("fp_ext").join("autologin.js");
            if autologin_path.is_file() {
                scrub_profile_autologin(&p);
                scrubbed += 1;
            }
        }
    }
    scrubbed
}
