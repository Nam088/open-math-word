//! Core domain types and business rules for `OpenMathWord`.
//!
//! This crate has zero dependencies on UI frameworks, OS APIs, XML writers,
//! or storage engines.

mod ast;
mod equation;
mod error;
mod latex;

pub use ast::{DelimiterKind, MatrixKind, MathNode, NaryOperator, TextStyle};
pub use equation::{
    CopyFormat, HistoryEntry, InsertMode, OfficeContext, OfficeTarget, OmmlPayload,
    RenderedPreview, Snippet, SymbolCategory, SymbolItem,
};
pub use error::DomainError;
pub use latex::LatexSource;
