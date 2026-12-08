//! Module: Quarantined One-Way Forward Vault & Schema Upgrader
//! File Path: src-tauri/src/legacy_upgrade.rs
//! Architecture Role: Isolated Pre-v0.3.0 Ingestion & Anti-Downgrade Sealer
//! Responsibilities:
//!   - Decrypt/normalize legacy GACV v1 (Schema V1/V2) vaults once into AMVT v2 + Schema v3.
//!   - Preserve an encrypted cold backup (`<vault>.v02_archive.bak`) prior to atomic promotion.
//!   - Backfill missing UUIDs, timestamps, and explicit `login_url` fields while stripping old key aliases.
//!   - Reject any attempt to open a newer schema or higher `min_app_version` with an older binary.

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

use crate::models::{compare_semver, CURRENT_VAULT_SCHEMA_VERSION};
use crate::vault::VaultError;

fn default_legacy_login_url(account_type: &str) -> Option<&'static str> {
    if account_type.eq_ignore_ascii_case("google") {
        Some("https://accounts.google.com/")
    } else if account_type.eq_ignore_ascii_case("chatgpt") {
        Some("https://chatgpt.com/")
    } else {
        None
    }
}

fn move_alias_key(
    acc_obj: &mut serde_json::Map<String, serde_json::Value>,
    old_key: &str,
    new_key: &str,
) -> bool {
    if let Some(val) = acc_obj.remove(old_key) {
        if !acc_obj.contains_key(new_key)
            || acc_obj
                .get(new_key)
                .and_then(|v| v.as_str())
                .map(|s| s.is_empty())
                .unwrap_or(false)
        {
            acc_obj.insert(new_key.to_string(), val);
        }
        return true;
    }
    false
}

/// 持久化只读冷备份 `<vault>.v02_archive.bak`（仅在升级旧库前保留原密文快照）
pub fn write_legacy_vault_cold_archive(
    vault_path: &Path,
    legacy_raw_bytes: &[u8],
) -> Result<(), std::io::Error> {
    let archive_path = PathBuf::from(format!("{}.v02_archive.bak", vault_path.display()));
    if archive_path.exists() {
        return Ok(());
    }
    if let Some(parent) = archive_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp_path = archive_path.with_extension(format!(
        "tmp_{}",
        Uuid::new_v4().to_string().replace('-', "")
    ));
    {
        let mut f = File::create(&tmp_path)?;
        f.write_all(legacy_raw_bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp_path, &archive_path)?;
    Ok(())
}

/// 单向向前升迁与字段补全：仅允许 `< v3 -> v3` 补全并封存版本下限，严禁降级兼容
pub fn upgrade_and_complete_vault_json(
    raw: &mut serde_json::Value,
    is_legacy_container: bool,
    now_ts: i64,
    current_app_ver: &str,
) -> Result<bool, VaultError> {
    let obj = raw.as_object_mut().ok_or_else(|| {
        VaultError::Serialization(serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "保险箱解密数据非有效 JSON 对象",
        )))
    })?;

    let schema_version = obj
        .get("version")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or(1);

    if schema_version > CURRENT_VAULT_SCHEMA_VERSION {
        return Err(VaultError::UnsupportedSchemaVersion(schema_version));
    }

    if let Some(min_ver) = obj.get("min_app_version").and_then(|v| v.as_str()) {
        let trimmed = min_ver.trim();
        if !trimmed.is_empty() && compare_semver(trimmed, current_app_ver) == Ordering::Greater {
            return Err(VaultError::DowngradeBlocked(trimmed.to_string()));
        }
    }

    let needs_upgrade = is_legacy_container || schema_version < CURRENT_VAULT_SCHEMA_VERSION;
    let mut modified = needs_upgrade;

    if !obj.contains_key("groups") || !obj["groups"].is_array() {
        obj.insert("groups".to_string(), serde_json::json!([]));
        modified = true;
    }

    let missing_vault_id = obj
        .get("vault_id")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().is_empty())
        .unwrap_or(true);
    if missing_vault_id {
        obj.insert(
            "vault_id".to_string(),
            serde_json::json!(Uuid::new_v4().to_string()),
        );
        modified = true;
    }

    if let Some(accounts_val) = obj.get_mut("accounts") {
        if let Some(accounts) = accounts_val.as_array_mut() {
            for acc in accounts {
                let Some(acc_obj) = acc.as_object_mut() else {
                    continue;
                };

                // 1. 清除并转写历史字段别名 -> Schema v3 标准键名
                if move_alias_key(acc_obj, "account", "account_email") {
                    modified = true;
                }
                if move_alias_key(acc_obj, "secret_key", "two_factor_secret") {
                    modified = true;
                }
                if move_alias_key(acc_obj, "initial_secret_key", "initial_two_factor_secret") {
                    modified = true;
                }
                if move_alias_key(acc_obj, "note", "notes") {
                    modified = true;
                }
                if move_alias_key(acc_obj, "category", "group") {
                    modified = true;
                }
                if move_alias_key(acc_obj, "tag", "group") {
                    modified = true;
                }

                // 2. 补齐唯一 ID 与时间字段
                if acc_obj
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true)
                {
                    acc_obj.insert(
                        "id".to_string(),
                        serde_json::json!(Uuid::new_v4().to_string()),
                    );
                    modified = true;
                }
                if !acc_obj.contains_key("created_at")
                    || acc_obj
                        .get("created_at")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                        == 0
                {
                    acc_obj.insert("created_at".to_string(), serde_json::json!(now_ts));
                    modified = true;
                }
                if !acc_obj.contains_key("updated_at")
                    || acc_obj
                        .get("updated_at")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                        == 0
                {
                    acc_obj.insert("updated_at".to_string(), serde_json::json!(now_ts));
                    modified = true;
                }

                // 3. 补齐 Schema v2/v3 基础字段与初始 2FA 快照
                if !acc_obj.contains_key("group") {
                    acc_obj.insert("group".to_string(), serde_json::json!(""));
                    modified = true;
                }
                if !acc_obj.contains_key("proxy_node") {
                    acc_obj.insert("proxy_node".to_string(), serde_json::json!(""));
                    modified = true;
                }
                if !acc_obj.contains_key("node_locked") {
                    acc_obj.insert("node_locked".to_string(), serde_json::json!(false));
                    modified = true;
                }
                if !acc_obj.contains_key("initial_two_factor_secret") {
                    let curr_secret = acc_obj
                        .get("two_factor_secret")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    acc_obj.insert(
                        "initial_two_factor_secret".to_string(),
                        serde_json::json!(curr_secret),
                    );
                    modified = true;
                }
                if !acc_obj.contains_key("twofa_modified") {
                    acc_obj.insert("twofa_modified".to_string(), serde_json::json!(false));
                    modified = true;
                }
                if !acc_obj.contains_key("password_modified") {
                    acc_obj.insert("password_modified".to_string(), serde_json::json!(false));
                    modified = true;
                }

                // 4. 补全 login_url（根据历史 account_type 固化显式登录入口，彻底摆脱运行时隐式猜测）
                let acc_type = acc_obj
                    .get("account_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("General")
                    .trim()
                    .to_string();
                if acc_type.is_empty() {
                    acc_obj.insert("account_type".to_string(), serde_json::json!("General"));
                    modified = true;
                }
                let missing_login_url = acc_obj
                    .get("login_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true);
                if missing_login_url {
                    if let Some(default_url) = default_legacy_login_url(&acc_type) {
                        acc_obj.insert("login_url".to_string(), serde_json::json!(default_url));
                        modified = true;
                    }
                }
            }
        }
    }

    if needs_upgrade {
        if obj
            .get("upgraded_from_version")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            == 0
        {
            obj.insert(
                "upgraded_from_version".to_string(),
                serde_json::json!(schema_version),
            );
        }
        obj.insert("upgraded_at".to_string(), serde_json::json!(now_ts));
        obj.insert(
            "min_app_version".to_string(),
            serde_json::json!(current_app_ver),
        );
        obj.insert(
            "version".to_string(),
            serde_json::json!(CURRENT_VAULT_SCHEMA_VERSION),
        );
        modified = true;
    } else if !obj.contains_key("min_app_version") {
        obj.insert(
            "min_app_version".to_string(),
            serde_json::json!(current_app_ver),
        );
        modified = true;
    }

    Ok(modified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::LEGACY_VAULT_MAGIC_BYTES;
    use crate::crypto::{
        decrypt_vault, derive_key, fill_random_bytes, generate_salt, inspect_vault_header,
        VaultContainerKind, NONCE_LEN,
    };
    use crate::models::VaultData;
    use crate::vault::VaultManager;
    use aes_gcm::aead::{Aead, KeyInit};
    use aes_gcm::{Aes256Gcm, Nonce};

    #[test]
    fn test_one_way_legacy_v1_completion_and_alias_retirement() {
        let mut raw = serde_json::json!({
            "version": 1,
            "accounts": [{
                "account": "legacy@gmail.com",
                "password": "secret_pwd",
                "secret_key": "JBSWY3DPEHPK3PXP",
                "note": "legacy note",
                "tag": "老账号",
                "account_type": "Google"
            }]
        });

        let modified =
            upgrade_and_complete_vault_json(&mut raw, true, 1_700_000_000, "0.3.0").unwrap();
        assert!(modified);
        assert_eq!(raw["version"], CURRENT_VAULT_SCHEMA_VERSION);
        assert_eq!(raw["min_app_version"], "0.3.0");
        assert_eq!(raw["upgraded_from_version"], 1);
        assert!(!raw["vault_id"].as_str().unwrap().is_empty());

        let acc = &raw["accounts"][0];
        assert!(acc.get("account").is_none());
        assert!(acc.get("secret_key").is_none());
        assert!(acc.get("note").is_none());
        assert!(acc.get("tag").is_none());
        assert_eq!(acc["account_email"], "legacy@gmail.com");
        assert_eq!(acc["two_factor_secret"], "JBSWY3DPEHPK3PXP");
        assert_eq!(acc["initial_two_factor_secret"], "JBSWY3DPEHPK3PXP");
        assert_eq!(acc["notes"], "legacy note");
        assert_eq!(acc["group"], "老账号");
        assert_eq!(acc["login_url"], "https://accounts.google.com/");
        assert!(!acc["id"].as_str().unwrap().is_empty());

        // Must cleanly deserialize into strict canonical V3 VaultData
        let parsed: VaultData = serde_json::from_value(raw).unwrap();
        assert_eq!(parsed.version, 3);
        assert_eq!(parsed.accounts[0].account_email, "legacy@gmail.com");
    }

    #[test]
    fn test_downgrade_blocked_on_higher_min_app_version() {
        let mut raw = serde_json::json!({
            "version": 3,
            "min_app_version": "9.9.0",
            "accounts": [],
            "groups": []
        });
        let err =
            upgrade_and_complete_vault_json(&mut raw, false, 1_700_000_000, "0.3.0").unwrap_err();
        assert!(matches!(err, VaultError::DowngradeBlocked(v) if v == "9.9.0"));
    }

    #[test]
    fn test_legacy_gacv_v1_unlock_upgrades_irreversibly_to_amvt_v2() {
        let temp_dir = std::env::temp_dir().join(format!("am_gacv_upgrade_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).unwrap();
        let vault_path = temp_dir.join("accounts.vault");
        let password = "UpgradeMasterPwd!2026";

        // Build authentic legacy GACV v1 vault file
        let legacy_json = serde_json::json!({
            "version": 2,
            "groups": ["老组"],
            "accounts": [{
                "id": "",
                "account_type": "ChatGPT",
                "account_email": "gpt@example.com",
                "password": "gpt_password",
                "two_factor_secret": "JBSWY3DPEHPK3PXP",
                "group": "老组"
            }]
        });
        let salt = generate_salt().unwrap();
        let key = derive_key(password, &salt).unwrap();
        let mut nonce = [0u8; NONCE_LEN];
        fill_random_bytes(&mut nonce).unwrap();
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let ct = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                serde_json::to_vec(&legacy_json).unwrap().as_slice(),
            )
            .unwrap();
        let mut gacv_blob = Vec::new();
        gacv_blob.extend_from_slice(LEGACY_VAULT_MAGIC_BYTES);
        gacv_blob.extend_from_slice(&1u16.to_be_bytes());
        gacv_blob.extend_from_slice(&salt);
        gacv_blob.extend_from_slice(&nonce);
        gacv_blob.extend_from_slice(&ct);
        fs::write(&vault_path, &gacv_blob).unwrap();

        // Unlock with v0.3.0 VaultManager -> auto-upgrades & archives cold backup
        let mut mgr = VaultManager::new();
        let count = mgr.unlock_vault(&vault_path, password).unwrap();
        assert_eq!(count, 1);
        let acc = &mgr.list_accounts().unwrap()[0];
        assert_eq!(acc.login_url, "https://chatgpt.com/");
        assert!(!acc.id.is_empty());
        mgr.lock_vault();

        // Cold backup exists, and active file is now AMVT v2 unreadable by legacy decryptor
        let archive_path = PathBuf::from(format!("{}.v02_archive.bak", vault_path.display()));
        assert!(archive_path.is_file());
        let upgraded_bytes = fs::read(&vault_path).unwrap();
        assert_eq!(
            inspect_vault_header(&upgraded_bytes),
            VaultContainerKind::AmvtV2
        );
        assert!(crate::crypto::decrypt_legacy_gacv_v1(password, &upgraded_bytes).is_err());
        assert!(decrypt_vault(password, &upgraded_bytes).is_ok());

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
