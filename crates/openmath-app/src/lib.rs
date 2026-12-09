//! Application layer: Use Cases, Driven Port traits, and Symbol Catalog.
//!
//! Depends ONLY on `openmath-domain` and never references concrete adapters or UI crates.

mod catalog;
mod error;
mod ports;
mod services;

pub use catalog::{all_symbols, search_symbols, symbols_for_category};
pub use error::AppError;
pub use ports::{
    ClipboardPort, HistoryRepositoryPort, OfficeBridgePort, OmmlCodecPort, PreviewRendererPort,
    SnippetRepositoryPort,
};
pub use services::{AppServices, InsertOutcome};
