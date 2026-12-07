//! Module: Minimal Standalone Portable Launcher (`am-launcher`)
//! File Path: src-tauri/launcher/src/main.rs
//! Responsibilities:
//!   - Provide fast `--version` reporting matching platform suffix (`w` / `m` / `l`).
//!   - Decompress embedded Zstd core + WebView2 payloads on demand with FNV-1a fingerprinting.
//!   - Forward CLI/OAuth arguments cleanly and trigger stale hijack recovery if core crashed.

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::panic_in_result_fn,
        clippy::todo,
        clippy::unimplemented
    )
)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::env;
#[allow(unused_imports)]
use std::fs;
use std::path::PathBuf;
#[allow(unused_imports)]
use std::process::Command;

#[cfg(target_os = "windows")]
const CORE_EXE: &[u8] = include_bytes!(env!("GAM_CORE_EXE_PATH"));
#[cfg(target_os = "windows")]
const WEBVIEW2_LOADER: &[u8] = include_bytes!(env!("GAM_WEBVIEW2_LOADER_PATH"));

const fn platform_suffix() -> char {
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

fn formatted_version() -> String {
    format!("v{}{}", env!("CARGO_PKG_VERSION"), platform_suffix())
}

#[allow(dead_code)]
fn compute_fingerprint(core_bytes: &[u8], dll_bytes: &[u8], version_str: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in version_str.as_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    for bytes in [core_bytes, dll_bytes] {
        hash ^= bytes.len() as u64;
        hash = hash.wrapping_mul(0x100000001b3);
        let len = bytes.len();
        if len > 0 {
            let step = (len / 1024).max(1);
            let mut i = 0;
            while i < len {
                hash ^= bytes[i] as u64;
                hash = hash.wrapping_mul(0x100000001b3);
                i += step;
            }
        }
    }
    format!("{version_str}-{hash:016x}")
}

#[allow(dead_code)]
fn has_active_hijack_state() -> bool {
    let home = env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from);
    let Some(home_dir) = home else {
        return false;
    };
    home_dir
        .join(".account_manager")
        .join("browser_hijack_active.json")
        .exists()
        || home_dir
            .join(".google_account_manager")
            .join("browser_hijack_active.json")
            .exists()
}

#[cfg(target_os = "windows")]
fn decompress_zstd_to_file(compressed: &[u8], dest: &std::path::Path) {
    if let Ok(mut decoder) = ruzstd::decoding::StreamingDecoder::new(compressed) {
        let mut out = Vec::new();
        if std::io::Read::read_to_end(&mut decoder, &mut out).is_ok() && out.len() > 64 {
            let _ = fs::write(dest, out);
            return;
        }
    }
    if cfg!(feature = "testing") {
        let _ = fs::write(dest, compressed);
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    if !args.is_empty() && matches!(args[0].as_str(), "--version" | "-v" | "version") {
        println!("{}", formatted_version());
        return;
    }

    #[cfg(target_os = "windows")]
    {
        let is_shim_call = !args.is_empty() && args[0] == "shim";

        let base_dir = env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| env::temp_dir());
        let run_dir = base_dir.join("AccountManager-w").join("app");
        let _ = fs::create_dir_all(&run_dir);

        let target_dll = run_dir.join("WebView2Loader.dll");
        let target_exe = run_dir.join("AccountManager-w_core.exe");
        let stamp_file = run_dir.join(".version_fingerprint");

        let current_fingerprint =
            compute_fingerprint(CORE_EXE, WEBVIEW2_LOADER, &formatted_version());

        let target_exe_ready = fs::metadata(&target_exe)
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false);
        let target_dll_ready = fs::metadata(&target_dll)
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false);
        let fingerprint_matches = fs::read_to_string(&stamp_file)
            .map(|s| s.trim() == current_fingerprint)
            .unwrap_or(false)
            && target_exe_ready
            && target_dll_ready;

        if !fingerprint_matches {
            decompress_zstd_to_file(WEBVIEW2_LOADER, &target_dll);
            decompress_zstd_to_file(CORE_EXE, &target_exe);
            let _ = fs::write(&stamp_file, &current_fingerprint);
        }

        let mut cmd = Command::new(&target_exe);
        cmd.args(&args);
        cmd.current_dir(env::current_dir().unwrap_or_else(|_| run_dir.clone()));

        if let Ok(mut child) = cmd.spawn() {
            let status = child.wait();
            if !is_shim_call
                && (status.map(|s| !s.success()).unwrap_or(true) || has_active_hijack_state())
            {
                let _ = Command::new(&target_exe).arg("unregister-shim").status();
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let is_shim_call = !args.is_empty() && args[0] == "shim";
        let current_exe = env::current_exe().unwrap_or_default();
        let parent = current_exe
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_default();
        let sibling_core = parent.join("AccountManager-m");
        let app_bundle_core = parent.join("../MacOS/AccountManager-m");
        let bundled_adjacent_core =
            parent.join("AccountManager-m.app/Contents/MacOS/AccountManager-m");
        let installed_app_core =
            PathBuf::from("/Applications/AccountManager-m.app/Contents/MacOS/AccountManager-m");

        let target_bin = if bundled_adjacent_core.exists() {
            bundled_adjacent_core
        } else if sibling_core.exists() {
            sibling_core
        } else if app_bundle_core.exists() {
            app_bundle_core
        } else if installed_app_core.exists() {
            installed_app_core
        } else {
            sibling_core
        };

        let mut cmd = Command::new(&target_bin);
        cmd.args(&args);
        if let Ok(mut child) = cmd.spawn() {
            let status = child.wait();
            if !is_shim_call
                && (status.map(|s| !s.success()).unwrap_or(true) || has_active_hijack_state())
            {
                let _ = Command::new(&target_bin).arg("unregister-shim").status();
            }
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        println!(
            "Account Manager standalone launcher ({})",
            formatted_version()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_formatted_version_has_valid_platform_suffix() {
        let ver = formatted_version();
        assert!(ver.starts_with('v'));
        assert!(ver.ends_with(['w', 'm', 'l']));
    }

    #[test]
    fn test_compute_fingerprint_is_deterministic_and_sensitive() {
        let f1 = compute_fingerprint(b"core-payload-v1", b"dll-v1", "v0.2.3w");
        let f2 = compute_fingerprint(b"core-payload-v1", b"dll-v1", "v0.2.3w");
        let f3 = compute_fingerprint(b"core-payload-v2", b"dll-v1", "v0.2.3w");
        assert_eq!(f1, f2);
        assert_ne!(f1, f3);
        assert!(f1.starts_with("v0.2.3w-"));
    }
}
