use thiserror::Error;

/// Domain-level validation and parsing errors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    /// The equation contains no meaningful LaTeX tokens.
    #[error("Công thức không được để trống")]
    EmptyEquation,

    /// Syntax error encountered while parsing a formula.
    #[error("Lỗi cú pháp tại vị trí {position}: {message}")]
    SyntaxError {
        /// Zero-based byte offset in the normalized LaTeX input.
        position: usize,
        /// Human-readable description of the syntax violation.
        message: String,
    },

    /// Construct is valid LaTeX but not yet supported by the domain AST.
    #[error("Cấu trúc chưa được hỗ trợ: {0}")]
    UnsupportedConstruct(String),
}
