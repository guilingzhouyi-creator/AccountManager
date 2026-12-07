use super::*;
use std::fs;
use std::time::{Duration, SystemTime};

#[test]
fn test_format_timestamp() {
    let ts = SystemTime::UNIX_EPOCH + Duration::from_millis(1700000000123);
    let formatted = format_timestamp(ts);
    assert!(formatted.starts_with("2023-11-14"));
    assert!(formatted.ends_with(".123"));
}

#[test]
fn test_sanitize_sensitive_data() {
    let json_msg = r#"{"account_email":"test@gmail.com","password":"MySuperSecretPassword123!","two_factor_secret":"JBSWY3DPEHPK3PXP"}"#;
    let sanitized = sanitize_sensitive_data(json_msg);
    assert!(!sanitized.contains("MySuperSecretPassword123!"));
    assert!(!sanitized.contains("JBSWY3DPEHPK3PXP"));
    assert!(sanitized.contains("\"password\":\"******\""));
    assert!(sanitized.contains("\"two_factor_secret\":\"******\""));
    assert!(sanitized.contains("test@gmail.com"));

    let oauth_url = "https://accounts.google.com/o/oauth2/auth?code=4/0AVHEtkD9Z8&client_secret=GOCSPX-secret123&scope=email";
    let sanitized_url = sanitize_sensitive_data(oauth_url);
    assert!(!sanitized_url.contains("4/0AVHEtkD9Z8"));
    assert!(!sanitized_url.contains("GOCSPX-secret123"));
    assert!(sanitized_url.contains("code=[REDACTED]"));
    assert!(sanitized_url.contains("client_secret=[REDACTED]"));

    let auth_header = "Authorization: Bearer ya29.a0AfH6SMD_very_secret_token_123456";
    let sanitized_auth = sanitize_sensitive_data(auth_header);
    assert!(!sanitized_auth.contains("ya29.a0AfH6SMD_very_secret_token_123456"));
    assert!(sanitized_auth.contains("Bearer [REDACTED_CREDENTIAL]"));

    let cookie_line =
        "GET / HTTP/1.1\nHost: example.com\nCookie: SID=abc123secret; HSID=def456\r\n";
    let sanitized_cookie = sanitize_sensitive_data(cookie_line);
    assert!(!sanitized_cookie.contains("abc123secret"));
    assert!(sanitized_cookie.contains("[REDACTED_COOKIE]"));

    let deep_vault_json = r#"{"master_key":"mk_topsecret","salt_hex":"001122aabb","totp":"654321","recovery_email":"rec@example.com"}"#;
    let sanitized_vault = sanitize_sensitive_data(deep_vault_json);
    assert!(!sanitized_vault.contains("mk_topsecret"));
    assert!(!sanitized_vault.contains("001122aabb"));
    assert!(!sanitized_vault.contains("654321"));
    assert!(!sanitized_vault.contains("rec@example.com"));
    assert!(sanitized_vault.contains("\"master_key\":\"******\""));
    assert!(sanitized_vault.contains("\"salt_hex\":\"******\""));
    assert!(sanitized_vault.contains("\"totp\":\"******\""));
    assert!(sanitized_vault.contains("\"recovery_email\":\"******\""));

    let deep_query = "https://api.internal/verify?totp=123456&api_key=sk_live_99999&auth=xyz";
    let sanitized_deep_q = sanitize_sensitive_data(deep_query);
    assert!(!sanitized_deep_q.contains("123456"));
    assert!(!sanitized_deep_q.contains("sk_live_99999"));
    assert!(!sanitized_deep_q.contains("xyz"));
    assert!(sanitized_deep_q.contains("totp=[REDACTED]"));
    assert!(sanitized_deep_q.contains("api_key=[REDACTED]"));
    assert!(sanitized_deep_q.contains("auth=[REDACTED]"));
}

#[test]
fn test_log_level_ordering_and_filtering() {
    assert!(LogLevel::Debug < LogLevel::Info);
    assert!(LogLevel::Info < LogLevel::Warn);
    assert!(LogLevel::Warn < LogLevel::Error);

    set_min_log_level(LogLevel::Warn);
    assert_eq!(get_min_log_level(), LogLevel::Warn);

    set_min_log_level(LogLevel::Debug);
    assert_eq!(get_min_log_level(), LogLevel::Debug);
}

#[test]
fn test_file_logger_write_and_flush() {
    let temp_dir = std::env::temp_dir().join(format!("gam_log_test_{}", std::process::id()));
    let log_file = temp_dir.join("test_app.log");
    let _ = fs::remove_dir_all(&temp_dir);

    let mut logger = FileLogger::new(log_file.clone());
    logger.write_entry(
        LogLevel::Info,
        "test.rs",
        42,
        "Unit test message 1: password=secret123",
    );
    logger.write_entry(LogLevel::Error, "test.rs", 43, "Unit test error message");

    assert!(log_file.exists());
    let content = fs::read_to_string(&log_file).unwrap();
    assert!(content.contains("[INFO ]"));
    assert!(content.contains("[ERROR]"));
    assert!(content.contains("Unit test message 1"));
    assert!(!content.contains("secret123"));
    assert!(content.contains("Unit test error message"));

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_scoped_timer_execution() {
    {
        let _t = ScopedTimer::new("test_operation", file!(), line!());
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn test_clean_stale_logs_policy() {
    let pid = std::process::id();
    let temp_dir = std::env::temp_dir().join(format!("gam_retention_test_{pid}"));
    let _ = fs::remove_dir_all(&temp_dir);
    let _ = fs::create_dir_all(&temp_dir);

    let file1 = temp_dir.join("app.1.log");
    let file2 = temp_dir.join("app.2.log");
    let _ = fs::write(&file1, "log content 1");
    let _ = fs::write(&file2, "log content 2");

    let cleaned = clean_stale_logs(&temp_dir).expect("clean_stale_logs should succeed");
    assert_eq!(cleaned, 0);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[cfg(feature = "diagnostics")]
#[test]
fn test_export_diagnostic_bundle_file() {
    let temp_dir = std::env::temp_dir().join(format!("gam_diag_test_{}", std::process::id()));
    let target_file = temp_dir.join("diagnostic_export.txt");
    let _ = fs::remove_dir_all(&temp_dir);

    let res = export_diagnostic_bundle_file(Some(target_file.clone()));
    assert!(res.is_ok());
    assert!(target_file.exists());
    let content = fs::read_to_string(&target_file).unwrap();
    assert!(content.contains("DIAGNOSTIC REPORT"));
    assert!(content.contains("App Version:"));

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_sanitize_utf8_and_diagnostic_code_preservation() {
    let msg =
        "account İ status exit_code=0 status_code=200 profile_code=p123 access_token=tok_abc_123";
    let clean = sanitize_sensitive_data(msg);
    assert!(clean.contains("exit_code=0"));
    assert!(clean.contains("status_code=200"));
    assert!(clean.contains("profile_code=p123"));
    assert!(!clean.contains("tok_abc_123"));
    assert!(clean.contains("access_token=[REDACTED]"));
}

#[test]
fn test_dual_sink_events_jsonl_and_subsystem_inference() {
    let temp_dir = std::env::temp_dir().join(format!("gam_events_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_dir);
    let log_file = temp_dir.join("app.log");

    let mut logger = FileLogger::new(log_file.clone());
    logger.write_entry(
        LogLevel::Warn,
        "proxy/controller.rs",
        12,
        "[PROXIES] controller fallback token=sec_99",
    );
    logger.write_entry(
        LogLevel::Info,
        "browser/launcher.rs",
        88,
        "[BROWSER] launch completed exit_code=0",
    );

    let events_file = temp_dir.join("events.jsonl");
    assert!(events_file.exists());
    let events = read_recent_events_from_log(&log_file, 50);
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].subsystem, "PROXY");
    assert_eq!(events[0].level, "WARN");
    assert!(!events[0].msg.contains("sec_99"));
    assert!(events[0].msg.contains("token=[REDACTED]"));
    assert_eq!(events[1].subsystem, "BROWSER");
    assert!(events[1].msg.contains("exit_code=0"));
    assert_eq!(events[0].session.len(), 8);
    assert!(events[0].tid >= 1);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_clean_stale_logs_handles_jsonl_backups() {
    let temp_dir = std::env::temp_dir().join(format!("gam_jsonl_clean_{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_dir);
    let _ = fs::create_dir_all(&temp_dir);

    let _ = fs::write(temp_dir.join("app.log"), "active log");
    let _ = fs::write(temp_dir.join("events.jsonl"), "{\"msg\":\"ok\"}\n");
    let _ = fs::write(temp_dir.join("events.1.jsonl"), "{\"msg\":\"old\"}\n");

    let cleaned = clean_stale_logs(&temp_dir).expect("clean_stale_logs should pass");
    assert_eq!(cleaned, 0);
    assert!(temp_dir.join("app.log").exists());
    assert!(temp_dir.join("events.jsonl").exists());

    let _ = fs::remove_dir_all(&temp_dir);
}

#[cfg(feature = "diagnostics")]
#[test]
fn test_generate_agent_diagnostic_json_structure() {
    let report = generate_agent_diagnostic_json();
    assert_eq!(report.schema, "gam-agent-diagnostics/v1");
    assert_eq!(report.session_id.len(), 8);
    assert!(!report.version.version.is_empty());
    assert!(!report.system.os.is_empty());
    assert!(report.storage.log_file_path.contains("app.log"));
    assert!(report.storage.events_file_path.contains("events.jsonl"));
}

#[test]
fn test_runtime_log_coalescing_and_flush() {
    let temp_dir = std::env::temp_dir().join(format!("gam_coalesce_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_dir);
    let log_file = temp_dir.join("app.log");

    let mut logger = FileLogger::new(log_file.clone());
    let before_suppressed = SUPPRESSED_DUPLICATES_TOTAL.load(Ordering::Relaxed);
    for _ in 0..5 {
        logger.write_entry(LogLevel::Info, "proxy/probe.rs", 10, "[PROXY] poll ok");
    }
    // Changing message flushes the coalesced x4 repeat summary
    logger.write_entry(
        LogLevel::Info,
        "proxy/probe.rs",
        11,
        "[PROXY] state changed",
    );
    assert!(!logger.flush_coalesced());

    let lines = read_recent_logs_from_path(&log_file, 50);
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("[PROXY] poll ok"));
    assert!(lines[1].contains("[DEDUP x4]"));
    assert!(lines[2].contains("[PROXY] state changed"));

    let events = read_recent_events_from_log(&log_file, 50);
    assert_eq!(events.len(), 3);
    assert_eq!(events[1].repeat_count, Some(4));
    assert!(SUPPRESSED_DUPLICATES_TOTAL.load(Ordering::Relaxed) >= before_suppressed + 4);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_gzip_rotation_and_transparent_archive_reading() {
    let temp_dir =
        std::env::temp_dir().join(format!("gam_gzip_rotate_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_dir);
    let log_file = temp_dir.join("app.log");

    let mut logger = FileLogger::new(log_file.clone());
    for i in 0..8 {
        logger.write_entry(
            LogLevel::Info,
            "browser/launcher.rs",
            100 + i,
            &format!("[BROWSER] Launched sandbox {i} with padded diagnostic payload to trigger gzip rotation boundary cleanly"),
        );
        logger.rotate_if_needed_with_limit(256);
    }
    logger.flush_coalesced();

    let gz_app_1 = temp_dir.join("app.1.log.gz");
    let gz_events_1 = temp_dir.join("events.1.jsonl.gz");
    assert!(
        gz_app_1.exists(),
        "app.1.log.gz should be created upon rotation"
    );
    assert!(
        gz_events_1.exists(),
        "events.1.jsonl.gz should be created upon rotation"
    );

    let restored_logs = read_recent_logs_from_path(&log_file, 500);
    assert!(
        restored_logs
            .iter()
            .any(|l| l.contains("Launched sandbox 0"))
            && restored_logs
                .iter()
                .any(|l| l.contains("Launched sandbox 7")),
        "transparent reader must reconstruct rotated .gz archives in order"
    );

    let restored_events = read_recent_events_from_log(&log_file, 500);
    assert!(restored_events
        .iter()
        .any(|e| e.msg.contains("Launched sandbox 0")));
    assert!(restored_events
        .iter()
        .any(|e| e.msg.contains("Launched sandbox 7")));

    for i in 8..14 {
        logger.write_entry(
            LogLevel::Info,
            "browser/launcher.rs",
            100 + i,
            &format!("[BROWSER] Launched sandbox {i} with padded diagnostic payload to trigger gzip rotation boundary cleanly"),
        );
        logger.rotate_if_needed_with_limit(256);
    }
    assert!(temp_dir.join("app.5.log.gz").exists());
    assert!(!temp_dir.join("app.6.log.gz").exists());

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_log_maintenance_compresses_backups_and_cleans_tmp() {
    let temp_dir = std::env::temp_dir().join(format!("gam_maint_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_dir);
    let _ = fs::create_dir_all(&temp_dir);

    let _ = fs::write(
        temp_dir.join("app.log"),
        "[2026-11-20 00:00:00.000] [INFO ] active\n",
    );
    let _ = fs::write(temp_dir.join("events.jsonl"), "{}\n");
    let _ = fs::write(temp_dir.join("app.1.log"), "repeated line ".repeat(64));
    let _ = fs::write(
        temp_dir.join("events.1.jsonl"),
        "{\"ts\":\"t\"}\n".repeat(32),
    );

    let report = run_log_maintenance_in_dir(&temp_dir).expect("maintenance should succeed");
    assert_eq!(report.compressed_files, 2);
    assert!(report.saved_bytes > 0);
    assert!(!temp_dir.join("app.1.log").exists());
    assert!(!temp_dir.join("events.1.jsonl").exists());
    assert!(temp_dir.join("app.1.log.gz").exists());
    assert!(temp_dir.join("events.1.jsonl.gz").exists());
    assert_eq!(report.compressed_count, 2);
    assert_eq!(report.archive_count, 2);

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_subsystem_inference_extended_tags() {
    assert_eq!(
        infer_subsystem("main.rs", "[MACOS-OPENED] Dispatch"),
        "SHIM"
    );
    assert_eq!(
        infer_subsystem("window_state.rs", "[WINDOW] Saved bounds"),
        "WINDOW"
    );
    assert_eq!(
        infer_subsystem("logger/mod.rs", "[LOGGER] Rotated file"),
        "LOGGER"
    );
    assert_eq!(infer_subsystem("main.rs", "[VERSION] v0.2.3"), "VERSION");
    assert_eq!(infer_subsystem("main.rs", "[CLI] Missing flag"), "CLI");
    assert_eq!(
        infer_subsystem("logger/mod.rs", "[FATAL PANIC] oops"),
        "PANIC"
    );
    assert_eq!(infer_subsystem("main.rs", "[LIFECYCLE] Shutdown"), "MAIN");
    assert_eq!(
        infer_subsystem("proxy/controller.rs", "[PROXIES] Switched"),
        "PROXY"
    );
}

#[test]
fn test_window_state_is_ascii_english() {
    let state_summary = crate::window_state::WindowState::default().to_string();
    assert!(
        state_summary.is_ascii(),
        "WindowState Display must stay ASCII English: {state_summary}"
    );
}

#[cfg(feature = "diagnostics")]
#[test]
fn test_agent_diagnostics_are_ascii_english() {
    let diag = generate_agent_diagnostic_json();
    assert!(
        diag.proxy.client_name.is_ascii(),
        "Agent diagnostic proxy.client_name must stay ASCII English: {}",
        diag.proxy.client_name
    );
    for anomaly in &diag.anomalies {
        assert!(
            anomaly.message.is_ascii()
                && anomaly.hint.is_ascii()
                && anomaly.subsystem.is_ascii()
                && anomaly.code.is_ascii(),
            "DiagnosticAnomaly must stay strictly ASCII English: {:?}",
            anomaly
        );
    }
}

fn collect_rust_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_sources(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn test_backend_log_invocations_are_strictly_ascii() {
    let src_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut rs_files = Vec::new();
    collect_rust_sources(&src_root, &mut rs_files);
    assert!(
        !rs_files.is_empty(),
        "Expected Rust source files under src/"
    );

    let macros = ["log_info!(", "log_warn!(", "log_error!(", "log_debug!("];
    for file in rs_files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        let bytes = content.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            let matched = macros.iter().find(|&&m| {
                bytes[i..].starts_with(m.as_bytes())
                    && (i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_'))
            });
            if let Some(&macro_prefix) = matched {
                let start = i;
                i += macro_prefix.len();
                let mut depth = 1usize;
                let mut in_string = false;
                let mut escaped = false;
                while i < bytes.len() && depth > 0 {
                    let b = bytes[i];
                    if in_string {
                        if escaped {
                            escaped = false;
                        } else if b == b'\\' {
                            escaped = true;
                        } else if b == b'"' {
                            in_string = false;
                        }
                    } else if b == b'"' {
                        in_string = true;
                    } else if b == b'(' {
                        depth += 1;
                    } else if b == b')' {
                        depth -= 1;
                    }
                    i += 1;
                }
                let call_slice = &content[start..i];
                assert!(
                    call_slice.is_ascii(),
                    "Non-ASCII character found in backend log call in {}: {call_slice}",
                    file.display()
                );
            } else {
                i += 1;
            }
        }
    }
}
