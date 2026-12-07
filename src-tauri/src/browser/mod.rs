//! Module: Browser Isolation & Fingerprint Injector Subsystem
//! File Path: src-tauri/src/browser/mod.rs
//! Architecture Role: Runtime Environment Virtualization & Process Launcher
//! Dependencies & Triggers:
//!   - Commanded by `commands::launch_account_browser()` from frontend.
//!   - Uses `proxy.rs` to detect proxy nodes and inject local proxy bypass rules.
//!   - Spawns Chromium (Google Chrome / Microsoft Edge / Brave) with dedicated user data dir.
//!
//! Responsibilities:
//!   - Coordinate browser detection, hardware fingerprinting, geolocation, and process launching.
//!   - Re-export unified browser interface to maintain complete backward compatibility.
//!
//! Exit Semantics & Design Rationale:
//!   - Modularized into submodules (detector, fingerprint, geo, launcher)
//!     for decoupled maintenance.
//!   - Agent Quick Reference:
//!     - Primary functions: `launch_account_browser()`, `find_chromium_executable()`,
//!       and `generate_fingerprint_config()`

pub mod detector;
pub mod fingerprint;
pub mod geo;
pub mod launcher;
pub mod session;

pub use detector::*;
pub use fingerprint::*;
pub use geo::*;
pub use launcher::*;
pub use session::*;
