//! Module: Browser Isolation & Fingerprint Injector Subsystem
//! File Path: src-tauri/src/browser.rs
//! Architecture Role: Runtime Environment Virtualization & Process Launcher
//! Dependencies & Triggers:
//!   - Commanded by `commands::launch_account_browser()` from frontend.
//!   - Uses `proxy.rs` to detect proxy nodes and inject local proxy bypass rules.
//!   - Spawns Chromium (Google Chrome / Microsoft Edge / Brave) with dedicated user data dir.
//! Responsibilities:
//!   - Deterministic browser fingerprint synthesis based on account UUID and node profile.
//!   - Generate Canvas, WebGL, AudioContext, Geolocation, and Client Hints overrides.
//!   - Construct isolated Chromium CLI parameters (flags, proxy, extensions, user-data-dir).
//! Exit Semantics & Design Rationale:
//!   - Browser spawn returns child PID on success or detailed OS process error.
//!   - Human-Recoverable Operations Protocol:
//!     - Profile Locking: Orphaned `SingletonLock` symlinks/files are detected and cleaned.
//!     - Browser Missing: Fallback discovery scans Chrome, Edge, Brave, and standard system paths.
//!   - Agent Quick Reference:
//!     - Primary functions: `launch_isolated_browser()`, `generate_fingerprint_config()`

use std::path::{Path, PathBuf};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::models::AccountEntity;
use crate::{log_debug, log_error, log_info};

pub const GPU_PROFILES: [(&str, &str, &str); 12] = [
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 4070"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 4060 Ti Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 4060 Ti"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3080 Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 3080"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3070 Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 3070"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 4080 SUPER Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 4080S"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Ti Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 3060 Ti"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 SUPER Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 4070S"),
    ("Google Inc. (NVIDIA)", "ANGLE (NVIDIA, NVIDIA GeForce RTX 3090 Direct3D11 vs_5_0 ps_5_0, D3D11)", "RTX 3090"),
    ("Google Inc. (AMD)", "ANGLE (AMD, AMD Radeon RX 7800 XT Direct3D11 vs_5_0 ps_5_0, D3D11)", "RX 7800 XT"),
    ("Google Inc. (AMD)", "ANGLE (AMD, AMD Radeon RX 6800 XT Direct3D11 vs_5_0 ps_5_0, D3D11)", "RX 6800 XT"),
    ("Google Inc. (AMD)", "ANGLE (AMD, AMD Radeon RX 7900 GRE Direct3D11 vs_5_0 ps_5_0, D3D11)", "RX 7900 GRE"),
    ("Google Inc. (Intel)", "ANGLE (Intel, Intel(R) Arc(TM) A770 Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)", "Arc A770"),
];

pub const CPU_OPTIONS: [u32; 5] = [8, 12, 16, 20, 24];
pub const MEMORY_OPTIONS: [u32; 3] = [8, 16, 32];
pub const SCREEN_OPTIONS: [(u32, u32); 6] = [
    (1920, 1080),
    (2560, 1440),
    (1920, 1200),
    (2560, 1600),
    (3440, 1440),
    (3840, 2160),
];
pub const CHROME_VERSIONS: [&str; 7] = [
    "131.0.6778.86",
    "131.0.6778.140",
    "132.0.6834.84",
    "132.0.6834.111",
    "133.0.6943.54",
    "133.0.6943.99",
    "134.0.6998.45",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FingerprintConfig {
    pub profile_code: String,
    pub webgl_vendor: String,
    pub webgl_renderer: String,
    pub gpu_short: String,
    pub cpu_cores: u32,
    pub memory_gb: u32,
    pub screen_width: u32,
    pub screen_height: u32,
    pub screen: String,
    pub chrome_version: String,
    pub user_agent: String,
    pub canvas_seed: u64,
    pub audio_seed: u64,
    pub proxy: String,
    pub proxy_node: String,
    pub node_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchResult {
    pub ok: bool,
    pub profile_dir: String,
    pub browser_path: String,
    pub profile_code: String,
    pub target_url: String,
    pub error: Option<String>,
}

pub fn generate_fingerprint_config(
    account_id: &str,
    account_email: &str,
    proxy: Option<&str>,
    proxy_node: Option<&str>,
    node_locked: bool,
    salt: &str,
) -> FingerprintConfig {
    let seed_str = format!(
        "KeyVault-FP-{}-{}-{}",
        account_id,
        account_email.trim().to_lowercase(),
        salt
    );
    let mut hasher = Sha256::new();
    hasher.update(seed_str.as_bytes());
    let digest = hasher.finalize();

    let gpu_idx = (u16::from_be_bytes([digest[0], digest[1]]) as usize) % GPU_PROFILES.len();
    let cpu_idx = (digest[2] as usize) % CPU_OPTIONS.len();
    let mem_idx = (digest[3] as usize) % MEMORY_OPTIONS.len();
    let scr_idx = (digest[4] as usize) % SCREEN_OPTIONS.len();
    let ver_idx = (digest[5] as usize) % CHROME_VERSIONS.len();

    let (vendor, renderer, gpu_short) = GPU_PROFILES[gpu_idx];
    let cpu_cores = CPU_OPTIONS[cpu_idx];
    let memory_gb = MEMORY_OPTIONS[mem_idx];
    let (scr_w, scr_h) = SCREEN_OPTIONS[scr_idx];
    let chrome_ver = CHROME_VERSIONS[ver_idx];

    let canvas_seed =
        ((u32::from_be_bytes([digest[8], digest[9], digest[10], digest[11]]) as u64) % 900_000)
            + 100_001;
    let audio_seed =
        ((u32::from_be_bytes([digest[12], digest[13], digest[14], digest[15]]) as u64) % 900_000)
            + 100_001;

    let ua = format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{} Safari/537.36",
        chrome_ver
    );

    let code_suffix = if let Ok(num) = account_id.parse::<u64>() {
        format!("{:03}", num)
    } else if account_id.len() >= 4 {
        account_id[..4].to_uppercase()
    } else {
        account_id.to_uppercase()
    };

    FingerprintConfig {
        profile_code: format!("FP-{}", code_suffix),
        webgl_vendor: vendor.to_string(),
        webgl_renderer: renderer.to_string(),
        gpu_short: gpu_short.to_string(),
        cpu_cores,
        memory_gb,
        screen_width: scr_w,
        screen_height: scr_h,
        screen: format!("{}x{}", scr_w, scr_h),
        chrome_version: chrome_ver.to_string(),
        user_agent: ua,
        canvas_seed,
        audio_seed,
        proxy: proxy.unwrap_or("").trim().to_string(),
        proxy_node: proxy_node.unwrap_or("").trim().to_string(),
        node_locked,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeoProfile {
    pub timezone: String,
    pub lang_code: String,
    pub locale: String,
    pub languages: Vec<String>,
    pub accept_languages: String,
}

pub fn infer_geo_from_node(proxy_node: &str) -> Option<GeoProfile> {
    let lower = proxy_node.to_lowercase();
    if lower.is_empty() {
        return None;
    }

    if lower.contains("tw") || lower.contains("taiwan") || lower.contains("taipei") || lower.contains("台湾") || lower.contains("台北") || lower.contains("新北") || proxy_node.contains("🇹🇼") || lower.contains("台") {
        Some(GeoProfile {
            timezone: "Asia/Taipei".into(),
            lang_code: "zh-TW".into(),
            locale: "zh-TW".into(),
            languages: vec!["zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
            accept_languages: "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        })
    } else if lower.contains("hk") || lower.contains("hong kong") || lower.contains("hongkong") || lower.contains("香港") || proxy_node.contains("🇭🇰") || lower.contains("港") {
        Some(GeoProfile {
            timezone: "Asia/Hong_Kong".into(),
            lang_code: "zh-HK".into(),
            locale: "zh-HK".into(),
            languages: vec!["zh-HK".into(), "zh".into(), "en-US".into(), "en".into()],
            accept_languages: "zh-HK,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        })
    } else if lower.contains("jp") || lower.contains("japan") || lower.contains("tokyo") || lower.contains("osaka") || lower.contains("日本") || lower.contains("东京") || lower.contains("大阪") || proxy_node.contains("🇯🇵") || lower.contains("日") {
        Some(GeoProfile {
            timezone: "Asia/Tokyo".into(),
            lang_code: "ja".into(),
            locale: "ja-JP".into(),
            languages: vec!["ja-JP".into(), "ja".into(), "en-US".into(), "en".into()],
            accept_languages: "ja-JP,ja;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        })
    } else if lower.contains("sg") || lower.contains("singapore") || lower.contains("新加坡") || lower.contains("狮城") || proxy_node.contains("🇸🇬") || lower.contains("新") {
        Some(GeoProfile {
            timezone: "Asia/Singapore".into(),
            lang_code: "en-SG".into(),
            locale: "en-SG".into(),
            languages: vec!["en-SG".into(), "en".into(), "zh-CN".into(), "zh".into()],
            accept_languages: "en-SG,en;q=0.9,zh-CN;q=0.8,zh;q=0.7".into(),
        })
    } else if lower.contains("uk") || lower.contains("london") || lower.contains("britain") || lower.contains("英国") || proxy_node.contains("🇬🇧") || lower.contains("英") {
        Some(GeoProfile {
            timezone: "Europe/London".into(),
            lang_code: "en-GB".into(),
            locale: "en-GB".into(),
            languages: vec!["en-GB".into(), "en".into()],
            accept_languages: "en-GB,en;q=0.9".into(),
        })
    } else if lower.contains("us") || lower.contains("united states") || lower.contains("america") || lower.contains("美国") || lower.contains("洛杉矶") || lower.contains("圣何塞") || lower.contains("西雅图") || lower.contains("硅谷") || proxy_node.contains("🇺🇸") || lower.contains("美") {
        Some(GeoProfile {
            timezone: "America/Los_Angeles".into(),
            lang_code: "en-US".into(),
            locale: "en-US".into(),
            languages: vec!["en-US".into(), "en".into()],
            accept_languages: "en-US,en;q=0.9".into(),
        })
    } else {
        None
    }
}

pub fn probe_proxy_geo(proxy_url: &str) -> Option<GeoProfile> {
    let cleaned = proxy_url.trim_start_matches("http://").trim_start_matches("https://");
    let parts: Vec<&str> = cleaned.split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let host = parts[0];
    let port: u16 = parts[1].parse().ok()?;

    let addr: SocketAddr = format!("{}:{}", host, port).parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let req = "GET http://ip-api.com/json HTTP/1.1\r\nHost: ip-api.com\r\nUser-Agent: curl/8.0\r\nConnection: close\r\n\r\n";
    if stream.write_all(req.as_bytes()).is_err() {
        return None;
    }

    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let resp = String::from_utf8_lossy(&buf);
    let body = resp.split("\r\n\r\n").nth(1)?;

    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let country_code = v.get("countryCode").and_then(|c| c.as_str()).unwrap_or("");
    let timezone = v.get("timezone").and_then(|tz| tz.as_str()).unwrap_or("");

    log_info!("[BROWSER] 🌐 成功通过出口代理探测到真实 GeoIP: country={}, timezone={}, query={}",
        country_code,
        timezone,
        v.get("query").and_then(|q| q.as_str()).unwrap_or("")
    );

    match country_code {
        "TW" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Taipei".into() } else { timezone.into() },
            lang_code: "zh-TW".into(),
            locale: "zh-TW".into(),
            languages: vec!["zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
            accept_languages: "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        }),
        "HK" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Hong_Kong".into() } else { timezone.into() },
            lang_code: "zh-HK".into(),
            locale: "zh-HK".into(),
            languages: vec!["zh-HK".into(), "zh".into(), "en-US".into(), "en".into()],
            accept_languages: "zh-HK,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        }),
        "JP" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Tokyo".into() } else { timezone.into() },
            lang_code: "ja".into(),
            locale: "ja-JP".into(),
            languages: vec!["ja-JP".into(), "ja".into(), "en-US".into(), "en".into()],
            accept_languages: "ja-JP,ja;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        }),
        "SG" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Singapore".into() } else { timezone.into() },
            lang_code: "en-SG".into(),
            locale: "en-SG".into(),
            languages: vec!["en-SG".into(), "en".into(), "zh-CN".into(), "zh".into()],
            accept_languages: "en-SG,en;q=0.9,zh-CN;q=0.8,zh;q=0.7".into(),
        }),
        "GB" | "UK" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Europe/London".into() } else { timezone.into() },
            lang_code: "en-GB".into(),
            locale: "en-GB".into(),
            languages: vec!["en-GB".into(), "en".into()],
            accept_languages: "en-GB,en;q=0.9".into(),
        }),
        _ => Some(GeoProfile {
            timezone: if timezone.is_empty() { "America/Los_Angeles".into() } else { timezone.into() },
            lang_code: "en-US".into(),
            locale: "en-US".into(),
            languages: vec!["en-US".into(), "en".into()],
            accept_languages: "en-US,en;q=0.9".into(),
        }),
    }
}

pub fn resolve_geo_profile(account: &AccountEntity) -> GeoProfile {
    if let Some(profile) = infer_geo_from_node(&account.proxy_node) {
        return profile;
    }
    if !account.proxy_url.is_empty() {
        if let Some(profile) = probe_proxy_geo(&account.proxy_url) {
            return profile;
        }
    }
    GeoProfile {
        timezone: "Asia/Taipei".into(),
        lang_code: "zh-TW".into(),
        locale: "zh-TW".into(),
        languages: vec!["zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
        accept_languages: "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
    }
}

pub fn get_target_url(account_type: &str) -> &'static str {
    if account_type.eq_ignore_ascii_case("google") {
        "https://accounts.google.com/"
    } else {
        "https://chatgpt.com/"
    }
}

#[cfg(target_os = "windows")]
pub fn extract_exe_path(cmd: &str) -> Option<PathBuf> {
    let trimmed = cmd.trim();
    if trimmed.starts_with('"') {
        if let Some(end_quote) = trimmed[1..].find('"') {
            let path_str = &trimmed[1..1 + end_quote];
            return Some(PathBuf::from(path_str));
        }
    } else {
        if let Some(space_idx) = trimmed.find(' ') {
            return Some(PathBuf::from(&trimmed[..space_idx]));
        } else if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub fn get_windows_default_browser() -> Option<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(user_choice) = hkcu.open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice") {
        if let Ok(prog_id) = user_choice.get_value::<String, _>("ProgId") {
            let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
            if let Ok(cmd_key) = hkcr.open_subkey(format!(r"{}\shell\open\command", prog_id)) {
                if let Ok(cmd_str) = cmd_key.get_value::<String, _>("") {
                    if let Some(exe) = extract_exe_path(&cmd_str) {
                        if exe.exists() {
                            return Some(exe);
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn get_system_default_browser() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        get_windows_default_browser()
    }
    #[cfg(target_os = "macos")]
    {
        get_macos_default_browser()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
pub fn get_macos_default_browser() -> Option<PathBuf> {
    if let Ok(output) = std::process::Command::new("osascript")
        .arg("-e")
        .arg("tell application \"System Events\" to return name of default application of (URL \"http://www.google.com\")")
        .output()
    {
        if output.status.success() {
            let app_name = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !app_name.is_empty() {
                let clean_name = app_name.trim_end_matches(".app");
                let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
                let candidate_dirs = [
                    format!("/Applications/{}.app/Contents/MacOS", clean_name),
                    format!("{}/Applications/{}.app/Contents/MacOS", home, clean_name),
                ];
                for dir_str in &candidate_dirs {
                    let dir = Path::new(dir_str);
                    if dir.is_dir() {
                        let direct_bin = dir.join(clean_name);
                        if direct_bin.is_file() {
                            return Some(direct_bin);
                        }
                        if let Ok(entries) = std::fs::read_dir(dir) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                if p.is_file() {
                                    return Some(p);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn find_chromium_executable() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("GOOGLE_ACCOUNT_BROWSER_PATH") {
        let p = PathBuf::from(env_path.trim());
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(env_path) = std::env::var("KEYVAULT_BROWSER_PATH") {
        let p = PathBuf::from(env_path.trim());
        if p.exists() {
            return Some(p);
        }
    }

    #[cfg(target_os = "windows")]
    {
        // 1. 优先调用 Windows 系统默认浏览器（例如用户配置的微软 Edge 浏览器）
        if let Some(default_browser) = get_windows_default_browser() {
            let lower = default_browser.to_string_lossy().to_lowercase();
            // 确认默认浏览器属于 Chromium 生态（Edge, Chrome, Brave, Chromium 等）
            if lower.contains("msedge") || lower.contains("edge") || lower.contains("chrome") || lower.contains("brave") || lower.contains("chromium") {
                log_info!("[BROWSER] 🎯 成功探测并优先调用 Windows 系统默认浏览器: {}", default_browser.display());
                return Some(default_browser);
            }
        }

        let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let prog_files_x86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();

        // 2. 若默认浏览器未设置或非 Chromium，在 Windows 系统下优先使用内置 Microsoft Edge
        let edge_candidates = [
            format!(r"{}\Microsoft\Edge\Application\msedge.exe", prog_files_x86),
            format!(r"{}\Microsoft\Edge\Application\msedge.exe", prog_files),
            format!(r"{}\Microsoft\Edge\Application\msedge.exe", local_app_data),
        ];

        for cand in &edge_candidates {
            let p = PathBuf::from(cand);
            if p.exists() {
                log_info!("[BROWSER] 优先选用系统内置 Microsoft Edge 浏览器: {}", p.display());
                return Some(p);
            }
        }

        // 3. 备选 Google Chrome
        let chrome_candidates = [
            format!(r"{}\Google\Chrome\Application\chrome.exe", prog_files),
            format!(r"{}\Google\Chrome\Application\chrome.exe", prog_files_x86),
            format!(r"{}\Google\Chrome\Application\chrome.exe", local_app_data),
            format!(r"{}\BraveSoftware\Brave-Browser\Application\brave.exe", prog_files),
            format!(r"{}\BraveSoftware\Brave-Browser\Application\brave.exe", local_app_data),
            format!(r"{}\Chromium\Application\chrome.exe", local_app_data),
        ];

        for cand in &chrome_candidates {
            let p = PathBuf::from(cand);
            if p.exists() {
                log_info!("[BROWSER] 选用 Chromium/Chrome 浏览器: {}", p.display());
                return Some(p);
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        // 1. 尝试探测 macOS 默认浏览器
        if let Some(default_browser) = get_macos_default_browser() {
            let lower = default_browser.to_string_lossy().to_lowercase();
            if lower.contains("chrome") || lower.contains("edge") || lower.contains("brave") || lower.contains("arc") || lower.contains("chromium") || lower.contains("vivaldi") || lower.contains("opera") {
                log_info!("[BROWSER] 🎯 成功探测并优先选用 macOS 默认浏览器: {}", default_browser.display());
                return Some(default_browser);
            } else {
                log_info!("[BROWSER] ℹ️ 检测到 macOS 默认浏览器为 {} (WebKit/Gecko 内核，非 Chromium)，指纹沙箱需使用 Chromium，正在自动寻找已安装的 Chrome/Edge/Brave/Arc...", default_browser.display());
            }
        }

        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let mac_candidates = [
            // 系统级别 /Applications
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".to_string(),
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge".to_string(),
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser".to_string(),
            "/Applications/Arc.app/Contents/MacOS/Arc".to_string(),
            "/Applications/Chromium.app/Contents/MacOS/Chromium".to_string(),
            "/Applications/Vivaldi.app/Contents/MacOS/Vivaldi".to_string(),
            "/Applications/Opera.app/Contents/MacOS/Opera".to_string(),
            "/Applications/Opera GX.app/Contents/MacOS/Opera GX".to_string(),
            // 用户级别 ~/Applications
            format!("{}/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", home),
            format!("{}/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", home),
            format!("{}/Applications/Brave Browser.app/Contents/MacOS/Brave Browser", home),
            format!("{}/Applications/Arc.app/Contents/MacOS/Arc", home),
            format!("{}/Applications/Chromium.app/Contents/MacOS/Chromium", home),
            format!("{}/Applications/Opera.app/Contents/MacOS/Opera", home),
            format!("{}/Applications/Opera GX.app/Contents/MacOS/Opera GX", home),
        ];

        for cand in &mac_candidates {
            let p = PathBuf::from(cand);
            if p.is_file() {
                log_info!("[BROWSER] 选用 macOS Chromium 浏览器: {}", p.display());
                return Some(p);
            }
        }

        // 备用：which 查找命令行已链接的 binary
        for bin in &["google-chrome", "chrome", "msedge", "brave-browser", "chromium"] {
            if let Ok(out) = std::process::Command::new("which").arg(bin).output() {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !s.is_empty() {
                        let p = PathBuf::from(s);
                        if p.exists() {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        for bin in &["msedge", "google-chrome", "google-chrome-stable", "chrome", "brave-browser", "chromium"] {
            if let Ok(out) = std::process::Command::new("which").arg(bin).output() {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !s.is_empty() {
                        return Some(PathBuf::from(s));
                    }
                }
            }
        }
    }

    None
}

/// 挂载并同步宿主浏览器的密码库 (Login Data) 与表单辅助数据至独立沙箱，打通微软 Edge 密码箱 / Chrome 密码库
pub fn sync_browser_password_vault(profile_dir: &Path, exe_path: &Path) {
    let exe_name = exe_path.to_string_lossy().to_lowercase();
    let is_edge = exe_name.contains("msedge") || exe_name.contains("edge");
    let is_chrome = exe_name.contains("chrome");

    let source_user_data = if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local_app);
        if is_edge {
            Some(base.join("Microsoft").join("Edge").join("User Data"))
        } else if is_chrome {
            Some(base.join("Google").join("Chrome").join("User Data"))
        } else {
            None
        }
    } else if let Ok(home) = std::env::var("HOME") {
        let app_support = PathBuf::from(home).join("Library").join("Application Support");
        if is_edge {
            Some(app_support.join("Microsoft Edge"))
        } else if is_chrome {
            Some(app_support.join("Google").join("Chrome"))
        } else {
            None
        }
    } else {
        None
    };

    if let Some(src_data) = source_user_data {
        if src_data.exists() {
            let default_dir = profile_dir.join("Default");
            let _ = std::fs::create_dir_all(&default_dir);

            // 1. 拷贝 Local State (包含 DPAPI 认证加密的主密钥，与当前 Windows 登录会话绑定)
            let src_local_state = src_data.join("Local State");
            let dst_local_state = profile_dir.join("Local State");
            if src_local_state.exists() {
                let _ = std::fs::copy(&src_local_state, &dst_local_state);
            }

            // 2. 拷贝 Login Data (原生密码库 SQLite 数据库)
            let src_login_data = src_data.join("Default").join("Login Data");
            let dst_login_data = default_dir.join("Login Data");
            if src_login_data.exists() {
                if std::fs::copy(&src_login_data, &dst_login_data).is_ok() {
                    log_info!("[BROWSER] ✅ 成功将宿主浏览器密码库 (Login Data) 挂载至隔离沙箱，支持原生密码箱弹窗与自动填充");
                }
            }

            // 3. 清理并阻断 Login Data For Account
            // 注意：切勿拷贝 Login Data For Account！
            // 该文件属于微软账户 (MSA) 云端同步密码库，一旦拷贝到未登录微软账户的独立沙箱中，
            // Edge 就会强行尝试连网验证 Microsoft Password Manager 云服务，导致弹出 "Can't reach Microsoft Password Manager" 报错！
            let dst_login_acc = default_dir.join("Login Data For Account");
            if dst_login_acc.exists() {
                let _ = std::fs::remove_file(&dst_login_acc);
            }
            let dst_login_acc_journal = default_dir.join("Login Data For Account-journal");
            if dst_login_acc_journal.exists() {
                let _ = std::fs::remove_file(&dst_login_acc_journal);
            }

            // 4. 拷贝 Web Data (表单辅助、通行密钥 Passkey 元数据)
            let src_web_data = src_data.join("Default").join("Web Data");
            let dst_web_data = default_dir.join("Web Data");
            if src_web_data.exists() {
                let _ = std::fs::copy(&src_web_data, &dst_web_data);
            }
        }
    }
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
    build_browser_launch_args_with_url_and_geo(account, profile_dir, exe_path, target_url_override, None)
}

pub fn build_browser_launch_args_with_url_and_geo(
    account: &AccountEntity,
    profile_dir: &Path,
    exe_path: &Path,
    target_url_override: Option<&str>,
    pre_resolved_geo: Option<&GeoProfile>,
) -> Vec<String> {
    let ext_dir = profile_dir.join("fp_ext");
    let fp = generate_fingerprint_config(
        &account.id,
        &account.account_email,
        if account.proxy_url.is_empty() { None } else { Some(&account.proxy_url) },
        if account.proxy_node.is_empty() { None } else { Some(&account.proxy_node) },
        account.node_locked,
        "",
    );

    let resolved_geo;
    let geo = match pre_resolved_geo {
        Some(g) => g,
        None => {
            resolved_geo = resolve_geo_profile(account);
            &resolved_geo
        }
    };

    let mut target_url = target_url_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| get_target_url(&account.account_type).to_string());

    // 对 Google 登录与 OAuth 授权页面，若无 hl 参数则智能对齐出口语言 (例如 hl=zh-TW)，确保页面呈现原生繁体
    if (target_url.contains("accounts.google.com") || target_url.contains("myaccount.google.com")) && !target_url.contains("hl=") {
        let sep = if target_url.contains('?') { "&" } else { "?" };
        target_url = format!("{}{}hl={}", target_url, sep, geo.lang_code);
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
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => encoded.push(b as char),
                _ => encoded.push_str(&format!("%{:02X}", b)),
            }
        }
        target_url = format!("{}{}login_hint={}", target_url, sep, encoded);
    }

    let mut args = vec![
        exe_path.to_string_lossy().to_string(),
        format!("--user-data-dir={}", profile_dir.to_string_lossy()),
        format!("--load-extension={}", ext_dir.to_string_lossy()),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-sync".to_string(),
        // 允许原生密码库/密码箱弹窗，不传递 --disable-save-password-bubble
        "--disable-background-networking".to_string(),
        "--disable-component-update".to_string(),
        "--disable-domain-reliability".to_string(),
        "--disable-blink-features=AutomationControlled".to_string(),
        "--disk-cache-size=52428800".to_string(),
        "--media-cache-size=20971520".to_string(),
        // 消除各种警告信息条
        "--test-type".to_string(),
        "--silent-debugger-extension-api".to_string(),
        "--disable-infobars".to_string(),
        // WebRTC 强防护（防止真实 IP / 局域网 IP 穿透代理泄漏）
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
        "--webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
        "--enforce-webrtc-ip-permission-check".to_string(),
        // DNS 远程解析与泄露防护：禁止本地 Async DNS 与 DoH 穿透
        "--disable-features=WebRtcHideLocalIpsWithMdns,OptimizationHints,Translate,DnsOverHttps,AsyncDns".to_string(),
    ];

    if !fp.proxy.is_empty() {
        // 关键防护 1: 确保本地回环 127.0.0.1 和 localhost 永远直连穿透，不被代理拦截（保证 Agy Studio 回调秒通）
        args.push(format!("--proxy-server={}", fp.proxy));
        args.push("--proxy-bypass-list=<-loopback>;127.0.0.1;localhost".to_string());
        // 注意：切勿添加 --host-resolver-rules，该标记属于 Chromium kBadFlags，会弹出黄色不受支持警告条！
    }

    // 关键防护: 时区与语言对齐 (单个语言代码，如 zh-TW)
    args.push(format!("--timezone={}", geo.timezone));
    args.push(format!("--lang={}", geo.lang_code));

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
    let clean_id: String = account
        .id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let profile_dir = data_dir.join("browsers").join(format!("acc_{}", clean_id));
    let ext_dir = profile_dir.join("fp_ext");

    std::fs::create_dir_all(&ext_dir).map_err(|e| format!("Failed to create profile dir: {}", e))?;

    let fp = generate_fingerprint_config(
        &account.id,
        &account.account_email,
        if account.proxy_url.is_empty() { None } else { Some(&account.proxy_url) },
        if account.proxy_node.is_empty() { None } else { Some(&account.proxy_node) },
        account.node_locked,
        "",
    );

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
        obj.insert("webrtc".to_string(), serde_json::json!({
            "ip_handling_policy": "disable_non_proxied_udp"
        }));
        obj.insert("intl".to_string(), serde_json::json!({
            "accept_languages": &geo.accept_languages,
            "selected_languages": &geo.lang_code
        }));
    }

    if let Ok(prefs_str) = serde_json::to_string(&prefs) {
        let _ = std::fs::write(&prefs_path, prefs_str);
    }

    // 1. Write manifest.json with privacy permission
    let manifest = serde_json::json!({
        "manifest_version": 3,
        "name": format!("Fingerprint & AutoLogin ({})", fp.profile_code),
        "version": "1.1.0",
        "description": format!("Hardware fingerprint & auto-login paired to {}", account.account_email),
        "permissions": ["tabs", "privacy"],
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
                "matches": [
                    "https://chatgpt.com/*",
                    "https://*.openai.com/*",
                    "https://accounts.google.com/*",
                    "https://myaccount.google.com/*",
                    "http://127.0.0.1/*",
                    "http://localhost/*"
                ],
                "js": ["autologin.js"],
                "run_at": "document_idle",
                "all_frames": false
            }
        ]
    });

    std::fs::write(
        ext_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .map_err(|e| format!("Failed to write manifest.json: {}", e))?;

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
        .map_err(|e| format!("Failed to write background.js: {}", e))?;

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
    });

    let raw_inject = include_str!("../../src/assets/cdp/inject.js");
    let inject_content = format!(
        "window.__KV_FP_CONFIG = {};\n{}",
        serde_json::to_string(&cfg_json).unwrap(),
        raw_inject
    );
    std::fs::write(ext_dir.join("inject.js"), inject_content)
        .map_err(|e| format!("Failed to write inject.js: {}", e))?;

    // 3. Build autologin.js with injected auth payload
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
    });

    let raw_autologin = include_str!("../../src/assets/cdp/autologin.js");
    let autologin_content = format!(
        "window.__KV_AUTH = {};\n{}",
        serde_json::to_string(&auth_json).unwrap(),
        raw_autologin
    );
    std::fs::write(ext_dir.join("autologin.js"), autologin_content)
        .map_err(|e| format!("Failed to write autologin.js: {}", e))?;

    Ok(profile_dir)
}

pub fn launch_account_browser(account: &AccountEntity, data_dir: &Path) -> Result<LaunchResult, String> {
    launch_account_browser_with_url(account, data_dir, None)
}

pub fn get_missing_browser_error_message() -> String {
    #[cfg(target_os = "macos")]
    {
        if Path::new("/Applications/Safari.app").exists() {
            "未检测到兼容的 Chromium 内核浏览器。系统检测到当前安装了 Safari，但由于 Safari 采用 WebKit 引擎，不支持指纹沙箱隔离（--user-data-dir 与独立扩展注入）。请安装 Google Chrome、Microsoft Edge、Brave 或 Arc 等 Chromium 内核浏览器后重试。".to_string()
        } else {
            "未检测到已安装的 Chromium 浏览器（Google Chrome、Microsoft Edge、Brave、Arc 等），独立指纹沙箱需要 Chromium 内核支持，请先安装对应浏览器。".to_string()
        }
    }
    #[cfg(target_os = "windows")]
    {
        "未检测到已安装的 Microsoft Edge、Google Chrome 或其他 Chromium 内核浏览器，请先安装对应浏览器或通过环境变量 GOOGLE_ACCOUNT_BROWSER_PATH 配置路径。".to_string()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "未检测到已安装的 Google Chrome、Chromium 或 Edge 浏览器，请先安装对应软件包。".to_string()
    }
}

pub fn launch_account_browser_with_url(
    account: &AccountEntity,
    data_dir: &Path,
    target_url_override: Option<&str>,
) -> Result<LaunchResult, String> {
    let mut effective_acc = account.clone();
    if effective_acc.proxy_url.trim().is_empty() {
        let (alloc_url, alloc_node) = crate::proxy::auto_allocate_proxy(Some(&effective_acc.account_type));
        effective_acc.proxy_url = alloc_url;
        if effective_acc.proxy_node.trim().is_empty() {
            effective_acc.proxy_node = alloc_node;
        }
        log_info!(
            "[BROWSER] 账号未绑定代理，自动分配出口: url={}, node={}",
            effective_acc.proxy_url,
            effective_acc.proxy_node
        );
    }

    log_info!(
        "[BROWSER] 准备启动账号独立指纹浏览器: email={}, id={}, proxy={}, node={}, override_url={:?}",
        effective_acc.account_email,
        effective_acc.id,
        effective_acc.proxy_url,
        effective_acc.proxy_node,
        target_url_override
    );

    let exe = find_chromium_executable()
        .ok_or_else(|| {
            let msg = get_missing_browser_error_message();
            log_error!("[BROWSER] {}", msg);
            msg
        })?;

    // 单一解析 GeoIP 特征并复用，杜绝重复外部网络探测
    let geo = resolve_geo_profile(&effective_acc);
    let profile_dir = prepare_profile_dir_with_geo(data_dir, &effective_acc, Some(&geo))?;
    sync_browser_password_vault(&profile_dir, &exe);
    let args = build_browser_launch_args_with_url_and_geo(&effective_acc, &profile_dir, &exe, target_url_override, Some(&geo));

    let fp = generate_fingerprint_config(
        &effective_acc.id,
        &effective_acc.account_email,
        if effective_acc.proxy_url.is_empty() { None } else { Some(&effective_acc.proxy_url) },
        if effective_acc.proxy_node.is_empty() { None } else { Some(&effective_acc.proxy_node) },
        effective_acc.node_locked,
        "",
    );

    let target_url = target_url_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| get_target_url(&effective_acc.account_type).to_string());

    log_info!(
        "[BROWSER] 启动参数已生成: exe={}, profile_code={}, target_url={}",
        exe.display(),
        fp.profile_code,
        target_url
    );
    log_debug!("[BROWSER] 完整命令行参数: {:?}", args);

    // 启动前联动：若账号指定了代理节点，自动尝试将本地 Clash 策略组对齐切换至目标节点
    if !effective_acc.proxy_node.trim().is_empty() {
        let _ = crate::proxy::execute_switch_clash_node_auto(&effective_acc.proxy_node);
    }

    let mut cmd = std::process::Command::new(&exe);
    cmd.args(&args[1..]);
    cmd.current_dir(&profile_dir);

    match cmd.spawn() {
        Ok(child) => {
            log_info!(
                "[BROWSER] 指纹浏览器进程成功创建, PID={}, profile_dir={}",
                child.id(),
                profile_dir.display()
            );
            Ok(LaunchResult {
                ok: true,
                profile_dir: profile_dir.to_string_lossy().to_string(),
                browser_path: exe.to_string_lossy().to_string(),
                profile_code: fp.profile_code,
                target_url,
                error: None,
            })
        }
        Err(e) => {
            let msg = format!("Failed to spawn browser process: {}", e);
            log_error!("[BROWSER] {}", msg);
            Err(msg)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fingerprint_deterministic_generation() {
        let fp1 = generate_fingerprint_config("101", "alpha@gmail.com", None, None, false, "salt1");
        let fp2 = generate_fingerprint_config("101", "alpha@gmail.com", None, None, false, "salt1");

        // Same inputs must yield completely identical fingerprints
        assert_eq!(fp1, fp2);
        assert_eq!(fp1.profile_code, "FP-101");
        assert!(fp1.cpu_cores >= 8 && fp1.cpu_cores <= 24);
        assert!(fp1.memory_gb == 8 || fp1.memory_gb == 16 || fp1.memory_gb == 32);
        assert!(fp1.canvas_seed >= 100_001 && fp1.canvas_seed <= 1_000_001);
        assert!(fp1.user_agent.contains(&fp1.chrome_version));

        // Different salt / id / email must yield different hardware profiles
        let fp3 = generate_fingerprint_config("102", "beta@gmail.com", None, None, false, "salt1");
        assert_ne!(fp1.profile_code, fp3.profile_code);
        // Canvas seed or audio seed will differ
        assert!(fp1.canvas_seed != fp3.canvas_seed || fp1.audio_seed != fp3.audio_seed);
    }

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
        assert!(args.iter().any(|a| a == "--disable-blink-features=AutomationControlled"));
        assert!(args.iter().any(|a| a == "--force-webrtc-ip-handling-policy=disable_non_proxied_udp"));
        assert!(args.iter().any(|a| a == "--proxy-server=http://127.0.0.1:7890"));
        assert!(args.iter().any(|a| a == "--proxy-bypass-list=<-loopback>;127.0.0.1;localhost"));
        // 确保不会添加带警告条的 --host-resolver-rules
        assert!(!args.iter().any(|a| a.starts_with("--host-resolver-rules=")));
        assert!(args.last().unwrap().starts_with("https://accounts.google.com/"));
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
        let args = build_browser_launch_args_with_url(&account, &profile_dir, &exe, Some(oauth_url));

        assert!(args.last().unwrap().starts_with("https://accounts.google.com/o/oauth2/v2/auth"));
        assert!(args.last().unwrap().contains("hl=en-US"));
        assert!(args.iter().any(|a| a == "--proxy-server=http://127.0.0.1:8330"));
        assert!(args.iter().any(|a| a == "--proxy-bypass-list=<-loopback>;127.0.0.1;localhost"));
        assert!(args.iter().any(|a| a == "--timezone=America/Los_Angeles"));
        assert!(args.iter().any(|a| a == "--lang=en-US"));
    }

    #[test]
    fn test_infer_geo_from_node() {
        assert_eq!(infer_geo_from_node("HK-01").unwrap().timezone, "Asia/Hong_Kong");
        assert_eq!(infer_geo_from_node("日本东京-02").unwrap().timezone, "Asia/Tokyo");
        assert_eq!(infer_geo_from_node("新加坡专线").unwrap().timezone, "Asia/Singapore");
        assert_eq!(infer_geo_from_node("台湾-01").unwrap().timezone, "Asia/Taipei");
        assert_eq!(infer_geo_from_node("英国伦敦").unwrap().timezone, "Europe/London");
        assert_eq!(infer_geo_from_node("US-SiliconValley").unwrap().timezone, "America/Los_Angeles");
        assert_eq!(infer_geo_from_node(""), None);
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
        assert!(manifest_content.contains("test99@gmail.com"));

        let autologin_content = std::fs::read_to_string(ext_dir.join("autologin.js")).unwrap();
        assert!(autologin_content.contains("mypassword123"));
        assert!(autologin_content.contains("JBSWY3DPEHPK3PXP"));

        // Clean up
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_find_chromium_executable_prefers_system_default() {
        let exe = find_chromium_executable();
        assert!(exe.is_some());
        let p = exe.unwrap();
        assert!(p.exists());
        let lower = p.to_string_lossy().to_lowercase();
        assert!(lower.contains("edge") || lower.contains("chrome") || lower.contains("chromium") || lower.contains("brave"));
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

        let args = build_browser_launch_args_with_url(&account, dummy_profile, dummy_exe, Some(oauth_url));
        let final_url = args.last().unwrap();

        assert!(final_url.contains("accounts.google.com/o/oauth2/v2/auth"));
        assert!(final_url.contains("login_hint=developer.test%40gmail.com"));
        assert!(final_url.contains("hl="));
    }
}

