use serde::{Deserialize, Serialize};

/// Insertion layout mode in Microsoft Word or `PowerPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InsertMode {
    /// Inserted inline with surrounding paragraph text.
    Inline,
    /// Inserted as a centered display equation (`m:oMathPara`).
    Display,
}

/// Target Office host application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OfficeTarget {
    Word,
    PowerPoint,
}

/// Output format for clipboard copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CopyFormat {
    Latex,
    MathMl,
    Omml,
}

/// Validated Office Math Markup Language (OMML) and `MathML` payload ready for insertion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OmmlPayload {
    /// Raw `<m:oMath>` or `<m:oMathPara>` fragment.
    pub omath_fragment: String,
    /// Minimal `WordOpenXML` package envelope accepted by `Selection.InsertXML` on Windows.
    pub word_open_xml: String,
    /// Standard `MathML` Core markup for macOS Word paste and cross-platform Office consumers.
    pub mathml: String,
}

/// Context read from an active Office selection prior to insertion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OfficeContext {
    pub running: bool,
    pub font_size_pt: f64,
    pub selection_has_omath: bool,
}

impl Default for OfficeContext {
    fn default() -> Self {
        Self {
            running: false,
            font_size_pt: 12.0,
            selection_has_omath: false,
        }
    }
}

/// Output produced by the live preview renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderedPreview {
    /// Human-readable Unicode mathematical representation for immediate GPU display.
    pub unicode_math: String,
    /// `MathML` Core markup.
    pub mathml: String,
    /// Compact OMML XML snippet for inspection.
    pub omath_fragment: String,
    /// Elapsed conversion duration in microseconds.
    pub elapsed_micros: u64,
}

/// Stored history record of an inserted or copied equation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub latex: String,
    pub mode: InsertMode,
    pub timestamp_unix_secs: u64,
}

/// User-saved reusable formula snippet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub latex: String,
    pub shortcut: Option<String>,
}

/// Grouping category for the quick-insert Symbol Palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SymbolCategory {
    Basic,
    Calculus,
    Matrices,
    Greek,
    Relations,
    Chemistry,
}

impl SymbolCategory {
    /// Display label in Vietnamese for UI tabs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Basic => "Cơ bản",
            Self::Calculus => "Giải tích",
            Self::Matrices => "Ma trận",
            Self::Greek => "Hy Lạp",
            Self::Relations => "Quan hệ",
            Self::Chemistry => "Hóa học",
        }
    }
}

/// Clickable symbol/template button in the UI palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolItem {
    pub id: &'static str,
    pub category: SymbolCategory,
    pub display: &'static str,
    pub template: &'static str,
    pub tooltip: &'static str,
}
