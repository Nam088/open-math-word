use serde::{Deserialize, Serialize};

use crate::MathNode;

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
    Svg,
}

/// Preferred mathematical typeface used for 2D preview and vector export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum MathFontChoice {
    #[default]
    SystemSerif,
    CambriaMath,
    StixTwo,
    TimesNewRoman,
}

impl MathFontChoice {
    /// All selectable mathematical font presets in UI order.
    pub const ALL: [Self; 4] = [
        Self::SystemSerif,
        Self::CambriaMath,
        Self::StixTwo,
        Self::TimesNewRoman,
    ];

    /// Short human-readable label shown in the UI selector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SystemSerif => "Georgia Serif",
            Self::CambriaMath => "Cambria Math",
            Self::StixTwo => "STIX Two",
            Self::TimesNewRoman => "Times New Roman",
        }
    }

    /// CSS / OS font-family name passed to the renderer and SVG exporter.
    #[must_use]
    pub const fn font_family(self) -> &'static str {
        match self {
            Self::SystemSerif => "Georgia",
            Self::CambriaMath => "Cambria Math",
            Self::StixTwo => "STIX Two Math",
            Self::TimesNewRoman => "Times New Roman",
        }
    }
}

/// Options controlling `SVG` and `PNG` raster export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportOptions {
    pub dpi: u32,
    pub transparent_bg: bool,
    pub font_family: String,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            dpi: 300,
            transparent_bg: false,
            font_family: MathFontChoice::SystemSerif.font_family().to_string(),
        }
    }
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

/// Rasterized `HiDPI` PNG and vector SVG graphic payload ready for direct Office insertion.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GraphicPayload {
    pub png_bytes: Vec<u8>,
    pub svg: String,
    pub width_pt: f64,
    pub height_pt: f64,
    pub alt_text: String,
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
    /// Parsed structured AST for native 2D GPU equation rendering.
    #[serde(default)]
    pub ast: Option<MathNode>,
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
    Functions,
    Greek,
    Relations,
    Delimiters,
    Chemistry,
}

impl SymbolCategory {
    /// All categories in recommended ribbon display order.
    pub const ALL: [Self; 8] = [
        Self::Basic,
        Self::Calculus,
        Self::Matrices,
        Self::Functions,
        Self::Greek,
        Self::Relations,
        Self::Delimiters,
        Self::Chemistry,
    ];

    /// Display label in Vietnamese for UI tabs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Basic => "Cơ bản",
            Self::Calculus => "Giải tích",
            Self::Matrices => "Ma trận & Hệ",
            Self::Functions => "Hàm & Dấu mũ",
            Self::Greek => "Hy Lạp",
            Self::Relations => "Quan hệ & Logic",
            Self::Delimiters => "Ngoặc & Bao",
            Self::Chemistry => "Lý & Hóa",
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

/// Persisted user interface and workflow preferences across application restarts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    pub locale: String,
    pub theme_mode: String,
    pub math_font: MathFontChoice,
    pub editor_align: String,
    pub editor_valign: String,
    pub show_eq_number: bool,
    pub vertical_rail_visible: bool,
    pub office_target: OfficeTarget,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            locale: "vi".to_string(),
            theme_mode: "light".to_string(),
            math_font: MathFontChoice::StixTwo,
            editor_align: "left".to_string(),
            editor_valign: "top".to_string(),
            show_eq_number: true,
            vertical_rail_visible: true,
            office_target: OfficeTarget::Word,
        }
    }
}
