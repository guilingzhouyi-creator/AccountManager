//! Module: Cargo Build Script & Compile-Time Environment Injector
//! File Path: src-tauri/build.rs
//! Architecture Role: Build-Time Orchestrator & Native Resource Compiler
//! Dependencies & Triggers:
//!   - Executed automatically by Cargo prior to compiling `google-account-manager-core`.
//!   - Queries git CLI for commit hash and reads target architecture.
//!
//! Responsibilities:
//!   - Inject compile-time metadata (`GAM_BUILD_GIT_HASH`, `GAM_BUILD_TIME`, `GAM_TARGET_TRIPLE`).
//!   - Compile Windows resources (.rc/.res) including application icon and PE version headers.
//!   - Generate dummy binary stubs for cross-compilation target compatibility.
//!
//! Exit Semantics & Design Rationale:
//!   - Fail-soft fallback: defaults to fallback git hash and system epoch if git command is absent.
//!   - Human-Recoverable Operations Protocol:
//!     - Windows Resource Failures: Prints non-fatal warning so headless
//!       Linux/macOS builds succeed.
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
        let days_in_year = if is_leap_year(year) {
            DAYS_LEAP_YEAR
        } else {
            DAYS_NORMAL_YEAR
        };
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

    format!("{year:04}-{month:02}-{day:02} {hours:02}:{mins:02}:{s:02} UTC")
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

fn compress_payload_zlib(src: &std::path::Path, dest: &std::path::Path) {
    let needs_rebuild = match (std::fs::metadata(src), std::fs::metadata(dest)) {
        (Ok(sm), Ok(dm)) => match (sm.modified(), dm.modified()) {
            (Ok(st), Ok(dt)) => st > dt || dm.len() == 0,
            _ => true,
        },
        _ => true,
    };
    if !needs_rebuild {
        return;
    }
    if let Ok(raw) = std::fs::read(src) {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        if std::io::Write::write_all(&mut encoder, &raw).is_ok() {
            if let Ok(compressed) = encoder.finish() {
                let _ = std::fs::write(dest, compressed);
            }
        }
    }
}

fn main() {
    let git_hash = get_git_hash();
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    // Keep dev/test build metadata stable so sccache hits are preserved across commits/branches.
    let build_time = if profile == "release" {
        get_utc_timestamp()
    } else {
        "dev-cached".to_string()
    };
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());

    println!("cargo:rustc-env=GAM_BUILD_GIT_HASH={git_hash}");
    println!("cargo:rustc-env=GAM_BUILD_TIME={build_time}");
    println!("cargo:rustc-env=GAM_TARGET_TRIPLE={target}");
    println!("cargo:rerun-if-changed=.git/HEAD");

    if profile == "release" {
        if target.contains("windows-msvc") {
            println!("cargo:rustc-link-arg=/DEBUG:NONE");
        } else if target.contains("windows-gnu") {
            println!("cargo:rustc-link-arg=-s");
        } else if target.contains("apple") {
            println!("cargo:rustc-link-arg=-Wl,-dead_strip");
        }
    }

    #[cfg(feature = "desktop")]
    tauri_build::build();

    let out_dir =
        std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    let manifest_dir = std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()),
    );

    if target.contains("windows") {
        let out_profile_dir = out_dir.ancestors().nth(3).map(|p| p.to_path_buf());
        let target_profile_dir = manifest_dir.join("target").join(&profile);
        let target_release_dir = manifest_dir.join("target").join("release");

        let is_real_binary = |p: &std::path::Path| -> bool {
            std::fs::metadata(p)
                .map(|m| m.is_file() && m.len() > 1024)
                .unwrap_or(false)
        };

        // Remove any legacy 17-byte prebuild stub files that block real builds/packaging
        for dir in [&target_profile_dir, &target_release_dir] {
            for name in [
                "AccountManager-w.exe",
                "GoogleAccountManager-w.exe",
                "WebView2Loader.dll",
            ] {
                let p = dir.join(name);
                if let Ok(meta) = std::fs::metadata(&p) {
                    if meta.is_file() && meta.len() <= 64 {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }

        // Sync real WebView2Loader.dll produced under Cargo build-dir (e.g. R:/cargo-build/...)
        // back to target/<profile>/ so packaging tools find the real DLL consistently.
        if let Some(ref prof_dir) = out_profile_dir {
            let built_dll = prof_dir.join("WebView2Loader.dll");
            let dest_dll = target_profile_dir.join("WebView2Loader.dll");
            if is_real_binary(&built_dll) && !is_real_binary(&dest_dll) {
                let _ = std::fs::create_dir_all(&target_profile_dir);
                let _ = std::fs::copy(&built_dll, &dest_dll);
            }
        }

        let core_candidates: Vec<std::path::PathBuf> = [
            Some(target_release_dir.join("AccountManager-w.exe")),
            out_profile_dir.as_ref().and_then(|d| {
                d.parent()
                    .map(|p| p.join("release").join("AccountManager-w.exe"))
            }),
        ]
        .into_iter()
        .flatten()
        .collect();

        let dll_candidates: Vec<std::path::PathBuf> = [
            out_profile_dir.as_ref().and_then(|d| {
                d.parent()
                    .map(|p| p.join("release").join("WebView2Loader.dll"))
            }),
            Some(target_release_dir.join("WebView2Loader.dll")),
            out_profile_dir
                .as_ref()
                .map(|d| d.join("WebView2Loader.dll")),
            Some(target_profile_dir.join("WebView2Loader.dll")),
        ]
        .into_iter()
        .flatten()
        .collect();

        let resolved_core = core_candidates.into_iter().find(|p| is_real_binary(p));
        let resolved_dll = dll_candidates.into_iter().find(|p| is_real_binary(p));

        let core_path = match resolved_core {
            Some(p) => p,
            None => {
                if profile == "release"
                    && std::env::var_os("CARGO_BIN_NAME").as_deref()
                        == Some(std::ffi::OsStr::new("Account-Manager-w"))
                {
                    println!("cargo:warning=AccountManager-w.exe not yet built; build core desktop binary before standalone release packaging.");
                }
                let stub = out_dir.join("am_prebuild_stub_core.exe");
                if !stub.exists() {
                    let _ = std::fs::write(&stub, b"AM_PREBUILD_STUB");
                }
                stub
            }
        };

        let dll_path = match resolved_dll {
            Some(p) => p,
            None => {
                if profile == "release"
                    && std::env::var_os("CARGO_BIN_NAME").as_deref()
                        == Some(std::ffi::OsStr::new("Account-Manager-w"))
                {
                    println!("cargo:warning=WebView2Loader.dll not found in build output; build desktop target first.");
                }
                let stub = out_dir.join("am_prebuild_stub_webview2.dll");
                if !stub.exists() {
                    let _ = std::fs::write(&stub, b"AM_PREBUILD_STUB");
                }
                stub
            }
        };

        let core_zlib = out_dir.join("gam_core_payload.zlib");
        let dll_zlib = out_dir.join("gam_webview2_payload.zlib");
        compress_payload_zlib(&core_path, &core_zlib);
        compress_payload_zlib(&dll_path, &dll_zlib);

        println!("cargo:rustc-env=GAM_CORE_EXE_PATH={}", core_zlib.display());
        println!(
            "cargo:rustc-env=GAM_WEBVIEW2_LOADER_PATH={}",
            dll_zlib.display()
        );
        println!("cargo:rerun-if-changed={}", core_path.display());
        println!("cargo:rerun-if-changed={}", dll_path.display());
    } else {
        let stub = out_dir.join("gam_prebuild_stub.bin");
        if !stub.exists() {
            let _ = std::fs::write(&stub, b"");
        }
        println!("cargo:rustc-env=GAM_CORE_EXE_PATH={}", stub.display());
        println!(
            "cargo:rustc-env=GAM_WEBVIEW2_LOADER_PATH={}",
            stub.display()
        );
    }

    #[cfg(not(feature = "desktop"))]
    if target.contains("windows") {
        let pkg_version = env!("CARGO_PKG_VERSION");
        let parts: Vec<u64> = pkg_version
            .split('.')
            .filter_map(|s| s.parse().ok())
            .collect();
        let major = parts.first().copied().unwrap_or(0);
        let minor = parts.get(1).copied().unwrap_or(1);
        let patch = parts.get(2).copied().unwrap_or(0);
        let ver_u64 = (major << 48) | (minor << 32) | (patch << 16);

        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon("icons/icon.ico");
        res.set("ProductName", "Account Manager");
        res.set("FileDescription", "Account Manager (Windows)");
        res.set("OriginalFilename", "AccountManager-w.exe");
        res.set("InternalName", "AccountManager-w");
        res.set("LegalCopyright", "Copyright (c) 2026");
        res.set("FileVersion", pkg_version);
        res.set("ProductVersion", pkg_version);
        res.set_version_info(tauri_winres::VersionInfo::FILEVERSION, ver_u64);
        res.set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, ver_u64);

        if let Err(e) = res.compile() {
            eprintln!("Warning: Failed to compile windows resource: {e}");
        }
    }
}
