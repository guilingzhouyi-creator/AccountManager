//! Module: Desktop Application Entrypoint & Lifecycle Supervisor
//! File Path: src-tauri/src/main.rs
//! Architecture Role: Presentation Host & Tauri Process Coordinator
//! Dependencies & Triggers:
//!   - Entry point for desktop binary `GoogleAccountManager-w` (Windows) / `GoogleAccountManager-m` (macOS).
//!   - Handles CLI arguments (`--register-shim`, `--oauth-proxy`, `--standalone`, `--browser-open`).
//!   - Instantiates Tauri runtime, sets up IPC handlers, and orchestrates graceful termination.
//!
//! Responsibilities:
//!   - Parse command line flags and determine operating mode (GUI vs CLI shim vs background OAuth relay).
//!   - Register all Tauri IPC command handlers for secure frontend invocations.
//!   - Ensure browser shim registry is cleanly restored on process exit (`RunEvent::Exit`).
//!
//! Exit Semantics & Design Rationale:
//!   - Returns exit code 0 on clean exit, non-zero on fatal init failure.
//!   - Human-Recoverable Operations Protocol:
//!     - Abnormal Termination: Auto-restores system default browser associations on exit or crash.
//!   - Agent Quick Reference:
//!     - Primary entry point: `fn main()`
//!     - IPC command registration: `tauri::generate_handler![...]`

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::panic_in_result_fn,
        clippy::todo,
        clippy::unimplemented
    )
)]
#![cfg_attr(
    all(not(debug_assertions), feature = "desktop"),
    windows_subsystem = "windows"
)]

#[cfg(feature = "mimalloc-alloc")]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "desktop")]
use account_manager_core::commands::*;
use account_manager_core::{
    get_current_totp, init_logger, log_debug, log_error, log_info, log_warn,
    server::{read_runtime_gateway_info, set_pending_oauth_url},
    shim::is_agy_oauth,
    GoogleAccount, VaultManager,
};
use std::env;
use std::path::Path;
use std::sync::{Arc, Mutex};

fn post_local_http(port: u16, path: &str, body: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    let (target_port, bearer_token) = match read_runtime_gateway_info() {
        Some(info) if info.port > 0 => (info.port, Some(info.token)),
        _ => (port, None),
    };

    let addr: SocketAddr = format!("127.0.0.1:{target_port}")
        .parse()
        .map_err(|e| format!("Invalid addr: {e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(500))
        .map_err(|e| format!("Connect failed: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(
        account_manager_core::constants::CONTROLLER_HTTP_TIMEOUT_MS,
    )));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(
        account_manager_core::constants::CONTROLLER_HTTP_TIMEOUT_MS,
    )));
    let body_len = body.len();
    let auth_line = match bearer_token {
        Some(tok) if !tok.is_empty() => format!("Authorization: Bearer {tok}\r\n"),
        _ => String::new(),
    };
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{target_port}\r\nContent-Type: application/json\r\n{auth_line}Content-Length: {body_len}\r\nConnection: close\r\n\r\n{body}"
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    Ok(String::from_utf8_lossy(&buf).to_string())
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn bring_main_window_to_front() {
    unsafe {
        #[repr(C)]
        struct WindowPlacement {
            length: u32,
            flags: u32,
            show_cmd: u32,
            pt_min_position: [i32; 2],
            pt_max_position: [i32; 2],
            rc_normal_position: [i32; 4],
        }

        extern "system" {
            fn EnumWindows(
                lpEnumFunc: unsafe extern "system" fn(isize, isize) -> i32,
                lParam: isize,
            ) -> i32;
            fn GetWindowTextW(hWnd: isize, lpString: *mut u16, nMaxCount: i32) -> i32;
            fn SetForegroundWindow(hWnd: isize) -> i32;
            fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
            fn IsWindowVisible(hWnd: isize) -> i32;
            fn IsIconic(hWnd: isize) -> i32;
            fn IsZoomed(hWnd: isize) -> i32;
            fn GetWindowPlacement(hWnd: isize, lpwndpl: *mut WindowPlacement) -> i32;
        }

        unsafe extern "system" fn enum_window_proc(hwnd: isize, _lparam: isize) -> i32 {
            unsafe {
                if IsWindowVisible(hwnd) != 0 {
                    let mut buf = [0u16; 512];
                    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), 512);
                    if len > 0 {
                        let title = String::from_utf16_lossy(&buf[..len as usize]);
                        if title.contains("账号管理器") || title.contains("Account Manager") {
                            // 探测窗口此前是否处于全屏/最大化状态，防止 SW_RESTORE 强行将最大化窗口缩小
                            let mut wp = WindowPlacement {
                                length: std::mem::size_of::<WindowPlacement>() as u32,
                                flags: 0,
                                show_cmd: 0,
                                pt_min_position: [0; 2],
                                pt_max_position: [0; 2],
                                rc_normal_position: [0; 4],
                            };
                            GetWindowPlacement(hwnd, &mut wp);
                            let was_max = IsZoomed(hwnd) != 0
                                || (wp.flags & 0x0002 /* WPF_RESTORETOMAXIMIZED */) != 0
                                || wp.show_cmd == 3 /* SW_SHOWMAXIMIZED */;

                            if IsIconic(hwnd) != 0 {
                                if was_max {
                                    ShowWindow(hwnd, 3 /* SW_MAXIMIZE */);
                                } else {
                                    ShowWindow(hwnd, 9 /* SW_RESTORE */);
                                }
                            } else if was_max {
                                ShowWindow(hwnd, 3 /* SW_MAXIMIZE */);
                            } else {
                                ShowWindow(hwnd, 5 /* SW_SHOW */);
                            }
                            SetForegroundWindow(hwnd);
                            return 0; // 找到目标窗口，停止遍历
                        }
                    }
                }
            }
            1 // 继续遍历
        }

        EnumWindows(enum_window_proc, 0);
    }
}

#[cfg(all(target_os = "macos", feature = "desktop"))]
fn bring_main_window_to_front() {
    let _ = std::process::Command::new("osascript")
        .arg("-e")
        .arg("tell application \"Account Manager\" to activate")
        .spawn();
}

#[cfg(all(
    not(any(target_os = "windows", target_os = "macos")),
    feature = "desktop"
))]
fn bring_main_window_to_front() {
    // Linux/X11/Wayland 通用静默占位
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn setup_win_exit_handler() {
    unsafe {
        extern "system" {
            fn SetConsoleCtrlHandler(
                handler_routine: Option<unsafe extern "system" fn(u32) -> i32>,
                add: i32,
            ) -> i32;
        }

        unsafe extern "system" fn ctrl_handler(_ctrl_type: u32) -> i32 {
            let _ = account_manager_core::shim::restore_default_browser();
            0
        }

        SetConsoleCtrlHandler(Some(ctrl_handler), 1);
    }
}

fn passthrough_to_real_browser(url: &str) {
    if std::env::var("_GAM_SHIM_PASSTHROUGH").as_deref() == Ok("1") {
        log_warn!(
            "[SHIM] Recursive passthrough loop detected; aborting dispatch: url={}",
            url
        );
        return;
    }

    if let Some((exe, args)) = account_manager_core::shim::find_real_browser_command(url) {
        log_info!(
            "[SHIM] Forwarding non-OAuth URL to system browser: exe={} args={:?}",
            exe,
            args
        );
        let mut cmd = std::process::Command::new(exe);
        cmd.args(&args);
        cmd.env("_GAM_SHIM_PASSTHROUGH", "1");
        if cmd.spawn().is_ok() {
            return;
        }
    }

    #[cfg(target_os = "windows")]
    {
        // Fallback: invoke explorer.exe directly to avoid shell recursion through hijacked ProgIds.
        log_info!("[SHIM] Fallback dispatch via explorer.exe: url={}", url);
        let _ = std::process::Command::new("explorer.exe")
            .arg(url)
            .env("_GAM_SHIM_PASSTHROUGH", "1")
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        log_info!(
            "[SHIM] Fallback dispatch via Safari (-b com.apple.Safari) to avoid self-recursion: url={}",
            url
        );
        let _ = std::process::Command::new("/usr/bin/open")
            .args(["-b", "com.apple.Safari", url])
            .env("_GAM_SHIM_PASSTHROUGH", "1")
            .spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(url)
            .env("_GAM_SHIM_PASSTHROUGH", "1")
            .spawn();
    }
}

#[cfg(all(
    any(target_os = "macos", target_os = "ios", target_os = "android"),
    feature = "desktop"
))]
fn handle_macos_opened_url(url: &str) {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    log_info!("[MACOS-OPENED] Launch Services delivered URL: {}", trimmed);
    if is_agy_oauth(trimmed) {
        log_info!(
            "[OAUTH] Intercepted Agy Studio OAuth URL via macOS Launch Services: {}",
            trimmed
        );
        account_manager_core::server::notify_oauth_request(trimmed);
        bring_main_window_to_front();
    } else {
        log_debug!(
            "[SHIM] Forwarding regular URL via macOS non-recursive passthrough: {}",
            trimmed
        );
        passthrough_to_real_browser(trimmed);
    }
}

#[cfg(feature = "desktop")]
fn try_forward_oauth_to_running_instance(args: &[String]) -> bool {
    let Some(target_url) = args
        .iter()
        .position(|a| a == "--oauth-url")
        .and_then(|idx| args.get(idx + 1))
    else {
        return false;
    };

    log_info!(
        "[MAIN] Secondary instance forwarding OAuth URL to active daemon: {}",
        target_url
    );
    let post_data = serde_json::json!({ "url": target_url }).to_string();
    for attempt in 1..=3 {
        if post_local_http(28888, "/api/oauth_request", &post_data).is_ok() {
            log_info!(
                "[MAIN] Forwarded OAuth URL to active instance: attempt={}",
                attempt
            );
            bring_main_window_to_front();
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    bring_main_window_to_front();
    true
}

fn run_shim(args: &[String]) {
    let url = if args.len() > 2 {
        args[2].trim().to_string()
    } else {
        String::new()
    };

    if url.is_empty() {
        return;
    }

    log_info!("[SHIM] Received URL dispatch invocation: url={}", url);

    if is_agy_oauth(&url) {
        log_info!("[OAUTH] Intercepted Agy Studio OAuth URL: url={}", url);
        let post_data = serde_json::json!({ "url": url }).to_string();
        let client_res = post_local_http(28888, "/api/oauth_request", &post_data);
        if client_res.is_ok() {
            log_info!("[SHIM] Delivered OAuth request to running manager daemon");
            #[cfg(all(any(target_os = "windows", target_os = "macos"), feature = "desktop"))]
            bring_main_window_to_front();
        } else {
            log_info!(
                "[SHIM] Manager daemon unreachable ({:?}); spawning primary process with --oauth-url",
                client_res.err()
            );
            if let Ok(exe) = std::env::current_exe() {
                #[cfg(any(test, debug_assertions, feature = "testing"))]
                let is_test_runner = {
                    let exe_str = exe.to_string_lossy().to_lowercase();
                    exe_str.contains("target\\debug\\deps") || exe_str.contains("target/debug/deps")
                };
                #[cfg(not(any(test, debug_assertions, feature = "testing")))]
                let is_test_runner = false;

                if !is_test_runner {
                    log_info!(
                        "[SHIM] Launching primary GUI process: exe={} arg=--oauth-url",
                        exe.display()
                    );
                    let _ = std::process::Command::new(exe)
                        .arg("--oauth-url")
                        .arg(&url)
                        .spawn();
                }
            }
        }
    } else {
        log_debug!(
            "[SHIM] Forwarding regular web URL to host browser: url={}",
            url
        );
        passthrough_to_real_browser(&url);
    }
}

#[cfg(feature = "desktop")]
fn start_agy_process_watcher() {
    std::thread::spawn(|| {
        log_info!("[WATCHER] Agy Studio process monitor started");
        let mut last_state = false;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let is_running = account_manager_core::shim::is_agy_studio_running();

            if is_running != last_state {
                last_state = is_running;
                if is_running {
                    log_info!(
                        "[WATCHER] Antigravity Studio process active; OAuth interceptor ready"
                    );
                } else {
                    log_info!("[WATCHER] Antigravity Studio exited; OAuth interceptor standing by");
                }
            }
        }
    });
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
struct SingleInstanceMutex(isize);

#[cfg(all(target_os = "windows", feature = "desktop"))]
impl SingleInstanceMutex {
    fn acquire(name: &str) -> Option<Self> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        let wide_name: Vec<u16> = OsStr::new(name).encode_wide().chain(Some(0)).collect();
        unsafe {
            extern "system" {
                fn CreateMutexW(
                    lp_attrs: usize,
                    b_initial_owner: i32,
                    lp_name: *const u16,
                ) -> isize;
                fn GetLastError() -> u32;
                fn CloseHandle(h_object: isize) -> i32;
            }
            let handle = CreateMutexW(0, 1, wide_name.as_ptr());
            if handle == 0 {
                return None;
            }
            const ERROR_ALREADY_EXISTS: u32 = 183;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return None;
            }
            Some(Self(handle))
        }
    }
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
impl Drop for SingleInstanceMutex {
    fn drop(&mut self) {
        unsafe {
            extern "system" {
                fn CloseHandle(h_object: isize) -> i32;
            }
            CloseHandle(self.0);
        }
    }
}

#[cfg(all(unix, feature = "desktop"))]
struct SingleInstanceFileLock {
    _file: std::fs::File,
    _path: std::path::PathBuf,
}

#[cfg(all(unix, feature = "desktop"))]
impl SingleInstanceFileLock {
    fn acquire(name: &str) -> Option<Self> {
        use std::os::unix::io::AsRawFd;
        let lock_path = account_manager_core::paths::get_lock_file_path(name);

        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .ok()?;

        unsafe {
            extern "C" {
                fn flock(fd: std::os::unix::io::RawFd, operation: i32) -> i32;
            }
            const LOCK_EX: i32 = 2;
            const LOCK_NB: i32 = 4;
            if flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) != 0 {
                return None;
            }
        }

        Some(Self {
            _file: file,
            _path: lock_path,
        })
    }
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn show_message_dialog(title: &str, message: &str, is_error: bool) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    let wide_title: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();
    let wide_msg: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    let icon_flag = if is_error {
        0x10 /* MB_ICONERROR */
    } else {
        0x40 /* MB_ICONINFORMATION */
    };
    unsafe {
        extern "system" {
            fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, u_type: u32) -> i32;
        }
        MessageBoxW(0, wide_msg.as_ptr(), wide_title.as_ptr(), icon_flag);
    }
}

#[cfg(all(target_os = "macos", feature = "desktop"))]
fn show_message_dialog(title: &str, message: &str, is_error: bool) {
    let icon_type = if is_error { "stop" } else { "note" };
    let clean_msg = message.replace('"', "\\\"");
    let clean_title = title.replace('"', "\\\"");
    let script = format!(
        "display dialog \"{clean_msg}\" with title \"{clean_title}\" buttons {{\"确定\"}} default button \"确定\" with icon {icon_type}"
    );
    let _ = std::process::Command::new("osascript")
        .arg("-e")
        .arg(&script)
        .spawn();
}

#[cfg(all(target_os = "linux", feature = "desktop"))]
fn show_message_dialog(title: &str, message: &str, _is_error: bool) {
    let _ = std::process::Command::new("notify-send")
        .arg(title)
        .arg(message)
        .spawn();
}

#[cfg(all(
    not(any(target_os = "windows", target_os = "macos", target_os = "linux")),
    feature = "desktop"
))]
fn show_message_dialog(title: &str, message: &str, _is_error: bool) {
    eprintln!("{}: {}", title, message);
}

fn print_usage() {
    println!("=== Account Manager Core CLI ===");
    println!("Usage:");
    println!("  account-manager server [port]                                 Start headless HTTP API daemon (default port: 28888)");
    println!("  account-manager totp <BASE32_SECRET>                          Compute current 6-digit RFC 6238 TOTP code");
    println!("  account-manager create <PATH> <PASSWORD>                      Create a new encrypted vault file");
    println!("  account-manager list <PATH> <PASSWORD> [--reveal-secrets]     List accounts in vault (secrets masked unless --reveal-secrets)");
    println!("  account-manager add <PATH> <PASSWORD> <EMAIL> <NAME> <PWD> [REC_EMAIL] [REC_PHONE] [2FA] [TYPE]");
}

fn run_cli(args: &[String]) {
    match args[1].as_str() {
        "server" => {
            let port = if args.len() > 2 {
                args[2].parse::<u16>().unwrap_or(28888)
            } else {
                28888
            };
            let vault = Arc::new(Mutex::new(VaultManager::new()));
            if let Err(e) = account_manager_core::server::start_http_server(vault, port, None) {
                eprintln!("[CLI] Failed to start headless HTTP server: {}", e);
                return;
            }
            println!(
                "[CLI] Headless HTTP server ready: http://127.0.0.1:{}",
                port
            );
            println!(
                "[CLI] Listening on http://127.0.0.1:{}; press Ctrl+C to stop.",
                port
            );
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        "totp" => {
            if args.len() < 3 {
                eprintln!("[CLI] ERROR: Missing <BASE32_SECRET> argument");
                return;
            }
            match get_current_totp(&args[2]) {
                Ok(res) => {
                    println!("TOTP code: {}", res.code);
                    println!("Remaining seconds: {}s", res.remaining_seconds);
                }
                Err(e) => eprintln!("[CLI] ERROR: Failed to compute TOTP: {}", e),
            }
        }
        "create" => {
            if args.len() < 4 {
                eprintln!("[CLI] ERROR: Missing <VAULT_PATH> and <PASSWORD> arguments");
                return;
            }
            let mut mgr = VaultManager::new();
            match mgr.create_vault(Path::new(&args[2]), &args[3]) {
                Ok(_) => println!("[CLI] Created encrypted vault: {}", args[2]),
                Err(e) => eprintln!("[CLI] ERROR: Failed to create vault: {}", e),
            }
        }
        "list" => {
            if args.len() < 4 {
                eprintln!("[CLI] ERROR: Missing <VAULT_PATH> and <PASSWORD> arguments");
                return;
            }
            let reveal_secrets = args.iter().any(|a| a == "--reveal-secrets");
            let mut mgr = VaultManager::new();
            if let Err(e) = mgr.unlock_vault(Path::new(&args[2]), &args[3]) {
                eprintln!("[CLI] ERROR: Failed to unlock vault: {}", e);
                return;
            }
            match mgr.list_accounts() {
                Ok(accounts) => {
                    println!("Vault accounts count: {}", accounts.len());
                    for acc in accounts {
                        println!("----------------------------------------");
                        println!("ID: {}", acc.id);
                        println!("Type: {}", acc.account_type);
                        println!("Email: {}", acc.account_email);
                        println!("Name: {}", acc.account_name);
                        if reveal_secrets {
                            println!("Password: {}", acc.password);
                        } else {
                            println!("Password: ******** (pass --reveal-secrets to display)");
                        }
                        println!("Recovery Email: {}", acc.recovery_email);
                        println!("Recovery Phone: {}", acc.recovery_phone);
                        if !acc.two_factor_secret.is_empty() {
                            if let Ok(totp) = get_current_totp(&acc.two_factor_secret) {
                                println!("TOTP Code: {} ({}s)", totp.code, totp.remaining_seconds);
                            }
                        }
                    }
                }
                Err(e) => eprintln!("[CLI] ERROR: Failed to list accounts: {}", e),
            }
        }
        "add" => {
            if args.len() < 10 {
                eprintln!("[CLI] ERROR: Insufficient arguments; run without subcommand for usage");
                return;
            }
            let mut mgr = VaultManager::new();
            if let Err(e) = mgr.unlock_vault(Path::new(&args[2]), &args[3]) {
                eprintln!("[CLI] ERROR: Failed to unlock vault: {}", e);
                return;
            }
            let acc = GoogleAccount {
                id: String::new(),
                account_type: if args.len() > 10 {
                    args[10].clone()
                } else {
                    "Google".to_string()
                },
                account_email: args[4].clone(),
                account_name: args[5].clone(),
                password: args[6].clone(),
                recovery_email: args[7].clone(),
                recovery_phone: args[8].clone(),
                two_factor_secret: args[9].clone(),
                notes: String::new(),
                created_at: 0,
                updated_at: 0,
                ..Default::default()
            };
            match mgr.create_account(acc) {
                Ok(created) => println!("[CLI] Account created: id={}", created.id),
                Err(e) => eprintln!("[CLI] ERROR: Failed to add account: {}", e),
            }
        }
        _ => print_usage(),
    }
}

fn main() {
    #[cfg(all(target_os = "windows", feature = "desktop"))]
    unsafe {
        extern "system" {
            fn AttachConsole(dwProcessId: u32) -> i32;
        }
        const ATTACH_PARENT_PROCESS: u32 = 0xFFFFFFFF;
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }

    init_logger(None);
    let args: Vec<String> = env::args().collect();
    let safe_args_summary: Vec<String> = args
        .iter()
        .map(|a| account_manager_core::logger::sanitize_sensitive_data(a))
        .collect();
    log_info!("[MAIN] Process started: args={:?}", safe_args_summary);

    if args.len() > 1 && matches!(args[1].as_str(), "--version" | "-v" | "version") {
        let ver = account_manager_core::version::get_formatted_version();
        println!("{}", ver);
        eprintln!("{}", ver);
        log_info!("[VERSION] formatted_version={}", ver);
        return;
    }

    if args.len() > 1 && args[1] == "shim" {
        run_shim(&args);
        return;
    }

    if args.len() > 1 && args[1] == "register-shim" {
        log_info!("[MAIN] Executing CLI register-shim command");
        match account_manager_core::shim::backup_and_set_as_default_browser() {
            Ok(msg) => {
                log_info!("[MAIN] CLI register-shim succeeded");
                println!("[SHIM] Registered default browser URL handler: {}", msg);
            }
            Err(e) => {
                log_error!("[MAIN] CLI register-shim failed: {}", e);
                eprintln!(
                    "[SHIM] ERROR: Failed to register default browser handler: {}",
                    e
                );
            }
        }
        return;
    }

    if args.len() > 1 && args[1] == "unregister-shim" {
        log_info!("[MAIN] Executing CLI unregister-shim command");
        match account_manager_core::shim::restore_default_browser() {
            Ok(msg) => {
                log_info!("[MAIN] CLI unregister-shim succeeded");
                println!("[SHIM] Restored default browser URL handler: {}", msg);
            }
            Err(e) => {
                log_error!("[MAIN] CLI unregister-shim failed: {}", e);
                eprintln!(
                    "[SHIM] ERROR: Failed to restore default browser handler: {}",
                    e
                );
            }
        }
        return;
    }

    if args.len() > 2 && args[1] == "--oauth-url" {
        log_info!(
            "[MAIN] Launching GUI with --oauth-url payload: {}",
            account_manager_core::logger::sanitize_sensitive_data(&args[2])
        );
        set_pending_oauth_url(args[2].clone());
    }

    if args.len() > 1
        && matches!(
            args[1].as_str(),
            "totp"
                | "create"
                | "list"
                | "add"
                | "server"
                | "daemon"
                | "start"
                | "help"
                | "--help"
                | "-h"
        )
    {
        run_cli(&args);
        return;
    }

    #[cfg(feature = "desktop")]
    {
        // 1. 启动前安全自愈：检测此前是否遭遇异常断电或强杀，清理残留接管标记与非活跃沙箱扩展明文凭据
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        let _ = account_manager_core::shim::check_and_recover_stale_hijack();
        let _ = account_manager_core::browser::scrub_inactive_profile_credentials(
            &account_manager_core::paths::get_app_home_dir(),
        );

        // 2. 单实例互斥体检测：防止多开导致 WebView2 目录冲突与闪退 (0x800700AA)
        #[cfg(target_os = "windows")]
        let _instance_guard = match SingleInstanceMutex::acquire(
            "Global\\AccountManager_SingleInstance_Mutex_2026",
        ) {
            Some(guard) => guard,
            None => {
                if try_forward_oauth_to_running_instance(&args) {
                    return;
                }

                bring_main_window_to_front();
                show_message_dialog(
                    "账号管理器",
                    "程序已经在运行中，已为您切换至已打开的窗口。",
                    false,
                );
                return;
            }
        };

        #[cfg(all(unix, feature = "desktop"))]
        let _instance_guard = match SingleInstanceFileLock::acquire("account_manager") {
            Some(guard) => guard,
            None => {
                if try_forward_oauth_to_running_instance(&args) {
                    return;
                }

                #[cfg(target_os = "macos")]
                bring_main_window_to_front();
                show_message_dialog(
                    "账号管理器",
                    "程序已经在运行中，已为您切换至已打开的窗口。",
                    false,
                );
                return;
            }
        };

        // 3. 自动注册并接管系统默认浏览器 URL 调度 (Windows HKCU / macOS Launch Services; 退出自动还原)
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        struct BrowserHijackGuard;

        #[cfg(any(target_os = "windows", target_os = "macos"))]
        impl Drop for BrowserHijackGuard {
            fn drop(&mut self) {
                log_info!("[SHIM] BrowserHijackGuard drop triggered; restoring OS default browser");
                let _ = account_manager_core::shim::restore_default_browser();
            }
        }

        #[cfg(any(target_os = "windows", target_os = "macos"))]
        let _browser_guard = BrowserHijackGuard;

        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            if let Err(e) = account_manager_core::shim::backup_and_set_as_default_browser() {
                log_warn!(
                    "[SHIM] Default browser URL shim setup skipped/warned: {}",
                    e
                );
            }
        }

        #[cfg(target_os = "windows")]
        {
            // 挂载 Windows 控制台与系统关机/关闭信号钩子，确保异常退出时同样彻底还原默认浏览器
            setup_win_exit_handler();
        }

        // 4. 隔离并配置专属 WebView2 用户数据目录，避免跨 exe 冲突 (Windows 专属)
        #[cfg(target_os = "windows")]
        {
            let webview_dir = account_manager_core::paths::get_webview2_user_data_dir();

            // 设置当前进程独占的 WebView2 数据目录环境变量
            unsafe {
                std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview_dir);
            }
        }

        // 5. 同时启动本地 HTTP 守护服务（端口 28888），与桌面端共享同一个 VaultManager
        let shared_vault = Arc::new(Mutex::new(VaultManager::new()));
        let s_vault = Arc::clone(&shared_vault);
        if let Err(e) = account_manager_core::server::start_http_server(s_vault, 28888, None) {
            log_warn!(
                "[SERVER] Local HTTP bridge startup notice (port 28888): {}",
                e
            );
        }

        // 6. 启动 Agy Studio 进程状态监控看门狗
        start_agy_process_watcher();

        log_info!("[MAIN] Initializing Tauri desktop runtime...");
        let builder = tauri::Builder::default()
            .setup(|app| {
                log_info!("[MAIN] Tauri setup callback executing");
                account_manager_core::server::set_tauri_app(app.handle().clone());

                // 恢复先前调整过的视图，或首次启动应用时默认全屏 (最大化)
                use tauri::Manager;
                if let Some(main_window) = app.get_webview_window("main") {
                    let win = main_window.as_ref().window();
                    account_manager_core::window_state::apply_saved_state_or_default(&win);
                }

                log_info!("[MAIN] Tauri setup completed; URL shim and OAuth interceptor active");
                Ok(())
            })
            .on_window_event(|window, event| {
                match event {
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) => {
                        account_manager_core::window_state::track_window_geometry(window);
                    }
                    tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed => {
                        // 保存当前调整过的视图状态（尺寸、位置、是否最大化）
                        account_manager_core::window_state::save_current_window_state(window);
                        let _ = account_manager_core::browser::scrub_inactive_profile_credentials(
                            &account_manager_core::paths::get_app_home_dir(),
                        );
                        account_manager_core::server::cleanup_runtime_gateway_file();

                        #[cfg(any(target_os = "windows", target_os = "macos"))]
                        {
                            log_info!(
                                "[SHIM] Window closing/destroyed; restoring OS default browser"
                            );
                            let _ = account_manager_core::shim::restore_default_browser();
                        }
                        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                        {
                            log_info!(
                                "[MAIN] Window closing/destroyed; host default browser unchanged"
                            );
                        }
                    }
                    _ => {}
                }
            })
            .manage(shared_vault);

        #[cfg(feature = "diagnostics")]
        let app_res = builder
            .invoke_handler(tauri::generate_handler![
                get_vault_status,
                get_default_vault_path,
                pick_vault_file,
                save_vault_file,
                get_vault_metadata,
                reveal_vault_in_explorer,
                list_discovered_vault_files,
                create_vault,
                unlock_vault,
                lock_vault,
                change_vault_password,
                get_http_bridge_info,
                list_accounts,
                create_account,
                update_account,
                batch_update_accounts,
                delete_account,
                batch_import_accounts,
                batch_set_account_group,
                rename_account_group,
                delete_account_group,
                create_group,
                list_groups,
                get_totp,
                export_accounts_text,
                export_accounts_json,
                import_accounts_json,
                launch_browser,
                detect_proxy_environment,
                resolve_geo_preview,
                switch_clash_node,
                bind_account_proxy_node,
                set_account_node_lock,
                get_pending_oauth,
                clear_pending_oauth,
                submit_oauth_request,
                log_from_frontend,
                register_url_shim,
                unregister_url_shim,
                check_agy_status,
                get_recent_logs,
                clear_logs,
                open_logs_dir,
                get_log_stats,
                maintain_logs,
                export_diagnostic_report,
                export_diagnostic_file,
                get_crash_log,
                clear_crash_log,
                get_log_level,
                set_log_level,
                get_app_version_info,
                get_agent_diagnostics,
                get_recent_events,
            ])
            .build(tauri::generate_context!());

        #[cfg(not(feature = "diagnostics"))]
        let app_res = builder
            .invoke_handler(tauri::generate_handler![
                get_vault_status,
                get_default_vault_path,
                pick_vault_file,
                save_vault_file,
                get_vault_metadata,
                reveal_vault_in_explorer,
                list_discovered_vault_files,
                create_vault,
                unlock_vault,
                lock_vault,
                change_vault_password,
                get_http_bridge_info,
                list_accounts,
                create_account,
                update_account,
                batch_update_accounts,
                delete_account,
                batch_import_accounts,
                batch_set_account_group,
                rename_account_group,
                delete_account_group,
                create_group,
                list_groups,
                get_totp,
                export_accounts_text,
                export_accounts_json,
                import_accounts_json,
                launch_browser,
                detect_proxy_environment,
                resolve_geo_preview,
                switch_clash_node,
                bind_account_proxy_node,
                set_account_node_lock,
                get_pending_oauth,
                clear_pending_oauth,
                submit_oauth_request,
                log_from_frontend,
                register_url_shim,
                unregister_url_shim,
                check_agy_status,
                get_recent_logs,
                clear_logs,
                open_logs_dir,
                get_log_stats,
                maintain_logs,
                get_crash_log,
                clear_crash_log,
                get_log_level,
                set_log_level,
                get_app_version_info,
                get_recent_events,
            ])
            .build(tauri::generate_context!());

        match app_res {
            Ok(app) => {
                app.run(|_app_handle, event| match event {
                    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
                    tauri::RunEvent::Opened { urls } => {
                        for url_obj in urls {
                            handle_macos_opened_url(url_obj.as_str());
                        }
                    }
                    tauri::RunEvent::Exit => {
                        log_info!(
                            "[SHIM] Tauri RunEvent::Exit triggered; performing final default browser restore"
                        );
                        account_manager_core::server::cleanup_runtime_gateway_file();
                        let _ = account_manager_core::shim::restore_default_browser();
                    }
                    _ => {}
                });
                log_info!("[MAIN] Desktop event loop exited cleanly; cleaning up resources");
                account_manager_core::server::cleanup_runtime_gateway_file();
                let _ = account_manager_core::shim::restore_default_browser();
            }
            Err(e) => {
                let crash_log_entry = format!("[MAIN] Desktop startup failed: {e}");
                log_error!("{}", crash_log_entry);
                let _ = std::fs::write(
                    account_manager_core::paths::get_crash_log_path(),
                    &crash_log_entry,
                );
                let _ = account_manager_core::shim::restore_default_browser();
                #[cfg(target_os = "windows")]
                {
                    let err_msg = format!("桌面程序启动遇到异常:\n{e}\n\n若提示资源在使用中，请检查任务管理器中是否有残留的 WebView2 或 AccountManager 进程。");
                    show_message_dialog("账号管理器 - 启动失败", &err_msg, true);
                }
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(feature = "desktop"))]
    {
        let server_args = vec![
            "account-manager".to_string(),
            "server".to_string(),
            "28888".to_string(),
        ];
        run_cli(&server_args);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_agy_oauth() {
        let valid_oauth_1 = "https://accounts.google.com/o/oauth2/v2/auth?client_id=1071006060591-tmhssin2h21lcre235vtolojh4g403ep.apps.googleusercontent.com&redirect_uri=http%3A%2F%2F127.0.0.1%3A8321%2Foauthcallback&response_type=code";
        assert!(is_agy_oauth(valid_oauth_1));

        let valid_oauth_2 = "https://accounts.google.com/o/oauth2/auth?client_id=abc&redirect_uri=http://localhost:54321/cb&response_type=code";
        assert!(is_agy_oauth(valid_oauth_2));

        let valid_oauth_3 = "https://accounts.google.com/o/oauth2/v2/auth?client_id=123&redirect_uri=http%3A%2F%2F%5B%3A%3A1%5D%3A41321%2Foauth2callback&response_type=code";
        assert!(is_agy_oauth(valid_oauth_3));

        let invalid_1 = "https://www.bilibili.com/";
        assert!(!is_agy_oauth(invalid_1));

        let invalid_2 = "https://accounts.google.com/signin/v2/identifier";
        assert!(!is_agy_oauth(invalid_2));

        let invalid_3 = "https://github.com/login/oauth/authorize?client_id=xyz";
        assert!(!is_agy_oauth(invalid_3));
    }

    #[test]
    fn test_post_local_http_closed_port() {
        let res = post_local_http(59999, "/api/test", "{}");
        assert!(res.is_err());
    }

    #[test]
    fn test_shim_routing() {
        let args = vec![
            "app.exe".to_string(),
            "shim".to_string(),
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=123&redirect_uri=http://127.0.0.1:8321/cb".to_string(),
        ];
        run_shim(&args);
    }
}
