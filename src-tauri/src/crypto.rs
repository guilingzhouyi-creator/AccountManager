//! Module: Cryptographic Engine & Key Derivation Core
//! File Path: src-tauri/src/crypto.rs
//! Architecture Role: Security Kernel & Data Protection Core
//! Dependencies & Triggers:
//!   - Invoked by `vault.rs` during vault creation, unlock, and re-encryption.
//!   - Utilizes `aes-gcm` (AES-256-GCM) and `argon2` (Argon2id) algorithms.
//!   - Direct platform entropy integration via Win32 `BCryptGenRandom` or `/dev/urandom`.
//!
//! Responsibilities:
//!   - Secure key derivation from user master password with calibrated work factors.
//!   - Authenticated encryption with associated data (AEAD) to detect payload tampering.
//!   - Ephemeral memory hygiene using `zeroize` on key material upon disposal.
//!
//! Exit Semantics & Design Rationale:
//!   - All cryptographic operations return strongly-typed `Result<T, CryptoError>`.
//!   - Decryption failure never leaks timing information or specific internal errors.
//!   - Human-Recoverable Operations Protocol:
//!     - Corrupted Header: Magic bytes `GACV` and version can be inspected via hex editor.
//!     - Key Loss: Argon2id salt (32 bytes) is stored in the header for offline recovery attempts.
//!   - Agent Quick Reference:
//!     - Magic bytes: `b"GACV"`
//!     - Primary functions: `encrypt_vault()`, `decrypt_vault()`, `derive_key()`

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use thiserror::Error;
use zeroize::Zeroize;

use crate::constants::{AES_GCM_NONCE_LENGTH, ARGON2_SALT_LENGTH, VAULT_MAGIC_BYTES};

pub const MAGIC_BYTES: &[u8; 4] = VAULT_MAGIC_BYTES;
pub const CURRENT_VERSION: u16 = 1;
pub const SALT_LEN: usize = ARGON2_SALT_LENGTH;
pub const NONCE_LEN: usize = AES_GCM_NONCE_LENGTH;
pub const HEADER_LEN: usize = 4 + 2 + SALT_LEN + NONCE_LEN; // 50 bytes

pub type DecryptedVaultPayload = (Vec<u8>, [u8; 32], [u8; SALT_LEN]);

#[derive(Error, Debug)]
pub enum CryptoError {
    #[error("文件格式非法或非有效 Vault 文件")]
    InvalidFileFormat,

    #[error("不支持的 Vault 格式版本: {0}")]
    UnsupportedVersion(u16),

    #[error("密钥派生计算失败: {0}")]
    KeyDerivationFailed(String),

    #[error("解密失败：主密码错误或文件数据被损坏/篡改")]
    DecryptionFailed,

    #[error("数据加密失败: {0}")]
    EncryptionFailed(String),
}

#[cfg(windows)]
#[link(name = "bcrypt")]
extern "system" {
    fn BCryptGenRandom(
        h_algorithm: *mut std::ffi::c_void,
        pb_buffer: *mut u8,
        cb_buffer: u32,
        dw_flags: u32,
    ) -> i32;
}

/// 使用系统原生高安全 CSPRNG 填充安全随机字节
pub fn fill_random_bytes(buf: &mut [u8]) -> Result<(), CryptoError> {
    #[cfg(windows)]
    {
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x00000002;
        // SAFETY: BCryptGenRandom is invoked with BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        // allowing a null algorithm handle. `buf.as_mut_ptr()` is valid for writing
        // `buf.len()` bytes, guaranteed by the caller's mutable slice lifetime.
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(CryptoError::EncryptionFailed(format!(
                "Windows 原生 BCryptGenRandom 失败: 0x{status:08X}"
            )))
        }
    }
    #[cfg(not(windows))]
    {
        use std::fs::File;
        use std::io::Read;
        let mut f =
            File::open("/dev/urandom").map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;
        f.read_exact(buf)
            .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;
        Ok(())
    }
}

pub fn generate_salt() -> Result<[u8; SALT_LEN], CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    fill_random_bytes(&mut salt)?;
    Ok(salt)
}

/// 使用 Argon2id 从主密码和随机盐派生 256 位密钥
pub fn derive_key(password: &str, salt: &[u8; SALT_LEN]) -> Result<[u8; 32], CryptoError> {
    // 内存 64MB，迭代 3 次，并行度 1，派生 32 字节输出
    let params = Params::new(65536, 3, 1, Some(32))
        .map_err(|e| CryptoError::KeyDerivationFailed(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = [0u8; 32];
    argon2
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| CryptoError::KeyDerivationFailed(e.to_string()))?;

    Ok(key)
}

/// 将明文字节加密为单文件 Vault 二进制格式
pub fn encrypt_vault(password: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    // 1. 生成 32 字节随机盐
    let mut salt = [0u8; SALT_LEN];
    fill_random_bytes(&mut salt)?;

    // 2. 派生 256 位密钥
    let mut derived_key = derive_key(password, &salt)?;

    // 3. 执行快速加密
    let output = encrypt_vault_with_key(&derived_key, &salt, plaintext);

    // 4. 立即零化敏感派生密钥
    derived_key.zeroize();

    output
}

/// 使用已派生的 256 位密钥执行 AES-256-GCM 快速加密 (复用密钥，无需重复执行计算密集型 Argon2id)
pub fn encrypt_vault_with_key(
    derived_key: &[u8; 32],
    salt: &[u8; SALT_LEN],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    // 1. 生成 12 字节全新 AES-GCM 随机 Nonce
    let mut nonce_bytes = [0u8; NONCE_LEN];
    fill_random_bytes(&mut nonce_bytes)?;

    // 2. 执行硬件加速 AES-256-GCM 认证加密
    let cipher = Aes256Gcm::new_from_slice(derived_key)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    // 3. 拼装二进制封包: [MAGIC(4)] [VERSION(2)] [SALT(32)] [NONCE(12)] [CIPHERTEXT+TAG]
    let mut output = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    output.extend_from_slice(MAGIC_BYTES);
    output.extend_from_slice(&CURRENT_VERSION.to_be_bytes());
    output.extend_from_slice(salt);
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);

    Ok(output)
}

/// 解析并解密 Vault 二进制数据
pub fn decrypt_vault(password: &str, file_data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let (plaintext, mut key, _salt) = decrypt_vault_and_extract_key(password, file_data)?;
    key.zeroize();
    Ok(plaintext)
}

/// 解密 Vault 数据并返回派生的 Master Key 与 Salt，供后续快速落盘持久化复用
pub fn decrypt_vault_and_extract_key(
    password: &str,
    file_data: &[u8],
) -> Result<DecryptedVaultPayload, CryptoError> {
    if file_data.len() < HEADER_LEN {
        return Err(CryptoError::InvalidFileFormat);
    }

    // 1. 验证 Magic Header
    if &file_data[0..4] != MAGIC_BYTES {
        return Err(CryptoError::InvalidFileFormat);
    }

    // 2. 验证版本
    let version = u16::from_be_bytes([file_data[4], file_data[5]]);
    if version != CURRENT_VERSION {
        return Err(CryptoError::UnsupportedVersion(version));
    }

    // 3. 提取 Salt 与 Nonce
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&file_data[6..6 + SALT_LEN]);

    let mut nonce_bytes = [0u8; NONCE_LEN];
    let nonce_start = 6 + SALT_LEN;
    nonce_bytes.copy_from_slice(&file_data[nonce_start..nonce_start + NONCE_LEN]);

    let ciphertext = &file_data[HEADER_LEN..];

    // 4. 派生解密密钥
    let derived_key = derive_key(password, &salt)?;

    // 5. 执行解密与校验
    let cipher =
        Aes256Gcm::new_from_slice(&derived_key).map_err(|_| CryptoError::DecryptionFailed)?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| CryptoError::DecryptionFailed)?;

    Ok((plaintext, derived_key, salt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_bytes_generation() {
        let mut buf1 = [0u8; 32];
        let mut buf2 = [0u8; 32];
        fill_random_bytes(&mut buf1).expect("生成随机字节应成功");
        fill_random_bytes(&mut buf2).expect("生成随机字节应成功");
        assert_ne!(buf1, [0u8; 32]);
        assert_ne!(buf1, buf2);
    }

    #[test]
    fn test_encryption_decryption_roundtrip() {
        let password = "TestMasterPassword!2026";
        let secret_payload = b"{\"hello\":\"world\",\"accounts\":[1,2,3]}";

        let encrypted = encrypt_vault(password, secret_payload).expect("加密应成功");
        assert!(encrypted.len() > HEADER_LEN);
        assert_eq!(&encrypted[0..4], MAGIC_BYTES);

        let decrypted = decrypt_vault(password, &encrypted).expect("解密应成功");
        assert_eq!(decrypted, secret_payload);
    }

    #[test]
    fn test_wrong_password_fails() {
        let password = "CorrectPassword123";
        let wrong_password = "WrongPassword456";
        let secret_payload = b"Confidential Data";

        let encrypted = encrypt_vault(password, secret_payload).unwrap();
        let result = decrypt_vault(wrong_password, &encrypted);

        assert!(matches!(result, Err(CryptoError::DecryptionFailed)));
    }

    #[test]
    fn test_tampered_ciphertext_fails() {
        let password = "CorrectPassword123";
        let secret_payload = b"Confidential Data";

        let mut encrypted = encrypt_vault(password, secret_payload).unwrap();
        let last_idx = encrypted.len() - 1;
        encrypted[last_idx] ^= 0x55;

        let result = decrypt_vault(password, &encrypted);
        assert!(matches!(result, Err(CryptoError::DecryptionFailed)));
    }
}
