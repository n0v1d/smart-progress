//! Calculation rules for Momentum, written once for server and desktop app.
//!
//! No database, network, clock or filesystem access belongs in this crate.
//! The specification is `docs/CALCULATIONS.md`.

pub mod progress;

pub use rust_decimal::Decimal;
