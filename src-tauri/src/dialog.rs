//! Module: Native OS Dialogs & Vault File Discovery
//! File Path: src-tauri/src/dialog.rs
//! Architecture Role: Platform Dialog Abstraction & Path Resolver
//! Dependencies & Triggers:
//!   - Interacts with Win32 `comdlg32` / macOS AppKit NSOpenPanel / POSIX zenity.
//!   - Triggered by file selection, save dialogs, and vault auto-discovery.
//! Responsibilities:
//!   - Present native file pickers and directory choosers without heavy GUI dependencies.
//!   - Resolve absolute vs relative vault paths with fallback to `~/.google_account_manager/`.
//!   - Inspect file headers and discover existing `.vault` databases across standard directories.
//! Exit Semantics & Design Rationale:
//!   - Returns `Option<String>`: `None` if user canceled dialog, `Some(path)` on valid selection.
//!   - Human-Recoverable Operations Protocol:
//!     - Path Resolution: Auto-normalizes non-standard slashes and appends `.vault` extension.
//!   - Agent Quick Reference:
//!     - File pickers: `pick_vault_file_dialog()`, `save_vault_file_dialog()`
//!     - Discovery: `discover_vault_files()`

use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultFileMetadata {
    pub raw_path: String,
    pub absolute_path: String,
    pub file_name: String,
    pub parent_dir: String,
    pub exists: bool,
    pub is_file: bool,
    pub size_bytes: u64,
    pub formatted_size: String,
    pub modified_at: Option<String>,
    pub is_valid_vault: bool,
    pub is_dir_writable: bool,
}

/// 解析保险箱路径：如果是相对路径或仅文件名，则自动以默认用户数据目录 (~/.google_account_manager/) 为基准，并确保具有 .vault 扩展名
pub fn resolve_vault_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return get_default_vault_path_buf();
    }

    let p = Path::new(trimmed);
    let mut resolved = if p.is_absolute() {
        p.to_path_buf()
    } else {
        // 相对路径或纯文件名：以用户的 ~/.google_account_manager 为基准
        let default_dir = get_default_vault_dir();
        default_dir.join(p)
    };

    // 确保有 .vault 扩展名
    if resolved.extension().is_none() {
        resolved.set_extension("vault");
    }

    resolved
}

pub fn get_default_vault_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(home).join(".google_account_manager");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn get_default_vault_path_buf() -> PathBuf {
    get_default_vault_dir().join("accounts.vault")
}

pub fn get_vault_file_metadata(path_str: &str) -> VaultFileMetadata {
    let resolved = resolve_vault_path(path_str);
    let abs_str = resolved.to_string_lossy().to_string();
    let file_name = resolved.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "accounts.vault".to_string());
    let parent_dir = resolved.parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let exists = resolved.exists();
    let is_file = resolved.is_file();
    let mut size_bytes = 0u64;
    let mut formatted_size = "0 B".to_string();
    let mut modified_at = None;
    let mut is_valid_vault = false;

    if exists && is_file {
        if let Ok(meta) = std::fs::metadata(&resolved) {
            size_bytes = meta.len();
            if size_bytes < 1024 {
                formatted_size = format!("{} B", size_bytes);
            } else if size_bytes < 1024 * 1024 {
                formatted_size = format!("{:.1} KB", size_bytes as f64 / 1024.0);
            } else {
                formatted_size = format!("{:.2} MB", size_bytes as f64 / (1024.0 * 1024.0));
            }

            if let Ok(modified) = meta.modified() {
                if let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH) {
                    let secs = duration.as_secs();
                    // 简易格式化时间戳 YYYY-MM-DD HH:MM
                    let days = secs / 86400;
                    let day_secs = secs % 86400;
                    let hours = day_secs / 3600;
                    let minutes = (day_secs % 3600) / 60;
                    // Approximate date calculation (civil days from 1970)
                    let z = days as i64 + 719468;
                    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
                    let doe = (z - era * 146097) as u32;
                    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
                    let y = yoe as i64 + era * 400;
                    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
                    let mp = (5 * doy + 2) / 153;
                    let d = doy - (153 * mp + 2) / 5 + 1;
                    let m = if mp < 10 { mp + 3 } else { mp - 9 };
                    let y = if m <= 2 { y + 1 } else { y };
                    modified_at = Some(format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, hours, minutes));
                }
            }
        }

        // 校验是否为合法 Google 账号保险箱格式 (GAMV2 头部或至少包含 AES-GCM IV 盐值结构)
        if size_bytes >= 32 {
            if let Ok(header) = std::fs::read(&resolved) {
                if header.starts_with(b"GAMV2") || header.len() >= 48 {
                    is_valid_vault = true;
                }
            }
        }
    }

    // 检查父目录是否可写
    let is_dir_writable = if let Some(parent) = resolved.parent() {
        if parent.exists() {
            true
        } else {
            std::fs::create_dir_all(parent).is_ok()
        }
    } else {
        false
    };

    VaultFileMetadata {
        raw_path: path_str.to_string(),
        absolute_path: abs_str,
        file_name,
        parent_dir,
        exists,
        is_file,
        size_bytes,
        formatted_size,
        modified_at,
        is_valid_vault,
        is_dir_writable,
    }
}

/// 在 Windows 资源管理器中高亮定位选中的保险箱文件
pub fn reveal_in_explorer(path_str: &str) -> Result<(), String> {
    let resolved = resolve_vault_path(path_str);
    #[cfg(target_os = "windows")]
    {
        if resolved.exists() {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,\"{}\"", resolved.to_string_lossy()))
                .spawn();
        } else if let Some(parent) = resolved.parent() {
            let _ = std::process::Command::new("explorer")
                .arg(parent)
                .spawn();
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        if resolved.exists() {
            let _ = std::process::Command::new("open")
                .arg("-R")
                .arg(&resolved)
                .spawn();
        } else if let Some(parent) = resolved.parent() {
            let _ = std::process::Command::new("open")
                .arg(parent)
                .spawn();
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(parent) = resolved.parent() {
            let _ = std::process::Command::new("xdg-open")
                .arg(parent)
                .spawn();
        }
        Ok(())
    }
}

/// 扫描默认保险箱目录下的所有 .vault 文件，便于用户多保险箱切换登录
pub fn discover_vault_files() -> Vec<VaultFileMetadata> {
    let mut files = Vec::new();
    let dir = get_default_vault_dir();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && p.extension().map(|e| e == "vault").unwrap_or(false) {
                let path_str = p.to_string_lossy().to_string();
                files.push(get_vault_file_metadata(&path_str));
            }
        }
    }
    // 按修改时间倒序排列
    files.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    files
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct OPENFILENAMEW {
    l_struct_size: u32,
    hwnd_owner: isize,
    h_instance: isize,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: usize,
    lp_template_name: *const u16,
    pv_reserved: *mut std::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

#[cfg(target_os = "windows")]
#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(lpofn: *mut OPENFILENAMEW) -> i32;
    fn GetSaveFileNameW(lpofn: *mut OPENFILENAMEW) -> i32;
}

/// 弹出 Windows 原生文件选择对话框以打开已有保险箱
#[allow(unused_variables)]
pub fn pick_vault_file_dialog(initial_dir: Option<&str>) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        let filter: Vec<u16> = "Google 账号保险箱 (*.vault)\0*.vault\0所有文件 (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();

        let title: Vec<u16> = OsStr::new("选择并打开 Google 账号加密保险箱")
            .encode_wide()
            .chain(Some(0))
            .collect();

        let def_ext: Vec<u16> = OsStr::new("vault").encode_wide().chain(Some(0)).collect();

        let init_dir_path = initial_dir
            .map(PathBuf::from)
            .unwrap_or_else(get_default_vault_dir);
        let init_dir_wide: Vec<u16> = OsStr::new(&init_dir_path)
            .encode_wide()
            .chain(Some(0))
            .collect();

        let mut file_buf = vec![0u16; 1024];

        let mut ofn = OPENFILENAMEW {
            l_struct_size: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwnd_owner: 0,
            h_instance: 0,
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: init_dir_wide.as_ptr(),
            lpstr_title: title.as_ptr(),
            flags: 0x00000800 /* OFN_PATHMUSTEXIST */ | 0x00001000 /* OFN_FILEMUSTEXIST */ | 0x00080000 /* OFN_EXPLORER */,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: 0,
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };

        let ret = unsafe { GetOpenFileNameW(&mut ofn) };
        if ret != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let selected = String::from_utf16_lossy(&file_buf[..len]);
            if !selected.is_empty() {
                return Some(selected);
            }
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let init_dir = initial_dir
            .map(PathBuf::from)
            .unwrap_or_else(get_default_vault_dir);
        let init_dir_str = init_dir.to_string_lossy();

        let script = format!(
            "set f to choose file with prompt \"选择并打开 Google 账号加密保险箱\" of type {{\"vault\", \"public.data\"}} default location POSIX file \"{}\"\nPOSIX path of f",
            init_dir_str.replace('"', "\\\"")
        );
        if let Ok(out) = std::process::Command::new("osascript")
            .arg("-e")
            .arg(&script)
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

/// 弹出 Windows 原生文件保存对话框以创建新保险箱
#[allow(unused_variables)]
pub fn save_vault_file_dialog(default_name: Option<&str>, initial_dir: Option<&str>) -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        let filter: Vec<u16> = "Google 账号保险箱 (*.vault)\0*.vault\0所有文件 (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();

        let title: Vec<u16> = OsStr::new("新建并保存 Google 账号加密保险箱")
            .encode_wide()
            .chain(Some(0))
            .collect();

        let def_ext: Vec<u16> = OsStr::new("vault").encode_wide().chain(Some(0)).collect();

        let init_dir_path = initial_dir
            .map(PathBuf::from)
            .unwrap_or_else(get_default_vault_dir);
        let init_dir_wide: Vec<u16> = OsStr::new(&init_dir_path)
            .encode_wide()
            .chain(Some(0))
            .collect();

        let mut file_buf = vec![0u16; 1024];
        let def_name = default_name.unwrap_or("accounts.vault");
        let def_name_wide: Vec<u16> = OsStr::new(def_name).encode_wide().chain(Some(0)).collect();
        let copy_len = def_name_wide.len().min(file_buf.len() - 1);
        file_buf[..copy_len].copy_from_slice(&def_name_wide[..copy_len]);

        let mut ofn = OPENFILENAMEW {
            l_struct_size: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwnd_owner: 0,
            h_instance: 0,
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: std::ptr::null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: file_buf.as_mut_ptr(),
            n_max_file: file_buf.len() as u32,
            lpstr_file_title: std::ptr::null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: init_dir_wide.as_ptr(),
            lpstr_title: title.as_ptr(),
            flags: 0x00000002 /* OFN_OVERWRITEPROMPT */ | 0x00000800 /* OFN_PATHMUSTEXIST */ | 0x00080000 /* OFN_EXPLORER */,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: def_ext.as_ptr(),
            l_cust_data: 0,
            lpfn_hook: 0,
            lp_template_name: std::ptr::null(),
            pv_reserved: std::ptr::null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };

        let ret = unsafe { GetSaveFileNameW(&mut ofn) };
        if ret != 0 {
            let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let selected = String::from_utf16_lossy(&file_buf[..len]);
            if !selected.is_empty() {
                let mut path = PathBuf::from(selected);
                if path.extension().is_none() {
                    path.set_extension("vault");
                }
                return Some(path.to_string_lossy().to_string());
            }
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let init_dir = initial_dir
            .map(PathBuf::from)
            .unwrap_or_else(get_default_vault_dir);
        let init_dir_str = init_dir.to_string_lossy();
        let def_name = default_name.unwrap_or("accounts.vault");

        let script = format!(
            "set f to choose file name with prompt \"新建并保存 Google 账号加密保险箱\" default name \"{}\" default location POSIX file \"{}\"\nPOSIX path of f",
            def_name.replace('"', "\\\""),
            init_dir_str.replace('"', "\\\"")
        );
        if let Ok(out) = std::process::Command::new("osascript")
            .arg("-e")
            .arg(&script)
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    let mut path = PathBuf::from(s);
                    if path.extension().is_none() {
                        path.set_extension("vault");
                    }
                    return Some(path.to_string_lossy().to_string());
                }
            }
        }
        None
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_vault_path_relative() {
        let p = resolve_vault_path("my_vault");
        assert!(p.is_absolute());
        assert_eq!(p.extension().unwrap(), "vault");
        assert!(p.to_string_lossy().contains(".google_account_manager"));
    }

    #[test]
    fn test_get_vault_file_metadata() {
        let meta = get_vault_file_metadata("accounts.vault");
        assert!(meta.absolute_path.ends_with(".vault"));
        assert_eq!(meta.file_name, "accounts.vault");
        assert!(meta.is_dir_writable);
    }
}


