use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_LOG_SIZE: u64 = 10 * 1024 * 1024; // 10MB
pub const MAX_BACKUP_FILES: usize = 5;

static LOGGER_INSTANCE: OnceLock<Mutex<FileLogger>> = OnceLock::new();

pub struct FileLogger {
    file_path: PathBuf,
    current_file: Option<File>,
    current_size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO ",
            LogLevel::Warn => "WARN ",
            LogLevel::Error => "ERROR",
        }
    }
}

impl FileLogger {
    pub fn new(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();

        Self {
            file_path: path,
            current_file: file,
            current_size: size,
        }
    }

    fn rotate_if_needed(&mut self) {
        if self.current_size < MAX_LOG_SIZE {
            return;
        }

        // Close current file
        self.current_file = None;

        // Rotate existing backups: app.4.log -> app.5.log, ..., app.log -> app.1.log
        for i in (1..MAX_BACKUP_FILES).rev() {
            let from = self.file_path.with_extension(format!("{}.log", i));
            let to = self.file_path.with_extension(format!("{}.log", i + 1));
            if from.exists() {
                let _ = fs::rename(&from, &to);
            }
        }

        let first_backup = self.file_path.with_extension("1.log");
        let _ = fs::rename(&self.file_path, &first_backup);

        // Reopen fresh app.log
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file_path)
            .ok();
        self.current_file = file;
        self.current_size = 0;
    }

    pub fn write_entry(&mut self, level: LogLevel, file: &str, line: u32, message: &str) {
        self.rotate_if_needed();

        let timestamp = format_timestamp(SystemTime::now());
        let pid = std::process::id();
        let formatted = format!(
            "[{}] [{}] [PID:{}] [{}:{}] {}\n",
            timestamp,
            level.as_str(),
            pid,
            file,
            line,
            message
        );

        // Also write to stdout/stderr
        if level == LogLevel::Error {
            eprint!("{}", formatted);
        } else {
            print!("{}", formatted);
        }

        if let Some(ref mut f) = self.current_file {
            let bytes = formatted.as_bytes();
            if let Ok(_) = f.write_all(bytes) {
                let _ = f.flush(); // Guarantee disk flush immediately
                self.current_size += bytes.len() as u64;
            }
        }
    }
}

pub fn default_log_path() -> PathBuf {
    if let Some(home) = dirs_home() {
        home.join(".google_account_manager").join("logs").join("app.log")
    } else {
        PathBuf::from("logs").join("app.log")
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub fn init_logger(custom_path: Option<PathBuf>) {
    let path = custom_path.unwrap_or_else(default_log_path);
    let logger = FileLogger::new(path);
    let _ = LOGGER_INSTANCE.set(Mutex::new(logger));
}

pub fn log_entry(level: LogLevel, file: &str, line: u32, message: &str) {
    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.lock() {
            logger.write_entry(level, file, line, message);
            return;
        }
    }

    // Fallback if logger uninitialized: initialize with default path
    init_logger(None);
    if let Some(lock) = LOGGER_INSTANCE.get() {
        if let Ok(mut logger) = lock.lock() {
            logger.write_entry(level, file, line, message);
            return;
        }
    }

    // Ultimate fallback: print to stdout/stderr
    let timestamp = format_timestamp(SystemTime::now());
    let formatted = format!(
        "[{}] [{}] [{}:{}] {}\n",
        timestamp,
        level.as_str(),
        file,
        line,
        message
    );
    print!("{}", formatted);
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Info,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Warn,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Error,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::logger::log_entry(
            $crate::logger::LogLevel::Debug,
            file!(),
            line!(),
            &format!($($arg)*)
        )
    };
}

/// Compute ISO timestamp: YYYY-MM-DD HH:MM:SS.mmm
pub fn format_timestamp(time: SystemTime) -> String {
    let dur = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = dur.as_secs();
    let millis = dur.subsec_millis();

    let sec = (total_secs % 60) as u32;
    let total_mins = total_secs / 60;
    let min = (total_mins % 60) as u32;
    let total_hours = total_mins / 60;
    let hour = (total_hours % 24) as u32;
    let total_days = (total_hours / 24) as i64;

    let (year, month, day) = days_to_ymd(total_days);

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        year, month, day, hour, min, sec, millis
    )
}

fn days_to_ymd(days_since_epoch: i64) -> (i32, u32, u32) {
    // Gregorian calendar algorithm
    let z = days_since_epoch + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_timestamp() {
        let ts = SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(1700000000123);
        let formatted = format_timestamp(ts);
        assert!(formatted.starts_with("2023-11-14"));
        assert!(formatted.ends_with(".123"));
    }

    #[test]
    fn test_file_logger_write_and_flush() {
        let temp_dir = std::env::temp_dir().join(format!("gam_log_test_{}", std::process::id()));
        let log_file = temp_dir.join("test_app.log");
        let _ = fs::remove_dir_all(&temp_dir);

        let mut logger = FileLogger::new(log_file.clone());
        logger.write_entry(LogLevel::Info, "test.rs", 42, "Unit test message 1");
        logger.write_entry(LogLevel::Error, "test.rs", 43, "Unit test error message");

        assert!(log_file.exists());
        let content = fs::read_to_string(&log_file).unwrap();
        assert!(content.contains("[INFO ]"));
        assert!(content.contains("[ERROR]"));
        assert!(content.contains("Unit test message 1"));
        assert!(content.contains("Unit test error message"));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
