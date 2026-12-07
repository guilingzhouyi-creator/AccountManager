//! Build script for `am-launcher`: compresses core desktop binaries with Zstd (level 19)
//! and embeds Windows application icon/version resources.

use std::path::{Path, PathBuf};

fn is_real_binary(p: &Path) -> bool {
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.len() > 1024)
        .unwrap_or(false)
}

fn compress_payload_zstd(src: &Path, dest: &Path) {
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
        if let Ok(compressed) = zstd::stream::encode_all(std::io::Cursor::new(&raw), 19) {
            let _ = std::fs::write(dest, compressed);
        }
    }
}

fn main() {
    let profile = std::env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_else(|_| ".".to_string()));
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()));
    let tauri_dir = manifest_dir
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| manifest_dir.clone());

    if profile == "release" {
        if target.contains("windows-msvc") {
            println!("cargo:rustc-link-arg=/DEBUG:NONE");
        } else if target.contains("windows-gnu") {
            println!("cargo:rustc-link-arg=-s");
        } else if target.contains("apple") {
            println!("cargo:rustc-link-arg=-Wl,-dead_strip");
        }
    }

    if target.contains("windows") {
        let out_profile_dir = out_dir.ancestors().nth(3).map(|p| p.to_path_buf());
        let target_release_dir = tauri_dir.join("target").join("release");

        let core_candidates: Vec<PathBuf> = [
            out_profile_dir
                .as_ref()
                .map(|d| d.join("AccountManager-w.exe")),
            out_profile_dir.as_ref().and_then(|d| {
                d.parent()
                    .map(|p| p.join("release").join("AccountManager-w.exe"))
            }),
            Some(target_release_dir.join("AccountManager-w.exe")),
        ]
        .into_iter()
        .flatten()
        .collect();

        let dll_candidates: Vec<PathBuf> = [
            out_profile_dir
                .as_ref()
                .map(|d| d.join("WebView2Loader.dll")),
            out_profile_dir.as_ref().and_then(|d| {
                d.parent()
                    .map(|p| p.join("release").join("WebView2Loader.dll"))
            }),
            Some(target_release_dir.join("WebView2Loader.dll")),
        ]
        .into_iter()
        .flatten()
        .collect();

        let resolved_core = core_candidates.into_iter().find(|p| is_real_binary(p));
        let resolved_dll = dll_candidates.into_iter().find(|p| is_real_binary(p));

        let core_path = match resolved_core {
            Some(p) => {
                println!("cargo:rerun-if-changed={}", p.display());
                p
            }
            None => {
                if profile == "release" {
                    println!(
                        "cargo:warning=AccountManager-w.exe not found yet; build desktop binary before standalone release packaging."
                    );
                }
                let stub = out_dir.join("am_prebuild_stub_core.exe");
                if !stub.exists() {
                    let _ = std::fs::write(&stub, b"AM_PREBUILD_STUB");
                }
                stub
            }
        };

        let dll_path = match resolved_dll {
            Some(p) => {
                println!("cargo:rerun-if-changed={}", p.display());
                p
            }
            None => {
                if profile == "release" {
                    println!(
                        "cargo:warning=WebView2Loader.dll not found; build desktop target first."
                    );
                }
                let stub = out_dir.join("am_prebuild_stub_webview2.dll");
                if !stub.exists() {
                    let _ = std::fs::write(&stub, b"AM_PREBUILD_STUB");
                }
                stub
            }
        };

        let core_zst = out_dir.join("gam_core_payload.zst");
        let dll_zst = out_dir.join("gam_webview2_payload.zst");
        compress_payload_zstd(&core_path, &core_zst);
        compress_payload_zstd(&dll_path, &dll_zst);

        println!("cargo:rustc-env=GAM_CORE_EXE_PATH={}", core_zst.display());
        println!(
            "cargo:rustc-env=GAM_WEBVIEW2_LOADER_PATH={}",
            dll_zst.display()
        );

        let pkg_version = env!("CARGO_PKG_VERSION");
        let parts: Vec<u64> = pkg_version
            .split('.')
            .filter_map(|s| s.parse().ok())
            .collect();
        let major = parts.first().copied().unwrap_or(0);
        let minor = parts.get(1).copied().unwrap_or(1);
        let patch = parts.get(2).copied().unwrap_or(0);
        let ver_u64 = (major << 48) | (minor << 32) | (patch << 16);

        let icon_path = tauri_dir.join("icons").join("icon.ico");
        if icon_path.exists() {
            println!("cargo:rerun-if-changed={}", icon_path.display());
            let mut res = tauri_winres::WindowsResource::new();
            res.set_icon(&icon_path.to_string_lossy());
            res.set("ProductName", "Account Manager");
            res.set(
                "FileDescription",
                "Account Manager Standalone Launcher (Windows)",
            );
            res.set("OriginalFilename", "Account-Manager-w.exe");
            res.set("InternalName", "Account-Manager-w");
            res.set("LegalCopyright", "Copyright (c) 2026");
            res.set("FileVersion", pkg_version);
            res.set("ProductVersion", pkg_version);
            res.set_version_info(tauri_winres::VersionInfo::FILEVERSION, ver_u64);
            res.set_version_info(tauri_winres::VersionInfo::PRODUCTVERSION, ver_u64);
            if let Err(e) = res.compile() {
                eprintln!("Warning: Failed to compile launcher windows resource: {e}");
            }
        }
    } else {
        let stub = out_dir.join("am_prebuild_stub.bin");
        if !stub.exists() {
            let _ = std::fs::write(&stub, b"");
        }
        println!("cargo:rustc-env=GAM_CORE_EXE_PATH={}", stub.display());
        println!(
            "cargo:rustc-env=GAM_WEBVIEW2_LOADER_PATH={}",
            stub.display()
        );
    }
}
