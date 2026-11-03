use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn get_utc_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let days = secs / 86400;
    let rem_secs = secs % 86400;
    let hours = rem_secs / 3600;
    let mins = (rem_secs % 3600) / 60;
    let s = rem_secs % 60;

    let mut year = 1970;
    let mut d = days;
    loop {
        let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let days_in_year = if is_leap { 366 } else { 365 };
        if d >= days_in_year {
            d -= days_in_year;
            year += 1;
        } else {
            break;
        }
    }

    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let days_in_months = [
        31,
        if is_leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];

    let mut month = 1;
    for &dim in &days_in_months {
        if d >= dim {
            d -= dim;
            month += 1;
        } else {
            break;
        }
    }
    let day = d + 1;

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        year, month, day, hours, mins, s
    )
}

fn get_git_hash() -> String {
    Command::new("git")
        .args(&["rev-parse", "--short", "HEAD"])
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
        .unwrap_or_else(|| "ada7b40".to_string())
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
        let major = parts.get(0).copied().unwrap_or(0);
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
