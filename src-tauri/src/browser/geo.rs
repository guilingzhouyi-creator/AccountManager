//! Module: Browser Geolocation & Proxy Profile Resolver
//! File Path: src-tauri/src/browser/geo.rs
//! Architecture Role: GeoIP Inference & Locale Alignment
//! Dependencies & Triggers:
//!   - Invoked during browser launch and fingerprint synthesis.
//!   - Queries HTTP proxy endpoint for GeoIP resolution or matches node names.
//!
//! Responsibilities:
//!   - Map proxy node metadata or live egress IP to timezone, locale, and language lists.
//!   - Provide fallback defaults for unmapped nodes.
//!
//! Exit Semantics & Design Rationale:
//!   - Fails safely to default Asian/Pacific locale (Taipei) upon network timeout.
//!   - Agent Quick Reference:
//!     - Primary functions: `infer_geo_from_node()`, `probe_proxy_geo()`, `resolve_geo_profile()`

use crate::log_info;
use crate::models::AccountEntity;
use crate::proxy::infer_country_code_from_node;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeoProfile {
    pub timezone: String,
    pub lang_code: String,
    pub locale: String,
    pub languages: Vec<String>,
    pub accept_languages: String,
}

const GEO_CACHE_TTL_SECS: u64 = 300;

static GEO_CACHE: OnceLock<Mutex<HashMap<String, (Instant, GeoProfile)>>> = OnceLock::new();

fn build_geo_profile(
    timezone: &str,
    lang_code: &str,
    locale: &str,
    languages: &[&str],
    accept_languages: &str,
) -> GeoProfile {
    GeoProfile {
        timezone: timezone.to_string(),
        lang_code: lang_code.to_string(),
        locale: locale.to_string(),
        languages: languages.iter().map(|s| (*s).to_string()).collect(),
        accept_languages: accept_languages.to_string(),
    }
}

pub fn geo_profile_for_country(country_code: &str, override_tz: Option<&str>) -> GeoProfile {
    let pick_tz = |default_tz: &str| -> String {
        override_tz
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(default_tz)
            .to_string()
    };
    match country_code.to_ascii_uppercase().as_str() {
        "TW" => build_geo_profile(
            &pick_tz("Asia/Taipei"),
            "zh-TW",
            "zh-TW",
            &["zh-TW", "zh", "en-US", "en"],
            "zh-TW,zh;q=0.9,en-US;q=0.8,en;q=0.7",
        ),
        "HK" => build_geo_profile(
            &pick_tz("Asia/Hong_Kong"),
            "zh-HK",
            "zh-HK",
            &["zh-HK", "zh", "en-US", "en"],
            "zh-HK,zh;q=0.9,en-US;q=0.8,en;q=0.7",
        ),
        "JP" => build_geo_profile(
            &pick_tz("Asia/Tokyo"),
            "ja",
            "ja-JP",
            &["ja-JP", "ja", "en-US", "en"],
            "ja-JP,ja;q=0.9,en-US;q=0.8,en;q=0.7",
        ),
        "SG" => build_geo_profile(
            &pick_tz("Asia/Singapore"),
            "en-SG",
            "en-SG",
            &["en-SG", "en", "zh-CN", "zh"],
            "en-SG,en;q=0.9,zh-CN;q=0.8,zh;q=0.7",
        ),
        "KR" => build_geo_profile(
            &pick_tz("Asia/Seoul"),
            "ko-KR",
            "ko-KR",
            &["ko-KR", "ko", "en-US", "en"],
            "ko-KR,ko;q=0.9,en-US;q=0.8,en;q=0.7",
        ),
        "GB" | "UK" => build_geo_profile(
            &pick_tz("Europe/London"),
            "en-GB",
            "en-GB",
            &["en-GB", "en"],
            "en-GB,en;q=0.9",
        ),
        "DE" => build_geo_profile(
            &pick_tz("Europe/Berlin"),
            "de-DE",
            "de-DE",
            &["de-DE", "de", "en-US", "en"],
            "de-DE,de;q=0.9,en-US;q=0.8,en;q=0.7",
        ),
        "FR" => build_geo_profile(
            &pick_tz("Europe/Paris"),
            "fr-FR",
            "fr-FR",
            &["fr-FR", "fr", "en-US", "en"],
            "fr-FR,fr;q=0.9,en-US;q=0.8,en;q=0.7",
        ),
        "CA" => build_geo_profile(
            &pick_tz("America/Toronto"),
            "en-CA",
            "en-CA",
            &["en-CA", "en", "fr-CA"],
            "en-CA,en;q=0.9,fr-CA;q=0.7",
        ),
        "AU" => build_geo_profile(
            &pick_tz("Australia/Sydney"),
            "en-AU",
            "en-AU",
            &["en-AU", "en"],
            "en-AU,en;q=0.9",
        ),
        _ => build_geo_profile(
            &pick_tz("America/Los_Angeles"),
            "en-US",
            "en-US",
            &["en-US", "en"],
            "en-US,en;q=0.9",
        ),
    }
}

pub fn infer_geo_from_node(proxy_node: &str) -> Option<GeoProfile> {
    let code = infer_country_code_from_node(proxy_node)?;
    Some(geo_profile_for_country(code, None))
}

#[derive(Debug, PartialEq, Eq)]
enum ProxyScheme {
    Http,
    Socks5,
}

fn parse_proxy_endpoint(proxy_url: &str) -> Option<(ProxyScheme, String, u16)> {
    let raw = proxy_url.trim();
    if raw.is_empty() {
        return None;
    }
    let (scheme, rest) = if let Some(s) = raw.strip_prefix("socks5://") {
        (ProxyScheme::Socks5, s)
    } else if let Some(s) = raw.strip_prefix("socks://") {
        (ProxyScheme::Socks5, s)
    } else if let Some(s) = raw.strip_prefix("http://") {
        (ProxyScheme::Http, s)
    } else if let Some(s) = raw.strip_prefix("https://") {
        (ProxyScheme::Http, s)
    } else {
        (ProxyScheme::Http, raw)
    };
    let host_port = rest.split(['/', '?', '#']).next()?.trim();
    let without_auth = host_port.rsplit('@').next()?;
    let (host, port_str) = if without_auth.starts_with('[') {
        let end = without_auth.find(']')?;
        let h = &without_auth[1..end];
        let p = without_auth[end + 1..].strip_prefix(':')?;
        (h.to_string(), p)
    } else {
        let (h, p) = without_auth.rsplit_once(':')?;
        (h.to_string(), p)
    };
    let port: u16 = port_str.parse().ok()?;
    (!host.is_empty() && port > 0).then_some((scheme, host, port))
}

fn fetch_json_via_http_proxy(
    addr: &SocketAddr,
    url: &str,
    host: &str,
) -> Option<serde_json::Value> {
    let mut stream = TcpStream::connect_timeout(
        addr,
        Duration::from_millis(crate::constants::DEFAULT_TCP_CONNECT_TIMEOUT_MS),
    )
    .ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(
        crate::constants::DEFAULT_TCP_READ_TIMEOUT_MS,
    )));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(
        crate::constants::DEFAULT_TCP_WRITE_TIMEOUT_MS,
    )));

    let req = format!(
        "GET {url} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: curl/8.0\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let resp = String::from_utf8_lossy(&buf);
    let body = resp.split("\r\n\r\n").nth(1)?;
    serde_json::from_str(body).ok()
}

fn fetch_json_via_socks5_proxy(
    addr: &SocketAddr,
    host: &str,
    path: &str,
) -> Option<serde_json::Value> {
    if host.len() > 250 {
        return None;
    }
    let mut stream = TcpStream::connect_timeout(
        addr,
        Duration::from_millis(crate::constants::DEFAULT_TCP_CONNECT_TIMEOUT_MS),
    )
    .ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(
        crate::constants::DEFAULT_TCP_READ_TIMEOUT_MS,
    )));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(
        crate::constants::DEFAULT_TCP_WRITE_TIMEOUT_MS,
    )));

    // RFC 1928 Greeting: VER=5, NMETHODS=1, NO AUTH=0
    stream.write_all(&[0x05, 0x01, 0x00]).ok()?;
    let mut greet_resp = [0u8; 2];
    stream.read_exact(&mut greet_resp).ok()?;
    if greet_resp[0] != 0x05 || greet_resp[1] != 0x00 {
        return None;
    }

    // CONNECT ATYP=0x03 (domain) + port 80
    let host_bytes = host.as_bytes();
    let mut req_pkt = Vec::with_capacity(7 + host_bytes.len());
    req_pkt.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, host_bytes.len() as u8]);
    req_pkt.extend_from_slice(host_bytes);
    req_pkt.extend_from_slice(&80u16.to_be_bytes());
    stream.write_all(&req_pkt).ok()?;

    let mut hdr = [0u8; 4];
    stream.read_exact(&mut hdr).ok()?;
    if hdr[0] != 0x05 || hdr[1] != 0x00 {
        return None;
    }
    let drain_len = match hdr[3] {
        0x01 => 6usize,
        0x03 => {
            let mut l = [0u8; 1];
            stream.read_exact(&mut l).ok()?;
            l[0] as usize + 2
        }
        0x04 => 18usize,
        _ => return None,
    };
    let mut discard = vec![0u8; drain_len];
    stream.read_exact(&mut discard).ok()?;

    let http_req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: curl/8.0\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(http_req.as_bytes()).ok()?;

    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    let resp = String::from_utf8_lossy(&buf);
    let body = resp.split("\r\n\r\n").nth(1)?;
    serde_json::from_str(body).ok()
}

fn mask_ip_for_log(ip: &str) -> String {
    let trimmed = ip.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() == 4 {
        return format!("{}.{}.*.*", parts[0], parts[1]);
    }
    if trimmed.contains(':') {
        let head = trimmed.split(':').take(2).collect::<Vec<_>>().join(":");
        return format!("{head}:*");
    }
    "***".to_string()
}

pub fn probe_proxy_geo(proxy_url: &str) -> Option<GeoProfile> {
    let cache = GEO_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(lock) = cache.lock() {
        if let Some((ts, cached)) = lock.get(proxy_url) {
            if ts.elapsed() < Duration::from_secs(GEO_CACHE_TTL_SECS) {
                return Some(cached.clone());
            }
        }
    }

    let (scheme, host, port) = parse_proxy_endpoint(proxy_url)?;
    let addr: SocketAddr = format!("{host}:{port}").parse().ok()?;

    let mut parsed_geo: Option<GeoProfile> = None;
    let endpoints = [
        ("ip-api.com", "/json", "http://ip-api.com/json"),
        ("ipwho.is", "/", "http://ipwho.is/"),
    ];

    for (ep_host, ep_path, ep_url) in endpoints {
        let json_opt = match scheme {
            ProxyScheme::Http => fetch_json_via_http_proxy(&addr, ep_url, ep_host),
            ProxyScheme::Socks5 => fetch_json_via_socks5_proxy(&addr, ep_host, ep_path),
        };
        let Some(v) = json_opt else { continue };

        let country_code = v
            .get("countryCode")
            .or_else(|| v.get("country_code"))
            .and_then(|c| c.as_str())
            .unwrap_or("");
        if country_code.is_empty() {
            continue;
        }
        let timezone = v
            .get("timezone")
            .and_then(|tz| {
                tz.as_str()
                    .or_else(|| tz.get("id").and_then(|id| id.as_str()))
            })
            .unwrap_or("");
        let query_ip = v
            .get("query")
            .or_else(|| v.get("ip"))
            .and_then(|q| q.as_str())
            .unwrap_or("");

        log_info!(
            "[BROWSER] Resolved egress GeoIP via proxy: country={country_code}, timezone={timezone}, egress={}",
            mask_ip_for_log(query_ip)
        );
        parsed_geo = Some(geo_profile_for_country(
            country_code,
            (!timezone.is_empty()).then_some(timezone),
        ));
        break;
    }

    if let Some(ref prof) = parsed_geo {
        if let Ok(mut lock) = cache.lock() {
            if lock.len() > 64 {
                lock.clear();
            }
            lock.insert(proxy_url.to_string(), (Instant::now(), prof.clone()));
        }
    }

    parsed_geo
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
    crate::log_debug!(
        "[BROWSER] Neither proxy node name nor GeoIP probe resolved region; falling back to default TW (Asia/Taipei)"
    );
    geo_profile_for_country("TW", None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_infer_geo_from_node() {
        assert_eq!(
            infer_geo_from_node("HK-01").unwrap().timezone,
            "Asia/Hong_Kong"
        );
        assert_eq!(
            infer_geo_from_node("日本东京-02").unwrap().timezone,
            "Asia/Tokyo"
        );
        assert_eq!(
            infer_geo_from_node("新加坡专线").unwrap().timezone,
            "Asia/Singapore"
        );
        assert_eq!(
            infer_geo_from_node("台湾-01").unwrap().timezone,
            "Asia/Taipei"
        );
        assert_eq!(
            infer_geo_from_node("英国伦敦").unwrap().timezone,
            "Europe/London"
        );
        assert_eq!(
            infer_geo_from_node("US-SiliconValley").unwrap().timezone,
            "America/Los_Angeles"
        );
        assert_eq!(
            infer_geo_from_node("Frankfurt-DE-01").unwrap().timezone,
            "Europe/Berlin"
        );
        assert_eq!(infer_geo_from_node("lisa-vision"), None);
        assert_eq!(infer_geo_from_node("plus-premium"), None);
        assert_eq!(infer_geo_from_node(""), None);
    }

    #[test]
    fn test_parse_proxy_endpoint() {
        assert_eq!(
            parse_proxy_endpoint("http://127.0.0.1:8329"),
            Some((ProxyScheme::Http, "127.0.0.1".to_string(), 8329))
        );
        assert_eq!(
            parse_proxy_endpoint("socks5://127.0.0.1:10808"),
            Some((ProxyScheme::Socks5, "127.0.0.1".to_string(), 10808))
        );
        assert_eq!(parse_proxy_endpoint(""), None);
    }
}
