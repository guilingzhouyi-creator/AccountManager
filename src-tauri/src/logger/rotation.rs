//! Module: Log Rotation, Gzip Archival & Retention Cleaner
//! File Path: src-tauri/src/logger/rotation.rs
//! Architecture Role: Log Storage Lifecycle & Quota Management
//!
//! Responsibilities:
//!   - Perform bounded rolling gzip rotation for `app.log` and `events.jsonl`.
//!   - Clean expired log archives, stale `.tmp` artifacts, and enforce total storage quotas.
//!   - Read chronological log lines transparently across `.gz` archives and active files.
//!
//! Exit Semantics & Design Rationale:
//!   - Falls back cleanly to plain rename if gzip compression fails so logs are never lost.

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{CRASH_RETENTION_DAYS, MAX_BACKUP_FILES, MAX_RETENTION_DAYS, MAX_TOTAL_LOG_BYTES};

pub(super) fn is_active_primary_log(file_name: &str) -> bool {
    file_name == "app.log" || file_name == "events.jsonl"
}

pub(super) fn is_managed_log_artifact(file_name: &str) -> bool {
    file_name.ends_with(".log")
        || file_name.contains(".log.")
        || file_name.ends_with(".jsonl")
        || file_name.contains(".jsonl.")
}

/// 将单个历史日志文件流式压缩为 `.gz`（原子写入临时文件再重命名，随后移除源文件），返回 `(原始字节, 压缩后字节)`
fn compress_file_to_gz(src: &Path, gz_dst: &Path) -> std::io::Result<(u64, u64)> {
    let raw_size = fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    let tmp_dst = gz_dst.with_extension("gz.tmp");

    {
        let input = File::open(src)?;
        let mut reader = BufReader::new(input);
        let output = File::create(&tmp_dst)?;
        let mut encoder = GzEncoder::new(output, Compression::default());
        std::io::copy(&mut reader, &mut encoder)?;
        let out_file = encoder.finish()?;
        out_file.sync_all()?;
    }

    if gz_dst.exists() {
        let _ = fs::remove_file(gz_dst);
    }
    fs::rename(&tmp_dst, gz_dst)?;
    let gz_size = fs::metadata(gz_dst).map(|m| m.len()).unwrap_or(0);
    let _ = fs::remove_file(src);
    Ok((raw_size, gz_size))
}

pub(super) fn shift_backup_slot(base_path: &Path, from_idx: usize, to_idx: usize, ext: &str) {
    for suffix in [format!("{ext}.gz"), ext.to_string()] {
        let from = base_path.with_extension(format!("{from_idx}.{suffix}"));
        let to = base_path.with_extension(format!("{to_idx}.{suffix}"));
        if from.exists() {
            let _ = fs::rename(&from, &to);
        }
    }
}

pub fn remove_backup_slot(base_path: &Path, idx: usize, ext: &str) {
    for suffix in [format!("{ext}.gz"), ext.to_string()] {
        let target = base_path.with_extension(format!("{idx}.{suffix}"));
        if target.exists() {
            let _ = fs::remove_file(target);
        }
    }
}

pub(super) fn rotate_file_series_with_limit(
    base_path: &Path,
    file_slot: &mut Option<File>,
    size_slot: &mut u64,
    ext: &str,
    max_size: u64,
) {
    if *size_slot < max_size {
        return;
    }

    // 先释放当前文件句柄，避免 Windows 文件锁阻止重命名或压缩
    *file_slot = None;

    // 清理溢出最老备份槽位，并依次顺延 app.4.log.gz -> app.5.log.gz ...
    remove_backup_slot(base_path, MAX_BACKUP_FILES, ext);
    for i in (1..MAX_BACKUP_FILES).rev() {
        shift_backup_slot(base_path, i, i + 1, ext);
    }

    // 优先流式压缩主文件为 app.1.log.gz / events.1.jsonl.gz；若异常则回退直接重命名，确保日志绝不丢失
    let first_gz = base_path.with_extension(format!("1.{ext}.gz"));
    if base_path.exists() {
        if let Err(e) = compress_file_to_gz(base_path, &first_gz) {
            eprintln!(
                "[LOGGER] Gzip compression failed during rotation ({}): {e}; falling back to plain rename",
                base_path.display()
            );
            let first_raw = base_path.with_extension(format!("1.{ext}"));
            if let Err(re) = fs::rename(base_path, &first_raw) {
                eprintln!(
                    "[LOGGER] Log rotation fallback rename failed ({}): {re}",
                    base_path.display()
                );
            }
        }
    }

    if let Some(parent) = base_path.parent() {
        let _ = compress_uncompressed_backups(parent);
        let _ = clean_stale_logs(parent);
    }

    *file_slot = OpenOptions::new()
        .create(true)
        .append(true)
        .open(base_path)
        .ok();
    *size_slot = fs::metadata(base_path).map(|m| m.len()).unwrap_or(0);
}

/// 将遗留的未压缩历史轮转文件（如 `app.1.log`、`events.1.jsonl`）补压为 `.gz`，跳过当前活跃主文件
pub fn compress_uncompressed_backups(dir: &Path) -> Result<(usize, u64), String> {
    if !dir.exists() {
        return Ok((0, 0));
    }

    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to read log directory: {e}"))?;
    let mut compressed_files = 0usize;
    let mut saved_bytes = 0u64;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if is_active_primary_log(file_name)
            || file_name == "crash.log"
            || file_name.ends_with(".gz")
            || file_name.ends_with(".tmp")
        {
            continue;
        }
        let is_rotated_plain = (file_name.ends_with(".log") && file_name.contains('.'))
            || (file_name.ends_with(".jsonl") && file_name.contains('.'));
        if !is_rotated_plain {
            continue;
        }

        let gz_path = PathBuf::from(format!("{}.gz", path.display()));
        if gz_path.exists() {
            continue;
        }
        if let Ok((raw_bytes, gz_bytes)) = compress_file_to_gz(&path, &gz_path) {
            compressed_files += 1;
            saved_bytes += raw_bytes.saturating_sub(gz_bytes);
        }
    }

    Ok((compressed_files, saved_bytes))
}

/// 自动清理超期日志（14 天）、遗留临时文件与超出配额（50MB）的旧归档
pub fn clean_stale_logs(dir: &Path) -> Result<usize, String> {
    if !dir.exists() {
        return Ok(0);
    }

    let mut deleted_count = 0;
    let now = SystemTime::now();
    let retention_duration = Duration::from_secs(MAX_RETENTION_DAYS * 86400);
    let crash_retention_duration = Duration::from_secs(CRASH_RETENTION_DAYS * 86400);
    let stale_tmp_duration = Duration::from_secs(300);

    let entries = fs::read_dir(dir).map_err(|e| format!("Failed to read log directory: {e}"))?;
    let mut log_files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size = meta.len();
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);

        if file_name.ends_with(".tmp") {
            if let Ok(age) = now.duration_since(modified) {
                if age > stale_tmp_duration && fs::remove_file(&path).is_ok() {
                    deleted_count += 1;
                }
            }
            continue;
        }

        if is_managed_log_artifact(file_name) {
            let is_active_main = is_active_primary_log(file_name);
            let max_age = if file_name == "crash.log" {
                crash_retention_duration
            } else {
                retention_duration
            };

            if let Ok(age) = now.duration_since(modified) {
                if age > max_age && !is_active_main && fs::remove_file(&path).is_ok() {
                    deleted_count += 1;
                    continue;
                }
            }
            log_files.push((path, size, modified));
        }
    }

    // 检查总大小是否超过 MAX_TOTAL_LOG_BYTES，按最旧归档优先淘汰（始终保护活跃主日志）
    let total_size: u64 = log_files.iter().map(|(_, size, _)| *size).sum();
    if total_size > MAX_TOTAL_LOG_BYTES {
        log_files.sort_by_key(|(_, _, m)| *m);
        let mut current_size = total_size;
        for (path, size, _) in log_files {
            if current_size <= MAX_TOTAL_LOG_BYTES {
                break;
            }
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !is_active_primary_log(file_name) && fs::remove_file(&path).is_ok() {
                current_size = current_size.saturating_sub(size);
                deleted_count += 1;
            }
        }
    }

    Ok(deleted_count)
}

fn read_lines_from_archive_or_plain(path: &Path, is_gzip: bool, out: &mut Vec<String>) {
    let Ok(file) = File::open(path) else {
        return;
    };
    if is_gzip {
        let decoder = GzDecoder::new(file);
        let reader = BufReader::new(decoder);
        for line in reader.lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                out.push(line);
            }
        }
    } else {
        let reader = BufReader::new(file);
        for line in reader.lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                out.push(line);
            }
        }
    }
}

pub fn collect_log_dir_metrics(dir: &Path) -> (u64, usize, usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0, 0);
    };
    let mut total_bytes = 0u64;
    let mut archive_count = 0usize;
    let mut compressed_count = 0usize;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !is_managed_log_artifact(name) {
            continue;
        }
        total_bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
        if !is_active_primary_log(name) && name != "crash.log" {
            archive_count += 1;
            if name.ends_with(".gz") {
                compressed_count += 1;
            }
        }
    }

    (total_bytes, archive_count, compressed_count)
}

/// 按时间升序读取主日志及其轮转历史（透明解压 `.gz` 归档与未压缩备份）
pub fn read_raw_lines_chronological(base_path: &Path, ext: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for i in (1..=MAX_BACKUP_FILES).rev() {
        let gz_backup = base_path.with_extension(format!("{i}.{ext}.gz"));
        if gz_backup.exists() {
            read_lines_from_archive_or_plain(&gz_backup, true, &mut lines);
            continue;
        }
        let plain_backup = base_path.with_extension(format!("{i}.{ext}"));
        if plain_backup.exists() {
            read_lines_from_archive_or_plain(&plain_backup, false, &mut lines);
        }
    }
    if base_path.exists() {
        read_lines_from_archive_or_plain(base_path, false, &mut lines);
    }
    lines
}
