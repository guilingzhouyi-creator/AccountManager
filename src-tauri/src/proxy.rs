//! Module: Local Proxy Client & Node Discovery Subsystem
//! File Path: src-tauri/src/proxy.rs
//! Architecture Role: Network Virtualization & Upstream Proxy Integrator
//! Dependencies & Triggers:
//!   - Interacts with local proxy cores (Clash Verge, Clash for Windows, v2rayN, Sing-box).
//!   - Triggered by `browser.rs` and frontend proxy management commands.
//! Responsibilities:
//!   - Auto-discover local running proxy client instances via port scanning and config lookup.
//!   - Query external REST APIs of Clash/Sing-box for active node lists and latency.
//!   - Perform health checking and proxy port connectivity testing.
//! Exit Semantics & Design Rationale:
//!   - Fail-tolerant: unreachable local proxy APIs return fallback direct mode gracefully.
//!   - Human-Recoverable Operations Protocol:
//!     - Proxy Client Port Changed: Auto-scans standard port ranges (7890-7897, 9090, 9097, 10808).
//!   - Agent Quick Reference:
//!     - Primary functions: `detect_running_proxy_clients()`, `query_clash_nodes()`

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use serde::{Deserialize, Serialize};

use crate::{log_info, log_warn};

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

#[derive(Debug, Clone)]
pub enum ControllerChannel {
    #[cfg(target_os = "windows")]
    NamedPipe { pipe_path: String, secret: String },
    #[cfg(target_os = "macos")]
    UnixSocket { socket_path: String, secret: String },
    Http { port: u16, secret: String },
}

static ACTIVE_CONTROLLER: Mutex<Option<ControllerChannel>> = Mutex::new(None);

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
        // 短双字符 ISO 缩写 (如 us, hk, sg, jp, tw, de 等) 必须具备字符边界，严防把 "custom" 误认为 "us"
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

pub fn classify_node_region(name: &str) -> String {
    let s = name.trim();
    let low = s.to_lowercase();

    // 1. Emoji 旗帜快速识别 (覆盖主流国家与地区)
    let flag_pairs: [(&str, &str); 25] = [
        ("🇸🇬", "🇸🇬 新加坡"),
        ("🇭🇰", "🇭🇰 香港"),
        ("🇹🇼", "🇨🇳 台湾"),
        ("🇯🇵", "🇯🇵 日本"),
        ("🇺🇸", "🇺🇸 美国"),
        ("🇰🇷", "🇰🇷 韩国"),
        ("🇬🇧", "🇬🇧 英国"),
        ("🇩🇪", "🇩🇪 德国"),
        ("🇫🇷", "🇫🇷 法国"),
        ("🇨🇦", "🇨🇦 加拿大"),
        ("🇦🇺", "🇦🇺 澳大利亚"),
        ("🇷🇺", "🇷🇺 俄罗斯"),
        ("🇮🇳", "🇮🇳 印度"),
        ("🇲🇾", "🇲🇾 马来西亚"),
        ("🇹🇭", "🇹🇭 泰国"),
        ("🇵🇭", "🇵🇭 菲律宾"),
        ("🇻🇳", "🇻🇳 越南"),
        ("🇦🇷", "🇦🇷 阿根廷"),
        ("🇹🇷", "🇹🇷 土耳其"),
        ("🇧🇷", "🇧🇷 巴西"),
        ("🇳🇱", "🇳🇱 荷兰"),
        ("🇮🇩", "🇮🇩 印尼"),
        ("🇮🇹", "🇮🇹 意大利"),
        ("🇪🇸", "🇪🇸 西班牙"),
        ("🇨🇭", "🇨🇭 瑞士"),
    ];
    for (flag, label) in &flag_pairs {
        if s.contains(flag) {
            return label.to_string();
        }
    }

    // 2. 多语言国别、城市与 ISO 编码泛化匹配
    let keywords: &[(&[&str], &str)] = &[
        (&["singapore", "新加坡", "狮城", "sg"], "🇸🇬 新加坡"),
        (&["hong kong", "hongkong", "香港", "hk"], "🇭🇰 香港"),
        (&["taiwan", "taipei", "台湾", "台北", "新北", "tw"], "🇨🇳 台湾"),
        (&["japan", "tokyo", "osaka", "日本", "东京", "大阪", "jp"], "🇯🇵 日本"),
        (&["united states", "america", "美国", "洛杉矶", "圣何塞", "西雅图", "硅谷", "us"], "🇺🇸 美国"),
        (&["korea", "seoul", "韩国", "首尔", "kr"], "🇰🇷 韩国"),
        (&["united kingdom", "london", "britain", "英国", "伦敦", "uk", "gb"], "🇬🇧 英国"),
        (&["germany", "frankfurt", "德国", "法兰克福", "de"], "🇩🇪 德国"),
        (&["france", "paris", "法国", "巴黎", "fr"], "🇫🇷 法国"),
        (&["canada", "toronto", "vancouver", "加拿大", "多伦多", "温哥华", "ca"], "🇨🇦 加拿大"),
        (&["australia", "sydney", "melbourne", "澳大利亚", "澳洲", "悉尼", "墨尔本", "au"], "🇦🇺 澳大利亚"),
        (&["russia", "moscow", "俄罗斯", "莫斯科", "ru"], "🇷🇺 俄罗斯"),
        (&["india", "mumbai", "印度", "孟买", "in"], "🇮🇳 印度"),
        (&["malaysia", "kuala lumpur", "马来西亚", "吉隆坡", "my"], "🇲🇾 马来西亚"),
        (&["thailand", "bangkok", "泰国", "曼谷", "th"], "🇹🇭 泰国"),
        (&["philippines", "manila", "菲律宾", "马尼拉", "ph"], "🇵🇭 菲律宾"),
        (&["vietnam", "hanoi", "ho chi minh", "越南", "河内", "vn"], "🇻🇳 越南"),
        (&["argentina", "阿根廷", "ar"], "🇦🇷 阿根廷"),
        (&["turkey", "istanbul", "土耳其", "伊斯坦布尔", "tr"], "🇹🇷 土耳其"),
        (&["brazil", "巴西", "br"], "🇧🇷 巴西"),
        (&["netherlands", "amsterdam", "荷兰", "阿姆斯特丹", "nl"], "🇳🇱 荷兰"),
    ];

    for (kws, label) in keywords {
        for kw in *kws {
            if matches_region_keyword(&low, s, kw) {
                return label.to_string();
            }
        }
    }

    // 3. 动态括号标签提取 (例如: [广港专线], 【IPLC专线】)
    if (s.starts_with('[') && s.contains(']')) || (s.starts_with('【') && s.contains('】')) {
        let end_char = if s.starts_with('[') { ']' } else { '】' };
        if let Some(end_idx) = s.find(end_char) {
            let tag = s[1..end_idx].trim();
            if !tag.is_empty() && tag.len() <= 24 {
                return format!("🏷️ {}", tag);
            }
        }
    }

    "🌍 其他节点".to_string()
}

pub fn is_local_port_open(port: u16, timeout_ms: u64) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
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
        let placeholder = format!("%{}%", var);
        if resolved.contains(&placeholder) {
            if let Ok(val) = std::env::var(var) {
                resolved = resolved.replace(&placeholder, &val);
            } else {
                return None;
            }
        }
    }
    // If any unresolved %VAR% placeholder remains, return None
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
    let default_str = include_str!("proxy_db.json");
    let mut db: ProxyDatabase = serde_json::from_str(default_str).unwrap_or_else(|e| {
        log_warn!("[PROXY] 无法解析内置 proxy_db.json: {}", e);
        ProxyDatabase {
            version: 1,
            description: "Default Fallback".into(),
            clients: Vec::new(),
        }
    });

    let home_var = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME"));
    if let Ok(home) = home_var {
        let custom_path = PathBuf::from(home).join(".google_account_manager").join("proxy_db.json");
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
                    log_info!("[PROXY] 成功加载外部 proxy_db 扩充库: {}", custom_path.display());
                }
            }
        }
    }

    db
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct PROCESSENTRY32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

#[cfg(target_os = "windows")]
extern "system" {
    fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> isize;
    fn Process32FirstW(hSnapshot: isize, lppe: *mut PROCESSENTRY32W) -> i32;
    fn Process32NextW(hSnapshot: isize, lppe: *mut PROCESSENTRY32W) -> i32;
    fn CloseHandle(hObject: isize) -> i32;
}

pub fn get_running_process_names() -> Vec<String> {
    let mut procs = Vec::new();
    #[cfg(target_os = "windows")]
    {
        const TH32CS_SNAPPROCESS: u32 = 0x00000002;
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot != -1 && snapshot != 0 {
            let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
            entry.dw_size = std::mem::size_of::<PROCESSENTRY32W>() as u32;

            if unsafe { Process32FirstW(snapshot, &mut entry) } != 0 {
                loop {
                    let len = entry.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(260);
                    let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
                    if !name.is_empty() {
                        procs.push(name);
                    }
                    if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                        break;
                    }
                }
            }
            unsafe {
                CloseHandle(snapshot);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(output) = std::process::Command::new("ps")
            .arg("-A")
            .arg("-o")
            .arg("comm=")
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        let proc_name = std::path::Path::new(trimmed)
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| trimmed.to_string());
                        procs.push(proc_name);
                    }
                }
            }
        }
    }
    procs
}

pub fn sniff_clients(db: &ProxyDatabase) -> Vec<DetectedClientInfo> {
    let running_procs = get_running_process_names();
    let lower_procs: HashSet<String> = running_procs
        .iter()
        .map(|p| p.to_lowercase())
        .collect();

    let mut detected = Vec::new();

    for client in &db.clients {
        let mut matched = Vec::new();
        for p in &client.processes {
            if lower_procs.contains(&p.to_lowercase()) {
                matched.push(p.clone());
            }
        }
        let is_running = !matched.is_empty();

        let mut config_found = false;
        for dir_tmpl in &client.config_dirs {
            if let Some(dir_path) = resolve_path_template(dir_tmpl) {
                if dir_path.exists() {
                    config_found = true;
                    break;
                }
            }
        }

        if is_running || config_found {
            detected.push(DetectedClientInfo {
                id: client.id.clone(),
                name: client.name.clone(),
                category: client.category.clone(),
                is_running,
                config_found,
                matched_processes: matched,
            });
        }
    }

    // Sort: running clients first, then config_found
    detected.sort_by(|a, b| {
        b.is_running
            .cmp(&a.is_running)
            .then_with(|| b.config_found.cmp(&a.config_found))
    });

    detected
}

pub fn get_system_proxy() -> SystemProxyInfo {
    #[cfg(target_os = "windows")]
    {
        // 1. Try Windows Registry first (HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings)
        use winreg::enums::*;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(settings) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings") {
            let enabled: u32 = settings.get_value("ProxyEnable").unwrap_or(0);
            let mut server = String::new();
            if enabled == 1 {
                if let Ok(srv) = settings.get_value::<String, _>("ProxyServer") {
                    let trimmed = srv.trim();
                    if !trimmed.is_empty() {
                        server = trimmed
                            .trim_start_matches("http://")
                            .trim_start_matches("https://")
                            .trim_end_matches('/')
                            .to_string();
                    }
                }
            }

            let pac_url: Option<String> = settings.get_value::<String, _>("AutoConfigURL").ok().and_then(|u| {
                let trimmed = u.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            });

            if !server.is_empty() || pac_url.is_some() {
                return SystemProxyInfo {
                    enabled: enabled == 1,
                    server,
                    pac_url,
                };
            }
        }

        // 2. Check Windows environment variables fallback
        for var in &["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    let cleaned = trimmed
                        .trim_start_matches("http://")
                        .trim_start_matches("https://")
                        .trim_end_matches('/');
                    return SystemProxyInfo {
                        enabled: true,
                        server: cleaned.to_string(),
                        pac_url: None,
                    };
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("scutil").arg("--proxy").output() {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                let mut enabled = false;
                let mut proxy_host = String::new();
                let mut proxy_port = String::new();
                let mut pac_url = None;

                for line in text.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("HTTPSEnable : 1") || trimmed.starts_with("HTTPEnable : 1") {
                        enabled = true;
                    }
                    if trimmed.starts_with("HTTPSProxy :") {
                        proxy_host = trimmed["HTTPSProxy :".len()..].trim().to_string();
                    } else if proxy_host.is_empty() && trimmed.starts_with("HTTPProxy :") {
                        proxy_host = trimmed["HTTPProxy :".len()..].trim().to_string();
                    }
                    if trimmed.starts_with("HTTPSPort :") {
                        proxy_port = trimmed["HTTPSPort :".len()..].trim().to_string();
                    } else if proxy_port.is_empty() && trimmed.starts_with("HTTPPort :") {
                        proxy_port = trimmed["HTTPPort :".len()..].trim().to_string();
                    }
                    if trimmed.starts_with("ProxyAutoConfigURLString :") {
                        let pac = trimmed["ProxyAutoConfigURLString :".len()..].trim().to_string();
                        if !pac.is_empty() {
                            pac_url = Some(pac);
                        }
                    }
                }

                if enabled && !proxy_host.is_empty() {
                    let server = if !proxy_port.is_empty() {
                        format!("{}:{}", proxy_host, proxy_port)
                    } else {
                        proxy_host
                    };
                    return SystemProxyInfo {
                        enabled: true,
                        server,
                        pac_url,
                    };
                }
            }
        }

        for var in &["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    let cleaned = trimmed
                        .trim_start_matches("http://")
                        .trim_start_matches("https://")
                        .trim_end_matches('/');
                    return SystemProxyInfo {
                        enabled: true,
                        server: cleaned.to_string(),
                        pac_url: None,
                    };
                }
            }
        }
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        for var in &["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    let cleaned = trimmed
                        .trim_start_matches("http://")
                        .trim_start_matches("https://")
                        .trim_end_matches('/');
                    return SystemProxyInfo {
                        enabled: true,
                        server: cleaned.to_string(),
                        pac_url: None,
                    };
                }
            }
        }
    }

    SystemProxyInfo {
        enabled: false,
        server: String::new(),
        pac_url: None,
    }
}

/// 扫描本地 Clash / Mihomo 配置文件中的密钥
pub fn find_clash_secrets(db: Option<&ProxyDatabase>) -> Vec<String> {
    let mut secrets = Vec::new();

    let owned_db;
    let effective_db = match db {
        Some(d) => d,
        None => {
            owned_db = load_proxy_database();
            &owned_db
        }
    };

    for client in &effective_db.clients {
        if let Some(ref ctrl) = client.controller {
            if !ctrl.default_secret.is_empty() && !secrets.contains(&ctrl.default_secret) {
                secrets.push(ctrl.default_secret.clone());
            }

            for dir_tmpl in &client.config_dirs {
                if let Some(dir_path) = resolve_path_template(dir_tmpl) {
                    for cfg_file in &client.config_files {
                        let full_path = dir_path.join(cfg_file);
                        if let Ok(content) = std::fs::read_to_string(&full_path) {
                            for line in content.lines() {
                                let trimmed = line.trim();
                                if trimmed.starts_with("secret:") {
                                    let sec = trimmed["secret:".len()..]
                                        .trim()
                                        .trim_matches(|c| c == '\'' || c == '"')
                                        .to_string();
                                    if !sec.is_empty() && !secrets.contains(&sec) {
                                        secrets.push(sec);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if !secrets.iter().any(|s| s == "set-your-secret") {
        secrets.push("set-your-secret".to_string());
    }
    if !secrets.contains(&String::new()) {
        secrets.push(String::new());
    }
    secrets
}

/// 解码 HTTP 1.1 Chunked Transfer Encoding 字节流 (按字节长度切分，严防多字节 UTF-8 字符跨边界截断损坏)
pub fn decode_chunked_body_bytes(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = raw;

    while !rest.is_empty() {
        if let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
            let hex_slice = &rest[..pos];
            let hex_str = match std::str::from_utf8(hex_slice) {
                Ok(s) => s.trim(),
                Err(_) => break,
            };
            if hex_str.is_empty() {
                rest = &rest[pos + 2..];
                continue;
            }
            if let Ok(size) = usize::from_str_radix(hex_str, 16) {
                if size == 0 {
                    break;
                }
                let data_start = pos + 2;
                if data_start + size <= rest.len() {
                    out.extend_from_slice(&rest[data_start..data_start + size]);
                    let next_start = data_start + size;
                    if next_start + 2 <= rest.len() && &rest[next_start..next_start + 2] == b"\r\n" {
                        rest = &rest[next_start + 2..];
                    } else {
                        rest = &rest[next_start..];
                    }
                } else {
                    out.extend_from_slice(&rest[data_start..]);
                    break;
                }
            } else {
                return raw.to_vec();
            }
        } else {
            break;
        }
    }

    if out.is_empty() {
        raw.to_vec()
    } else {
        out
    }
}

/// 解码 HTTP 1.1 Chunked Transfer Encoding 响应体（转换为 UTF-8 字符串）
pub fn decode_chunked_body(raw: &str) -> String {
    let bytes = decode_chunked_body_bytes(raw.as_bytes());
    String::from_utf8_lossy(&bytes).to_string()
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct WIN32_FIND_DATAW {
    dw_file_attributes: u32,
    ft_creation_time: [u32; 2],
    ft_last_access_time: [u32; 2],
    ft_last_write_time: [u32; 2],
    n_file_size_high: u32,
    n_file_size_low: u32,
    dw_reserved0: u32,
    dw_reserved1: u32,
    c_file_name: [u16; 260],
    c_alternate_file_name: [u16; 14],
}

#[cfg(target_os = "windows")]
extern "system" {
    fn FindFirstFileW(lpFileName: *const u16, lpFindFileData: *mut WIN32_FIND_DATAW) -> isize;
    fn FindNextFileW(hFindFile: isize, lpFindFileData: *mut WIN32_FIND_DATAW) -> i32;
    fn FindClose(hFindFile: isize) -> i32;
}

/// 扫描 Windows 命名管道中的 Clash Verge / Mihomo 控制器管道
#[cfg(target_os = "windows")]
pub fn find_named_pipe_controllers(db: Option<&ProxyDatabase>) -> Vec<String> {
    let mut pipes = Vec::new();

    let owned_db;
    let effective_db = match db {
        Some(d) => d,
        None => {
            owned_db = load_proxy_database();
            &owned_db
        }
    };

    let mut prefixes: Vec<String> = Vec::new();
    for client in &effective_db.clients {
        for prefix in &client.named_pipe_prefixes {
            let p_low = prefix.to_lowercase();
            if !prefixes.contains(&p_low) {
                prefixes.push(p_low);
            }
        }
    }

    if prefixes.is_empty() {
        prefixes = vec!["verge-mihomo".to_string(), "mihomo".to_string(), "clash-meta".to_string()];
    }

    // 1. 使用原生 Win32 FindFirstFileW 枚举 \\.\pipe\* 设备命名空间 (仅需 1~2 毫秒)
    let pattern: Vec<u16> = r"\\.\pipe\*".encode_utf16().chain(Some(0)).collect();
    let mut find_data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle = unsafe { FindFirstFileW(pattern.as_ptr(), &mut find_data) };
    if handle != -1 && handle != 0 {
        loop {
            let len = find_data.c_file_name.iter().position(|&c| c == 0).unwrap_or(260);
            let name = String::from_utf16_lossy(&find_data.c_file_name[..len]);
            let lower = name.to_lowercase();
            // 严格排除 Windows 后台服务管线 (例如 clash-verge-service 等非 HTTP REST API 管道)
            if !lower.contains("service") {
                for pref in &prefixes {
                    if lower.starts_with(pref) {
                        let full = format!(r"\\.\pipe\{}", name);
                        if !pipes.contains(&full) {
                            pipes.push(full);
                        }
                        break;
                    }
                }
            }
            if unsafe { FindNextFileW(handle, &mut find_data) } == 0 {
                break;
            }
        }
        unsafe {
            FindClose(handle);
        }
    }

    // 2. 动态扫描特征库中配置路径指定的管道名 (兜底补充)
    for client in &effective_db.clients {
        for dir_tmpl in &client.config_dirs {
            if let Some(dir_path) = resolve_path_template(dir_tmpl) {
                for cfg_file in &client.config_files {
                    let full_path = dir_path.join(cfg_file);
                    if let Ok(content) = std::fs::read_to_string(&full_path) {
                        for line in content.lines() {
                            let trimmed = line.trim();
                            if trimmed.starts_with("external-controller-pipe:") {
                                let pipe = trimmed["external-controller-pipe:".len()..]
                                    .trim()
                                    .trim_matches(|c| c == '\'' || c == '"')
                                    .to_string();
                                if !pipe.is_empty() {
                                    if !pipes.contains(&pipe) {
                                        pipes.push(pipe.clone());
                                    }
                                    if pipe.contains("sidecar-release") {
                                        let prod = pipe.replace("sidecar-release", "production");
                                        if !pipes.contains(&prod) {
                                            pipes.push(prod);
                                        }
                                    } else if pipe.contains("production") {
                                        let sidecar = pipe.replace("production", "sidecar-release");
                                        if !pipes.contains(&sidecar) {
                                            pipes.push(sidecar);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 优先匹配生产环境的 verge-mihomo 管道
    pipes.sort_by_key(|p| if p.contains("verge-mihomo-production") { 0 } else { 1 });
    pipes
}

/// 扫描 macOS 下 Clash Verge / Mihomo 的 Unix Domain Socket
#[cfg(target_os = "macos")]
pub fn find_unix_socket_controllers(db: Option<&ProxyDatabase>) -> Vec<String> {
    let mut sockets = Vec::new();

    let owned_db;
    let effective_db = match db {
        Some(d) => d,
        None => {
            owned_db = load_proxy_database();
            &owned_db
        }
    };

    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let default_sockets = [
        "/tmp/verge-mihomo.sock".to_string(),
        "/tmp/verge-mihomo-production.sock".to_string(),
        "/tmp/verge-mihomo-sidecar.sock".to_string(),
        format!("{}/.config/clash/clash.sock", home),
        format!("{}/.config/mihomo/mihomo.sock", home),
    ];

    for s in &default_sockets {
        if Path::new(s).exists() && !sockets.contains(s) {
            sockets.push(s.clone());
        }
    }

    for client in &effective_db.clients {
        for s in &client.unix_sockets {
            let expanded = if s.starts_with("~/") {
                format!("{}{}", home, &s[1..])
            } else {
                s.clone()
            };
            if Path::new(&expanded).exists() && !sockets.contains(&expanded) {
                sockets.push(expanded);
            }
        }
    }

    sockets
}

#[cfg(target_os = "windows")]
extern "system" {
    fn PeekNamedPipe(
        hNamedPipe: std::os::windows::io::RawHandle,
        lpBuffer: *mut u8,
        nBufferSize: u32,
        lpBytesRead: *mut u32,
        lpTotalBytesAvail: *mut u32,
        lpBytesLeftThisMessage: *mut u32,
    ) -> i32;
}

/// 通过 Windows 命名管道发送 HTTP 请求与 Clash Verge / Mihomo 通信
#[cfg(target_os = "windows")]
pub fn request_named_pipe_controller(
    pipe_path: &str,
    method: &str,
    path: &str,
    secret: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    use std::fs::OpenOptions;
    use std::os::windows::io::AsRawHandle;

    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_path)
        .map_err(|e| format!("Named pipe open error: {}", e))?;

    let body_bytes = body.unwrap_or("").as_bytes();
    let auth_header = if secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {}\r\n", secret)
    };

    let req = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
        method,
        path,
        body_bytes.len(),
        auth_header
    );

    pipe.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    if !body_bytes.is_empty() {
        pipe.write_all(body_bytes).map_err(|e| e.to_string())?;
    }

    let handle = pipe.as_raw_handle();
    let mut response = Vec::new();
    let start = std::time::Instant::now();
    let timeout = Duration::from_millis(250);

    // 采用 PeekNamedPipe 轮询，支持即时响应并杜绝任何挂起或超时阻塞
    loop {
        let mut avail: u32 = 0;
        let ok = unsafe {
            PeekNamedPipe(
                handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut avail,
                std::ptr::null_mut(),
            )
        };

        if ok == 0 {
            if !response.is_empty() {
                break;
            }
            return Err("Pipe disconnected".to_string());
        }

        if avail > 0 {
            let mut buf = vec![0u8; avail as usize];
            let read_bytes = pipe.read(&mut buf).map_err(|e| e.to_string())?;
            response.extend_from_slice(&buf[..read_bytes]);

            // 检查响应头与内容边界
            if let Some(pos) = response.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers_str = String::from_utf8_lossy(&response[..pos]);
                // 如果指明了 Content-Length
                if let Some(cl_line) = headers_str.lines().find(|l| l.to_lowercase().starts_with("content-length:")) {
                    if let Ok(cl) = cl_line["content-length:".len()..].trim().parse::<usize>() {
                        if response.len() >= pos + 4 + cl {
                            break;
                        }
                    }
                }
                // 如果是 Transfer-Encoding: chunked，检查是否已收到终结标记 0\r\n\r\n
                if headers_str.to_lowercase().contains("chunked") {
                    if response.ends_with(b"0\r\n\r\n") || response.windows(5).any(|w| w == b"\r\n0\r\n\r\n") {
                        break;
                    }
                }
            }
        } else if !response.is_empty() {
            if start.elapsed() > Duration::from_millis(25) {
                break;
            }
        }

        if start.elapsed() > timeout {
            if !response.is_empty() {
                break;
            }
            return Err("Pipe read timed out (250ms)".to_string());
        }

        std::thread::sleep(Duration::from_millis(2));
    }

    let header_pos = match response.windows(4).position(|w| w == b"\r\n\r\n") {
        Some(pos) => pos,
        None => return Ok((0, String::new())),
    };

    let header_part = String::from_utf8_lossy(&response[..header_pos]);
    let raw_body_bytes = &response[header_pos + 4..];

    let status_code = header_part
        .lines()
        .next()
        .and_then(|line| {
            let mut words = line.split_whitespace();
            words.next(); // HTTP/1.1
            words.next().and_then(|c| c.parse::<u16>().ok())
        })
        .unwrap_or(0);

    let decoded_body = if header_part.to_lowercase().contains("chunked") {
        let clean_bytes = decode_chunked_body_bytes(raw_body_bytes);
        String::from_utf8_lossy(&clean_bytes).to_string()
    } else {
        String::from_utf8_lossy(raw_body_bytes).to_string()
    };

    Ok((status_code, decoded_body))
}

#[cfg(unix)]
pub fn request_unix_socket_controller(
    socket_path: &str,
    method: &str,
    path: &str,
    secret: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    use std::os::unix::net::UnixStream;

    let mut stream = UnixStream::connect(socket_path)
        .map_err(|e| format!("Unix socket connect error: {}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let body_bytes = body.unwrap_or("").as_bytes();
    let auth_header = if secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {}\r\n", secret)
    };

    let req = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
        method,
        path,
        body_bytes.len(),
        auth_header
    );

    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).map_err(|e| e.to_string())?;
    }

    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);

    let header_pos = match response.windows(4).position(|w| w == b"\r\n\r\n") {
        Some(pos) => pos,
        None => return Ok((0, String::new())),
    };

    let header_part = String::from_utf8_lossy(&response[..header_pos]);
    let raw_body_bytes = &response[header_pos + 4..];

    let status_code = header_part
        .lines()
        .next()
        .and_then(|line| {
            let mut words = line.split_whitespace();
            words.next();
            words.next().and_then(|c| c.parse::<u16>().ok())
        })
        .unwrap_or(0);

    let decoded_body = if header_part.to_lowercase().contains("chunked") {
        let clean_bytes = decode_chunked_body_bytes(raw_body_bytes);
        String::from_utf8_lossy(&clean_bytes).to_string()
    } else {
        String::from_utf8_lossy(raw_body_bytes).to_string()
    };

    Ok((status_code, decoded_body))
}

pub fn request_http_controller(
    port: u16,
    method: &str,
    path: &str,
    secret: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(500))
        .map_err(|e| format!("Connection error: {}", e))?;

    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let body_bytes = body.unwrap_or("").as_bytes();
    let auth_header = if secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {}\r\n", secret)
    };

    let req = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
        method,
        path,
        port,
        body_bytes.len(),
        auth_header
    );

    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    if !body_bytes.is_empty() {
        stream.write_all(body_bytes).map_err(|e| e.to_string())?;
    }

    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);

    let header_pos = match response.windows(4).position(|w| w == b"\r\n\r\n") {
        Some(pos) => pos,
        None => return Ok((0, String::new())),
    };

    let header_part = String::from_utf8_lossy(&response[..header_pos]);
    let raw_body_bytes = &response[header_pos + 4..];

    let status_code = header_part
        .lines()
        .next()
        .and_then(|line| {
            let mut words = line.split_whitespace();
            words.next(); // HTTP/1.1
            words.next().and_then(|c| c.parse::<u16>().ok())
        })
        .unwrap_or(0);

    let decoded_body = if header_part.to_lowercase().contains("chunked") {
        let clean_bytes = decode_chunked_body_bytes(raw_body_bytes);
        String::from_utf8_lossy(&clean_bytes).to_string()
    } else {
        String::from_utf8_lossy(raw_body_bytes).to_string()
    };

    Ok((status_code, decoded_body))
}

pub fn request_controller_channel(
    channel: &ControllerChannel,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    match channel {
        #[cfg(target_os = "windows")]
        ControllerChannel::NamedPipe { pipe_path, secret } => {
            request_named_pipe_controller(pipe_path, method, path, secret, body)
        }
        #[cfg(target_os = "macos")]
        ControllerChannel::UnixSocket { socket_path, secret } => {
            request_unix_socket_controller(socket_path, method, path, secret, body)
        }
        ControllerChannel::Http { port, secret } => {
            request_http_controller(*port, method, path, secret, body)
        }
    }
}

/// 从本地 YAML 订阅文件中解析节点
pub fn parse_nodes_from_yaml_file(path: &Path) -> Vec<ProxyNode> {
    let mut nodes = Vec::new();
    if let Ok(content) = std::fs::read_to_string(path) {
        let mut in_proxies = false;
        let mut curr_name = String::new();
        let mut curr_type = String::new();

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("proxies:") {
                in_proxies = true;
                continue;
            }
            if in_proxies
                && !line.starts_with(' ')
                && !line.starts_with('\t')
                && !line.starts_with('-')
                && !trimmed.is_empty()
            {
                break;
            }
            if in_proxies {
                if trimmed.starts_with("- name:") || trimmed.starts_with("name:") {
                    if !curr_name.is_empty() && is_valid_proxy_node_name(&curr_name, None) {
                        nodes.push(ProxyNode {
                            name: curr_name.clone(),
                            node_type: if curr_type.is_empty() { "ss".into() } else { curr_type.clone() },
                            region: classify_node_region(&curr_name).to_string(),
                            delay: None,
                        });
                    }
                    curr_name = trimmed
                        .trim_start_matches("- name:")
                        .trim_start_matches("name:")
                        .trim()
                        .trim_matches(|c| c == '\'' || c == '"')
                        .to_string();
                    curr_type = "ss".to_string();
                } else if trimmed.starts_with("type:") {
                    curr_type = trimmed["type:".len()..]
                        .trim()
                        .trim_matches(|c| c == '\'' || c == '"')
                        .to_string();
                }
            }
        }
        if !curr_name.is_empty() && is_valid_proxy_node_name(&curr_name, None) {
            nodes.push(ProxyNode {
                name: curr_name.clone(),
                node_type: if curr_type.is_empty() { "ss".into() } else { curr_type },
                region: classify_node_region(&curr_name).to_string(),
                delay: None,
            });
        }
    }
    nodes
}

fn extract_nodes_from_json_val(val: &serde_json::Value, nodes: &mut Vec<ProxyNode>, seen: &mut HashSet<String>) {
    match val {
        serde_json::Value::Object(map) => {
            let remark_opt = map.get("remarks")
                .or_else(|| map.get("remark"))
                .or_else(|| map.get("ps"))
                .or_else(|| map.get("name"))
                .or_else(|| map.get("title"))
                .and_then(|v| v.as_str());

            let has_server_attrs = map.contains_key("server")
                || map.contains_key("address")
                || map.contains_key("configType")
                || map.contains_key("protocol")
                || map.contains_key("type")
                || map.contains_key("port");

            if let Some(name) = remark_opt {
                if has_server_attrs && is_valid_proxy_node_name(name, None) {
                    if seen.insert(name.to_string()) {
                        let node_type = map.get("protocol")
                            .or_else(|| map.get("type"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("proxy")
                            .to_string();
                        nodes.push(ProxyNode {
                            name: name.to_string(),
                            node_type,
                            region: classify_node_region(name).to_string(),
                            delay: None,
                        });
                    }
                }
            }

            for (_k, v) in map {
                if v.is_array() || v.is_object() {
                    extract_nodes_from_json_val(v, nodes, seen);
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for item in arr {
                extract_nodes_from_json_val(item, nodes, seen);
            }
        }
        _ => {}
    }
}

pub fn parse_nodes_from_json_file(path: &Path) -> Vec<ProxyNode> {
    let mut nodes = Vec::new();
    let mut seen = HashSet::new();
    if let Ok(content) = std::fs::read_to_string(path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
            extract_nodes_from_json_val(&val, &mut nodes, &mut seen);
        }
    }
    nodes
}

pub fn scan_all_local_nodes(db: &ProxyDatabase) -> Vec<ProxyNode> {
    let mut nodes = Vec::new();
    let mut seen = HashSet::new();

    for client in &db.clients {
        for dir_tmpl in &client.config_dirs {
            if let Some(dir_path) = resolve_path_template(dir_tmpl) {
                if !dir_path.exists() {
                    continue;
                }

                // 1. Check specified config files
                for cfg_file in &client.config_files {
                    let full_path = dir_path.join(cfg_file);
                    if full_path.exists() {
                        let ext = full_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                        if ext == "yaml" || ext == "yml" {
                            for n in parse_nodes_from_yaml_file(&full_path) {
                                if seen.insert(n.name.clone()) {
                                    nodes.push(n);
                                }
                            }
                        } else if ext == "json" {
                            for n in parse_nodes_from_json_file(&full_path) {
                                if seen.insert(n.name.clone()) {
                                    nodes.push(n);
                                }
                            }
                        }
                    }
                }

                // 2. Check profiles directory if specified
                if !client.profiles_dir.is_empty() {
                    let prof_path = dir_path.join(&client.profiles_dir);
                    if prof_path.is_dir() {
                        if let Ok(entries) = std::fs::read_dir(&prof_path) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                                if ext == "yaml" || ext == "yml" {
                                    for n in parse_nodes_from_yaml_file(&p) {
                                        if seen.insert(n.name.clone()) {
                                            nodes.push(n);
                                        }
                                    }
                                } else if ext == "json" {
                                    for n in parse_nodes_from_json_file(&p) {
                                        if seen.insert(n.name.clone()) {
                                            nodes.push(n);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    nodes
}

/// 扫描本地所有 Clash 配置文件中的订阅节点
pub fn scan_local_clash_nodes() -> Vec<ProxyNode> {
    let db = load_proxy_database();
    scan_all_local_nodes(&db)
}

pub fn collect_probe_ports(db: &ProxyDatabase) -> Vec<(u16, &'static str, String)> {
    let mut list = Vec::new();
    let mut seen_ports = HashSet::new();

    for client in &db.clients {
        for p in &client.ports {
            if seen_ports.insert(p.port) {
                let scheme: &'static str = match p.scheme.to_lowercase().as_str() {
                    "socks5" => "socks5",
                    _ => "http",
                };
                list.push((p.port, scheme, p.label.clone()));
            }
        }
    }

    if list.is_empty() {
        list = vec![
            (8329, "http", "Clash Verge 混合端口".into()),
            (7890, "http", "Clash 默认混合端口".into()),
            (10809, "http", "v2rayN 默认 HTTP 端口".into()),
            (10808, "socks5", "v2rayN 默认 SOCKS5 端口".into()),
        ];
    }

    list
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

pub fn probe_proxy_environment(_account_type: Option<&str>) -> ProxyEnvironment {
    let db = load_proxy_database();
    let detected_clients = sniff_clients(&db);
    let sys_proxy = get_system_proxy();
    let mut ports = Vec::new();
    let mut controller_online = false;
    let mut client_name = String::new();
    let mut nodes = Vec::new();
    let mut active_node = String::new();

    // 0. 优先复用当前已知可用的控制器连接 (Fast-Path: 毫秒级极速响应)
    let cached_controller = {
        let lock = ACTIVE_CONTROLLER.lock().unwrap();
        lock.clone()
    };
    if let Some(ref channel) = cached_controller {
        if let Ok((status, body)) = request_controller_channel(channel, "GET", "/proxies", None) {
            if status == 200 {
                controller_online = true;
                client_name = match channel {
                    #[cfg(target_os = "windows")]
                    ControllerChannel::NamedPipe { .. } => "Clash Verge / Mihomo 控制器在线 (命名管道)".to_string(),
                    #[cfg(target_os = "macos")]
                    ControllerChannel::UnixSocket { .. } => "Clash Verge / Mihomo 控制器在线 (Unix Socket)".to_string(),
                    ControllerChannel::Http { port, .. } => format!("Clash 控制器在线 (HTTP 127.0.0.1:{})", port),
                };
                parse_nodes_from_json(&body, &mut nodes, &mut active_node);
            }
        }
    }

    // 1. 并发探测知识库中定义的所有代理端口 (多线程并发探测，耗时仅 ~30ms)
    let probe_ports = collect_probe_ports(&db);
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (pt, scheme, desc) in probe_ports {
            handles.push(s.spawn(move || {
                if is_local_port_open(pt, 30) {
                    Some(ProxyPortInfo {
                        port: pt,
                        url: format!("{}://127.0.0.1:{}", scheme, pt),
                        label: format!("127.0.0.1:{} ({})", pt, desc),
                        bound_group: String::new(),
                    })
                } else {
                    None
                }
            }));
        }
        for h in handles {
            if let Ok(Some(info)) = h.join() {
                ports.push(info);
            }
        }
    });

    if !sys_proxy.server.is_empty() {
        let srv_url = if sys_proxy.server.contains("://") {
            sys_proxy.server.clone()
        } else {
            format!("http://{}", sys_proxy.server)
        };
        if !ports.iter().any(|p| p.url == srv_url) {
            ports.insert(
                0,
                ProxyPortInfo {
                    port: 0,
                    url: srv_url.clone(),
                    label: format!("{} (系统当前代理端口)", sys_proxy.server),
                    bound_group: String::new(),
                },
            );
        }
    }

    let secrets = find_clash_secrets(Some(&db));

    // 2. 探测 Windows 命名管道 (若 Fast-Path 未命中)
    #[cfg(target_os = "windows")]
    if !controller_online {
        let pipes = find_named_pipe_controllers(Some(&db));
        for pipe_path in pipes {
            for sec in &secrets {
                if let Ok((status, body)) = request_named_pipe_controller(&pipe_path, "GET", "/proxies", sec, None) {
                    if status == 200 {
                        controller_online = true;
                        let matched_name = detected_clients
                            .iter()
                            .find(|c| c.is_running && c.category == "clash")
                            .map(|c| c.name.as_str())
                            .unwrap_or("Clash Verge / Mihomo");
                        client_name = format!("{} 控制器在线 (命名管道)", matched_name);
                        if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
                            *lock = Some(ControllerChannel::NamedPipe {
                                pipe_path: pipe_path.clone(),
                                secret: sec.clone(),
                            });
                        }
                        parse_nodes_from_json(&body, &mut nodes, &mut active_node);
                        log_info!("[PROXY] 成功通过命名管道连接至 {}: {}", matched_name, pipe_path);
                        break;
                    }
                }
            }
            if controller_online {
                break;
            }
        }
    }

    // 2.5 探测 macOS Unix Domain Socket (若 Fast-Path 未命中)
    #[cfg(target_os = "macos")]
    if !controller_online {
        let sockets = find_unix_socket_controllers(Some(&db));
        for sock_path in sockets {
            for sec in &secrets {
                if let Ok((status, body)) = request_unix_socket_controller(&sock_path, "GET", "/proxies", sec, None) {
                    if status == 200 {
                        controller_online = true;
                        let matched_name = detected_clients
                            .iter()
                            .find(|c| c.is_running && c.category == "clash")
                            .map(|c| c.name.as_str())
                            .unwrap_or("Clash Verge / Mihomo");
                        client_name = format!("{} 控制器在线 (Unix Socket)", matched_name);
                        if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
                            *lock = Some(ControllerChannel::UnixSocket {
                                socket_path: sock_path.clone(),
                                secret: sec.clone(),
                            });
                        }
                        parse_nodes_from_json(&body, &mut nodes, &mut active_node);
                        log_info!("[PROXY] 成功通过 Unix Socket 连接至 {}: {}", matched_name, sock_path);
                        break;
                    }
                }
            }
            if controller_online {
                break;
            }
        }
    }

    // 3. 次选探测 TCP 外部控制器端口
    if !controller_online {
        let mut ctrl_ports = Vec::new();
        for client in &db.clients {
            if let Some(ref ctrl) = client.controller {
                for p in &ctrl.default_ports {
                    if !ctrl_ports.contains(p) {
                        ctrl_ports.push(*p);
                    }
                }
            }
        }
        if ctrl_ports.is_empty() {
            ctrl_ports = vec![9097, 9090, 19090];
        }

        for cp in ctrl_ports {
            if is_local_port_open(cp, 30) {
                for sec in &secrets {
                    if let Ok((status, body)) = request_http_controller(cp, "GET", "/proxies", sec, None) {
                        if status == 200 {
                            controller_online = true;
                            let matched_name = detected_clients
                                .iter()
                                .find(|c| c.is_running && c.category == "clash")
                                .map(|c| c.name.as_str())
                                .unwrap_or("Clash");
                            client_name = format!("{} 控制器在线 (HTTP 127.0.0.1:{})", matched_name, cp);
                            if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
                                *lock = Some(ControllerChannel::Http {
                                    port: cp,
                                    secret: sec.clone(),
                                });
                            }
                            parse_nodes_from_json(&body, &mut nodes, &mut active_node);
                            log_info!("[PROXY] 成功通过 HTTP 连接至 {} 控制器: 127.0.0.1:{}", matched_name, cp);
                            break;
                        }
                    }
                }
                if controller_online {
                    break;
                }
            }
        }
    }

    // 4. 若未能通过控制器 API 获取到节点，扫描本地所有客户端配置/订阅文件 (YAML + JSON)
    if nodes.is_empty() {
        let local_nodes = scan_all_local_nodes(&db);
        if !local_nodes.is_empty() {
            log_info!("[PROXY] 成功从本地配置文件中扫描到 {} 个可用节点", local_nodes.len());
            nodes = local_nodes;
            if client_name.is_empty() {
                client_name = "本地代理订阅节点已同步".to_string();
            }
        }
    }

    // 5. 组装客户端名称
    if client_name.is_empty() {
        let running_clients: Vec<&DetectedClientInfo> = detected_clients.iter().filter(|c| c.is_running).collect();
        if !running_clients.is_empty() {
            let names: Vec<String> = running_clients.iter().map(|c| c.name.clone()).collect();
            client_name = format!("已检测到 {} 运行中 (代理端口可用)", names.join(", "));
        } else if !ports.is_empty() {
            client_name = "本地代理端口可用".to_string();
        } else if !sys_proxy.server.is_empty() {
            client_name = format!("系统代理 ({})", sys_proxy.server);
        } else {
            client_name = "未检测到本地代理客户端".to_string();
        }
    }

    ProxyEnvironment {
        client_name,
        controller_online,
        system_proxy: sys_proxy,
        ports,
        nodes,
        active_node,
        detected_clients,
    }
}

fn parse_nodes_from_json(body: &str, nodes: &mut Vec<ProxyNode>, active_node: &mut String) {
    let effective_body = if body.trim_start().starts_with('{') {
        body.to_string()
    } else {
        decode_chunked_body(body)
    };
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&effective_body) {
        if let Some(px_map) = v.get("proxies").and_then(|p| p.as_object()) {
            let leaf_types = [
                "ss", "shadowsocks", "ssr", "shadowsocksr",
                "vmess", "vless", "trojan", "hysteria", "hysteria2",
                "tuic", "wireguard", "snell", "http", "socks5", "socks",
                "anytls", "ssh",
            ];

            // 检查当前主策略组的选中节点
            for gname in &["🔰 选择节点", "GLOBAL", "Proxies", "节点选择"] {
                if let Some(gobj) = px_map.get(*gname) {
                    if let Some(now) = gobj.get("now").and_then(|n| n.as_str()) {
                        if !now.is_empty() && active_node.is_empty() {
                            *active_node = now.to_string();
                        }
                    }
                }
            }

            for (pname, pobj) in px_map {
                let ptype = pobj.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if leaf_types.contains(&ptype.to_lowercase().as_str()) && is_valid_proxy_node_name(pname, None) {
                    let delay = pobj
                        .get("history")
                        .and_then(|h| h.as_array())
                        .and_then(|arr| arr.last())
                        .and_then(|item| item.get("delay"))
                        .and_then(|d| d.as_u64())
                        .map(|d| d as u32);

                    nodes.push(ProxyNode {
                        name: pname.clone(),
                        node_type: ptype.to_string(),
                        region: classify_node_region(pname).to_string(),
                        delay,
                    });
                }
            }
        }
    }
}

/// 自动将 Clash / Mihomo 切换到指定的节点
pub fn execute_switch_clash_node_auto(node: &str) -> Result<(), String> {
    let target_node = node.trim();
    if target_node.is_empty() {
        return Ok(());
    }

    // 确保 ACTIVE_CONTROLLER 已初始化
    let channel_opt = {
        let lock = ACTIVE_CONTROLLER.lock().unwrap();
        lock.clone()
    };

    let channel = match channel_opt {
        Some(c) => c,
        None => {
            // 尝试初始化探测
            let env = probe_proxy_environment(None);
            if !env.controller_online {
                log_warn!("[PROXIES] Clash 控制器当前离线，已保留节点 [{}] 配置用于下次联动", target_node);
                return Ok(());
            }
            let lock = ACTIVE_CONTROLLER.lock().unwrap();
            match lock.clone() {
                Some(c) => c,
                None => return Ok(()),
            }
        }
    };

    // 1. 获取所有策略组，找到包含 target_node 的 Selector 策略组
    let mut candidate_groups = Vec::new();
    if let Ok((status, body)) = request_controller_channel(&channel, "GET", "/proxies", None) {
        if status == 200 {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(px_map) = v.get("proxies").and_then(|p| p.as_object()) {
                    for (gname, gobj) in px_map {
                        let gtype = gobj.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        if gtype.eq_ignore_ascii_case("Selector") {
                            if let Some(all_nodes) = gobj.get("all").and_then(|a| a.as_array()) {
                                if all_nodes.iter().any(|n| n.as_str() == Some(target_node)) {
                                    candidate_groups.push(gname.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if candidate_groups.is_empty() {
        candidate_groups = vec![
            "🔰 选择节点".to_string(),
            "GLOBAL".to_string(),
            "Proxies".to_string(),
            "节点选择".to_string(),
        ];
    }

    let mut switched = false;
    let mut last_err = String::new();

    for grp in &candidate_groups {
        let path = format!("/proxies/{}", url_encode(grp));
        let body = serde_json::json!({ "name": target_node }).to_string();

        match request_controller_channel(&channel, "PUT", &path, Some(&body)) {
            Ok((status, resp)) => {
                if status == 200 || status == 204 {
                    log_info!("[PROXIES] ✅ 成功将 Clash 策略组 [{}] 切换至目标节点: [{}]", grp, target_node);
                    switched = true;
                } else {
                    last_err = format!("HTTP {}: {}", status, resp);
                }
            }
            Err(e) => {
                last_err = e;
            }
        }
    }

    if switched {
        Ok(())
    } else {
        log_warn!("[PROXIES] 切换 Clash 节点遇到提示: {}", last_err);
        Ok(()) // 不阻塞用户继续操作，仅记录日志
    }
}

pub fn execute_switch_clash_node(
    controller_port: Option<u16>,
    secret: Option<&str>,
    group: Option<&str>,
    node: &str,
) -> Result<(), String> {
    if let (Some(port), Some(grp)) = (controller_port, group) {
        let path = format!("/proxies/{}", url_encode(grp));
        let body = serde_json::json!({ "name": node }).to_string();

        let (status, resp) = request_http_controller(
            port,
            "PUT",
            &path,
            secret.unwrap_or(""),
            Some(&body),
        )?;

        if status == 200 || status == 204 {
            Ok(())
        } else {
            Err(format!("Switch failed (HTTP {}): {}", status, resp))
        }
    } else {
        execute_switch_clash_node_auto(node)
    }
}

pub fn auto_allocate_proxy(account_type: Option<&str>) -> (String, String) {
    let env = probe_proxy_environment(account_type);
    let proxy_url = if let Some(p) = env.ports.first() {
        p.url.clone()
    } else {
        "http://127.0.0.1:8329".to_string()
    };
    // 以用户本机 Clash 实际嗅探到的订阅节点为准，绝不硬编码假节点名
    let proxy_node = if !env.active_node.is_empty() {
        env.active_node.clone()
    } else if let Some(node) = env.nodes.first() {
        node.name.clone()
    } else {
        String::new()
    };
    (proxy_url, proxy_node)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_url_encode() {
        assert_eq!(url_encode("GLOBAL"), "GLOBAL");
        assert_eq!(url_encode("节点选择"), "%E8%8A%82%E7%82%B9%E9%80%89%E6%8B%A9");
        assert_eq!(url_encode("Proxy 01"), "Proxy%2001");
    }

    #[test]
    fn test_decode_chunked_body() {
        let chunked = "5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n";
        assert_eq!(decode_chunked_body(chunked), "hello world");

        let plain = "{\"status\":\"ok\"}";
        assert_eq!(decode_chunked_body(plain), "{\"status\":\"ok\"}");
    }

    #[test]
    fn test_probe_benchmark() {
        use std::time::Instant;
        let start = Instant::now();

        let env = probe_proxy_environment(None);
        let elapsed = start.elapsed();
        println!("probe_proxy_environment finished in {:?}, nodes={}, clients={:?}", elapsed, env.nodes.len(), env.detected_clients.len());

        // 探测全链路耗时必须控制在 1 秒以内 (实际应为毫秒级)，确保彻底杜绝卡顿
        assert!(elapsed < std::time::Duration::from_millis(1000));
    }

    #[test]
    fn test_proxy_database_loading() {
        let db = load_proxy_database();
        assert!(!db.clients.is_empty(), "Proxy database should load embedded signatures");
        assert!(db.clients.len() >= 10, "Should have at least 10 client signatures");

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
            assert!(!path_str.contains("%APPDATA%"), "Template variable should be resolved");
        }
        #[cfg(not(target_os = "windows"))]
        {
            let resolved = resolve_path_template("%HOME%/.config/clash-verge");
            assert!(resolved.is_some());
            let path_str = resolved.unwrap().to_string_lossy().to_string();
            assert!(!path_str.contains("%HOME%"), "Template variable should be resolved");
        }

        let unknown = resolve_path_template("%NONEXISTENT_VAR_XYZ%/folder");
        assert!(unknown.is_none(), "Unresolved variable should return None");
    }

    #[test]
    fn test_get_running_process_names() {
        #[allow(unused_variables)]
        let procs = get_running_process_names();
        #[cfg(target_os = "windows")]
        {
            assert!(!procs.is_empty(), "On Windows, running processes should be detected");
            let has_system_or_cargo = procs.iter().any(|p| {
                let low = p.to_lowercase();
                low.contains("cargo") || low.contains("explorer") || low.contains("system") || low.ends_with(".exe")
            });
            assert!(has_system_or_cargo, "Should detect standard processes");
        }
    }

    #[test]
    fn test_detect_clients_simulation() {
        let db = load_proxy_database();
        let sim_procs = vec![
            "clash-verge.exe".to_string(),
            "verge-mihomo.exe".to_string(),
            "chrome.exe".to_string(),
        ];
        let lower_procs: HashSet<String> = sim_procs.iter().map(|p| p.to_lowercase()).collect();

        let mut matched_clients = Vec::new();
        for client in &db.clients {
            let matched: Vec<String> = client.processes.iter().filter(|p| lower_procs.contains(&p.to_lowercase())).cloned().collect();
            if !matched.is_empty() {
                matched_clients.push((client.id.clone(), matched));
            }
        }

        assert!(matched_clients.iter().any(|(id, _)| id == "clash-verge-rev"));
    }

    #[test]
    fn test_parse_nodes_from_json_content() {
        let v2ray_json = serde_json::json!({
            "profileItem": [
                {
                    "remarks": "🇸🇬 新加坡 01 节点",
                    "server": "1.2.3.4",
                    "port": 443,
                    "protocol": "vmess"
                },
                {
                    "remarks": "US - Premium Line",
                    "address": "5.6.7.8",
                    "port": 8443,
                    "type": "vless"
                },
                {
                    "remarks": "Traffic: 50GB / 100GB",
                    "server": "9.9.9.9"
                }
            ]
        });

        let mut nodes = Vec::new();
        let mut seen = HashSet::new();
        extract_nodes_from_json_val(&v2ray_json, &mut nodes, &mut seen);

        assert_eq!(nodes.len(), 2, "Should extract valid nodes and skip invalid pattern Traffic");
        assert_eq!(nodes[0].name, "🇸🇬 新加坡 01 节点");
        assert_eq!(nodes[0].region, "🇸🇬 新加坡");
        assert_eq!(nodes[1].name, "US - Premium Line");
        assert_eq!(nodes[1].region, "🇺🇸 美国");
    }

    #[test]
    fn test_resolve_path_template_home_expansion() {
        let p = resolve_path_template("~/Library/Application Support/clash");
        assert!(p.is_some());
        let path = p.unwrap();
        assert!(!path.to_string_lossy().starts_with("~"));
        assert!(path.to_string_lossy().contains("Library"));
    }

    #[test]
    fn test_clashx_and_verge_unix_sockets_in_database() {
        let db = load_proxy_database();
        let clashx = db.clients.iter().find(|c| c.id == "clashx");
        assert!(clashx.is_some(), "ClashX signature should exist in proxy_db.json");
        let cx = clashx.unwrap();
        assert!(cx.processes.contains(&"ClashX".to_string()));

        let verge = db.clients.iter().find(|c| c.id == "clash-verge-rev");
        assert!(verge.is_some());
        let vr = verge.unwrap();
        assert!(vr.unix_sockets.contains(&"/tmp/verge-mihomo.sock".to_string()));
    }
}

