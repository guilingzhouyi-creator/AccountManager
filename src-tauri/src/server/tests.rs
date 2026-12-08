use super::*;

#[test]
fn test_default_vault_file_path() {
    let p = get_default_vault_file_path();
    assert!(p.to_string_lossy().contains(".account_manager"));
    assert!(p.to_string_lossy().ends_with("accounts.vault"));
}

#[test]
fn test_is_trusted_origin_blocks_external_and_allows_loopback() {
    assert!(is_trusted_origin("tauri://localhost"));
    assert!(is_trusted_origin("https://tauri.localhost"));
    assert!(is_trusted_origin("http://tauri.localhost"));
    assert!(is_trusted_origin("http://127.0.0.1:28888"));
    assert!(is_trusted_origin("http://localhost:5173"));
    assert!(is_trusted_origin("http://[::1]:28888"));

    assert!(!is_trusted_origin("https://evil.com"));
    assert!(!is_trusted_origin("http://127.0.0.1.evil.com"));
    assert!(!is_trusted_origin("http://localhost.attacker.org"));
    assert!(!is_trusted_origin("http://127.0.0.1:80@evil.com"));
    assert!(!is_trusted_origin("null"));
}

#[test]
fn test_is_bearer_token_valid_constant_time() {
    let token = "abcdef0123456789";
    assert!(is_bearer_token_valid(
        Some("Bearer abcdef0123456789"),
        token
    ));
    assert!(is_bearer_token_valid(
        Some("bearer   abcdef0123456789  "),
        token
    ));
    assert!(!is_bearer_token_valid(None, token));
    assert!(!is_bearer_token_valid(
        Some("Basic abcdef0123456789"),
        token
    ));
    assert!(!is_bearer_token_valid(Some("Bearer wrong"), token));
    assert!(!is_bearer_token_valid(Some("Bearer "), token));
}

#[test]
fn test_http_gateway_auth_cors_and_large_body_e2e() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let vault = Arc::new(Mutex::new(VaultManager::new()));
    let expected_token = get_or_init_gateway_token().to_string();

    let send_raw = |raw_req: String| -> String {
        let mut client = TcpStream::connect(addr).unwrap();
        client.write_all(raw_req.as_bytes()).unwrap();
        let mut out = Vec::new();
        let _ = client.read_to_end(&mut out);
        String::from_utf8_lossy(&out).to_string()
    };

    // Spawn a 3-request server loop
    let v_srv = Arc::clone(&vault);
    let srv_handle = thread::spawn(move || {
        for _ in 0..3 {
            if let Ok((stream, _)) = listener.accept() {
                handle_client(stream, Arc::clone(&v_srv), None);
            }
        }
    });

    // 1. External origin -> 403 Forbidden (no CORS wildcard)
    let resp_403 = send_raw(
        "POST /api/get_vault_status HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://evil.com\r\nContent-Length: 2\r\n\r\n{}".to_string(),
    );
    assert!(resp_403.starts_with("HTTP/1.1 403"));
    assert!(!resp_403.contains("Access-Control-Allow-Origin: *"));

    // 2. Trusted origin without Bearer token -> 401 Unauthorized
    let resp_401 = send_raw(
        "POST /api/get_vault_status HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://localhost:5173\r\nContent-Length: 2\r\n\r\n{}".to_string(),
    );
    assert!(resp_401.starts_with("HTTP/1.1 401"));

    // 3. Trusted origin + valid Bearer + >8KB JSON payload -> 200 OK
    let large_pad = "x".repeat(12 * 1024);
    let large_body = format!("{{\"note\":\"{large_pad}\"}}");
    let resp_200 = send_raw(format!(
        "POST /api/get_vault_status HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://localhost:5173\r\nAuthorization: Bearer {expected_token}\r\nContent-Length: {}\r\n\r\n{large_body}",
        large_body.len()
    ));
    assert!(resp_200.starts_with("HTTP/1.1 200 OK"));
    assert!(resp_200.contains("Access-Control-Allow-Origin: http://localhost:5173"));
    assert!(resp_200.contains("\"is_unlocked\":false"));

    let _ = srv_handle.join();
}
