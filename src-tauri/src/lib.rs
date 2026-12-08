//! Module: Google Account Manager Core Library Facade
//! File Path: src-tauri/src/lib.rs
//! Architecture Role: Domain Core & Subsystem Re-export Layer
//! Dependencies & Triggers:
//!   - Root of the `account_manager_core` library crate.
//!   - Consumed by desktop binary (`main.rs`) and unit tests.
//!
//! Responsibilities:
//!   - Expose unified API surfaces for crypto, vault, proxy, browser, logger, dialog, and versioning.
//!   - Govern conditional compilation features (`desktop` vs headless core).
//!
//! Exit Semantics & Design Rationale:
//!   - Zero-overhead re-exports; defines crate-level module visibility.
//!   - Human-Recoverable Operations Protocol:
//!     - Standalone Fallback: Exposes headless vault access independently of Tauri runtime.
//!   - Agent Quick Reference:
//!     - Modules: `crypto`, `vault`, `proxy`, `browser`, `dialog`, `logger`, `shim`, `version`, `server`, `window_state`, `paths`

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::panic_in_result_fn,
        clippy::todo,
        clippy::unimplemented
    )
)]

pub mod browser;
#[cfg(feature = "desktop")]
pub mod commands;
pub mod constants;
pub mod crypto;
pub mod dialog;
pub mod legacy_upgrade;
pub mod logger;
pub mod models;
pub mod paths;
pub mod proxy;
pub mod server;
pub mod shim;
pub mod totp;
pub mod vault;
pub mod version;
pub mod window_state;

pub use browser::*;
#[cfg(feature = "desktop")]
pub use commands::*;
pub use constants::*;
pub use crypto::*;
pub use dialog::*;
pub use legacy_upgrade::*;
pub use logger::*;
pub use models::*;
pub use paths::*;
pub use proxy::*;
pub use server::*;
pub use shim::*;
pub use totp::*;
pub use vault::*;
pub use version::*;
pub use window_state::*;
