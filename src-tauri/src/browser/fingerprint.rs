//! Module: Anti-Association Browser Hardware Fingerprint Generator
//! File Path: src-tauri/src/browser/fingerprint.rs
//! Architecture Role: Fingerprint Synthesis & Canvas/WebGL Sandbox Engine
//! Dependencies & Triggers:
//!   - Triggered when configuring isolated browser environments.
//!   - Uses SHA-256 for deterministic pseudo-random hardware parameter sampling.
//!
//! Responsibilities:
//!   - Deterministically map account ID and salt to hardware attributes (GPU, CPU, RAM).
//!   - Generate Canvas, WebGL, AudioContext entropy seeds.
//!   - Assemble consistent Chromium User-Agent and viewport combinations.
//!
//! Exit Semantics & Design Rationale:
//!   - Strictly deterministic: identical inputs yield identical hardware fingerprints.
//!   - Agent Quick Reference:
//!     - Primary functions: `generate_fingerprint_config()`

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const GPU_PROFILES: [(&str, &str, &str); 12] = [
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 4070",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 4060 Ti Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 4060 Ti",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 3080 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 3080",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 3070 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 3070",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 4080 SUPER Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 4080S",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 Ti Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 3060 Ti",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 SUPER Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 4070S",
    ),
    (
        "Google Inc. (NVIDIA)",
        "ANGLE (NVIDIA, NVIDIA GeForce RTX 3090 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RTX 3090",
    ),
    (
        "Google Inc. (AMD)",
        "ANGLE (AMD, AMD Radeon RX 7800 XT Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RX 7800 XT",
    ),
    (
        "Google Inc. (AMD)",
        "ANGLE (AMD, AMD Radeon RX 6800 XT Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RX 6800 XT",
    ),
    (
        "Google Inc. (AMD)",
        "ANGLE (AMD, AMD Radeon RX 7900 GRE Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "RX 7900 GRE",
    ),
    (
        "Google Inc. (Intel)",
        "ANGLE (Intel, Intel(R) Arc(TM) A770 Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)",
        "Arc A770",
    ),
];

pub const GPU_PROFILES_MACOS: [(&str, &str, &str); 12] = [
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M1, Unspecified Version)",
        "Apple M1",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M1 Pro, Unspecified Version)",
        "Apple M1 Pro",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M1 Max, Unspecified Version)",
        "Apple M1 Max",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)",
        "Apple M2",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M2 Pro, Unspecified Version)",
        "Apple M2 Pro",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M2 Max, Unspecified Version)",
        "Apple M2 Max",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M3, Unspecified Version)",
        "Apple M3",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M3 Pro, Unspecified Version)",
        "Apple M3 Pro",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M3 Max, Unspecified Version)",
        "Apple M3 Max",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M4, Unspecified Version)",
        "Apple M4",
    ),
    (
        "Google Inc. (Apple)",
        "ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Pro, Unspecified Version)",
        "Apple M4 Pro",
    ),
    (
        "Google Inc. (Intel)",
        "ANGLE (Intel Inc., Intel(R) Iris(TM) Plus Graphics 655, OpenGL 4.1 Metal - 88)",
        "Iris Plus 655",
    ),
];

pub const CPU_OPTIONS: [u32; 5] = [8, 12, 16, 20, 24];
pub const CPU_OPTIONS_MACOS: [u32; 5] = [8, 10, 12, 14, 16];
pub const MEMORY_OPTIONS: [u32; 3] = [8, 16, 32];
pub const MEMORY_OPTIONS_MACOS: [u32; 4] = [8, 16, 24, 32];
pub const SCREEN_OPTIONS: [(u32, u32); 6] = [
    (1920, 1080),
    (2560, 1440),
    (1920, 1200),
    (2560, 1600),
    (3440, 1440),
    (3840, 2160),
];
pub const SCREEN_OPTIONS_MACOS: [(u32, u32); 6] = [
    (1920, 1080),
    (2560, 1440),
    (2560, 1600),
    (1728, 1117),
    (3024, 1964),
    (3840, 2160),
];
pub const CHROME_VERSIONS: [&str; 7] = [
    "134.0.6998.165",
    "135.0.7049.85",
    "135.0.7049.115",
    "136.0.7103.49",
    "136.0.7103.93",
    "137.0.7151.56",
    "138.0.7204.50",
];

fn default_platform() -> String {
    "Windows".to_string()
}

fn default_nav_platform() -> String {
    "Win32".to_string()
}

fn default_architecture() -> String {
    "x86".to_string()
}

fn default_device_pixel_ratio() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
    #[serde(default = "default_platform")]
    pub platform: String,
    #[serde(default = "default_nav_platform")]
    pub nav_platform: String,
    #[serde(default = "default_architecture")]
    pub architecture: String,
    #[serde(default = "default_device_pixel_ratio")]
    pub device_pixel_ratio: f32,
}

/// 生成指定账号的默认硬件指纹配置（根据当前宿主操作系统自动对齐）
pub fn generate_fingerprint_config(
    account_id: &str,
    account_email: &str,
    proxy: Option<&str>,
    proxy_node: Option<&str>,
    node_locked: bool,
    salt: &str,
) -> FingerprintConfig {
    generate_fingerprint_config_for_os(
        account_id,
        account_email,
        proxy,
        proxy_node,
        node_locked,
        salt,
        std::env::consts::OS,
    )
}

/// 依据指定目标平台生成确定性伪随机硬件指纹（支持 macOS、Windows 与 Linux 硬件架构对齐）
pub fn generate_fingerprint_config_for_os(
    account_id: &str,
    account_email: &str,
    proxy: Option<&str>,
    proxy_node: Option<&str>,
    node_locked: bool,
    salt: &str,
    target_os: &str,
) -> FingerprintConfig {
    let trimmed_email = account_email.trim().to_lowercase();
    let seed_str = format!("KeyVault-FP-{account_id}-{trimmed_email}-{salt}");
    let mut hasher = Sha256::new();
    hasher.update(seed_str.as_bytes());
    let digest = hasher.finalize();

    let is_macos =
        target_os.eq_ignore_ascii_case("macos") || target_os.eq_ignore_ascii_case("darwin");

    let gpu_pool = if is_macos {
        &GPU_PROFILES_MACOS[..]
    } else {
        &GPU_PROFILES[..]
    };
    let cpu_pool = if is_macos {
        &CPU_OPTIONS_MACOS[..]
    } else {
        &CPU_OPTIONS[..]
    };
    let mem_pool = if is_macos {
        &MEMORY_OPTIONS_MACOS[..]
    } else {
        &MEMORY_OPTIONS[..]
    };
    let scr_pool = if is_macos {
        &SCREEN_OPTIONS_MACOS[..]
    } else {
        &SCREEN_OPTIONS[..]
    };

    let gpu_idx = (u16::from_be_bytes([digest[0], digest[1]]) as usize) % gpu_pool.len();
    let cpu_idx = (digest[2] as usize) % cpu_pool.len();
    let mem_idx = (digest[3] as usize) % mem_pool.len();
    let scr_idx = (digest[4] as usize) % scr_pool.len();
    let ver_idx = (digest[5] as usize) % CHROME_VERSIONS.len();

    let (vendor, renderer, gpu_short) = gpu_pool[gpu_idx];
    let cpu_cores = cpu_pool[cpu_idx];
    let memory_gb = mem_pool[mem_idx];
    let (scr_w, scr_h) = scr_pool[scr_idx];
    let chrome_ver = CHROME_VERSIONS[ver_idx];

    let canvas_seed = ((u32::from_be_bytes([digest[8], digest[9], digest[10], digest[11]]) as u64)
        % 900_000)
        + 100_001;
    let audio_seed =
        ((u32::from_be_bytes([digest[12], digest[13], digest[14], digest[15]]) as u64) % 900_000)
            + 100_001;

    let (ua, platform, nav_platform, architecture) = if is_macos {
        let arch = if gpu_short.starts_with("Apple") {
            "arm"
        } else {
            "x86"
        };
        let mac_ua = format!(
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{chrome_ver} Safari/537.36"
        );
        (
            mac_ua,
            "macOS".to_string(),
            "MacIntel".to_string(),
            arch.to_string(),
        )
    } else {
        let win_ua = format!(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{chrome_ver} Safari/537.36"
        );
        (
            win_ua,
            "Windows".to_string(),
            "Win32".to_string(),
            "x86".to_string(),
        )
    };

    let code_suffix = if let Ok(num) = account_id.parse::<u64>() {
        format!("{num:03}")
    } else if account_id.len() >= 4 {
        account_id[..4].to_uppercase()
    } else {
        account_id.to_uppercase()
    };

    let device_pixel_ratio = if is_macos {
        2.0
    } else if scr_w >= 3840 {
        1.5
    } else if scr_w >= 2560 {
        1.25
    } else {
        1.0
    };

    FingerprintConfig {
        profile_code: format!("FP-{code_suffix}"),
        webgl_vendor: vendor.to_string(),
        webgl_renderer: renderer.to_string(),
        gpu_short: gpu_short.to_string(),
        cpu_cores,
        memory_gb,
        screen_width: scr_w,
        screen_height: scr_h,
        screen: format!("{scr_w}x{scr_h}"),
        chrome_version: chrome_ver.to_string(),
        user_agent: ua,
        canvas_seed,
        audio_seed,
        proxy: proxy.unwrap_or("").trim().to_string(),
        proxy_node: proxy_node.unwrap_or("").trim().to_string(),
        node_locked,
        platform,
        nav_platform,
        architecture,
        device_pixel_ratio,
    }
}

/// 将指纹配置中的 Chromium 版本与实际宿主机浏览器可执行文件版本对齐，
/// 避免 HTTP 层 `Sec-CH-UA` 请求头与 JS 注入 `User-Agent` / `userAgentData` 出现大版本分裂。
pub fn align_fingerprint_to_browser_version(fp: &mut FingerprintConfig, detected_version: &str) {
    let trimmed = detected_version.trim();
    let parts: Vec<&str> = trimmed.split('.').collect();
    if !(3..=4).contains(&parts.len()) {
        return;
    }
    let Ok(parsed) = parts
        .iter()
        .map(|p| p.parse::<u32>())
        .collect::<Result<Vec<u32>, _>>()
    else {
        return;
    };
    if parsed[0] < 80 || parsed[0] > 999 {
        return;
    }
    let normalized = if parsed.len() == 3 {
        format!("{}.{}.{}.0", parsed[0], parsed[1], parsed[2])
    } else {
        trimmed.to_string()
    };

    let old_token = format!("Chrome/{}", fp.chrome_version);
    let new_token = format!("Chrome/{normalized}");
    if fp.user_agent.contains(&old_token) {
        fp.user_agent = fp.user_agent.replace(&old_token, &new_token);
    } else if !fp.user_agent.contains("Chrome/") {
        fp.user_agent = format!("{} {new_token}", fp.user_agent);
    }
    fp.chrome_version = normalized;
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
        assert!(fp1.canvas_seed != fp3.canvas_seed || fp1.audio_seed != fp3.audio_seed);
        assert!(fp1.device_pixel_ratio >= 1.0);
    }

    #[test]
    fn test_fingerprint_macos_profile_generation() {
        let fp_mac = generate_fingerprint_config_for_os(
            "201",
            "macuser@gmail.com",
            None,
            None,
            false,
            "salt_mac",
            "macos",
        );
        assert_eq!(fp_mac.platform, "macOS");
        assert_eq!(fp_mac.nav_platform, "MacIntel");
        assert_eq!(fp_mac.device_pixel_ratio, 2.0);
        assert!(fp_mac
            .user_agent
            .contains("Macintosh; Intel Mac OS X 10_15_7"));
        assert!(!fp_mac.user_agent.contains("Windows NT"));
        assert!(fp_mac.webgl_vendor.contains("Apple") || fp_mac.webgl_vendor.contains("Intel"));
        assert!(fp_mac.webgl_renderer.contains("Metal") || fp_mac.webgl_renderer.contains("Apple"));
        assert!(!fp_mac.webgl_renderer.contains("Direct3D11"));
        if fp_mac.gpu_short.starts_with("Apple") {
            assert_eq!(fp_mac.architecture, "arm");
        } else {
            assert_eq!(fp_mac.architecture, "x86");
        }
    }

    #[test]
    fn test_fingerprint_aligns_to_detected_browser_version() {
        let mut fp = generate_fingerprint_config("101", "alpha@gmail.com", None, None, false, "s");
        align_fingerprint_to_browser_version(&mut fp, "158.0.4370.61");
        assert_eq!(fp.chrome_version, "158.0.4370.61");
        assert!(fp.user_agent.contains("Chrome/158.0.4370.61"));
        assert!(!fp.user_agent.contains("134.0."));
        // Invalid version must be ignored safely
        align_fingerprint_to_browser_version(&mut fp, "invalid");
        assert_eq!(fp.chrome_version, "158.0.4370.61");
    }
}
