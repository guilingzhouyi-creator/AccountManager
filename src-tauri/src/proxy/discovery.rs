//! Module: Proxy Subsystem System Probe & Process Sniffer
//! File Path: src-tauri/src/proxy/discovery.rs
//! Architecture Role: Runtime Environment Discovery & System Configuration Probe
//! Dependencies & Triggers:
//!   - Interrogates operating system process table, TCP ports, and network registries.
//! Responsibilities:
//!   - Detect active proxy clients (Clash Verge, v2rayN, Sing-box) via process enumeration.
//!   - Query operating system default proxy configuration (Windows Registry / macOS scutil).
//!   - Test local loopback TCP port availability for candidate proxy egress endpoints.
//! Exit Semantics & Design Rationale:
//!   - Fails safely returning empty client lists or unproxied configuration on failure.
//!   - Agent Quick Reference:
//!     - Primary functions: `sniff_clients()`, `get_system_proxy()`, `is_local_port_open()`

use std::collections::HashSet;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
use super::types::{resolve_path_template, DetectedClientInfo, ProxyDatabase, SystemProxyInfo};

pub fn is_local_port_open(port: u16, timeout_ms: u64) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok()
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
        // SAFETY:
        // 1. CreateToolhelp32Snapshot is invoked with TH32CS_SNAPPROCESS to capture the process list.
        // 2. We verify the returned handle is not INVALID_HANDLE_VALUE (-1) and not NULL (0).
        // 3. entry is initialized with mem::zeroed, with dw_size explicitly set to sizeof(PROCESSENTRY32W).
        // 4. CloseHandle is guaranteed to be called in all paths where the snapshot handle was valid.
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

    detected.sort_by(|a, b| {
        b.is_running
            .cmp(&a.is_running)
            .then_with(|| b.config_found.cmp(&a.config_found))
            .then_with(|| a.name.cmp(&b.name))
    });

    detected
}

pub fn get_system_proxy() -> SystemProxyInfo {
    #[cfg(target_os = "windows")]
    {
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
                        format!("{proxy_host}:{proxy_port}")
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

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::types::load_proxy_database;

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
}

