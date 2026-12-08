//! Module: Local HTTP Gateway Auth, Origin Guard & Runtime Token Registry
//! File Path: src-tauri/src/server/auth.rs

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};
use std::sync::OnceLock;

pub const MAX_HTTP_HEADER_BYTES: usize = 64 * 1024;
pub const MAX_HTTP_BODY_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_CONCURRENT_HTTP_CONNS: usize = 64;

pub static ACTIVE_HTTP_CONNS: AtomicUsize = AtomicUsize::new(0);
pub static ACTIVE_GATEWAY_PORT: AtomicU16 = AtomicU16::new(28888);
static GATEWAY_SESSION_TOKEN: OnceLock<String> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeGatewayInfo {
    pub port: u16,
    pub token: String,
    pub pid: u32,
}

fn generate_gateway_token_hex() -> String {
    let mut raw = [0u8; 32];
    if crate::crypto::fill_random_bytes(&mut raw).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (i, b) in raw.iter_mut().enumerate() {
            *b = ((nanos >> ((i % 16) * 8)) as u8) ^ (std::process::id() as u8) ^ (i as u8);
        }
    }
    let mut hex = String::with_capacity(64);
    for b in raw {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn get_or_init_gateway_token() -> &'static str {
    GATEWAY_SESSION_TOKEN
        .get_or_init(generate_gateway_token_hex)
        .as_str()
}

pub fn get_runtime_gateway_info() -> RuntimeGatewayInfo {
    RuntimeGatewayInfo {
        port: ACTIVE_GATEWAY_PORT.load(Ordering::Acquire),
        token: get_or_init_gateway_token().to_string(),
        pid: std::process::id(),
    }
}

pub fn read_runtime_gateway_info() -> Option<RuntimeGatewayInfo> {
    let path = crate::paths::get_runtime_gateway_path();
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<RuntimeGatewayInfo>(&raw).ok()
}

pub fn cleanup_runtime_gateway_file() {
    let path = crate::paths::get_runtime_gateway_path();
    if let Some(info) = read_runtime_gateway_info() {
        if info.pid == std::process::id() {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn constant_time_str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let max_len = ab.len().max(bb.len());
    let mut diff: u8 = (ab.len() != bb.len()) as u8;
    for i in 0..max_len {
        let x = ab.get(i).copied().unwrap_or(0);
        let y = bb.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0
}

pub fn is_bearer_token_valid(auth_header: Option<&str>, expected_token: &str) -> bool {
    let Some(hdr) = auth_header else {
        return false;
    };
    let trimmed = hdr.trim();
    if trimmed.len() <= 7 || !trimmed[..7].eq_ignore_ascii_case("bearer ") {
        return false;
    }
    let supplied = trimmed[7..].trim();
    !supplied.is_empty() && constant_time_str_eq(supplied, expected_token)
}

thread_local! {
    #[allow(clippy::missing_const_for_thread_local)]
    static CURRENT_TRUSTED_ORIGIN: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub(super) struct ScopedOriginGuard;

impl ScopedOriginGuard {
    pub(super) fn set(origin: Option<String>) -> Self {
        CURRENT_TRUSTED_ORIGIN.with(|slot| *slot.borrow_mut() = origin);
        Self
    }
}

impl Drop for ScopedOriginGuard {
    fn drop(&mut self) {
        CURRENT_TRUSTED_ORIGIN.with(|slot| *slot.borrow_mut() = None);
    }
}

pub(super) struct ActiveConnGuard;

impl Drop for ActiveConnGuard {
    fn drop(&mut self) {
        ACTIVE_HTTP_CONNS.fetch_sub(1, Ordering::AcqRel);
    }
}

/// 严格校验 Origin 是否来自受信任的本地桌面容器或本机回环页，阻断任意外部网站跨域拖库
pub fn is_trusted_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    if trimmed.eq_ignore_ascii_case("tauri://localhost")
        || trimmed.eq_ignore_ascii_case("https://tauri.localhost")
        || trimmed.eq_ignore_ascii_case("http://tauri.localhost")
    {
        return true;
    }

    let rest = if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else {
        return false;
    };

    if rest.contains('/') || rest.contains('@') || rest.contains('?') || rest.contains('#') {
        return false;
    }

    if let Some(after_bracket) = rest.strip_prefix("[::1]") {
        return after_bracket.is_empty()
            || after_bracket
                .strip_prefix(':')
                .is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    }

    let host = if let Some((h, port)) = rest.split_once(':') {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        h
    } else {
        rest
    };

    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}

pub(super) fn cors_headers_for_current_request() -> String {
    CURRENT_TRUSTED_ORIGIN.with(|slot| {
        if let Some(ref origin) = *slot.borrow() {
            format!(
                "Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS, PUT, DELETE\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\n"
            )
        } else {
            String::new()
        }
    })
}
