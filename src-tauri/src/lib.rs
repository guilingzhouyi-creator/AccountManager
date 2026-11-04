//! Module: Google Account Manager Core Library Facade
//! File Path: src-tauri/src/lib.rs
//! Architecture Role: Domain Core & Subsystem Re-export Layer
//! Dependencies & Triggers:
//!   - Root of the `google_account_manager_core` library crate.
//!   - Consumed by desktop binary (`main.rs`), standalone CLI (`standalone.rs`), and unit tests.
//! Responsibilities:
//!   - Expose unified API surfaces for crypto, vault, proxy, browser, logger, dialog, and versioning.
//!   - Govern conditional compilation features (`desktop` vs headless core).
//! Exit Semantics & Design Rationale:
//!   - Zero-overhead re-exports; defines crate-level module visibility.
//!   - Human-Recoverable Operations Protocol:
//!     - Standalone Fallback: Exposes headless vault access independently of Tauri runtime.
//!   - Agent Quick Reference:
//!     - Modules: `crypto`, `vault`, `proxy`, `browser`, `dialog`, `logger`, `shim`, `version`, `server`, `window_state`, `paths`

pub mod constants;
pub mod dialog;
pub mod logger;
pub mod paths;
pub mod shim;
pub mod window_state;
#[cfg(feature = "desktop")]
pub mod commands;
pub mod browser;
pub mod crypto;
pub mod models;
pub mod proxy;
pub mod server;
pub mod totp;
pub mod vault;
pub mod version;

pub use constants::*;
pub use dialog::*;
pub use logger::*;
pub use paths::*;
pub use shim::*;
pub use window_state::*;
#[cfg(feature = "desktop")]
pub use commands::*;
pub use browser::*;
pub use crypto::*;
pub use models::*;
pub use proxy::*;
pub use server::*;
pub use totp::*;
pub use vault::*;
pub use version::*;

