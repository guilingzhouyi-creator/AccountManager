//! Module: Browser Sandbox Launcher & Extension Injector
//! File Path: src-tauri/src/browser/launcher/mod.rs
//! Architecture Role: Process Execution & Isolated Environment Lifecycle
//! Dependencies & Triggers:
//!   - Triggered via Tauri commands: `commands::launch_account_browser()`.
//!   - Coordinates with `detector`, `fingerprint`, `geo`, and `proxy` subsystems.
//!
//! Responsibilities:
//!   - Prepare sandbox directories with isolated profiles and embedded extensions.
//!   - Mount local password database (Login Data / Web Data) for autofill support via `vault_sync`.
//!   - Spawn Chromium child processes with hardened WebRTC and anti-tracking CLI flags.
//!
//! Exit Semantics & Design Rationale:
//!   - Returns `Result<LaunchResult, String>` with process launch status.
//!   - Human-Recoverable Operations Protocol:
//!     - Missing Browser: System alerts user with prescriptive OS download directions.
//!   - Agent Quick Reference:
//!     - Primary functions: `launch_account_browser()`, `build_browser_launch_args()`

#[cfg(test)]
mod tests;
pub mod vault_sync;

pub use vault_sync::*;

use super::detector::{
    detect_chromium_version, find_chromium_executable, get_missing_browser_error_message,
};
use super::fingerprint::{
    align_fingerprint_to_browser_version, generate_fingerprint_config, FingerprintConfig,
};
use super::geo::{resolve_geo_profile, GeoProfile};
pub use super::session::{
    detect_proxy_port_collision, extract_proxy_port, get_browser_registry, is_process_alive,
    prune_and_get_active_sessions, register_browser_session, unregister_browser_session,
    ActiveBrowserSession,
};
use crate::models::AccountEntity;
use crate::{log_error, log_info, log_warn};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_proxy_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_proxy_node: Option<String>,
    #[serde(default)]
    pub proxy_rebound: bool,
}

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
        "accountId": account.id,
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
    let mut proxy_rebound = false;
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
        proxy_rebound = effective_acc.proxy_url != account.proxy_url
            || effective_acc.proxy_node != account.proxy_node;
        log_info!(
            "[BROWSER] Auto-assigned proxy for account launch: url={}, node={}, rebound={}",
            effective_acc.proxy_url,
            effective_acc.proxy_node,
            proxy_rebound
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
                effective_proxy_url: (!effective_acc.proxy_url.trim().is_empty())
                    .then(|| effective_acc.proxy_url.clone()),
                effective_proxy_node: (!effective_acc.proxy_node.trim().is_empty())
                    .then(|| effective_acc.proxy_node.clone()),
                proxy_rebound,
            })
        }
        Err(e) => {
            let msg = format!("Failed to spawn browser process: {e}");
            log_error!("[BROWSER] {}", msg);
            Err(msg)
        }
    }
}
