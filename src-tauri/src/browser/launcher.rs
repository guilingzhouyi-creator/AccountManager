//! Module: Browser Sandbox Launcher & Extension Injector
//! File Path: src-tauri/src/browser/launcher.rs
//! Architecture Role: Process Execution & Isolated Environment Lifecycle
//! Dependencies & Triggers:
//!   - Triggered via Tauri commands: `commands::launch_account_browser()`.
//!   - Coordinates with `detector`, `fingerprint`, `geo`, and `proxy` subsystems.
//!
//! Responsibilities:
//!   - Prepare sandbox directories with isolated profiles and embedded extensions.
//!   - Mount local password database (Login Data / Web Data) for autofill support.
//!   - Spawn Chromium child processes with hardened WebRTC and anti-tracking CLI flags.
//!
//! Exit Semantics & Design Rationale:
//!   - Returns `Result<LaunchResult, String>` with process launch status.
//!   - Human-Recoverable Operations Protocol:
//!     - Missing Browser: System alerts user with prescriptive OS download directions.
//!   - Agent Quick Reference:
//!     - Primary functions: `launch_account_browser()`, `build_browser_launch_args()`

use super::detector::{
    detect_chromium_version, find_chromium_executable, get_missing_browser_error_message,
};
use super::fingerprint::{
    align_fingerprint_to_browser_version, generate_fingerprint_config, FingerprintConfig,
};
use super::geo::{resolve_geo_profile, GeoProfile};
use crate::models::AccountEntity;
use crate::{log_debug, log_error, log_info, log_warn};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchResult {
    pub ok: bool,
    pub profile_dir: String,
    pub browser_path: String,
    pub profile_code: String,
    pub target_url: String,
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

pub use super::session::{
    detect_proxy_port_collision, extract_proxy_port, get_browser_registry, is_process_alive,
    prune_and_get_active_sessions, register_browser_session, unregister_browser_session,
    ActiveBrowserSession,
};

/// 根据账号自定义登录 URL 或历史类型解析初始导航主页 URL
pub fn get_target_url(account_type: &str) -> &'static str {
    if account_type.eq_ignore_ascii_case("google") {
        "https://accounts.google.com/"
    } else if account_type.eq_ignore_ascii_case("chatgpt") {
        "https://chatgpt.com/"
    } else {
        "https://www.google.com/"
    }
}

pub fn resolve_target_url(account: &AccountEntity, target_url_override: Option<&str>) -> String {
    if let Some(override_url) = target_url_override {
        let trimmed = override_url.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    let custom = account.login_url.trim();
    if !custom.is_empty() {
        if custom.starts_with("http://") || custom.starts_with("https://") {
            return custom.to_string();
        }
        return format!("https://{custom}");
    }
    get_target_url(&account.account_type).to_string()
}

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

pub fn build_browser_launch_args(
    account: &AccountEntity,
    profile_dir: &Path,
    exe_path: &Path,
) -> Vec<String> {
    build_browser_launch_args_with_url(account, profile_dir, exe_path, None)
}

pub fn build_browser_launch_args_with_url(
    account: &AccountEntity,
    profile_dir: &Path,
    exe_path: &Path,
    target_url_override: Option<&str>,
) -> Vec<String> {
    build_browser_launch_args_with_url_and_geo(
        account,
        profile_dir,
        exe_path,
        target_url_override,
        None,
    )
}

fn build_aligned_fingerprint(
    account: &AccountEntity,
    exe_path: Option<&Path>,
) -> FingerprintConfig {
    let mut fp = generate_fingerprint_config(
        &account.id,
        &account.account_email,
        if account.proxy_url.is_empty() {
            None
        } else {
            Some(&account.proxy_url)
        },
        if account.proxy_node.is_empty() {
            None
        } else {
            Some(&account.proxy_node)
        },
        account.node_locked,
        "",
    );
    if let Some(exe) = exe_path {
        if let Some(ver) = detect_chromium_version(exe) {
            align_fingerprint_to_browser_version(&mut fp, &ver);
        }
    }
    fp
}

fn infer_browser_brand(exe_path: Option<&Path>) -> &'static str {
    let Some(p) = exe_path else {
        return "Google Chrome";
    };
    let lower = p.to_string_lossy().to_lowercase();
    if lower.contains("msedge") || lower.contains("edge") {
        "Microsoft Edge"
    } else if lower.contains("brave") {
        "Brave"
    } else if lower.contains("vivaldi") {
        "Vivaldi"
    } else if lower.contains("opera") {
        "Opera"
    } else {
        "Google Chrome"
    }
}

pub fn build_browser_launch_args_with_url_and_geo(
    account: &AccountEntity,
    profile_dir: &Path,
    exe_path: &Path,
    target_url_override: Option<&str>,
    pre_resolved_geo: Option<&GeoProfile>,
) -> Vec<String> {
    let ext_dir = profile_dir.join("fp_ext");
    let fp = build_aligned_fingerprint(account, Some(exe_path));

    let resolved_geo;
    let geo = match pre_resolved_geo {
        Some(g) => g,
        None => {
            resolved_geo = resolve_geo_profile(account);
            &resolved_geo
        }
    };

    let mut target_url = resolve_target_url(account, target_url_override);

    // 对 Google 登录与 OAuth 授权页面，若无 hl 参数则智能对齐出口语言 (例如 hl=zh-TW)，确保页面呈现原生繁体
    if (target_url.contains("accounts.google.com") || target_url.contains("myaccount.google.com"))
        && !target_url.contains("hl=")
    {
        let sep = if target_url.contains('?') { "&" } else { "?" };
        let geo_lang = &geo.lang_code;
        target_url = format!("{target_url}{sep}hl={geo_lang}");
    }

    // 对 OAuth 认证链，自动将所选账号的邮箱追加为 login_hint，确保登录后精准预选目标账号并直达对应授权许可页
    if (target_url.contains("accounts.google.com/o/oauth2") || target_url.contains("/oauth2/"))
        && !target_url.contains("login_hint=")
        && !account.account_email.trim().is_empty()
    {
        let sep = if target_url.contains('?') { "&" } else { "?" };
        let mut encoded = String::new();
        for b in account.account_email.trim().bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    encoded.push(b as char)
                }
                _ => encoded.push_str(&format!("%{b:02X}")),
            }
        }
        target_url = format!("{target_url}{sep}login_hint={encoded}");
    }

    let profile_path = profile_dir.to_string_lossy();
    let ext_path = ext_dir.to_string_lossy();

    let mut args = vec![
        exe_path.to_string_lossy().to_string(),
        format!("--user-data-dir={profile_path}"),
        format!("--load-extension={ext_path}"),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-sync".to_string(),
        // 允许原生密码库/密码箱弹窗，不传递 --disable-save-password-bubble
        "--disable-background-networking".to_string(),
        "--disable-component-update".to_string(),
        "--disable-domain-reliability".to_string(),
        "--disable-blink-features=AutomationControlled".to_string(),
        format!(
            "--disk-cache-size={}",
            crate::constants::DISK_CACHE_SIZE_BYTES
        ),
        format!(
            "--media-cache-size={}",
            crate::constants::MEDIA_CACHE_SIZE_BYTES
        ),
        "--disable-infobars".to_string(),
        // WebRTC 强防护（防止真实 IP / 局域网 IP 穿透代理泄漏）
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
        "--webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
        "--enforce-webrtc-ip-permission-check".to_string(),
        // WebRTC 局域网 IP 防泄漏纠偏 (SEC-02)：启用 mDNS 混淆隐藏真实内网私网 IP，绝不禁用
        "--enable-features=WebRtcHideLocalIpsWithMdns".to_string(),
        // DNS 远程解析、局域网广播与 DoH 穿透防护：禁用 MediaRouter (Chromecast LAN 嗅探)、AsyncDns、DoH、后台优化模型下载，并关闭 QUIC 防止 UDP 绕行代理
        "--disable-features=OptimizationHints,OptimizationGuideModelDownloading,OptimizationHintsFetching,Translate,DnsOverHttps,AsyncDns,MediaRouter"
            .to_string(),
        "--no-pings".to_string(),
        "--disable-quic".to_string(),
    ];

    if !fp.proxy.is_empty() {
        let proxy_server = &fp.proxy;
        args.push(format!("--proxy-server={proxy_server}"));
        // 代理回环与绕行规则规范化 (SEC-06)：明确标准写法，确保本地 OAuth 回调直连穿透 (含 IPv6 回环)
        args.push("--proxy-bypass-list=127.0.0.1;[::1];localhost;*.local;<local>".to_string());
    }

    let tz = &geo.timezone;
    let lang = &geo.lang_code;
    args.push(format!("--timezone={tz}"));
    args.push(format!("--lang={lang}"));

    // 若检测为 Edge，同步对齐 Edg/ 版本标识，避免 Sec-CH-UA 客户端提示与 UA 发生物理冲突
    let mut ua = fp.user_agent.clone();
    let exe_lower = exe_path.to_string_lossy().to_lowercase();
    if (exe_lower.contains("msedge") || exe_lower.contains("edge")) && !ua.contains("Edg/") {
        ua = format!("{ua} Edg/{}", fp.chrome_version);
    }
    args.push(format!("--user-agent={ua}"));

    // 注入窗口几何比例尺寸，杜绝 outerWidth 大于屏幕分辨率的物理矛盾 (SEC-01)
    let win_w = ((fp.screen_width as f32) * 0.85).round() as u32;
    let win_h = ((fp.screen_height as f32) * 0.85).round() as u32;
    args.push(format!("--window-size={win_w},{win_h}"));

    args.push(target_url);
    args
}

pub fn prepare_profile_dir(data_dir: &Path, account: &AccountEntity) -> Result<PathBuf, String> {
    prepare_profile_dir_with_geo(data_dir, account, None)
}

pub fn prepare_profile_dir_with_geo(
    data_dir: &Path,
    account: &AccountEntity,
    pre_resolved_geo: Option<&GeoProfile>,
) -> Result<PathBuf, String> {
    prepare_profile_dir_full(data_dir, account, pre_resolved_geo, None)
}

pub fn prepare_profile_dir_full(
    data_dir: &Path,
    account: &AccountEntity,
    pre_resolved_geo: Option<&GeoProfile>,
    exe_path: Option<&Path>,
) -> Result<PathBuf, String> {
    let clean_id: String = account
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let profile_dir = data_dir.join("browsers").join(format!("acc_{clean_id}"));
    let ext_dir = profile_dir.join("fp_ext");

    std::fs::create_dir_all(&ext_dir).map_err(|e| format!("Failed to create profile dir: {e}"))?;

    let fp = build_aligned_fingerprint(account, exe_path);
    let browser_brand = infer_browser_brand(exe_path);

    let resolved_geo;
    let geo = match pre_resolved_geo {
        Some(g) => g,
        None => {
            resolved_geo = resolve_geo_profile(account);
            &resolved_geo
        }
    };

    // 0. 写入/更新 Default/Preferences 配置（语言首选项、WebRTC 本地策略）
    let default_dir = profile_dir.join("Default");
    let _ = std::fs::create_dir_all(&default_dir);

    let prefs_path = default_dir.join("Preferences");
    let mut prefs: serde_json::Value = if prefs_path.exists() {
        std::fs::read_to_string(&prefs_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| serde_json::json!({}))
    } else {
        serde_json::json!({})
    };

    if let Some(obj) = prefs.as_object_mut() {
        obj.insert(
            "webrtc".to_string(),
            serde_json::json!({
                "ip_handling_policy": "disable_non_proxied_udp"
            }),
        );
        obj.insert(
            "intl".to_string(),
            serde_json::json!({
                "accept_languages": &geo.accept_languages,
                "selected_languages": &geo.lang_code
            }),
        );
    }

    if let Ok(prefs_str) = serde_json::to_string(&prefs) {
        let _ = std::fs::write(&prefs_path, prefs_str);
    }

    // 1. Write manifest.json with privacy and storage permissions (禁止写入明文账号邮箱到磁盘清单)
    let manifest = serde_json::json!({
        "manifest_version": 3,
        "name": format!("Fingerprint & AutoLogin ({})", fp.profile_code),
        "version": "1.1.0",
        "description": format!("Hardware fingerprint & auto-login profile ({})", fp.profile_code),
        "permissions": ["tabs", "privacy", "storage"],
        "host_permissions": ["<all_urls>"],
        "background": {
            "service_worker": "background.js"
        },
        "content_scripts": [
            {
                "matches": ["<all_urls>"],
                "js": ["inject.js"],
                "run_at": "document_start",
                "world": "MAIN",
                "all_frames": true
            },
            {
                "matches": ["<all_urls>"],
                "js": ["autologin.js"],
                "run_at": "document_idle",
                "all_frames": false
            }
        ]
    });

    let manifest_bytes = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("Failed to serialize manifest.json: {e}"))?;
    std::fs::write(ext_dir.join("manifest.json"), manifest_bytes)
        .map_err(|e| format!("Failed to write manifest.json: {e}"))?;

    // 1.5 Write background.js to enforce WebRTC non-proxied UDP block and tab closing
    let bg_code = r#"// Fingerprint AutoLogin Background Worker
try {
    if (chrome.privacy && chrome.privacy.network && chrome.privacy.network.webRTCIPHandlingPolicy) {
        chrome.privacy.network.webRTCIPHandlingPolicy.set({ value: 'disable_non_proxied_udp' });
    }
} catch (_) {}

chrome.runtime.onMessage.addListener((request, sender, sendResponse) => {
    if (request && (request.action === 'close_window' || request.action === 'close_tab')) {
        if (sender && sender.tab && sender.tab.id) {
            chrome.tabs.remove(sender.tab.id);
        }
    }
});
"#;
    std::fs::write(ext_dir.join("background.js"), bg_code)
        .map_err(|e| format!("Failed to write background.js: {e}"))?;

    // 2. Build inject.js with injected config (including timezone, locale, languages)
    let cfg_json = serde_json::json!({
        "profileCode": fp.profile_code,
        "vendor": fp.webgl_vendor,
        "renderer": fp.webgl_renderer,
        "cpu": fp.cpu_cores,
        "memory": fp.memory_gb,
        "screenW": fp.screen_width,
        "screenH": fp.screen_height,
        "canvasSeed": fp.canvas_seed,
        "audioSeed": fp.audio_seed,
        "timezone": geo.timezone,
        "locale": geo.locale,
        "languages": geo.languages,
        "platform": fp.platform,
        "navPlatform": fp.nav_platform,
        "architecture": fp.architecture,
        "devicePixelRatio": fp.device_pixel_ratio,
        "chromeVersion": fp.chrome_version,
        "browserBrand": browser_brand,
    });

    let raw_inject = include_str!(env!("AM_CDP_INJECT_PATH"));
    let cfg_str = serde_json::to_string(&cfg_json)
        .map_err(|e| format!("Failed to serialize inject config: {e}"))?;
    let inject_content = if raw_inject.contains("globalThis.__KV_FP_CONFIG_INJECTED__") {
        raw_inject.replace("globalThis.__KV_FP_CONFIG_INJECTED__", &cfg_str)
    } else if raw_inject.contains("/*__KV_FP_CONFIG_INJECTED__*/") {
        raw_inject.replace("/*__KV_FP_CONFIG_INJECTED__*/", &format!("{cfg_str} ||"))
    } else {
        format!("const __EMBEDDED_FP = {cfg_str};\n{raw_inject}")
    };
    std::fs::write(ext_dir.join("inject.js"), inject_content)
        .map_err(|e| format!("Failed to write inject.js: {e}"))?;

    // 3. Build autologin.js with injected auth payload (封闭于闭包局部，杜绝全局 window 泄露)
    let gw_info = crate::server::get_runtime_gateway_info();
    let auth_json = serde_json::json!({
        "accountType": account.account_type,
        "account": account.account_email,
        "maskedAccount": account.account_email,
        "password": account.password,
        "recoveryEmail": account.recovery_email,
        "secretKey": account.two_factor_secret,
        "initialSecretKey": account.initial_two_factor_secret,
        "twofaModified": account.twofa_modified,
        "profileCode": fp.profile_code,
        "proxyNode": fp.proxy_node,
        "gatewayPort": gw_info.port,
        "gatewayToken": gw_info.token,
    });

    let raw_autologin = include_str!(env!("AM_CDP_AUTOLOGIN_PATH"));
    let auth_str = serde_json::to_string(&auth_json)
        .map_err(|e| format!("Failed to serialize autologin auth: {e}"))?;
    let autologin_content = if raw_autologin.contains("globalThis.__KV_AUTH_INJECTED__") {
        raw_autologin.replace("globalThis.__KV_AUTH_INJECTED__", &auth_str)
    } else if raw_autologin.contains("/*__KV_AUTH_INJECTED__*/") {
        raw_autologin.replace("/*__KV_AUTH_INJECTED__*/", &format!("{auth_str} ||"))
    } else {
        format!("const __EMBEDDED_AUTH = {auth_str};\n{raw_autologin}")
    };
    std::fs::write(ext_dir.join("autologin.js"), autologin_content)
        .map_err(|e| format!("Failed to write autologin.js: {e}"))?;

    Ok(profile_dir)
}

pub fn launch_account_browser(
    account: &AccountEntity,
    data_dir: &Path,
) -> Result<LaunchResult, String> {
    launch_account_browser_with_options(account, data_dir, None, true)
}

pub fn launch_account_browser_with_url(
    account: &AccountEntity,
    data_dir: &Path,
    target_url_override: Option<&str>,
) -> Result<LaunchResult, String> {
    launch_account_browser_with_options(account, data_dir, target_url_override, true)
}

pub fn launch_account_browser_with_options(
    account: &AccountEntity,
    data_dir: &Path,
    target_url_override: Option<&str>,
    sync_host_passwords: bool,
) -> Result<LaunchResult, String> {
    let mut effective_acc = account.clone();
    let needs_proxy_url = effective_acc.proxy_url.trim().is_empty();
    let dead_saved_proxy =
        !needs_proxy_url && !crate::proxy::is_proxy_url_reachable(&effective_acc.proxy_url);
    let has_builtin_policy_node = crate::proxy::is_builtin_clash_policy(&effective_acc.proxy_node);
    if needs_proxy_url || dead_saved_proxy || has_builtin_policy_node {
        let (alloc_url, alloc_node) =
            crate::proxy::auto_allocate_proxy(Some(&effective_acc.account_type));
        if needs_proxy_url {
            effective_acc.proxy_url = alloc_url;
        } else if dead_saved_proxy {
            log_warn!(
                "[BROWSER] Saved loopback proxy {} is unreachable; dynamically switching to live proxy '{}'",
                effective_acc.proxy_url,
                alloc_url
            );
            effective_acc.proxy_url = alloc_url;
        }
        if effective_acc.proxy_node.trim().is_empty() || has_builtin_policy_node {
            effective_acc.proxy_node = alloc_node;
        }
        log_info!(
            "[BROWSER] Auto-assigned proxy for account launch: url={}, node={}",
            effective_acc.proxy_url,
            effective_acc.proxy_node
        );
    }

    log_info!(
        "[BROWSER] Launching isolated browser profile: email={}, id={}, proxy={}, node={}, has_override_url={}",
        mask_email_for_log(&effective_acc.account_email),
        effective_acc.id,
        effective_acc.proxy_url,
        effective_acc.proxy_node,
        target_url_override.is_some()
    );

    let exe = find_chromium_executable().ok_or_else(|| {
        let msg = get_missing_browser_error_message();
        log_error!("[BROWSER] Chromium executable not found on host platform");
        msg
    })?;

    // 单一解析 GeoIP 特征并复用，杜绝重复外部网络探测
    let geo = resolve_geo_profile(&effective_acc);
    let profile_dir = prepare_profile_dir_full(data_dir, &effective_acc, Some(&geo), Some(&exe))?;
    if sync_host_passwords {
        sync_browser_password_vault(&profile_dir, &exe);
    } else {
        log_info!("[BROWSER] Host browser password sync disabled; keeping sandbox fully isolated");
    }
    let args = build_browser_launch_args_with_url_and_geo(
        &effective_acc,
        &profile_dir,
        &exe,
        target_url_override,
        Some(&geo),
    );

    let fp = build_aligned_fingerprint(&effective_acc, Some(&exe));

    let target_url = resolve_target_url(&effective_acc, target_url_override);

    log_info!(
        "[BROWSER] Launch arguments generated: exe={exe}, profile_code={fp_code}, argc={argc}",
        exe = exe.display(),
        fp_code = fp.profile_code,
        argc = args.len()
    );

    // 多账号并发与同端口节点切换防冲突预警 (SEC-03, SEC-08)
    let proxy_port = extract_proxy_port(&effective_acc.proxy_url);
    let active_sessions = prune_and_get_active_sessions();
    let collision_warning = detect_proxy_port_collision(
        &effective_acc.id,
        &effective_acc.account_email,
        proxy_port,
        &effective_acc.proxy_node,
        &active_sessions,
    );

    if collision_warning.is_some() {
        log_warn!(
            "[BROWSER] Proxy port collision detected for port {:?} (account_id={}, node={})",
            proxy_port,
            effective_acc.id,
            effective_acc.proxy_node
        );
    }

    // 启动前联动：若账号指定了代理节点，自动尝试将本地 Clash 策略组对齐切换至目标节点
    // 关键加固：若检测到同端口节点冲突，主动跳过/阻断自动切换，保全后台在线账号的会话连接，防范封号与 IP 漂移
    let can_auto_switch_node = !effective_acc.proxy_node.trim().is_empty()
        && !crate::proxy::is_builtin_clash_policy(&effective_acc.proxy_node);
    if collision_warning.is_none() && can_auto_switch_node {
        let _ = crate::proxy::execute_switch_clash_node_auto(&effective_acc.proxy_node);
    } else if collision_warning.is_some() && can_auto_switch_node {
        log_warn!(
            "[BROWSER] Blocked automatic Clash node switch due to proxy port collision to protect active session connectivity"
        );
    }

    let mut cmd = std::process::Command::new(&exe);
    cmd.args(&args[1..]);
    cmd.current_dir(&profile_dir);
    // 操作系统进程时区与语言环境变量注入 (SEC-07)：对齐 OS C 运行时与 V8 引擎底层时钟
    cmd.env("TZ", &geo.timezone);
    let full_locale = format!("{}.UTF-8", geo.lang_code.replace('-', "_"));
    cmd.env("LANG", &full_locale);
    cmd.env("LC_ALL", &full_locale);

    match cmd.spawn() {
        Ok(mut child) => {
            let pid = child.id();
            log_info!(
                "[BROWSER] Isolated browser process spawned: PID={pid}, profile_dir={profile_path}",
                pid = pid,
                profile_path = profile_dir.display()
            );

            // 注册活跃浏览器会话
            register_browser_session(
                &effective_acc.id,
                &effective_acc.account_email,
                pid,
                proxy_port,
                &effective_acc.proxy_node,
            );

            // 子进程退出回收与明文凭据擦除：窗口关闭后立即清理扩展内残留密码/2FA 并注销活跃会话
            let acc_id_reap = effective_acc.id.clone();
            let profile_dir_reap = profile_dir.clone();
            std::thread::spawn(move || {
                let _ = child.wait();
                unregister_browser_session(&acc_id_reap);
                scrub_profile_autologin_if_inactive(&profile_dir_reap, &acc_id_reap);
            });

            Ok(LaunchResult {
                ok: true,
                profile_dir: profile_dir.to_string_lossy().to_string(),
                browser_path: exe.to_string_lossy().to_string(),
                profile_code: fp.profile_code,
                target_url,
                error: None,
                warning: collision_warning,
            })
        }
        Err(e) => {
            let msg = format!("Failed to spawn browser process: {e}");
            log_error!("[BROWSER] {}", msg);
            Err(msg)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_launch_args() {
        let account = AccountEntity {
            id: "42".into(),
            account_email: "test@gmail.com".into(),
            account_type: "Google".into(),
            proxy_url: "http://127.0.0.1:7890".into(),
            ..Default::default()
        };

        let profile_dir = PathBuf::from("C:\\temp\\acc_42");
        let exe = PathBuf::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
        let args = build_browser_launch_args(&account, &profile_dir, &exe);

        assert_eq!(args[0], exe.to_string_lossy());
        assert!(args.iter().any(|a| a.starts_with("--user-data-dir=")));
        assert!(args.iter().any(|a| a.starts_with("--load-extension=")));
        assert!(args
            .iter()
            .any(|a| a == "--disable-blink-features=AutomationControlled"));
        assert!(args
            .iter()
            .any(|a| a == "--force-webrtc-ip-handling-policy=disable_non_proxied_udp"));
        assert!(args
            .iter()
            .any(|a| a == "--enable-features=WebRtcHideLocalIpsWithMdns"));
        assert!(!args
            .iter()
            .any(|a| a.contains("disable-features=WebRtcHideLocalIpsWithMdns")));
        assert!(args
            .iter()
            .any(|a| a == "--proxy-server=http://127.0.0.1:7890"));
        let bypass_rule = "--proxy-bypass-list=127.0.0.1;[::1];localhost;*.local;<local>";
        assert!(args.iter().any(|a| a == bypass_rule));
        // 确保不携带未经支持的诊断参数，杜绝顶部警告黄条
        assert!(!args.iter().any(|a| a.starts_with("--host-resolver-rules=")));
        assert!(args.iter().any(|a| a.starts_with("--user-agent=")));
        assert!(args
            .last()
            .unwrap()
            .starts_with("https://accounts.google.com/"));
    }

    #[test]
    fn test_build_launch_args_with_oauth_and_geo() {
        let account = AccountEntity {
            id: "43".into(),
            account_email: "oauth_test@gmail.com".into(),
            account_type: "Google".into(),
            proxy_url: "http://127.0.0.1:8330".into(),
            proxy_node: "🇺🇸 洛杉矶专线-01".into(),
            ..Default::default()
        };

        let profile_dir = PathBuf::from("C:\\temp\\acc_43");
        let exe = PathBuf::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
        let oauth_url = "https://accounts.google.com/o/oauth2/v2/auth?client_id=123&redirect_uri=http://127.0.0.1:8321/cb";
        let args =
            build_browser_launch_args_with_url(&account, &profile_dir, &exe, Some(oauth_url));

        assert!(args
            .last()
            .unwrap()
            .starts_with("https://accounts.google.com/o/oauth2/v2/auth"));
        assert!(args.last().unwrap().contains("hl=en-US"));
        assert!(args
            .iter()
            .any(|a| a == "--proxy-server=http://127.0.0.1:8330"));
        let bypass_rule = "--proxy-bypass-list=127.0.0.1;[::1];localhost;*.local;<local>";
        assert!(args.iter().any(|a| a == bypass_rule));
        assert!(args.iter().any(|a| a == "--timezone=America/Los_Angeles"));
        assert!(args.iter().any(|a| a == "--lang=en-US"));
    }

    #[test]
    fn test_prepare_profile_dir() {
        let temp_dir = std::env::temp_dir().join(format!("test_fp_{}", uuid::Uuid::new_v4()));
        let account = AccountEntity {
            id: "99".into(),
            account_email: "test99@gmail.com".into(),
            password: "mypassword123".into(),
            two_factor_secret: "JBSWY3DPEHPK3PXP".into(),
            account_type: "ChatGPT".into(),
            ..Default::default()
        };

        let res = prepare_profile_dir(&temp_dir, &account);
        assert!(res.is_ok());
        let p_dir = res.unwrap();
        let ext_dir = p_dir.join("fp_ext");

        assert!(ext_dir.join("manifest.json").exists());
        assert!(ext_dir.join("inject.js").exists());
        assert!(ext_dir.join("autologin.js").exists());
        assert!(ext_dir.join("background.js").exists());

        let manifest_content = std::fs::read_to_string(ext_dir.join("manifest.json")).unwrap();
        assert!(manifest_content.contains("manifest_version"));
        assert!(!manifest_content.contains("test99@gmail.com"));
        assert!(manifest_content.contains("FP-"));

        let autologin_content = std::fs::read_to_string(ext_dir.join("autologin.js")).unwrap();
        assert!(autologin_content.contains("mypassword123"));
        assert!(autologin_content.contains("JBSWY3DPEHPK3PXP"));
        // 关键安全验证 (SEC-09): 杜绝在 window 上挂载明文凭据或全局特征变量
        assert!(!autologin_content.contains("window.__KV_AUTH ="));

        let inject_content = std::fs::read_to_string(ext_dir.join("inject.js")).unwrap();
        assert!(!inject_content.contains("window.__KV_FP_CONFIG ="));
        assert!(inject_content.contains("\"platform\":"));
        assert!(inject_content.contains("\"navPlatform\":"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_browser_launch_args_anti_leak_and_dns_protection() {
        let account = AccountEntity {
            id: "acc_anti_leak_test".into(),
            account_email: "leaktest@gmail.com".into(),
            proxy_url: "socks5://127.0.0.1:10808".into(),
            proxy_node: "US-Node".into(),
            account_type: "Google".into(),
            ..Default::default()
        };
        let dummy_profile = Path::new("C:\\temp\\dummy_profile");
        let dummy_exe = Path::new("C:\\dummy\\chrome.exe");

        let args = build_browser_launch_args(&account, dummy_profile, dummy_exe);

        // 验证局域网拓扑扫描与后台优化关闭
        assert!(args.iter().any(|a| a.contains("MediaRouter")));

        // 验证彻底清除测试自动化与破坏原生凭据/安全的危险标志 (杜绝 Google Botguard 拦截)
        assert!(!args.iter().any(|a| a == "--test-type"));
        assert!(!args.iter().any(|a| a == "--silent-debugger-extension-api"));
        assert!(!args.iter().any(|a| a == "--password-store=basic"));
        assert!(!args.iter().any(|a| a == "--use-mock-keychain"));
        assert!(!args.iter().any(|a| a == "--disable-speech-api"));
        assert!(!args
            .iter()
            .any(|a| a == "--disable-client-side-phishing-detection"));
        assert!(!args.iter().any(|a| a == "--disable-breakpad"));
        assert!(!args
            .iter()
            .any(|a| a == "--disable-component-extensions-with-background-pages"));
    }

    #[test]
    fn test_oauth_url_args_with_login_hint() {
        let account = AccountEntity {
            id: "test-oauth-id".into(),
            account_email: "developer.test@gmail.com".into(),
            account_type: "Google".into(),
            ..Default::default()
        };
        let dummy_profile = Path::new("C:\\temp\\dummy_profile");
        let dummy_exe = Path::new("C:\\dummy\\msedge.exe");
        let oauth_url = "https://accounts.google.com/o/oauth2/v2/auth?client_id=123&redirect_uri=http://127.0.0.1:41321/cb&response_type=code";

        let args =
            build_browser_launch_args_with_url(&account, dummy_profile, dummy_exe, Some(oauth_url));
        let final_url = args.last().unwrap();

        assert!(final_url.contains("accounts.google.com/o/oauth2/v2/auth"));
        assert!(final_url.contains("login_hint=developer.test%40gmail.com"));
        assert!(final_url.contains("hl="));
        assert!(args
            .iter()
            .any(|a| a.starts_with("--user-agent=") && a.contains("Edg/")));
    }

    #[test]
    fn test_sync_browser_password_vault_protects_existing_data() {
        let temp_dir =
            std::env::temp_dir().join(format!("test_vault_prot_{}", uuid::Uuid::new_v4()));
        let default_dir = temp_dir.join("Default");
        std::fs::create_dir_all(&default_dir).unwrap();

        // 预设沙箱中已存在的凭据和 MSA 同步文件
        let dst_login = default_dir.join("Login Data");
        let dst_msa = default_dir.join("Login Data For Account");
        let dst_msa_wal = default_dir.join("Login Data For Account-wal");
        std::fs::write(&dst_login, b"ORIGINAL_SANDBOX_LOGIN_DATA").unwrap();
        std::fs::write(&dst_msa, b"LEFTOVER_MSA_ACCOUNT_DATA").unwrap();
        std::fs::write(&dst_msa_wal, b"LEFTOVER_MSA_WAL_DATA").unwrap();

        let dummy_exe = PathBuf::from("chrome.exe");
        sync_browser_password_vault(&temp_dir, &dummy_exe);

        // 验证沙箱内 Login Data 未被擦除/覆写
        let login_content = std::fs::read(&dst_login).unwrap();
        assert_eq!(login_content, b"ORIGINAL_SANDBOX_LOGIN_DATA");

        // 验证 MSA 冲突文件全部被安全清理
        assert!(!dst_msa.exists());
        assert!(!dst_msa_wal.exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_resolve_linux_user_data() {
        let uid = uuid::Uuid::new_v4();
        let temp_home = std::env::temp_dir().join(format!("test_linux_home_{uid}"));
        let config_dir = temp_home.join(".config");
        std::fs::create_dir_all(&config_dir).unwrap();

        // Edge 规范路径
        let edge = resolve_linux_user_data(&temp_home, None, true, false);
        assert_eq!(edge, Some(config_dir.join("microsoft-edge")));

        // 默认 Chrome 路径
        let chrome_default = resolve_linux_user_data(&temp_home, None, false, true);
        assert_eq!(chrome_default, Some(config_dir.join("google-chrome")));

        // 模拟 chromium 存在但 google-chrome 不存在
        let chromium_dir = config_dir.join("chromium");
        std::fs::create_dir_all(&chromium_dir).unwrap();
        let chrome_fallback = resolve_linux_user_data(&temp_home, None, false, true);
        assert_eq!(chrome_fallback, Some(chromium_dir));

        let _ = std::fs::remove_dir_all(&temp_home);
    }

    #[test]
    fn test_resolve_macos_user_data() {
        let uid = uuid::Uuid::new_v4();
        let temp_home = std::env::temp_dir().join(format!("test_mac_home_{uid}"));
        let app_support = temp_home.join("Library").join("Application Support");
        std::fs::create_dir_all(&app_support).unwrap();

        // Edge
        let edge = resolve_macos_user_data(&temp_home, "msedge");
        assert_eq!(edge, Some(app_support.join("Microsoft Edge")));

        // Brave
        let brave = resolve_macos_user_data(&temp_home, "brave");
        assert_eq!(
            brave,
            Some(app_support.join("BraveSoftware").join("Brave-Browser"))
        );

        // Arc
        let arc = resolve_macos_user_data(&temp_home, "arc");
        assert_eq!(arc, Some(app_support.join("Arc").join("User Data")));

        // Chromium
        let chromium = resolve_macos_user_data(&temp_home, "chromium");
        assert_eq!(chromium, Some(app_support.join("Chromium")));

        // Chrome
        let chrome = resolve_macos_user_data(&temp_home, "google chrome");
        assert_eq!(chrome, Some(app_support.join("Google").join("Chrome")));

        let _ = std::fs::remove_dir_all(&temp_home);
    }

    #[test]
    fn test_build_launch_args_window_size_and_domain_proxy() {
        let account = AccountEntity {
            id: "domain_proxy_test".into(),
            account_email: "domain_proxy@gmail.com".into(),
            proxy_url: "http://hk-proxy.example.com:8080".into(),
            account_type: "Google".into(),
            ..Default::default()
        };
        let dummy_profile = Path::new("C:\\temp\\dummy_profile");
        let dummy_exe = Path::new("C:\\dummy\\chrome.exe");

        let args = build_browser_launch_args(&account, dummy_profile, dummy_exe);

        // 验证窗口几何初始尺寸注入
        assert!(args.iter().any(|a| a.starts_with("--window-size=")));

        // 验证代理服务器参数注入且不携带触发警告条的 --host-resolver-rules
        assert!(args
            .iter()
            .any(|a| a == "--proxy-server=http://hk-proxy.example.com:8080"));
        assert!(!args.iter().any(|a| a.starts_with("--host-resolver-rules=")));
        assert!(args.iter().any(|a| a == "--disable-quic"));
    }

    #[test]
    fn test_scrub_profile_autologin_removes_plaintext_secrets() {
        let temp_dir = std::env::temp_dir().join(format!("test_scrub_{}", uuid::Uuid::new_v4()));
        let account = AccountEntity {
            id: "scrub99".into(),
            account_email: "sensitive@gmail.com".into(),
            password: "UltraSecretPassword123!".into(),
            two_factor_secret: "JBSWY3DPEHPK3PXP".into(),
            recovery_email: "rec@outlook.com".into(),
            ..Default::default()
        };

        let profile_dir = prepare_profile_dir(&temp_dir, &account).unwrap();
        let autologin_path = profile_dir.join("fp_ext").join("autologin.js");
        let before = std::fs::read_to_string(&autologin_path).unwrap();
        assert!(before.contains("UltraSecretPassword123!"));

        scrub_profile_autologin(&profile_dir);
        let after = std::fs::read_to_string(&autologin_path).unwrap();
        assert!(!after.contains("UltraSecretPassword123!"));
        assert!(!after.contains("JBSWY3DPEHPK3PXP"));
        assert!(!after.contains("rec@outlook.com"));
        assert!(after.contains("__KV_AUTH_INJECTED__"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_mask_email_for_log() {
        assert_eq!(mask_email_for_log("alice@gmail.com"), "al***@gmail.com");
        assert_eq!(mask_email_for_log("a@b.io"), "a***@b.io");
        assert_eq!(mask_email_for_log(""), "");
        assert_eq!(mask_email_for_log("rawtoken"), "***");
    }
}
