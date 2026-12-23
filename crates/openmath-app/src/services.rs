use std::fs;
use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use openmath_domain::{
    AppPreferences, CopyFormat, ExportOptions, GraphicPayload, HistoryEntry, InsertMode,
    LatexSource, MathFontChoice, MathNode, OfficeContext, OfficeTarget, RenderedPreview, Snippet,
};

use crate::{
    AppError, ClipboardPort, HistoryRepositoryPort, OfficeBridgePort, OmmlCodecPort,
    PreviewRendererPort, SnippetRepositoryPort,
};

static NEXT_ID_SEQ: AtomicU64 = AtomicU64::new(1);

/// Result returned to the UI after inserting an equation into Microsoft Office.
#[derive(Debug, Clone, PartialEq)]
pub struct InsertOutcome {
    pub font_size_pt: f64,
    pub elapsed_ms: u64,
}

/// Application Use-Case facade injected into the presentation layer.
pub struct AppServices {
    omml_codec: Arc<dyn OmmlCodecPort>,
    preview_renderer: Arc<dyn PreviewRendererPort>,
    office_bridge: Arc<dyn OfficeBridgePort>,
    history_repo: Arc<dyn HistoryRepositoryPort>,
    snippet_repo: Arc<dyn SnippetRepositoryPort>,
    clipboard: Arc<dyn ClipboardPort>,
    /// Font equations are typeset in when sent to Office as OMML.
    office_font: RwLock<MathFontChoice>,
}

impl AppServices {
    /// Chooses the font for equations sent to Office (see
    /// [`OmmlCodecPort::latex_to_omml_with_font`]).
    pub fn set_office_font(&self, font: MathFontChoice) {
        *self
            .office_font
            .write()
            .unwrap_or_else(PoisonError::into_inner) = font;
    }

    fn office_font(&self) -> MathFontChoice {
        *self
            .office_font
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    #[must_use]
    pub fn new(
        omml_codec: Arc<dyn OmmlCodecPort>,
        preview_renderer: Arc<dyn PreviewRendererPort>,
        office_bridge: Arc<dyn OfficeBridgePort>,
        history_repo: Arc<dyn HistoryRepositoryPort>,
        snippet_repo: Arc<dyn SnippetRepositoryPort>,
        clipboard: Arc<dyn ClipboardPort>,
    ) -> Self {
        Self {
            omml_codec,
            preview_renderer,
            office_bridge,
            history_repo,
            snippet_repo,
            clipboard,
            office_font: RwLock::new(MathFontChoice::default()),
        }
    }

    /// Validates raw LaTeX text and renders a live preview without touching Microsoft Office.
    pub fn build_live_preview(&self, raw_latex: &str) -> Result<RenderedPreview, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        self.preview_renderer.render_preview(&src)
    }

    /// Queries the target Microsoft Office host status and active cursor font size.
    pub fn check_office_status(&self, target: OfficeTarget) -> Result<OfficeContext, AppError> {
        let mut context = self.office_bridge.get_context(target)?;
        context.font_size_pt = sanitize_font_size(context.font_size_pt);
        Ok(context)
    }

    /// Reads cursor font size from Office, converts LaTeX to OMML, inserts it, and records history.
    pub fn insert_into_office(
        &self,
        raw_latex: &str,
        target: OfficeTarget,
        mode: InsertMode,
    ) -> Result<InsertOutcome, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let context = self.office_bridge.get_context(target)?;
        if !context.running {
            return Err(AppError::OfficeNotRunning);
        }

        let font_size_pt = sanitize_font_size(context.font_size_pt);
        let payload =
            self.omml_codec
                .latex_to_omml_with_font(&src, mode, font_size_pt, self.office_font())?;
        let elapsed_ms = self.office_bridge.insert_omml(target, &payload, mode)?;

        let now = unix_timestamp_secs();
        let entry = HistoryEntry {
            id: format!("eq_{now}_{}", src.as_str().len()),
            latex: src.as_str().to_string(),
            mode,
            timestamp_unix_secs: now,
        };
        // History persistence is non-fatal for insertion UX, but errors propagate if storage fails.
        self.history_repo.record(&entry)?;

        Ok(InsertOutcome {
            font_size_pt,
            elapsed_ms,
        })
    }

    /// Converts and copies the equation in the requested format to the system clipboard.
    pub fn copy_to_clipboard(
        &self,
        raw_latex: &str,
        format: CopyFormat,
        mode: InsertMode,
    ) -> Result<String, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let text = match format {
            CopyFormat::Latex => src.as_str().to_string(),
            CopyFormat::MathMl => self.omml_codec.latex_to_mathml(&src)?,
            CopyFormat::Omml => {
                self.omml_codec
                    .latex_to_omml_with_font(&src, mode, 12.0, self.office_font())?
                    .omath_fragment
            }
            CopyFormat::Svg => self
                .omml_codec
                .latex_to_svg(&src, &ExportOptions::default())?,
        };
        self.clipboard.copy_text(&text)?;
        Ok(text)
    }

    /// Serializes an edited visual AST back into normalized LaTeX source.
    pub fn ast_to_latex(&self, node: &MathNode) -> Result<String, AppError> {
        let src = self.omml_codec.ast_to_latex(node)?;
        Ok(src.as_str().to_string())
    }

    /// Converts pasted or read `OMML` / `MathML` markup back into LaTeX source.
    pub fn import_omml_or_mathml(&self, markup: &str) -> Result<String, AppError> {
        let src = self.omml_codec.omml_or_mathml_to_latex(markup)?;
        Ok(src.as_str().to_string())
    }

    /// Reads the currently selected equation from Office and converts it into LaTeX if present.
    pub fn read_selected_from_office(
        &self,
        target: OfficeTarget,
    ) -> Result<Option<String>, AppError> {
        let Some(xml) = self.office_bridge.read_selected_omml(target)? else {
            return Ok(None);
        };
        let latex = self.import_omml_or_mathml(&xml)?;
        Ok(Some(latex))
    }

    /// Replaces the currently selected equation in Office with an updated OMML equation.
    pub fn update_selected_in_office(
        &self,
        raw_latex: &str,
        target: OfficeTarget,
        mode: InsertMode,
    ) -> Result<InsertOutcome, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let context = self.office_bridge.get_context(target)?;
        if !context.running {
            return Err(AppError::OfficeNotRunning);
        }
        let font_size_pt = sanitize_font_size(context.font_size_pt);
        let payload =
            self.omml_codec
                .latex_to_omml_with_font(&src, mode, font_size_pt, self.office_font())?;
        let elapsed_ms = self
            .office_bridge
            .update_selected_omml(target, &payload, mode)?;
        Ok(InsertOutcome {
            font_size_pt,
            elapsed_ms,
        })
    }

    /// Renders a standalone `SVG` document from raw LaTeX.
    pub fn export_svg(&self, raw_latex: &str, opts: &ExportOptions) -> Result<String, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        self.omml_codec.latex_to_svg(&src, opts)
    }

    /// Rasterizes a standalone `SVG` document into `PNG` bytes at the given `HiDPI` scale factor.
    pub fn svg_to_png(&self, svg: &str, scale: f32) -> Result<Vec<u8>, AppError> {
        if svg.trim().is_empty() {
            return Err(AppError::ConversionFailed(
                "Dữ liệu SVG trống, không thể chuyển sang PNG".to_string(),
            ));
        }
        self.omml_codec.svg_to_png(svg, scale)
    }

    /// Inserts a `HiDPI` PNG graphic payload directly into the active Microsoft Office selection.
    ///
    /// When `graphic.png_bytes` is empty and `graphic.svg` is provided, rasterizes the SVG at
    /// 300 DPI (`3.125x` over 96 DPI) prior to insertion.
    pub fn insert_graphic_into_office(
        &self,
        target: OfficeTarget,
        graphic: &GraphicPayload,
    ) -> Result<(), AppError> {
        let context = self.office_bridge.get_context(target)?;
        if !context.running {
            return Err(AppError::OfficeNotRunning);
        }

        if !graphic.png_bytes.is_empty() {
            return self.office_bridge.insert_graphic(target, graphic);
        }

        if graphic.svg.trim().is_empty() {
            return Err(AppError::ConversionFailed(
                "Dữ liệu hình ảnh PNG/SVG trống, không thể chèn vào Microsoft Office".to_string(),
            ));
        }

        let png_bytes = self.omml_codec.svg_to_png(&graphic.svg, 300.0 / 96.0)?;
        let hydrated = GraphicPayload {
            png_bytes,
            svg: graphic.svg.clone(),
            width_pt: graphic.width_pt,
            height_pt: graphic.height_pt,
            alt_text: graphic.alt_text.clone(),
        };
        self.office_bridge.insert_graphic(target, &hydrated)
    }

    /// Writes a standalone `SVG` export to `path`, returning bytes written.
    pub fn export_svg_to_file(
        &self,
        raw_latex: &str,
        path: &Path,
        opts: &ExportOptions,
    ) -> Result<usize, AppError> {
        let svg = self.export_svg(raw_latex, opts)?;
        write_export_bytes(path, svg.as_bytes(), "SVG")
    }

    /// Renders and writes a `PNG` export at `opts.dpi` to `path`, returning bytes written.
    pub fn export_png_to_file(
        &self,
        raw_latex: &str,
        path: &Path,
        opts: &ExportOptions,
    ) -> Result<usize, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let bytes = self.omml_codec.latex_to_png(&src, opts)?;
        write_export_bytes(path, &bytes, "PNG")
    }

    /// Renders and writes a single-page `PDF` export at `opts.dpi` to `path`, returning bytes written.
    pub fn export_pdf_to_file(
        &self,
        raw_latex: &str,
        path: &Path,
        opts: &ExportOptions,
    ) -> Result<usize, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let bytes = self.omml_codec.latex_to_pdf(&src, opts)?;
        write_export_bytes(path, &bytes, "PDF")
    }

    /// Writes a standalone LaTeX display equation (`.tex`) file to `path`, returning bytes written.
    pub fn export_latex_to_file(&self, raw_latex: &str, path: &Path) -> Result<usize, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let content = format!("% Generated by OpenMathWord\n\\[\n{}\n\\]\n", src.as_str());
        write_export_bytes(path, content.as_bytes(), "LaTeX")
    }

    /// Writes a standalone `MathML` XML (`.mml`) file to `path`, returning bytes written.
    pub fn export_mathml_to_file(&self, raw_latex: &str, path: &Path) -> Result<usize, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let mathml = self.omml_codec.latex_to_mathml(&src)?;
        let content = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{mathml}\n");
        write_export_bytes(path, content.as_bytes(), "MathML")
    }

    /// Writes a standalone `OMML` XML (`.xml`) file to `path`, returning bytes written.
    pub fn export_omml_to_file(&self, raw_latex: &str, path: &Path) -> Result<usize, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let payload = self
            .omml_codec
            .latex_to_omml(&src, InsertMode::Display, 12.0)?;
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}\n",
            payload.omath_fragment
        );
        write_export_bytes(path, content.as_bytes(), "OMML")
    }

    /// Normalizes legacy VNI Vietnamese text inside `\text{...}` blocks of `raw_latex`.
    #[must_use]
    pub fn normalize_vni(&self, raw_latex: &str) -> String {
        self.omml_codec.normalize_vni_latex(raw_latex)
    }

    pub fn list_recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError> {
        self.history_repo.list_recent(limit)
    }

    /// Searches equation history case-insensitively by LaTeX text, returning at most `limit` items.
    pub fn search_history(&self, query: &str, limit: usize) -> Result<Vec<HistoryEntry>, AppError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return self.history_repo.list_recent(limit);
        }
        let entries = self.history_repo.list_recent(usize::MAX)?;
        Ok(entries
            .into_iter()
            .filter(|entry| entry.latex.to_lowercase().contains(&needle))
            .take(limit)
            .collect())
    }

    pub fn list_snippets(&self) -> Result<Vec<Snippet>, AppError> {
        self.snippet_repo.list_all()
    }

    pub fn save_snippet(&self, title: &str, raw_latex: &str) -> Result<Snippet, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        let clean_title = title.trim();
        let final_title = if clean_title.is_empty() {
            "Mẫu công thức"
        } else {
            clean_title
        };
        let seq = NEXT_ID_SEQ.fetch_add(1, Ordering::Relaxed);
        let snippet = Snippet {
            id: format!("snip_{}_{seq}", unix_timestamp_secs()),
            title: final_title.to_string(),
            latex: src.as_str().to_string(),
            shortcut: None,
        };
        self.snippet_repo.save(&snippet)?;
        Ok(snippet)
    }

    /// Deletes a saved snippet by its identifier.
    pub fn delete_snippet(&self, id: &str) -> Result<(), AppError> {
        self.snippet_repo.delete(id)
    }

    /// Loads persisted user interface and workflow preferences.
    pub fn load_preferences(&self) -> Result<AppPreferences, AppError> {
        self.snippet_repo.load_preferences()
    }

    /// Saves user interface and workflow preferences atomically.
    pub fn save_preferences(&self, prefs: &AppPreferences) -> Result<(), AppError> {
        self.snippet_repo.save_preferences(prefs)
    }

    /// Exports all saved snippets as a pretty-printed JSON array string.
    pub fn export_snippets_json(&self) -> Result<String, AppError> {
        let snippets = self.snippet_repo.list_all()?;
        serde_json::to_string_pretty(&snippets)
            .map_err(|e| AppError::StorageError(format!("Không thể xuất JSON mẫu công thức: {e}")))
    }

    /// Validates and imports snippets from a JSON array string, returning the count imported.
    ///
    /// Every snippet's LaTeX source is validated via [`LatexSource::parse`] before any item is
    /// saved, so invalid input leaves the repository untouched.
    pub fn import_snippets_json(&self, raw_json: &str) -> Result<usize, AppError> {
        let imported: Vec<Snippet> = serde_json::from_str(raw_json).map_err(|e| {
            AppError::StorageError(format!("Dữ liệu JSON mẫu công thức không hợp lệ: {e}"))
        })?;

        let now = unix_timestamp_secs();
        let mut validated = Vec::with_capacity(imported.len());
        for item in imported {
            let src = LatexSource::parse(&item.latex)?;
            let trimmed_id = item.id.trim();
            let id = if trimmed_id.is_empty() {
                let seq = NEXT_ID_SEQ.fetch_add(1, Ordering::Relaxed);
                format!("snip_imp_{now}_{seq}")
            } else {
                trimmed_id.to_string()
            };
            let trimmed_title = item.title.trim();
            let title = if trimmed_title.is_empty() {
                "Mẫu công thức".to_string()
            } else {
                trimmed_title.to_string()
            };
            let shortcut = item
                .shortcut
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            validated.push(Snippet {
                id,
                title,
                latex: src.as_str().to_string(),
                shortcut,
            });
        }

        for snippet in &validated {
            self.snippet_repo.save(snippet)?;
        }
        Ok(validated.len())
    }

    /// Seeds useful Vietnamese Math, Physics, and Chemistry starter snippets if none exist yet.
    ///
    /// Returns the number of snippets added (`0` if the repository is already non-empty).
    pub fn seed_starter_snippets_if_empty(&self) -> Result<usize, AppError> {
        if !self.snippet_repo.list_all()?.is_empty() {
            return Ok(0);
        }

        let starters = starter_snippets();
        for snippet in &starters {
            self.snippet_repo.save(snippet)?;
        }
        Ok(starters.len())
    }
}

fn starter_snippets() -> Vec<Snippet> {
    vec![
        Snippet {
            id: "starter_quadratic".to_string(),
            title: "Công thức nghiệm bậc hai".to_string(),
            latex: "x = \\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}".to_string(),
            shortcut: None,
        },
        Snippet {
            id: "starter_integral".to_string(),
            title: "Tích phân Newton-Leibniz".to_string(),
            latex: "\\int_{a}^{b} f(x)\\,dx = \\left. F(x) \\right|_{a}^{b}".to_string(),
            shortcut: None,
        },
        Snippet {
            id: "starter_linear_system".to_string(),
            title: "Hệ phương trình tuyến tính".to_string(),
            latex: "\\begin{cases} a_{1}x + b_{1}y = c_{1} \\\\ a_{2}x + b_{2}y = c_{2} \\end{cases}"
                .to_string(),
            shortcut: None,
        },
        Snippet {
            id: "starter_matrix_2x2".to_string(),
            title: "Ma trận vuông 2×2".to_string(),
            latex: "A = \\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}".to_string(),
            shortcut: None,
        },
        Snippet {
            id: "starter_physics_harmonic".to_string(),
            title: "Dao động điều hòa (Vật lý)".to_string(),
            latex: "x = A \\cos(\\omega t + \\varphi)".to_string(),
            shortcut: None,
        },
        Snippet {
            id: "starter_chemistry_equilibrium".to_string(),
            title: "Cân bằng hóa học (Hóa học)".to_string(),
            latex: "\\ce{N2 + 3H2 <=> 2NH3}".to_string(),
            shortcut: None,
        },
    ]
}

fn write_export_bytes(path: &Path, bytes: &[u8], kind: &str) -> Result<usize, AppError> {
    fs::write(path, bytes)
        .map_err(|e| AppError::StorageError(format!("Không thể lưu tệp {kind}: {e}")))?;
    Ok(bytes.len())
}

fn sanitize_font_size(pt: f64) -> f64 {
    if pt.is_finite() && (4.0..=200.0).contains(&pt) {
        pt
    } else {
        12.0
    }
}

fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use openmath_domain::{DomainError, OfficeContext, OmmlPayload};

    use super::*;

    struct FakeOmmlCodec;
    impl OmmlCodecPort for FakeOmmlCodec {
        fn latex_to_omml(
            &self,
            src: &LatexSource,
            mode: InsertMode,
            font_size_pt: f64,
        ) -> Result<OmmlPayload, AppError> {
            let tag = match mode {
                InsertMode::Inline => "m:oMath",
                InsertMode::Display => "m:oMathPara",
            };
            let frag = format!("<{tag} data-pt=\"{font_size_pt}\">{}</{tag}>", src.as_str());
            Ok(OmmlPayload {
                omath_fragment: frag.clone(),
                word_open_xml: format!("<pkg:package>{frag}</pkg:package>"),
                mathml: format!("<math>{}</math>", src.as_str()),
            })
        }

        fn latex_to_mathml(&self, src: &LatexSource) -> Result<String, AppError> {
            Ok(format!("<math>{}</math>", src.as_str()))
        }

        fn omml_or_mathml_to_latex(&self, markup: &str) -> Result<LatexSource, AppError> {
            let trimmed = markup
                .trim()
                .trim_start_matches("<m:oMath>")
                .trim_end_matches("</m:oMath>");
            Ok(LatexSource::parse(trimmed)?)
        }

        fn ast_to_latex(&self, _node: &MathNode) -> Result<LatexSource, AppError> {
            Ok(LatexSource::parse("x")?)
        }

        fn latex_to_svg(&self, src: &LatexSource, _opts: &ExportOptions) -> Result<String, AppError> {
            Ok(format!("<svg>{}</svg>", src.as_str()))
        }

        fn latex_to_png(&self, _src: &LatexSource, _opts: &ExportOptions) -> Result<Vec<u8>, AppError> {
            Ok(vec![0x89, b'P', b'N', b'G'])
        }

        fn latex_to_pdf(&self, _src: &LatexSource, _opts: &ExportOptions) -> Result<Vec<u8>, AppError> {
            Ok(b"%PDF-1.4\n%%EOF\n".to_vec())
        }

        fn svg_to_png(&self, svg: &str, scale: f32) -> Result<Vec<u8>, AppError> {
            let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
            bytes.extend_from_slice(format!("scale={scale:.2}:").as_bytes());
            bytes.extend_from_slice(svg.as_bytes());
            Ok(bytes)
        }

        fn normalize_vni_latex(&self, raw_latex: &str) -> String {
            raw_latex.replace("Toaùn", "Toán")
        }
    }

    struct FakePreview;
    impl PreviewRendererPort for FakePreview {
        fn render_preview(&self, src: &LatexSource) -> Result<RenderedPreview, AppError> {
            Ok(RenderedPreview {
                unicode_math: src.as_str().to_string(),
                mathml: format!("<math>{}</math>", src.as_str()),
                omath_fragment: format!("<m:oMath>{}</m:oMath>", src.as_str()),
                elapsed_micros: 120,
                ast: None,
            })
        }
    }

    struct FakeOfficeBridge {
        context: OfficeContext,
        inserted: Mutex<Vec<(OfficeTarget, InsertMode, String)>>,
        inserted_graphics: Mutex<Vec<(OfficeTarget, GraphicPayload)>>,
    }

    impl FakeOfficeBridge {
        fn running(font_size_pt: f64) -> Self {
            Self {
                context: OfficeContext {
                    running: true,
                    font_size_pt,
                    selection_has_omath: false,
                },
                inserted: Mutex::new(Vec::new()),
                inserted_graphics: Mutex::new(Vec::new()),
            }
        }
    }

    impl OfficeBridgePort for FakeOfficeBridge {
        fn get_context(&self, _target: OfficeTarget) -> Result<OfficeContext, AppError> {
            Ok(self.context)
        }

        fn insert_omml(
            &self,
            target: OfficeTarget,
            payload: &OmmlPayload,
            mode: InsertMode,
        ) -> Result<u64, AppError> {
            let Ok(mut guard) = self.inserted.lock() else {
                return Err(AppError::OfficeComError("lock poisoned".into()));
            };
            guard.push((target, mode, payload.word_open_xml.clone()));
            Ok(18)
        }

        fn insert_graphic(
            &self,
            target: OfficeTarget,
            graphic: &GraphicPayload,
        ) -> Result<(), AppError> {
            let Ok(mut guard) = self.inserted_graphics.lock() else {
                return Err(AppError::OfficeComError("lock poisoned".into()));
            };
            guard.push((target, graphic.clone()));
            Ok(())
        }
    }

    #[derive(Default)]
    struct InMemoryHistory(Mutex<Vec<HistoryEntry>>);
    impl HistoryRepositoryPort for InMemoryHistory {
        fn record(&self, entry: &HistoryEntry) -> Result<(), AppError> {
            let Ok(mut guard) = self.0.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            guard.push(entry.clone());
            Ok(())
        }

        fn list_recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError> {
            let Ok(guard) = self.0.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            Ok(guard.iter().rev().take(limit).cloned().collect())
        }
    }

    #[derive(Default)]
    struct InMemorySnippets {
        snippets: Mutex<Vec<Snippet>>,
        prefs: Mutex<AppPreferences>,
    }
    impl SnippetRepositoryPort for InMemorySnippets {
        fn list_all(&self) -> Result<Vec<Snippet>, AppError> {
            let Ok(guard) = self.snippets.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            Ok(guard.clone())
        }

        fn save(&self, snippet: &Snippet) -> Result<(), AppError> {
            let Ok(mut guard) = self.snippets.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            guard.retain(|existing| existing.id != snippet.id);
            guard.push(snippet.clone());
            Ok(())
        }

        fn delete(&self, id: &str) -> Result<(), AppError> {
            let Ok(mut guard) = self.snippets.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            guard.retain(|s| s.id != id);
            Ok(())
        }

        fn load_preferences(&self) -> Result<AppPreferences, AppError> {
            let Ok(guard) = self.prefs.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            Ok(guard.clone())
        }

        fn save_preferences(&self, prefs: &AppPreferences) -> Result<(), AppError> {
            let Ok(mut guard) = self.prefs.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            *guard = prefs.clone();
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeClipboard(Mutex<Option<String>>);
    impl ClipboardPort for FakeClipboard {
        fn copy_text(&self, text: &str) -> Result<(), AppError> {
            let Ok(mut guard) = self.0.lock() else {
                return Err(AppError::ClipboardError("lock".into()));
            };
            *guard = Some(text.to_string());
            Ok(())
        }
    }

    fn make_services(bridge: Arc<FakeOfficeBridge>) -> (AppServices, Arc<FakeClipboard>) {
        let clip = Arc::new(FakeClipboard::default());
        let services = AppServices::new(
            Arc::new(FakeOmmlCodec),
            Arc::new(FakePreview),
            bridge,
            Arc::new(InMemoryHistory::default()),
            Arc::new(InMemorySnippets::default()),
            clip.clone(),
        );
        (services, clip)
    }

    #[test]
    fn inserts_into_word_using_cursor_font_size_and_records_history() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(14.5));
        let (services, _) = make_services(bridge.clone());

        let outcome =
            services.insert_into_office("\\frac{a}{b}", OfficeTarget::Word, InsertMode::Display)?;
        assert!((outcome.font_size_pt - 14.5).abs() < f64::EPSILON);

        let history = services.list_recent_history(10)?;
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].latex, "\\frac{a}{b}");

        let Ok(inserted) = bridge.inserted.lock() else {
            return Err(AppError::OfficeComError("lock".into()));
        };
        assert_eq!(inserted.len(), 1);
        assert!(inserted[0].2.contains("m:oMathPara"));
        assert!(inserted[0].2.contains("14.5"));
        Ok(())
    }

    #[test]
    fn returns_office_not_running_when_word_closed() {
        let bridge = Arc::new(FakeOfficeBridge {
            context: OfficeContext::default(),
            inserted: Mutex::new(Vec::new()),
            inserted_graphics: Mutex::new(Vec::new()),
        });
        let (services, _) = make_services(bridge);

        let result = services.insert_into_office("x^2", OfficeTarget::Word, InsertMode::Inline);
        assert_eq!(result, Err(AppError::OfficeNotRunning));
    }

    #[test]
    fn copies_omml_to_clipboard() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, clip) = make_services(bridge);

        let copied = services.copy_to_clipboard("x^2", CopyFormat::Omml, InsertMode::Inline)?;
        assert!(copied.contains("<m:oMath"));
        let Ok(guard) = clip.0.lock() else {
            return Err(AppError::ClipboardError("lock".into()));
        };
        assert_eq!(guard.as_deref(), Some(copied.as_str()));
        Ok(())
    }

    #[test]
    fn checks_office_status_and_sanitizes_invalid_font_size() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge {
            context: OfficeContext {
                running: true,
                font_size_pt: 0.0,
                selection_has_omath: true,
            },
            inserted: Mutex::new(Vec::new()),
            inserted_graphics: Mutex::new(Vec::new()),
        });
        let (services, _) = make_services(bridge);

        let status = services.check_office_status(OfficeTarget::PowerPoint)?;
        assert!(status.running);
        assert!(status.selection_has_omath);
        assert!((status.font_size_pt - 12.0).abs() < f64::EPSILON);
        Ok(())
    }

    #[test]
    fn searches_history_case_insensitively_with_limit() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(13.0));
        let (services, _) = make_services(bridge);

        services.insert_into_office("\\frac{1}{2}", OfficeTarget::Word, InsertMode::Inline)?;
        services.insert_into_office("\\int_0^1 x\\,dx", OfficeTarget::Word, InsertMode::Display)?;
        services.insert_into_office("\\frac{a+b}{c}", OfficeTarget::Word, InsertMode::Inline)?;

        let fracs = services.search_history("FRAC", 10)?;
        assert_eq!(fracs.len(), 2);
        assert_eq!(fracs[0].latex, "\\frac{a+b}{c}");
        assert_eq!(fracs[1].latex, "\\frac{1}{2}");

        let limited = services.search_history("frac", 1)?;
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].latex, "\\frac{a+b}{c}");

        let empty_query = services.search_history("   ", 2)?;
        assert_eq!(empty_query.len(), 2);

        let zero_limit = services.search_history("frac", 0)?;
        assert_eq!(zero_limit, Vec::new());
        Ok(())
    }

    #[test]
    fn exports_and_imports_snippets_json_with_validation() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, _) = make_services(bridge.clone());

        let saved = services.save_snippet("Hàm mũ", "e^{i\\pi} + 1 = 0")?;
        let json = services.export_snippets_json()?;
        assert!(json.contains("Hàm mũ"));

        // Import into a fresh service instance.
        let (other_services, _) = make_services(bridge);
        let imported_count = other_services.import_snippets_json(&json)?;
        assert_eq!(imported_count, 1);

        let imported = other_services.list_snippets()?;
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].id, saved.id);
        assert_eq!(imported[0].latex, "e^{i\\pi} + 1 = 0");

        // Deleting removes it cleanly.
        other_services.delete_snippet(&saved.id)?;
        assert_eq!(other_services.list_snippets()?, Vec::new());

        // Invalid LaTeX in JSON fails atomically without saving any earlier item.
        let bad_payload = r#"[
            {"id": "ok_1", "title": "Hợp lệ", "latex": "x^2", "shortcut": null},
            {"id": "bad_2", "title": "Trống", "latex": "   \r\n  ", "shortcut": null}
        ]"#;
        let err = other_services.import_snippets_json(bad_payload);
        assert_eq!(err, Err(AppError::Domain(DomainError::EmptyEquation)));
        assert_eq!(other_services.list_snippets()?, Vec::new());

        // Malformed JSON returns StorageError.
        let parse_err = other_services.import_snippets_json("{not valid json");
        assert!(matches!(parse_err, Err(AppError::StorageError(_))));
        Ok(())
    }

    #[test]
    fn seeds_starter_snippets_only_when_empty() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, _) = make_services(bridge);

        let seeded = services.seed_starter_snippets_if_empty()?;
        assert!((4..=6).contains(&seeded));
        let list = services.list_snippets()?;
        assert_eq!(list.len(), seeded);
        for item in &list {
            assert!(LatexSource::parse(&item.latex).is_ok());
        }

        // Calling a second time does not duplicate or overwrite existing snippets.
        let second = services.seed_starter_snippets_if_empty()?;
        assert_eq!(second, 0);
        assert_eq!(services.list_snippets()?.len(), seeded);
        Ok(())
    }

    #[test]
    fn copies_svg_imports_omml_and_normalizes_vni() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, clip) = make_services(bridge);

        let svg = services.copy_to_clipboard("x^2", CopyFormat::Svg, InsertMode::Inline)?;
        assert!(svg.starts_with("<svg>"));
        let Ok(guard) = clip.0.lock() else {
            return Err(AppError::ClipboardError("lock".into()));
        };
        assert_eq!(guard.as_deref(), Some(svg.as_str()));

        let imported = services.import_omml_or_mathml("<m:oMath>a + b</m:oMath>")?;
        assert_eq!(imported, "a + b");

        assert_eq!(services.normalize_vni("\\text{Toaùn}"), "\\text{Toán}");
        Ok(())
    }

    #[test]
    fn loads_and_saves_app_preferences() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, _) = make_services(bridge);

        assert_eq!(services.load_preferences()?, AppPreferences::default());

        let updated = AppPreferences {
            locale: "en".to_string(),
            theme_mode: "dark".to_string(),
            math_font: openmath_domain::MathFontChoice::CambriaMath,
            editor_align: "center".to_string(),
            editor_valign: "middle".to_string(),
            show_eq_number: false,
            vertical_rail_visible: false,
            office_target: OfficeTarget::PowerPoint,
        };
        services.save_preferences(&updated)?;
        assert_eq!(services.load_preferences()?, updated);
        Ok(())
    }

    #[test]
    fn exports_pdf_latex_mathml_and_omml_files() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, _) = make_services(bridge);
        let dir = std::env::temp_dir().join(format!(
            "openmath_export_test_{}_{}",
            std::process::id(),
            unix_timestamp_secs()
        ));
        fs::create_dir_all(&dir)
            .map_err(|e| AppError::StorageError(format!("create_dir_all failed: {e}")))?;

        let pdf_path = dir.join("eq.pdf");
        let tex_path = dir.join("eq.tex");
        let mml_path = dir.join("eq.mml");
        let xml_path = dir.join("eq.xml");

        let pdf_bytes =
            services.export_pdf_to_file("\\frac{a}{b}", &pdf_path, &ExportOptions::default())?;
        assert!(pdf_bytes > 0);
        let pdf_content = fs::read(&pdf_path)
            .map_err(|e| AppError::StorageError(format!("read pdf failed: {e}")))?;
        assert!(pdf_content.starts_with(b"%PDF-1.4"));

        let tex_bytes = services.export_latex_to_file("\\frac{a}{b}", &tex_path)?;
        assert!(tex_bytes > 0);
        let tex_content = fs::read_to_string(&tex_path)
            .map_err(|e| AppError::StorageError(format!("read tex failed: {e}")))?;
        assert_eq!(
            tex_content,
            "% Generated by OpenMathWord\n\\[\n\\frac{a}{b}\n\\]\n"
        );

        let mml_bytes = services.export_mathml_to_file("\\frac{a}{b}", &mml_path)?;
        assert!(mml_bytes > 0);
        let mml_content = fs::read_to_string(&mml_path)
            .map_err(|e| AppError::StorageError(format!("read mml failed: {e}")))?;
        assert!(mml_content.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
        assert!(mml_content.contains("<math>\\frac{a}{b}</math>"));

        let xml_bytes = services.export_omml_to_file("\\frac{a}{b}", &xml_path)?;
        assert!(xml_bytes > 0);
        let xml_content = fs::read_to_string(&xml_path)
            .map_err(|e| AppError::StorageError(format!("read xml failed: {e}")))?;
        assert!(xml_content.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
        assert!(xml_content.contains("<m:oMathPara"));

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn rasterizes_svg_and_inserts_graphic_into_office() -> Result<(), AppError> {
        let bridge = Arc::new(FakeOfficeBridge::running(12.0));
        let (services, _) = make_services(bridge.clone());

        let png = services.svg_to_png("<svg/>", 3.125)?;
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        // Pre-rasterized payload goes straight to OfficeBridgePort::insert_graphic.
        let direct = GraphicPayload {
            png_bytes: png.clone(),
            svg: "<svg/>".to_string(),
            width_pt: 240.0,
            height_pt: 160.0,
            alt_text: "y = x^2".to_string(),
        };
        services.insert_graphic_into_office(OfficeTarget::Word, &direct)?;

        // Empty png_bytes triggers automatic 300-DPI SVG rasterization before insert.
        let from_svg = GraphicPayload {
            png_bytes: Vec::new(),
            svg: "<svg id=\"vt\"/>".to_string(),
            width_pt: 320.0,
            height_pt: 120.0,
            alt_text: "Bảng biến thiên".to_string(),
        };
        services.insert_graphic_into_office(OfficeTarget::PowerPoint, &from_svg)?;

        let Ok(guard) = bridge.inserted_graphics.lock() else {
            return Err(AppError::OfficeComError("lock".into()));
        };
        assert_eq!(guard.len(), 2);
        assert_eq!(guard[0].0, OfficeTarget::Word);
        assert_eq!(guard[0].1.png_bytes, png);
        assert_eq!(guard[1].0, OfficeTarget::PowerPoint);
        assert!(guard[1].1.png_bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(
            String::from_utf8_lossy(&guard[1].1.png_bytes).contains("scale=3.12:<svg id=\"vt\"/>")
        );

        // Blank SVG / empty payload fails cleanly.
        assert!(matches!(
            services.svg_to_png("   ", 2.0),
            Err(AppError::ConversionFailed(_))
        ));
        assert!(matches!(
            services.insert_graphic_into_office(OfficeTarget::Word, &GraphicPayload::default()),
            Err(AppError::ConversionFailed(_))
        ));
        Ok(())
    }

    #[test]
    fn insert_graphic_returns_office_not_running_when_closed() {
        let bridge = Arc::new(FakeOfficeBridge {
            context: OfficeContext::default(),
            inserted: Mutex::new(Vec::new()),
            inserted_graphics: Mutex::new(Vec::new()),
        });
        let (services, _) = make_services(bridge);
        let graphic = GraphicPayload {
            png_bytes: vec![0x89, b'P', b'N', b'G'],
            svg: String::new(),
            width_pt: 100.0,
            height_pt: 80.0,
            alt_text: String::new(),
        };
        assert_eq!(
            services.insert_graphic_into_office(OfficeTarget::Word, &graphic),
            Err(AppError::OfficeNotRunning)
        );
    }
}
