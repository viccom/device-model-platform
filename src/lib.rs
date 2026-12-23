//! device-model-platform 领域库。
//!
//! M1 落地厂商/品类/型号目录与候选键检索；详细设计见
//! `docs/designs/2026-12-23-platform-architecture-design.md`。

pub mod api;
pub mod config;
pub mod domain;
pub mod error;
pub mod projection;
pub mod store;

/// 包版本（来自 Cargo.toml）。
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
