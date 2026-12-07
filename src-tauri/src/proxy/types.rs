//! Module: Proxy Subsystem Data Types & Region Classifier
//! File Path: src-tauri/src/proxy/types.rs
//! Architecture Role: Domain Models & Node Region Rules
//! Dependencies & Triggers:
//!   - Foundation models for proxy detection, node switching, and classification.
//!
//! Responsibilities:
//!   - Define client signatures, proxy ports, nodes, and controller channels.
//!   - Implement keyword and flag-based geographical region classification.
//!   - Manage embedded proxy client definitions and path template expansions.
//!
//! Exit Semantics & Design Rationale:
//!   - Robust error handling returning typed fallback values on invalid input.
//!   - Agent Quick Reference:
//!     - Primary functions: `classify_node_region()`, `load_proxy_database()`

use crate::{log_info, log_warn};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

pub const INVALID_NODE_PATTERNS: [&str; 13] = [
    "traffic:",
    "expire:",
    "剩余流量",
    "套餐到期",
    "距离下次",
    "官网",
    "重置",
    "direct",
    "reject",
    "compatible",
    "pass",
    "自动选择",
    "故障转移",
];

pub const COMMON_GROUP_NAMES: [&str; 30] = [
    "GLOBAL",
    "Proxies",
    "Proxy",
    "节点选择",
    "🔰 选择节点",
    "🔰 节点选择",
    "🚀 节点选择",
    "OpenAI",
    "ChatGPT",
    "AI",
    "Google",
    "YouTube",
    "Netflix",
    "Disney",
    "Bilibili",
    "Spotify",
    "Steam",
    "Telegram",
    "Microsoft",
    "PayPal",
    "Apple",
    "Final",
    "漏网之鱼",
    "HK",
    "JP",
    "SG",
    "TW",
    "US",
    "KR",
    "UK",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProxyPortInfo {
    pub port: u16,
    pub url: String,
    pub label: String,
    pub bound_group: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProxyNode {
    pub name: String,
    pub node_type: String,
    pub region: String,
    pub delay: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemProxyInfo {
    pub enabled: bool,
    pub server: String,
    #[serde(default)]
    pub pac_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedClientInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub is_running: bool,
    pub config_found: bool,
    pub matched_processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyEnvironment {
    pub client_name: String,
    pub controller_online: bool,
    pub system_proxy: SystemProxyInfo,
    pub ports: Vec<ProxyPortInfo>,
    pub nodes: Vec<ProxyNode>,
    pub active_node: String,
    #[serde(default)]
    pub detected_clients: Vec<DetectedClientInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyPortConfig {
    pub port: u16,
    pub scheme: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyControllerConfig {
    #[serde(rename = "type")]
    pub controller_type: String,
    pub default_ports: Vec<u16>,
    pub allow_named_pipe: bool,
    pub default_secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyClientSignature {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub processes: Vec<String>,
    #[serde(default)]
    pub config_dirs: Vec<String>,
    #[serde(default)]
    pub config_files: Vec<String>,
    #[serde(default)]
    pub profiles_dir: String,
    #[serde(default)]
    pub named_pipe_prefixes: Vec<String>,
    #[serde(default)]
    pub unix_sockets: Vec<String>,
    #[serde(default)]
    pub ports: Vec<ProxyPortConfig>,
    pub controller: Option<ProxyControllerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyDatabase {
    pub version: u32,
    pub description: String,
    pub clients: Vec<ProxyClientSignature>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ControllerRuntimeConfig {
    pub mode: String,
    pub mixed_port: u16,
    pub http_port: u16,
    pub socks_port: u16,
}

#[derive(Debug, Clone)]
pub enum ControllerChannel {
    #[cfg(target_os = "windows")]
    NamedPipe {
        pipe_path: String,
        secret: String,
    },
    #[cfg(target_os = "macos")]
    UnixSocket {
        socket_path: String,
        secret: String,
    },
    Http {
        port: u16,
        secret: String,
    },
}

pub static ACTIVE_CONTROLLER: Mutex<Option<ControllerChannel>> = Mutex::new(None);

/// 判断名称是否为 Clash / Mihomo 内置策略关键词（非具体代理节点）
pub fn is_builtin_clash_policy(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_uppercase().as_str(),
        "DIRECT" | "REJECT" | "REJECT-DROP" | "COMPATIBLE" | "PASS"
    )
}

pub fn is_valid_proxy_node_name(name: &str, extra_group_names: Option<&[&str]>) -> bool {
    let s = name.trim();
    if s.is_empty() {
        return false;
    }

    for g in COMMON_GROUP_NAMES {
        if s.eq_ignore_ascii_case(g) {
            return false;
        }
    }

    if let Some(extras) = extra_group_names {
        for eg in extras {
            if s.eq_ignore_ascii_case(eg) {
                return false;
            }
        }
    }

    let low = s.to_lowercase();
    for pat in INVALID_NODE_PATTERNS {
        if low.contains(pat) {
            return false;
        }
    }

    true
}

fn matches_region_keyword(low: &str, orig: &str, kw: &str) -> bool {
    if kw.len() <= 2 && kw.is_ascii() {
        for (idx, _) in low.match_indices(kw) {
            let before_ok = if idx == 0 {
                true
            } else {
                let prev = low.as_bytes()[idx - 1];
                !prev.is_ascii_alphabetic()
            };
            let after_idx = idx + kw.len();
            let after_ok = if after_idx >= low.len() {
                true
            } else {
                let next = low.as_bytes()[after_idx];
                !next.is_ascii_alphabetic()
            };
            if before_ok && after_ok {
                return true;
            }
        }
        false
    } else {
        low.contains(kw) || orig.contains(kw)
    }
}

const FLAG_REGION_RULES: [(&str, &str, &str); 25] = [
    ("🇸🇬", "🇸🇬 新加坡", "SG"),
    ("🇭🇰", "🇭🇰 香港", "HK"),
    ("🇹🇼", "🇨🇳 台湾", "TW"),
    ("🇯🇵", "🇯🇵 日本", "JP"),
    ("🇺🇸", "🇺🇸 美国", "US"),
    ("🇰🇷", "🇰🇷 韩国", "KR"),
    ("🇬🇧", "🇬🇧 英国", "GB"),
    ("🇩🇪", "🇩🇪 德国", "DE"),
    ("🇫🇷", "🇫🇷 法国", "FR"),
    ("🇨🇦", "🇨🇦 加拿大", "CA"),
    ("🇦🇺", "🇦🇺 澳大利亚", "AU"),
    ("🇷🇺", "🇷🇺 俄罗斯", "RU"),
    ("🇮🇳", "🇮🇳 印度", "IN"),
    ("🇲🇾", "🇲🇾 马来西亚", "MY"),
    ("🇹🇭", "🇹🇭 泰国", "TH"),
    ("🇵🇭", "🇵🇭 菲律宾", "PH"),
    ("🇻🇳", "🇻🇳 越南", "VN"),
    ("🇦🇷", "🇦🇷 阿根廷", "AR"),
    ("🇹🇷", "🇹🇷 土耳其", "TR"),
    ("🇧🇷", "🇧🇷 巴西", "BR"),
    ("🇳🇱", "🇳🇱 荷兰", "NL"),
    ("🇮🇩", "🇮🇩 印尼", "ID"),
    ("🇮🇹", "🇮🇹 意大利", "IT"),
    ("🇪🇸", "🇪🇸 西班牙", "ES"),
    ("🇨🇭", "🇨🇭 瑞士", "CH"),
];

const KEYWORD_REGION_RULES: &[(&[&str], &str, &str)] = &[
    (&["singapore", "新加坡", "狮城", "sg"], "🇸🇬 新加坡", "SG"),
    (&["hong kong", "hongkong", "香港", "hk"], "🇭🇰 香港", "HK"),
    (
        &["taiwan", "taipei", "台湾", "台北", "新北", "tw"],
        "🇨🇳 台湾",
        "TW",
    ),
    (
        &["japan", "tokyo", "osaka", "日本", "东京", "大阪", "jp"],
        "🇯🇵 日本",
        "JP",
    ),
    (
        &[
            "united states",
            "america",
            "美国",
            "洛杉矶",
            "圣何塞",
            "西雅图",
            "硅谷",
            "us",
        ],
        "🇺🇸 美国",
        "US",
    ),
    (&["korea", "seoul", "韩国", "首尔", "kr"], "🇰🇷 韩国", "KR"),
    (
        &[
            "united kingdom",
            "london",
            "britain",
            "英国",
            "伦敦",
            "uk",
            "gb",
        ],
        "🇬🇧 英国",
        "GB",
    ),
    (
        &["germany", "frankfurt", "德国", "法兰克福", "de"],
        "🇩🇪 德国",
        "DE",
    ),
    (&["france", "paris", "法国", "巴黎", "fr"], "🇫🇷 法国", "FR"),
    (
        &[
            "canada",
            "toronto",
            "vancouver",
            "加拿大",
            "多伦多",
            "温哥华",
            "ca",
        ],
        "🇨🇦 加拿大",
        "CA",
    ),
    (
        &[
            "australia",
            "sydney",
            "melbourne",
            "澳大利亚",
            "澳洲",
            "悉尼",
            "墨尔本",
            "au",
        ],
        "🇦🇺 澳大利亚",
        "AU",
    ),
    (
        &["russia", "moscow", "俄罗斯", "莫斯科", "ru"],
        "🇷🇺 俄罗斯",
        "RU",
    ),
    (&["india", "mumbai", "印度", "孟买", "in"], "🇮🇳 印度", "IN"),
    (
        &["malaysia", "kuala lumpur", "马来西亚", "吉隆坡", "my"],
        "🇲🇾 马来西亚",
        "MY",
    ),
    (
        &["thailand", "bangkok", "泰国", "曼谷", "th"],
        "🇹🇭 泰国",
        "TH",
    ),
    (
        &["philippines", "manila", "菲律宾", "马尼拉", "ph"],
        "🇵🇭 菲律宾",
        "PH",
    ),
    (
        &["vietnam", "hanoi", "ho chi minh", "越南", "河内", "vn"],
        "🇻🇳 越南",
        "VN",
    ),
    (&["argentina", "阿根廷", "ar"], "🇦🇷 阿根廷", "AR"),
    (
        &["turkey", "istanbul", "土耳其", "伊斯坦布尔", "tr"],
        "🇹🇷 土耳其",
        "TR",
    ),
    (&["brazil", "巴西", "br"], "🇧🇷 巴西", "BR"),
    (
        &["netherlands", "amsterdam", "荷兰", "阿姆斯特丹", "nl"],
        "🇳🇱 荷兰",
        "NL",
    ),
    (
        &["indonesia", "jakarta", "印尼", "印度尼西亚", "雅加达", "id"],
        "🇮🇩 印尼",
        "ID",
    ),
    (
        &["italy", "milan", "rome", "意大利", "米兰", "罗马", "it"],
        "🇮🇹 意大利",
        "IT",
    ),
    (
        &["spain", "madrid", "barcelona", "西班牙", "马德里", "es"],
        "🇪🇸 西班牙",
        "ES",
    ),
    (
        &["switzerland", "zurich", "瑞士", "苏黎世", "ch"],
        "🇨🇭 瑞士",
        "CH",
    ),
];

/// 按统一词边界规则推断节点 ISO 国家/地区代码（供 GeoIP 时区与语言映射复用）
pub fn infer_country_code_from_node(name: &str) -> Option<&'static str> {
    let s = name.trim();
    if s.is_empty() {
        return None;
    }
    let low = s.to_lowercase();
    for &(flag, _, code) in &FLAG_REGION_RULES {
        if s.contains(flag) {
            return Some(code);
        }
    }
    for &(kws, _, code) in KEYWORD_REGION_RULES {
        if kws.iter().any(|kw| matches_region_keyword(&low, s, kw)) {
            return Some(code);
        }
    }
    None
}

pub fn classify_node_region(name: &str) -> String {
    let s = name.trim();
    let low = s.to_lowercase();

    for &(flag, label, _) in &FLAG_REGION_RULES {
        if s.contains(flag) {
            return label.to_string();
        }
    }

    for &(kws, label, _) in KEYWORD_REGION_RULES {
        for kw in kws {
            if matches_region_keyword(&low, s, kw) {
                return label.to_string();
            }
        }
    }

    if (s.starts_with('[') && s.contains(']')) || (s.starts_with('【') && s.contains('】')) {
        let end_char = if s.starts_with('[') { ']' } else { '】' };
        if let Some(end_idx) = s.find(end_char) {
            let tag = s[1..end_idx].trim();
            if !tag.is_empty() && tag.len() <= 24 {
                return format!("🏷️ {tag}");
            }
        }
    }

    "🌍 其他节点".to_string()
}

pub fn resolve_path_template(template: &str) -> Option<PathBuf> {
    let mut resolved = template.to_string();
    let vars = [
        "APPDATA",
        "LOCALAPPDATA",
        "USERPROFILE",
        "PROGRAMFILES",
        "PROGRAMFILES(X86)",
        "TEMP",
        "HOME",
    ];
    for var in &vars {
        let placeholder = format!("%{var}%");
        if resolved.contains(&placeholder) {
            if let Ok(val) = std::env::var(var) {
                resolved = resolved.replace(&placeholder, &val);
            } else {
                return None;
            }
        }
    }
    if let Some(start) = resolved.find('%') {
        if resolved[start + 1..].contains('%') {
            return None;
        }
    }
    if resolved.starts_with("~/") || resolved == "~" {
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            resolved = format!("{}{}", home, &resolved[1..]);
        }
    }
    #[cfg(target_os = "windows")]
    {
        Some(PathBuf::from(resolved.replace('/', "\\")))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Some(PathBuf::from(resolved))
    }
}

pub fn load_proxy_database() -> ProxyDatabase {
    let default_str = include_str!("../proxy_db.json");
    let mut db: ProxyDatabase = serde_json::from_str(default_str).unwrap_or_else(|e| {
        log_warn!("[PROXY] Failed to parse embedded proxy_db.json: {e}");
        ProxyDatabase {
            version: 1,
            description: "Default Fallback".into(),
            clients: Vec::new(),
        }
    });

    let custom_path = crate::paths::get_proxy_db_path();
    if custom_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&custom_path) {
            if let Ok(custom_db) = serde_json::from_str::<ProxyDatabase>(&content) {
                for client in custom_db.clients {
                    if let Some(existing) = db.clients.iter_mut().find(|c| c.id == client.id) {
                        *existing = client;
                    } else {
                        db.clients.push(client);
                    }
                }
                log_info!(
                    "[PROXY] Loaded custom proxy_db extension entries from: {path}",
                    path = custom_path.display()
                );
            }
        }
    }

    db
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_filter_valid_proxy_node_names() {
        assert!(is_valid_proxy_node_name("🇸🇬 Singapore | 04", None));
        assert!(is_valid_proxy_node_name("🇺🇸 United States | 01", None));
        assert!(!is_valid_proxy_node_name("Traffic: 0 GB / 200 GB", None));
        assert!(!is_valid_proxy_node_name("Expire: 2027-10-29", None));
        assert!(!is_valid_proxy_node_name("DIRECT", None));
        assert!(!is_valid_proxy_node_name("REJECT", None));
        assert!(!is_valid_proxy_node_name("自动选择", None));
        assert!(!is_valid_proxy_node_name("GLOBAL", None));
        assert!(!is_valid_proxy_node_name("Proxies", None));
        assert!(!is_valid_proxy_node_name("🔰 选择节点", None));
    }

    #[test]
    fn test_builtin_clash_policy_guard() {
        assert!(is_builtin_clash_policy("DIRECT"));
        assert!(is_builtin_clash_policy(" direct "));
        assert!(is_builtin_clash_policy("REJECT"));
        assert!(is_builtin_clash_policy("Compatible"));
        assert!(is_builtin_clash_policy("PASS"));
        assert!(!is_builtin_clash_policy("qq"));
        assert!(!is_builtin_clash_policy("lisa-vision"));
    }

    #[test]
    fn test_classify_node_region() {
        assert_eq!(classify_node_region("🇸🇬 Singapore | 01"), "🇸🇬 新加坡");
        assert_eq!(classify_node_region("US - Los Angeles 01"), "🇺🇸 美国");
        assert_eq!(classify_node_region("Tokyo 02"), "🇯🇵 日本");
        assert_eq!(classify_node_region("台北 01"), "🇨🇳 台湾");
        assert_eq!(classify_node_region("HK - Premium 01"), "🇭🇰 香港");
        assert_eq!(classify_node_region("Seoul 01"), "🇰🇷 韩国");
        assert_eq!(classify_node_region("London 01"), "🇬🇧 英国");
        assert_eq!(classify_node_region("Frankfurt 01"), "🇩🇪 德国");
        assert_eq!(classify_node_region("[广港专线] 01"), "🏷️ 广港专线");
        assert_eq!(classify_node_region("CustomServer-99"), "🌍 其他节点");
    }

    #[test]
    fn test_proxy_database_loading() {
        let db = load_proxy_database();
        assert!(
            !db.clients.is_empty(),
            "Proxy database should load embedded signatures"
        );
        assert!(
            db.clients.len() >= 10,
            "Should have at least 10 client signatures"
        );

        let categories: HashSet<String> = db.clients.iter().map(|c| c.category.clone()).collect();
        assert!(categories.contains("clash"));
        assert!(categories.contains("v2ray"));
        assert!(categories.contains("sing-box"));
        assert!(categories.contains("shadowsocks"));
    }

    #[test]
    fn test_resolve_path_template() {
        #[cfg(target_os = "windows")]
        {
            let resolved = resolve_path_template("%APPDATA%/clash-verge");
            assert!(resolved.is_some());
            let path_str = resolved.unwrap().to_string_lossy().to_string();
            assert!(
                !path_str.contains("%APPDATA%"),
                "Template variable should be resolved"
            );
        }
        #[cfg(not(target_os = "windows"))]
        {
            let resolved = resolve_path_template("%HOME%/.config/clash-verge");
            assert!(resolved.is_some());
            let path_str = resolved.unwrap().to_string_lossy().to_string();
            assert!(
                !path_str.contains("%HOME%"),
                "Template variable should be resolved"
            );
        }

        let unknown = resolve_path_template("%NONEXISTENT_VAR_XYZ%/folder");
        assert!(unknown.is_none(), "Unresolved variable should return None");
    }

    #[test]
    fn test_resolve_path_template_home_expansion() {
        let p = resolve_path_template("~/Library/Application Support/clash");
        assert!(p.is_some());
        let path = p.unwrap();
        assert!(!path.to_string_lossy().starts_with('~'));
        assert!(path.to_string_lossy().contains("Library"));
    }

    #[test]
    fn test_clashx_and_verge_unix_sockets_in_database() {
        let db = load_proxy_database();
        let clashx = db.clients.iter().find(|c| c.id == "clashx");
        assert!(
            clashx.is_some(),
            "ClashX signature should exist in proxy_db.json"
        );
        let cx = clashx.unwrap();
        assert!(cx.processes.contains(&"ClashX".to_string()));

        let verge = db.clients.iter().find(|c| c.id == "clash-verge-rev");
        assert!(verge.is_some());
        let vr = verge.unwrap();
        assert!(vr
            .unix_sockets
            .contains(&"/tmp/verge-mihomo.sock".to_string()));
    }
}
