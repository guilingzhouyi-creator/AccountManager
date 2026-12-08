//! Module: Backend System Constants & Platform Defaults
//! File Path: src-tauri/src/constants.rs
//! Architecture Role: Central Constants & Magic Value Repository
//! Dependencies & Triggers:
//!   - Utilized across network, crypto, proxy, and browser subsystems.
//!
//! Responsibilities:
//!   - Maintain single source of truth for network probe timeouts and buffer boundaries.
//!   - Centralize cryptographic magic bytes and disk cache limits.
//!
//! Exit Semantics & Design Rationale:
//!   - Compile-time static constants ensuring zero runtime overhead.
//!   - Agent Quick Reference:
//!     - Key constants: `VAULT_MAGIC_BYTES`, `DEFAULT_TCP_CONNECT_TIMEOUT_MS`

pub const DEFAULT_TCP_CONNECT_TIMEOUT_MS: u64 = 800;
pub const DEFAULT_TCP_READ_TIMEOUT_MS: u64 = 1200;
pub const DEFAULT_TCP_WRITE_TIMEOUT_MS: u64 = 800;
pub const CONTROLLER_HTTP_TIMEOUT_MS: u64 = 1500;

pub const VAULT_MAGIC_BYTES: &[u8; 4] = b"AMVT";
pub const LEGACY_VAULT_MAGIC_BYTES: &[u8; 4] = b"GACV";
pub const VAULT_CONTAINER_VERSION: u16 = 2;
pub const AMVT_HEADER_LEN: usize = 64;
pub const AMVT_FLAG_AAD_SEALED: u16 = 0x0001;
pub const ARGON2_SALT_LENGTH: usize = 32;
pub const AES_GCM_NONCE_LENGTH: usize = 12;

pub const DEFAULT_LOG_ROTATION_SIZE_BYTES: u64 = 10 * 1024 * 1024;
pub const DISK_CACHE_SIZE_BYTES: u64 = 52_428_800;
pub const MEDIA_CACHE_SIZE_BYTES: u64 = 20_971_520;
