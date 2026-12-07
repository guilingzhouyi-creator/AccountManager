//! Module: Cargo Build Script & Compile-Time Environment Injector
//! File Path: src-tauri/build.rs
//! Architecture Role: Build-Time Orchestrator & Native Resource Compiler
//! Responsibilities:
//!   - Inject deterministic compile-time metadata (`GAM_BUILD_GIT_HASH`, `GAM_BUILD_TIME`, `GAM_TARGET_TRIPLE`).
//!   - Resolve CDP JS asset paths (minified `gen/cdp/*.js` when built, raw `src/assets/cdp/*.js` fallback).
//!   - Compile Windows resources (.rc/.res) and sync `WebView2Loader.dll` from external build-dir.

use std::path::{Path, PathBuf};
use std::process::Command;

const FALLBACK_GIT_HASH: &str = "ada7b40";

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
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| FALLBACK_GIT_HASH.to_string())
}

fn get_deterministic_build_time() -> String {
    if let Ok(epoch) = std::env::var("SOURCE_DATE_EPOCH") {
        let trimmed = epoch.trim();
        if !trimmed.is_empty() {
            return format!("epoch:{trimmed}");
        }
    }
    if let Ok(output) = Command::new("git")
        .args(["log", "-1", "--format=%cI"])
        .output()
    {
        if output.status.success() {
            if let Ok(ts) = String::from_utf8(output.stdout) {
                let trimmed = ts.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }
    "reproducible".to_string()
}

fn emit_git_rerun_watches(manifest_dir: &Path) {
    let Some(repo_root) = manifest_dir.parent() else {
        return;
    };
    let head_path = repo_root.join(".git").join("HEAD");
    if !head_path.exists() {
        return;
    }
    println!("cargo:rerun-if-changed={}", head_path.display());
    if let Ok(head_content) = std::fs::read_to_string(&head_path) {
        let trimmed = head_content.trim();
        if let Some(rel_ref) = trimmed.strip_prefix("ref:") {
            let ref_path = repo_root.join(".git").join(rel_ref.trim());
            if ref_path.exists() {
                println!("cargo:rerun-if-changed={}", ref_path.display());
            }
        }
    }
}

fn resolve_cdp_asset(manifest_dir: &Path, file_name: &str) -> PathBuf {
    let min_path = manifest_dir.join("gen").join("cdp").join(file_name);
    if min_path.is_file() {
        return min_path;
    }
    manifest_dir
        .parent()
        .map(|root| root.join("src").join("assets").join("cdp").join(file_name))
        .unwrap_or(min_path)
}

fn main() {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()));
    emit_git_rerun_watches(&manifest_dir);
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");

    let git_hash = get_git_hash();
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    // Keep dev/test build metadata constant and release metadata commit-scoped for sccache hits.
    let build_time = if profile == "release" {
        get_deterministic_build_time()
    } else {
        "dev-cached".to_string()
    };
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());

    println!("cargo:rustc-env=GAM_BUILD_GIT_HASH={git_hash}");
    println!("cargo:rustc-env=GAM_BUILD_TIME={build_time}");
    println!("cargo:rustc-env=GAM_TARGET_TRIPLE={target}");

    let inject_path = resolve_cdp_asset(&manifest_dir, "inject.js");
    let autologin_path = resolve_cdp_asset(&manifest_dir, "autologin.js");
    println!(
        "cargo:rustc-env=AM_CDP_INJECT_PATH={}",
        inject_path.display()
    );
    println!(
        "cargo:rustc-env=AM_CDP_AUTOLOGIN_PATH={}",
        autologin_path.display()
    );
    if inject_path.exists() {
        println!("cargo:rerun-if-changed={}", inject_path.display());
    }
    if autologin_path.exists() {
        println!("cargo:rerun-if-changed={}", autologin_path.display());
    }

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

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    if target.contains("windows") {
        let out_profile_dir = out_dir.ancestors().nth(3).map(|p| p.to_path_buf());
        let target_profile_dir = manifest_dir.join("target").join(&profile);
        let target_release_dir = manifest_dir.join("target").join("release");

        let is_real_binary = |p: &Path| -> bool {
            std::fs::metadata(p)
                .map(|m| m.is_file() && m.len() > 1024)
                .unwrap_or(false)
        };

        // Remove any legacy <=64-byte stub files left over from prior builds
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

        // Sync real WebView2Loader.dll produced under external build-dir (e.g. R:/cargo-build/...)
        // back to target/<profile>/ so packaging and launcher builds locate it reliably.
        if let Some(ref prof_dir) = out_profile_dir {
            let built_dll = prof_dir.join("WebView2Loader.dll");
            let dest_dll = target_profile_dir.join("WebView2Loader.dll");
            if is_real_binary(&built_dll) && !is_real_binary(&dest_dll) {
                let _ = std::fs::create_dir_all(&target_profile_dir);
                let _ = std::fs::copy(&built_dll, &dest_dll);
            }
        }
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
