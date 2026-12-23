//! device-model-platform 领域库骨架。
//!
//! M0 只有版本常量与工程门禁；领域类型（Vendor / Category / DeviceModel /
//! ModelVersion / TagTemplate / Projection）随 M1 落地，设计见
//! `docs/designs/2026-12-22-platform-architecture.md`。

/// 包版本（来自 Cargo.toml）。
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
