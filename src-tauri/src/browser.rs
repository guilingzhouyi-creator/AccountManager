use std::path::{Path, PathBuf};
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

pub fn infer_geo_from_node(proxy_node: &str) -> (Option<&'static str>, Option<&'static str>) {
    let lower = proxy_node.to_lowercase();
    if lower.is_empty() {
        return (None, None);
    }

    if lower.contains("hk") || lower.contains("hong") || lower.contains("港") {
        (Some("Asia/Hong_Kong"), Some("zh-HK,zh;q=0.9,en;q=0.8"))
    } else if lower.contains("jp") || lower.contains("japan") || lower.contains("东京") || lower.contains("大阪") || lower.contains("日") {
        (Some("Asia/Tokyo"), Some("ja-JP,ja;q=0.9,en;q=0.8"))
    } else if lower.contains("sg") || lower.contains("singapore") || lower.contains("狮城") || lower.contains("新") {
        (Some("Asia/Singapore"), Some("en-SG,en;q=0.9,zh-CN;q=0.8"))
    } else if lower.contains("tw") || lower.contains("taiwan") || lower.contains("台") {
        (Some("Asia/Taipei"), Some("zh-TW,zh;q=0.9,en;q=0.8"))
    } else if lower.contains("uk") || lower.contains("london") || lower.contains("britain") || lower.contains("英") {
        (Some("Europe/London"), Some("en-GB,en;q=0.9"))
    } else {
        // Default to US (Los Angeles / Western US)
        (Some("America/Los_Angeles"), Some("en-US,en;q=0.9"))
    }
}

pub fn get_target_url(account_type: &str) -> &'static str {
    if account_type.eq_ignore_ascii_case("google") {
        "https://accounts.google.com/"
    } else {
        "https://chatgpt.com/"
    }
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
        let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let prog_files_x86 = std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();

        let candidates = [
            format!(r"{}\Google\Chrome\Application\chrome.exe", prog_files),
            format!(r"{}\Google\Chrome\Application\chrome.exe", prog_files_x86),
            format!(r"{}\Google\Chrome\Application\chrome.exe", local_app_data),
            format!(r"{}\Microsoft\Edge\Application\msedge.exe", prog_files_x86),
            format!(r"{}\Microsoft\Edge\Application\msedge.exe", prog_files),
            format!(r"{}\Microsoft\Edge\Application\msedge.exe", local_app_data),
            format!(r"{}\BraveSoftware\Brave-Browser\Application\brave.exe", prog_files),
            format!(r"{}\BraveSoftware\Brave-Browser\Application\brave.exe", local_app_data),
            format!(r"{}\Chromium\Application\chrome.exe", local_app_data),
        ];

        for cand in &candidates {
            let p = PathBuf::from(cand);
            if p.exists() {
                return Some(p);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        for bin in &["google-chrome", "google-chrome-stable", "chrome", "msedge", "brave-browser", "chromium"] {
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
    let ext_dir = profile_dir.join("fp_ext");
    let fp = generate_fingerprint_config(
        &account.id,
        &account.account_email,
        if account.proxy_url.is_empty() { None } else { Some(&account.proxy_url) },
        if account.proxy_node.is_empty() { None } else { Some(&account.proxy_node) },
        account.node_locked,
        "",
    );

    let target_url = target_url_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| get_target_url(&account.account_type).to_string());

    let mut args = vec![
        exe_path.to_string_lossy().to_string(),
        format!("--user-data-dir={}", profile_dir.to_string_lossy()),
        format!("--load-extension={}", ext_dir.to_string_lossy()),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-sync".to_string(),
        "--disable-save-password-bubble".to_string(),
        "--disable-background-networking".to_string(),
        "--disable-component-update".to_string(),
        "--disable-domain-reliability".to_string(),
        "--disable-blink-features=AutomationControlled".to_string(),
        "--disk-cache-size=52428800".to_string(),
        "--media-cache-size=20971520".to_string(),
        // WebRTC 强防护（防止真实 IP / 局域网 IP 穿透代理泄漏）
        "--force-webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
        "--webrtc-ip-handling-policy=disable_non_proxied_udp".to_string(),
        "--enforce-webrtc-ip-permission-check".to_string(),
        "--disable-features=WebRtcHideLocalIpsWithMdns,OptimizationHints,Translate,DisableLoadExtensionCommandLineSwitch".to_string(),
    ];

    if !fp.proxy.is_empty() {
        // 关键防护 1: 确保本地回环 127.0.0.1 和 localhost 永远直连穿透，不被代理拦截（保证 Agy Studio 回调秒通）
        args.push(format!("--proxy-server={}", fp.proxy));
        args.push("--proxy-bypass-list=<-loopback>;127.0.0.1;localhost".to_string());

        // 关键防护 2: 远端 DNS 解析强制化（DNS 泄露防护）
        // 只有 127.0.0.1 和 localhost 本地解析，其余所有外网域名的 DNS 查询全部走代理远程节点解析
        args.push("--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1 , EXCLUDE localhost".to_string());
    }

    // 关键防护 3: 时区与语言对齐
    let (timezone, lang) = infer_geo_from_node(&fp.proxy_node);
    if let Some(tz) = timezone {
        args.push(format!("--timezone={}", tz));
    }
    if let Some(l) = lang {
        args.push(format!("--lang={}", l));
    }

    args.push(target_url);
    args
}

pub fn prepare_profile_dir(data_dir: &Path, account: &AccountEntity) -> Result<PathBuf, String> {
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

    // 1. Write manifest.json
    let manifest = serde_json::json!({
        "manifest_version": 3,
        "name": format!("Fingerprint & AutoLogin ({})", fp.profile_code),
        "version": "1.1.0",
        "description": format!("Hardware fingerprint & auto-login paired to {}", account.account_email),
        "permissions": ["tabs"],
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

    // 1.5 Write background.js to ensure reliable window/tab closing on OAuth finish
    let bg_code = r#"// Fingerprint AutoLogin Background Worker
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

    // 2. Build inject.js with injected config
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
            let msg = "未检测到已安装的 Chrome 或 Edge 浏览器，请先安装或配置路径".to_string();
            log_error!("[BROWSER] {}", msg);
            msg
        })?;

    let profile_dir = prepare_profile_dir(data_dir, &effective_acc)?;
    let args = build_browser_launch_args_with_url(&effective_acc, &profile_dir, &exe, target_url_override);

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
        assert!(args.iter().any(|a| a.starts_with("--host-resolver-rules=")));
        assert_eq!(args.last().unwrap(), "https://accounts.google.com/");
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

        assert_eq!(args.last().unwrap(), oauth_url);
        assert!(args.iter().any(|a| a == "--proxy-server=http://127.0.0.1:8330"));
        assert!(args.iter().any(|a| a == "--proxy-bypass-list=<-loopback>;127.0.0.1;localhost"));
        assert!(args.iter().any(|a| a == "--timezone=America/Los_Angeles"));
        assert!(args.iter().any(|a| a == "--lang=en-US,en;q=0.9"));
    }

    #[test]
    fn test_infer_geo_from_node() {
        assert_eq!(infer_geo_from_node("HK-01").0, Some("Asia/Hong_Kong"));
        assert_eq!(infer_geo_from_node("日本东京-02").0, Some("Asia/Tokyo"));
        assert_eq!(infer_geo_from_node("新加坡专线").0, Some("Asia/Singapore"));
        assert_eq!(infer_geo_from_node("台湾-01").0, Some("Asia/Taipei"));
        assert_eq!(infer_geo_from_node("英国伦敦").0, Some("Europe/London"));
        assert_eq!(infer_geo_from_node("US-SiliconValley").0, Some("America/Los_Angeles"));
        assert_eq!(infer_geo_from_node("").0, None);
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
}
