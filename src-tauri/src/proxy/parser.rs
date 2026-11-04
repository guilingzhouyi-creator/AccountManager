//! Module: Proxy Subsystem Local Profile & Subscription Node Parser
//! File Path: src-tauri/src/proxy/parser.rs
//! Architecture Role: Static Configuration Analysis & Node List Extractor
//! Dependencies & Triggers:
//!   - Reads local filesystem YAML and JSON configuration/profiles from disk.
//!   - Interrogates active controller JSON payloads from `/proxies` endpoints.
//! Responsibilities:
//!   - Parse Clash and Mihomo YAML proxy definitions.
//!   - Extract subscription node metadata from v2rayN and Sing-box JSON dumps.
//!   - Deduplicate and normalize node titles with region classifications.
//! Exit Semantics & Design Rationale:
//!   - Lenient parsing skipping malformed lines without aborting the discovery scan.
//!   - Agent Quick Reference:
//!     - Primary functions: `scan_all_local_nodes()`, `parse_nodes_from_yaml_file()`

use std::collections::HashSet;
use std::path::Path;
use super::controller::decode_chunked_body;
use super::types::{
    classify_node_region, is_valid_proxy_node_name, load_proxy_database, resolve_path_template,
    ProxyDatabase, ProxyNode,
};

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

pub fn extract_nodes_from_json_val(val: &serde_json::Value, nodes: &mut Vec<ProxyNode>, seen: &mut HashSet<String>) {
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

pub fn scan_local_clash_nodes() -> Vec<ProxyNode> {
    let db = load_proxy_database();
    scan_all_local_nodes(&db)
}

pub fn parse_nodes_from_json(body: &str, nodes: &mut Vec<ProxyNode>, active_node: &mut String) {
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
                        .and_then(|d| u32::try_from(d).ok());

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

#[cfg(test)]
mod tests {
    use super::*;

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
}

