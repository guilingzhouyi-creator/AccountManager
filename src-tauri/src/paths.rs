//! Module: Unified Application Path Hierarchy & Natural Sorting Engine
//! File Path: src-tauri/src/paths.rs
//! Architecture Role: Domain Foundation & Filesystem Path Authority
//! Dependencies & Triggers:
//!   - Consumed across all subsystems (dialog, logger, shim, proxy, browser, server, window_state).
//!   - Cross-platform resolution of user data, logs, database files, and locks.
//!
//! Responsibilities:
//!   - Provide single source of truth for `~/.account_manager/` and its subdirectories.
//!   - Standardize path normalization (slashes, relative resolution, extension enforcement).
//!   - Implement high-performance natural alphanumeric collation for file names.
//!
//! Exit Semantics & Design Rationale:
//!   - Guarantees directory creation when resolving standard data directories.
//!   - Human-Recoverable Operations Protocol:
//!     - Path Healing: Auto-corrects malformed slashes and enforces `.vault` extensions.
//!   - Agent Quick Reference:
//!     - Directory getters: `get_app_home_dir()`, `get_logs_dir()`, `get_browser_profiles_dir()`
//!     - File getters: `get_default_vault_path_buf()`, `get_window_state_path()`
//!     - Helpers: `normalize_vault_path()`, `natural_sort_cmp()`, `sort_vault_metadata_list()`

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// 默认根数据文件夹名称
pub const APP_DATA_DIR_NAME: &str = ".account_manager";

/// 旧版本遗留数据文件夹名称（仅限单向升迁；迁移完成后立即归档封存并退役）
pub const LEGACY_APP_DATA_DIR_NAME: &str = ".google_account_manager";
const LEGACY_RETIRED_DIR_NAME: &str = ".google_account_manager.retired_v02";
const LEGACY_MIGRATION_SEAL_FILE: &str = ".migrated_from_legacy_v3";

/// 默认保险箱文件名
pub const DEFAULT_VAULT_FILENAME: &str = "accounts.vault";

/// 保险箱文件标准扩展名
pub const VAULT_EXTENSION: &str = "vault";

static MIGRATED_APP_HOME: OnceLock<PathBuf> = OnceLock::new();

fn copy_missing_entries_recursive(src: &Path, dst: &Path) {
    let Ok(entries) = std::fs::read_dir(src) else {
        return;
    };
    let _ = std::fs::create_dir_all(dst);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_lossy = name.to_string_lossy();
        if name_lossy.ends_with(".lock") {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        if src_path.is_dir() {
            copy_missing_entries_recursive(&src_path, &dst_path);
        } else if src_path.is_file() && !dst_path.exists() {
            let _ = std::fs::copy(&src_path, &dst_path);
        }
    }
}

fn retire_legacy_dir(base_dir: &Path, legacy: &Path) {
    let retired = base_dir.join(LEGACY_RETIRED_DIR_NAME);
    if !retired.exists() && std::fs::rename(legacy, &retired).is_ok() {
        return;
    }
    let _ = std::fs::write(
        legacy.join(LEGACY_MIGRATION_SEAL_FILE),
        b"retired=true\ntarget=.account_manager\n",
    );
}

fn ensure_migrated_dir(base_dir: &Path) -> PathBuf {
    let target = base_dir.join(APP_DATA_DIR_NAME);
    let legacy = base_dir.join(LEGACY_APP_DATA_DIR_NAME);
    let seal_file = target.join(LEGACY_MIGRATION_SEAL_FILE);

    if legacy.is_dir() && !seal_file.exists() {
        if !target.exists() {
            if std::fs::rename(&legacy, &target).is_err() {
                copy_missing_entries_recursive(&legacy, &target);
                retire_legacy_dir(base_dir, &legacy);
            }
        } else {
            copy_missing_entries_recursive(&legacy, &target);
            retire_legacy_dir(base_dir, &legacy);
        }
        let _ = std::fs::create_dir_all(&target);
        let _ = std::fs::write(&seal_file, b"upgraded_to=AMVT-v2/Schema-v3\n");
    } else {
        let _ = std::fs::create_dir_all(&target);
    }
    target
}

/// 获取跨平台统一的应用数据根目录 (`~/.account_manager`，旧目录仅一次性单向升迁并自动封存退役)
pub fn get_app_home_dir() -> PathBuf {
    MIGRATED_APP_HOME
        .get_or_init(|| {
            let home = std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_else(|_| ".".into());
            ensure_migrated_dir(&PathBuf::from(home))
        })
        .clone()
}

/// 获取默认保险箱文件的完整绝对路径 (`~/.account_manager/accounts.vault`)
pub fn get_default_vault_path_buf() -> PathBuf {
    get_app_home_dir().join(DEFAULT_VAULT_FILENAME)
}

/// 获取系统运行日志目录 (`~/.account_manager/logs`)
pub fn get_logs_dir() -> PathBuf {
    let dir = get_app_home_dir().join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// 获取默认主日志文件路径 (`~/.account_manager/logs/app.log`)
pub fn get_default_log_path() -> PathBuf {
    get_logs_dir().join("app.log")
}

/// 获取结构化 Agent 诊断事件流路径 (`~/.account_manager/logs/events.jsonl`)
pub fn get_events_log_path() -> PathBuf {
    get_logs_dir().join("events.jsonl")
}

/// 获取系统崩溃排障日志路径 (`~/.account_manager/logs/crash.log`)
pub fn get_crash_log_path() -> PathBuf {
    get_logs_dir().join("crash.log")
}

/// 获取代理节点配置扩充库路径 (`~/.account_manager/proxy_db.json`)
pub fn get_proxy_db_path() -> PathBuf {
    get_app_home_dir().join("proxy_db.json")
}

/// 获取桌面窗口状态持久化路径 (`~/.account_manager/window_state.json`)
pub fn get_window_state_path() -> PathBuf {
    get_app_home_dir().join("window_state.json")
}

/// 获取多账号隔离浏览器指纹沙箱根目录 (`~/.account_manager/browsers`)
pub fn get_browser_profiles_dir() -> PathBuf {
    let dir = get_app_home_dir().join("browsers");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// 获取系统浏览器接管活跃标志文件路径
pub fn get_browser_hijack_state_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("USERPROFILE"))
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    let base_path = PathBuf::from(base);
    let target = base_path
        .join(APP_DATA_DIR_NAME)
        .join("browser_hijack_active.json");
    if !target.exists() {
        let legacy = base_path
            .join(LEGACY_APP_DATA_DIR_NAME)
            .join("browser_hijack_active.json");
        if legacy.is_file() {
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::rename(&legacy, &target).is_err() {
                let _ = std::fs::copy(&legacy, &target);
                let _ = std::fs::remove_file(&legacy);
            }
        }
    }
    target
}

/// 获取本地 HTTP 网关运行时端口与会话 Bearer Token 信息文件路径 (`~/.account_manager/runtime_gateway.json`)
pub fn get_runtime_gateway_path() -> PathBuf {
    get_app_home_dir().join("runtime_gateway.json")
}

/// 获取单实例运行锁文件路径 (`~/.account_manager/{name}.lock`)
pub fn get_lock_file_path(name: &str) -> PathBuf {
    get_app_home_dir().join(format!("{name}.lock"))
}

/// 获取专属 WebView2 用户缓存目录 (Windows 优化)
pub fn get_webview2_user_data_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(base)
        .join(APP_DATA_DIR_NAME)
        .join("webview2_app");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// 权威解析并标准化保险箱路径：
/// 1. 过滤两端空白及被意外包裹的引号
/// 2. 相对路径或纯文件名自动锚定至 `~/.account_manager/`
/// 3. 补全缺少的文件扩展名 `.vault`
pub fn normalize_vault_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return get_default_vault_path_buf();
    }

    // 剔除可能存在的两端成对双引号或单引号
    let unquoted = if (trimmed.starts_with('"') && trimmed.ends_with('"'))
        || (trimmed.starts_with('\'') && trimmed.ends_with('\''))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    let p = Path::new(unquoted);
    let mut resolved = if p.is_absolute() {
        p.to_path_buf()
    } else {
        get_app_home_dir().join(p)
    };

    if resolved.extension().is_none() {
        resolved.set_extension(VAULT_EXTENSION);
    }

    resolved
}

fn consume_digits(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut num = String::new();
    while let Some(&d) = chars.peek() {
        if d.is_ascii_digit() {
            num.push(d);
            chars.next();
        } else {
            break;
        }
    }
    num
}

/// 自然排序比较器：实现直观的文件名数字混合排序 (例如 `accounts2` 小于 `accounts10`)
pub fn natural_sort_cmp(a: &str, b: &str) -> Ordering {
    let mut chars_a = a.chars().peekable();
    let mut chars_b = b.chars().peekable();

    loop {
        match (chars_a.peek(), chars_b.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ca), Some(&cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let num_a_str = consume_digits(&mut chars_a);
                    let num_b_str = consume_digits(&mut chars_b);

                    let val_a = num_a_str.parse::<u64>().unwrap_or(0);
                    let val_b = num_b_str.parse::<u64>().unwrap_or(0);
                    if val_a != val_b {
                        return val_a.cmp(&val_b);
                    }
                    if num_a_str.len() != num_b_str.len() {
                        return num_a_str.len().cmp(&num_b_str.len());
                    }
                } else {
                    let cmp = ca.to_ascii_lowercase().cmp(&cb.to_ascii_lowercase());
                    if cmp != Ordering::Equal {
                        return cmp;
                    }
                    chars_a.next();
                    chars_b.next();
                }
            }
        }
    }
}

/// 对保险箱文件元数据列表执行多维度确定性排序：
/// 1. 物理存在性 (优先排布已存在文件)
/// 2. 最近修改时间倒序 (最新产生或操作的排在最前)
/// 3. 自然文件名升序 (若时间相同，按自然序号递增排序)
/// 4. 绝对路径字符串兜底排序 (保证跨平台排序稳定性)
pub fn sort_vault_metadata_list(files: &mut [crate::dialog::VaultFileMetadata]) {
    files.sort_by(|a, b| {
        // 1. 存在性比较：存在的排在前面
        b.exists
            .cmp(&a.exists)
            // 2. 修改时间倒序比较
            .then_with(|| match (&b.modified_at, &a.modified_at) {
                (Some(mb), Some(ma)) => mb.cmp(ma),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            })
            // 3. 文件名自然序号比对
            .then_with(|| natural_sort_cmp(&a.file_name, &b.file_name))
            // 4. 绝对路径最终兜底
            .then_with(|| a.absolute_path.cmp(&b.absolute_path))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_FILE_SIZE_BYTES: u64 = 100;

    #[test]
    fn test_get_app_home_dir_contains_app_dir() {
        let home = get_app_home_dir();
        assert!(home.to_string_lossy().contains(APP_DATA_DIR_NAME));
    }

    #[test]
    fn test_normalize_vault_path_empty_returns_default() {
        let p = normalize_vault_path("");
        assert!(p.ends_with(DEFAULT_VAULT_FILENAME));
    }

    #[test]
    fn test_normalize_vault_path_relative() {
        let p = normalize_vault_path("my_vault");
        assert!(p.to_string_lossy().contains(APP_DATA_DIR_NAME));
        assert_eq!(p.file_name().unwrap(), "my_vault.vault");
    }

    #[test]
    fn test_normalize_vault_path_strips_quotes() {
        let p = normalize_vault_path("\"custom_vault.vault\"");
        assert_eq!(p.file_name().unwrap(), "custom_vault.vault");
    }

    #[test]
    fn test_natural_sort_cmp_numbers() {
        assert_eq!(
            natural_sort_cmp("accounts2.vault", "accounts10.vault"),
            Ordering::Less
        );
        assert_eq!(
            natural_sort_cmp("accounts10.vault", "accounts2.vault"),
            Ordering::Greater
        );
        assert_eq!(
            natural_sort_cmp("accounts.vault", "accounts.vault"),
            Ordering::Equal
        );
        assert_eq!(
            natural_sort_cmp("accounts1.vault", "accounts2.vault"),
            Ordering::Less
        );
    }

    #[test]
    fn test_sort_vault_metadata_list_ordering() {
        use crate::dialog::VaultFileMetadata;
        let mut list = vec![
            VaultFileMetadata {
                raw_path: "vault_gamma.vault".into(),
                absolute_path: "vault_gamma.vault".into(),
                file_name: "accounts10.vault".into(),
                parent_dir: "".into(),
                exists: true,
                is_file: true,
                size_bytes: SAMPLE_FILE_SIZE_BYTES,
                formatted_size: "100 B".into(),
                modified_at: Some("2026-11-01 10:00".into()),
                is_valid_vault: true,
                is_dir_writable: true,
            },
            VaultFileMetadata {
                raw_path: "vault_alpha.vault".into(),
                absolute_path: "vault_alpha.vault".into(),
                file_name: "accounts2.vault".into(),
                parent_dir: "".into(),
                exists: true,
                is_file: true,
                size_bytes: SAMPLE_FILE_SIZE_BYTES,
                formatted_size: "100 B".into(),
                modified_at: Some("2026-11-03 10:00".into()),
                is_valid_vault: true,
                is_dir_writable: true,
            },
            VaultFileMetadata {
                raw_path: "vault_beta.vault".into(),
                absolute_path: "vault_beta.vault".into(),
                file_name: "accounts1.vault".into(),
                parent_dir: "".into(),
                exists: false,
                is_file: false,
                size_bytes: 0,
                formatted_size: "0 B".into(),
                modified_at: None,
                is_valid_vault: false,
                is_dir_writable: true,
            },
        ];

        sort_vault_metadata_list(&mut list);
        // vault_alpha (latest modified, exists: true) should be first
        assert_eq!(list[0].file_name, "accounts2.vault");
        // vault_gamma (older modified, exists: true) should be second
        assert_eq!(list[1].file_name, "accounts10.vault");
        // vault_beta (exists: false) should be last
        assert_eq!(list[2].file_name, "accounts1.vault");
    }

    #[test]
    fn test_ensure_migrated_dir_moves_legacy_vault_losslessly() {
        let sandbox = std::env::temp_dir().join(format!("am_migrate_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sandbox);
        let legacy = sandbox.join(LEGACY_APP_DATA_DIR_NAME);
        let _ = std::fs::create_dir_all(legacy.join("browsers").join("p1"));
        let _ = std::fs::write(legacy.join("accounts.vault"), b"LEGACY_VAULT_BYTES");
        let _ = std::fs::write(legacy.join("browsers").join("p1").join("state.json"), b"{}");

        let target = ensure_migrated_dir(&sandbox);
        assert_eq!(target, sandbox.join(APP_DATA_DIR_NAME));
        assert_eq!(
            std::fs::read(target.join("accounts.vault")).unwrap(),
            b"LEGACY_VAULT_BYTES"
        );
        assert!(target
            .join("browsers")
            .join("p1")
            .join("state.json")
            .is_file());
        // Legacy directory must be moved/retired so old apps cannot keep sharing it
        assert!(!legacy.exists());

        let _ = std::fs::remove_dir_all(&sandbox);
    }
}
