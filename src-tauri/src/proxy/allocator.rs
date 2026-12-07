//! Module: Proxy Subsystem Environment Prober & Egress Allocator
//! File Path: src-tauri/src/proxy/allocator.rs
//! Architecture Role: Environment Aggregator & Node Matchmaker
//! Dependencies & Triggers:
//!   - Combines discovery, controller, and parser to produce unified environment state.
//!   - Triggered when launching accounts, configuring proxy settings, or polling health.
//!
//! Responsibilities:
//!   - Concurrently probe candidate TCP ports, named pipes, and Unix sockets.
//!   - Determine active egress proxy URL and associated node names for accounts.
//!   - Fall back to standard local ports if no running client is detected.
//!
//! Exit Semantics & Design Rationale:
//!   - Guaranteed completion within 1 second using fast-path caching and thread pools.
//!   - Agent Quick Reference:
//!     - Primary functions: `probe_proxy_environment()`, `auto_allocate_proxy()`

use super::controller::{
    fetch_controller_runtime_config, find_clash_secrets, invalidate_active_controller,
    request_controller_channel, request_http_controller,
};
use super::discovery::{
    collect_probe_ports_prioritized, get_system_proxy, harvest_runtime_proxy_hints_prioritized,
    is_local_port_open, parse_loopback_port, parse_proxy_port, sniff_clients,
};
use super::parser::{parse_nodes_from_json_with_mode, scan_local_nodes_prioritized};
use super::types::{
    is_builtin_clash_policy, is_valid_proxy_node_name, load_proxy_database, ControllerChannel,
    DetectedClientInfo, ProxyEnvironment, ProxyPortInfo, ACTIVE_CONTROLLER,
};
use crate::log_info;
use std::collections::HashSet;

#[cfg(target_os = "windows")]
use super::controller::{find_named_pipe_controllers, request_named_pipe_controller};
#[cfg(target_os = "macos")]
use super::controller::{find_unix_socket_controllers, request_unix_socket_controller};

fn prepend_runtime_port(ports: &mut Vec<ProxyPortInfo>, port: u16, scheme: &str, label: String) {
    if port == 0 || !is_local_port_open(port, 30) {
        return;
    }
    let url = format!("{scheme}://127.0.0.1:{port}");
    if let Some(pos) = ports.iter().position(|p| p.url == url) {
        ports.remove(pos);
    }
    ports.insert(
        0,
        ProxyPortInfo {
            port,
            url,
            label,
            bound_group: String::new(),
        },
    );
}

pub fn probe_proxy_environment(_account_type: Option<&str>) -> ProxyEnvironment {
    let db = load_proxy_database();
    let detected_clients = sniff_clients(&db);
    let running_ids: HashSet<String> = detected_clients
        .iter()
        .filter(|c| c.is_running)
        .map(|c| c.id.clone())
        .collect();
    let running_filter = (!running_ids.is_empty()).then_some(&running_ids);
    let sys_proxy = get_system_proxy();
    let hints = harvest_runtime_proxy_hints_prioritized(&db, running_filter);
    let mut ports = Vec::new();
    let mut controller_online = false;
    let mut client_name = String::new();
    let mut nodes = Vec::new();
    let mut active_node = String::new();
    let mut proxies_body: Option<String> = None;

    let cached_controller = {
        let lock = ACTIVE_CONTROLLER.lock().unwrap_or_else(|e| e.into_inner());
        lock.clone()
    };
    if let Some(ref channel) = cached_controller {
        match request_controller_channel(channel, "GET", "/proxies", None) {
            Ok((200, body)) => {
                controller_online = true;
                client_name = match channel {
                    #[cfg(target_os = "windows")]
                    ControllerChannel::NamedPipe { .. } => {
                        "Clash Verge / Mihomo 控制器在线 (命名管道)".to_string()
                    }
                    #[cfg(target_os = "macos")]
                    ControllerChannel::UnixSocket { .. } => {
                        "Clash Verge / Mihomo 控制器在线 (Unix Socket)".to_string()
                    }
                    ControllerChannel::Http { port, .. } => {
                        format!("Clash 控制器在线 (HTTP 127.0.0.1:{port})")
                    }
                };
                proxies_body = Some(body);
            }
            _ => {
                // 缓存控制器通道已失活（客户端重启或端口/管道变更），立即清理以重新发现
                invalidate_active_controller();
            }
        }
    }

    let probe_ports = collect_probe_ports_prioritized(&db, running_filter);
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for (pt, scheme, desc) in probe_ports {
            handles.push(s.spawn(move || {
                if is_local_port_open(pt, 30) {
                    Some(ProxyPortInfo {
                        port: pt,
                        url: format!("{scheme}://127.0.0.1:{pt}"),
                        label: format!("127.0.0.1:{pt} ({desc})"),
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

    if sys_proxy.enabled && !sys_proxy.server.is_empty() {
        let srv_url = if sys_proxy.server.contains("://") {
            sys_proxy.server.clone()
        } else {
            format!("http://{srv}", srv = sys_proxy.server)
        };
        let loopback_alive = match parse_loopback_port(&srv_url) {
            Some(p) => is_local_port_open(p, 30),
            None => true,
        };
        if loopback_alive {
            let sys_port = parse_proxy_port(&srv_url).unwrap_or(0);
            if let Some(pos) = ports.iter().position(|p| p.url == srv_url) {
                ports.remove(pos);
            }
            ports.insert(
                0,
                ProxyPortInfo {
                    port: sys_port,
                    url: srv_url,
                    label: format!("{srv} (系统当前生效代理)", srv = sys_proxy.server),
                    bound_group: String::new(),
                },
            );
        }
    }

    let secrets = find_clash_secrets(Some(&db));

    #[cfg(target_os = "windows")]
    if !controller_online {
        let pipes = find_named_pipe_controllers(Some(&db));
        for pipe_path in pipes {
            for sec in &secrets {
                if let Ok((status, body)) =
                    request_named_pipe_controller(&pipe_path, "GET", "/proxies", sec, None)
                {
                    if status == 200 {
                        controller_online = true;
                        let matched_name = detected_clients
                            .iter()
                            .find(|c| c.is_running && c.category == "clash")
                            .map(|c| c.name.as_str())
                            .unwrap_or("Clash Verge / Mihomo");
                        client_name = format!("{matched_name} 控制器在线 (命名管道)");
                        if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
                            *lock = Some(ControllerChannel::NamedPipe {
                                pipe_path: pipe_path.clone(),
                                secret: sec.clone(),
                            });
                        }
                        proxies_body = Some(body);
                        log_info!("[PROXY] Connected to {matched_name} controller via NamedPipe: {pipe_path}");
                        break;
                    }
                }
            }
            if controller_online {
                break;
            }
        }
    }

    #[cfg(target_os = "macos")]
    if !controller_online {
        let sockets = find_unix_socket_controllers(Some(&db));
        for sock_path in sockets {
            for sec in &secrets {
                if let Ok((status, body)) =
                    request_unix_socket_controller(&sock_path, "GET", "/proxies", sec, None)
                {
                    if status == 200 {
                        controller_online = true;
                        let matched_name = detected_clients
                            .iter()
                            .find(|c| c.is_running && c.category == "clash")
                            .map(|c| c.name.as_str())
                            .unwrap_or("Clash Verge / Mihomo");
                        client_name = format!("{matched_name} 控制器在线 (Unix Socket)");
                        if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
                            *lock = Some(ControllerChannel::UnixSocket {
                                socket_path: sock_path.clone(),
                                secret: sec.clone(),
                            });
                        }
                        proxies_body = Some(body);
                        log_info!(
                            "[PROXY] Connected to {matched_name} controller via UnixSocket: {sock_path}"
                        );
                        break;
                    }
                }
            }
            if controller_online {
                break;
            }
        }
    }

    if !controller_online {
        let mut ctrl_ports = hints.controller_ports;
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
                    if let Ok((status, body)) =
                        request_http_controller(cp, "GET", "/proxies", sec, None)
                    {
                        if status == 200 {
                            controller_online = true;
                            let matched_name = detected_clients
                                .iter()
                                .find(|c| c.is_running && c.category == "clash")
                                .map(|c| c.name.as_str())
                                .unwrap_or("Clash");
                            client_name =
                                format!("{matched_name} 控制器在线 (HTTP 127.0.0.1:{cp})");
                            if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
                                *lock = Some(ControllerChannel::Http {
                                    port: cp,
                                    secret: sec.clone(),
                                });
                            }
                            proxies_body = Some(body);
                            log_info!("[PROXY] Connected to {matched_name} controller via HTTP: 127.0.0.1:{cp}");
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

    let runtime_cfg = if controller_online {
        let ch = ACTIVE_CONTROLLER
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        ch.as_ref().and_then(fetch_controller_runtime_config)
    } else {
        None
    };

    if let Some(ref cfg) = runtime_cfg {
        // 将控制器当前实际运行的端口置顶，兼容自定义端口与 TUN 模式无系统代理的场景
        prepend_runtime_port(
            &mut ports,
            cfg.socks_port,
            "socks5",
            format!("127.0.0.1:{} (控制器实时 SOCKS5 端口)", cfg.socks_port),
        );
        prepend_runtime_port(
            &mut ports,
            cfg.http_port,
            "http",
            format!("127.0.0.1:{} (控制器实时 HTTP 端口)", cfg.http_port),
        );
        prepend_runtime_port(
            &mut ports,
            cfg.mixed_port,
            "http",
            format!("127.0.0.1:{} (控制器实时混合端口)", cfg.mixed_port),
        );
    }

    if let Some(body) = proxies_body {
        let mode_opt = runtime_cfg.as_ref().map(|c| c.mode.as_str());
        parse_nodes_from_json_with_mode(&body, mode_opt, &mut nodes, &mut active_node);
    }

    if nodes.is_empty() {
        let local_nodes = scan_local_nodes_prioritized(&db, running_filter);
        if !local_nodes.is_empty() {
            log_info!(
                "[PROXY] Discovered {} proxy node(s) from local client configs",
                local_nodes.len()
            );
            nodes = local_nodes;
            if client_name.is_empty() {
                client_name = "本地代理订阅节点已同步".to_string();
            }
        }
    }

    if client_name.is_empty() {
        let running_clients: Vec<&DetectedClientInfo> =
            detected_clients.iter().filter(|c| c.is_running).collect();
        if !running_clients.is_empty() {
            let names: Vec<String> = running_clients.iter().map(|c| c.name.clone()).collect();
            let joined_names = names.join(", ");
            client_name = format!("已检测到 {joined_names} 运行中 (代理端口可用)");
        } else if !ports.is_empty() {
            client_name = "本地代理端口可用".to_string();
        } else if !sys_proxy.server.is_empty() {
            let srv = &sys_proxy.server;
            client_name = format!("系统代理 ({srv})");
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

pub fn is_proxy_url_reachable(proxy_url: &str) -> bool {
    let trimmed = proxy_url.trim();
    if trimmed.is_empty() {
        return true;
    }
    match parse_loopback_port(trimmed) {
        Some(port) => is_local_port_open(port, 30),
        None => true,
    }
}

pub fn auto_allocate_proxy(account_type: Option<&str>) -> (String, String) {
    let env = probe_proxy_environment(account_type);
    let proxy_url = if let Some(p) = env.ports.first() {
        p.url.clone()
    } else if env.system_proxy.enabled && !env.system_proxy.server.is_empty() {
        let srv_url = if env.system_proxy.server.contains("://") {
            env.system_proxy.server.clone()
        } else {
            format!("http://{}", env.system_proxy.server)
        };
        if is_proxy_url_reachable(&srv_url) {
            srv_url
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    let proxy_node = if !env.active_node.is_empty()
        && !is_builtin_clash_policy(&env.active_node)
        && is_valid_proxy_node_name(&env.active_node, None)
    {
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
    fn test_probe_benchmark() {
        use std::time::Instant;
        let start = Instant::now();

        let env = probe_proxy_environment(None);
        let elapsed = start.elapsed();
        println!(
            "probe_proxy_environment finished in {:?}, nodes={}, clients={:?}",
            elapsed,
            env.nodes.len(),
            env.detected_clients.len()
        );

        assert!(elapsed < std::time::Duration::from_millis(1000));
    }

    #[test]
    fn test_is_proxy_url_reachable_handles_live_and_dead_loopback() {
        use std::net::TcpListener;

        // Direct empty string and remote non-loopback proxies pass without local socket failure
        assert!(is_proxy_url_reachable(""));
        assert!(is_proxy_url_reachable("http://10.20.30.40:8080"));

        // Live bound ephemeral port is reachable
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let live_port = listener.local_addr().unwrap().port();
        assert!(is_proxy_url_reachable(&format!(
            "http://127.0.0.1:{live_port}"
        )));

        // After closing listener, loopback port becomes unreachable dynamically
        drop(listener);
        assert!(!is_proxy_url_reachable(&format!(
            "http://127.0.0.1:{live_port}"
        )));
    }
}
