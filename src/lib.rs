//! skillguard — security & quality auditor for Agent Skills (SKILL.md packages).
//!
//! Single static binary, no runtime dependencies. Behaviour is aligned with the
//! original Python implementation (v1.0.1) line by line.

pub mod baseline;
pub mod cli;
pub mod config;
pub mod frontmatter;
pub mod gui;
pub mod json;
pub mod models;
pub mod plain;
pub mod report;
pub mod rules;
pub mod scanner;
pub mod trust;

/// Package version (kept in sync with Cargo.toml).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
