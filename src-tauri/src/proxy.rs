use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
use serde::{Deserialize, Serialize};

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

pub const COMMON_GROUP_NAMES: [&str; 29] = [
    "GLOBAL",
    "Proxies",
    "Proxy",
    "节点选择",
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyEnvironment {
    pub client_name: String,
    pub controller_online: bool,
    pub system_proxy: SystemProxyInfo,
    pub ports: Vec<ProxyPortInfo>,
    pub nodes: Vec<ProxyNode>,
    pub active_node: String,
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

pub fn classify_node_region(name: &str) -> &'static str {
    let low = name.to_lowercase();

    if low.contains("singapore") || low.contains("新加坡") || low.contains("狮城") || name.contains("🇸🇬") || low.contains("sg") {
        return "🇸🇬 新加坡 (SG)";
    }
    if low.contains("united states") || low.contains("america") || low.contains("美国") || low.contains("洛杉矶") || low.contains("圣何塞") || low.contains("西雅图") || low.contains("硅谷") || name.contains("🇺🇸") || low.contains("us") {
        return "🇺🇸 美国 (US)";
    }
    if low.contains("japan") || low.contains("tokyo") || low.contains("osaka") || low.contains("日本") || low.contains("东京") || low.contains("大阪") || name.contains("🇯🇵") || low.contains("jp") {
        return "🇯🇵 日本 (JP)";
    }
    if low.contains("taiwan") || low.contains("taipei") || low.contains("台湾") || low.contains("台北") || low.contains("新北") || name.contains("🇹🇼") || name.contains("🇨🇳") || low.contains("tw") {
        return "🇨🇳 台湾 (TW)";
    }
    if low.contains("hong kong") || low.contains("hongkong") || low.contains("香港") || name.contains("🇭🇰") || low.contains("hk") {
        return "🇭🇰 香港 (HK)";
    }
    if low.contains("korea") || low.contains("seoul") || low.contains("韩国") || low.contains("首尔") || name.contains("🇰🇷") || low.contains("kr") {
        return "🇰🇷 韩国 (KR)";
    }

    "🌍 其他地区"
}

pub fn is_local_port_open(port: u16, timeout_ms: u64) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
}

pub fn get_system_proxy() -> SystemProxyInfo {
    #[cfg(target_os = "windows")]
    {
        // Check Windows environment variables first
        for var in &["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
            if let Ok(val) = std::env::var(var) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    let cleaned = trimmed.trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/');
                    return SystemProxyInfo {
                        enabled: true,
                        server: cleaned.to_string(),
                    };
                }
            }
        }
    }

    SystemProxyInfo {
        enabled: false,
        server: String::new(),
    }
}

pub fn request_http_controller(
    port: u16,
    method: &str,
    path: &str,
    secret: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1500))
        .map_err(|e| format!("Connection error: {}", e))?;
    
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(2000)));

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

    let resp_str = String::from_utf8_lossy(&response).to_string();
    let mut parts = resp_str.splitn(2, "\r\n\r\n");
    let header_part = parts.next().unwrap_or("");
    let body_part = parts.next().unwrap_or("").to_string();

    let status_code = header_part
        .lines()
        .next()
        .and_then(|line| {
            let mut words = line.split_whitespace();
            words.next(); // HTTP/1.1
            words.next().and_then(|c| c.parse::<u16>().ok())
        })
        .unwrap_or(0);

    Ok((status_code, body_part))
}

pub fn execute_switch_clash_node(
    controller_port: u16,
    secret: Option<&str>,
    group: &str,
    node: &str,
) -> Result<(), String> {
    let path = format!("/proxies/{}", url_encode(group));
    let body = serde_json::json!({ "name": node }).to_string();

    let (status, resp) = request_http_controller(
        controller_port,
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
}

fn url_encode(input: &str) -> String {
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
    let sys_proxy = get_system_proxy();
    let mut ports = Vec::new();

    // 1. Probe common local proxy ports
    let probe_ports = [
        (7890, "http", "Clash / Mihomo 默认混合端口"),
        (7897, "http", "Clash Verge / Meta 默认端口"),
        (17898, "http", "Clash Verge 混合端口"),
        (10809, "http", "v2rayN 默认 HTTP 端口"),
        (10808, "socks5", "v2rayN 默认 SOCKS5 端口"),
        (2080, "http", "Nekoray / Sing-box 默认端口"),
        (1080, "socks5", "Shadowsocks 默认 SOCKS5 端口"),
    ];

    for (pt, scheme, desc) in probe_ports {
        if is_local_port_open(pt, 60) {
            ports.push(ProxyPortInfo {
                port: pt,
                url: format!("{}://127.0.0.1:{}", scheme, pt),
                label: format!("127.0.0.1:{} ({})", pt, desc),
                bound_group: String::new(),
            });
        }
    }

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

    // 2. Discover Clash / Mihomo external controller on standard ports (9090, 9097, 19090)
    let ctrl_ports = [9090, 9097, 19090];
    let mut controller_online = false;
    let mut found_ctrl_port = 0;
    let mut nodes = Vec::new();
    let active_node = String::new();

    for cp in ctrl_ports {
        if is_local_port_open(cp, 60) {
            if let Ok((status, body)) = request_http_controller(cp, "GET", "/proxies", "", None) {
                if status == 200 {
                    controller_online = true;
                    found_ctrl_port = cp;
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
                        if let Some(px_map) = v.get("proxies").and_then(|p| p.as_object()) {
                            let leaf_types = [
                                "ss", "ssr", "vmess", "vless", "trojan", "hysteria", "hysteria2",
                                "tuic", "wireguard", "snell", "http", "socks5", "anytls", "ssh",
                            ];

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
                    break;
                }
            }
        }
    }

    let _ = found_ctrl_port;
    let client_name = if controller_online {
        "Clash / Mihomo 控制器在线".to_string()
    } else if !ports.is_empty() {
        "本地代理端口可用".to_string()
    } else if !sys_proxy.server.is_empty() {
        format!("系统代理 ({})", sys_proxy.server)
    } else {
        "未检测到本地代理客户端".to_string()
    };

    ProxyEnvironment {
        client_name,
        controller_online,
        system_proxy: sys_proxy,
        ports,
        nodes,
        active_node,
    }
}

pub fn auto_allocate_proxy(account_type: Option<&str>) -> (String, String) {
    let env = probe_proxy_environment(account_type);
    let proxy_url = if let Some(p) = env.ports.first() {
        p.url.clone()
    } else {
        "http://127.0.0.1:8329".to_string()
    };
    let proxy_node = if let Some(node) = env.nodes.first() {
        node.name.clone()
    } else {
        "自动分配海外专线节点".to_string()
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
    }

    #[test]
    fn test_classify_node_region() {
        assert_eq!(classify_node_region("🇸🇬 Singapore | 01"), "🇸🇬 新加坡 (SG)");
        assert_eq!(classify_node_region("US - Los Angeles 01"), "🇺🇸 美国 (US)");
        assert_eq!(classify_node_region("Tokyo 02"), "🇯🇵 日本 (JP)");
        assert_eq!(classify_node_region("台北 01"), "🇨🇳 台湾 (TW)");
        assert_eq!(classify_node_region("HK - Premium 01"), "🇭🇰 香港 (HK)");
        assert_eq!(classify_node_region("Seoul 01"), "🇰🇷 韩国 (KR)");
        assert_eq!(classify_node_region("London 01"), "🌍 其他地区");
    }

    #[test]
    fn test_url_encode() {
        assert_eq!(url_encode("GLOBAL"), "GLOBAL");
        assert_eq!(url_encode("节点选择"), "%E8%8A%82%E7%82%B9%E9%80%89%E6%8B%A9");
        assert_eq!(url_encode("Proxy 01"), "Proxy%2001");
    }
}
