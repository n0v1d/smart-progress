//! Calculation rules for Momentum, written once for server and desktop app.
//!
//! No database, network, clock or filesystem access belongs in this crate.
//! The specification is `docs/CALCULATIONS.md`.

pub mod achievements;
pub mod breaks;
pub mod days;
pub mod events;
pub mod focus;
pub mod forecast;
pub mod progress;
pub mod reminders;
pub mod reports;
pub mod schedule;
pub mod shop;
pub mod status;
pub mod streaks;
pub mod tasks;
pub mod tracking;
pub mod xp;

pub use rust_decimal::Decimal;
