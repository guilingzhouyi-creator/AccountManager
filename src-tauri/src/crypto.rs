//! Module: Cryptographic Engine & Key Derivation Core
//! File Path: src-tauri/src/crypto.rs
//! Architecture Role: Security Kernel & Data Protection Core
//! Dependencies & Triggers:
//!   - Invoked by `vault.rs` during vault creation, unlock, and re-encryption.
//!   - Utilizes `aes-gcm` (AES-256-GCM with AAD-bound 64B header) and `argon2` (Argon2id).
//!   - Direct platform entropy integration via Win32 `BCryptGenRandom` or `/dev/urandom`.
//!
//! Responsibilities:
//!   - Enforce non-downgradable `AMVT` v2 container encryption with header AEAD authentication.
//!   - Quarantine legacy `GACV` v1 decryption strictly for one-way forward migration.
//!   - Ephemeral memory hygiene using `zeroize` on key material upon disposal.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use thiserror::Error;
use zeroize::Zeroize;

use crate::constants::{
    AES_GCM_NONCE_LENGTH, AMVT_FLAG_AAD_SEALED, AMVT_HEADER_LEN, ARGON2_SALT_LENGTH,
    LEGACY_VAULT_MAGIC_BYTES, VAULT_CONTAINER_VERSION, VAULT_MAGIC_BYTES,
};

pub const MAGIC_BYTES: &[u8; 4] = VAULT_MAGIC_BYTES;
pub const CURRENT_VERSION: u16 = VAULT_CONTAINER_VERSION;
pub const SALT_LEN: usize = ARGON2_SALT_LENGTH;
pub const NONCE_LEN: usize = AES_GCM_NONCE_LENGTH;
pub const HEADER_LEN: usize = AMVT_HEADER_LEN; // 64 bytes: [AMVT(4)][Ver(2)][Flags(2)][MinApp(4)][Salt(32)][Nonce(12)][Reserved(8)]
pub const LEGACY_GACV_HEADER_LEN: usize = 4 + 2 + SALT_LEN + NONCE_LEN; // 50 bytes

pub type DecryptedVaultPayload = (Vec<u8>, [u8; 32], [u8; SALT_LEN]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultContainerKind {
    AmvtV2,
    AmvtFutureVersion(u16),
    LegacyGacvV1,
    Unknown,
}

#[derive(Error, Debug)]
pub enum CryptoError {
    #[error("文件格式非法或非有效 AMVT Vault 文件")]
    InvalidFileFormat,

    #[error("检测到旧版 GACV v1 保险箱，仅支持通过新版自动单向升级（升级后不可退回）")]
    LegacyContainerRequiresUpgrade,

    #[error("不支持的 Vault 容器版本: v{0}")]
    UnsupportedVersion(u16),

    #[error("当前保险箱由更新版本应用生成（最低要求 v{0}），禁止降级打开以防数据损坏")]
    MinimumAppVersionRequired(String),

    #[error("密钥派生计算失败: {0}")]
    KeyDerivationFailed(String),

    #[error("解密失败：主密码错误或文件头/密文数据已被篡改")]
    DecryptionFailed,

    #[error("数据加密失败: {0}")]
    EncryptionFailed(String),
}

const fn parse_u8_decimal(s: &str) -> u8 {
    let bytes = s.as_bytes();
    let mut acc: u16 = 0;
    let mut idx = 0;
    while idx < bytes.len() {
        let b = bytes[idx];
        if b < b'0' || b > b'9' {
            break;
        }
        acc = acc * 10 + (b - b'0') as u16;
        idx += 1;
    }
    if acc > 255 {
        255
    } else {
        acc as u8
    }
}

pub const fn current_app_version_quad() -> [u8; 4] {
    [
        parse_u8_decimal(env!("CARGO_PKG_VERSION_MAJOR")),
        parse_u8_decimal(env!("CARGO_PKG_VERSION_MINOR")),
        parse_u8_decimal(env!("CARGO_PKG_VERSION_PATCH")),
        0,
    ]
}

/// 校验文件头特征，区分新版 AMVT v2、未来版本 AMVT 与待单向升级的旧版 GACV v1
pub fn inspect_vault_header(header: &[u8]) -> VaultContainerKind {
    if header.len() >= 6 && &header[0..4] == MAGIC_BYTES {
        let ver = u16::from_be_bytes([header[4], header[5]]);
        if ver == CURRENT_VERSION {
            return VaultContainerKind::AmvtV2;
        }
        if ver > CURRENT_VERSION {
            return VaultContainerKind::AmvtFutureVersion(ver);
        }
        return VaultContainerKind::Unknown;
    }
    if header.len() >= 6 && &header[0..4] == LEGACY_VAULT_MAGIC_BYTES {
        let ver = u16::from_be_bytes([header[4], header[5]]);
        if ver == 1 {
            return VaultContainerKind::LegacyGacvV1;
        }
    }
    VaultContainerKind::Unknown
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

fn build_amvt_v2_header(salt: &[u8; SALT_LEN], nonce_bytes: &[u8; NONCE_LEN]) -> [u8; HEADER_LEN] {
    let mut header = [0u8; HEADER_LEN];
    header[0..4].copy_from_slice(MAGIC_BYTES);
    header[4..6].copy_from_slice(&CURRENT_VERSION.to_be_bytes());
    header[6..8].copy_from_slice(&AMVT_FLAG_AAD_SEALED.to_be_bytes());
    header[8..12].copy_from_slice(&current_app_version_quad());
    header[12..12 + SALT_LEN].copy_from_slice(salt);
    header[44..44 + NONCE_LEN].copy_from_slice(nonce_bytes);
    // [56..64] remains zero-initialized reserved space bound by AAD
    header
}

/// 将明文字节加密为全新不可逆 AMVT v2 Vault 二进制格式（Header 全文绑定 AAD）
pub fn encrypt_vault(password: &str, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    fill_random_bytes(&mut salt)?;

    let mut derived_key = derive_key(password, &salt)?;
    let output = encrypt_vault_with_key(&derived_key, &salt, plaintext);
    derived_key.zeroize();
    output
}

/// 使用已派生的 256 位密钥执行 AES-256-GCM 快速加密（AMVT v2 + 全头 AAD 认证绑定）
pub fn encrypt_vault_with_key(
    derived_key: &[u8; 32],
    salt: &[u8; SALT_LEN],
    plaintext: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let mut nonce_bytes = [0u8; NONCE_LEN];
    fill_random_bytes(&mut nonce_bytes)?;

    let header = build_amvt_v2_header(salt, &nonce_bytes);
    let cipher = Aes256Gcm::new_from_slice(derived_key)
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad: &header,
            },
        )
        .map_err(|e| CryptoError::EncryptionFailed(e.to_string()))?;

    let mut output = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    output.extend_from_slice(&header);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

/// 解析并解密新版 AMVT v2 Vault 二进制数据（不接受旧格式，强制头完整性与防降级验证）
pub fn decrypt_vault(password: &str, file_data: &[u8]) -> Result<Vec<u8>, CryptoError> {
    let (plaintext, mut key, _salt) = decrypt_vault_and_extract_key(password, file_data)?;
    key.zeroize();
    Ok(plaintext)
}

/// 解密 AMVT v2 Vault 数据并返回派生的 Master Key 与 Salt
pub fn decrypt_vault_and_extract_key(
    password: &str,
    file_data: &[u8],
) -> Result<DecryptedVaultPayload, CryptoError> {
    if file_data.len() >= LEGACY_GACV_HEADER_LEN && &file_data[0..4] == LEGACY_VAULT_MAGIC_BYTES {
        return Err(CryptoError::LegacyContainerRequiresUpgrade);
    }
    if file_data.len() < HEADER_LEN || &file_data[0..4] != MAGIC_BYTES {
        return Err(CryptoError::InvalidFileFormat);
    }

    let header = &file_data[0..HEADER_LEN];
    let version = u16::from_be_bytes([header[4], header[5]]);
    if version != CURRENT_VERSION {
        return Err(CryptoError::UnsupportedVersion(version));
    }

    let flags = u16::from_be_bytes([header[6], header[7]]);
    if (flags & AMVT_FLAG_AAD_SEALED) == 0 {
        return Err(CryptoError::InvalidFileFormat);
    }

    let required_ver = (header[8], header[9], header[10]);
    let cur_quad = current_app_version_quad();
    let current_ver = (cur_quad[0], cur_quad[1], cur_quad[2]);
    if required_ver > current_ver {
        return Err(CryptoError::MinimumAppVersionRequired(format!(
            "{}.{}.{}",
            required_ver.0, required_ver.1, required_ver.2
        )));
    }

    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&header[12..12 + SALT_LEN]);

    let mut nonce_bytes = [0u8; NONCE_LEN];
    nonce_bytes.copy_from_slice(&header[44..44 + NONCE_LEN]);

    let ciphertext = &file_data[HEADER_LEN..];
    let derived_key = derive_key(password, &salt)?;

    let cipher =
        Aes256Gcm::new_from_slice(&derived_key).map_err(|_| CryptoError::DecryptionFailed)?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad: header,
            },
        )
        .map_err(|_| CryptoError::DecryptionFailed)?;

    Ok((plaintext, derived_key, salt))
}

/// 隔离于 `legacy_upgrade` 的单向只读解密器：仅用于旧版 GACV v1 保险箱升迁为 AMVT v2
pub(crate) fn decrypt_legacy_gacv_v1(
    password: &str,
    file_data: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    if file_data.len() < LEGACY_GACV_HEADER_LEN || &file_data[0..4] != LEGACY_VAULT_MAGIC_BYTES {
        return Err(CryptoError::InvalidFileFormat);
    }
    let version = u16::from_be_bytes([file_data[4], file_data[5]]);
    if version != 1 {
        return Err(CryptoError::UnsupportedVersion(version));
    }

    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&file_data[6..6 + SALT_LEN]);

    let mut nonce_bytes = [0u8; NONCE_LEN];
    let nonce_start = 6 + SALT_LEN;
    nonce_bytes.copy_from_slice(&file_data[nonce_start..nonce_start + NONCE_LEN]);

    let ciphertext = &file_data[LEGACY_GACV_HEADER_LEN..];
    let mut derived_key = derive_key(password, &salt)?;

    let cipher = Aes256Gcm::new_from_slice(&derived_key).map_err(|_| {
        derived_key.zeroize();
        CryptoError::DecryptionFailed
    })?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = cipher.decrypt(nonce, ciphertext).map_err(|_| {
        derived_key.zeroize();
        CryptoError::DecryptionFailed
    })?;
    derived_key.zeroize();
    Ok(plaintext)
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
        assert_eq!(inspect_vault_header(&encrypted), VaultContainerKind::AmvtV2);

        let decrypted = decrypt_vault(password, &encrypted).expect("解密应成功");
        assert_eq!(decrypted, secret_payload);
    }

    #[test]
    fn test_tampered_aad_header_fails() {
        let password = "TestMasterPassword!2026";
        let mut encrypted = encrypt_vault(password, b"SensitiveData").expect("加密应成功");
        // Flip reserved byte covered only by AAD
        encrypted[60] ^= 0x01;
        let res = decrypt_vault(password, &encrypted);
        assert!(matches!(res, Err(CryptoError::DecryptionFailed)));
    }

    #[test]
    fn test_future_min_app_version_is_rejected() {
        let password = "TestMasterPassword!2026";
        let mut encrypted = encrypt_vault(password, b"SensitiveData").expect("加密应成功");
        // Simulate a container sealed by v9.0.0
        encrypted[8] = 9;
        let res = decrypt_vault(password, &encrypted);
        assert!(matches!(
            res,
            Err(CryptoError::MinimumAppVersionRequired(_))
        ));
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

    #[test]
    fn test_legacy_gacv_rejected_by_normal_decrypt() {
        let password = "LegacyPassword!123";
        let salt = generate_salt().unwrap();
        let key = derive_key(password, &salt).unwrap();
        let mut nonce = [0u8; NONCE_LEN];
        fill_random_bytes(&mut nonce).unwrap();
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), b"{\"version\":2}".as_slice())
            .unwrap();

        let mut legacy_blob = Vec::new();
        legacy_blob.extend_from_slice(LEGACY_VAULT_MAGIC_BYTES);
        legacy_blob.extend_from_slice(&1u16.to_be_bytes());
        legacy_blob.extend_from_slice(&salt);
        legacy_blob.extend_from_slice(&nonce);
        legacy_blob.extend_from_slice(&ct);

        assert_eq!(
            inspect_vault_header(&legacy_blob),
            VaultContainerKind::LegacyGacvV1
        );
        assert!(matches!(
            decrypt_vault(password, &legacy_blob),
            Err(CryptoError::LegacyContainerRequiresUpgrade)
        ));
        let recovered = decrypt_legacy_gacv_v1(password, &legacy_blob).unwrap();
        assert_eq!(recovered, b"{\"version\":2}");
    }
}
