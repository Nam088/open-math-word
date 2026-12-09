use openmath_domain::{
    HistoryEntry, InsertMode, LatexSource, OfficeContext, OfficeTarget, OmmlPayload,
    RenderedPreview, Snippet,
};

use crate::AppError;

/// Driven port for converting LaTeX equations into OMML and `MathML`.
pub trait OmmlCodecPort: Send + Sync {
    /// Converts a validated LaTeX equation into an OMML payload sized for the target font.
    fn latex_to_omml(
        &self,
        src: &LatexSource,
        mode: InsertMode,
        font_size_pt: f64,
    ) -> Result<OmmlPayload, AppError>;

    /// Converts a validated LaTeX equation into `MathML` Core markup.
    fn latex_to_mathml(&self, src: &LatexSource) -> Result<String, AppError>;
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
}

/// Driven port for persisting recently used equations locally.
pub trait HistoryRepositoryPort: Send + Sync {
    fn record(&self, entry: &HistoryEntry) -> Result<(), AppError>;
    fn list_recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError>;
}

/// Driven port for persisting user-saved equation snippets locally.
pub trait SnippetRepositoryPort: Send + Sync {
    fn list_all(&self) -> Result<Vec<Snippet>, AppError>;
    fn save(&self, snippet: &Snippet) -> Result<(), AppError>;
    fn delete(&self, id: &str) -> Result<(), AppError>;
}

/// Driven port for copying equation output to the system clipboard.
pub trait ClipboardPort: Send + Sync {
    fn copy_text(&self, text: &str) -> Result<(), AppError>;
}
