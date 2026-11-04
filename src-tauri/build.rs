//! Module: Cargo Build Script & Compile-Time Environment Injector
//! File Path: src-tauri/build.rs
//! Architecture Role: Build-Time Orchestrator & Native Resource Compiler
//! Dependencies & Triggers:
//!   - Executed automatically by Cargo prior to compiling `google-account-manager-core`.
//!   - Queries git CLI for commit hash and reads target architecture.
//! Responsibilities:
//!   - Inject compile-time metadata (`GAM_BUILD_GIT_HASH`, `GAM_BUILD_TIME`, `GAM_TARGET_TRIPLE`).
//!   - Compile Windows resources (.rc/.res) including application icon and PE version headers.
//!   - Generate dummy binary stubs for cross-compilation target compatibility.
//! Exit Semantics & Design Rationale:
//!   - Fail-soft fallback: defaults to fallback git hash and system epoch if git command is absent.
//!   - Human-Recoverable Operations Protocol:
//!     - Windows Resource Failures: Prints non-fatal warning so headless Linux/macOS builds succeed.
//!   - Agent Quick Reference:
//!     - Target check: `target.contains("windows")`

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const SECS_PER_DAY: u64 = 86400;
const SECS_PER_HOUR: u64 = 3600;
const SECS_PER_MIN: u64 = 60;
const EPOCH_START_YEAR: i64 = 1970;
const DAYS_NORMAL_YEAR: i64 = 365;
const DAYS_LEAP_YEAR: i64 = 366;
const FALLBACK_GIT_HASH: &str = "ada7b40";

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn compute_calendar_date(mut remaining_days: i64) -> (i64, u32, u32) {
    let mut year = EPOCH_START_YEAR;
    loop {
        let days_in_year = if is_leap_year(year) { DAYS_LEAP_YEAR } else { DAYS_NORMAL_YEAR };
        if remaining_days >= days_in_year {
            remaining_days -= days_in_year;
            year += 1;
        } else {
            break;
        }
    }

    let feb_days = if is_leap_year(year) { 29 } else { 28 };
    let days_in_months = [31, feb_days, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

    let mut month = 1;
    for &dim in &days_in_months {
        if remaining_days >= dim {
            remaining_days -= dim;
            month += 1;
        } else {
            break;
        }
    }
    let day = (remaining_days + 1) as u32;
    (year, month, day)
}

fn get_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let days = (secs / SECS_PER_DAY) as i64;
    let rem_secs = secs % SECS_PER_DAY;
    let hours = rem_secs / SECS_PER_HOUR;
    let mins = (rem_secs % SECS_PER_HOUR) / SECS_PER_MIN;
    let s = rem_secs % SECS_PER_MIN;

    let (year, month, day) = compute_calendar_date(days);

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        year, month, day, hours, mins, s
    )
}

fn get_git_hash() -> String {
    Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|output| {
            if output.status.success() {
                String::from_utf8(output.stdout)
                    .ok()
                    .map(|s| s.trim().to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| FALLBACK_GIT_HASH.to_string())
}

fn main() {
    let git_hash = get_git_hash();
    let build_time = get_utc_timestamp();
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());

    println!("cargo:rustc-env=GAM_BUILD_GIT_HASH={}", git_hash);
    println!("cargo:rustc-env=GAM_BUILD_TIME={}", build_time);
    println!("cargo:rustc-env=GAM_TARGET_TRIPLE={}", target);
    println!("cargo:rerun-if-changed=.git/HEAD");

    #[cfg(feature = "desktop")]
    tauri_build::build();

    #[cfg(not(feature = "desktop"))]
    if target.contains("windows") {
        let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()));
        let release_dir = manifest_dir.join("target").join("release");
        let _ = std::fs::create_dir_all(&release_dir);
        let dummy_exe = release_dir.join("GoogleAccountManager-w.exe");
        if !dummy_exe.exists() {
            let _ = std::fs::write(&dummy_exe, b"GAM_PREBUILD_STUB");
        }
        let dummy_dll = release_dir.join("WebView2Loader.dll");
        if !dummy_dll.exists() {
            let _ = std::fs::write(&dummy_dll, b"GAM_PREBUILD_STUB");
        }

        let pkg_version = env!("CARGO_PKG_VERSION");
        let parts: Vec<u64> = pkg_version.split('.').filter_map(|s| s.parse().ok()).collect();
        let major = parts.first().copied().unwrap_or(0);
        let minor = parts.get(1).copied().unwrap_or(1);
        let patch = parts.get(2).copied().unwrap_or(0);
        let ver_u64 = (major << 48) | (minor << 32) | (patch << 16);

        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon("icons/icon.ico");
        res.set("ProductName", "Google Account Manager");
        res.set("FileDescription", "Google & ChatGPT Account Manager (Windows)");
        res.set("OriginalFilename", "GoogleAccountManager-w.exe");
        res.set("InternalName", "GoogleAccountManager-w");
        res.set("LegalCopyright", "Copyright (c) 2026");
        res.set("FileVersion", pkg_version);
        res.set("ProductVersion", pkg_version);
        res.set_version_info(tauri_winres::VersionInfo::FILEVERSION, ver_u64);
        res.set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, ver_u64);

        if let Err(e) = res.compile() {
            eprintln!("Warning: Failed to compile windows resource: {}", e);
        }
    }
}

