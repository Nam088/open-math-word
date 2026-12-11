use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

#[cfg(target_os = "macos")]
use std::process::{Child, Command, Stdio};
#[cfg(target_os = "macos")]
use std::sync::{Mutex, OnceLock};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, AppContext as _, ClipboardItem, Context, ElementId, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div, px,
    relative, rgba, transparent_black,
};
use openmath_adapter_omml::docx_converter::{
    ConvertedItemStatus, DocxConvertOptions, LegacyEquationKind, convert_docx, scan_docx,
};

use crate::design::{Design, MATH_FONT, MONO_FONT};
use crate::i18n::{Messages, fmt, tr};
use crate::palette_view::ensure_preset_preview_cache;
use crate::text_util::truncate_chars;
use crate::workspace_view::{EquationWorkspace, StatusLevel};

const PLAYBACK_SPEEDS: [(&str, f32); 4] = [
    ("0,75×", 0.75),
    ("1,0×", 1.0),
    ("1,25×", 1.25),
    ("1,5×", 1.5),
];

static SPEECH_GENERATION: AtomicU64 = AtomicU64::new(0);

#[cfg(target_os = "macos")]
static MACOS_SPEECH_CHILD: OnceLock<Mutex<Option<Child>>> = OnceLock::new();

#[cfg(target_os = "macos")]
fn macos_speech_slot() -> &'static Mutex<Option<Child>> {
    MACOS_SPEECH_CHILD.get_or_init(|| Mutex::new(None))
}

fn stop_system_speech() {
    #[cfg(target_os = "macos")]
    {
        if let Ok(mut guard) = macos_speech_slot().lock()
            && let Some(mut child) = guard.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn start_system_speech(text: &str, speed: f32) {
    #[cfg(target_os = "macos")]
    {
        stop_system_speech();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let rate_wpm = (175.0 * speed).clamp(110.0, 300.0) as u32;
        if let Ok(child) = Command::new("/usr/bin/say")
            .arg("-r")
            .arg(rate_wpm.to_string())
            .arg(trimmed)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            && let Ok(mut guard) = macos_speech_slot().lock()
        {
            *guard = Some(child);
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (text, speed);
    }
}

/// Active view inside the right-hand Task Pane (Library or Tool panes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum RightPaneMode {
    #[default]
    Snippets,
    History,
    Convert,
    Numbers,
    A11y,
}

impl RightPaneMode {
    pub(crate) const fn is_tool_pane(self) -> bool {
        matches!(self, Self::Convert | Self::Numbers | Self::A11y)
    }

    pub(crate) fn title(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Snippets => m.snippets.tab_templates.as_str(),
            Self::History => m.snippets.tab_history.as_str(),
            Self::Convert => m.tools.convert_title.as_str(),
            Self::Numbers => m.tools.numbers_title.as_str(),
            Self::A11y => m.tools.a11y_title.as_str(),
        }
    }
}

/// Per-item conversion outcome in the Batch Convert pane.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum BatchItemStatus {
    Converted {
        latex: String,
    },
    NeedsReview {
        reason: String,
    },
    #[default]
    Pending,
}

/// Single legacy equation conversion row in Batch Convert.
#[derive(Debug, Clone)]
pub(crate) struct BatchConvertItem {
    pub(crate) index: usize,
    pub(crate) location_hint: String,
    pub(crate) kind: LegacyEquationKind,
    pub(crate) status: BatchItemStatus,
}

impl BatchConvertItem {
    fn kind_label<'a>(&self, m: &'a Messages) -> &'a str {
        match self.kind {
            LegacyEquationKind::MathType => m.tools.convert_kind_mathtype.as_str(),
            LegacyEquationKind::Equation3 => m.tools.convert_kind_eq3.as_str(),
            LegacyEquationKind::FormulaImage => m.tools.convert_kind_image.as_str(),
            LegacyEquationKind::DollarLatex => m.tools.convert_kind_latex.as_str(),
        }
    }

    fn format_location(&self, m: &'static Messages) -> String {
        let kind = self.kind_label(m);
        if self.location_hint.trim().is_empty() {
            format!("#{} ({kind})", self.index + 1)
        } else {
            format!("{} ({kind})", self.location_hint)
        }
    }
}

/// Execution state for Batch Convert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BatchConvertRunStatus {
    #[default]
    Idle,
    Scanning,
    Converting,
    Done,
    Empty,
}

/// Shared state for the Batch Convert right pane.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct BatchConvertState {
    pub(crate) source_path: Option<PathBuf>,
    pub(crate) output_path: Option<PathBuf>,
    pub(crate) document_name: String,
    pub(crate) mathtype_count: usize,
    pub(crate) equation3_count: usize,
    pub(crate) image_count: usize,
    pub(crate) dollar_latex_count: usize,
    pub(crate) omml_count: usize,
    pub(crate) converted_count: usize,
    pub(crate) review_count: usize,
    pub(crate) vni_to_unicode: bool,
    pub(crate) keep_originals: bool,
    pub(crate) convert_dollar_latex: bool,
    pub(crate) reverse_omml_to_latex: bool,
    pub(crate) run_status: BatchConvertRunStatus,
    pub(crate) error_message: Option<String>,
    pub(crate) items: Vec<BatchConvertItem>,
}

impl BatchConvertState {
    pub(crate) const fn total_count(&self) -> usize {
        self.mathtype_count
            + self.equation3_count
            + self.image_count
            + self.dollar_latex_count
            + self.omml_count
    }

    pub(crate) const fn eligible_count(&self) -> usize {
        self.mathtype_count
            + self.equation3_count
            + self.image_count
            + if self.convert_dollar_latex {
                self.dollar_latex_count
            } else {
                0
            }
            + if self.reverse_omml_to_latex {
                self.omml_count
            } else {
                0
            }
    }

    pub(crate) fn can_convert(&self) -> bool {
        !self.is_busy() && self.eligible_count() > 0
    }

    const fn has_forward_items(&self) -> bool {
        self.mathtype_count > 0
            || self.equation3_count > 0
            || (self.convert_dollar_latex && self.dollar_latex_count > 0)
    }

    fn is_empty_state(&self) -> bool {
        self.total_count() == 0 || self.run_status == BatchConvertRunStatus::Empty
    }

    fn is_complete(&self) -> bool {
        self.run_status == BatchConvertRunStatus::Done
    }

    fn is_busy(&self) -> bool {
        matches!(
            self.run_status,
            BatchConvertRunStatus::Scanning | BatchConvertRunStatus::Converting
        )
    }
}

impl Default for BatchConvertState {
    fn default() -> Self {
        Self {
            source_path: None,
            output_path: None,
            document_name: String::new(),
            mathtype_count: 0,
            equation3_count: 0,
            image_count: 0,
            dollar_latex_count: 0,
            omml_count: 0,
            converted_count: 0,
            review_count: 0,
            vni_to_unicode: true,
            keep_originals: false,
            convert_dollar_latex: true,
            reverse_omml_to_latex: false,
            run_status: BatchConvertRunStatus::Idle,
            error_message: None,
            items: Vec::new(),
        }
    }
}

pub(crate) fn output_docx_path_for(input: &Path, reverse_omml_to_latex: bool) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("converted");
    let suffix = if reverse_omml_to_latex {
        "latex"
    } else {
        "omml"
    };
    let file_name = format!("{stem}_{suffix}.docx");
    match input.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(file_name),
        _ => PathBuf::from(file_name),
    }
}

#[cfg(test)]
pub(crate) fn output_docx_path(input: &Path) -> PathBuf {
    output_docx_path_for(input, false)
}

fn is_docx_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
}

impl EquationWorkspace {
    pub(crate) fn pick_batch_docx(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.batch_convert_state.is_busy() {
            return;
        }
        let prompt = tr(cx).tools.convert_picker_prompt.as_str();
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = cx.update_window(window_handle, |_, window, cx| {
                let _ = this.update(cx, |view, cx| {
                    let display_path = path.display().to_string();
                    view.batch_path_input.update(cx, |input, cx| {
                        input.set_value(display_path, window, cx);
                    });
                    view.scan_batch_docx_path(path, cx);
                });
            });
        })
        .detach();
    }

    pub(crate) fn scan_batch_docx_from_input(&mut self, cx: &mut Context<Self>) {
        let raw = self.batch_path_input.read(cx).value().trim().to_owned();
        if raw.is_empty() {
            let msg = tr(cx).tools.convert_empty_no_file_title.clone();
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        }
        self.scan_batch_docx_path(PathBuf::from(raw), cx);
    }

    pub(crate) fn scan_batch_docx_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.batch_convert_state.is_busy() {
            return;
        }
        let m = tr(cx);
        if !is_docx_path(&path) {
            let msg = m.tools.convert_err_invalid_ext.clone();
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        }
        if !path.is_file() {
            let path_str = path.display().to_string();
            let msg = fmt(&m.tools.convert_err_not_found_fmt, &[("path", &path_str)]);
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        }

        self.batch_convert_state.source_path = Some(path.clone());
        self.batch_convert_state.output_path = None;
        self.batch_convert_state.document_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        self.batch_convert_state.error_message = None;
        self.batch_convert_state.run_status = BatchConvertRunStatus::Scanning;
        self.set_status(StatusLevel::Busy, m.tools.convert_scanning.as_str(), cx);

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { scan_docx(&path) })
                .await;

            let _ = this.update(cx, |view, cx| {
                let m = tr(cx);
                match outcome {
                    Ok(report) => {
                        view.batch_convert_state.source_path = Some(report.source_path.clone());
                        view.batch_convert_state.output_path = None;
                        view.batch_convert_state.document_name = report
                            .source_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or_default()
                            .to_owned();
                        view.batch_convert_state.mathtype_count = report.mathtype_count;
                        view.batch_convert_state.equation3_count = report.equation3_count;
                        view.batch_convert_state.image_count = report.image_count;
                        view.batch_convert_state.dollar_latex_count = report.dollar_latex_count;
                        view.batch_convert_state.omml_count = report.omml_count;
                        view.batch_convert_state.converted_count = 0;
                        view.batch_convert_state.review_count = 0;
                        view.batch_convert_state.error_message = None;
                        view.batch_convert_state.items = report
                            .items
                            .into_iter()
                            .map(|item| BatchConvertItem {
                                index: item.index,
                                location_hint: item.location_hint,
                                kind: item.kind,
                                status: BatchItemStatus::Pending,
                            })
                            .collect();
                        let total = view.batch_convert_state.total_count();
                        view.batch_convert_state.run_status = if total == 0 {
                            BatchConvertRunStatus::Empty
                        } else {
                            BatchConvertRunStatus::Idle
                        };
                        if total == 0 {
                            view.set_status(
                                StatusLevel::Ready,
                                m.tools.convert_status_rescan_empty.as_str(),
                                cx,
                            );
                        } else {
                            let total_str = total.to_string();
                            view.set_status(
                                StatusLevel::Ready,
                                fmt(
                                    &m.tools.convert_status_rescan_found_fmt,
                                    &[("total", &total_str)],
                                ),
                                cx,
                            );
                        }
                    }
                    Err(err) => {
                        view.batch_convert_state.run_status = BatchConvertRunStatus::Idle;
                        view.batch_convert_state.error_message = Some(err.clone());
                        view.set_status(StatusLevel::Error, err, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn run_batch_convert_docx(&mut self, cx: &mut Context<Self>) {
        if self.batch_convert_state.is_busy() {
            return;
        }
        let m = tr(cx);
        let candidate = self.batch_convert_state.source_path.clone().or_else(|| {
            let raw = self.batch_path_input.read(cx).value().trim().to_owned();
            (!raw.is_empty()).then(|| PathBuf::from(raw))
        });
        let Some(input_path) = candidate else {
            let msg = m.tools.convert_empty_no_file_title.clone();
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        };
        if !is_docx_path(&input_path) {
            let msg = m.tools.convert_err_invalid_ext.clone();
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        }
        if !input_path.is_file() {
            let path_str = input_path.display().to_string();
            let msg = fmt(&m.tools.convert_err_not_found_fmt, &[("path", &path_str)]);
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        }

        if self.batch_convert_state.source_path.as_ref() == Some(&input_path)
            && !self.batch_convert_state.can_convert()
        {
            let msg = m.tools.convert_err_nothing_eligible.clone();
            self.batch_convert_state.error_message = Some(msg.clone());
            self.set_status(StatusLevel::Error, msg, cx);
            return;
        }

        let out_path =
            output_docx_path_for(&input_path, self.batch_convert_state.reverse_omml_to_latex);
        let options = DocxConvertOptions {
            convert_vni: self.batch_convert_state.vni_to_unicode,
            keep_originals: self.batch_convert_state.keep_originals,
            convert_dollar_latex: self.batch_convert_state.convert_dollar_latex,
            reverse_omml_to_latex: self.batch_convert_state.reverse_omml_to_latex,
        };
        let busy_msg =
            if options.reverse_omml_to_latex && !self.batch_convert_state.has_forward_items() {
                m.tools.convert_converting_latex.as_str()
            } else {
                m.tools.convert_converting.as_str()
            };

        self.batch_convert_state.error_message = None;
        self.batch_convert_state.run_status = BatchConvertRunStatus::Converting;
        self.set_status(StatusLevel::Busy, busy_msg, cx);

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { convert_docx(&input_path, &out_path, &options) })
                .await;

            let _ = this.update(cx, |view, cx| {
                let m = tr(cx);
                match outcome {
                    Ok(report) => {
                        view.batch_convert_state.source_path = Some(report.source_path.clone());
                        view.batch_convert_state.output_path = Some(report.output_path.clone());
                        view.batch_convert_state.converted_count = report.converted_count;
                        view.batch_convert_state.review_count = report.review_count;
                        view.batch_convert_state.error_message = None;
                        view.batch_convert_state.items = report
                            .results
                            .into_iter()
                            .map(|res| BatchConvertItem {
                                index: res.index,
                                location_hint: res.location_hint,
                                kind: res.kind,
                                status: match res.status {
                                    ConvertedItemStatus::Converted { latex } => {
                                        BatchItemStatus::Converted { latex }
                                    }
                                    ConvertedItemStatus::NeedsReview { reason } => {
                                        BatchItemStatus::NeedsReview { reason }
                                    }
                                },
                            })
                            .collect();
                        view.batch_convert_state.run_status =
                            if view.batch_convert_state.items.is_empty()
                                && view.batch_convert_state.total_count() == 0
                            {
                                BatchConvertRunStatus::Empty
                            } else {
                                BatchConvertRunStatus::Done
                            };
                        let conv_str = report.converted_count.to_string();
                        let rev_str = report.review_count.to_string();
                        view.set_status(
                            StatusLevel::Ready,
                            fmt(
                                &m.tools.convert_summary_fmt,
                                &[("converted", &conv_str), ("review", &rev_str)],
                            ),
                            cx,
                        );
                    }
                    Err(err) => {
                        view.batch_convert_state.run_status = BatchConvertRunStatus::Idle;
                        view.batch_convert_state.error_message = Some(err.clone());
                        view.set_status(StatusLevel::Error, err, cx);
                    }
                }
            });
        })
        .detach();
    }
}

/// Equation numbering format options (Artboard 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum NumberingFormat {
    #[default]
    Paren,
    ChapterParen,
    Bracket,
}

impl NumberingFormat {
    pub(crate) const ALL: [Self; 3] = [Self::Paren, Self::ChapterParen, Self::Bracket];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Paren => "(1)",
            Self::ChapterParen => "(1.1)",
            Self::Bracket => "[1]",
        }
    }

    /// Formats a 1-based equation number according to style and chapter numbering toggle.
    pub(crate) fn format_number(self, index_one_based: usize, by_chapter: bool) -> String {
        self.format_number_in_chapter(1, index_one_based, by_chapter)
    }

    /// Formats a 1-based equation number within a specific chapter.
    pub(crate) fn format_number_in_chapter(
        self,
        chapter: usize,
        index_one_based: usize,
        by_chapter: bool,
    ) -> String {
        let n = index_one_based.max(1);
        let ch = chapter.max(1);
        match self {
            Self::Paren => {
                if by_chapter {
                    format!("({ch}.{n})")
                } else {
                    format!("({n})")
                }
            }
            Self::ChapterParen => format!("({ch}.{n})"),
            Self::Bracket => {
                if by_chapter {
                    format!("[{ch}.{n}]")
                } else {
                    format!("[{n}]")
                }
            }
        }
    }
}

/// Document equation entry shown in Numbering & Cross-References (Artboard 27).
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct DocumentEquationEntry {
    pub(crate) number: String,
    pub(crate) preview: String,
    pub(crate) latex: String,
    pub(crate) page: Option<usize>,
}

impl DocumentEquationEntry {
    fn format_location(&self, m: &'static Messages) -> String {
        match self.page {
            None => m.tools.numbers_status_editing.clone(),
            Some(page) => fmt(&m.tools.numbers_page_fmt, &[("page", &page.to_string())]),
        }
    }
}

/// Shared state for Numbering & Cross-References right pane (Artboard 27).
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct NumberingState {
    pub(crate) format: NumberingFormat,
    pub(crate) by_chapter: bool,
    pub(crate) align_right: bool,
    pub(crate) auto_update: bool,
    pub(crate) selected_idx: usize,
    pub(crate) selected_ref_idx: usize,
    pub(crate) focus_cross_ref: bool,
    pub(crate) equations: Vec<DocumentEquationEntry>,
}

impl Default for NumberingState {
    fn default() -> Self {
        Self {
            format: NumberingFormat::Paren,
            by_chapter: false,
            align_right: true,
            auto_update: true,
            selected_idx: 0,
            selected_ref_idx: 1,
            focus_cross_ref: false,
            equations: vec![
                DocumentEquationEntry {
                    number: "(1)".to_owned(),
                    preview: "M = ∫ ⋯ dx · [⋯]".to_owned(),
                    latex:
                        r"\mathbf{M} = \int_{0}^{\infty} \frac{\sqrt{x^{2}+\lambda}}{e^{x}+1}\,dx"
                            .to_owned(),
                    page: None,
                },
                DocumentEquationEntry {
                    number: "(2)".to_owned(),
                    preview: "e^{iθ} = cos θ + i sin θ".to_owned(),
                    latex: r"e^{i\theta} = \cos\theta + i\sin\theta".to_owned(),
                    page: Some(2),
                },
                DocumentEquationEntry {
                    number: "(3)".to_owned(),
                    preview: "x = (−b ± √Δ) / 2a".to_owned(),
                    latex: r"x = \frac{-b \pm \sqrt{\Delta}}{2a}".to_owned(),
                    page: Some(3),
                },
                DocumentEquationEntry {
                    number: "(4)".to_owned(),
                    preview: "∇ × E = −∂B / ∂t".to_owned(),
                    latex: r"\nabla \times \mathbf{E} = -\frac{\partial \mathbf{B}}{\partial t}"
                        .to_owned(),
                    page: Some(5),
                },
            ],
        }
    }
}

/// Spoken language for Read Aloud & Alt Text (Artboard 28).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum A11yLanguage {
    #[default]
    Vietnamese,
    English,
}

impl A11yLanguage {
    pub(crate) const ALL: [Self; 2] = [Self::Vietnamese, Self::English];

    pub(crate) fn label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Vietnamese => m.tools.a11y_lang_vi.as_str(),
            Self::English => m.tools.a11y_lang_en.as_str(),
        }
    }
}

/// Shared state for Read Aloud & Alt Text right pane (Artboard 28).
#[derive(Debug, Clone)]
pub(crate) struct A11yState {
    pub(crate) playing: bool,
    pub(crate) progress: f32,
    pub(crate) speed_idx: usize,
    pub(crate) language: A11yLanguage,
    pub(crate) auto_attach_alt: bool,
    pub(crate) custom_alt_text: Option<String>,
    pub(crate) highlight_word_idx: usize,
}

impl Default for A11yState {
    fn default() -> Self {
        Self {
            playing: false,
            progress: 0.35,
            speed_idx: 1,
            language: A11yLanguage::Vietnamese,
            auto_attach_alt: true,
            custom_alt_text: None,
            highlight_word_idx: 3,
        }
    }
}

/// Renders one of the 3 v2.1 Tool Right Panes (`Convert`, `Numbers`, `A11y`).
pub(crate) fn render_tool_pane(
    workspace: &mut EquationWorkspace,
    _window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    ensure_preset_preview_cache(&workspace.services, cx);
    let design = Design::get(cx);
    let m = tr(cx);
    let mode = workspace.right_pane;
    let title = mode.title(m);

    let body = match mode {
        RightPaneMode::Convert => render_batch_convert_body(workspace, design, cx),
        RightPaneMode::Numbers => render_numbering_body(workspace, design, cx),
        RightPaneMode::A11y => render_a11y_body(workspace, design, cx),
        RightPaneMode::Snippets | RightPaneMode::History => div().into_any_element(),
    };

    design
        .card()
        .size_full()
        .flex()
        .flex_col()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .flex_shrink_0()
                .pl(px(16.0))
                .pr(px(8.0))
                .pt(px(12.0))
                .pb(px(8.0))
                .border_b_1()
                .border_color(design.stroke)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(15.0))
                        .line_height(px(20.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text)
                        .child(title),
                )
                .child(
                    design
                        .icon_button(
                            "close-tool-pane",
                            IconName::X,
                            m.tools.back_to_library.as_str(),
                            32.0,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.a11y_state.playing {
                                this.a11y_state.playing = false;
                                SPEECH_GENERATION.fetch_add(1, Ordering::SeqCst);
                                stop_system_speech();
                            }
                            this.close_tool_pane(cx);
                        })),
                ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .gap(px(12.0))
                .px(px(16.0))
                .py(px(12.0))
                .overflow_y_scrollbar()
                .id(("tool-pane-body", mode as usize))
                .child(body),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// A. Batch Convert Right Pane (Artboard 25 + Artboard 31 State F)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn render_batch_convert_body(
    workspace: &EquationWorkspace,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let state = &workspace.batch_convert_state;
    let has_source = state.source_path.is_some();
    let doc_name = if state.document_name.is_empty() {
        m.tools.convert_no_file.clone()
    } else {
        state.document_name.clone()
    };

    let header_block = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(design.text2)
                .child(m.tools.convert_desc.as_str()),
        )
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap(px(8.0))
                .child(
                    secondary_action_btn(
                        "batch-choose-file",
                        m.tools.convert_btn_choose_file.as_str(),
                        Some(IconName::FileInput),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.pick_batch_docx(window, cx);
                    })),
                )
                .child(
                    subtle_icon_btn(
                        "batch-scan-path",
                        IconName::RefreshCw,
                        m.tools.convert_btn_scan.as_str(),
                        design,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.scan_batch_docx_from_input(cx);
                    })),
                ),
        )
        .child(
            Input::new(&workspace.batch_path_input)
                .aria_label(m.tools.convert_path_aria.as_str())
                .small()
                .w_full()
                .font_family(MONO_FONT),
        )
        .child(
            h_flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .line_height(px(20.0))
                .child(
                    Icon::new(IconName::FileText)
                        .with_size(px(16.0))
                        .text_color(if has_source {
                            design.text2
                        } else {
                            design.text3
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if has_source {
                            design.text
                        } else {
                            design.text3
                        })
                        .child(doc_name),
                ),
        )
        .when_some(state.error_message.clone(), |col, err| {
            col.child(
                div()
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(design.danger_soft)
                    .border_1()
                    .border_color(design.danger_line)
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(design.danger)
                    .child(err),
            )
        });

    if !has_source && state.items.is_empty() && state.total_count() == 0 {
        return v_flex()
            .flex_shrink_0()
            .min_h_full()
            .w_full()
            .min_w_0()
            .gap(px(12.0))
            .child(header_block)
            .child(render_batch_convert_empty_state(false, design, cx))
            .into_any_element();
    }

    let stat_cards = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(8.0))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(px(8.0))
                .child(stat_card(
                    m.tools.convert_stat_mathtype.as_str(),
                    state.mathtype_count,
                    design.text,
                    design,
                ))
                .child(stat_card(
                    m.tools.convert_stat_eq3.as_str(),
                    state.equation3_count,
                    design.text,
                    design,
                ))
                .child(stat_card(
                    m.tools.convert_stat_images.as_str(),
                    state.image_count,
                    if state.image_count > 0 {
                        design.warn
                    } else {
                        design.text
                    },
                    design,
                )),
        )
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(px(8.0))
                .child(stat_card(
                    m.tools.convert_stat_latex.as_str(),
                    state.dollar_latex_count,
                    design.text,
                    design,
                ))
                .child(stat_card(
                    m.tools.convert_stat_omml.as_str(),
                    state.omml_count,
                    design.text,
                    design,
                )),
        );

    if state.is_empty_state() {
        return v_flex()
            .flex_shrink_0()
            .min_h_full()
            .w_full()
            .min_w_0()
            .gap(px(12.0))
            .child(header_block)
            .child(stat_cards)
            .child(render_batch_convert_empty_state(true, design, cx))
            .into_any_element();
    }

    let eligible = state.eligible_count();
    let total = if state.is_complete() {
        (state.converted_count + state.review_count).max(eligible)
    } else {
        eligible
    };
    let done = (state.converted_count + state.review_count).min(total);
    let complete = state.is_complete();
    #[allow(clippy::cast_precision_loss)]
    let progress_ratio = if total == 0 {
        0.0_f32
    } else if complete {
        1.0_f32
    } else {
        (done as f32 / total as f32).clamp(0.0, 1.0)
    };
    let progress_label = match state.run_status {
        BatchConvertRunStatus::Scanning => m.tools.convert_scanning.clone(),
        BatchConvertRunStatus::Converting => {
            if state.reverse_omml_to_latex && !state.has_forward_items() {
                m.tools.convert_converting_latex.clone()
            } else {
                m.tools.convert_converting.clone()
            }
        }
        BatchConvertRunStatus::Done => {
            let conv_str = state.converted_count.to_string();
            let rev_str = state.review_count.to_string();
            fmt(
                &m.tools.convert_summary_fmt,
                &[("converted", &conv_str), ("review", &rev_str)],
            )
        }
        BatchConvertRunStatus::Idle => m.tools.convert_ready.clone(),
        BatchConvertRunStatus::Empty => m.tools.convert_no_items.clone(),
    };

    let checkboxes = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .child(
            fluent_checkbox(
                "batch-opt-dollar-latex",
                m.tools.convert_chk_dollar_latex.as_str(),
                state.convert_dollar_latex,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.batch_convert_state.convert_dollar_latex =
                    !this.batch_convert_state.convert_dollar_latex;
                this.batch_convert_state.error_message = None;
                cx.notify();
            })),
        )
        .child(
            fluent_checkbox(
                "batch-opt-reverse-omml",
                m.tools.convert_chk_reverse_omml.as_str(),
                state.reverse_omml_to_latex,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.batch_convert_state.reverse_omml_to_latex =
                    !this.batch_convert_state.reverse_omml_to_latex;
                this.batch_convert_state.error_message = None;
                cx.notify();
            })),
        )
        .child(
            fluent_checkbox(
                "batch-opt-vni",
                m.tools.convert_chk_vni.as_str(),
                state.vni_to_unicode,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.batch_convert_state.vni_to_unicode = !this.batch_convert_state.vni_to_unicode;
                cx.notify();
            })),
        )
        .child(
            fluent_checkbox(
                "batch-opt-keep-originals",
                m.tools.convert_chk_keep.as_str(),
                state.keep_originals,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.batch_convert_state.keep_originals = !this.batch_convert_state.keep_originals;
                cx.notify();
            })),
        );

    let progress_section = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(8.0))
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(design.text2)
                .child(progress_label)
                .child(
                    div()
                        .font_family(MONO_FONT)
                        .text_color(design.text2)
                        .child(format!("{done} / {total}")),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(design.stroke)
                .overflow_hidden()
                .child(
                    div()
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(if complete {
                            design.success
                        } else {
                            design.accent
                        })
                        .w(relative(progress_ratio)),
                ),
        );

    let items_list = v_flex()
        .id("batch-items-list")
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .children(state.items.iter().enumerate().map(|(idx, item)| {
            let (icon, icon_color, status_text, detail_text, loadable_latex) = match &item.status {
                BatchItemStatus::Converted { latex } => (
                    IconName::CircleCheck,
                    design.success,
                    m.tools.convert_status_done.as_str(),
                    Some(truncate_chars(latex, 44)),
                    Some(latex.clone()),
                ),
                BatchItemStatus::NeedsReview { reason } => (
                    IconName::TriangleAlert,
                    design.warn,
                    m.tools.convert_status_review.as_str(),
                    Some(truncate_chars(reason, 48)),
                    None,
                ),
                BatchItemStatus::Pending => (
                    IconName::Circle,
                    design.text3,
                    m.tools.convert_status_pending.as_str(),
                    None,
                    None,
                ),
            };
            let loc = item.format_location(m);
            let is_converted = loadable_latex.is_some();
            v_flex()
                .id(("batch-item-row", idx))
                .w_full()
                .min_w_0()
                .px(px(8.0))
                .py(px(8.0))
                .gap(px(4.0))
                .rounded(px(6.0))
                .when(is_converted, |row| {
                    row.cursor_pointer().hover(move |s| s.bg(design.hover))
                })
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .gap(px(8.0))
                        .child(Icon::new(icon).with_size(px(16.0)).text_color(icon_color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.0))
                                .line_height(px(20.0))
                                .text_color(design.text)
                                .child(loc),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(12.0))
                                .line_height(px(16.0))
                                .text_color(design.text2)
                                .whitespace_nowrap()
                                .child(status_text),
                        )
                        .when_some(loadable_latex.clone(), |row, latex_to_load| {
                            let tip = m.tools.convert_load_latex_tip.as_str();
                            row.child(
                                div()
                                    .id(("batch-load-eq", idx))
                                    .role(Role::Button)
                                    .aria_label(tip)
                                    .flex_shrink_0()
                                    .h(px(24.0))
                                    .px(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(6.0))
                                    .bg(design.surface)
                                    .border_1()
                                    .border_color(design.stroke2)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(design.text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(design.hover))
                                    .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
                                    .child(m.tools.convert_btn_load_latex.as_str())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.load_latex(&latex_to_load, window, cx);
                                    })),
                            )
                        }),
                )
                .when_some(detail_text, |row, detail| {
                    row.child(
                        div()
                            .pl(px(24.0))
                            .w_full()
                            .min_w_0()
                            .truncate()
                            .font_family(MONO_FONT)
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .text_color(if is_converted {
                                design.text2
                            } else {
                                design.warn
                            })
                            .child(detail),
                    )
                })
                .when_some(loadable_latex, |row, latex_to_load| {
                    row.on_click(cx.listener(move |this, _, window, cx| {
                        this.load_latex(&latex_to_load, window, cx);
                    }))
                })
        }));

    let output_banner = state.output_path.as_ref().map(|out_path| {
        let fallback_name = if state.reverse_omml_to_latex {
            "output_latex.docx"
        } else {
            "output_omml.docx"
        };
        let file_label = out_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(fallback_name)
            .to_owned();
        let open_path = out_path.clone();
        let reveal_path = out_path.clone();
        v_flex()
            .flex_shrink_0()
            .w_full()
            .min_w_0()
            .gap(px(8.0))
            .p(px(12.0))
            .rounded(px(8.0))
            .bg(design.success_soft)
            .border_1()
            .border_color(design.success_line)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        Icon::new(IconName::CircleCheck)
                            .with_size(px(16.0))
                            .text_color(design.success),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design.text)
                            .child(fmt(
                                &m.tools.convert_output_saved_fmt,
                                &[("file", &file_label)],
                            )),
                    ),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(
                        secondary_action_btn(
                            "batch-open-output",
                            m.tools.convert_btn_open_output.as_str(),
                            None,
                            design,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.open_with_system(&open_path);
                        })),
                    )
                    .child(
                        secondary_action_btn(
                            "batch-reveal-output",
                            m.tools.convert_btn_reveal_output.as_str(),
                            None,
                            design,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.reveal_path(&reveal_path);
                        })),
                    ),
            )
    });

    let can_convert = state.can_convert();
    let convert_label = if state.reverse_omml_to_latex && !state.has_forward_items() {
        m.tools.convert_btn_convert_latex.as_str()
    } else {
        m.tools.convert_btn_convert_omml.as_str()
    };
    let action_row = h_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .mt_auto()
        .pt(px(8.0))
        .flex_wrap()
        .child(
            primary_action_btn(
                "batch-convert-omml",
                convert_label,
                Some(IconName::Play),
                design,
            )
            .when(!can_convert, |btn| btn.opacity(0.55))
            .on_click(cx.listener(|this, _, _, cx| {
                this.run_batch_convert_docx(cx);
            })),
        )
        .child(
            subtle_icon_btn(
                "batch-rescan-doc",
                IconName::RefreshCw,
                m.tools.convert_rescan_tip.as_str(),
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.scan_batch_docx_from_input(cx);
            })),
        );

    v_flex()
        .flex_shrink_0()
        .min_h_full()
        .w_full()
        .min_w_0()
        .gap(px(12.0))
        .child(header_block)
        .child(stat_cards)
        .child(checkboxes)
        .child(progress_section)
        .child(items_list)
        .when_some(output_banner, |col, banner| col.child(banner))
        .child(action_row)
        .into_any_element()
}

/// Batch convert empty / no-file state.
fn render_batch_convert_empty_state(
    has_source: bool,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let badge = div()
        .w(px(56.0))
        .h(px(56.0))
        .rounded(px(28.0))
        .bg(design.subtle)
        .when(design.is_hc, |el| el.border_1().border_color(design.stroke))
        .flex()
        .items_center()
        .justify_center()
        .mb(px(8.0))
        .child(
            Icon::new(IconName::FileSearch)
                .with_size(px(24.0))
                .text_color(design.text2),
        );

    let (title, desc) = if has_source {
        (
            m.tools.convert_empty_title.as_str(),
            m.tools.convert_empty_desc.as_str(),
        )
    } else {
        (
            m.tools.convert_empty_no_file_title.as_str(),
            m.tools.convert_empty_no_file_desc.as_str(),
        )
    };

    v_flex()
        .flex_1()
        .min_h(px(200.0))
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .px(px(12.0))
        .child(badge)
        .child(
            div()
                .text_center()
                .text_size(px(14.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design.text)
                .child(title),
        )
        .child(
            div()
                .max_w(px(280.0))
                .text_center()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(design.text2)
                .child(desc),
        )
        .child(
            h_flex()
                .mt(px(8.0))
                .gap(px(8.0))
                .child(
                    secondary_action_btn(
                        "batch-empty-choose-file",
                        m.tools.convert_btn_choose_file.as_str(),
                        Some(IconName::FileInput),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.pick_batch_docx(window, cx);
                    })),
                )
                .when(has_source, |row| {
                    row.child(
                        secondary_action_btn(
                            "batch-rescan-btn",
                            m.tools.convert_btn_rescan.as_str(),
                            Some(IconName::RefreshCw),
                            design,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.scan_batch_docx_from_input(cx);
                        })),
                    )
                }),
        )
        .into_any_element()
}

fn stat_card(
    caption: &'static str,
    count: usize,
    value_color: gpui_kit::Rgba,
    design: Design,
) -> AnyElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .bg(design.subtle)
        .when(design.is_hc, |card| {
            card.border_1().border_color(design.stroke)
        })
        .child(
            div()
                .font_family(MONO_FONT)
                .text_size(px(20.0))
                .line_height(px(24.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(value_color)
                .child(count.to_string()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(design.text2)
                .truncate()
                .child(caption),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// B. Numbering & Cross-References Right Pane (Artboard 27)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn render_numbering_body(
    workspace: &EquationWorkspace,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let state = &workspace.numbering_state;
    let format = state.format;
    let by_chapter = state.by_chapter;
    let current_latex = workspace.current_latex(cx);
    let live_unicode = workspace.preview_unicode.to_string();

    let format_control = h_flex()
        .id("numbering-format-group")
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(design.seg)
        .when(design.is_hc, |track| {
            track.border_1().border_color(design.stroke)
        })
        .role(Role::Group)
        .aria_label(m.tools.numbers_format_label.as_str())
        .children(
            NumberingFormat::ALL
                .into_iter()
                .enumerate()
                .map(|(idx, opt)| {
                    let selected = opt == format;
                    segmented_pill(("num-fmt", idx), opt.label(), selected, 28.0, 13.0, design)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.numbering_state.format = opt;
                            match opt {
                                NumberingFormat::Paren => this.numbering_state.by_chapter = false,
                                NumberingFormat::ChapterParen => {
                                    this.numbering_state.by_chapter = true
                                }
                                NumberingFormat::Bracket => {}
                            }
                            cx.notify();
                        }))
                }),
        );

    let toggles = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .child(
            fluent_toggle_switch(
                "num-toggle-chapter",
                m.tools.numbers_tog_chapter.as_str(),
                state.by_chapter,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.numbering_state.by_chapter = !this.numbering_state.by_chapter;
                if this.numbering_state.by_chapter
                    && this.numbering_state.format == NumberingFormat::Paren
                {
                    this.numbering_state.format = NumberingFormat::ChapterParen;
                } else if !this.numbering_state.by_chapter
                    && this.numbering_state.format == NumberingFormat::ChapterParen
                {
                    this.numbering_state.format = NumberingFormat::Paren;
                }
                cx.notify();
            })),
        )
        .child(
            fluent_toggle_switch(
                "num-toggle-align-right",
                m.tools.numbers_tog_right.as_str(),
                state.align_right,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.numbering_state.align_right = !this.numbering_state.align_right;
                cx.notify();
            })),
        )
        .child(
            fluent_toggle_switch(
                "num-toggle-auto-update",
                m.tools.numbers_tog_auto.as_str(),
                state.auto_update,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.numbering_state.auto_update = !this.numbering_state.auto_update;
                cx.notify();
            })),
        );

    let eq_count = state.equations.len();
    let active_ref_idx = if eq_count == 0 {
        0
    } else {
        state.selected_ref_idx.min(eq_count - 1)
    };
    let active_ref_num = format.format_number(active_ref_idx + 1, by_chapter);

    let live_row0_preview = live_equation_preview(&live_unicode, &current_latex);

    let eq_list = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .children(state.equations.iter().enumerate().map(|(idx, entry)| {
            let selected = idx == state.selected_idx;
            let formatted_num = format.format_number(idx + 1, by_chapter);
            let preview_text = if idx == 0 && !live_row0_preview.is_empty() {
                live_row0_preview.clone()
            } else {
                entry.preview.clone()
            };
            let location = entry.format_location(m);
            let row_bg = if selected && !design.is_hc {
                design.subtle
            } else {
                rgba(0x0000_0000)
            };

            h_flex()
                .id(("doc-eq-row", idx))
                .role(Role::Button)
                .aria_selected(selected)
                .items_center()
                .gap(px(8.0))
                .min_h(px(36.0))
                .px(px(8.0))
                .rounded(px(6.0))
                .bg(row_bg)
                .border_1()
                .border_color(if selected {
                    if design.is_hc {
                        design.accent_line
                    } else {
                        design.stroke2
                    }
                } else {
                    rgba(0x0000_0000)
                })
                .cursor_pointer()
                .hover(move |s| {
                    let next_bg = if selected && !design.is_hc {
                        design.subtle
                    } else if selected {
                        design.surface
                    } else {
                        design.hover
                    };
                    s.bg(next_bg).border_color(if selected {
                        if design.is_hc {
                            design.accent_line
                        } else {
                            design.stroke2
                        }
                    } else if design.is_hc {
                        design.hover_border()
                    } else {
                        rgba(0x0000_0000)
                    })
                })
                .child(
                    div()
                        .min_w(px(36.0))
                        .flex_shrink_0()
                        .font_family(MONO_FONT)
                        .text_size(px(13.0))
                        .when(selected, |el| el.font_weight(FontWeight::MEDIUM))
                        .text_color(if selected {
                            if design.is_hc {
                                design.accent_text
                            } else {
                                design.text
                            }
                        } else {
                            design.text2
                        })
                        .child(formatted_num),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(MATH_FONT)
                        .text_size(px(14.0))
                        .text_color(design.text)
                        .child(preview_text),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .font_family(MONO_FONT)
                        .text_size(px(12.0))
                        .text_color(design.text3)
                        .whitespace_nowrap()
                        .child(location),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.numbering_state.selected_idx = idx;
                    this.numbering_state.selected_ref_idx = idx;
                    cx.notify();
                }))
        }));

    let dropdown_entries: Vec<(usize, String, String)> = state
        .equations
        .iter()
        .enumerate()
        .map(|(idx, entry)| {
            let num = format.format_number(idx + 1, by_chapter);
            (
                idx,
                fmt(&m.tools.numbers_eq_fmt, &[("num", &num)]),
                entry.format_location(m),
            )
        })
        .collect();
    let weak = cx.entity().downgrade();
    let focus_cross_ref = state.focus_cross_ref;

    let ref_trigger_label = fmt(&m.tools.numbers_eq_fmt, &[("num", &active_ref_num)]);
    let ref_trigger = Button::new("cross-ref-target-trigger")
        .custom(
            ButtonCustomVariant::new(cx)
                .color(design.surface.into())
                .foreground(design.text.into())
                .hover(design.hover.into())
                .active(design.subtle.into()),
        )
        .w_full()
        .h(px(32.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(if focus_cross_ref && design.is_hc {
            design.accent_line
        } else {
            design.stroke2
        })
        .accessibility_label(fmt(
            &m.tools.numbers_choose_ref_fmt,
            &[("label", &ref_trigger_label)],
        ))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_left()
                        .text_size(px(13.0))
                        .text_color(design.text)
                        .child(ref_trigger_label),
                )
                .child(
                    Icon::new(IconName::ChevronDown)
                        .with_size(px(16.0))
                        .text_color(design.text2),
                ),
        );

    let ref_selector = Popover::new("cross-ref-target-popover")
        .appearance(false)
        .anchor(Anchor::BottomLeft)
        .offset(px(4.0))
        .trigger_style(StyleRefinement::default().flex_1().min_w_0())
        .trigger(ref_trigger)
        .content(move |_, _, cx| {
            let popover = cx.entity().downgrade();
            let menu_design = Design::get(cx);
            let menu_m = tr(cx);
            v_flex()
                .id("cross-ref-target-menu")
                .w(px(232.0))
                .p(px(4.0))
                .rounded(px(12.0))
                .border_1()
                .border_color(menu_design.stroke)
                .bg(menu_design.surface)
                .when(!menu_design.is_dark, |menu| {
                    menu.shadow(menu_design.shadow8())
                })
                .role(Role::Menu)
                .aria_label(menu_m.tools.numbers_ref_list_aria.as_str())
                .child(
                    v_flex()
                        .w_full()
                        .max_h(px(240.0))
                        .overflow_y_scrollbar()
                        .id("cross-ref-target-scroll")
                        .children(dropdown_entries.iter().map(|(idx, label, loc)| {
                            let idx = *idx;
                            let is_current = idx == active_ref_idx;
                            let weak = weak.clone();
                            let popover = popover.clone();
                            let label_text = label.clone();
                            let loc_text = loc.clone();
                            h_flex()
                                .id(("cross-ref-opt", idx))
                                .role(Role::MenuItem)
                                .aria_selected(is_current)
                                .flex_shrink_0()
                                .w_full()
                                .min_w_0()
                                .h(px(32.0))
                                .px(px(8.0))
                                .gap(px(8.0))
                                .items_center()
                                .rounded(px(6.0))
                                .cursor_pointer()
                                .when(is_current, |row| {
                                    row.bg(if menu_design.is_hc {
                                        menu_design.accent_soft
                                    } else {
                                        menu_design.subtle
                                    })
                                })
                                .hover(move |s| {
                                    s.bg(if is_current {
                                        if menu_design.is_hc {
                                            menu_design.accent_soft
                                        } else {
                                            menu_design.subtle
                                        }
                                    } else {
                                        menu_design.hover
                                    })
                                })
                                .child(
                                    div()
                                        .w(px(16.0))
                                        .flex_shrink_0()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(is_current, |slot| {
                                            slot.child(
                                                Icon::new(IconName::Check)
                                                    .with_size(px(14.0))
                                                    .text_color(if menu_design.is_hc {
                                                        menu_design.accent_text
                                                    } else {
                                                        menu_design.text
                                                    }),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(13.0))
                                        .when(is_current, |el| el.font_weight(FontWeight::MEDIUM))
                                        .text_color(menu_design.text)
                                        .child(label_text),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_family(MONO_FONT)
                                        .text_size(px(12.0))
                                        .text_color(menu_design.text3)
                                        .child(loc_text),
                                )
                                .on_click(move |_, window, cx| {
                                    if let Some(p) = popover.upgrade() {
                                        p.update(cx, |state, cx| state.dismiss(window, cx));
                                    }
                                    if let Some(view) = weak.upgrade() {
                                        view.update(cx, |this, cx| {
                                            this.numbering_state.selected_ref_idx = idx;
                                            this.numbering_state.focus_cross_ref = false;
                                            cx.notify();
                                        });
                                    }
                                })
                        })),
                )
        });

    let ref_num_for_insert = active_ref_num.clone();
    let ref_num_for_preview = active_ref_num;
    let insert_ref_btn = primary_action_btn(
        "cross-ref-insert-btn",
        m.common.insert.as_str(),
        Some(IconName::Link2),
        design,
    )
    .on_click(cx.listener(move |this, _, window, cx| {
        let m = tr(cx);
        let target_num = this.numbering_state.selected_ref_idx + 1;
        let eqref = format!(r"\eqref{{eq:{target_num}}}");
        this.insert_symbol_template(&ref_num_for_insert, &eqref, window, cx);
        cx.write_to_clipboard(ClipboardItem::new_string(ref_num_for_insert.clone()));
        this.set_status(
            StatusLevel::Ready,
            fmt(
                &m.status.inserted_ref_fmt,
                &[("ref", &ref_num_for_insert), ("eqref", &eqref)],
            ),
            cx,
        );
    }));

    let cross_ref_row = h_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .child(ref_selector)
        .child(insert_ref_btn);

    let inline_preview = h_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .items_baseline()
        .gap_x(px(4.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .bg(design.subtle)
        .when(design.is_hc, |box_el| {
            box_el.border_1().border_color(design.stroke)
        })
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(design.text2)
        .child(m.tools.numbers_preview_before.as_str())
        .child(
            div()
                .font_family(MONO_FONT)
                .text_color(design.accent_text)
                .underline()
                .child(ref_num_for_preview),
        )
        .child(m.tools.numbers_preview_with.as_str())
        .child(div().font_family(MATH_FONT).italic().child("θ"))
        .child("=")
        .child(div().font_family(MATH_FONT).italic().child("π"))
        .child(m.tools.numbers_preview_after.as_str());

    v_flex()
        .flex_shrink_0()
        .min_h_full()
        .w_full()
        .min_w_0()
        .gap(px(12.0))
        .child(section_label(m.tools.numbers_format_label.as_str(), design))
        .child(format_control)
        .child(toggles)
        .child(section_label(m.tools.numbers_doc_list.as_str(), design))
        .child(eq_list)
        .child(section_label(m.tools.numbers_insert_ref.as_str(), design))
        .child(cross_ref_row)
        .child(inline_preview)
        .into_any_element()
}

fn live_equation_preview(unicode: &str, latex: &str) -> String {
    let source = if unicode.trim().is_empty() {
        latex
    } else {
        unicode
    };
    let collapsed = source.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(&collapsed, 36)
}

// ---------------------------------------------------------------------------
// C. Read Aloud & Alt Text Right Pane (Artboard 28)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn render_a11y_body(
    workspace: &EquationWorkspace,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let state = &workspace.a11y_state;
    let lang = state.language;
    let playing = state.playing;
    let speed_idx = state.speed_idx % PLAYBACK_SPEEDS.len();
    let (speed_label, speed_factor) = PLAYBACK_SPEEDS[speed_idx];
    let current_latex = workspace.current_latex(cx);
    let speech_text = math_to_speech(&current_latex, lang);
    let auto_alt = math_to_alt_text(&current_latex, lang);
    let effective_alt = state
        .custom_alt_text
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&auto_alt)
        .to_owned();

    let words: Vec<String> = speech_text.split_whitespace().map(str::to_owned).collect();
    let word_count = words.len();
    let active_word_idx = if word_count == 0 {
        0
    } else {
        state.highlight_word_idx.min(word_count - 1)
    };
    let progress = state.progress.clamp(0.0, 1.0);

    let play_aria = if playing {
        m.tools.a11y_pause.as_str()
    } else {
        m.tools.a11y_play.as_str()
    };
    let speech_for_play = speech_text.clone();
    let play_btn = div()
        .id("a11y-play-pause")
        .role(Role::Button)
        .aria_label(play_aria)
        .w(px(36.0))
        .h(px(36.0))
        .flex_shrink_0()
        .rounded(px(18.0))
        .bg(design.accent)
        .text_color(design.on_accent)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.opacity(0.9))
        .tooltip(move |window, cx| Tooltip::new(play_aria).build(window, cx))
        .child(
            Icon::new(if playing {
                IconName::Pause
            } else {
                IconName::Play
            })
            .with_size(px(16.0))
            .text_color(design.on_accent),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            let m = tr(cx);
            if this.a11y_state.playing {
                this.a11y_state.playing = false;
                SPEECH_GENERATION.fetch_add(1, Ordering::SeqCst);
                stop_system_speech();
                this.set_status(StatusLevel::Ready, m.tools.a11y_status_paused.as_str(), cx);
                return;
            }
            if word_count == 0 {
                this.set_status(StatusLevel::Ready, m.tools.a11y_status_empty.as_str(), cx);
                return;
            }
            if this.a11y_state.highlight_word_idx + 1 >= word_count {
                this.a11y_state.highlight_word_idx = 0;
                this.a11y_state.progress = 0.0;
            }
            this.a11y_state.playing = true;
            let gen_id = SPEECH_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
            let current_speed =
                PLAYBACK_SPEEDS[this.a11y_state.speed_idx % PLAYBACK_SPEEDS.len()].1;
            let remaining_text = speech_for_play
                .split_whitespace()
                .skip(this.a11y_state.highlight_word_idx)
                .collect::<Vec<_>>()
                .join(" ");
            start_system_speech(&remaining_text, current_speed);
            this.set_status(StatusLevel::Ready, m.tools.a11y_status_reading.as_str(), cx);

            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let step_ms = (320.0 / current_speed).clamp(160.0, 520.0) as u64;
            cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(step_ms))
                        .await;
                    if SPEECH_GENERATION.load(Ordering::SeqCst) != gen_id {
                        break;
                    }
                    let mut keep_going = false;
                    let _ = weak.update(cx, |view, cx| {
                        if !view.a11y_state.playing {
                            return;
                        }
                        let next_idx = view.a11y_state.highlight_word_idx + 1;
                        if next_idx >= word_count {
                            let m = tr(cx);
                            view.a11y_state.playing = false;
                            view.a11y_state.progress = 1.0;
                            view.a11y_state.highlight_word_idx = word_count.saturating_sub(1);
                            view.set_status(
                                StatusLevel::Ready,
                                m.tools.a11y_status_finished.as_str(),
                                cx,
                            );
                        } else {
                            view.a11y_state.highlight_word_idx = next_idx;
                            #[allow(clippy::cast_precision_loss)]
                            let ratio = (next_idx + 1) as f32 / word_count as f32;
                            view.a11y_state.progress = ratio.clamp(0.0, 1.0);
                            keep_going = true;
                            cx.notify();
                        }
                    });
                    if !keep_going {
                        break;
                    }
                }
            })
            .detach();
        }));

    let scrubber = div()
        .flex_1()
        .min_w(px(60.0))
        .h(px(4.0))
        .rounded(px(2.0))
        .bg(design.stroke)
        .overflow_hidden()
        .child(
            div()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(design.accent)
                .w(relative(progress)),
        );

    let speed_tip: SharedString = fmt(
        &m.tools.a11y_speed_tip_fmt,
        &[("factor", &speed_factor.to_string())],
    )
    .into();
    let speed_btn = div()
        .id("a11y-speed-btn")
        .role(Role::Button)
        .aria_label(fmt(&m.tools.a11y_speed_aria_fmt, &[("speed", speed_label)]))
        .px(px(8.0))
        .h(px(24.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .font_family(MONO_FONT)
        .text_size(px(12.0))
        .text_color(design.text2)
        .hover(move |s| s.bg(design.hover).border_color(design.hover_border()))
        .tooltip(move |window, cx| Tooltip::new(speed_tip.clone()).build(window, cx))
        .child(speed_label)
        .on_click(cx.listener(|this, _, _, cx| {
            let m = tr(cx);
            this.a11y_state.speed_idx = (this.a11y_state.speed_idx + 1) % PLAYBACK_SPEEDS.len();
            let next_label = PLAYBACK_SPEEDS[this.a11y_state.speed_idx].0;
            this.set_status(
                StatusLevel::Ready,
                fmt(&m.tools.a11y_status_speed_fmt, &[("speed", next_label)]),
                cx,
            );
        }));

    let player_bar = h_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .child(play_btn)
        .child(scrubber)
        .child(speed_btn);

    let lang_switch = h_flex().flex_shrink_0().w_full().min_w_0().child(
        h_flex()
            .id("a11y-lang-group")
            .w_full()
            .min_w_0()
            .p(px(2.0))
            .rounded(px(8.0))
            .bg(design.seg)
            .when(design.is_hc, |track| {
                track.border_1().border_color(design.stroke)
            })
            .role(Role::Group)
            .aria_label(m.tools.a11y_lang_aria.as_str())
            .children(
                A11yLanguage::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(idx, choice)| {
                        let selected = choice == lang;
                        segmented_pill(
                            ("a11y-lang", idx),
                            choice.label(m),
                            selected,
                            28.0,
                            13.0,
                            design,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.a11y_state.language != choice {
                                this.a11y_state.language = choice;
                                this.a11y_state.playing = false;
                                this.a11y_state.highlight_word_idx = 0;
                                this.a11y_state.progress = 0.0;
                                SPEECH_GENERATION.fetch_add(1, Ordering::SeqCst);
                                stop_system_speech();
                                cx.notify();
                            }
                        }))
                    }),
            ),
    );

    let transcript_box = h_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .gap_x(px(4.0))
        .gap_y(px(4.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(design.text)
        .children(words.into_iter().enumerate().map(|(idx, word)| {
            let is_active = idx == active_word_idx;
            div()
                .id(("a11y-word", idx))
                .cursor_pointer()
                .rounded(px(4.0))
                .when(is_active, |el| {
                    el.px(px(4.0))
                        .bg(design.accent_soft)
                        .text_color(design.accent_text)
                        .font_weight(FontWeight::MEDIUM)
                        .when(design.is_hc, |hc_el| {
                            hc_el.border_1().border_color(design.accent_line)
                        })
                })
                .hover(move |s| {
                    if is_active {
                        s.bg(design.accent_soft)
                    } else {
                        s.bg(design.hover)
                    }
                })
                .child(word)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.a11y_state.highlight_word_idx = idx;
                    if word_count > 0 {
                        #[allow(clippy::cast_precision_loss)]
                        let ratio = (idx + 1) as f32 / word_count as f32;
                        this.a11y_state.progress = ratio.clamp(0.0, 1.0);
                    }
                    cx.notify();
                }))
        }));

    let alt_preview_box = div()
        .relative()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .min_h(px(72.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.subtle)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .text_color(design.text)
        .child(effective_alt.clone());

    let alt_input_field = div()
        .relative()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .h(px(32.0))
        .child(
            Input::new(&workspace.a11y_alt_input)
                .aria_label(m.tools.a11y_alt_input_aria.as_str())
                .small()
                .size_full()
                .px(px(8.0))
                .rounded(px(8.0))
                .border_color(design.stroke2)
                .bg(design.surface)
                .text_size(px(13.0))
                .cleanable(true),
        );

    let auto_alt_for_fill = auto_alt.clone();
    let auto_gen_row = h_flex()
        .id("a11y-autogen-alt")
        .flex_shrink_0()
        .role(Role::Button)
        .aria_label(m.tools.a11y_auto_gen_aria.as_str())
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(design.text2)
        .hover(move |s| s.bg(design.hover).text_color(design.text))
        .child(
            Icon::new(IconName::Sparkles)
                .with_size(px(14.0))
                .text_color(design.text2),
        )
        .child(m.tools.a11y_auto_gen_note.as_str())
        .on_click(cx.listener(move |this, _, window, cx| {
            let m = tr(cx);
            this.a11y_state.custom_alt_text = None;
            let generated = auto_alt_for_fill.clone();
            this.a11y_alt_input.update(cx, |input, cx| {
                input.set_value(generated, window, cx);
            });
            this.set_status(
                StatusLevel::Ready,
                m.tools.a11y_status_regenerated.as_str(),
                cx,
            );
        }));

    let auto_attach_checkbox = fluent_checkbox(
        "a11y-auto-attach",
        m.tools.a11y_chk_auto_attach.as_str(),
        state.auto_attach_alt,
        design,
    )
    .on_click(cx.listener(|this, _, _, cx| {
        this.a11y_state.auto_attach_alt = !this.a11y_state.auto_attach_alt;
        cx.notify();
    }));

    let alt_for_save = effective_alt;
    let action_row = h_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .mt_auto()
        .pt(px(8.0))
        .flex_wrap()
        .child(
            secondary_action_btn(
                "a11y-apply-all",
                m.tools.a11y_btn_apply_all.as_str(),
                None,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                let m = tr(cx);
                let count = this.numbering_state.equations.len().max(1).to_string();
                this.set_status(
                    StatusLevel::Ready,
                    fmt(&m.tools.a11y_status_applied_all_fmt, &[("count", &count)]),
                    cx,
                );
            })),
        )
        .child(
            primary_action_btn("a11y-save-alt", m.common.save.as_str(), None, design).on_click(
                cx.listener(move |this, _, _, cx| {
                    let m = tr(cx);
                    this.a11y_state.custom_alt_text = Some(alt_for_save.clone());
                    cx.write_to_clipboard(ClipboardItem::new_string(alt_for_save.clone()));
                    this.set_status(StatusLevel::Ready, m.tools.a11y_status_saved.as_str(), cx);
                }),
            ),
        );

    v_flex()
        .flex_shrink_0()
        .min_h_full()
        .w_full()
        .min_w_0()
        .gap(px(12.0))
        .child(section_label(m.tools.a11y_read_aloud.as_str(), design))
        .child(player_bar)
        .child(lang_switch)
        .child(transcript_box)
        .child(section_label(m.tools.a11y_alt_text.as_str(), design))
        .child(alt_preview_box)
        .child(alt_input_field)
        .child(auto_gen_row)
        .child(auto_attach_checkbox)
        .child(action_row)
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Shared Fluent 2 Controls (div-based hover; never `.hover` on `Button`)
// ---------------------------------------------------------------------------

fn section_label(text: &'static str, design: Design) -> AnyElement {
    div()
        .flex_shrink_0()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(design.text2)
        .child(text)
        .into_any_element()
}

fn segmented_pill(
    id: impl Into<ElementId>,
    label: &'static str,
    selected: bool,
    height_px: f32,
    font_size_px: f32,
    design: Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let base = h_flex()
        .id(id)
        .role(Role::Button)
        .aria_selected(selected)
        .flex_1()
        .h(px(height_px))
        .px(px(12.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .cursor_pointer()
        .text_size(px(font_size_px))
        .whitespace_nowrap();

    if selected {
        let active = base
            .bg(design.surface)
            .text_color(if design.is_hc {
                design.accent_text
            } else {
                design.text
            })
            .font_weight(FontWeight::MEDIUM)
            .child(label);
        if design.is_hc {
            active.border_1().border_color(design.accent_line)
        } else if !design.is_dark {
            active.shadow(vec![design.drop_shadow(1.0, 2.0)])
        } else {
            active
        }
    } else {
        base.border_1()
            .border_color(transparent_black())
            .text_color(design.text2)
            .hover(move |s| s.bg(design.hover).border_color(design.hover_border()))
            .child(label)
    }
}

fn fluent_checkbox(
    id: impl Into<ElementId>,
    label: &'static str,
    checked: bool,
    design: Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let check_box = if checked {
        div()
            .w(px(16.0))
            .h(px(16.0))
            .flex_shrink_0()
            .rounded(px(4.0))
            .bg(if design.is_hc {
                design.accent
            } else {
                design.text
            })
            .flex()
            .items_center()
            .justify_center()
            .child(
                Icon::new(IconName::Check)
                    .with_size(px(12.0))
                    .text_color(if design.is_hc {
                        design.on_accent
                    } else {
                        design.surface
                    }),
            )
    } else {
        div()
            .w(px(16.0))
            .h(px(16.0))
            .flex_shrink_0()
            .rounded(px(4.0))
            .border_1()
            .border_color(design.text3)
            .bg(design.surface)
    };

    h_flex()
        .id(id)
        .role(Role::CheckBox)
        .aria_selected(checked)
        .aria_label(label)
        .items_center()
        .gap(px(8.0))
        .min_h(px(28.0))
        .px(px(4.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |s| s.bg(design.hover))
        .child(check_box)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(design.text)
                .child(label),
        )
}

fn fluent_toggle_switch(
    id: impl Into<ElementId>,
    label: &'static str,
    checked: bool,
    design: Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let knob_color = if checked {
        if design.is_hc {
            design.on_accent
        } else {
            design.surface
        }
    } else {
        design.text2
    };
    let knob = div()
        .w(px(12.0))
        .h(px(12.0))
        .rounded(px(6.0))
        .bg(knob_color);

    let track = if checked {
        h_flex()
            .w(px(40.0))
            .h(px(20.0))
            .flex_shrink_0()
            .px(px(4.0))
            .rounded(px(10.0))
            .bg(if design.is_hc {
                design.accent
            } else {
                design.text
            })
            .items_center()
            .justify_end()
            .child(knob)
    } else {
        h_flex()
            .w(px(40.0))
            .h(px(20.0))
            .flex_shrink_0()
            .px(px(4.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(design.text3)
            .items_center()
            .justify_start()
            .child(knob)
    };

    h_flex()
        .id(id)
        .role(Role::Switch)
        .aria_selected(checked)
        .aria_label(label)
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .min_h(px(32.0))
        .px(px(4.0))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |s| s.bg(design.hover))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(design.text)
                .child(label),
        )
        .child(track)
}

fn primary_action_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    design: Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label: SharedString = label.into();
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(32.0))
        .px(px(16.0))
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .rounded(px(6.0))
        .bg(design.accent)
        .text_color(design.on_accent)
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.opacity(0.92))
        .active(move |s| s.bg(design.accent_pressed))
        .when_some(icon, |btn, icon_name| {
            btn.child(
                Icon::new(icon_name)
                    .with_size(px(16.0))
                    .text_color(design.on_accent),
            )
        })
        .child(label)
}

fn secondary_action_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    design: Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let label: SharedString = label.into();
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(32.0))
        .px(px(16.0))
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_color(design.text)
        .text_size(px(13.0))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(design.hover).border_color(design.hover_border()))
        .active(move |s| s.bg(design.subtle))
        .when_some(icon, |btn, icon_name| {
            btn.child(
                Icon::new(icon_name)
                    .with_size(px(16.0))
                    .text_color(design.text),
            )
        })
        .child(label)
}

fn subtle_icon_btn(
    id: impl Into<ElementId>,
    icon: IconName,
    tooltip: &'static str,
    design: Design,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(tooltip)
        .w(px(32.0))
        .h(px(32.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .hover(move |s| s.bg(design.hover).border_color(design.hover_border()))
        .active(move |s| s.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tooltip).build(window, cx))
        .child(Icon::new(icon).with_size(px(16.0)).text_color(design.text2))
}

// ---------------------------------------------------------------------------
// Real LaTeX Math-to-Speech & Alt-Text Engine (Vietnamese & English)
// ---------------------------------------------------------------------------

/// Translates a LaTeX math expression into natural Vietnamese or English speech text.
pub(crate) fn math_to_speech(latex: &str, lang: A11yLanguage) -> String {
    let trimmed = latex.trim();
    if trimmed.is_empty() {
        return match lang {
            A11yLanguage::Vietnamese => "Chưa có phương trình để đọc.".to_owned(),
            A11yLanguage::English => "No equation to read.".to_owned(),
        };
    }

    let mut parser = SpeechParser::new(trimmed, lang);
    let mut parts = Vec::new();
    parser.parse_until_end(&mut parts);
    normalize_speech_sentence(&parts)
}

/// Generates a concise accessibility alt-text string from LaTeX structure.
pub(crate) fn math_to_alt_text(latex: &str, lang: A11yLanguage) -> String {
    let speech = math_to_speech(latex, lang);
    if latex.trim().is_empty() {
        return speech;
    }
    match lang {
        A11yLanguage::Vietnamese => format!("Phương trình: {speech}"),
        A11yLanguage::English => format!("Equation: {speech}"),
    }
}

struct SpeechParser<'a> {
    src: &'a str,
    pos: usize,
    lang: A11yLanguage,
}

impl<'a> SpeechParser<'a> {
    const fn new(src: &'a str, lang: A11yLanguage) -> Self {
        Self { src, pos: 0, lang }
    }

    fn rest(&self) -> &'a str {
        self.src.get(self.pos..).unwrap_or("")
    }

    fn peek_char(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn read_command_name(&mut self) -> &'a str {
        let start = self.pos;
        if let Some(ch) = self.peek_char() {
            if ch.is_ascii_alphabetic() {
                while let Some(c) = self.peek_char() {
                    if c.is_ascii_alphabetic() {
                        self.pos += c.len_utf8();
                    } else {
                        break;
                    }
                }
            } else {
                self.pos += ch.len_utf8();
            }
        }
        self.src.get(start..self.pos).unwrap_or("")
    }

    fn read_braced_raw(&mut self) -> Option<&'a str> {
        self.skip_ws();
        if self.peek_char() != Some('{') {
            return None;
        }
        self.next_char();
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(ch) = self.next_char() {
            match ch {
                '\\' => {
                    let _ = self.next_char();
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        let end = self.pos.saturating_sub(1);
                        return self.src.get(start..end);
                    }
                }
                _ => {}
            }
        }
        self.src.get(start..self.pos)
    }

    fn read_bracket_raw(&mut self) -> Option<&'a str> {
        self.skip_ws();
        if self.peek_char() != Some('[') {
            return None;
        }
        self.next_char();
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(ch) = self.next_char() {
            match ch {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        let end = self.pos.saturating_sub(1);
                        return self.src.get(start..end);
                    }
                }
                _ => {}
            }
        }
        self.src.get(start..self.pos)
    }

    fn read_arg_raw(&mut self) -> &'a str {
        self.skip_ws();
        if let Some(braced) = self.read_braced_raw() {
            return braced;
        }
        if self.peek_char() == Some('\\') {
            let start = self.pos;
            self.next_char();
            let _ = self.read_command_name();
            return self.src.get(start..self.pos).unwrap_or("");
        }
        let start = self.pos;
        let _ = self.next_char();
        self.src.get(start..self.pos).unwrap_or("")
    }

    fn speak_subexpr(&self, raw: &str) -> String {
        let mut child = SpeechParser::new(raw.trim(), self.lang);
        let mut parts = Vec::new();
        child.parse_until_end(&mut parts);
        parts.join(" ")
    }

    fn read_optional_bounds(&mut self) -> (Option<String>, Option<String>) {
        let mut lower = None;
        let mut upper = None;
        for _ in 0..2 {
            self.skip_ws();
            match self.peek_char() {
                Some('_') if lower.is_none() => {
                    self.next_char();
                    let raw = self.read_arg_raw();
                    let spoken = self.speak_subexpr(raw);
                    if !spoken.is_empty() {
                        lower = Some(spoken);
                    }
                }
                Some('^') if upper.is_none() => {
                    self.next_char();
                    let raw = self.read_arg_raw();
                    let spoken = self.speak_subexpr(raw);
                    if !spoken.is_empty() {
                        upper = Some(spoken);
                    }
                }
                _ => break,
            }
        }
        (lower, upper)
    }

    fn parse_until_end(&mut self, out: &mut Vec<String>) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.next_char();
                continue;
            }
            match ch {
                '\\' => {
                    self.next_char();
                    let cmd = self.read_command_name();
                    self.handle_command(cmd, out);
                }
                '{' => {
                    if let Some(raw) = self.read_braced_raw() {
                        let spoken = self.speak_subexpr(raw);
                        if !spoken.is_empty() {
                            out.push(spoken);
                        }
                    }
                }
                '}' | '(' | ')' | '[' | ']' | '|' | '&' | ',' | ';' => {
                    self.next_char();
                }
                '^' => {
                    self.next_char();
                    let raw = self.read_arg_raw();
                    self.handle_superscript(raw, out);
                }
                '_' => {
                    self.next_char();
                    let raw = self.read_arg_raw();
                    let sub = self.speak_subexpr(raw);
                    if !sub.is_empty() {
                        match self.lang {
                            A11yLanguage::Vietnamese => out.push(format!("chỉ số {sub}")),
                            A11yLanguage::English => out.push(format!("sub {sub}")),
                        }
                    }
                }
                '=' => {
                    self.next_char();
                    out.push(self.word("bằng", "equals").to_owned());
                }
                '+' => {
                    self.next_char();
                    out.push(self.word("cộng", "plus").to_owned());
                }
                '-' | '−' => {
                    self.next_char();
                    out.push(self.word("trừ", "minus").to_owned());
                }
                '*' => {
                    self.next_char();
                    out.push(self.word("nhân", "times").to_owned());
                }
                '/' => {
                    self.next_char();
                    out.push(self.word("chia cho", "over").to_owned());
                }
                '<' => {
                    self.next_char();
                    out.push(self.word("nhỏ hơn", "less than").to_owned());
                }
                '>' => {
                    self.next_char();
                    out.push(self.word("lớn hơn", "greater than").to_owned());
                }
                '!' => {
                    self.next_char();
                    out.push(self.word("giai thừa", "factorial").to_owned());
                }
                c if c.is_ascii_digit() => {
                    let start = self.pos;
                    while let Some(d) = self.peek_char() {
                        if d.is_ascii_digit() || d == '.' {
                            self.pos += d.len_utf8();
                        } else {
                            break;
                        }
                    }
                    if let Some(num) = self.src.get(start..self.pos) {
                        out.push(num.to_owned());
                    }
                }
                c => {
                    self.next_char();
                    if let Some(unicode_spoken) = speak_unicode_symbol(c, self.lang) {
                        out.push(unicode_spoken.to_owned());
                    } else {
                        out.push(c.to_string());
                    }
                }
            }
        }
    }

    fn handle_superscript(&self, raw: &str, out: &mut Vec<String>) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        match (trimmed, self.lang) {
            ("2", A11yLanguage::Vietnamese) => out.push("bình phương".to_owned()),
            ("3", A11yLanguage::Vietnamese) => out.push("lập phương".to_owned()),
            ("2", A11yLanguage::English) => out.push("squared".to_owned()),
            ("3", A11yLanguage::English) => out.push("cubed".to_owned()),
            (_, A11yLanguage::Vietnamese) => {
                let exp = self.speak_subexpr(trimmed);
                if !exp.is_empty() {
                    out.push(format!("mũ {exp}"));
                }
            }
            (_, A11yLanguage::English) => {
                let exp = self.speak_subexpr(trimmed);
                if !exp.is_empty() {
                    out.push(format!("to the power of {exp}"));
                }
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn handle_command(&mut self, cmd: &str, out: &mut Vec<String>) {
        match cmd {
            "" | "," | ";" | "!" | ":" | " " | "quad" | "qquad" | "left" | "right" | "big"
            | "Big" | "bigg" | "Bigg" | "displaystyle" | "textstyle" | "limits" | "nolimits" => {}
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let num_raw = self.read_arg_raw();
                let den_raw = self.read_arg_raw();
                let num = self.speak_subexpr(num_raw);
                let den = self.speak_subexpr(den_raw);
                match self.lang {
                    A11yLanguage::Vietnamese => out.push(format!("{num} chia cho {den}")),
                    A11yLanguage::English => out.push(format!("{num} over {den}")),
                }
            }
            "sqrt" => {
                let degree = self.read_bracket_raw().map(|d| self.speak_subexpr(d));
                let body_raw = self.read_arg_raw();
                let body = self.speak_subexpr(body_raw);
                match (degree.as_deref(), self.lang) {
                    (None, A11yLanguage::Vietnamese) => {
                        out.push(format!("căn bậc hai của {body}"));
                    }
                    (Some("3"), A11yLanguage::Vietnamese) => {
                        out.push(format!("căn bậc ba của {body}"));
                    }
                    (Some(n), A11yLanguage::Vietnamese) => {
                        out.push(format!("căn bậc {n} của {body}"));
                    }
                    (None, A11yLanguage::English) => {
                        out.push(format!("square root of {body}"));
                    }
                    (Some("3"), A11yLanguage::English) => {
                        out.push(format!("cube root of {body}"));
                    }
                    (Some(n), A11yLanguage::English) => {
                        out.push(format!("{n}-th root of {body}"));
                    }
                }
            }
            "int" | "iint" | "iiint" | "oint" => {
                let (lower, upper) = self.read_optional_bounds();
                let name = match (cmd, self.lang) {
                    ("iint", A11yLanguage::Vietnamese) => "tích phân kép",
                    ("iiint", A11yLanguage::Vietnamese) => "tích phân bội ba",
                    ("oint", A11yLanguage::Vietnamese) => "tích phân đường kín",
                    (_, A11yLanguage::Vietnamese) => "tích phân",
                    ("iint", A11yLanguage::English) => "double integral",
                    ("iiint", A11yLanguage::English) => "triple integral",
                    ("oint", A11yLanguage::English) => "contour integral",
                    (_, A11yLanguage::English) => "integral",
                };
                self.push_bounded_operator(name, lower, upper, out);
            }
            "sum" => {
                let (lower, upper) = self.read_optional_bounds();
                let name = self.word("tổng", "sum");
                self.push_bounded_operator(name, lower, upper, out);
            }
            "prod" => {
                let (lower, upper) = self.read_optional_bounds();
                let name = self.word("tích", "product");
                self.push_bounded_operator(name, lower, upper, out);
            }
            "lim" => {
                let (lower, _) = self.read_optional_bounds();
                match (lower, self.lang) {
                    (Some(sub), A11yLanguage::Vietnamese) => {
                        out.push(format!("giới hạn khi {sub} của"));
                    }
                    (None, A11yLanguage::Vietnamese) => out.push("giới hạn của".to_owned()),
                    (Some(sub), A11yLanguage::English) => {
                        out.push(format!("limit as {sub} of"));
                    }
                    (None, A11yLanguage::English) => out.push("limit of".to_owned()),
                }
            }
            "begin" => {
                let env_name = self.read_braced_raw().unwrap_or("").trim();
                self.handle_environment(env_name, out);
            }
            "mathbf" | "boldsymbol" | "bm" => {
                let arg = self.read_arg_raw();
                let inner = self.speak_subexpr(arg);
                if !inner.is_empty() {
                    match self.lang {
                        A11yLanguage::Vietnamese => out.push(format!("{inner} in đậm")),
                        A11yLanguage::English => out.push(format!("bold {inner}")),
                    }
                }
            }
            "mathbb" => {
                let arg = self.read_arg_raw().trim();
                let spoken = match (arg, self.lang) {
                    ("R", A11yLanguage::Vietnamese) => "tập số thực",
                    ("N", A11yLanguage::Vietnamese) => "tập số tự nhiên",
                    ("Z", A11yLanguage::Vietnamese) => "tập số nguyên",
                    ("Q", A11yLanguage::Vietnamese) => "tập số hữu tỉ",
                    ("C", A11yLanguage::Vietnamese) => "tập số phức",
                    ("R", A11yLanguage::English) => "real numbers",
                    ("N", A11yLanguage::English) => "natural numbers",
                    ("Z", A11yLanguage::English) => "integers",
                    ("Q", A11yLanguage::English) => "rational numbers",
                    ("C", A11yLanguage::English) => "complex numbers",
                    _ => arg,
                };
                if !spoken.is_empty() {
                    out.push(spoken.to_owned());
                }
            }
            "text" | "mathrm" | "operatorname" | "mathit" | "mathcal" | "boxed" | "cancel" => {
                let arg = self.read_arg_raw();
                let inner = if cmd == "text" {
                    arg.trim().to_owned()
                } else {
                    self.speak_subexpr(arg)
                };
                if !inner.is_empty() {
                    out.push(inner);
                }
            }
            "vec" | "overrightarrow" => {
                let arg = self.read_arg_raw();
                let inner = self.speak_subexpr(arg);
                if !inner.is_empty() {
                    match self.lang {
                        A11yLanguage::Vietnamese => out.push(format!("vectơ {inner}")),
                        A11yLanguage::English => out.push(format!("vector {inner}")),
                    }
                }
            }
            "hat" | "widehat" => {
                let arg = self.read_arg_raw();
                let inner = self.speak_subexpr(arg);
                if !inner.is_empty() {
                    match self.lang {
                        A11yLanguage::Vietnamese => out.push(format!("{inner} mũ")),
                        A11yLanguage::English => out.push(format!("{inner} hat")),
                    }
                }
            }
            "bar" | "overline" => {
                let arg = self.read_arg_raw();
                let inner = self.speak_subexpr(arg);
                if !inner.is_empty() {
                    match self.lang {
                        A11yLanguage::Vietnamese => out.push(format!("{inner} gạch ngang")),
                        A11yLanguage::English => out.push(format!("{inner} bar")),
                    }
                }
            }
            "eqref" | "ref" => {
                let arg = self.read_arg_raw().trim();
                let clean = arg.strip_prefix("eq:").unwrap_or(arg);
                match self.lang {
                    A11yLanguage::Vietnamese => out.push(format!("phương trình {clean}")),
                    A11yLanguage::English => out.push(format!("equation {clean}")),
                }
            }
            _ => {
                if let Some(spoken) = speak_latex_symbol(cmd, self.lang) {
                    out.push(spoken.to_owned());
                } else if !cmd.is_empty() {
                    out.push(cmd.to_owned());
                }
            }
        }
    }

    fn push_bounded_operator(
        &self,
        name: &str,
        lower: Option<String>,
        upper: Option<String>,
        out: &mut Vec<String>,
    ) {
        match (lower, upper, self.lang) {
            (Some(lo), Some(hi), A11yLanguage::Vietnamese) => {
                out.push(format!("{name} từ {lo} đến {hi} của"));
            }
            (Some(lo), None, A11yLanguage::Vietnamese) => {
                out.push(format!("{name} trên {lo} của"));
            }
            (None, Some(hi), A11yLanguage::Vietnamese) => {
                out.push(format!("{name} đến {hi} của"));
            }
            (None, None, A11yLanguage::Vietnamese) => {
                out.push(format!("{name} của"));
            }
            (Some(lo), Some(hi), A11yLanguage::English) => {
                out.push(format!("{name} from {lo} to {hi} of"));
            }
            (Some(lo), None, A11yLanguage::English) => {
                out.push(format!("{name} over {lo} of"));
            }
            (None, Some(hi), A11yLanguage::English) => {
                out.push(format!("{name} up to {hi} of"));
            }
            (None, None, A11yLanguage::English) => {
                out.push(format!("{name} of"));
            }
        }
    }

    fn handle_environment(&mut self, env_name: &str, out: &mut Vec<String>) {
        let end_marker = format!(r"\end{{{env_name}}}");
        let rest = self.rest();
        let body = if let Some(offset) = rest.find(&end_marker) {
            let inner = rest.get(..offset).unwrap_or("");
            self.pos += offset + end_marker.len();
            inner
        } else {
            self.pos = self.src.len();
            rest
        };

        let rows: Vec<&str> = body
            .split(r"\\")
            .map(str::trim)
            .filter(|row| !row.is_empty())
            .collect();
        let row_count = rows.len().max(1);
        let col_count = rows
            .iter()
            .map(|row| row.split('&').count())
            .max()
            .unwrap_or(1);

        let phrase = match (env_name, self.lang) {
            ("vmatrix" | "Vmatrix", A11yLanguage::Vietnamese) => {
                format!("định thức {row_count} hàng {col_count} cột")
            }
            ("vmatrix" | "Vmatrix", A11yLanguage::English) => {
                format!("{row_count} by {col_count} determinant")
            }
            ("cases", A11yLanguage::Vietnamese) => {
                format!("hệ {row_count} trường hợp")
            }
            ("cases", A11yLanguage::English) => {
                format!("piecewise expression with {row_count} cases")
            }
            (
                "bmatrix" | "pmatrix" | "Bmatrix" | "matrix" | "smallmatrix",
                A11yLanguage::Vietnamese,
            ) => format!("ma trận {row_count} hàng {col_count} cột"),
            (
                "bmatrix" | "pmatrix" | "Bmatrix" | "matrix" | "smallmatrix",
                A11yLanguage::English,
            ) => format!("{row_count} by {col_count} matrix"),
            (_, _) => self.speak_subexpr(body),
        };
        if !phrase.is_empty() {
            out.push(phrase);
        }
    }

    const fn word(&self, vi: &'static str, en: &'static str) -> &'static str {
        match self.lang {
            A11yLanguage::Vietnamese => vi,
            A11yLanguage::English => en,
        }
    }
}

fn speak_latex_symbol(cmd: &str, lang: A11yLanguage) -> Option<&'static str> {
    let pair = match cmd {
        // Greek letters
        "alpha" => ("an pha", "alpha"),
        "beta" => ("bê ta", "beta"),
        "gamma" => ("gam ma", "gamma"),
        "Gamma" => ("Gam ma hoa", "capital Gamma"),
        "delta" => ("đen ta", "delta"),
        "Delta" => ("Đen ta", "Delta"),
        "epsilon" | "varepsilon" => ("ép xi lon", "epsilon"),
        "zeta" => ("dê ta", "zeta"),
        "eta" => ("ê ta", "eta"),
        "theta" | "vartheta" => ("thê ta", "theta"),
        "Theta" => ("Thê ta hoa", "capital Theta"),
        "iota" => ("i ô ta", "iota"),
        "kappa" => ("cap pa", "kappa"),
        "lambda" => ("lam đa", "lambda"),
        "Lambda" => ("Lam đa hoa", "capital Lambda"),
        "mu" => ("muy", "mu"),
        "nu" => ("nuy", "nu"),
        "xi" => ("xi", "xi"),
        "pi" | "varpi" => ("pi", "pi"),
        "Pi" => ("Pi hoa", "capital Pi"),
        "rho" | "varrho" => ("rô", "rho"),
        "sigma" | "varsigma" => ("xích ma", "sigma"),
        "Sigma" => ("Xích ma hoa", "capital Sigma"),
        "tau" => ("tô", "tau"),
        "upsilon" => ("úp xi lon", "upsilon"),
        "phi" | "varphi" => ("phi", "phi"),
        "Phi" => ("Phi hoa", "capital Phi"),
        "chi" => ("khi", "chi"),
        "psi" => ("pxi", "psi"),
        "Psi" => ("Pxi hoa", "capital Psi"),
        "omega" => ("ô mê ga", "omega"),
        "Omega" => ("Ô mê ga hoa", "capital Omega"),
        // Operators & relations
        "infty" => ("vô cực", "infinity"),
        "pm" => ("cộng trừ", "plus or minus"),
        "mp" => ("trừ cộng", "minus or plus"),
        "cdot" | "times" => ("nhân", "times"),
        "div" => ("chia cho", "divided by"),
        "le" | "leq" => ("nhỏ hơn hoặc bằng", "less than or equal to"),
        "ge" | "geq" => ("lớn hơn hoặc bằng", "greater than or equal to"),
        "ne" | "neq" => ("khác", "not equal to"),
        "approx" => ("xấp xỉ", "approximately equal to"),
        "equiv" => ("đồng dư với", "equivalent to"),
        "sim" => ("tương đương với", "similar to"),
        "to" | "rightarrow" | "longrightarrow" => ("tiến tới", "approaches"),
        "leftarrow" => ("mũi tên trái", "left arrow"),
        "Rightarrow" | "implies" => ("suy ra", "implies"),
        "Leftrightarrow" | "iff" => ("tương đương", "if and only if"),
        "partial" => ("đạo hàm riêng", "partial"),
        "nabla" => ("nabla", "nabla"),
        "forall" => ("với mọi", "for all"),
        "exists" => ("tồn tại", "there exists"),
        "in" => ("thuộc", "in"),
        "notin" => ("không thuộc", "not in"),
        "subset" | "subseteq" => ("là tập con của", "subset of"),
        "cup" => ("hợp", "union"),
        "cap" => ("giao", "intersection"),
        "hbar" => ("h gạch", "h bar"),
        // Elementary functions
        "sin" => ("sin", "sine"),
        "cos" => ("cos", "cosine"),
        "tan" => ("tan", "tangent"),
        "cot" => ("cot", "cotangent"),
        "arcsin" => ("arc sin", "arcsine"),
        "arccos" => ("arc cos", "arccosine"),
        "arctan" => ("arc tan", "arctangent"),
        "sinh" => ("sin hypecbol", "hyperbolic sine"),
        "cosh" => ("cos hypecbol", "hyperbolic cosine"),
        "ln" => ("lô ga rít tự nhiên", "natural log"),
        "log" => ("lô ga rít", "log"),
        "exp" => ("hàm mũ", "exponential"),
        "det" => ("định thức", "determinant"),
        "max" => ("giá trị lớn nhất", "maximum"),
        "min" => ("giá trị nhỏ nhất", "minimum"),
        "cdots" | "dots" | "ldots" => ("vân vân", "dot dot dot"),
        _ => return None,
    };
    Some(match lang {
        A11yLanguage::Vietnamese => pair.0,
        A11yLanguage::English => pair.1,
    })
}

fn speak_unicode_symbol(ch: char, lang: A11yLanguage) -> Option<&'static str> {
    let pair = match ch {
        '∞' => ("vô cực", "infinity"),
        'π' => ("pi", "pi"),
        'θ' => ("thê ta", "theta"),
        'λ' => ("lam đa", "lambda"),
        'α' => ("an pha", "alpha"),
        'β' => ("bê ta", "beta"),
        'Δ' => ("Đen ta", "Delta"),
        '±' => ("cộng trừ", "plus or minus"),
        '×' | '·' => ("nhân", "times"),
        '÷' => ("chia cho", "divided by"),
        '≤' => ("nhỏ hơn hoặc bằng", "less than or equal to"),
        '≥' => ("lớn hơn hoặc bằng", "greater than or equal to"),
        '≠' => ("khác", "not equal to"),
        '≈' => ("xấp xỉ", "approximately equal to"),
        '→' => ("tiến tới", "approaches"),
        '∂' => ("đạo hàm riêng", "partial"),
        '∇' => ("nabla", "nabla"),
        '√' => ("căn bậc hai của", "square root of"),
        '∫' => ("tích phân của", "integral of"),
        '∑' => ("tổng của", "sum of"),
        _ => return None,
    };
    Some(match lang {
        A11yLanguage::Vietnamese => pair.0,
        A11yLanguage::English => pair.1,
    })
}

fn normalize_speech_sentence(parts: &[String]) -> String {
    let joined = parts
        .iter()
        .flat_map(|segment| segment.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ");
    if joined.is_empty() {
        return joined;
    }
    if joined.ends_with('.') {
        joined
    } else {
        format!("{joined}.")
    }
}

#[cfg(test)]
mod tests {
    use super::{A11yLanguage, NumberingFormat, math_to_alt_text, math_to_speech};

    #[test]
    fn numbering_format_renders_all_styles_and_chapter_mode() {
        assert_eq!(NumberingFormat::Paren.format_number(1, false), "(1)");
        assert_eq!(NumberingFormat::Paren.format_number(3, false), "(3)");
        assert_eq!(NumberingFormat::Paren.format_number(2, true), "(1.2)");

        assert_eq!(
            NumberingFormat::ChapterParen.format_number(1, false),
            "(1.1)"
        );
        assert_eq!(
            NumberingFormat::ChapterParen.format_number_in_chapter(2, 4, true),
            "(2.4)"
        );

        assert_eq!(NumberingFormat::Bracket.format_number(1, false), "[1]");
        assert_eq!(NumberingFormat::Bracket.format_number(2, false), "[2]");
        assert_eq!(NumberingFormat::Bracket.format_number(2, true), "[1.2]");
    }

    #[test]
    fn math_to_speech_vietnamese_handles_fractions_roots_powers_and_greek() {
        let quadratic = math_to_speech(
            r"x = \frac{-b \pm \sqrt{\Delta}}{2a}",
            A11yLanguage::Vietnamese,
        );
        assert!(quadratic.contains("bằng"));
        assert!(quadratic.contains("cộng trừ"));
        assert!(quadratic.contains("căn bậc hai của Đen ta"));
        assert!(quadratic.contains("chia cho"));

        let powers = math_to_speech(r"x^{2} + y^{3} = z^{n}", A11yLanguage::Vietnamese);
        assert!(powers.contains("x bình phương"));
        assert!(powers.contains("y lập phương"));
        assert!(powers.contains("z mũ n"));
    }

    #[test]
    fn math_to_speech_vietnamese_handles_integrals_infinity_and_matrices() {
        let complex = math_to_speech(
            r"\mathbf{M} = \int_{0}^{\infty} \frac{\sqrt{x^{2}+\lambda}}{e^{x}+1}\,dx \cdot \begin{bmatrix} \cos\theta & \sin\theta \\ \sin\theta & \cos\theta \end{bmatrix}",
            A11yLanguage::Vietnamese,
        );
        assert!(complex.contains("M in đậm"));
        assert!(complex.contains("tích phân từ 0 đến vô cực của"));
        assert!(complex.contains("căn bậc hai của x bình phương cộng lam đa"));
        assert!(complex.contains("chia cho e mũ x cộng 1"));
        assert!(complex.contains("ma trận 2 hàng 2 cột"));

        let alt = math_to_alt_text(r"\alpha + \beta = \pi", A11yLanguage::Vietnamese);
        assert!(alt.starts_with("Phương trình: "));
        assert!(alt.contains("an pha cộng bê ta bằng pi"));
    }

    #[test]
    fn math_to_speech_english_handles_fractions_integrals_roots_powers_and_greek() {
        let integral = math_to_speech(
            r"\int_{0}^{\infty} \frac{\sqrt{x^{2}+\lambda}}{e^{x}+1}\,dx",
            A11yLanguage::English,
        );
        assert!(integral.contains("integral from 0 to infinity of"));
        assert!(integral.contains("square root of x squared plus lambda"));
        assert!(integral.contains("over e to the power of x plus 1"));

        let sum_lim = math_to_speech(
            r"\lim_{x \to 0} \sum_{k=1}^{n} \theta^{3} \le \pi",
            A11yLanguage::English,
        );
        assert!(sum_lim.contains("limit as x approaches 0 of"));
        assert!(sum_lim.contains("sum from k equals 1 to n of"));
        assert!(sum_lim.contains("theta cubed"));
        assert!(sum_lim.contains("less than or equal to pi"));

        let alt = math_to_alt_text(r"a^{2} + b^{2} = c^{2}", A11yLanguage::English);
        assert_eq!(alt, "Equation: a squared plus b squared equals c squared.");
    }

    #[test]
    fn math_to_speech_handles_empty_input() {
        assert_eq!(
            math_to_speech("   ", A11yLanguage::Vietnamese),
            "Chưa có phương trình để đọc."
        );
        assert_eq!(
            math_to_speech("", A11yLanguage::English),
            "No equation to read."
        );
    }

    #[test]
    fn batch_output_docx_path_appends_omml_suffix_next_to_source() {
        use std::path::Path;

        assert_eq!(
            super::output_docx_path(Path::new("/tmp/docs/de_thi.docx")),
            std::path::PathBuf::from("/tmp/docs/de_thi_omml.docx")
        );
        assert_eq!(
            super::output_docx_path(Path::new("sample.docx")),
            std::path::PathBuf::from("sample_omml.docx")
        );
        assert!(super::is_docx_path(Path::new("Test.DOCX")));
        assert!(!super::is_docx_path(Path::new("Test.pdf")));
    }

    #[test]
    fn batch_output_docx_path_supports_reverse_latex_suffix() {
        use std::path::Path;

        assert_eq!(
            super::output_docx_path_for(Path::new("/tmp/docs/de_thi.docx"), false),
            std::path::PathBuf::from("/tmp/docs/de_thi_omml.docx")
        );
        assert_eq!(
            super::output_docx_path_for(Path::new("/tmp/docs/de_thi.docx"), true),
            std::path::PathBuf::from("/tmp/docs/de_thi_latex.docx")
        );
        assert_eq!(
            super::output_docx_path_for(Path::new("sample.docx"), true),
            std::path::PathBuf::from("sample_latex.docx")
        );
    }

    #[test]
    fn batch_convert_state_tracks_dollar_latex_and_reverse_omml_eligibility() {
        let mut state = super::BatchConvertState::default();
        assert!(state.convert_dollar_latex);
        assert!(!state.reverse_omml_to_latex);
        assert_eq!(state.total_count(), 0);
        assert!(!state.can_convert());

        // Document with only $...$ LaTeX equations.
        state.dollar_latex_count = 3;
        assert_eq!(state.total_count(), 3);
        assert_eq!(state.eligible_count(), 3);
        assert!(state.can_convert());
        assert!(!state.is_empty_state());

        state.convert_dollar_latex = false;
        assert_eq!(state.eligible_count(), 0);
        assert!(!state.can_convert());

        // Document with only native Word OMML equations.
        state.dollar_latex_count = 0;
        state.omml_count = 4;
        assert_eq!(state.total_count(), 4);
        assert!(!state.is_empty_state());
        assert_eq!(state.eligible_count(), 0);
        assert!(!state.can_convert());

        state.reverse_omml_to_latex = true;
        assert_eq!(state.eligible_count(), 4);
        assert!(state.can_convert());
        assert!(!state.has_forward_items());
    }

    #[test]
    fn batch_convert_item_formats_dollar_latex_kind_in_both_locales() {
        use openmath_adapter_omml::docx_converter::LegacyEquationKind;

        let item = super::BatchConvertItem {
            index: 0,
            location_hint: "P2".to_owned(),
            kind: LegacyEquationKind::DollarLatex,
            status: super::BatchItemStatus::Pending,
        };
        let en = crate::i18n::tr_for(crate::i18n::Locale::En);
        let vi = crate::i18n::tr_for(crate::i18n::Locale::Vi);
        assert_eq!(item.kind_label(en), "LaTeX");
        assert_eq!(item.kind_label(vi), "LaTeX");
        assert_eq!(item.format_location(en), "P2 (LaTeX)");
    }
}
