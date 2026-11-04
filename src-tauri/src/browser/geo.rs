//! Module: Browser Geolocation & Proxy Profile Resolver
//! File Path: src-tauri/src/browser/geo.rs
//! Architecture Role: GeoIP Inference & Locale Alignment
//! Dependencies & Triggers:
//!   - Invoked during browser launch and fingerprint synthesis.
//!   - Queries HTTP proxy endpoint for GeoIP resolution or matches node names.
//! Responsibilities:
//!   - Map proxy node metadata or live egress IP to timezone, locale, and language lists.
//!   - Provide fallback defaults for unmapped nodes.
//! Exit Semantics & Design Rationale:
//!   - Fails safely to default Asian/Pacific locale (Taipei) upon network timeout.
//!   - Agent Quick Reference:
//!     - Primary functions: `infer_geo_from_node()`, `probe_proxy_geo()`, `resolve_geo_profile()`

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
use serde::{Deserialize, Serialize};
use crate::models::AccountEntity;
use crate::log_info;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoProfile {
    pub timezone: String,
    pub lang_code: String,
    pub locale: String,
    pub languages: Vec<String>,
    pub accept_languages: String,
}

const GEO_RULES: &[(&[&str], &str, &str, &str, &[&str], &str)] = &[
    (
        &["tw", "taiwan", "taipei", "台湾", "台北", "新北", "🇹🇼", "台"],
        "Asia/Taipei",
        "zh-TW",
        "zh-TW",
        &["zh-TW", "zh", "en-US", "en"],
        "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7",
    ),
    (
        &["hk", "hong kong", "hongkong", "香港", "🇭🇰", "港"],
        "Asia/Hong_Kong",
        "zh-HK",
        "zh-HK",
        &["zh-HK", "zh", "en-US", "en"],
        "zh-HK,zh;q=0.9,en-US;q=0.8,en;q=0.7",
    ),
    (
        &["jp", "japan", "tokyo", "osaka", "日本", "东京", "大阪", "🇯🇵", "日"],
        "Asia/Tokyo",
        "ja",
        "ja-JP",
        &["ja-JP", "ja", "en-US", "en"],
        "ja-JP,ja;q=0.9,en-US;q=0.8,en;q=0.7",
    ),
    (
        &["sg", "singapore", "新加坡", "狮城", "🇸🇬", "新"],
        "Asia/Singapore",
        "en-SG",
        "en-SG",
        &["en-SG", "en", "zh-CN", "zh"],
        "en-SG,en;q=0.9,zh-CN;q=0.8,zh;q=0.7",
    ),
    (
        &["uk", "london", "britain", "英国", "🇬🇧", "英"],
        "Europe/London",
        "en-GB",
        "en-GB",
        &["en-GB", "en"],
        "en-GB,en;q=0.9",
    ),
    (
        &["us", "united states", "america", "美国", "洛杉矶", "圣何塞", "西雅图", "硅谷", "🇺🇸", "美"],
        "America/Los_Angeles",
        "en-US",
        "en-US",
        &["en-US", "en"],
        "en-US,en;q=0.9",
    ),
];

pub fn infer_geo_from_node(proxy_node: &str) -> Option<GeoProfile> {
    let lower = proxy_node.to_lowercase();
    if lower.is_empty() {
        return None;
    }

    for &(keywords, tz, lang, loc, langs, accept) in GEO_RULES {
        if keywords.iter().any(|k| lower.contains(k) || proxy_node.contains(k)) {
            return Some(GeoProfile {
                timezone: tz.to_string(),
                lang_code: lang.to_string(),
                locale: loc.to_string(),
                languages: langs.iter().map(|s| s.to_string()).collect(),
                accept_languages: accept.to_string(),
            });
        }
    }
    None
}

pub fn probe_proxy_geo(proxy_url: &str) -> Option<GeoProfile> {
    let cleaned = proxy_url.trim_start_matches("http://").trim_start_matches("https://");
    let parts: Vec<&str> = cleaned.split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let host = parts[0];
    let port: u16 = parts[1].parse().ok()?;

    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let req = "GET http://ip-api.com/json HTTP/1.1\r\nHost: ip-api.com\r\nUser-Agent: curl/8.0\r\nConnection: close\r\n\r\n";
    if stream.write_all(req.as_bytes()).is_err() {
        return None;
    }

    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let resp = String::from_utf8_lossy(&buf);
    let body = resp.split("\r\n\r\n").nth(1)?;

    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let country_code = v.get("countryCode").and_then(|c| c.as_str()).unwrap_or("");
    let timezone = v.get("timezone").and_then(|tz| tz.as_str()).unwrap_or("");
    let query_ip = v.get("query").and_then(|q| q.as_str()).unwrap_or("");

    log_info!(
        "[BROWSER] 🌐 成功通过出口代理探测到真实 GeoIP: country={country_code}, timezone={timezone}, query={query_ip}"
    );

    match country_code {
        "TW" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Taipei".into() } else { timezone.into() },
            lang_code: "zh-TW".into(),
            locale: "zh-TW".into(),
            languages: vec!["zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
            accept_languages: "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        }),
        "HK" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Hong_Kong".into() } else { timezone.into() },
            lang_code: "zh-HK".into(),
            locale: "zh-HK".into(),
            languages: vec!["zh-HK".into(), "zh".into(), "en-US".into(), "en".into()],
            accept_languages: "zh-HK,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        }),
        "JP" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Tokyo".into() } else { timezone.into() },
            lang_code: "ja".into(),
            locale: "ja-JP".into(),
            languages: vec!["ja-JP".into(), "ja".into(), "en-US".into(), "en".into()],
            accept_languages: "ja-JP,ja;q=0.9,en-US;q=0.8,en;q=0.7".into(),
        }),
        "SG" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Asia/Singapore".into() } else { timezone.into() },
            lang_code: "en-SG".into(),
            locale: "en-SG".into(),
            languages: vec!["en-SG".into(), "en".into(), "zh-CN".into(), "zh".into()],
            accept_languages: "en-SG,en;q=0.9,zh-CN;q=0.8,zh;q=0.7".into(),
        }),
        "GB" | "UK" => Some(GeoProfile {
            timezone: if timezone.is_empty() { "Europe/London".into() } else { timezone.into() },
            lang_code: "en-GB".into(),
            locale: "en-GB".into(),
            languages: vec!["en-GB".into(), "en".into()],
            accept_languages: "en-GB,en;q=0.9".into(),
        }),
        _ => Some(GeoProfile {
            timezone: if timezone.is_empty() { "America/Los_Angeles".into() } else { timezone.into() },
            lang_code: "en-US".into(),
            locale: "en-US".into(),
            languages: vec!["en-US".into(), "en".into()],
            accept_languages: "en-US,en;q=0.9".into(),
        }),
    }
}

pub fn resolve_geo_profile(account: &AccountEntity) -> GeoProfile {
    if let Some(profile) = infer_geo_from_node(&account.proxy_node) {
        return profile;
    }
    if !account.proxy_url.is_empty() {
        if let Some(profile) = probe_proxy_geo(&account.proxy_url) {
            return profile;
        }
    }
    GeoProfile {
        timezone: "Asia/Taipei".into(),
        lang_code: "zh-TW".into(),
        locale: "zh-TW".into(),
        languages: vec!["zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
        accept_languages: "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_infer_geo_from_node() {
        assert_eq!(infer_geo_from_node("HK-01").unwrap().timezone, "Asia/Hong_Kong");
        assert_eq!(infer_geo_from_node("日本东京-02").unwrap().timezone, "Asia/Tokyo");
        assert_eq!(infer_geo_from_node("新加坡专线").unwrap().timezone, "Asia/Singapore");
        assert_eq!(infer_geo_from_node("台湾-01").unwrap().timezone, "Asia/Taipei");
        assert_eq!(infer_geo_from_node("英国伦敦").unwrap().timezone, "Europe/London");
        assert_eq!(infer_geo_from_node("US-SiliconValley").unwrap().timezone, "America/Los_Angeles");
        assert_eq!(infer_geo_from_node(""), None);
    }
}
