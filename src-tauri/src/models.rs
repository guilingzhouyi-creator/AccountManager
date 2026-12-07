//! Module: Account & Vault Data Models Schema
//! File Path: src-tauri/src/models.rs
//! Architecture Role: Domain Entities & Data Serialization Contracts
//! Dependencies & Triggers:
//!   - Serialized to encrypted JSON payload in `vault.rs`.
//!   - Passed across IPC boundaries via Tauri commands and Vue stores.
//!
//! Responsibilities:
//!   - Define schema for Google/ChatGPT/Other accounts (`AccountEntity` / `GoogleAccount`).
//!   - Enforce backward-compatible serde attributes (aliased field names, default fallbacks).
//!   - Model vault metadata, TOTP calculation results, and runtime proxy configurations.
//!
//! Exit Semantics & Design Rationale:
//!   - Schema versioning handles field additions without breaking existing encrypted vaults.
//!   - Human-Recoverable Operations Protocol:
//!     - Field Missing: All non-essential fields use `#[serde(default)]` to prevent deserialization failure.
//!   - Agent Quick Reference:
//!     - Primary structs: `GoogleAccount`, `VaultData`, `VaultStatus`, `TotpResult`

use serde::{Deserialize, Serialize};

fn default_account_type() -> String {
    "General".to_string()
}

/// 账号数据实体（兼容历史 Google / ChatGPT / Other 与通用自定义登录入口）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountEntity {
    #[serde(default)]
    pub id: String,

    #[serde(default = "default_account_type")]
    pub account_type: String, // 历史兼容分类 ("General" | "Google" | "ChatGPT" | "Other")

    #[serde(default)]
    pub login_url: String, // 自定义登录入口 URL（为空时回退历史 account_type 默认页）

    #[serde(default, alias = "account")]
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

    #[serde(default, alias = "secret_key")]
    pub two_factor_secret: String,

    #[serde(default, alias = "initial_secret_key")]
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

    #[serde(default, alias = "note")]
    pub notes: String,

    #[serde(default)]
    pub fp_config_json: String,

    #[serde(default)]
    pub proxy_url: String,

    #[serde(default)]
    pub proxy_node: String,

    #[serde(default)]
    pub node_locked: bool,

    #[serde(default, alias = "category", alias = "tag")]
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

/// 向后兼容的别名，确保原有代码无缝编译
pub type GoogleAccount = AccountEntity;
pub type AccountRecord = AccountEntity;

pub const CURRENT_VAULT_SCHEMA_VERSION: u32 = 2;

fn default_vault_version() -> u32 {
    CURRENT_VAULT_SCHEMA_VERSION
}

/// 保险箱内容数据结构（序列化后被 AES-GCM 加密）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultData {
    #[serde(default = "default_vault_version")]
    pub version: u32,
    #[serde(default)]
    pub accounts: Vec<AccountEntity>,
    #[serde(default)]
    pub groups: Vec<String>,
}

impl Default for VaultData {
    fn default() -> Self {
        Self {
            version: 2,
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
