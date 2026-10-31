use serde::{Deserialize, Serialize};

/// 谷歌账号数据实体
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GoogleAccount {
    pub id: String,
    pub account_email: String,
    pub account_name: String,
    pub password: String,
    pub recovery_email: String,
    pub recovery_phone: String,
    pub two_factor_secret: String,
    pub notes: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 保险箱内容数据结构（序列化后被 AES-GCM 加密）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VaultData {
    pub version: u32,
    pub accounts: Vec<GoogleAccount>,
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
