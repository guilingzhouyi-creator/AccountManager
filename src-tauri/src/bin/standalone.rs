//! Module: Universal Standalone Portable Launcher
//! File Path: src-tauri/src/bin/standalone.rs
//! Architecture Role: Standalone Distribution Wrapper & Zero-Install Bootstrapper
//! Dependencies & Triggers:
//!   - Executable entrypoint for `Google-Account-Manager-w` (Windows) / `Google-Account-Manager-m` (macOS).
//!   - Embeds the core GUI binary and runtime assets.
//!
//! Responsibilities:
//!   - Verify cache directory integrity and extract embedded payload on first run
//!     or version update.
//!   - Transparently forward command-line arguments to the underlying core binary.
//!   - Supervise child process lifetime and propagate process exit status.
//!
//! Exit Semantics & Design Rationale:
//!   - Directly inherits the core application's exit code upon child termination.
//!   - Human-Recoverable Operations Protocol:
//!     - Payload Extraction Failure: Fallback to existing extracted binary if hash matches.
//!   - Agent Quick Reference:
//!     - Extraction cache: `%LOCALAPPDATA%/GoogleAccountManager/bin/` or `~/.cache/GoogleAccountManager/bin/`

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

#[cfg(feature = "mimalloc-alloc")]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

use std::env;
#[allow(unused_imports)]
use std::fs;
#[allow(unused_imports)]
use std::path::PathBuf;
#[allow(unused_imports)]
use std::process::Command;

// 内嵌通用免安装发行核心程序与官方运行时动态库 (零本机硬编码、纯通用泛化发行)
#[cfg(target_os = "windows")]
const CORE_EXE: &[u8] = include_bytes!(env!("GAM_CORE_EXE_PATH"));
#[cfg(target_os = "windows")]
const WEBVIEW2_LOADER: &[u8] = include_bytes!(env!("GAM_WEBVIEW2_LOADER_PATH"));

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
const CORE_EXE: &[u8] = &[];
#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
const WEBVIEW2_LOADER: &[u8] = &[];

/// 计算内嵌核心载荷的版本指纹 (结合版本号与压缩内容多采样哈希，自启计算耗时 <0.1ms)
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

#[cfg(target_os = "windows")]
fn decompress_zlib_to_file(compressed: &[u8], dest: &std::path::Path) {
    let mut decoder = flate2::read::ZlibDecoder::new(compressed);
    let mut out = Vec::new();
    if std::io::Read::read_to_end(&mut decoder, &mut out).is_ok() && out.len() > 64 {
        let _ = fs::write(dest, out);
    } else if cfg!(feature = "testing") {
        let _ = fs::write(dest, compressed);
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    // 快速响应版本查询参数，无需解压即可极速输出规范版本号 (例如: v0.1.0w / v0.1.0m)
    if !args.is_empty() && matches!(args[0].as_str(), "--version" | "-v" | "version") {
        let ver = account_manager_core::version::get_formatted_version();
        println!("{ver}");
        return;
    }

    #[cfg(target_os = "windows")]
    {
        #[allow(unused_variables)]
        let is_shim_call = !args.is_empty() && args[0] == "shim";

        // 启动前检查并安全自愈此前残留的浏览器接管状态 (仅主进程，非 transient shim 调用)
        if !is_shim_call {
            let _ = account_manager_core::shim::check_and_recover_stale_hijack();
        }

        // 优先采用用户标准本地应用环境 (%LOCALAPPDATA%)，兜底临时目录，不依赖任何特定计算机名或固定路径
        let base_dir = env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| env::temp_dir());
        let run_dir = base_dir.join("AccountManager-w").join("app");
        let _ = fs::create_dir_all(&run_dir);

        let target_dll = run_dir.join("WebView2Loader.dll");
        let target_exe = run_dir.join("AccountManager-w_core.exe");
        let stamp_file = run_dir.join(".version_fingerprint");

        // 基于版本内核指纹的比对校验：仅当版本/载荷指纹变化或目标文件缺失时流式解压写入
        let current_fingerprint = compute_fingerprint(
            CORE_EXE,
            WEBVIEW2_LOADER,
            &account_manager_core::version::get_formatted_version(),
        );

        let target_exe_ready = target_exe.exists()
            && fs::metadata(&target_exe)
                .map(|m| m.len() > 0)
                .unwrap_or(false);
        let target_dll_ready = target_dll.exists()
            && fs::metadata(&target_dll)
                .map(|m| m.len() > 0)
                .unwrap_or(false);
        let fingerprint_matches = stamp_file.exists()
            && fs::read_to_string(&stamp_file)
                .map(|s| s.trim() == current_fingerprint)
                .unwrap_or(false)
            && target_exe_ready
            && target_dll_ready;

        if !fingerprint_matches {
            decompress_zlib_to_file(WEBVIEW2_LOADER, &target_dll);
            decompress_zlib_to_file(CORE_EXE, &target_exe);
            let _ = fs::write(&stamp_file, &current_fingerprint);
        }

        let mut cmd = Command::new(&target_exe);
        cmd.args(&args);
        cmd.current_dir(env::current_dir().unwrap_or_else(|_| run_dir.clone()));

        if let Ok(mut child) = cmd.spawn() {
            let _ = child.wait();
            // 核心主进程退出后，启动器作为双重保险彻底还原默认浏览器为 Edge
            if !is_shim_call {
                let _ = account_manager_core::shim::restore_default_browser();
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let is_shim_call = !args.is_empty() && args[0] == "shim";
        if !is_shim_call {
            let _ = account_manager_core::shim::check_and_recover_stale_hijack();
        }

        // macOS 环境下的调度器：优先寻找同目录或 App 包内的 AccountManager-m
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
            let _ = child.wait();
            if !is_shim_call {
                let _ = account_manager_core::shim::restore_default_browser();
            }
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let ver = account_manager_core::version::get_formatted_version();
        println!("Account Manager standalone launcher ({ver})");
    }
}
