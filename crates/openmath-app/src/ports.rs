use openmath_domain::{
    AppPreferences, ExportOptions, GraphicPayload, HistoryEntry, InsertMode, LatexSource,
    MathFontChoice, MathNode, OfficeContext, OfficeTarget, OmmlPayload, RenderedPreview, Snippet,
};

use crate::AppError;

/// Driven port for converting LaTeX equations into OMML, `MathML`, `SVG`, `PNG`, and reverse LaTeX.
pub trait OmmlCodecPort: Send + Sync {
    /// Converts a validated LaTeX equation into an OMML payload sized for the target font.
    fn latex_to_omml(
        &self,
        src: &LatexSource,
        mode: InsertMode,
        font_size_pt: f64,
    ) -> Result<OmmlPayload, AppError>;

    /// Like [`Self::latex_to_omml`], typeset for the chosen math font. Times New Roman gives
    /// the `MathType` look on paper; codecs without font support ignore `font`.
    fn latex_to_omml_with_font(
        &self,
        src: &LatexSource,
        mode: InsertMode,
        font_size_pt: f64,
        font: MathFontChoice,
    ) -> Result<OmmlPayload, AppError> {
        let _ = font;
        self.latex_to_omml(src, mode, font_size_pt)
    }

    /// Converts a validated LaTeX equation into `MathML` Core markup.
    fn latex_to_mathml(&self, src: &LatexSource) -> Result<String, AppError>;

    /// Converts an `OMML` or `MathML` XML string back into normalized LaTeX source.
    fn omml_or_mathml_to_latex(&self, markup: &str) -> Result<LatexSource, AppError>;

    /// Serializes a structured [`MathNode`] AST directly into canonical LaTeX source.
    fn ast_to_latex(&self, node: &MathNode) -> Result<LatexSource, AppError>;

    /// Renders a validated LaTeX equation into a standalone `SVG` document.
    fn latex_to_svg(&self, src: &LatexSource, opts: &ExportOptions) -> Result<String, AppError>;

    /// Renders a validated LaTeX equation into raster `PNG` bytes at the configured `DPI`.
    fn latex_to_png(&self, src: &LatexSource, opts: &ExportOptions) -> Result<Vec<u8>, AppError>;

    /// Renders a validated LaTeX equation into a single-page `PDF` document at the configured `DPI`.
    fn latex_to_pdf(&self, _src: &LatexSource, _opts: &ExportOptions) -> Result<Vec<u8>, AppError> {
        Err(AppError::ConversionFailed(
            "Chưa hỗ trợ xuất PDF trên codec này".to_string(),
        ))
    }

    /// Rasterizes a standalone `SVG` document into `PNG` bytes at the given `HiDPI` scale factor.
    fn svg_to_png(&self, _svg: &str, _scale: f32) -> Result<Vec<u8>, AppError> {
        Err(AppError::ConversionFailed(
            "Chưa hỗ trợ chuyển đổi SVG sang PNG trên codec này".to_string(),
        ))
    }

    /// Converts legacy VNI-encoded Vietnamese text inside `\text{...}` spans to Unicode.
    fn normalize_vni_latex(&self, raw_latex: &str) -> String;
}

/// Driven port for producing fast live previews for the UI.
pub trait PreviewRendererPort: Send + Sync {
    fn render_preview(&self, src: &LatexSource) -> Result<RenderedPreview, AppError>;
}

/// Driven port for interacting with a running Microsoft Office application.
pub trait OfficeBridgePort: Send + Sync {
    fn get_context(&self, target: OfficeTarget) -> Result<OfficeContext, AppError>;

    /// Inserts an OMML payload into the active selection and returns elapsed milliseconds.
    fn insert_omml(
        &self,
        target: OfficeTarget,
        payload: &OmmlPayload,
        mode: InsertMode,
    ) -> Result<u64, AppError>;

    /// Reads the `WordOpenXML` / `OMML` of the active equation selection when supported.
    fn read_selected_omml(&self, _target: OfficeTarget) -> Result<Option<String>, AppError> {
        Ok(None)
    }

    /// Updates the currently selected equation in place when supported.
    fn update_selected_omml(
        &self,
        _target: OfficeTarget,
        _payload: &OmmlPayload,
        _mode: InsertMode,
    ) -> Result<u64, AppError> {
        Err(AppError::OfficeComError(
            "Chưa hỗ trợ cập nhật công thức tại chỗ trên nền tảng này".to_string(),
        ))
    }

    /// Inserts a rasterized `HiDPI` PNG graphic into the active Office document or slide.
    fn insert_graphic(
        &self,
        _target: OfficeTarget,
        _graphic: &GraphicPayload,
    ) -> Result<(), AppError> {
        Err(AppError::OfficeComError(
            "Chưa hỗ trợ chèn hình ảnh trực tiếp trên nền tảng này".to_string(),
        ))
    }
}

/// Driven port for persisting recently used equations locally.
pub trait HistoryRepositoryPort: Send + Sync {
    fn record(&self, entry: &HistoryEntry) -> Result<(), AppError>;
    fn list_recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError>;
}

/// Driven port for persisting user-saved equation snippets and application preferences locally.
pub trait SnippetRepositoryPort: Send + Sync {
    fn list_all(&self) -> Result<Vec<Snippet>, AppError>;
    fn save(&self, snippet: &Snippet) -> Result<(), AppError>;
    fn delete(&self, id: &str) -> Result<(), AppError>;

    /// Loads persisted user preferences, defaulting cleanly when unsupported.
    fn load_preferences(&self) -> Result<AppPreferences, AppError> {
        Ok(AppPreferences::default())
    }

    /// Persists user preferences atomically.
    fn save_preferences(&self, _prefs: &AppPreferences) -> Result<(), AppError> {
        Ok(())
    }
}

/// Driven port for copying equation output to the system clipboard.
pub trait ClipboardPort: Send + Sync {
    fn copy_text(&self, text: &str) -> Result<(), AppError>;
}
