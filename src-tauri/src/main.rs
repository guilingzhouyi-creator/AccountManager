#![allow(dead_code)]
#![allow(unused_imports)]
#![cfg_attr(all(not(debug_assertions), feature = "desktop"), windows_subsystem = "windows")]

use google_account_manager_core::{
    get_current_totp, init_logger, log_debug, log_error, log_info, log_warn,
    server::{clear_pending_oauth_url, get_pending_oauth_url, set_pending_oauth_url},
    GoogleAccount, VaultManager,
};
use std::env;
use std::path::Path;
use std::sync::{Arc, Mutex};
#[cfg(feature = "desktop")]
use google_account_manager_core::commands::*;

pub fn is_agy_oauth(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("accounts.google.com/o/oauth2") &&
    (lower.contains("redirect_uri=http%3a%2f%2f127.0.0.1") ||
     lower.contains("redirect_uri=http://127.0.0.1") ||
     lower.contains("redirect_uri=http%3a%2f%2flocalhost") ||
     lower.contains("redirect_uri=http://localhost"))
}

fn post_local_http(port: u16, path: &str, body: &str) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;
    let addr: SocketAddr = format!("127.0.0.1:{}", port)
        .parse()
        .map_err(|e| format!("Invalid addr: {}", e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(500))
        .map_err(|e| format!("Connect failed: {}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let req = format!(
        "POST {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        path, port, body.len(), body
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let _ = stream.read_to_end(&mut buf);
    Ok(String::from_utf8_lossy(&buf).to_string())
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn bring_main_window_to_front() {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    unsafe {
        extern "system" {
            fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> isize;
            fn SetForegroundWindow(hWnd: isize) -> i32;
            fn ShowWindow(hWnd: isize, nCmdShow: i32) -> i32;
        }
        let title: Vec<u16> = OsStr::new("Google 账号管理保险箱").encode_wide().chain(Some(0)).collect();
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd != 0 {
            ShowWindow(hwnd, 9 /* SW_RESTORE */);
            SetForegroundWindow(hwnd);
        }
    }
}

fn passthrough_to_real_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        // Try msedge first to pass exact raw URL safely
        if std::process::Command::new("msedge").arg(url).spawn().is_err() {
            // Fallback to system default browser via cmd start
            let _ = std::process::Command::new("cmd")
                .args(&["/C", "start", "", url])
                .spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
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

    log_info!("[SHIM] URL 分发器接收到调用: {}", url);

    if is_agy_oauth(&url) {
        log_info!("[SHIM] 🎯 精准捕获到 Agy Studio OAuth 认证请求: {}", url);
        let post_data = serde_json::json!({ "url": url }).to_string();
        let client_res = post_local_http(28888, "/api/oauth_request", &post_data);
        if client_res.is_ok() {
            log_info!("[SHIM] ✅ 成功将 OAuth 请求投递至已运行的账号管理器");
            #[cfg(all(target_os = "windows", feature = "desktop"))]
            bring_main_window_to_front();
        } else {
            log_info!("[SHIM] 账号管理器当前未处于运行状态 ({:?})，正在级联唤醒主程序...", client_res.err());
            if let Ok(exe) = std::env::current_exe() {
                log_info!("[SHIM] 唤起主程序: {} --oauth-url", exe.display());
                let _ = std::process::Command::new(exe)
                    .arg("--oauth-url")
                    .arg(&url)
                    .spawn();
            }
        }
    } else {
        log_debug!("[SHIM] 常规上网 URL，毫秒级原生直传浏览器: {}", url);
        passthrough_to_real_browser(&url);
    }
}

fn register_shim_protocol() {
    #[cfg(target_os = "windows")]
    {
        if let Ok(exe_path) = std::env::current_exe() {
            let exe_str = exe_path.to_string_lossy().to_string();
            let cmd = format!(
                r#"reg add "HKCU\Software\Classes\GoogleAccountManager.Url\shell\open\command" /ve /t REG_SZ /d "\"{}\" shim \"%%1\"" /f"#,
                exe_str
            );
            let _ = std::process::Command::new("cmd").args(&["/C", &cmd]).output();
            println!("已成功注册 Google 账号管理器 URL 协议分发器: {}", exe_str);
        }
    }
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn is_process_running_windows(target_name: &str) -> bool {
    use std::mem::size_of;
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

    unsafe {
        extern "system" {
            fn CreateToolhelp32Snapshot(dwFlags: u32, th32ProcessID: u32) -> isize;
            fn Process32FirstW(hSnapshot: isize, lppe: *mut PROCESSENTRY32W) -> i32;
            fn Process32NextW(hSnapshot: isize, lppe: *mut PROCESSENTRY32W) -> i32;
            fn CloseHandle(hObject: isize) -> i32;
        }

        const TH32CS_SNAPPROCESS: u32 = 0x00000002;
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == -1 || snap == 0 {
            return false;
        }

        let mut entry = PROCESSENTRY32W {
            dw_size: size_of::<PROCESSENTRY32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0; 260],
        };

        let target_lower = target_name.to_lowercase();
        let mut found = false;

        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let len = entry.sz_exe_file.iter().position(|&c| c == 0).unwrap_or(entry.sz_exe_file.len());
                let exe_name = String::from_utf16_lossy(&entry.sz_exe_file[..len]).to_lowercase();
                if exe_name == target_lower {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snap);
        found
    }
}

fn start_agy_process_watcher() {
    std::thread::spawn(|| {
        log_info!("[WATCHER] Agy Studio 进程状态监控看门狗线程已就绪");
        let mut last_state = false;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3));
            #[cfg(all(target_os = "windows", feature = "desktop"))]
            let is_running = is_process_running_windows("Antigravity Studio.exe");
            #[cfg(not(all(target_os = "windows", feature = "desktop")))]
            let is_running = false;

            if is_running != last_state {
                last_state = is_running;
                if is_running {
                    log_info!("[WATCHER] 🟢 检测到 Agy Studio 正在运行中 (Antigravity Studio.exe) - OAuth 监听套件已就绪");
                } else {
                    log_info!("[WATCHER] ⚪ Agy Studio 已退出运行 - OAuth 监听套件进入静默待命状态");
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
                fn CreateMutexW(lp_attrs: usize, b_initial_owner: i32, lp_name: *const u16) -> isize;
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

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn show_message_dialog(title: &str, message: &str, is_error: bool) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    let wide_title: Vec<u16> = OsStr::new(title).encode_wide().chain(Some(0)).collect();
    let wide_msg: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    let icon_flag = if is_error { 0x10 /* MB_ICONERROR */ } else { 0x40 /* MB_ICONINFORMATION */ };
    unsafe {
        extern "system" {
            fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, u_type: u32) -> i32;
        }
        MessageBoxW(0, wide_msg.as_ptr(), wide_title.as_ptr(), icon_flag);
    }
}

fn print_usage() {
    println!("=== Google & ChatGPT 账号管理核心引擎 ===");
    println!("用法:");
    println!("  google-account-manager server [port]             启动本地 Web & API 后端服务 (默认端口 28888)");
    println!("  google-account-manager totp <BASE32_SECRET>      计算并输出当前 6 位 2FA 动态码");
    println!("  google-account-manager create <PATH> <PASSWORD>  创建全新加密保险箱文件");
    println!("  google-account-manager list <PATH> <PASSWORD>    查看保险箱中保存的账号");
    println!("  google-account-manager add <PATH> <PASSWORD> <EMAIL> <NAME> <PWD> [REC_EMAIL] [REC_PHONE] [2FA] [TYPE]");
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
            if let Err(e) = google_account_manager_core::server::start_http_server(vault, port, None) {
                eprintln!("启动服务失败: {}", e);
                return;
            }
            println!(">>> 本地持久化后端服务已就绪: http://127.0.0.1:{}", port);
            println!(">>> 正在监听请求，请在浏览器中访问 http://127.0.0.1:{}", port);
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        "totp" => {
            if args.len() < 3 {
                eprintln!("错误: 请提供 2FA Base32 密钥");
                return;
            }
            match get_current_totp(&args[2]) {
                Ok(res) => {
                    println!("2FA 动态口令: {}", res.code);
                    println!("剩余有效秒数: {}s", res.remaining_seconds);
                }
                Err(e) => eprintln!("计算失败: {}", e),
            }
        }
        "create" => {
            if args.len() < 4 {
                eprintln!("错误: 请提供 <VAULT_PATH> 和 <PASSWORD>");
                return;
            }
            let mut mgr = VaultManager::new();
            match mgr.create_vault(Path::new(&args[2]), &args[3]) {
                Ok(_) => println!("成功创建并初始化加密保险箱: {}", args[2]),
                Err(e) => eprintln!("创建失败: {}", e),
            }
        }
        "list" => {
            if args.len() < 4 {
                eprintln!("错误: 请提供 <VAULT_PATH> 和 <PASSWORD>");
                return;
            }
            let mut mgr = VaultManager::new();
            if let Err(e) = mgr.unlock_vault(Path::new(&args[2]), &args[3]) {
                eprintln!("解锁失败: {}", e);
                return;
            }
            match mgr.list_accounts() {
                Ok(accounts) => {
                    println!("保险箱中共有 {} 个账号:", accounts.len());
                    for acc in accounts {
                        println!("----------------------------------------");
                        println!("ID: {}", acc.id);
                        println!("类型: {}", acc.account_type);
                        println!("邮箱: {}", acc.account_email);
                        println!("名称: {}", acc.account_name);
                        println!("密码: {}", acc.password);
                        println!("辅助邮箱: {}", acc.recovery_email);
                        println!("辅助电话: {}", acc.recovery_phone);
                        if !acc.two_factor_secret.is_empty() {
                            if let Ok(totp) = get_current_totp(&acc.two_factor_secret) {
                                println!("2FA 动态码: {} ({}s)", totp.code, totp.remaining_seconds);
                            }
                        }
                    }
                }
                Err(e) => eprintln!("读取账号失败: {}", e),
            }
        }
        "add" => {
            if args.len() < 10 {
                eprintln!("错误: 参数不足，请查阅用法");
                return;
            }
            let mut mgr = VaultManager::new();
            if let Err(e) = mgr.unlock_vault(Path::new(&args[2]), &args[3]) {
                eprintln!("解锁失败: {}", e);
                return;
            }
            let acc = GoogleAccount {
                id: String::new(),
                account_type: if args.len() > 10 { args[10].clone() } else { "Google".to_string() },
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
                Ok(created) => println!("账号成功保存至保险箱! ID: {}", created.id),
                Err(e) => eprintln!("添加失败: {}", e),
            }
        }
        _ => print_usage(),
    }
}

fn main() {
    init_logger(None);
    let args: Vec<String> = env::args().collect();
    log_info!("[MAIN] 程序启动，命令行参数: {:?}", args);

    if args.len() > 1 && args[1] == "shim" {
        run_shim(&args);
        return;
    }

    if args.len() > 1 && args[1] == "register-shim" {
        register_shim_protocol();
        return;
    }

    if args.len() > 2 && args[1] == "--oauth-url" {
        log_info!("[MAIN] 携带 OAuth 认证参数启动 GUI: {}", args[2]);
        set_pending_oauth_url(args[2].clone());
    }

    if args.len() > 1 && matches!(args[1].as_str(), "totp" | "create" | "list" | "add" | "server" | "daemon" | "start" | "help" | "--help" | "-h") {
        run_cli(&args);
        return;
    }

    #[cfg(feature = "desktop")]
    {
        // 1. 单实例互斥体检测：防止多开导致 WebView2 目录冲突与闪退 (0x800700AA)
        #[cfg(target_os = "windows")]
        let _instance_guard = match SingleInstanceMutex::acquire("Global\\GoogleAccountManager_SingleInstance_Mutex_2026") {
            Some(guard) => guard,
            None => {
                show_message_dialog(
                    "Google 账号管理保险箱",
                    "程序已经在运行中，请检查任务栏或切换至已打开的窗口。",
                    false,
                );
                return;
            }
        };

        // 2. 隔离并配置专属 WebView2 用户数据目录，避免跨 exe 冲突
        let local_app_data = std::env::var("LOCALAPPDATA")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".into());
        let webview_dir = std::path::PathBuf::from(local_app_data)
            .join(".google_account_manager")
            .join("webview2_app");
        let _ = std::fs::create_dir_all(&webview_dir);

        // 设置当前进程独占的 WebView2 数据目录环境变量
        unsafe {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview_dir);
        }

        // 3. 同时启动本地 HTTP 守护服务（端口 28888），与桌面端共享同一个 VaultManager
        let shared_vault = Arc::new(Mutex::new(VaultManager::new()));
        let s_vault = Arc::clone(&shared_vault);
        if let Err(e) = google_account_manager_core::server::start_http_server(s_vault, 28888, None) {
            log_warn!("[WARN] 本地端口 28888 启动提示: {}", e);
        }

        // 4. 启动 Agy Studio 进程状态监控看门狗
        start_agy_process_watcher();

        log_info!("[INFO] 正在启动桌面窗口图形界面 (Tauri)...");
        if let Err(e) = tauri::Builder::default()
            .manage(shared_vault)
            .invoke_handler(tauri::generate_handler![
                get_vault_status,
                get_default_vault_path,
                create_vault,
                unlock_vault,
                lock_vault,
                list_accounts,
                create_account,
                update_account,
                delete_account,
                batch_import_accounts,
                get_totp,
                export_accounts_text,
                export_accounts_json,
                import_accounts_json,
                launch_browser,
                detect_proxy_environment,
                switch_clash_node,
                bind_account_proxy_node,
                set_account_node_lock,
                get_pending_oauth,
                clear_pending_oauth,
                submit_oauth_request,
                log_from_frontend,
            ])
            .run(tauri::generate_context!()) {
            let err_msg = format!("桌面程序启动遇到异常:\n{}\n\n若提示资源在使用中，请检查任务管理器中是否有残留的 WebView2 或 GoogleAccountManager 进程。", e);
            log_error!("[ERROR] {}", err_msg);
            let _ = std::fs::write("crash.log", &err_msg);
            #[cfg(target_os = "windows")]
            show_message_dialog("Google 账号管理保险箱 - 启动失败", &err_msg, true);
            std::process::exit(1);
        }
    }

    #[cfg(not(feature = "desktop"))]
    {
        let server_args = vec![
            "google-account-manager".to_string(),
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
