//! Core domain types and business rules for `OpenMathWord`.
//!
//! This crate has zero dependencies on UI frameworks, OS APIs, XML writers,
//! or storage engines.

mod ast;
mod equation;
mod error;
mod latex;

pub use ast::{
    ColumnAlign, DelimiterKind, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition,
    TextStyle,
};
pub use equation::{
    AppPreferences, CopyFormat, ExportOptions, GraphicPayload, HistoryEntry, InsertMode,
    MathFontChoice, OfficeContext, OfficeTarget, OmmlPayload, RenderedPreview, Snippet,
    SymbolCategory, SymbolItem,
};
pub use error::DomainError;
pub use latex::LatexSource;
