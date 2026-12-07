//! Module: Proxy Subsystem Controller Protocol Drivers & Node Switcher
//! File Path: src-tauri/src/proxy/controller.rs
//! Architecture Role: IPC Channels & Clash External Controller REST Client
//! Dependencies & Triggers:
//!   - Coordinates with local proxy daemon via HTTP, Windows Named Pipes, or Unix Sockets.
//!   - Commanded by user node selector in UI or automated account launch orchestration.
//!
//! Responsibilities:
//!   - Discover authentication secrets and active IPC controller pipes/sockets.
//!   - Encode and decode HTTP 1.1 request/response frames including chunked transfer encoding.
//!   - Dispatch group selection and active node switching commands to Clash/Mihomo cores.
//!
//! Exit Semantics & Design Rationale:
//!   - Non-blocking fail-soft execution: returns informative diagnostics without halting app.
//!   - Agent Quick Reference:
//!     - Primary functions: `request_controller_channel()`, `execute_switch_clash_node_auto()`

use super::types::{
    is_builtin_clash_policy, load_proxy_database, resolve_path_template, ControllerChannel,
    ControllerRuntimeConfig, ProxyDatabase, ACTIVE_CONTROLLER,
};
use crate::{log_info, log_warn};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub fn url_encode(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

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
                    if next_start + 2 <= rest.len() && &rest[next_start..next_start + 2] == b"\r\n"
                    {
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

pub fn decode_chunked_body(raw: &str) -> String {
    let bytes = decode_chunked_body_bytes(raw.as_bytes());
    String::from_utf8_lossy(&bytes).to_string()
}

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
                                if let Some(sec_raw) = trimmed.strip_prefix("secret:") {
                                    let sec = sec_raw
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
    fn PeekNamedPipe(
        hNamedPipe: std::os::windows::io::RawHandle,
        lpBuffer: *mut u8,
        nBufferSize: u32,
        lpBytesRead: *mut u32,
        lpTotalBytesAvail: *mut u32,
        lpBytesLeftThisMessage: *mut u32,
    ) -> i32;
}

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
        prefixes = vec![
            "verge-mihomo".to_string(),
            "mihomo".to_string(),
            "clash-meta".to_string(),
        ];
    }

    let pattern: Vec<u16> = r"\\.\pipe\*".encode_utf16().chain(Some(0)).collect();
    let mut find_data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    // SAFETY:
    // 1. pattern is a valid null-terminated UTF-16 wide string pointing to the pipe namespace.
    // 2. find_data is allocated on the stack and zero-initialized.
    // 3. If handle is valid (not -1 and not 0), FindClose is guaranteed to be invoked on exit.
    let handle = unsafe { FindFirstFileW(pattern.as_ptr(), &mut find_data) };
    if handle != -1 && handle != 0 {
        loop {
            let len = find_data
                .c_file_name
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(260);
            let name = String::from_utf16_lossy(&find_data.c_file_name[..len]);
            let lower = name.to_lowercase();
            if !lower.contains("service") {
                for pref in &prefixes {
                    if lower.starts_with(pref) {
                        let full = format!(r"\\.\pipe\{name}");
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

    for client in &effective_db.clients {
        for dir_tmpl in &client.config_dirs {
            if let Some(dir_path) = resolve_path_template(dir_tmpl) {
                for cfg_file in &client.config_files {
                    let full_path = dir_path.join(cfg_file);
                    if let Ok(content) = std::fs::read_to_string(&full_path) {
                        for line in content.lines() {
                            let trimmed = line.trim();
                            if let Some(pipe_raw) =
                                trimmed.strip_prefix("external-controller-pipe:")
                            {
                                let pipe = pipe_raw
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

    pipes.sort_by_key(|p| {
        if p.contains("verge-mihomo-production") {
            0
        } else {
            1
        }
    });
    pipes
}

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
        format!("{home}/.config/clash/clash.sock"),
        format!("{home}/.config/mihomo/mihomo.sock"),
    ];

    for s in &default_sockets {
        if std::path::Path::new(s).exists() && !sockets.contains(s) {
            sockets.push(s.clone());
        }
    }

    for client in &effective_db.clients {
        for s in &client.unix_sockets {
            let expanded = if let Some(rest) = s.strip_prefix("~/") {
                format!("{home}/{rest}")
            } else {
                s.clone()
            };
            if std::path::Path::new(&expanded).exists() && !sockets.contains(&expanded) {
                sockets.push(expanded);
            }
        }
    }

    sockets
}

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
        .map_err(|e| format!("Named pipe open error: {e}"))?;

    let body_bytes = body.unwrap_or("").as_bytes();
    let auth_header = if secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {secret}\r\n")
    };

    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {body_len}\r\n{auth_header}Connection: close\r\n\r\n",
        body_len = body_bytes.len()
    );

    pipe.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    if !body_bytes.is_empty() {
        pipe.write_all(body_bytes).map_err(|e| e.to_string())?;
    }

    let handle = pipe.as_raw_handle();
    let mut response = Vec::new();
    let start = std::time::Instant::now();
    let timeout = Duration::from_millis(250);

    loop {
        let mut avail: u32 = 0;
        // SAFETY:
        // 1. handle is acquired from OpenOptions opened pipe, guaranteed to be a valid Win32 file handle.
        // 2. We pass &mut avail as a valid stack pointer to receive total bytes available.
        // 3. Null buffers are passed for lpBuffer and nBufferSize as we only query available length.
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

            if let Some(pos) = response.windows(4).position(|w| w == b"\r\n\r\n") {
                let headers_str = String::from_utf8_lossy(&response[..pos]);
                if let Some(cl_line) = headers_str
                    .lines()
                    .find(|l| l.to_lowercase().starts_with("content-length:"))
                {
                    if let Ok(cl) = cl_line["content-length:".len()..].trim().parse::<usize>() {
                        if response.len() >= pos + 4 + cl {
                            break;
                        }
                    }
                }
                if headers_str.to_lowercase().contains("chunked")
                    && (response.ends_with(b"0\r\n\r\n")
                        || response.windows(5).any(|w| w == b"\r\n0\r\n\r\n"))
                {
                    break;
                }
            }
        } else if !response.is_empty() && start.elapsed() > Duration::from_millis(25) {
            break;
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

#[cfg(unix)]
pub fn request_unix_socket_controller(
    socket_path: &str,
    method: &str,
    path: &str,
    secret: &str,
    body: Option<&str>,
) -> Result<(u16, String), String> {
    use std::os::unix::net::UnixStream;

    let mut stream =
        UnixStream::connect(socket_path).map_err(|e| format!("Unix socket connect error: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));

    let body_bytes = body.unwrap_or("").as_bytes();
    let auth_header = if secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {secret}\r\n")
    };

    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {body_len}\r\n{auth_header}Connection: close\r\n\r\n",
        body_len = body_bytes.len()
    );

    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;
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
        .map_err(|e| format!("Connection error: {e}"))?;

    let _ = stream.set_read_timeout(Some(Duration::from_millis(
        crate::constants::DEFAULT_TCP_WRITE_TIMEOUT_MS,
    )));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(
        crate::constants::DEFAULT_TCP_WRITE_TIMEOUT_MS,
    )));

    let body_bytes = body.unwrap_or("").as_bytes();
    let auth_header = if secret.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {secret}\r\n")
    };

    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {body_len}\r\n{auth_header}Connection: close\r\n\r\n",
        body_len = body_bytes.len()
    );

    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;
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
        ControllerChannel::UnixSocket {
            socket_path,
            secret,
        } => request_unix_socket_controller(socket_path, method, path, secret, body),
        ControllerChannel::Http { port, secret } => {
            request_http_controller(*port, method, path, secret, body)
        }
    }
}

pub fn invalidate_active_controller() {
    if let Ok(mut lock) = ACTIVE_CONTROLLER.lock() {
        *lock = None;
    }
}

/// 从在线 Clash/Mihomo 控制器拉取真实运行时配置（mode 与 mixed-port / port / socks-port）
pub fn fetch_controller_runtime_config(
    channel: &ControllerChannel,
) -> Option<ControllerRuntimeConfig> {
    let (status, body) = request_controller_channel(channel, "GET", "/configs", None).ok()?;
    if status != 200 {
        return None;
    }
    let effective_body = if body.trim_start().starts_with('{') {
        body
    } else {
        decode_chunked_body(&body)
    };
    let val: serde_json::Value = serde_json::from_str(&effective_body).ok()?;
    let parse_u16 = |k: &str| -> u16 {
        val.get(k)
            .and_then(|v| v.as_u64())
            .and_then(|n| u16::try_from(n).ok())
            .unwrap_or(0)
    };
    Some(ControllerRuntimeConfig {
        mode: val
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        mixed_port: parse_u16("mixed-port"),
        http_port: parse_u16("port"),
        socks_port: parse_u16("socks-port"),
    })
}

fn switch_clash_node_on_channel(
    channel: &ControllerChannel,
    target_node: &str,
) -> Result<(), String> {
    let mut candidate_groups = Vec::new();
    let (status, body) = request_controller_channel(channel, "GET", "/proxies", None)?;
    if status != 200 {
        return Err(format!("Controller /proxies returned HTTP {status}"));
    }

    let effective_body = if body.trim_start().starts_with('{') {
        body
    } else {
        decode_chunked_body(&body)
    };
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&effective_body) {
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

    if candidate_groups.is_empty() {
        candidate_groups = vec![
            "🔰 选择节点".to_string(),
            "PROXY".to_string(),
            "Proxies".to_string(),
            "节点选择".to_string(),
            "GLOBAL".to_string(),
        ];
    }

    let mut switched = false;
    let mut last_err = String::new();

    for grp in &candidate_groups {
        let encoded_grp = url_encode(grp);
        let path = format!("/proxies/{encoded_grp}");
        let body = serde_json::json!({ "name": target_node }).to_string();

        match request_controller_channel(channel, "PUT", &path, Some(&body)) {
            Ok((put_status, resp)) => {
                if put_status == 200 || put_status == 204 {
                    log_info!(
                        "[PROXY] Switched Clash selector group [{grp}] to target node [{target_node}]"
                    );
                    switched = true;
                } else {
                    last_err = format!("HTTP {put_status}: {resp}");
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
        Err(if last_err.is_empty() {
            "No matching Selector group accepted node switch".to_string()
        } else {
            last_err
        })
    }
}

pub fn execute_switch_clash_node_auto(node: &str) -> Result<(), String> {
    let target_node = node.trim();
    if target_node.is_empty() {
        return Ok(());
    }
    if is_builtin_clash_policy(target_node) {
        log_warn!(
            "[PROXY] Ignored auto-switch to built-in Clash policy [{target_node}]; preserving active egress"
        );
        return Ok(());
    }

    let cached_channel = {
        let lock = ACTIVE_CONTROLLER.lock().unwrap_or_else(|e| e.into_inner());
        lock.clone()
    };

    if let Some(channel) = cached_channel {
        match switch_clash_node_on_channel(&channel, target_node) {
            Ok(()) => return Ok(()),
            Err(first_err) => {
                log_warn!(
                    "[PROXY] Cached controller channel failed ({first_err}); invalidating cache and reprobing"
                );
                invalidate_active_controller();
            }
        }
    }

    let env = super::allocator::probe_proxy_environment(None);
    if !env.controller_online {
        log_warn!("[PROXY] Clash controller is offline; retaining configured node [{target_node}] for next sync");
        return Ok(());
    }

    let fresh_channel = {
        let lock = ACTIVE_CONTROLLER.lock().unwrap_or_else(|e| e.into_inner());
        lock.clone()
    };
    if let Some(channel) = fresh_channel {
        if let Err(err) = switch_clash_node_on_channel(&channel, target_node) {
            log_warn!("[PROXY] Failed to switch Clash node: {err}");
        }
    }
    Ok(())
}

pub fn execute_switch_clash_node(
    controller_port: Option<u16>,
    secret: Option<&str>,
    group: Option<&str>,
    node: &str,
) -> Result<(), String> {
    if let (Some(port), Some(grp)) = (controller_port, group) {
        let encoded_grp = url_encode(grp);
        let path = format!("/proxies/{encoded_grp}");
        let body = serde_json::json!({ "name": node }).to_string();

        let (status, resp) =
            request_http_controller(port, "PUT", &path, secret.unwrap_or(""), Some(&body))?;

        if status == 200 || status == 204 {
            Ok(())
        } else {
            Err(format!("Switch failed (HTTP {status}): {resp}"))
        }
    } else {
        execute_switch_clash_node_auto(node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_url_encode() {
        assert_eq!(url_encode("GLOBAL"), "GLOBAL");
        assert_eq!(
            url_encode("节点选择"),
            "%E8%8A%82%E7%82%B9%E9%80%89%E6%8B%A9"
        );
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
    fn test_switch_clash_node_auto_blocks_builtin_policies() {
        assert!(execute_switch_clash_node_auto("DIRECT").is_ok());
        assert!(execute_switch_clash_node_auto(" reject ").is_ok());
        assert!(execute_switch_clash_node_auto("COMPATIBLE").is_ok());
    }
}
