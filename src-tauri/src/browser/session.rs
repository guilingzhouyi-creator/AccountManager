//! Module: Active Browser Process Registry & Proxy Conflict Sentinel
//! File Path: src-tauri/src/browser/session.rs
//! Architecture Role: Runtime Process Tracking & IP Collision Prevention
//! Dependencies & Triggers:
//!   - Invoked during `launch_account_browser_with_url()` to detect proxy port contention.
//!   - Consulted across multi-account concurrent operations to guard egress consistency.
//!
//! Responsibilities:
//!   - Maintain thread-safe lightweight active browser process registry.
//!   - Track PID, proxy_port, and active egress node per account.
//!   - Inspect live OS process status and auto-prune terminated processes.
//!   - Detect proxy collision when multiple accounts share proxy port with conflicting exit nodes.
//!
//! Exit Semantics & Design Rationale:
//!   - Fail-safe: session tracking never blocks process spawning on inspection failure.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

/// 活跃浏览器会话记录（多账号并发与同端口防串号管理）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActiveBrowserSession {
    pub account_id: String,
    pub account_email: String,
    pub pid: u32,
    pub proxy_port: Option<u16>,
    pub proxy_node: String,
    pub launch_time: u64,
}

static ACTIVE_BROWSER_REGISTRY: OnceLock<Mutex<Vec<ActiveBrowserSession>>> = OnceLock::new();

/// 获取全局活跃浏览器会话注册表的互斥锁句柄
pub fn get_browser_registry() -> &'static Mutex<Vec<ActiveBrowserSession>> {
    ACTIVE_BROWSER_REGISTRY.get_or_init(|| Mutex::new(Vec::new()))
}

/// 检查目标 PID 的系统进程是否仍然存活
#[cfg(windows)]
pub fn is_process_alive(pid: u32) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: i32, dwProcessId: u32) -> isize;
        fn CloseHandle(hObject: isize) -> i32;
        fn GetExitCodeProcess(hProcess: isize, lpExitCode: *mut u32) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    const ERROR_ACCESS_DENIED: i32 = 5;

    if pid == 0 {
        return false;
    }
    // SAFETY: Invoking Win32 OpenProcess/GetExitCodeProcess/CloseHandle
    // on valid kernel32 entry points with properly aligned stack pointer.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle == 0 || handle == -1 {
            let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            return err == ERROR_ACCESS_DENIED;
        }
        let mut exit_code: u32 = 0;
        let success = GetExitCodeProcess(handle, &mut exit_code);
        CloseHandle(handle);
        success != 0 && exit_code == STILL_ACTIVE
    }
}

/// 检查目标 PID 的系统进程是否仍然存活 (Unix)
#[cfg(unix)]
pub fn is_process_alive(pid: u32) -> bool {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    const EPERM: i32 = 1;

    if pid == 0 {
        return false;
    }
    let Ok(sys_pid) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: Invoking POSIX kill(pid, 0) as a standard non-destructive check.
    unsafe {
        if kill(sys_pid, 0) == 0 {
            return true;
        }
        let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        err == EPERM
    }
}

/// 检查目标 PID 的系统进程是否仍然存活 (跨平台回退)
#[cfg(not(any(windows, unix)))]
pub fn is_process_alive(_pid: u32) -> bool {
    true
}

/// 解析代理地址中的端口号 (例如 "http://127.0.0.1:7890" -> Some(7890))
pub fn extract_proxy_port(proxy_url: &str) -> Option<u16> {
    let trimmed = proxy_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(port) = trimmed.parse::<u16>() {
        return Some(port);
    }
    if let Some(stripped) = trimmed.strip_prefix(':') {
        if let Ok(port) = stripped.parse::<u16>() {
            return Some(port);
        }
    }
    let without_proto = if let Some(idx) = trimmed.find("://") {
        &trimmed[idx + 3..]
    } else {
        trimmed
    };
    let without_auth = if let Some(idx) = without_proto.rfind('@') {
        &without_proto[idx + 1..]
    } else {
        without_proto
    };
    let host_port = without_auth.split(['/', '?', '#']).next().unwrap_or("");
    let port_str = if let Some(bracket_end) = host_port.rfind(']') {
        let after_bracket = &host_port[bracket_end + 1..];
        after_bracket.strip_prefix(':')?
    } else {
        let colon_idx = host_port.rfind(':')?;
        &host_port[colon_idx + 1..]
    };

    port_str.parse::<u16>().ok()
}

/// 检测是否存在同代理端口节点冲突
/// 如果有其他存活的活跃账号浏览器正在使用相同的代理端口，但绑定了不同的非空节点名，返回警告提示
pub fn detect_proxy_port_collision(
    current_account_id: &str,
    current_account_email: &str,
    target_port: Option<u16>,
    target_node: &str,
    active_sessions: &[ActiveBrowserSession],
) -> Option<String> {
    let port = target_port?;
    let node = target_node.trim();
    if node.is_empty() {
        return None;
    }

    for session in active_sessions {
        if session.account_id == current_account_id {
            continue;
        }
        if session.proxy_port == Some(port) {
            let other_node = session.proxy_node.trim();
            if !other_node.is_empty() && !other_node.eq_ignore_ascii_case(node) {
                let other_email = &session.account_email;
                let other_pid = session.pid;
                return Some(format!(
                    "⚠️ 代理端口冲突保护: 代理端口 {port} 当前已被活跃账号 {other_email} (PID: {other_pid}, 节点: '{other_node}') 占用。已阻断节点切换，避免活跃账号发生 IP 漂移（账号: {current_account_email}, 目标节点: '{node}'）！"
                ));
            }
        }
    }
    None
}

/// 清理已退出的死进程并返回当前活跃会话快照
pub fn prune_and_get_active_sessions() -> Vec<ActiveBrowserSession> {
    let registry = get_browser_registry();
    let mut lock = registry.lock().unwrap_or_else(|e| e.into_inner());
    lock.retain(|s| is_process_alive(s.pid));
    lock.clone()
}

/// 注册新启动的浏览器会话（自动剔除同账号旧进程及失效死进程）
pub fn register_browser_session(
    account_id: &str,
    account_email: &str,
    pid: u32,
    proxy_port: Option<u16>,
    proxy_node: &str,
) {
    let registry = get_browser_registry();
    let mut lock = registry.lock().unwrap_or_else(|e| e.into_inner());
    lock.retain(|s| is_process_alive(s.pid));
    lock.retain(|s| s.account_id != account_id);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    lock.push(ActiveBrowserSession {
        account_id: account_id.to_string(),
        account_email: account_email.to_string(),
        pid,
        proxy_port,
        proxy_node: proxy_node.to_string(),
        launch_time: now,
    });
}

/// 注销指定账号的浏览器会话（关闭时调用）
pub fn unregister_browser_session(account_id: &str) {
    let registry = get_browser_registry();
    let mut lock = registry.lock().unwrap_or_else(|e| e.into_inner());
    lock.retain(|s| s.account_id != account_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_PORT_PRIMARY: u16 = 7890;
    const TEST_PORT_SECONDARY: u16 = 8330;
    const TEST_PORT_SOCKS: u16 = 10808;
    const TEST_PORT_IPV6: u16 = 9090;

    #[test]
    fn test_extract_proxy_port() {
        assert_eq!(
            extract_proxy_port("http://127.0.0.1:7890"),
            Some(TEST_PORT_PRIMARY)
        );
        assert_eq!(
            extract_proxy_port("socks5://127.0.0.1:10808"),
            Some(TEST_PORT_SOCKS)
        );
        assert_eq!(
            extract_proxy_port("socks5://user:pass@127.0.0.1:8330"),
            Some(TEST_PORT_SECONDARY)
        );
        assert_eq!(
            extract_proxy_port("127.0.0.1:7890"),
            Some(TEST_PORT_PRIMARY)
        );
        assert_eq!(
            extract_proxy_port("http://[::1]:9090/"),
            Some(TEST_PORT_IPV6)
        );
        assert_eq!(
            extract_proxy_port("http://[fe80::1%eth0]:9090"),
            Some(TEST_PORT_IPV6)
        );
        assert_eq!(extract_proxy_port("http://[fe80::1%eth0]"), None);
        assert_eq!(extract_proxy_port("7890"), Some(TEST_PORT_PRIMARY));
        assert_eq!(extract_proxy_port(":7890"), Some(TEST_PORT_PRIMARY));
        assert_eq!(extract_proxy_port("http://127.0.0.1"), None);
        assert_eq!(extract_proxy_port(""), None);
    }

    #[test]
    fn test_is_process_alive_lifecycle() {
        assert!(is_process_alive(std::process::id()));
        assert!(!is_process_alive(0));
        assert!(!is_process_alive(u32::MAX));
    }

    const DUMMY_PID: u32 = 12345;
    const DUMMY_TIME: u64 = 1000;

    #[test]
    fn test_detect_proxy_port_collision() {
        let active = vec![ActiveBrowserSession {
            account_id: "acc-1".to_string(),
            account_email: "alice@gmail.com".to_string(),
            pid: DUMMY_PID,
            proxy_port: Some(TEST_PORT_PRIMARY),
            proxy_node: "🇭🇰 香港专线-01".to_string(),
            launch_time: DUMMY_TIME,
        }];

        // 相同端口 + 不同出口节点 -> 触发碰撞警告
        let warning = detect_proxy_port_collision(
            "acc-2",
            "bob@gmail.com",
            Some(TEST_PORT_PRIMARY),
            "🇺🇸 洛杉矶专线-02",
            &active,
        );
        assert!(warning.is_some());
        let warn_text = warning.unwrap();
        assert!(warn_text.contains("7890"));
        assert!(warn_text.contains("alice@gmail.com"));
        assert!(warn_text.contains("bob@gmail.com"));
        assert!(warn_text.contains("已阻断节点切换，避免活跃账号发生 IP 漂移"));

        // 相同端口 + 相同节点 -> 正常通过，无碰撞警告
        let no_warn = detect_proxy_port_collision(
            "acc-2",
            "bob@gmail.com",
            Some(TEST_PORT_PRIMARY),
            "🇭🇰 香港专线-01",
            &active,
        );
        assert!(no_warn.is_none());

        // 自身账号重新启动 -> 忽略自身，无警告
        let self_restart = detect_proxy_port_collision(
            "acc-1",
            "alice@gmail.com",
            Some(TEST_PORT_PRIMARY),
            "🇺🇸 洛杉矶专线-02",
            &active,
        );
        assert!(self_restart.is_none());

        // 不同端口 -> 无碰撞
        let diff_port = detect_proxy_port_collision(
            "acc-2",
            "bob@gmail.com",
            Some(TEST_PORT_SECONDARY),
            "🇺🇸 洛杉矶专线-02",
            &active,
        );
        assert!(diff_port.is_none());
    }

    #[test]
    fn test_active_session_registration_and_pruning() {
        let my_pid = std::process::id();
        register_browser_session(
            "test-acc-life",
            "test@live.com",
            my_pid,
            Some(TEST_PORT_PRIMARY),
            "Node-A",
        );

        let sessions = prune_and_get_active_sessions();
        assert!(sessions
            .iter()
            .any(|s| s.account_id == "test-acc-life" && s.pid == my_pid));

        unregister_browser_session("test-acc-life");
        let after_unreg = prune_and_get_active_sessions();
        assert!(!after_unreg.iter().any(|s| s.account_id == "test-acc-life"));
    }
}
