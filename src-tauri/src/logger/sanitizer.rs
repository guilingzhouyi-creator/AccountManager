//! Module: Sensitive Credential & Token Redaction Engine
//! File Path: src-tauri/src/logger/sanitizer.rs
//! Architecture Role: Log Hygiene & PII/Secret Sanitization
//!
//! Responsibilities:
//!   - Redact JSON secrets, URL query parameters, Bearer/Basic tokens, and Cookie headers.
//!   - Guarantee UTF-8 char-boundary safety on arbitrary multilingual log strings.
//!
//! Exit Semantics & Design Rationale:
//!   - Pure string transformer; never panics or drops non-sensitive diagnostic codes.

fn find_ascii_ci(haystack: &str, needle_lower_ascii: &[u8], start: usize) -> Option<usize> {
    let bytes = haystack.as_bytes();
    if needle_lower_ascii.is_empty() || bytes.len().saturating_sub(start) < needle_lower_ascii.len()
    {
        return None;
    }
    let last = bytes.len() - needle_lower_ascii.len();
    for i in start..=last {
        if !haystack.is_char_boundary(i) {
            continue;
        }
        let mut matched = true;
        for (j, &nb) in needle_lower_ascii.iter().enumerate() {
            if bytes[i + j].to_ascii_lowercase() != nb {
                matched = false;
                break;
            }
        }
        if matched {
            return Some(i);
        }
    }
    None
}

fn find_char_after(s: &str, start: usize, pred: impl Fn(char) -> bool) -> usize {
    for (rel, ch) in s[start..].char_indices() {
        if pred(ch) {
            return start + rel;
        }
    }
    s.len()
}

/// 敏感信息脱敏过滤器（严格 UTF-8 字节边界安全，防止中文/Emoji 触发切片 Panic，保留非敏感状态码）
pub fn sanitize_sensitive_data(message: &str) -> String {
    let mut result = message.to_string();

    // 1. JSON 键值脱敏 (ASCII 大小写不敏感)
    let sensitive_json_keys = [
        "\"password\"",
        "\"two_factor_secret\"",
        "\"initial_two_factor_secret\"",
        "\"client_secret\"",
        "\"access_token\"",
        "\"refresh_token\"",
        "\"token\"",
        "\"secret\"",
        "\"private_key\"",
        "\"master_key\"",
        "\"salt\"",
        "\"salt_hex\"",
        "\"encrypted_data\"",
        "\"recovery_code\"",
        "\"recovery_email\"",
        "\"totp\"",
        "\"api_key\"",
        "\"apikey\"",
    ];

    for key in &sensitive_json_keys {
        let mut search_idx = 0;
        while let Some(pos) = find_ascii_ci(&result, key.as_bytes(), search_idx) {
            let actual_pos = pos + key.len();
            if let Some(colon_rel) = result[actual_pos..].find(':') {
                let after_colon = actual_pos + colon_rel + 1;
                let trimmed_after_colon = result[after_colon..]
                    .char_indices()
                    .find(|(_, c)| !c.is_whitespace());

                if let Some((offset, quote_char)) = trimmed_after_colon {
                    if quote_char == '"' {
                        let val_start = after_colon + offset + 1;
                        if let Some(val_len) = result[val_start..].find('"') {
                            let val_end = val_start + val_len;
                            if val_end > val_start {
                                result.replace_range(val_start..val_end, "******");
                                search_idx = val_start + 6;
                                continue;
                            }
                        }
                    }
                }
            }
            search_idx = actual_pos;
        }
    }

    // 2. URL Query / 键值对敏感参数脱敏 (强制键边界匹配，避免误伤 exit_code / profile_code / status_code)
    let sensitive_query_params = [
        "password=",
        "pwd=",
        "code=",
        "client_secret=",
        "refresh_token=",
        "access_token=",
        "id_token=",
        "token=",
        "two_factor_secret=",
        "initial_secret=",
        "secret=",
        "recovery_code=",
        "totp=",
        "twofa=",
        "key=",
        "api_key=",
        "apikey=",
        "auth=",
    ];

    for param in &sensitive_query_params {
        let mut search_idx = 0;
        while let Some(pos) = find_ascii_ci(&result, param.as_bytes(), search_idx) {
            let boundary_ok = if pos == 0 {
                true
            } else {
                let prev = result.as_bytes()[pos - 1];
                matches!(
                    prev,
                    b'?' | b'&' | b';' | b' ' | b'\t' | b'\n' | b'\r' | b',' | b'(' | b'['
                )
            };
            let val_start = pos + param.len();
            if !boundary_ok {
                search_idx = val_start;
                continue;
            }
            let end_pos = find_char_after(&result, val_start, |c| {
                matches!(c, '&' | ' ' | '"' | '\'' | '\n' | '\r' | ',' | ')' | ']')
            });

            if end_pos > val_start {
                result.replace_range(val_start..end_pos, "[REDACTED]");
                search_idx = val_start + 10;
                continue;
            }
            search_idx = val_start;
        }
    }

    // 3. Authorization Bearer / Basic Token 脱敏
    let auth_headers = [b"bearer ".as_slice(), b"basic ".as_slice()];
    for auth in &auth_headers {
        let mut search_idx = 0;
        while let Some(pos) = find_ascii_ci(&result, auth, search_idx) {
            let val_start = pos + auth.len();
            let end_pos = find_char_after(&result, val_start, |c| {
                matches!(c, ' ' | '"' | '\'' | '\n' | '\r' | ',')
            });

            if end_pos > val_start {
                result.replace_range(val_start..end_pos, "[REDACTED_CREDENTIAL]");
                search_idx = val_start + 21;
                continue;
            }
            search_idx = val_start;
        }
    }

    // 4. Cookie Header 脱敏
    let mut search_idx = 0;
    while let Some(pos) = find_ascii_ci(&result, b"cookie:", search_idx) {
        let val_start = pos + 7;
        let end_pos = find_char_after(&result, val_start, |c| matches!(c, '\n' | '\r'));

        if end_pos > val_start {
            result.replace_range(val_start..end_pos, " [REDACTED_COOKIE]");
            search_idx = val_start + 18;
            continue;
        }
        search_idx = val_start;
    }

    result
}
