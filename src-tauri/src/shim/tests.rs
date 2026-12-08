use super::*;

#[test]
fn test_is_agy_oauth() {
    assert!(is_agy_oauth(
        "https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http://127.0.0.1:8321/cb"
    ));
    assert!(is_agy_oauth(
        "https://accounts.google.com/o/oauth2/auth?redirect_uri=http%3A%2F%2F127.0.0.1%3A8321%2Fcb"
    ));
    assert!(is_agy_oauth("https://accounts.google.com/o/oauth2/v2/auth?redirect_uri=http%3A%2F%2F%5B%3A%3A1%5D%3A41321%2Foauth2callback"));
    assert!(is_agy_oauth("https://auth.openai.com/oauth/authorize?client_id=app_123&response_type=code&redirect_uri=http://localhost:1455/auth/callback"));
    assert!(!is_agy_oauth("https://google.com/search"));
    assert!(!is_agy_oauth("http://localhost:3000/dashboard"));
}

#[test]
fn test_register_and_unregister_shim() {
    let res = register_shim_protocol();
    assert!(res.is_ok());
    let unres = unregister_shim_protocol();
    assert!(unres.is_ok());
}

#[test]
fn test_backup_and_restore_default_browser() {
    let set_res = backup_and_set_as_default_browser();
    assert!(set_res.is_ok());
    let restore_res = restore_default_browser();
    assert!(restore_res.is_ok());
}

#[test]
fn test_is_process_running_general() {
    // A non-existent bogus process name should safely return false without crashing
    assert!(!is_process_running(
        "non_existent_fake_process_xyz_12345.exe"
    ));
}

#[test]
fn test_find_real_browser() {
    let found = find_real_browser_command("https://www.google.com");
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    assert!(
        found.is_some(),
        "Windows/macOS 测试机应能解析系统真实浏览器命令"
    );
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    assert!(found.is_none());
}
