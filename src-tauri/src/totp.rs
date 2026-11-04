//! Module: RFC 6238 TOTP Two-Factor Authenticator Engine
//! File Path: src-tauri/src/totp.rs
//! Architecture Role: Cryptographic Authentication & 2FA Token Calculator
//! Dependencies & Triggers:
//!   - Uses `hmac` (HMAC-SHA1) and `data-encoding` Base32.
//!   - Invoked every second by UI and background auto-fill for active accounts.
//! Responsibilities:
//!   - Sanitize Base32 secrets (normalize case, remove spaces/dashes, pad '=').
//!   - Calculate 6-digit TOTP code and remaining seconds in current 30s step.
//! Exit Semantics & Design Rationale:
//!   - Safe error handling: Returns `TotpError` rather than panicking on invalid secrets.
//!   - Human-Recoverable Operations Protocol:
//!     - Secret Format Errors: `sanitize_base32` handles common user copy-paste spacing artifacts.
//!   - Agent Quick Reference:
//!     - Primary entrypoint: `get_current_totp(secret: &str) -> Result<TotpResult, TotpError>`

use std::time::{SystemTime, UNIX_EPOCH};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use thiserror::Error;
use crate::models::TotpResult;

type HmacSha1 = Hmac<Sha1>;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum TotpError {
    #[error("2FA 密钥为空")]
    EmptySecret,

    #[error("Base32 格式解析失败: {0}")]
    InvalidBase32(String),

    #[error("HMAC 运算错误")]
    HmacError,
}

/// 清洗并标准化 Base32 密钥字符串（转大写、去空格、去短横杠、补齐等号 padding）
pub fn sanitize_base32(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            cleaned.push(ch.to_ascii_uppercase());
        }
    }
    // Base32 块大小为 8，补齐 '='
    let remainder = cleaned.len() % 8;
    if remainder != 0 {
        let pad_len = 8 - remainder;
        for _ in 0..pad_len {
            cleaned.push('=');
        }
    }
    cleaned
}

/// Base32 解码
pub fn decode_base32(raw_secret: &str) -> Result<Vec<u8>, TotpError> {
    let cleaned = sanitize_base32(raw_secret);
    if cleaned.is_empty() {
        return Err(TotpError::EmptySecret);
    }

    data_encoding::BASE32
        .decode(cleaned.as_bytes())
        .map_err(|e| TotpError::InvalidBase32(e.to_string()))
}

/// 计算特定时间戳与步长下的 RFC 6238 TOTP 动态码
pub fn compute_totp(
    secret: &str,
    timestamp_secs: u64,
    period_secs: u64,
    digits: u32,
) -> Result<TotpResult, TotpError> {
    if period_secs == 0 {
        return Err(TotpError::HmacError);
    }

    let key_bytes = decode_base32(secret)?;
    let time_step = timestamp_secs / period_secs;
    let time_step_bytes = time_step.to_be_bytes();

    let mut mac = HmacSha1::new_from_slice(&key_bytes)
        .map_err(|_| TotpError::HmacError)?;
    mac.update(&time_step_bytes);
    let hash = mac.finalize().into_bytes();

    // RFC 4226 动态截断 Dynamic Truncation
    let offset = (hash[19] & 0x0f) as usize;
    let binary_code = ((hash[offset] & 0x7f) as u32) << 24
        | ((hash[offset + 1] & 0xff) as u32) << 16
        | ((hash[offset + 2] & 0xff) as u32) << 8
        | ((hash[offset + 3] & 0xff) as u32);

    let modulo = 10u32.pow(digits);
    let token_val = binary_code % modulo;
    let code = format!("{:0width$}", token_val, width = digits as usize);

    let remaining_seconds = period_secs - (timestamp_secs % period_secs);

    Ok(TotpResult {
        code,
        remaining_seconds,
        period: period_secs,
    })
}

/// 获取当前时间的 6 位标准 Google Authenticator 验证码 (30秒步长)
pub fn get_current_totp(secret: &str) -> Result<TotpResult, TotpError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    compute_totp(secret, now, 30, 6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base32_sanitize_and_decode() {
        // "JBSWY3DPEHPK3PXP" 是标准的 "Hello!\xde\xad\xbe\xef" 常用测试密钥
        let raw = " jbsw y3dp-ehpk 3pxp ";
        let decoded = decode_base32(raw).expect("解码应该成功");
        assert!(!decoded.is_empty());
    }

    #[test]
    fn test_rfc6238_vector() {
        // RFC 6238 附录测试:
        // Secret 为 "12345678901234567890" (ASCII) -> 20 字节
        // Base32 编码为: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ"
        let secret_base32 = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

        // 时间戳 59s: (59 / 30 = 1), RFC 6238 预期代码 "287082"
        let res_59 = compute_totp(secret_base32, 59, 30, 8).unwrap();
        assert_eq!(res_59.code, "94287082");

        // 时间戳 1111111109s: RFC 6238 预期代码 "07081804"
        let res_1111 = compute_totp(secret_base32, 1111111109, 30, 8).unwrap();
        assert_eq!(res_1111.code, "07081804");
    }

    #[test]
    fn test_6digit_standard_google_auth() {
        let secret = "JBSWY3DPEHPK3PXP";
        let res = compute_totp(secret, 1000000000, 30, 6).unwrap();
        assert_eq!(res.code.len(), 6);
        assert!(res.code.chars().all(|c| c.is_ascii_digit()));
        assert!(res.remaining_seconds <= 30);
    }
}

