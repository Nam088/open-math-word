use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use openmath_domain::{
    CopyFormat, HistoryEntry, InsertMode, LatexSource, OfficeTarget, RenderedPreview, Snippet,
};

use crate::{
    AppError, ClipboardPort, HistoryRepositoryPort, OfficeBridgePort, OmmlCodecPort,
    PreviewRendererPort, SnippetRepositoryPort,
};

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
}

impl AppServices {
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
        }
    }

    /// Validates raw LaTeX text and renders a live preview without touching Microsoft Office.
    pub fn build_live_preview(&self, raw_latex: &str) -> Result<RenderedPreview, AppError> {
        let src = LatexSource::parse(raw_latex)?;
        self.preview_renderer.render_preview(&src)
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
        let payload = self.omml_codec.latex_to_omml(&src, mode, font_size_pt)?;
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
                    .latex_to_omml(&src, mode, 12.0)?
                    .omath_fragment
            }
        };
        self.clipboard.copy_text(&text)?;
        Ok(text)
    }

    pub fn list_recent_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError> {
        self.history_repo.list_recent(limit)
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
        let snippet = Snippet {
            id: format!("snip_{}", unix_timestamp_secs()),
            title: final_title.to_string(),
            latex: src.as_str().to_string(),
            shortcut: None,
        };
        self.snippet_repo.save(&snippet)?;
        Ok(snippet)
    }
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

    use openmath_domain::{OfficeContext, OmmlPayload};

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
    }

    struct FakePreview;
    impl PreviewRendererPort for FakePreview {
        fn render_preview(&self, src: &LatexSource) -> Result<RenderedPreview, AppError> {
            Ok(RenderedPreview {
                unicode_math: src.as_str().to_string(),
                mathml: format!("<math>{}</math>", src.as_str()),
                omath_fragment: format!("<m:oMath>{}</m:oMath>", src.as_str()),
                elapsed_micros: 120,
            })
        }
    }

    struct FakeOfficeBridge {
        context: OfficeContext,
        inserted: Mutex<Vec<(OfficeTarget, InsertMode, String)>>,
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
    struct InMemorySnippets(Mutex<Vec<Snippet>>);
    impl SnippetRepositoryPort for InMemorySnippets {
        fn list_all(&self) -> Result<Vec<Snippet>, AppError> {
            let Ok(guard) = self.0.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            Ok(guard.clone())
        }

        fn save(&self, snippet: &Snippet) -> Result<(), AppError> {
            let Ok(mut guard) = self.0.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            guard.push(snippet.clone());
            Ok(())
        }

        fn delete(&self, id: &str) -> Result<(), AppError> {
            let Ok(mut guard) = self.0.lock() else {
                return Err(AppError::StorageError("lock".into()));
            };
            guard.retain(|s| s.id != id);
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
}
