//! Module: Local Proxy Client & Node Discovery Subsystem
//! File Path: src-tauri/src/proxy/mod.rs
//! Architecture Role: Network Virtualization & Upstream Proxy Integrator
//! Dependencies & Triggers:
//!   - Interacts with local proxy cores (Clash Verge, Clash for Windows, v2rayN, Sing-box).
//!   - Triggered by `browser.rs` and frontend proxy management commands.
//!
//! Responsibilities:
//!   - Auto-discover local running proxy client instances via port scanning and config lookup.
//!   - Query external REST APIs of Clash/Sing-box for active node lists and latency.
//!   - Perform health checking and proxy port connectivity testing.
//!
//! Exit Semantics & Design Rationale:
//!   - Modularized into types, discovery, controller, parser, and allocator for high cohesion.
//!   - Human-Recoverable Operations Protocol:
//!     - Proxy Client Port Changed: Auto-scans standard port ranges (7890-7897, 9090, 9097, 10808).
//!   - Agent Quick Reference:
//!     - Primary functions: `detect_running_proxy_clients()`, `query_clash_nodes()`

pub mod allocator;
pub mod controller;
pub mod discovery;
pub mod parser;
pub mod types;

pub use allocator::*;
pub use controller::*;
pub use discovery::*;
pub use parser::*;
pub use types::*;
