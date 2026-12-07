//! Module: Proxy Subsystem Local Profile & Subscription Node Parser
//! File Path: src-tauri/src/proxy/parser.rs
//! Architecture Role: Static Configuration Analysis & Node List Extractor
//! Dependencies & Triggers:
//!   - Reads local filesystem YAML and JSON configuration/profiles from disk.
//!   - Interrogates active controller JSON payloads from `/proxies` endpoints.
//!
//! Responsibilities:
//!   - Parse Clash and Mihomo YAML proxy definitions.
//!   - Extract subscription node metadata from v2rayN and Sing-box JSON dumps.
//!   - Deduplicate and normalize node titles with region classifications.
//!
//! Exit Semantics & Design Rationale:
//!   - Lenient parsing skipping malformed lines without aborting the discovery scan.
//!   - Agent Quick Reference:
//!     - Primary functions: `scan_all_local_nodes()`, `parse_nodes_from_yaml_file()`

use super::controller::decode_chunked_body;
use super::types::{
    classify_node_region, is_builtin_clash_policy, is_valid_proxy_node_name, load_proxy_database,
    resolve_path_template, ProxyDatabase, ProxyNode,
};
use std::collections::HashSet;
use std::path::Path;

fn extract_inline_yaml_field(obj_body: &str, key: &str) -> Option<String> {
    let trimmed = obj_body.trim();
    for seg in trimmed.split(',') {
        let s = seg.trim();
        if let Some((k, v)) = s.split_once(':') {
            let clean_k = k.trim().trim_matches(|c| c == '\'' || c == '"');
            if clean_k.eq_ignore_ascii_case(key) {
                let clean_v = v.trim().trim_matches(|c| c == '\'' || c == '"').to_string();
                if !clean_v.is_empty() {
                    return Some(clean_v);
                }
            }
        }
    }
    None
}

pub fn parse_nodes_from_yaml_file(path: &Path) -> Vec<ProxyNode> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_nodes_from_yaml_str(&content)
}

pub fn parse_nodes_from_yaml_str(content: &str) -> Vec<ProxyNode> {
    let mut nodes = Vec::new();
    let mut in_proxies = false;
    let mut curr_name = String::new();
    let mut curr_type = String::new();

    let flush_current = |name: &mut String, ntype: &mut String, out: &mut Vec<ProxyNode>| {
        if !name.is_empty() && is_valid_proxy_node_name(name, None) {
            out.push(ProxyNode {
                name: name.clone(),
                node_type: if ntype.is_empty() {
                    "ss".into()
                } else {
                    ntype.clone()
                },
                region: classify_node_region(name).to_string(),
                delay: None,
            });
        }
        name.clear();
        ntype.clear();
    };

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("proxies:") {
            in_proxies = true;
            continue;
        }
        if in_proxies && !line.starts_with(' ') && !line.starts_with('\t') && !line.starts_with('-')
        {
            break;
        }
        if !in_proxies {
            continue;
        }

        // 支持现代 Clash/Mihomo 单行流式映射格式: - { name: "...", type: vless, ... }
        if let Some(flow_start) = trimmed.find('{') {
            if let Some(flow_end) = trimmed.rfind('}') {
                if flow_end > flow_start {
                    flush_current(&mut curr_name, &mut curr_type, &mut nodes);
                    let flow_inner = &trimmed[flow_start + 1..flow_end];
                    if let Some(name) = extract_inline_yaml_field(flow_inner, "name") {
                        if is_valid_proxy_node_name(&name, None) {
                            let ntype = extract_inline_yaml_field(flow_inner, "type")
                                .unwrap_or_else(|| "ss".to_string());
                            nodes.push(ProxyNode {
                                region: classify_node_region(&name).to_string(),
                                name,
                                node_type: ntype,
                                delay: None,
                            });
                        }
                    }
                    continue;
                }
            }
        }

        if trimmed.starts_with("- name:") || trimmed.starts_with("name:") {
            flush_current(&mut curr_name, &mut curr_type, &mut nodes);
            curr_name = trimmed
                .trim_start_matches("- name:")
                .trim_start_matches("name:")
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_string();
            curr_type = "ss".to_string();
        } else if let Some(type_raw) = trimmed.strip_prefix("type:") {
            curr_type = type_raw
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_string();
        }
    }
    flush_current(&mut curr_name, &mut curr_type, &mut nodes);
    nodes
}

pub fn extract_nodes_from_json_val(
    val: &serde_json::Value,
    nodes: &mut Vec<ProxyNode>,
    seen: &mut HashSet<String>,
) {
    match val {
        serde_json::Value::Object(map) => {
            let remark_opt = map
                .get("remarks")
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
                if has_server_attrs
                    && is_valid_proxy_node_name(name, None)
                    && seen.insert(name.to_string())
                {
                    let node_type = map
                        .get("protocol")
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
    scan_local_nodes_prioritized(db, None)
}

fn scan_client_config_nodes(
    client: &super::types::ProxyClientSignature,
    nodes: &mut Vec<ProxyNode>,
    seen: &mut HashSet<String>,
) {
    for dir_tmpl in &client.config_dirs {
        let Some(dir_path) = resolve_path_template(dir_tmpl) else {
            continue;
        };
        if !dir_path.exists() {
            continue;
        }

        for cfg_file in &client.config_files {
            let full_path = dir_path.join(cfg_file);
            if full_path.is_file() {
                let ext = full_path.extension().and_then(|e| e.to_str()).unwrap_or("");
                if ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml") {
                    for n in parse_nodes_from_yaml_file(&full_path) {
                        if seen.insert(n.name.clone()) {
                            nodes.push(n);
                        }
                    }
                } else if ext.eq_ignore_ascii_case("json") {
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
                    // Prioritize newest-modified subscription file first so active/refreshed subscription leads
                    let mut profile_files: Vec<(std::time::SystemTime, std::path::PathBuf)> =
                        entries
                            .flatten()
                            .filter_map(|e| {
                                let p = e.path();
                                if !p.is_file() {
                                    return None;
                                }
                                let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("");
                                if !ext.eq_ignore_ascii_case("yaml")
                                    && !ext.eq_ignore_ascii_case("yml")
                                    && !ext.eq_ignore_ascii_case("json")
                                {
                                    return None;
                                }
                                let mtime = e
                                    .metadata()
                                    .and_then(|m| m.modified())
                                    .unwrap_or(std::time::UNIX_EPOCH);
                                Some((mtime, p))
                            })
                            .collect();
                    profile_files.sort_by_key(|item| std::cmp::Reverse(item.0));

                    for (_, p) in profile_files {
                        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                        if ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml") {
                            for n in parse_nodes_from_yaml_file(&p) {
                                if seen.insert(n.name.clone()) {
                                    nodes.push(n);
                                }
                            }
                        } else if ext.eq_ignore_ascii_case("json") {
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

pub fn scan_local_nodes_prioritized(
    db: &ProxyDatabase,
    running_client_ids: Option<&HashSet<String>>,
) -> Vec<ProxyNode> {
    let mut nodes = Vec::new();
    let mut seen = HashSet::new();

    if let Some(running) = running_client_ids {
        if !running.is_empty() {
            for client in &db.clients {
                if running.contains(&client.id) {
                    scan_client_config_nodes(client, &mut nodes, &mut seen);
                }
            }
            if !nodes.is_empty() {
                return nodes;
            }
        }
    }

    for client in &db.clients {
        scan_client_config_nodes(client, &mut nodes, &mut seen);
    }

    nodes
}

pub fn scan_local_clash_nodes() -> Vec<ProxyNode> {
    let db = load_proxy_database();
    scan_all_local_nodes(&db)
}

const LEAF_PROXY_TYPES: [&str; 17] = [
    "ss",
    "shadowsocks",
    "ssr",
    "shadowsocksr",
    "vmess",
    "vless",
    "trojan",
    "hysteria",
    "hysteria2",
    "tuic",
    "wireguard",
    "snell",
    "http",
    "socks5",
    "socks",
    "anytls",
    "ssh",
];

const PRIORITY_SELECTOR_GROUPS: [&str; 9] = [
    "🔰 选择节点",
    "🚀 节点选择",
    "🔰 节点选择",
    "节点选择",
    "Proxies",
    "PROXY",
    "Proxy",
    "Select",
    "GLOBAL",
];

fn is_group_proxy_type(ptype: &str) -> bool {
    matches!(
        ptype.to_ascii_lowercase().as_str(),
        "selector" | "urltest" | "fallback" | "loadbalance"
    )
}

fn find_group_key_ci<'a>(
    px_map: &'a serde_json::Map<String, serde_json::Value>,
    target: &str,
) -> Option<&'a str> {
    if px_map.contains_key(target) {
        return px_map.get_key_value(target).map(|(k, _)| k.as_str());
    }
    px_map
        .keys()
        .find(|k| k.eq_ignore_ascii_case(target))
        .map(|k| k.as_str())
}

fn resolve_active_leaf_node(
    px_map: &serde_json::Map<String, serde_json::Value>,
    group_name: &str,
    depth: u8,
) -> Option<String> {
    if depth > 6 {
        return None;
    }
    let gobj = px_map.get(group_name)?;
    let now = gobj.get("now").and_then(|n| n.as_str())?.trim();
    if now.is_empty() || is_builtin_clash_policy(now) {
        return None;
    }

    if let Some(target_obj) = px_map.get(now) {
        let target_type = target_obj
            .get("type")
            .and_then(|t| t.as_str())
            .unwrap_or("");
        if is_group_proxy_type(target_type) {
            return resolve_active_leaf_node(px_map, now, depth + 1);
        }
        if LEAF_PROXY_TYPES.contains(&target_type.to_ascii_lowercase().as_str())
            && is_valid_proxy_node_name(now, None)
        {
            return Some(now.to_string());
        }
        return None;
    }

    if is_valid_proxy_node_name(now, None) {
        Some(now.to_string())
    } else {
        None
    }
}

pub fn parse_nodes_from_json(body: &str, nodes: &mut Vec<ProxyNode>, active_node: &mut String) {
    parse_nodes_from_json_with_mode(body, None, nodes, active_node);
}

pub fn parse_nodes_from_json_with_mode(
    body: &str,
    mode: Option<&str>,
    nodes: &mut Vec<ProxyNode>,
    active_node: &mut String,
) {
    let effective_body = if body.trim_start().starts_with('{') {
        body.to_string()
    } else {
        decode_chunked_body(body)
    };
    let normalized_mode = mode.unwrap_or("").trim().to_ascii_lowercase();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&effective_body) {
        if let Some(px_map) = v.get("proxies").and_then(|p| p.as_object()) {
            if active_node.is_empty() && normalized_mode != "direct" {
                if normalized_mode == "global" {
                    if let Some(global_key) = find_group_key_ci(px_map, "GLOBAL") {
                        if let Some(leaf) = resolve_active_leaf_node(px_map, global_key, 0) {
                            *active_node = leaf;
                        }
                    }
                }
                if active_node.is_empty() {
                    for gname in PRIORITY_SELECTOR_GROUPS {
                        if let Some(actual_key) = find_group_key_ci(px_map, gname) {
                            if let Some(leaf) = resolve_active_leaf_node(px_map, actual_key, 0) {
                                *active_node = leaf;
                                break;
                            }
                        }
                    }
                }
                if active_node.is_empty() {
                    let mut group_keys: Vec<&str> = px_map
                        .iter()
                        .filter(|(k, obj)| {
                            !k.eq_ignore_ascii_case("GLOBAL")
                                && obj
                                    .get("type")
                                    .and_then(|t| t.as_str())
                                    .map(is_group_proxy_type)
                                    .unwrap_or(false)
                        })
                        .map(|(k, _)| k.as_str())
                        .collect();
                    group_keys.sort_unstable();
                    for gname in group_keys {
                        if let Some(leaf) = resolve_active_leaf_node(px_map, gname, 0) {
                            *active_node = leaf;
                            break;
                        }
                    }
                }
            }

            for (pname, pobj) in px_map {
                let ptype = pobj.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if LEAF_PROXY_TYPES.contains(&ptype.to_lowercase().as_str())
                    && is_valid_proxy_node_name(pname, None)
                {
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

        assert_eq!(
            nodes.len(),
            2,
            "Should extract valid nodes and skip invalid pattern Traffic"
        );
        assert_eq!(nodes[0].name, "🇸🇬 新加坡 01 节点");
        assert_eq!(nodes[0].region, "🇸🇬 新加坡");
        assert_eq!(nodes[1].name, "US - Premium Line");
        assert_eq!(nodes[1].region, "🇺🇸 美国");
    }

    #[test]
    fn test_parse_clash_active_node_skips_direct_and_resolves_proxy_group() {
        let clash_payload = serde_json::json!({
            "proxies": {
                "GLOBAL": {
                    "type": "Selector",
                    "now": "DIRECT",
                    "all": ["DIRECT", "REJECT", "qq", "lisa-vision", "PROXY"]
                },
                "PROXY": {
                    "type": "Selector",
                    "now": "qq",
                    "all": ["qq", "lisa-vision", "DIRECT"]
                },
                "qq": { "type": "Hysteria2", "history": [{ "delay": 195 }] },
                "lisa-vision": { "type": "Vless", "history": [] },
                "DIRECT": { "type": "Direct" }
            }
        })
        .to_string();

        let mut nodes = Vec::new();
        let mut active_node = String::new();
        parse_nodes_from_json(&clash_payload, &mut nodes, &mut active_node);

        assert_eq!(active_node, "qq");
        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn test_parse_clash_active_node_resolves_nested_groups_and_rejects_all_direct() {
        let nested_payload = serde_json::json!({
            "proxies": {
                "GLOBAL": {
                    "type": "Selector",
                    "now": "AutoUS",
                    "all": ["DIRECT", "AutoUS"]
                },
                "AutoUS": {
                    "type": "URLTest",
                    "now": "lisa-vision",
                    "all": ["lisa-vision"]
                },
                "lisa-vision": { "type": "Vless", "history": [] },
                "DIRECT": { "type": "Direct" }
            }
        })
        .to_string();

        let mut nodes = Vec::new();
        let mut active_node = String::new();
        parse_nodes_from_json(&nested_payload, &mut nodes, &mut active_node);
        assert_eq!(active_node, "lisa-vision");

        let all_direct_payload = serde_json::json!({
            "proxies": {
                "GLOBAL": { "type": "Selector", "now": "DIRECT", "all": ["DIRECT"] },
                "PROXY": { "type": "Selector", "now": "DIRECT", "all": ["DIRECT", "qq"] },
                "qq": { "type": "Hysteria2", "history": [] },
                "DIRECT": { "type": "Direct" }
            }
        })
        .to_string();

        let mut nodes2 = Vec::new();
        let mut active2 = String::new();
        parse_nodes_from_json(&all_direct_payload, &mut nodes2, &mut active2);
        assert!(
            active2.is_empty(),
            "Must never report DIRECT as active proxy node"
        );
        assert_eq!(nodes2.len(), 1);
    }

    #[test]
    fn test_parse_nodes_from_yaml_inline_flow_and_multiline() {
        let yaml = r#"
mixed-port: 8329
proxies:
  - { name: "🇭🇰 HK-Flow-01", type: vless, server: 1.1.1.1, port: 443 }
  - name: "🇺🇸 US-Multiline-02"
    type: hysteria2
    server: 2.2.2.2
  - { name: "DIRECT", type: direct }
rules:
  - MATCH,DIRECT
"#;
        let nodes = parse_nodes_from_yaml_str(yaml);
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0].name, "🇭🇰 HK-Flow-01");
        assert_eq!(nodes[0].node_type, "vless");
        assert_eq!(nodes[0].region, "🇭🇰 香港");
        assert_eq!(nodes[1].name, "🇺🇸 US-Multiline-02");
        assert_eq!(nodes[1].node_type, "hysteria2");
        assert_eq!(nodes[1].region, "🇺🇸 美国");
    }

    #[test]
    fn test_parse_nodes_with_live_mode() {
        let payload = serde_json::json!({
            "proxies": {
                "GLOBAL": { "type": "Selector", "now": "lisa-vision", "all": ["DIRECT", "qq", "lisa-vision"] },
                "PROXY": { "type": "Selector", "now": "qq", "all": ["qq", "lisa-vision", "DIRECT"] },
                "qq": { "type": "Hysteria2", "history": [] },
                "lisa-vision": { "type": "Vless", "history": [] }
            }
        })
        .to_string();

        let (mut n_global, mut a_global) = (Vec::new(), String::new());
        parse_nodes_from_json_with_mode(&payload, Some("global"), &mut n_global, &mut a_global);
        assert_eq!(a_global, "lisa-vision");

        let (mut n_rule, mut a_rule) = (Vec::new(), String::new());
        parse_nodes_from_json_with_mode(&payload, Some("rule"), &mut n_rule, &mut a_rule);
        assert_eq!(a_rule, "qq");

        let (mut n_direct, mut a_direct) = (Vec::new(), String::new());
        parse_nodes_from_json_with_mode(&payload, Some("direct"), &mut n_direct, &mut a_direct);
        assert!(a_direct.is_empty());
    }
}
