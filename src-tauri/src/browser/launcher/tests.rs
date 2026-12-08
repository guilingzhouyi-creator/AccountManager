use super::*;

#[test]
fn test_build_launch_args() {
    let account = AccountEntity {
        id: "42".into(),
        account_email: "test@gmail.com".into(),
        account_type: "Google".into(),
        proxy_url: "http://127.0.0.1:7890".into(),
        ..Default::default()
    };

    let profile_dir = PathBuf::from("C:\\temp\\acc_42");
    let exe = PathBuf::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
    let args = build_browser_launch_args(&account, &profile_dir, &exe);

    assert_eq!(args[0], exe.to_string_lossy());
    assert!(args.iter().any(|a| a.starts_with("--user-data-dir=")));
    assert!(args.iter().any(|a| a.starts_with("--load-extension=")));
    assert!(args
        .iter()
        .any(|a| a == "--disable-blink-features=AutomationControlled"));
    assert!(args
        .iter()
        .any(|a| a == "--force-webrtc-ip-handling-policy=disable_non_proxied_udp"));
    assert!(args
        .iter()
        .any(|a| a == "--enable-features=WebRtcHideLocalIpsWithMdns"));
    assert!(!args
        .iter()
        .any(|a| a.contains("disable-features=WebRtcHideLocalIpsWithMdns")));
    assert!(args
        .iter()
        .any(|a| a == "--proxy-server=http://127.0.0.1:7890"));
    let bypass_rule = "--proxy-bypass-list=127.0.0.1;[::1];localhost;*.local;<local>";
    assert!(args.iter().any(|a| a == bypass_rule));
    // 确保不携带未经支持的诊断参数，杜绝顶部警告黄条
    assert!(!args.iter().any(|a| a.starts_with("--host-resolver-rules=")));
    assert!(args.iter().any(|a| a.starts_with("--user-agent=")));
    assert!(args
        .last()
        .unwrap()
        .starts_with("https://accounts.google.com/"));
}

#[test]
fn test_build_launch_args_with_oauth_and_geo() {
    let account = AccountEntity {
        id: "43".into(),
        account_email: "oauth_test@gmail.com".into(),
        account_type: "Google".into(),
        proxy_url: "http://127.0.0.1:8330".into(),
        proxy_node: "🇺🇸 洛杉矶专线-01".into(),
        ..Default::default()
    };

    let profile_dir = PathBuf::from("C:\\temp\\acc_43");
    let exe = PathBuf::from("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe");
    let oauth_url = "https://accounts.google.com/o/oauth2/v2/auth?client_id=123&redirect_uri=http://127.0.0.1:8321/cb";
    let args = build_browser_launch_args_with_url(&account, &profile_dir, &exe, Some(oauth_url));

    assert!(args
        .last()
        .unwrap()
        .starts_with("https://accounts.google.com/o/oauth2/v2/auth"));
    assert!(args.last().unwrap().contains("hl=en-US"));
    assert!(args
        .iter()
        .any(|a| a == "--proxy-server=http://127.0.0.1:8330"));
    let bypass_rule = "--proxy-bypass-list=127.0.0.1;[::1];localhost;*.local;<local>";
    assert!(args.iter().any(|a| a == bypass_rule));
    assert!(args.iter().any(|a| a == "--timezone=America/Los_Angeles"));
    assert!(args.iter().any(|a| a == "--lang=en-US"));
}

#[test]
fn test_prepare_profile_dir() {
    let temp_dir = std::env::temp_dir().join(format!("test_fp_{}", uuid::Uuid::new_v4()));
    let account = AccountEntity {
        id: "99".into(),
        account_email: "test99@gmail.com".into(),
        password: "mypassword123".into(),
        two_factor_secret: "JBSWY3DPEHPK3PXP".into(),
        account_type: "ChatGPT".into(),
        ..Default::default()
    };

    let res = prepare_profile_dir(&temp_dir, &account);
    assert!(res.is_ok());
    let p_dir = res.unwrap();
    let ext_dir = p_dir.join("fp_ext");

    assert!(ext_dir.join("manifest.json").exists());
    assert!(ext_dir.join("inject.js").exists());
    assert!(ext_dir.join("autologin.js").exists());
    assert!(ext_dir.join("background.js").exists());

    let manifest_content = std::fs::read_to_string(ext_dir.join("manifest.json")).unwrap();
    assert!(manifest_content.contains("manifest_version"));
    assert!(!manifest_content.contains("test99@gmail.com"));
    assert!(manifest_content.contains("FP-"));

    let autologin_content = std::fs::read_to_string(ext_dir.join("autologin.js")).unwrap();
    assert!(autologin_content.contains("mypassword123"));
    assert!(autologin_content.contains("JBSWY3DPEHPK3PXP"));
    assert!(autologin_content.contains("\"accountId\":\"99\""));
    // 关键安全验证 (SEC-09): 杜绝在 window 上挂载明文凭据或全局特征变量
    assert!(!autologin_content.contains("window.__KV_AUTH ="));

    let inject_content = std::fs::read_to_string(ext_dir.join("inject.js")).unwrap();
    assert!(!inject_content.contains("window.__KV_FP_CONFIG ="));
    assert!(inject_content.contains("\"platform\":"));
    assert!(inject_content.contains("\"navPlatform\":"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_browser_launch_args_anti_leak_and_dns_protection() {
    let account = AccountEntity {
        id: "acc_anti_leak_test".into(),
        account_email: "leaktest@gmail.com".into(),
        proxy_url: "socks5://127.0.0.1:10808".into(),
        proxy_node: "US-Node".into(),
        account_type: "Google".into(),
        ..Default::default()
    };
    let dummy_profile = Path::new("C:\\temp\\dummy_profile");
    let dummy_exe = Path::new("C:\\dummy\\chrome.exe");

    let args = build_browser_launch_args(&account, dummy_profile, dummy_exe);

    // 验证局域网拓扑扫描与后台优化关闭
    assert!(args.iter().any(|a| a.contains("MediaRouter")));

    // 验证彻底清除测试自动化与破坏原生凭据/安全的危险标志 (杜绝 Google Botguard 拦截)
    assert!(!args.iter().any(|a| a == "--test-type"));
    assert!(!args.iter().any(|a| a == "--silent-debugger-extension-api"));
    assert!(!args.iter().any(|a| a == "--password-store=basic"));
    assert!(!args.iter().any(|a| a == "--use-mock-keychain"));
    assert!(!args.iter().any(|a| a == "--disable-speech-api"));
    assert!(!args
        .iter()
        .any(|a| a == "--disable-client-side-phishing-detection"));
    assert!(!args.iter().any(|a| a == "--disable-breakpad"));
    assert!(!args
        .iter()
        .any(|a| a == "--disable-component-extensions-with-background-pages"));
}

#[test]
fn test_oauth_url_args_with_login_hint() {
    let account = AccountEntity {
        id: "test-oauth-id".into(),
        account_email: "developer.test@gmail.com".into(),
        account_type: "Google".into(),
        ..Default::default()
    };
    let dummy_profile = Path::new("C:\\temp\\dummy_profile");
    let dummy_exe = Path::new("C:\\dummy\\msedge.exe");
    let oauth_url = "https://accounts.google.com/o/oauth2/v2/auth?client_id=123&redirect_uri=http://127.0.0.1:41321/cb&response_type=code";

    let args =
        build_browser_launch_args_with_url(&account, dummy_profile, dummy_exe, Some(oauth_url));
    let final_url = args.last().unwrap();

    assert!(final_url.contains("accounts.google.com/o/oauth2/v2/auth"));
    assert!(final_url.contains("login_hint=developer.test%40gmail.com"));
    assert!(final_url.contains("hl="));
    assert!(args
        .iter()
        .any(|a| a.starts_with("--user-agent=") && a.contains("Edg/")));
}

#[test]
fn test_sync_browser_password_vault_protects_existing_data() {
    let temp_dir = std::env::temp_dir().join(format!("test_vault_prot_{}", uuid::Uuid::new_v4()));
    let default_dir = temp_dir.join("Default");
    std::fs::create_dir_all(&default_dir).unwrap();

    // 预设沙箱中已存在的凭据和 MSA 同步文件
    let dst_login = default_dir.join("Login Data");
    let dst_msa = default_dir.join("Login Data For Account");
    let dst_msa_wal = default_dir.join("Login Data For Account-wal");
    std::fs::write(&dst_login, b"ORIGINAL_SANDBOX_LOGIN_DATA").unwrap();
    std::fs::write(&dst_msa, b"LEFTOVER_MSA_ACCOUNT_DATA").unwrap();
    std::fs::write(&dst_msa_wal, b"LEFTOVER_MSA_WAL_DATA").unwrap();

    let dummy_exe = PathBuf::from("chrome.exe");
    sync_browser_password_vault(&temp_dir, &dummy_exe);

    // 验证沙箱内 Login Data 未被擦除/覆写
    let login_content = std::fs::read(&dst_login).unwrap();
    assert_eq!(login_content, b"ORIGINAL_SANDBOX_LOGIN_DATA");

    // 验证 MSA 冲突文件全部被安全清理
    assert!(!dst_msa.exists());
    assert!(!dst_msa_wal.exists());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_resolve_linux_user_data() {
    let uid = uuid::Uuid::new_v4();
    let temp_home = std::env::temp_dir().join(format!("test_linux_home_{uid}"));
    let config_dir = temp_home.join(".config");
    std::fs::create_dir_all(&config_dir).unwrap();

    // Edge 规范路径
    let edge = resolve_linux_user_data(&temp_home, None, true, false);
    assert_eq!(edge, Some(config_dir.join("microsoft-edge")));

    // 默认 Chrome 路径
    let chrome_default = resolve_linux_user_data(&temp_home, None, false, true);
    assert_eq!(chrome_default, Some(config_dir.join("google-chrome")));

    // 模拟 chromium 存在但 google-chrome 不存在
    let chromium_dir = config_dir.join("chromium");
    std::fs::create_dir_all(&chromium_dir).unwrap();
    let chrome_fallback = resolve_linux_user_data(&temp_home, None, false, true);
    assert_eq!(chrome_fallback, Some(chromium_dir));

    let _ = std::fs::remove_dir_all(&temp_home);
}

#[test]
fn test_resolve_macos_user_data() {
    let uid = uuid::Uuid::new_v4();
    let temp_home = std::env::temp_dir().join(format!("test_mac_home_{uid}"));
    let app_support = temp_home.join("Library").join("Application Support");
    std::fs::create_dir_all(&app_support).unwrap();

    // Edge
    let edge = resolve_macos_user_data(&temp_home, "msedge");
    assert_eq!(edge, Some(app_support.join("Microsoft Edge")));

    // Brave
    let brave = resolve_macos_user_data(&temp_home, "brave");
    assert_eq!(
        brave,
        Some(app_support.join("BraveSoftware").join("Brave-Browser"))
    );

    // Arc
    let arc = resolve_macos_user_data(&temp_home, "arc");
    assert_eq!(arc, Some(app_support.join("Arc").join("User Data")));

    // Chromium
    let chromium = resolve_macos_user_data(&temp_home, "chromium");
    assert_eq!(chromium, Some(app_support.join("Chromium")));

    // Chrome
    let chrome = resolve_macos_user_data(&temp_home, "google chrome");
    assert_eq!(chrome, Some(app_support.join("Google").join("Chrome")));

    let _ = std::fs::remove_dir_all(&temp_home);
}

#[test]
fn test_build_launch_args_window_size_and_domain_proxy() {
    let account = AccountEntity {
        id: "domain_proxy_test".into(),
        account_email: "domain_proxy@gmail.com".into(),
        proxy_url: "http://hk-proxy.example.com:8080".into(),
        account_type: "Google".into(),
        ..Default::default()
    };
    let dummy_profile = Path::new("C:\\temp\\dummy_profile");
    let dummy_exe = Path::new("C:\\dummy\\chrome.exe");

    let args = build_browser_launch_args(&account, dummy_profile, dummy_exe);

    // 验证窗口几何初始尺寸注入
    assert!(args.iter().any(|a| a.starts_with("--window-size=")));

    // 验证代理服务器参数注入且不携带触发警告条的 --host-resolver-rules
    assert!(args
        .iter()
        .any(|a| a == "--proxy-server=http://hk-proxy.example.com:8080"));
    assert!(!args.iter().any(|a| a.starts_with("--host-resolver-rules=")));
    assert!(args.iter().any(|a| a == "--disable-quic"));
}

#[test]
fn test_scrub_profile_autologin_removes_plaintext_secrets() {
    let temp_dir = std::env::temp_dir().join(format!("test_scrub_{}", uuid::Uuid::new_v4()));
    let account = AccountEntity {
        id: "scrub99".into(),
        account_email: "sensitive@gmail.com".into(),
        password: "UltraSecretPassword123!".into(),
        two_factor_secret: "JBSWY3DPEHPK3PXP".into(),
        recovery_email: "rec@outlook.com".into(),
        ..Default::default()
    };

    let profile_dir = prepare_profile_dir(&temp_dir, &account).unwrap();
    let autologin_path = profile_dir.join("fp_ext").join("autologin.js");
    let before = std::fs::read_to_string(&autologin_path).unwrap();
    assert!(before.contains("UltraSecretPassword123!"));

    scrub_profile_autologin(&profile_dir);
    let after = std::fs::read_to_string(&autologin_path).unwrap();
    assert!(!after.contains("UltraSecretPassword123!"));
    assert!(!after.contains("JBSWY3DPEHPK3PXP"));
    assert!(!after.contains("rec@outlook.com"));
    assert!(after.contains("__KV_AUTH_INJECTED__"));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_mask_email_for_log() {
    assert_eq!(mask_email_for_log("alice@gmail.com"), "al***@gmail.com");
    assert_eq!(mask_email_for_log("a@b.io"), "a***@b.io");
    assert_eq!(mask_email_for_log(""), "");
    assert_eq!(mask_email_for_log("rawtoken"), "***");
}
