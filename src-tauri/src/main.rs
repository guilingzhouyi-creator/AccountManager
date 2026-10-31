#![cfg_attr(all(not(debug_assertions), feature = "desktop"), windows_subsystem = "windows")]

use google_account_manager_core::{get_current_totp, GoogleAccount, VaultManager};
use std::env;
use std::path::Path;
use std::sync::{Arc, Mutex};
#[cfg(feature = "desktop")]
use google_account_manager_core::commands::*;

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
    let args: Vec<String> = env::args().collect();
    eprintln!("[INFO] 启动程序，参数: {:?}", args);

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
            eprintln!("[WARN] 本地端口 28888 启动提示: {}", e);
        }

        eprintln!("[INFO] 正在启动桌面窗口图形界面 (Tauri)...");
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
            ])
            .run(tauri::generate_context!()) {
            let err_msg = format!("桌面程序启动遇到异常:\n{}\n\n若提示资源在使用中，请检查任务管理器中是否有残留的 WebView2 或 GoogleAccountManager 进程。", e);
            eprintln!("[ERROR] {}", err_msg);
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
