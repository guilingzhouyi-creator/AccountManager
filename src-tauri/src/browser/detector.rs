//! Module: Cross-Platform Chromium Executable Detector
//! File Path: src-tauri/src/browser/detector.rs
//! Architecture Role: Runtime Environment Probe & Browser Discovery
//! Dependencies & Triggers:
//!   - Triggered during account browser launching and diagnosis.
//!   - Inspects Windows Registry, macOS Launch Services, and standard installation paths.
//!
//! Responsibilities:
//!   - Identify system default browser if Chromium-based (Edge, Chrome, Brave).
//!   - Fall back to standard known Chromium installation directories.
//!   - Produce informative recovery error messages if no supported browser is installed.
//!
//! Exit Semantics & Design Rationale:
//!   - Returns `Option<PathBuf>`, returning `None` if no Chromium binary can be resolved.
//!   - Agent Quick Reference:
//!     - Primary functions: `find_chromium_executable()`, `get_system_default_browser()`

use crate::log_info;
#[cfg(target_os = "macos")]
use std::path::Path;
use std::path::PathBuf;

#[cfg(target_os = "windows")]
pub fn extract_exe_path(cmd: &str) -> Option<PathBuf> {
    let trimmed = cmd.trim();
    if let Some(stripped) = trimmed.strip_prefix('"') {
        if let Some(end_quote) = stripped.find('"') {
            let path_str = &trimmed[1..=end_quote];
            return Some(PathBuf::from(path_str));
        }
    } else if let Some(space_idx) = trimmed.find(' ') {
        return Some(PathBuf::from(&trimmed[..space_idx]));
    } else if !trimmed.is_empty() {
        return Some(PathBuf::from(trimmed));
    }
    None
}

#[cfg(target_os = "windows")]
pub fn get_windows_default_browser() -> Option<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(user_choice) = hkcu.open_subkey(
        r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice",
    ) {
        if let Ok(prog_id) = user_choice.get_value::<String, _>("ProgId") {
            let hkcr = RegKey::predef(HKEY_CLASSES_ROOT);
            let subkey = format!(r"{prog_id}\shell\open\command");
            if let Ok(cmd_key) = hkcr.open_subkey(subkey) {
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
                    format!("/Applications/{clean_name}.app/Contents/MacOS"),
                    format!("{home}/Applications/{clean_name}.app/Contents/MacOS"),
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

#[cfg(target_os = "windows")]
pub fn find_windows_app_path_exe(exe_name: &str) -> Option<PathBuf> {
    use winreg::enums::*;
    use winreg::RegKey;

    let subkey = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}");
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        if let Ok(key) = RegKey::predef(root).open_subkey(&subkey) {
            if let Ok(path_str) = key.get_value::<String, _>("") {
                let cleaned = path_str.trim().trim_matches('"');
                let p = PathBuf::from(cleaned);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn find_chromium_executable() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("GOOGLE_ACCOUNT_BROWSER_PATH") {
        let p = PathBuf::from(env_path.trim().trim_matches('"'));
        if p.exists() {
            return Some(p);
        }
    }

    #[cfg(target_os = "windows")]
    {
        let prog_files =
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        let prog_files_x86 =
            std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into());
        let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();

        // 优先使用 Edge：完整原生支持 --load-extension 扩展沙箱注入，
        // 配合 Edg/{version} 对齐规避 Botguard 拦截；支持标准路径与 App Paths 自定义安装盘符
        let edge_candidates = [
            format!(r"{prog_files_x86}\Microsoft\Edge\Application\msedge.exe"),
            format!(r"{prog_files}\Microsoft\Edge\Application\msedge.exe"),
            format!(r"{local_app_data}\Microsoft\Edge\Application\msedge.exe"),
        ];

        for cand in &edge_candidates {
            let p = PathBuf::from(cand);
            if p.exists() {
                log_info!(
                    "[BROWSER] Selected built-in Microsoft Edge: {path}",
                    path = p.display()
                );
                return Some(p);
            }
        }

        if let Some(app_path_edge) = find_windows_app_path_exe("msedge.exe") {
            log_info!(
                "[BROWSER] Selected Microsoft Edge via App Paths registry: {path}",
                path = app_path_edge.display()
            );
            return Some(app_path_edge);
        }

        if let Some(default_browser) = get_windows_default_browser() {
            let lower = default_browser.to_string_lossy().to_lowercase();
            if lower.contains("msedge")
                || lower.contains("edge")
                || lower.contains("chrome")
                || lower.contains("brave")
                || lower.contains("chromium")
            {
                log_info!(
                    "[BROWSER] Selected Windows default Chromium browser: {path}",
                    path = default_browser.display()
                );
                return Some(default_browser);
            }
        }

        if let Some(app_path_chrome) = find_windows_app_path_exe("chrome.exe") {
            log_info!(
                "[BROWSER] Selected Google Chrome via App Paths registry: {path}",
                path = app_path_chrome.display()
            );
            return Some(app_path_chrome);
        }

        let fallback_candidates = [
            format!(r"{prog_files}\Google\Chrome\Application\chrome.exe"),
            format!(r"{prog_files_x86}\Google\Chrome\Application\chrome.exe"),
            format!(r"{local_app_data}\Google\Chrome\Application\chrome.exe"),
            format!(r"{prog_files}\BraveSoftware\Brave-Browser\Application\brave.exe"),
            format!(r"{local_app_data}\BraveSoftware\Brave-Browser\Application\brave.exe"),
            format!(r"{local_app_data}\Chromium\Application\chrome.exe"),
        ];

        for cand in &fallback_candidates {
            let p = PathBuf::from(cand);
            if p.exists() {
                log_info!(
                    "[BROWSER] Selected fallback Chromium/Chrome browser: {path}",
                    path = p.display()
                );
                return Some(p);
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let mac_chrome_candidates = [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".to_string(),
            format!("{home}/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
        ];
        for cand in &mac_chrome_candidates {
            let p = PathBuf::from(cand);
            if p.is_file() {
                log_info!(
                    "[BROWSER] Selected macOS Google Chrome: {path}",
                    path = p.display()
                );
                return Some(p);
            }
        }

        if let Some(default_browser) = get_macos_default_browser() {
            let lower = default_browser.to_string_lossy().to_lowercase();
            if lower.contains("chrome")
                || lower.contains("edge")
                || lower.contains("brave")
                || lower.contains("arc")
                || lower.contains("chromium")
                || lower.contains("vivaldi")
                || lower.contains("opera")
            {
                log_info!(
                    "[BROWSER] Selected macOS default Chromium browser: {path}",
                    path = default_browser.display()
                );
                return Some(default_browser);
            } else {
                log_info!(
                    "[BROWSER] Detected non-Chromium macOS default browser ({path}); searching Edge/Brave/Arc",
                    path = default_browser.display()
                );
            }
        }

        let mac_candidates = [
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge".to_string(),
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser".to_string(),
            "/Applications/Arc.app/Contents/MacOS/Arc".to_string(),
            "/Applications/Chromium.app/Contents/MacOS/Chromium".to_string(),
            "/Applications/Vivaldi.app/Contents/MacOS/Vivaldi".to_string(),
            "/Applications/Opera.app/Contents/MacOS/Opera".to_string(),
            "/Applications/Opera GX.app/Contents/MacOS/Opera GX".to_string(),
            format!("{home}/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
            format!("{home}/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"),
            format!("{home}/Applications/Arc.app/Contents/MacOS/Arc"),
            format!("{home}/Applications/Chromium.app/Contents/MacOS/Chromium"),
            format!("{home}/Applications/Opera.app/Contents/MacOS/Opera"),
            format!("{home}/Applications/Opera GX.app/Contents/MacOS/Opera GX"),
        ];

        for cand in &mac_candidates {
            let p = PathBuf::from(cand);
            if p.is_file() {
                log_info!(
                    "[BROWSER] Selected macOS Chromium browser: {path}",
                    path = p.display()
                );
                return Some(p);
            }
        }

        for bin in &[
            "google-chrome",
            "chrome",
            "msedge",
            "brave-browser",
            "chromium",
        ] {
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
        for bin in &[
            "msedge",
            "google-chrome",
            "google-chrome-stable",
            "chrome",
            "brave-browser",
            "chromium",
        ] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_chromium_executable_prefers_system_default() {
        let exe = find_chromium_executable();
        assert!(exe.is_some());
        let p = exe.unwrap();
        assert!(p.exists());
        let lower = p.to_string_lossy().to_lowercase();
        assert!(
            lower.contains("edge")
                || lower.contains("chrome")
                || lower.contains("chromium")
                || lower.contains("brave")
        );
    }
}
