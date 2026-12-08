//! Module: Account & Vault Data Models Schema (v3 Non-Downgradable Contract)
//! File Path: src-tauri/src/models.rs
//! Architecture Role: Domain Entities & Canonical Serialization Contracts

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

fn default_account_type() -> String {
    "General".to_string()
}

/// 账号数据实体（Schema v3 标准规范结构；已彻底退役历史 GoogleAccount 别名与旧 Serde 字段别名）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountEntity {
    #[serde(default)]
    pub id: String,

    #[serde(default = "default_account_type")]
    pub account_type: String,

    #[serde(default)]
    pub login_url: String,

    #[serde(default)]
    pub account_email: String,

    #[serde(default)]
    pub account_name: String,

    #[serde(default)]
    pub password: String,

    #[serde(default)]
    pub password_modified: bool,

    #[serde(default)]
    pub recovery_email: String,

    #[serde(default)]
    pub recovery_phone: String,

    #[serde(default)]
    pub two_factor_secret: String,

    #[serde(default)]
    pub initial_two_factor_secret: String,

    #[serde(default)]
    pub twofa_modified: bool,

    #[serde(default)]
    pub purchase_date: String,

    #[serde(default)]
    pub deactivated_date: String,

    #[serde(default)]
    pub reg_year: String,

    #[serde(default)]
    pub reg_region: String,

    #[serde(default)]
    pub notes: String,

    #[serde(default)]
    pub fp_config_json: String,

    #[serde(default)]
    pub proxy_url: String,

    #[serde(default)]
    pub proxy_node: String,

    #[serde(default)]
    pub node_locked: bool,

    #[serde(default)]
    pub group: String,

    #[serde(default)]
    pub oauth_authorized: bool,

    #[serde(default)]
    pub oauth_authorized_at: i64,

    #[serde(default)]
    pub created_at: i64,

    #[serde(default)]
    pub updated_at: i64,
}

impl Default for AccountEntity {
    fn default() -> Self {
        Self {
            id: String::new(),
            account_type: default_account_type(),
            login_url: String::new(),
            account_email: String::new(),
            account_name: String::new(),
            password: String::new(),
            password_modified: false,
            recovery_email: String::new(),
            recovery_phone: String::new(),
            two_factor_secret: String::new(),
            initial_two_factor_secret: String::new(),
            twofa_modified: false,
            purchase_date: String::new(),
            deactivated_date: String::new(),
            reg_year: String::new(),
            reg_region: String::new(),
            notes: String::new(),
            fp_config_json: String::new(),
            proxy_url: String::new(),
            proxy_node: String::new(),
            node_locked: false,
            group: String::new(),
            oauth_authorized: false,
            oauth_authorized_at: 0,
            created_at: 0,
            updated_at: 0,
        }
    }
}

pub const CURRENT_VAULT_SCHEMA_VERSION: u32 = 3;

fn default_vault_version() -> u32 {
    CURRENT_VAULT_SCHEMA_VERSION
}

fn default_min_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

pub fn parse_semver_triplet(ver: &str) -> (u64, u64, u64) {
    let trimmed = ver.trim().trim_start_matches('v');
    let core = trimmed.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

pub fn compare_semver(a: &str, b: &str) -> Ordering {
    parse_semver_triplet(a).cmp(&parse_semver_triplet(b))
}

/// 保险箱内容数据结构（Schema v3：携带不可降级版本锁与唯一库标识）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultData {
    #[serde(default = "default_vault_version")]
    pub version: u32,
    #[serde(default)]
    pub vault_id: String,
    #[serde(default = "default_min_app_version")]
    pub min_app_version: String,
    #[serde(default)]
    pub upgraded_from_version: u32,
    #[serde(default)]
    pub upgraded_at: i64,
    #[serde(default)]
    pub accounts: Vec<AccountEntity>,
    #[serde(default)]
    pub groups: Vec<String>,
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            version: CURRENT_VAULT_SCHEMA_VERSION,
            vault_id: String::new(),
            min_app_version: default_min_app_version(),
            upgraded_from_version: 0,
            upgraded_at: 0,
            accounts: Vec::new(),
            groups: Vec::new(),
        }
    }
}

/// 2FA 动态验证码结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpResult {
    pub code: String,
    pub remaining_seconds: u64,
    pub period: u64,
}

/// 保险箱基本状态摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStatus {
    pub is_unlocked: bool,
    pub vault_path: Option<String>,
    pub account_count: usize,
}
