//! Module: Vault Storage & Account State Manager
//! File Path: src-tauri/src/vault.rs
//! Architecture Role: Domain Repository & Vault Lifecycle Orchestrator
//! Dependencies & Triggers:
//!   - Interacts with `crypto.rs` for AES-256-GCM / Argon2id encryption.
//!   - Commanded by `commands.rs` for CRUD operations on Google accounts.
//!   - Uses atomic file writes (temporary file + rename) for safe persistence.
//!
//! Responsibilities:
//!   - Manage vault lifecycle: creation, unlock, lock, auto-lock timeouts, and persistence.
//!   - Maintain thread-safe in-memory cache of decrypted `VaultData`.
//!   - Enforce atomicity on disk writes to prevent partial-write file corruption.
//!   - Clear memory encryption keys via zeroize upon lock or drop.
//!
//! Exit Semantics & Design Rationale:
//!   - Operations fail with explicit `VaultError` enums without partial disk corruption.
//!   - Human-Recoverable Operations Protocol:
//!     - Atomic Write Failure: Temporary files (`.tmp`) can be inspected if disk crashed mid-write.
//!     - Backup Generation: Writes to `.bak` before modifying existing vault files.
//!   - Agent Quick Reference:
//!     - Primary struct: `VaultManager`
//!     - Status inquiry: `get_status() -> VaultStatus`
//!     - Persistence: `save_to_file()` using atomic swap

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;
use uuid::Uuid;
use zeroize::Zeroize;

use crate::crypto::{
    decrypt_vault_and_extract_key, derive_key, encrypt_vault, encrypt_vault_with_key,
    generate_salt, CryptoError,
};
use crate::models::{GoogleAccount, VaultData, VaultStatus};

#[derive(Error, Debug)]
pub enum VaultError {
    #[error("保险箱尚未解锁")]
    NotUnlocked,

    #[error("保险箱已解锁，请勿重复解锁")]
    AlreadyUnlocked,

    #[error("主密码不能为空")]
    EmptyPassword,

    #[error("指定路径已存在保险箱文件: {0}")]
    FileAlreadyExists(String),

    #[error("指定保险箱文件不存在: {0}")]
    FileNotFound(String),

    #[error("文件 I/O 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("密码学错误: {0}")]
    Crypto(#[from] CryptoError),

    #[error("JSON 序列化/反序列化错误: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("未找到目标账号 (ID: {0})")]
    AccountNotFound(String),

    #[error("账号已锁定代理节点，如需更换请先解除锁定")]
    NodeLocked,

    #[error("检测到来自更高版本程序的保险箱数据 (Schema v{0})，请升级本管理器以防止数据降级损坏")]
    UnsupportedSchemaVersion(u32),
}

/// 内存中的保险箱管理上下文
#[derive(Default)]
pub struct VaultManager {
    vault_path: Option<PathBuf>,
    master_password: Option<String>,
    master_key: Option<[u8; 32]>,
    salt: Option<[u8; 32]>,
    data: Option<VaultData>,
}

fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 保险箱数据 Schema 自动迁移管道 (解密后、反序列化前执行，向下兼容与向前防护)
pub fn migrate_vault_schema(raw: &mut serde_json::Value) -> Result<bool, VaultError> {
    let obj = raw.as_object_mut().ok_or_else(|| {
        VaultError::Serialization(serde_json::Error::io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "保险箱解密数据非有效 JSON 对象",
        )))
    })?;

    let version = obj
        .get("version")
        .and_then(|v| v.as_u64())
        .map(|v| v as u32)
        .unwrap_or(1);

    // 防破坏屏障：若保险箱由更高版本创建，拒绝盲目降级落盘以防止丢失高版本专有字段
    if version > crate::models::CURRENT_VAULT_SCHEMA_VERSION {
        return Err(VaultError::UnsupportedSchemaVersion(version));
    }

    let mut modified = false;

    // V1 -> V2 迁移: 补齐 groups 数组以及每个账号的分组、节点锁定与二次验证修改标记
    if version < 2 {
        if !obj.contains_key("groups") || !obj["groups"].is_array() {
            obj.insert("groups".to_string(), serde_json::json!([]));
        }

        if let Some(accounts_val) = obj.get_mut("accounts") {
            if let Some(accounts) = accounts_val.as_array_mut() {
                for acc in accounts {
                    if let Some(acc_obj) = acc.as_object_mut() {
                        if !acc_obj.contains_key("group") {
                            acc_obj.insert("group".to_string(), serde_json::json!(""));
                        }
                        if !acc_obj.contains_key("proxy_node") {
                            acc_obj.insert("proxy_node".to_string(), serde_json::json!(""));
                        }
                        if !acc_obj.contains_key("node_locked") {
                            acc_obj.insert("node_locked".to_string(), serde_json::json!(false));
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
                        }
                        if !acc_obj.contains_key("twofa_modified") {
                            acc_obj.insert("twofa_modified".to_string(), serde_json::json!(false));
                        }
                        if !acc_obj.contains_key("password_modified") {
                            acc_obj
                                .insert("password_modified".to_string(), serde_json::json!(false));
                        }
                    }
                }
            }
        }

        obj.insert("version".to_string(), serde_json::json!(2));
        modified = true;
    }

    Ok(modified)
}

impl Drop for VaultManager {
    fn drop(&mut self) {
        self.lock_vault();
    }
}

impl VaultManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// 获取当前保险箱状态摘要
    pub fn get_status(&self) -> VaultStatus {
        VaultStatus {
            is_unlocked: self.data.is_some()
                && (self.master_password.is_some() || self.master_key.is_some()),
            vault_path: self
                .vault_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            account_count: self.data.as_ref().map(|d| d.accounts.len()).unwrap_or(0),
        }
    }

    /// 创建并初始化一个全新加密 Vault 文件
    pub fn create_vault(&mut self, path: &Path, password: &str) -> Result<(), VaultError> {
        if password.trim().is_empty() {
            return Err(VaultError::EmptyPassword);
        }
        if path.exists() {
            return Err(VaultError::FileAlreadyExists(
                path.to_string_lossy().to_string(),
            ));
        }

        let initial_data = VaultData {
            version: crate::models::CURRENT_VAULT_SCHEMA_VERSION,
            accounts: Vec::new(),
            groups: Vec::new(),
        };

        // 派生 Master Key 并加密
        let salt = generate_salt()?;
        let key = derive_key(password, &salt)?;
        let mut json_bytes = serde_json::to_vec(&initial_data)?;
        let encrypted_res = encrypt_vault_with_key(&key, &salt, &json_bytes);
        json_bytes.zeroize();
        let encrypted_bytes = encrypted_res?;

        // 崩溃安全原子写入
        atomic_write_file(path, &encrypted_bytes)?;

        // 挂载到内存解锁状态，缓存 Master Key
        self.vault_path = Some(path.to_path_buf());
        self.master_password = Some(password.to_string());
        self.master_key = Some(key);
        self.salt = Some(salt);
        self.data = Some(initial_data);

        Ok(())
    }

    /// 解锁现有 Vault 文件（提取 Master Key 并在内存中保持 AES-256-GCM 极速加密能力）
    pub fn unlock_vault(&mut self, path: &Path, password: &str) -> Result<usize, VaultError> {
        if password.trim().is_empty() {
            return Err(VaultError::EmptyPassword);
        }
        if !path.exists() {
            return Err(VaultError::FileNotFound(path.to_string_lossy().to_string()));
        }

        let file_bytes = fs::read(path)?;
        let (mut decrypted_bytes, key, salt) =
            decrypt_vault_and_extract_key(password, &file_bytes)?;
        let raw_val_res = serde_json::from_slice::<serde_json::Value>(&decrypted_bytes);
        decrypted_bytes.zeroize();
        let mut raw_val = raw_val_res?;
        let migrated = migrate_vault_schema(&mut raw_val)?;
        let data: VaultData = serde_json::from_value(raw_val)?;

        let count = data.accounts.len();
        self.vault_path = Some(path.to_path_buf());
        self.master_password = Some(password.to_string());
        self.master_key = Some(key);
        self.salt = Some(salt);
        self.data = Some(data);

        if migrated {
            crate::log_info!(
                "[VAULT] Auto-migrated vault schema to v{}; persisting lossless upgrade",
                crate::models::CURRENT_VAULT_SCHEMA_VERSION
            );
            let _ = self.persist();
        }

        Ok(count)
    }

    /// 锁定保险箱，立即擦除内存中密码、派生主密钥、盐值与全量账号明文凭据
    pub fn lock_vault(&mut self) {
        if let Some(mut pwd) = self.master_password.take() {
            pwd.zeroize();
        }
        if let Some(mut key) = self.master_key.take() {
            key.zeroize();
        }
        if let Some(mut salt) = self.salt.take() {
            salt.zeroize();
        }
        if let Some(mut data) = self.data.take() {
            for acc in &mut data.accounts {
                acc.password.zeroize();
                acc.recovery_email.zeroize();
                acc.recovery_phone.zeroize();
                acc.two_factor_secret.zeroize();
                acc.initial_two_factor_secret.zeroize();
                acc.notes.zeroize();
                acc.fp_config_json.zeroize();
            }
            data.accounts.clear();
        }
        self.vault_path = None;
    }

    /// 修改主密码并重加密整个保险箱（轮转随机盐与 Argon2id 主密钥，自动留存旧版加密快照）
    pub fn change_master_password(
        &mut self,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), VaultError> {
        if new_password.trim().is_empty() {
            return Err(VaultError::EmptyPassword);
        }
        let stored_pwd = self
            .master_password
            .as_deref()
            .ok_or(VaultError::NotUnlocked)?;
        if !Self::constant_time_str_eq(stored_pwd, current_password) {
            return Err(VaultError::Crypto(CryptoError::DecryptionFailed));
        }

        let path = self.vault_path.as_ref().ok_or(VaultError::NotUnlocked)?;
        let data = self.data.as_ref().ok_or(VaultError::NotUnlocked)?;

        let new_salt = generate_salt()?;
        let new_key = derive_key(new_password, &new_salt)?;
        let mut json_bytes = serde_json::to_vec(data)?;
        let encrypted_res = encrypt_vault_with_key(&new_key, &new_salt, &json_bytes);
        json_bytes.zeroize();
        let encrypted_bytes = encrypted_res?;

        Self::rotate_vault_backups(path);
        atomic_write_file(path, &encrypted_bytes)?;

        if let Some(mut old_pwd) = self.master_password.replace(new_password.to_string()) {
            old_pwd.zeroize();
        }
        if let Some(mut old_key) = self.master_key.replace(new_key) {
            old_key.zeroize();
        }
        if let Some(mut old_salt) = self.salt.replace(new_salt) {
            old_salt.zeroize();
        }

        crate::log_info!("[VAULT] Vault master password updated and master key rotated");
        Ok(())
    }

    fn constant_time_str_eq(a: &str, b: &str) -> bool {
        let ab = a.as_bytes();
        let bb = b.as_bytes();
        let max_len = ab.len().max(bb.len());
        let mut diff: u8 = (ab.len() != bb.len()) as u8;
        for i in 0..max_len {
            let x = ab.get(i).copied().unwrap_or(0);
            let y = bb.get(i).copied().unwrap_or(0);
            diff |= x ^ y;
        }
        diff == 0
    }

    fn rotate_vault_backups(path: &Path) {
        if !path.exists() {
            return;
        }
        const MAX_VAULT_BACKUPS: usize = 3;
        for i in (1..MAX_VAULT_BACKUPS).rev() {
            let next = i + 1;
            let from = PathBuf::from(format!("{}.bak.{i}", path.display()));
            let to = PathBuf::from(format!("{}.bak.{next}", path.display()));
            if from.exists() {
                let _ = fs::rename(&from, &to);
            }
        }
        let first = PathBuf::from(format!("{}.bak.1", path.display()));
        let _ = fs::copy(path, &first);
    }

    /// 将当前内存中的 VaultData 持久化落盘（复用 Master Key 仅需 <0.1ms AES-256-GCM 硬件加密）
    fn persist(&self) -> Result<(), VaultError> {
        let path = self.vault_path.as_ref().ok_or(VaultError::NotUnlocked)?;
        let data = self.data.as_ref().ok_or(VaultError::NotUnlocked)?;
        let mut json_bytes = serde_json::to_vec(data)?;

        let encrypted_res = if let (Some(key), Some(salt)) = (&self.master_key, &self.salt) {
            encrypt_vault_with_key(key, salt, &json_bytes)
        } else if let Some(password) = &self.master_password {
            encrypt_vault(password, &json_bytes)
        } else {
            json_bytes.zeroize();
            return Err(VaultError::NotUnlocked);
        };
        json_bytes.zeroize();
        let encrypted_bytes = encrypted_res?;

        Self::rotate_vault_backups(path);
        atomic_write_file(path, &encrypted_bytes)?;

        Ok(())
    }

    // ================= CRUD 操作 =================

    /// 列出所有账号
    pub fn list_accounts(&self) -> Result<Vec<GoogleAccount>, VaultError> {
        let data = self.data.as_ref().ok_or(VaultError::NotUnlocked)?;
        Ok(data.accounts.clone())
    }

    /// 新建账号
    pub fn create_account(
        &mut self,
        mut account: GoogleAccount,
    ) -> Result<GoogleAccount, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();

        if account.id.is_empty() {
            account.id = Uuid::new_v4().to_string();
        }
        account.created_at = now;
        account.updated_at = now;

        data.accounts.push(account.clone());
        self.persist()?;

        Ok(account)
    }

    /// 更新账号
    pub fn update_account(&mut self, updated: GoogleAccount) -> Result<GoogleAccount, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();

        let index = data
            .accounts
            .iter()
            .position(|a| a.id == updated.id)
            .ok_or_else(|| VaultError::AccountNotFound(updated.id.clone()))?;

        let mut acc = updated;
        acc.updated_at = now;
        data.accounts[index] = acc.clone();
        self.persist()?;

        Ok(acc)
    }

    /// 删除账号
    pub fn delete_account(&mut self, id: &str) -> Result<(), VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let initial_len = data.accounts.len();
        data.accounts.retain(|a| a.id != id);

        if data.accounts.len() == initial_len {
            return Err(VaultError::AccountNotFound(id.to_string()));
        }

        self.persist()?;
        Ok(())
    }

    /// 绑定或切换账号代理节点 (若已锁定且节点不同，禁止更改)
    pub fn bind_account_proxy_node(
        &mut self,
        account_id: &str,
        proxy_url: &str,
        proxy_node: &str,
        lock: bool,
    ) -> Result<GoogleAccount, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let index = data
            .accounts
            .iter()
            .position(|a| a.id == account_id)
            .ok_or_else(|| VaultError::AccountNotFound(account_id.to_string()))?;

        let acc = &mut data.accounts[index];
        if acc.node_locked && acc.proxy_node != proxy_node && !acc.proxy_node.is_empty() {
            return Err(VaultError::NodeLocked);
        }

        acc.proxy_url = proxy_url.to_string();
        acc.proxy_node = proxy_node.to_string();
        acc.node_locked = lock;
        acc.updated_at = current_timestamp();

        let updated = acc.clone();
        self.persist()?;
        Ok(updated)
    }

    /// 设置账号节点锁定状态
    pub fn set_account_node_lock(
        &mut self,
        account_id: &str,
        locked: bool,
    ) -> Result<GoogleAccount, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let index = data
            .accounts
            .iter()
            .position(|a| a.id == account_id)
            .ok_or_else(|| VaultError::AccountNotFound(account_id.to_string()))?;

        let acc = &mut data.accounts[index];
        acc.node_locked = locked;
        acc.updated_at = current_timestamp();

        let updated = acc.clone();
        self.persist()?;
        Ok(updated)
    }

    /// 导出为未加密 JSON（用于用户本地离线备份）
    pub fn export_accounts_json(&self) -> Result<String, VaultError> {
        let data = self.data.as_ref().ok_or(VaultError::NotUnlocked)?;
        Ok(serde_json::to_string_pretty(&data.accounts)?)
    }

    /// 从 JSON 批量导入账号
    pub fn import_accounts_json(&mut self, json_str: &str) -> Result<usize, VaultError> {
        let imported: Vec<GoogleAccount> = serde_json::from_str(json_str)?;
        self.batch_import_accounts(imported)
    }

    /// 批量导入账号实体
    pub fn batch_import_accounts(
        &mut self,
        records: Vec<GoogleAccount>,
    ) -> Result<usize, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();
        let mut count = 0;

        for mut acc in records {
            if acc.account_email.trim().is_empty() {
                continue;
            }
            if acc.id.is_empty() {
                acc.id = Uuid::new_v4().to_string();
            }
            if acc.created_at == 0 {
                acc.created_at = now;
            }
            acc.updated_at = now;
            data.accounts.push(acc);
            count += 1;
        }

        self.persist()?;
        Ok(count)
    }

    /// 批量为指定账号设置分组（原子更新一次持久化）
    pub fn batch_set_account_group(
        &mut self,
        account_ids: &[String],
        group: &str,
    ) -> Result<usize, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();
        let target_group = group.trim().to_string();
        let mut count = 0;

        for acc in data.accounts.iter_mut() {
            if account_ids.iter().any(|id| id == &acc.id) {
                acc.group = target_group.clone();
                acc.updated_at = now;
                count += 1;
            }
        }

        if count > 0 {
            self.persist()?;
        }
        Ok(count)
    }

    /// 批量更新多个已有账号的字段信息并原子持久化
    pub fn batch_update_accounts(
        &mut self,
        updates: Vec<GoogleAccount>,
    ) -> Result<usize, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();
        let mut count = 0;

        for mut updated in updates {
            if let Some(pos) = data.accounts.iter().position(|a| a.id == updated.id) {
                updated.updated_at = now;
                data.accounts[pos] = updated;
                count += 1;
            }
        }

        if count > 0 {
            self.persist()?;
        }
        Ok(count)
    }

    /// 获取所有自定义分组列表（包含空分组与已分配给账号的分组）
    pub fn list_groups(&self) -> Result<Vec<String>, VaultError> {
        let data = self.data.as_ref().ok_or(VaultError::NotUnlocked)?;
        let mut result = Vec::new();

        // 1. 金库中显式创建持久化的分组
        for g in &data.groups {
            let trimmed = g.trim();
            if !trimmed.is_empty()
                && !result
                    .iter()
                    .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
            {
                result.push(trimmed.to_string());
            }
        }

        // 2. 账号中已使用的分组（补充可能由导入带入但尚未显式注册的分组）
        for acc in &data.accounts {
            let trimmed = acc.group.trim();
            if !trimmed.is_empty()
                && !result
                    .iter()
                    .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
            {
                result.push(trimmed.to_string());
            }
        }

        Ok(result)
    }

    /// 在保险箱中显式创建并持久化一个自定义分组
    pub fn create_group(&mut self, group: &str) -> Result<Vec<String>, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let trimmed = group.trim();
        if trimmed.is_empty() {
            return Err(VaultError::Serialization(serde_json::Error::io(
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "分组名称不能为空"),
            )));
        }

        if !data
            .groups
            .iter()
            .any(|g| g.trim().eq_ignore_ascii_case(trimmed))
        {
            data.groups.push(trimmed.to_string());
            self.persist()?;
        }

        self.list_groups()
    }

    /// 重命名已有自定义分组（原子更新并将组内所有账号迁往新组）
    pub fn rename_account_group(
        &mut self,
        old_group: &str,
        new_group: &str,
    ) -> Result<usize, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();
        let old = old_group.trim();
        let new_name = new_group.trim().to_string();
        let mut count = 0;

        for acc in data.accounts.iter_mut() {
            if acc.group.trim().eq_ignore_ascii_case(old) {
                acc.group = new_name.clone();
                acc.updated_at = now;
                count += 1;
            }
        }

        // 同步更新持久化分组列表
        for g in data.groups.iter_mut() {
            if g.trim().eq_ignore_ascii_case(old) {
                *g = new_name.clone();
            }
        }
        if !data
            .groups
            .iter()
            .any(|g| g.trim().eq_ignore_ascii_case(&new_name))
        {
            data.groups.push(new_name.clone());
        }

        // 去重
        let mut deduped = Vec::new();
        for g in &data.groups {
            let trimmed = g.trim();
            if !trimmed.is_empty()
                && !deduped
                    .iter()
                    .any(|item: &String| item.eq_ignore_ascii_case(trimmed))
            {
                deduped.push(trimmed.to_string());
            }
        }
        data.groups = deduped;

        self.persist()?;
        Ok(count)
    }

    /// 解散/清空已有自定义分组（将组内账号转为未分组）
    pub fn delete_account_group(&mut self, group: &str) -> Result<usize, VaultError> {
        let data = self.data.as_mut().ok_or(VaultError::NotUnlocked)?;
        let now = current_timestamp();
        let target = group.trim();
        let mut count = 0;

        for acc in data.accounts.iter_mut() {
            if acc.group.trim().eq_ignore_ascii_case(target) {
                acc.group.clear();
                acc.updated_at = now;
                count += 1;
            }
        }

        // 从持久化分组列表中彻底移除
        data.groups
            .retain(|g| !g.trim().eq_ignore_ascii_case(target));

        self.persist()?;
        Ok(count)
    }

    /// 导出为 ---- 分隔的标准文本格式
    pub fn export_accounts_text(&self, account_type: &str) -> Result<String, VaultError> {
        let data = self.data.as_ref().ok_or(VaultError::NotUnlocked)?;
        let mut lines = Vec::new();

        for acc in data.accounts.iter().rev() {
            if !account_type.is_empty() && account_type != "All" && acc.account_type != account_type
            {
                continue;
            }
            let mut line = if acc.account_type == "Google"
                || !acc.recovery_email.is_empty()
                || !acc.reg_year.is_empty()
                || !acc.reg_region.is_empty()
            {
                let mut parts = vec![
                    acc.account_email.clone(),
                    acc.password.clone(),
                    acc.recovery_email.clone(),
                    acc.two_factor_secret.clone(),
                    acc.reg_year.clone(),
                    acc.reg_region.clone(),
                ];
                while let Some(last) = parts.last() {
                    if last.is_empty() {
                        parts.pop();
                    } else {
                        break;
                    }
                }
                parts.join("----")
            } else {
                let mut parts = vec![acc.account_email.clone(), acc.password.clone()];
                if !acc.two_factor_secret.is_empty() {
                    parts.push(acc.two_factor_secret.clone());
                }
                parts.join("----")
            };
            if !acc.group.trim().is_empty() {
                let grp = acc.group.trim();
                line.push_str(&format!("----[分组:{grp}]"));
            }
            lines.push(line);
        }
        Ok(lines.join("\n"))
    }
}

/// 崩溃安全原子写入：先写临时文件后原子重命名
fn atomic_write_file(target_path: &Path, content: &[u8]) -> Result<(), std::io::Error> {
    if let Some(parent) = target_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                std::io::Error::new(
                    e.kind(),
                    format!("create_dir_all failed on {parent:?}: {e}"),
                )
            })?;
        }
    }

    let uuid_str = Uuid::new_v4().to_string().replace('-', "");
    let tmp_path = target_path.with_extension(format!("tmp_{uuid_str}"));

    {
        let mut file = File::create(&tmp_path).map_err(|e| {
            std::io::Error::new(
                e.kind(),
                format!("File::create failed on {tmp_path:?}: {e}"),
            )
        })?;
        file.write_all(content)?;
        file.sync_all()?;
    }

    // Windows 平台安全替换
    if target_path.exists() {
        let _ = fs::remove_file(target_path);
    }

    fs::rename(&tmp_path, target_path).map_err(|e| {
        std::io::Error::new(
            e.kind(),
            format!("fs::rename failed from {tmp_path:?} to {target_path:?}: {e}"),
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vault_lifecycle_crud() {
        let test_uuid = Uuid::new_v4();
        let temp_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("tmp_test")
            .join(format!("gac_test_{test_uuid}"));
        let vault_file = temp_dir.join("test.vault");
        let password = "MySecureMasterKey!2026";

        let mut mgr = VaultManager::new();
        assert!(!mgr.get_status().is_unlocked);

        // 1. 创建 Vault
        mgr.create_vault(&vault_file, password).expect("创建应成功");
        assert!(mgr.get_status().is_unlocked);
        assert_eq!(mgr.get_status().account_count, 0);

        // 2. 新增账号 (Create)
        let new_acc = GoogleAccount {
            id: String::new(),
            account_email: "alice@gmail.com".to_string(),
            account_name: "Alice Main".to_string(),
            password: "AlicePassword123".to_string(),
            recovery_email: "alice_rec@outlook.com".to_string(),
            recovery_phone: "+1234567890".to_string(),
            two_factor_secret: "JBSWY3DPEHPK3PXP".to_string(),
            notes: "主用工作号".to_string(),
            created_at: 0,
            updated_at: 0,
            ..Default::default()
        };
        let created = mgr.create_account(new_acc).expect("新建账号应成功");
        assert!(!created.id.is_empty());
        assert_eq!(mgr.list_accounts().unwrap().len(), 1);

        // 3. 更新账号 (Update)
        let mut updated_acc = created.clone();
        updated_acc.account_name = "Alice Pro".to_string();
        let saved_updated = mgr.update_account(updated_acc).expect("更新账号应成功");
        assert_eq!(saved_updated.account_name, "Alice Pro");

        // 4. 锁定 (Lock)
        mgr.lock_vault();
        assert!(!mgr.get_status().is_unlocked);

        // 5. 重新解锁 (Unlock)
        let mut mgr2 = VaultManager::new();
        let count = mgr2
            .unlock_vault(&vault_file, password)
            .expect("解锁应成功");
        assert_eq!(count, 1);
        let list = mgr2.list_accounts().unwrap();
        assert_eq!(list[0].account_name, "Alice Pro");
        assert_eq!(list[0].account_email, "alice@gmail.com");

        // 6. 删除账号 (Delete)
        mgr2.delete_account(&created.id).expect("删除应成功");
        assert_eq!(mgr2.list_accounts().unwrap().len(), 0);

        // 清理测试目录
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_v1_to_v2_vault_migration_compatibility() {
        let old_v1_json = r#"{
            "version": 1,
            "accounts": [{
                "id": "old-1",
                "account_email": "legacy@gmail.com",
                "account_name": "老号",
                "password": "old_pass_123",
                "recovery_email": "rec@gmail.com",
                "recovery_phone": "+12345",
                "two_factor_secret": "JBSWY3DPEHPK3PXP",
                "notes": "legacy notes",
                "created_at": 1000,
                "updated_at": 2000
            }]
        }"#;
        let data: VaultData = serde_json::from_str(old_v1_json).expect("Must parse legacy V1");
        assert_eq!(data.accounts.len(), 1);
        let acc = &data.accounts[0];
        assert_eq!(acc.account_type, "General");
        assert!(!acc.password_modified);
        assert!(!acc.twofa_modified);
        assert_eq!(acc.initial_two_factor_secret, "");
        assert!(!acc.node_locked);
        assert_eq!(acc.group, "");
    }

    #[test]
    fn test_account_custom_grouping() {
        let json_with_group = r#"{
            "id": "grp-1",
            "account_email": "team@gmail.com",
            "password": "pwd",
            "group": "开发测试组"
        }"#;
        let acc: GoogleAccount = serde_json::from_str(json_with_group).unwrap();
        assert_eq!(acc.group, "开发测试组");

        let json_with_alias = r#"{
            "id": "grp-2",
            "account_email": "alias@gmail.com",
            "password": "pwd",
            "category": "海外主号"
        }"#;
        let acc_alias: GoogleAccount = serde_json::from_str(json_with_alias).unwrap();
        assert_eq!(acc_alias.group, "海外主号");
    }

    #[test]
    fn test_account_node_lock_policy() {
        let lock_uuid = Uuid::new_v4();
        let temp_dir = std::env::temp_dir().join(format!("test_vault_lock_{lock_uuid}"));
        fs::create_dir_all(&temp_dir).unwrap();
        let vault_file = temp_dir.join("test.vault");
        let password = "master_password_test";

        let mut mgr = VaultManager::new();
        mgr.create_vault(&vault_file, password).unwrap();

        let acc = GoogleAccount {
            id: String::new(),
            account_email: "lock@gmail.com".to_string(),
            password: "pwd".to_string(),
            ..Default::default()
        };
        let created = mgr.create_account(acc).unwrap();

        // 1. 绑定并锁定节点
        let locked_acc = mgr
            .bind_account_proxy_node(
                &created.id,
                "http://127.0.0.1:7890",
                "🇸🇬 Singapore | 01",
                true,
            )
            .unwrap();
        assert_eq!(locked_acc.proxy_node, "🇸🇬 Singapore | 01");
        assert!(locked_acc.node_locked);

        // 2. 尝试在锁定状态下切换至 US 节点 -> 必须被拒绝
        let change_attempt = mgr.bind_account_proxy_node(
            &created.id,
            "http://127.0.0.1:7890",
            "🇺🇸 United States | 01",
            true,
        );
        assert!(matches!(change_attempt, Err(VaultError::NodeLocked)));

        // 3. 解除锁定
        let unlocked = mgr.set_account_node_lock(&created.id, false).unwrap();
        assert!(!unlocked.node_locked);

        // 4. 再次切换 -> 成功
        let changed = mgr
            .bind_account_proxy_node(
                &created.id,
                "http://127.0.0.1:7890",
                "🇺🇸 United States | 01",
                true,
            )
            .unwrap();
        assert_eq!(changed.proxy_node, "🇺🇸 United States | 01");
        assert!(changed.node_locked);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_batch_set_group_and_rename_and_delete() {
        let batch_uuid = Uuid::new_v4();
        let temp_dir = std::env::temp_dir().join(format!("test_vault_batch_group_{batch_uuid}"));
        fs::create_dir_all(&temp_dir).unwrap();
        let vault_file = temp_dir.join("test.vault");
        let password = "master_password_test";

        let mut mgr = VaultManager::new();
        mgr.create_vault(&vault_file, password).unwrap();

        // 插入3个无分组账号 (模拟已有持久化数据)
        let acc1 = mgr
            .create_account(GoogleAccount {
                account_email: "acc1@gmail.com".to_string(),
                password: "p1".to_string(),
                ..Default::default()
            })
            .unwrap();
        let acc2 = mgr
            .create_account(GoogleAccount {
                account_email: "acc2@gmail.com".to_string(),
                password: "p2".to_string(),
                ..Default::default()
            })
            .unwrap();
        let acc3 = mgr
            .create_account(GoogleAccount {
                account_email: "acc3@gmail.com".to_string(),
                password: "p3".to_string(),
                ..Default::default()
            })
            .unwrap();

        // 1. 批量将 acc1 和 acc2 设为 "开发测试" 分组
        let count = mgr
            .batch_set_account_group(&[acc1.id.clone(), acc2.id.clone()], "开发测试")
            .unwrap();
        assert_eq!(count, 2);
        let list = mgr.list_accounts().unwrap();
        assert_eq!(
            list.iter().find(|a| a.id == acc1.id).unwrap().group,
            "开发测试"
        );
        assert_eq!(
            list.iter().find(|a| a.id == acc2.id).unwrap().group,
            "开发测试"
        );
        assert_eq!(list.iter().find(|a| a.id == acc3.id).unwrap().group, "");

        // 2. 重命名分组 "开发测试" -> "研发专线"
        let renamed = mgr.rename_account_group("开发测试", "研发专线").unwrap();
        assert_eq!(renamed, 2);
        let list2 = mgr.list_accounts().unwrap();
        assert_eq!(
            list2.iter().find(|a| a.id == acc1.id).unwrap().group,
            "研发专线"
        );
        assert_eq!(
            list2.iter().find(|a| a.id == acc2.id).unwrap().group,
            "研发专线"
        );

        // 3. 解散/删除分组 "研发专线"
        let deleted = mgr.delete_account_group("研发专线").unwrap();
        assert_eq!(deleted, 2);
        let list3 = mgr.list_accounts().unwrap();
        assert_eq!(list3.iter().find(|a| a.id == acc1.id).unwrap().group, "");
        assert_eq!(list3.iter().find(|a| a.id == acc2.id).unwrap().group, "");

        // 4. 显式创建空分组并持久化测试
        let groups = mgr.create_group("学生组").unwrap();
        assert!(groups.contains(&"学生组".to_string()));
        let list_g = mgr.list_groups().unwrap();
        assert!(list_g.contains(&"学生组".to_string()));

        // 5. 批量更新账号 (如批量重命名与归入新分组)
        let mut target1 = acc1.clone();
        target1.account_name = "Google1".to_string();
        target1.group = "Google分组".to_string();
        let mut target2 = acc2.clone();
        target2.account_name = "Google2".to_string();
        target2.group = "Google分组".to_string();
        let batch_up_count = mgr.batch_update_accounts(vec![target1, target2]).unwrap();
        assert_eq!(batch_up_count, 2);
        let list4 = mgr.list_accounts().unwrap();
        let updated1 = list4.iter().find(|a| a.id == acc1.id).unwrap();
        assert_eq!(updated1.account_name, "Google1");
        assert_eq!(updated1.group, "Google分组");

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_migrate_vault_schema_v1_to_v2() {
        let mut raw = serde_json::json!({
            "version": 1,
            "accounts": [
                {
                    "id": "acc-old-1",
                    "account_email": "old@gmail.com",
                    "password": "secret_pwd",
                    "two_factor_secret": "JBSWY3DPEHPK3PXP"
                }
            ]
        });

        let migrated = migrate_vault_schema(&mut raw).expect("迁移应成功");
        assert!(migrated, "应返回已迁移");
        assert_eq!(raw["version"], 2);
        assert!(raw["groups"].is_array());

        let accounts = raw["accounts"].as_array().unwrap();
        assert_eq!(accounts[0]["initial_two_factor_secret"], "JBSWY3DPEHPK3PXP");
        assert_eq!(accounts[0]["group"], "");
        assert_eq!(accounts[0]["node_locked"], false);
    }

    #[test]
    fn test_migrate_vault_schema_reject_future_version() {
        let mut future_raw = serde_json::json!({
            "version": 999,
            "accounts": []
        });

        let err = migrate_vault_schema(&mut future_raw);
        assert!(err.is_err());
        match err.unwrap_err() {
            VaultError::UnsupportedSchemaVersion(v) => assert_eq!(v, 999),
            other => panic!("预期 UnsupportedSchemaVersion，得到: {:?}", other),
        }
    }

    #[test]
    fn test_migrate_vault_schema_v2_noop() {
        let mut v2_raw = serde_json::json!({
            "version": 2,
            "accounts": [],
            "groups": ["VIP"]
        });

        let migrated = migrate_vault_schema(&mut v2_raw).expect("v2 应该成功");
        assert!(!migrated, "已是 v2 无需迁移");
        assert_eq!(v2_raw["version"], 2);
    }

    #[test]
    fn test_vault_lock_and_drop_zeroizes_secrets() {
        let uid = Uuid::new_v4();
        let temp_dir = std::env::temp_dir().join(format!("test_vault_zeroize_{uid}"));
        fs::create_dir_all(&temp_dir).unwrap();
        let vault_file = temp_dir.join("zeroize.vault");

        let mut mgr = VaultManager::new();
        mgr.create_vault(&vault_file, "SuperMasterPwd!99").unwrap();
        mgr.create_account(GoogleAccount {
            account_email: "sec@gmail.com".to_string(),
            password: "AccountSecretPassword!".to_string(),
            two_factor_secret: "JBSWY3DPEHPK3PXP".to_string(),
            ..Default::default()
        })
        .unwrap();

        assert!(mgr.master_password.is_some());
        assert!(mgr.master_key.is_some());
        assert!(mgr.salt.is_some());
        assert!(mgr.data.is_some());

        mgr.lock_vault();
        assert!(mgr.master_password.is_none());
        assert!(mgr.master_key.is_none());
        assert!(mgr.salt.is_none());
        assert!(mgr.data.is_none());
        assert!(!mgr.get_status().is_unlocked);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_change_master_password_rotates_key_and_unlocks() {
        let uid = Uuid::new_v4();
        let temp_dir = std::env::temp_dir().join(format!("test_chg_pwd_{uid}"));
        fs::create_dir_all(&temp_dir).unwrap();
        let vault_file = temp_dir.join("rotate.vault");

        let mut mgr = VaultManager::new();
        mgr.create_vault(&vault_file, "OldPass!123").unwrap();
        mgr.create_account(GoogleAccount {
            account_email: "rot@gmail.com".to_string(),
            password: "AccPass!456".to_string(),
            ..Default::default()
        })
        .unwrap();

        // Wrong current password must fail
        let bad = mgr.change_master_password("WrongPass!", "NewPass!789");
        assert!(bad.is_err());

        // Valid change must succeed and persist under new password
        mgr.change_master_password("OldPass!123", "NewPass!789")
            .unwrap();
        mgr.lock_vault();

        let mut mgr_old = VaultManager::new();
        assert!(mgr_old.unlock_vault(&vault_file, "OldPass!123").is_err());

        let mut mgr_new = VaultManager::new();
        let count = mgr_new.unlock_vault(&vault_file, "NewPass!789").unwrap();
        assert_eq!(count, 1);
        assert_eq!(mgr_new.list_accounts().unwrap()[0].password, "AccPass!456");

        // Rotating backup snapshot should exist
        assert!(PathBuf::from(format!("{}.bak.1", vault_file.display())).exists());

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
