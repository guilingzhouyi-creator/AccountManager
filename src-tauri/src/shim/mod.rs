//! Module: System Default Browser Shim & URL Protocol Interceptor
//! File Path: src-tauri/src/shim/mod.rs
//! Architecture Role: OS Integration & OAuth URL Relay Interceptor
//! Dependencies & Triggers:
//!   - Interacts with Windows Registry (`windows.rs`) / macOS Launch Services (`macos.rs`).
//!   - Triggered during OAuth capture workflows when Antigravity Studio initiates authentication.
//!
//! Responsibilities:
//!   - Dispatch OS default browser registration, restoration, and real browser fallback lookup.
//!   - Recognize loopback OAuth authorization redirects across unified Account Manager providers.
//!
//! Exit Semantics & Design Rationale:
//!   - Idempotent and failsafe: system default browser is always restored on process exit.
//!   - Agent Quick Reference:
//!     - Registration: `register_shim_protocol()`, `backup_and_set_as_default_browser()`
//!     - Restoration: `restore_default_browser()`, `check_and_recover_stale_hijack()`

#[cfg(target_os = "macos")]
mod macos;
#[cfg(test)]
mod tests;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::is_process_running_macos;
#[cfg(target_os = "windows")]
pub use windows::is_process_running_windows;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn is_agy_oauth(url: &str) -> bool {
    let lower = url.to_lowercase();
    let has_loopback_redirect = lower.contains("redirect_uri=http%3a%2f%2f127.0.0.1")
        || lower.contains("redirect_uri=http://127.0.0.1")
        || lower.contains("redirect_uri=http%3a%2f%2flocalhost")
        || lower.contains("redirect_uri=http://localhost")
        || lower.contains("redirect_uri=http%3a%2f%2f%5b%3a%3a1%5d")
        || lower.contains("redirect_uri=http://[::1]")
        || lower.contains("oauth2callback");
    if !has_loopback_redirect {
        return false;
    }
    lower.contains("accounts.google.com/o/oauth2")
        || lower.contains("/oauth2/")
        || lower.contains("/oauth/")
        || (lower.contains("/authorize")
            && (lower.contains("client_id=") || lower.contains("response_type=")))
}

pub fn is_process_running(target_name: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_process_running_windows(target_name)
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_process_running_macos(target_name)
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

pub fn register_shim_protocol() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        windows::register_shim_protocol_windows()
    }
    #[cfg(target_os = "macos")]
    {
        macos::register_shim_protocol_macos()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn unregister_shim_protocol() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        windows::unregister_shim_protocol_windows()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok("macOS Launch Services 由系统自动维护，已在恢复默认浏览器时重置处理器".to_string())
    }
}

pub fn backup_and_set_as_default_browser() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        windows::backup_and_set_as_default_browser_windows()
    }
    #[cfg(target_os = "macos")]
    {
        macos::backup_and_set_as_default_browser_macos()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok("Non-windows platform".to_string())
    }
}

pub fn restore_default_browser() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        windows::restore_default_browser_windows()
    }
    #[cfg(target_os = "macos")]
    {
        macos::restore_default_browser_macos()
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
        windows::find_real_browser_command_windows(url)
    }
    #[cfg(target_os = "macos")]
    {
        macos::find_real_browser_command_macos(url)
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = url;
        None
    }
}
