use serde::{Deserialize, Serialize};

/// Visual style for plain text runs inside an equation (for example `\text{...}`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TextStyle {
    Normal,
    Bold,
    Italic,
    BoldItalic,
    Monospace,
}

/// Large n-ary operators such as integral, sum, and product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NaryOperator {
    Integral,
    DoubleIntegral,
    ContourIntegral,
    Sum,
    Product,
    Coproduct,
    Union,
    Intersection,
}

/// Matrix enclosure style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MatrixKind {
    Plain,
    Parentheses,
    Brackets,
    Braces,
    VerticalBars,
    DoubleVerticalBars,
    Cases,
}

/// Delimiter glyph used with `\left` / `\right`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DelimiterKind {
    ParenOpen,
    ParenClose,
    BracketOpen,
    BracketClose,
    BraceOpen,
    BraceClose,
    Pipe,
    DoublePipe,
    AngleOpen,
    AngleClose,
    Empty,
}

/// Structured mathematical Abstract Syntax Tree (AST) independent of output format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathNode {
    /// Horizontal sequence of math nodes.
    Row(Vec<Self>),
    /// Identifier or variable (for example `x`, `y`, `\alpha`).
    Identifier(String),
    /// Numeric literal (for example `42`, `3.14`).
    Number(String),
    /// Math operator or relation symbol (for example `+`, `=`, `\le`).
    Operator(String),
    /// Plain-text segment such as Vietnamese text in `\text{...}`.
    Text {
        content: String,
        style: TextStyle,
    },
    /// Fraction node (`\frac{num}{den}`).
    Fraction {
        numerator: Box<Self>,
        denominator: Box<Self>,
        show_bar: bool,
    },
    /// Radical node (`\sqrt[index]{radicand}`).
    Radical {
        index: Option<Box<Self>>,
        radicand: Box<Self>,
    },
    /// Base expression with optional subscript and/or superscript.
    Script {
        base: Box<Self>,
        subscript: Option<Box<Self>>,
        superscript: Option<Box<Self>>,
    },
    /// N-ary operator with optional lower/upper limits and operand body.
    Nary {
        operator: NaryOperator,
        lower: Option<Box<Self>>,
        upper: Option<Box<Self>>,
        body: Box<Self>,
    },
    /// Matrix or piecewise `cases` block.
    Matrix {
        kind: MatrixKind,
        rows: Vec<Vec<Self>>,
    },
    /// Stretchy left/right delimiter pair.
    Delimiter {
        left: DelimiterKind,
        right: DelimiterKind,
        body: Box<Self>,
    },
    /// Accent over a base expression (`\vec`, `\hat`, `\bar`, `\tilde`, `\dot`).
    Accent {
        symbol: String,
        base: Box<Self>,
    },
    /// Chemistry expression (`\ce{...}`).
    Chemistry(String),
}
