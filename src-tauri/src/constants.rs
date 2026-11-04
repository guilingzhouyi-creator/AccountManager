//! Module: Backend System Constants & Platform Defaults
//! File Path: src-tauri/src/constants.rs
//! Architecture Role: Central Constants & Magic Value Repository
//! Dependencies & Triggers:
//!   - Utilized across network, crypto, proxy, and browser subsystems.
//! Responsibilities:
//!   - Maintain single source of truth for network probe timeouts and port ranges.
//!   - Centralize cryptographic magic bytes and buffer boundaries.
//! Exit Semantics & Design Rationale:
//!   - Compile-time static constants ensuring zero runtime overhead.
//!   - Agent Quick Reference:
//!     - Key constants: `CLASH_DEFAULT_PORTS`, `DEFAULT_TCP_CONNECT_TIMEOUT_MS`

pub const DEFAULT_TCP_CONNECT_TIMEOUT_MS: u64 = 800;
pub const DEFAULT_TCP_READ_TIMEOUT_MS: u64 = 1200;
pub const DEFAULT_TCP_WRITE_TIMEOUT_MS: u64 = 800;
pub const CONTROLLER_HTTP_TIMEOUT_MS: u64 = 1500;
pub const CONTROLLER_PIPE_TIMEOUT_MS: u64 = 1200;

pub const CLASH_DEFAULT_PORTS: [u16; 8] = [7890, 7891, 7892, 7893, 7894, 7895, 7896, 7897];
pub const CONTROLLER_DEFAULT_PORTS: [u16; 6] = [9090, 9097, 9091, 9092, 9093, 9094];

pub const VAULT_MAGIC_BYTES: &[u8; 4] = b"GACV";
pub const ARGON2_SALT_LENGTH: usize = 32;
pub const AES_GCM_NONCE_LENGTH: usize = 12;

pub const DEFAULT_LOG_ROTATION_SIZE_BYTES: u64 = 10 * 1024 * 1024;
pub const DISK_CACHE_SIZE_BYTES: u64 = 52_428_800;
pub const MEDIA_CACHE_SIZE_BYTES: u64 = 20_971_520;

