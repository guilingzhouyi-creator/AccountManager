//! Module: Application Version & Release Metadata Manifest
//! File Path: src-tauri/src/version.rs
//! Architecture Role: Release Instrumentation & Telemetry Metadata
//! Dependencies & Triggers:
//!   - Ingests compile-time environment variables (`CARGO_PKG_VERSION`, `GIT_HASH`, `BUILD_TIME`).
//!   - Queried by diagnostics (`logger.rs`), UI version badge (`commands.rs`), and licensing.
//!
//! Responsibilities:
//!   - Supply strongly-typed application version and platform-specific suffix (`-w` / `-m`).
//!   - Provide container format version and vault schema migration markers.
//!   - Enumerate platform capabilities (DPAPI, Keychain, Proxy Injection, WebKit/WebView2).
//!
//! Exit Semantics & Design Rationale:
//!   - Pure metadata accessor functions with zero heap allocation on fast paths.
//!   - Human-Recoverable Operations Protocol:
//!     - Schema Incompatibility: Exposes vault schema version to inform migration tooling.
//!   - Agent Quick Reference:
//!     - Public struct: `AppVersionInfo`
//!     - Primary entrypoint: `get_version_info()`

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppVersionInfo {
    /// 语义化主版本 (例如: "0.1.0")
    pub version: String,
    /// 规范化带平台后缀版本号 (例如: "v0.1.0w" 或 "v0.1.0m")
    pub formatted_version: String,
    /// Git 编译哈希
    pub git_hash: String,
    /// UTC 编译构建时间戳
    pub build_time: String,
    /// 运行操作系统 ("windows" | "macos" | "linux")
    pub platform: String,
    /// 平台专属标识后缀 ('w' 为 Windows, 'm' 为 macOS 占位支持)
    pub platform_suffix: char,
    /// 加密二进制容器格式版本
    pub container_version: u16,
    /// 保险箱内部数据 Schema 规范版本
    pub vault_schema_version: u32,
    /// 核心引擎特性集清单
    pub capabilities: Vec<String>,
}

/// 获取平台专属后缀标识:
/// - Windows: 'w'
/// - macOS: 'm' (架构占位与后续跨平台支持)
/// - Linux/Other: 'l'
pub const fn get_platform_suffix() -> char {
    #[cfg(target_os = "windows")]
    {
        'w'
    }
    #[cfg(target_os = "macos")]
    {
        'm'
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        'l'
    }
}

pub const fn get_platform_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        "linux"
    }
}

/// 输出形如 `v0.1.0w` 或 `v0.1.0m` 的规范化版本号
pub fn get_formatted_version() -> String {
    format!("v{}{}", env!("CARGO_PKG_VERSION"), get_platform_suffix())
}

/// 解析或验证带平台后缀的版本号
pub fn parse_version_suffix(ver_str: &str) -> (String, Option<char>) {
    let clean = ver_str.trim().trim_start_matches('v');
    if clean.ends_with('w') || clean.ends_with('m') || clean.ends_with('l') {
        let suffix = clean.chars().last();
        let base = &clean[..clean.len() - 1];
        (base.to_string(), suffix)
    } else {
        (clean.to_string(), None)
    }
}

/// 生成完整的版本信息元数据
pub fn get_version_info() -> AppVersionInfo {
    let git_hash = option_env!("GAM_BUILD_GIT_HASH").unwrap_or("unknown");
    let build_time = option_env!("GAM_BUILD_TIME").unwrap_or("unknown");

    AppVersionInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        formatted_version: get_formatted_version(),
        git_hash: git_hash.to_string(),
        build_time: build_time.to_string(),
        platform: get_platform_name().to_string(),
        platform_suffix: get_platform_suffix(),
        container_version: crate::crypto::CURRENT_VERSION,
        vault_schema_version: crate::models::CURRENT_VAULT_SCHEMA_VERSION,
        capabilities: vec![
            "amvt_v2_aad_aes256gcm".to_string(),
            "argon2id_kdf".to_string(),
            "proxy_sniffer_v2".to_string(),
            "oauth_url_shim".to_string(),
            "vault_schema_v3".to_string(),
            "anti_downgrade_seal".to_string(),
            "totp_rfc6238".to_string(),
            format!("platform_{}", get_platform_name()),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_suffix() {
        let suffix = get_platform_suffix();
        #[cfg(target_os = "windows")]
        assert_eq!(suffix, 'w');
        #[cfg(target_os = "macos")]
        assert_eq!(suffix, 'm');
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        assert_eq!(suffix, 'l');
    }

    #[test]
    fn test_formatted_version() {
        let fv = get_formatted_version();
        assert!(fv.starts_with(&format!("v{}", env!("CARGO_PKG_VERSION"))));
        #[cfg(target_os = "windows")]
        assert!(fv.ends_with('w'));
        #[cfg(target_os = "macos")]
        assert!(fv.ends_with('m'));
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        assert!(fv.ends_with('l'));
    }

    #[test]
    fn test_parse_version_suffix() {
        let (base, suf) = parse_version_suffix("v0.1.0w");
        assert_eq!(base, "0.1.0");
        assert_eq!(suf, Some('w'));

        let (base2, suf2) = parse_version_suffix("v0.2.5m");
        assert_eq!(base2, "0.2.5");
        assert_eq!(suf2, Some('m'));

        let (base3, suf3) = parse_version_suffix("1.0.0");
        assert_eq!(base3, "1.0.0");
        assert_eq!(suf3, None);
    }

    #[test]
    fn test_version_info_structure() {
        let info = get_version_info();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.platform_suffix, get_platform_suffix());
        assert_eq!(info.container_version, 2);
        assert_eq!(info.vault_schema_version, 3);
        assert!(!info.capabilities.is_empty());
    }
}
