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
    TripleIntegral,
    ContourIntegral,
    SurfaceIntegral,
    Sum,
    Product,
    Coproduct,
    Union,
    Intersection,
    DirectSum,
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
    FloorOpen,
    FloorClose,
    CeilOpen,
    CeilClose,
    Empty,
}

impl DelimiterKind {
    /// Returns the Unicode glyph string for this delimiter kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ParenOpen => "(",
            Self::ParenClose => ")",
            Self::BracketOpen => "[",
            Self::BracketClose => "]",
            Self::BraceOpen => "{",
            Self::BraceClose => "}",
            Self::Pipe => "|",
            Self::DoublePipe => "‖",
            Self::AngleOpen => "⟨",
            Self::AngleClose => "⟩",
            Self::FloorOpen => "⌊",
            Self::FloorClose => "⌋",
            Self::CeilOpen => "⌈",
            Self::CeilClose => "⌉",
            Self::Empty => "",
        }
    }
}

/// Visual enclosure style for boxed, canceled, or braced expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnclosureKind {
    Boxed,
    Cancel,
    Overbrace,
    Underbrace,
}

/// Vertical placement for stacked annotations (`\overset` / `\underset`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StackPosition {
    Over,
    Under,
}

/// Horizontal column alignment in `\begin{array}{...}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColumnAlign {
    Left,
    Center,
    Right,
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
    /// Boxed, strike-canceled, overbraced, or underbraced expression with optional annotation.
    Enclosure {
        kind: EnclosureKind,
        body: Box<Self>,
        label: Option<Box<Self>>,
    },
    /// Stacked annotation above or below a base (`\overset`, `\underset`).
    Stacked {
        base: Box<Self>,
        annotation: Box<Self>,
        position: StackPosition,
    },
    /// Aligned tabular array (`\begin{array}{lcr}...\end{array}`).
    AlignedArray {
        alignments: Vec<ColumnAlign>,
        rows: Vec<Vec<Self>>,
    },
    /// Colored math expression (`\textcolor{color}{body}` / `\color{color}{body}`).
    Colored {
        color: String,
        body: Box<Self>,
    },
    /// Extensible arrow with labels above and optionally below (`\xrightarrow[below]{above}`, etc.).
    LabeledArrow {
        arrow: String,
        above: Box<Self>,
        below: Option<Box<Self>>,
    },
    /// Bevelled / slashed inline fraction (`\sfrac{num}{den}`).
    BevelledFraction {
        numerator: Box<Self>,
        denominator: Box<Self>,
    },
    /// Invisible anchor naming the atom that follows it (`\redoxmark{id}`), the end point of a
    /// redox electron-transfer bracket.
    RedoxMark(String),
    /// Electron-transfer bracket drawn between two anchors, above or below the equation
    /// (`\redoxover{from}{to}{label}` / `\redoxunder{from}{to}{label}`). Takes no width.
    RedoxLink {
        from: String,
        to: String,
        label: String,
        position: StackPosition,
    },
}
