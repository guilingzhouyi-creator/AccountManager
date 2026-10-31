#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use google_account_manager_core::{get_current_totp, GoogleAccount, VaultManager};
#[cfg(feature = "desktop")]
use google_account_manager_core::commands::*;
use std::env;
use std::path::Path;
#[cfg(feature = "desktop")]
use std::sync::Mutex;

fn print_usage() {
    println!("=== Google 账号管理核心引擎 (离线版) ===");
    println!("用法:");
    println!("  google-account-manager totp <BASE32_SECRET>");
    println!("  google-account-manager create <VAULT_PATH> <PASSWORD>");
    println!("  google-account-manager list <VAULT_PATH> <PASSWORD>");
    println!("  google-account-manager add <VAULT_PATH> <PASSWORD> <EMAIL> <NAME> <ACC_PASSWORD> <REC_EMAIL> <REC_PHONE> <2FA_SECRET>");
}

fn run_cli(args: &[String]) {
    match args[1].as_str() {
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
    if args.len() > 1 && matches!(args[1].as_str(), "totp" | "create" | "list" | "add") {
        run_cli(&args);
        return;
    }

    #[cfg(feature = "desktop")]
    {
        tauri::Builder::default()
            .manage(Mutex::new(VaultManager::new()))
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
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }

    #[cfg(not(feature = "desktop"))]
    print_usage();
}
