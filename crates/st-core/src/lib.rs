//! `st-core` — модели данных, JSON-схемы и атомарное чтение/запись stream-tracker.
//!
//! Источник истины по форматам: `docs/schema.md`.

pub mod model;
pub mod store;
pub mod timefmt;

pub use model::*;
pub use store::*;
