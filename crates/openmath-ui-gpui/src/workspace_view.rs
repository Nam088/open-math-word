use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

mod actions;
mod chemistry;
mod chrome;
mod doc_tabs;
mod editor;
mod live_editor;

use gpui_kit::component::input::{EditorState, InputEvent, InputState, TextareaState};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{h_flex, h_resizable, resizable_panel, v_flex, v_resizable};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use openmath_app::{AppError, AppServices};
use openmath_domain::{
    AppPreferences, CopyFormat, DelimiterKind, DomainError, ExportOptions, GraphicPayload,
    HistoryEntry, InsertMode, MathFontChoice, MathNode, OfficeContext, OfficeTarget, Snippet,
    SymbolCategory,
};

use crate::design::{Design, ThemeMode};
use crate::graph_eval::{GraphCurve, GraphState, export_graph_svg_for};
use crate::graph_exam::export_graph_exam_svg;
use crate::graph_view::{export_graph_svg_with_options_for, render_graph_view};
use crate::i18n::{Locale, Messages, current_locale, fmt as tr_fmt, set_locale, tr, tr_for};
use crate::latex_assist::{apply_template_to_text, wrap_selection};
use crate::latex_editor::{
    CommandSuggestion, LatexHighlighter, apply_command_completion, extract_command_prefix,
    suggest_latex_commands,
};
use crate::narrow_view::render_narrow_workspace;
use crate::palette_view::{
    MatrixBracketStyle, MatrixSize, PaletteHandlers, RibbonTab, render_symbol_palette,
};
use crate::preview_view::{
    PreviewData, PreviewHandlers, PreviewTab, brace_repair_candidate, render_preview_panel,
};
use crate::snippets_view::{SidebarHandlers, SidebarPreviews, SidebarTab, render_sidebar_panel};
use crate::text_util::auto_snippet_title;
use crate::tool_dialogs::{
    ActiveDialog, OcrState, SaveDialogState, ShortcutsState, WelcomePrefs, render_active_dialog,
};
use crate::tool_panes::{
    A11yState, BatchConvertState, NumberingState, RightPaneMode, render_tool_pane,
};
use crate::variation_table_view::{
    VariationTableMode, VariationTableState, export_variation_table_svg_for,
    export_variation_table_svg_with_options_for, render_variation_table_view,
    variation_table_svg_dimensions, variation_table_to_latex_for,
};
use crate::visual_editor::{
    VisualCursor, VisualHistory, VisualSnapshot, cursor_breadcrumbs_for, ensure_root_row,
    insert_delimiter, insert_node_wrapping_selection, insert_script, is_inside_matrix,
    normalize_cursor, normalize_editable_ast, resolve_builtin_command,
};

#[allow(unused_imports)]
pub(crate) use crate::visual_editor::{EditorAlign, InlineCommandState};
pub(crate) use actions::ExportFormat;

// A short, familiar starter (the quadratic formula) instead of the dense showcase formula.
const INITIAL_LATEX: &str = r"x = \frac{-b \pm \sqrt{b^{2} - 4ac}}{2a}";
const DEFAULT_ZOOM: u16 = 125;
const SHORTCUT_MODIFIER: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl"
};
const HISTORY_LIMIT: usize = 30;
const RECENT_SYMBOLS_LIMIT: usize = 12;

const INSERT_SHORTCUT_HINT: &str = if cfg!(target_os = "macos") {
    "⌘+Enter"
} else {
    "Ctrl+Enter"
};

pub(crate) const fn target_label(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Word",
        OfficeTarget::PowerPoint => "PowerPoint",
    }
}

pub(crate) fn target_label_for(target: OfficeTarget, m: &'static Messages) -> &'static str {
    match target {
        OfficeTarget::Word => m.common.word.as_str(),
        OfficeTarget::PowerPoint => m.common.powerpoint.as_str(),
    }
}

fn delimiter_kinds_from_latex(left: &str, right: &str) -> Option<(DelimiterKind, DelimiterKind)> {
    let l = left.trim();
    let r = right.trim();
    if l.contains('(') && r.contains(')') {
        Some((DelimiterKind::ParenOpen, DelimiterKind::ParenClose))
    } else if l.contains('[') && r.contains(']') {
        Some((DelimiterKind::BracketOpen, DelimiterKind::BracketClose))
    } else if l.contains('|') && r.contains('|') {
        Some((DelimiterKind::Pipe, DelimiterKind::Pipe))
    } else if l.contains("\\{") && r.contains("\\}") {
        Some((DelimiterKind::BraceOpen, DelimiterKind::BraceClose))
    } else if l.contains("\\langle") && r.contains("\\rangle") {
        Some((DelimiterKind::AngleOpen, DelimiterKind::AngleClose))
    } else {
        None
    }
}

fn resolve_default_export_dir(last_dir: Option<&Path>, home_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = last_dir
        && dir.is_dir()
    {
        return dir.to_path_buf();
    }
    if let Some(home) = home_dir {
        let desktop = home.join("Desktop");
        if desktop.is_dir() {
            return desktop;
        }
        return home.to_path_buf();
    }
    PathBuf::from(".")
}

fn suggested_export_filename(is_graph: bool, format: ExportFormat, ts: u64) -> String {
    let prefix = if is_graph && format.is_visual_or_vector() {
        "openmath-graph"
    } else {
        "openmath-equation"
    };
    format!("{prefix}-{ts}.{}", format.ext())
}

fn suggested_tab_export_filename(tab: PreviewTab, format: ExportFormat, ts: u64) -> String {
    if tab == PreviewTab::VariationTable && format.is_visual_or_vector() {
        return format!("openmath-table-{ts}.{}", format.ext());
    }
    suggested_export_filename(tab == PreviewTab::Graph, format, ts)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GraphicKind {
    Graph,
    VariationTable,
}

fn export_visual_svg_to_file(
    svg: &str,
    format: ExportFormat,
    export_path: &Path,
) -> Result<usize, AppError> {
    match format {
        ExportFormat::Svg => std::fs::write(export_path, svg.as_bytes())
            .map(|()| svg.len())
            .map_err(|e| AppError::StorageError(format!("Không thể lưu tệp SVG: {e}"))),
        ExportFormat::Png | ExportFormat::PngTransparent => {
            openmath_adapter_omml::svg_to_png_bytes(svg, 300).and_then(|bytes| {
                std::fs::write(export_path, &bytes)
                    .map(|()| bytes.len())
                    .map_err(|e| AppError::StorageError(format!("Không thể lưu tệp PNG: {e}")))
            })
        }
        ExportFormat::Pdf => openmath_adapter_omml::svg_to_pdf_bytes(svg, 300).and_then(|bytes| {
            std::fs::write(export_path, &bytes)
                .map(|()| bytes.len())
                .map_err(|e| AppError::StorageError(format!("Không thể lưu tệp PDF: {e}")))
        }),
        ExportFormat::Latex | ExportFormat::MathMl | ExportFormat::Omml => {
            unreachable!()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EditorVAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusLevel {
    Ready,
    Busy,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum OfficeProbeState {
    Unknown,
    Probing,
    Ready(OfficeContext),
}

/// Main `GPUI` studio window for 2D live equation editing, graphing, tables, tools, and Office insertion.
#[allow(dead_code, clippy::struct_excessive_bools)]
pub(crate) struct EquationWorkspace {
    pub(crate) services: Arc<AppServices>,
    pub(crate) editor: Entity<EditorState>,
    pub(crate) workspace_focus: FocusHandle,
    pub(crate) symbol_search_input: Entity<InputState>,
    pub(crate) snippet_title_input: Entity<InputState>,
    pub(crate) snippet_search_input: Entity<InputState>,
    pub(crate) sidebar_previews: SidebarPreviews,
    pub(crate) history_search_input: Entity<InputState>,
    pub(crate) graph_expr_input: Entity<InputState>,
    pub(crate) graph_xmin_input: Entity<InputState>,
    pub(crate) graph_xmax_input: Entity<InputState>,
    pub(crate) graph_ymin_input: Entity<InputState>,
    pub(crate) graph_ymax_input: Entity<InputState>,
    pub(crate) table_expr_input: Entity<InputState>,
    /// Hand typed rows of the variation table, used while auto compute is off.
    pub(crate) table_manual_input: Entity<TextareaState>,
    pub(crate) save_dialog_title_input: Entity<InputState>,
    pub(crate) shortcuts_search_input: Entity<InputState>,
    pub(crate) ocr_latex_input: Entity<InputState>,
    pub(crate) a11y_alt_input: Entity<InputState>,
    pub(crate) batch_path_input: Entity<InputState>,
    pub(crate) visual_focus: FocusHandle,
    pub(crate) visual_cursor: VisualCursor,
    pub(crate) visual_anchor: Option<VisualCursor>,
    pub(crate) visual_history: VisualHistory,
    /// Open equations, one per tab; the active one is the editor's content.
    pub(crate) doc_tabs: Vec<doc_tabs::DocTab>,
    pub(crate) active_doc: usize,
    /// Last number handed to a new tab title.
    pub(crate) doc_counter: usize,
    pub(crate) inline_command: Option<InlineCommandState>,
    visual_drag: Option<live_editor::VisualDrag>,
    chemistry_edit: Option<chemistry::ChemistryEdit>,
    pub(crate) last_edit_was_visual: bool,
    pub(crate) theme_mode: ThemeMode,
    applied_locale: Locale,
    pub(crate) active_ribbon_tab: RibbonTab,
    pub(crate) matrix_bracket_style: MatrixBracketStyle,
    pub(crate) matrix_size: MatrixSize,
    pub(crate) ribbon_collapsed: bool,
    pub(crate) sidebar_visible: bool,
    pub(crate) latex_collapsed: bool,
    pub(crate) sidebar_tab: SidebarTab,
    pub(crate) right_pane: RightPaneMode,
    pub(crate) active_dialog: ActiveDialog,
    /// Circuit diagram editor shown in the circuit dialog.
    pub(crate) circuit_editor: Entity<crate::circuit_editor::CircuitEditor>,
    pub(crate) narrow_latex_expanded: bool,
    pub(crate) office_target: OfficeTarget,
    pub(crate) office_probe: OfficeProbeState,
    pub(crate) insert_mode: InsertMode,
    pub(crate) copy_format: CopyFormat,
    pub(crate) export_format: ExportFormat,
    pub(crate) last_export_dir: Option<PathBuf>,
    pub(crate) last_exported_path: Option<PathBuf>,
    pub(crate) math_font: MathFontChoice,
    pub(crate) preview_tab: PreviewTab,
    pub(crate) preview_zoom_percent: u16,
    pub(crate) editor_align: EditorAlign,
    pub(crate) editor_valign: EditorVAlign,
    pub(crate) show_eq_number: bool,
    pub(crate) vertical_rail_visible: bool,
    pub(crate) preview_ast: Option<MathNode>,
    requested_latex: Option<String>,
    pub(crate) preview_pending: bool,
    visual_latex: Option<String>,
    pub(crate) preview_error: Option<SharedString>,
    pub(crate) preview_error_dismissed: bool,
    pub(crate) preview_repair_latex: Option<String>,
    pub(crate) preview_unicode: SharedString,
    pub(crate) preview_omml: SharedString,
    pub(crate) preview_mathml: SharedString,
    pub(crate) preview_elapsed_micros: u64,
    pub(crate) status_message: SharedString,
    pub(crate) status_level: StatusLevel,
    pub(crate) office_insert_notice: Option<OfficeTarget>,
    pub(crate) offline_mode: bool,
    pub(crate) export_error: Option<SharedString>,
    pub(crate) library_loading: bool,
    pub(crate) recent_symbols: Vec<(String, String)>,
    pub(crate) suggestions: Vec<CommandSuggestion>,
    suggestion_prefix: Option<String>,
    pub(crate) recent_history: Vec<HistoryEntry>,
    pub(crate) snippets: Vec<Snippet>,
    pub(crate) graph_state: GraphState,
    pub(crate) variation_table_state: VariationTableState,
    pub(crate) batch_convert_state: BatchConvertState,
    pub(crate) numbering_state: NumberingState,
    pub(crate) a11y_state: A11yState,
    pub(crate) ocr_state: OcrState,
    pub(crate) save_dialog_state: SaveDialogState,
    pub(crate) welcome_prefs: WelcomePrefs,
    pub(crate) shortcuts_state: ShortcutsState,
    render_generation: Arc<AtomicU64>,
    _subscriptions: Vec<Subscription>,
}

fn build_latex_editor(
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> Entity<EditorState> {
    cx.new(|cx| {
        let mut state = EditorState::new(window, cx)
            .language("latex")
            .line_number(true)
            .soft_wrap(true)
            .auto_close(true)
            .placeholder(placeholder)
            // `OPENMATH_UI_LATEX` (screenshot review only) starts with that formula instead.
            .default_value(
                std::env::var("OPENMATH_UI_LATEX").unwrap_or_else(|_| INITIAL_LATEX.to_owned()),
            );
        configure_latex_highlighter(&mut state, cx);
        state
    })
}

fn new_input_with_value(
    placeholder: &'static str,
    value: &str,
    window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> Entity<InputState> {
    let initial = value.to_owned();
    cx.new(|cx| {
        let mut state = InputState::new(window, cx).placeholder(placeholder);
        if !initial.is_empty() {
            state.set_value(initial, window, cx);
        }
        state
    })
}

pub(crate) fn configure_latex_highlighter(state: &mut EditorState, cx: &mut Context<EditorState>) {
    let design = Design::get(cx);
    state.set_highlighter_factory(
        Rc::new(move |_| Some(Box::new(LatexHighlighter::new(design)))),
        cx,
    );
}

impl EquationWorkspace {
    #[allow(clippy::too_many_lines)]
    pub(crate) fn new(
        services: Arc<AppServices>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prefs = services.load_preferences().unwrap_or_default();
        services.set_office_font(prefs.math_font);
        let restored_locale = Locale::from_code(&prefs.locale).unwrap_or(Locale::Vi);
        set_locale(restored_locale, cx);
        let applied_locale = current_locale(cx);
        let m = tr_for(applied_locale);
        let theme_mode = match prefs.theme_mode.trim().to_ascii_lowercase().as_str() {
            "dark" => ThemeMode::Dark,
            "hc" | "high_contrast" | "highcontrast" => ThemeMode::HighContrast,
            _ => ThemeMode::Light,
        };
        Design::apply_mode(theme_mode, Some(window), cx);
        let editor_align = match prefs.editor_align.trim().to_ascii_lowercase().as_str() {
            "center" => EditorAlign::Center,
            "right" => EditorAlign::Right,
            _ => EditorAlign::Left,
        };
        let editor_valign = match prefs.editor_valign.trim().to_ascii_lowercase().as_str() {
            "middle" => EditorVAlign::Middle,
            "bottom" => EditorVAlign::Bottom,
            _ => EditorVAlign::Top,
        };
        let editor = build_latex_editor(m.editor.placeholder.as_str(), window, cx);
        // `OPENMATH_UI_GRAPH=<example index>` (screenshot review only) opens the Graph tab
        // with that example loaded.
        let review_graph: Option<usize> = std::env::var("OPENMATH_UI_GRAPH")
            .ok()
            .and_then(|v| v.parse().ok());
        let review_graph_expr = std::env::var("OPENMATH_UI_GRAPH_EXPR")
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty());
        let review_table = std::env::var("OPENMATH_UI_TABLE")
            .is_ok_and(|v| !v.trim().is_empty() && v.trim() != "0");
        let review_circuit: Option<usize> = std::env::var("OPENMATH_UI_CIRCUIT")
            .ok()
            .and_then(|v| v.parse().ok());
        let circuit_editor = cx.new(|cx| {
            crate::circuit_editor::CircuitEditor::new(review_circuit.unwrap_or(0), window, cx)
        });
        let circuit_sub = cx.subscribe(&circuit_editor, |this, _, event, cx| match event {
            crate::circuit_editor::CircuitEditorEvent::Copied => {
                this.status_level = StatusLevel::Ready;
                this.status_message = tr(cx).dialogs.circuit_copied.as_str().into();
                this.close_dialog(cx);
            }
        });
        let mut graph_state = GraphState::default();
        if let Some(example) = review_graph.and_then(|i| crate::graph_eval::GRAPH_EXAMPLES.get(i)) {
            graph_state.apply_example(example);
        }
        if let Some(expr) = review_graph_expr.as_deref() {
            graph_state.curves = vec![GraphCurve {
                id: 1,
                label: "f(x)".to_owned(),
                expr: expr.to_owned(),
                visible: true,
                dashed: false,
            }];
            graph_state.selected_idx = 0;
            graph_state.next_curve_id = 2;
            graph_state.sync_parameters(applied_locale);
        }
        let open_review_graph = review_graph.is_some() || review_graph_expr.is_some();
        let mut variation_table_state = VariationTableState::default();
        // `OPENMATH_UI_TABLE=manual` (screenshot review only) opens the hand typed table.
        if std::env::var("OPENMATH_UI_TABLE").is_ok_and(|v| v.trim() == "manual") {
            variation_table_state.auto_compute = false;
            variation_table_state.manual_spec =
                "x: −∞; −1; 3; +∞\ny′: +; 0; −; 0; +\ny: −∞; 2m − 1; −7/2; +∞".to_owned();
        }
        let ocr_state = OcrState::default();

        let symbol_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.ribbon.search_placeholder.as_str())
        });
        let snippet_title_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.snippets.save_title_placeholder.as_str())
        });
        let snippet_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.snippets.search_templates.as_str())
        });
        let history_search_input = cx
            .new(|cx| InputState::new(window, cx).placeholder(m.snippets.search_history.as_str()));

        let initial_graph_expr = graph_state
            .curves
            .get(graph_state.selected_idx)
            .map_or("", |curve| curve.expr.as_str());
        let graph_expr_input = new_input_with_value(
            m.graph.expr_placeholder.as_str(),
            initial_graph_expr,
            window,
            cx,
        );
        let graph_xmin_input =
            new_input_with_value(m.graph.xmin_label.as_str(), &graph_state.x_min, window, cx);
        let graph_xmax_input =
            new_input_with_value(m.graph.xmax_label.as_str(), &graph_state.x_max, window, cx);
        let graph_ymin_input =
            new_input_with_value(m.graph.ymin_label.as_str(), &graph_state.y_min, window, cx);
        let graph_ymax_input =
            new_input_with_value(m.graph.ymax_label.as_str(), &graph_state.y_max, window, cx);
        let table_expr_input = new_input_with_value(
            m.table.expr_placeholder.as_str(),
            &variation_table_state.expr,
            window,
            cx,
        );
        let table_manual_input = cx.new(|cx| {
            let mut state = TextareaState::new(window, cx).auto_grow(4, 10);
            state.set_value(variation_table_state.manual_spec.clone(), window, cx);
            state
        });
        let save_dialog_title_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.dialogs.save_name_placeholder.as_str())
        });
        let shortcuts_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.dialogs.shortcuts_search_placeholder.as_str())
        });
        let ocr_latex_input = new_input_with_value(
            m.dialogs.ocr_latex_placeholder.as_str(),
            &ocr_state.recognized_latex,
            window,
            cx,
        );
        let a11y_alt_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.tools.a11y_alt_placeholder.as_str())
        });
        let batch_path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(m.tools.convert_path_placeholder.as_str())
        });

        let editor_sub = cx.subscribe_in(&editor, window, |this, _, event, _, cx| match event {
            InputEvent::Change => this.refresh_preview(cx),
            InputEvent::PressEnter {
                secondary: true, ..
            } => this.trigger_primary_insert(cx),
            InputEvent::Focus => {
                this.last_edit_was_visual = false;
                this.visual_anchor = None;
                this.inline_command = None;
                this.visual_history.clear_autocorrect();
                cx.notify();
            }
            InputEvent::PressEnter { .. } | InputEvent::Blur => {}
        });
        let editor_cursor_sub = cx.observe_in(&editor, window, |this, _, _, cx| {
            this.refresh_suggestions(cx);
        });
        let keyboard_sub = Self::watch_editor_shortcuts(window, cx);

        let symbol_search_sub =
            cx.subscribe_in(&symbol_search_input, window, |_, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });

        let snippet_sub = cx.subscribe_in(
            &snippet_title_input,
            window,
            |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.save_current_snippet(window, cx);
                }
            },
        );

        let snippet_search_sub =
            cx.subscribe_in(&snippet_search_input, window, |_, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            });

        let history_search_sub =
            cx.subscribe_in(&history_search_input, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refresh_history(cx);
                }
            });

        let graph_expr_sub =
            cx.subscribe_in(&graph_expr_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let next = state.read(cx).value().to_string();
                    if let Some(curve) = this
                        .graph_state
                        .curves
                        .get_mut(this.graph_state.selected_idx)
                    {
                        curve.expr = next;
                    }
                    this.graph_state.sync_parameters(current_locale(cx));
                    cx.notify();
                }
            });
        let graph_xmin_sub =
            cx.subscribe_in(&graph_xmin_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.graph_state.x_min = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let graph_xmax_sub =
            cx.subscribe_in(&graph_xmax_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.graph_state.x_max = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let graph_ymin_sub =
            cx.subscribe_in(&graph_ymin_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.graph_state.y_min = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let graph_ymax_sub =
            cx.subscribe_in(&graph_ymax_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.graph_state.y_max = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let table_expr_sub =
            cx.subscribe_in(&table_expr_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.variation_table_state.expr = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let table_manual_sub =
            cx.subscribe_in(&table_manual_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.variation_table_state.manual_spec = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let save_dialog_sub = cx.subscribe_in(
            &save_dialog_title_input,
            window,
            |this, state, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let title = state.read(cx).value().to_string();
                    this.save_current_snippet_with_title(&title, window, cx);
                    this.close_dialog(cx);
                }
            },
        );
        let shortcuts_search_sub = cx.subscribe_in(
            &shortcuts_search_input,
            window,
            |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.shortcuts_state.filter = state.read(cx).value().to_string();
                    cx.notify();
                }
            },
        );
        let ocr_latex_sub =
            cx.subscribe_in(&ocr_latex_input, window, |this, state, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.ocr_state.recognized_latex = state.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let a11y_alt_sub = cx.subscribe_in(&a11y_alt_input, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                let text = state.read(cx).value().to_string();
                this.a11y_state.custom_alt_text = if text.trim().is_empty() {
                    None
                } else {
                    Some(text)
                };
                cx.notify();
            }
        });
        let batch_path_sub =
            cx.subscribe_in(
                &batch_path_input,
                window,
                |this, _, event, _, cx| match event {
                    InputEvent::PressEnter { .. } => this.scan_batch_docx_from_input(cx),
                    InputEvent::Change
                        if this.batch_convert_state.error_message.take().is_some() =>
                    {
                        cx.notify();
                    }
                    _ => {}
                },
            );

        let _ = services.seed_starter_snippets_if_empty();
        let recent_history = services
            .list_recent_history(HISTORY_LIMIT)
            .unwrap_or_default();
        let snippets = services.list_snippets().unwrap_or_default();

        let workspace_focus = cx.focus_handle();
        let visual_focus = cx.focus_handle();
        visual_focus.focus(window, cx);
        let mut workspace = Self {
            services,
            editor,
            workspace_focus,
            symbol_search_input,
            snippet_title_input,
            snippet_search_input,
            sidebar_previews: SidebarPreviews::default(),
            history_search_input,
            graph_expr_input,
            graph_xmin_input,
            graph_xmax_input,
            graph_ymin_input,
            graph_ymax_input,
            table_expr_input,
            table_manual_input,
            save_dialog_title_input,
            shortcuts_search_input,
            ocr_latex_input,
            a11y_alt_input,
            batch_path_input,
            visual_focus,
            visual_cursor: VisualCursor::default(),
            visual_anchor: None,
            visual_history: VisualHistory::default(),
            doc_tabs: vec![doc_tabs::DocTab::first()],
            active_doc: 0,
            doc_counter: 1,
            inline_command: None,
            visual_drag: None,
            chemistry_edit: None,
            last_edit_was_visual: true,
            theme_mode,
            applied_locale,
            active_ribbon_tab: RibbonTab::from_review_env()
                .unwrap_or(RibbonTab::Category(SymbolCategory::Basic)),
            matrix_bracket_style: MatrixBracketStyle::Brackets,
            matrix_size: MatrixSize::DEFAULT,
            ribbon_collapsed: false,
            sidebar_visible: true,
            latex_collapsed: false,
            sidebar_tab: SidebarTab::Snippets,
            right_pane: RightPaneMode::Snippets,
            // `OPENMATH_UI_CIRCUIT=<template index>` (screenshot review only) opens the circuit
            // dialog on that template.
            active_dialog: if review_circuit.is_some() {
                ActiveDialog::Circuit
            } else {
                ActiveDialog::None
            },
            circuit_editor,
            narrow_latex_expanded: false,
            office_target: prefs.office_target,
            office_probe: OfficeProbeState::Unknown,
            insert_mode: InsertMode::Display,
            copy_format: CopyFormat::Omml,
            export_format: ExportFormat::Svg,
            last_export_dir: None,
            last_exported_path: None,
            math_font: prefs.math_font,
            preview_tab: if open_review_graph {
                PreviewTab::Graph
            } else if review_table {
                PreviewTab::VariationTable
            } else {
                PreviewTab::Visual
            },
            preview_zoom_percent: DEFAULT_ZOOM,
            editor_align,
            editor_valign,
            show_eq_number: prefs.show_eq_number,
            vertical_rail_visible: prefs.vertical_rail_visible,
            preview_ast: None,
            requested_latex: None,
            preview_pending: false,
            visual_latex: None,
            preview_error: None,
            preview_error_dismissed: false,
            preview_repair_latex: None,
            preview_unicode: SharedString::default(),
            preview_omml: SharedString::default(),
            preview_mathml: SharedString::default(),
            preview_elapsed_micros: 0,
            status_message: m.status.ready.as_str().into(),
            status_level: StatusLevel::Ready,
            office_insert_notice: None,
            offline_mode: false,
            export_error: None,
            library_loading: false,
            recent_symbols: Vec::new(),
            suggestions: Vec::new(),
            suggestion_prefix: None,
            recent_history,
            snippets,
            graph_state,
            variation_table_state,
            batch_convert_state: BatchConvertState::default(),
            numbering_state: NumberingState::default(),
            a11y_state: A11yState::default(),
            ocr_state,
            save_dialog_state: SaveDialogState::default(),
            welcome_prefs: WelcomePrefs::default(),
            shortcuts_state: ShortcutsState::default(),
            render_generation: Arc::new(AtomicU64::new(0)),
            _subscriptions: vec![
                circuit_sub,
                editor_sub,
                editor_cursor_sub,
                keyboard_sub,
                symbol_search_sub,
                snippet_sub,
                snippet_search_sub,
                history_search_sub,
                graph_expr_sub,
                graph_xmin_sub,
                graph_xmax_sub,
                graph_ymin_sub,
                graph_ymax_sub,
                table_expr_sub,
                table_manual_sub,
                save_dialog_sub,
                shortcuts_search_sub,
                ocr_latex_sub,
                a11y_alt_sub,
                batch_path_sub,
            ],
        };
        workspace.refresh_preview(cx);
        workspace.refresh_office_status(cx);
        workspace
    }

    pub(crate) fn current_latex(&self, cx: &Context<Self>) -> String {
        self.editor.read(cx).value().to_string()
    }

    pub(crate) fn current_preferences(&self, cx: &App) -> AppPreferences {
        AppPreferences {
            locale: current_locale(cx).code().to_string(),
            theme_mode: match self.theme_mode {
                ThemeMode::Light => "light",
                ThemeMode::Dark => "dark",
                ThemeMode::HighContrast => "hc",
            }
            .to_string(),
            math_font: self.math_font,
            editor_align: match self.editor_align {
                EditorAlign::Left => "left",
                EditorAlign::Center => "center",
                EditorAlign::Right => "right",
            }
            .to_string(),
            editor_valign: match self.editor_valign {
                EditorVAlign::Top => "top",
                EditorVAlign::Middle => "middle",
                EditorVAlign::Bottom => "bottom",
            }
            .to_string(),
            show_eq_number: self.show_eq_number,
            vertical_rail_visible: self.vertical_rail_visible,
            office_target: self.office_target,
        }
    }

    pub(crate) fn persist_preferences(&self, cx: &App) {
        let prefs = self.current_preferences(cx);
        let _ = self.services.save_preferences(&prefs);
    }

    pub(crate) fn set_theme_mode(
        &mut self,
        mode: ThemeMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.theme_mode = mode;
        Design::apply_mode(mode, Some(window), cx);
        self.editor.update(cx, configure_latex_highlighter);
        self.persist_preferences(cx);
        cx.notify();
    }

    pub(crate) fn cycle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = Design::current_mode(cx).next();
        self.set_theme_mode(next, window, cx);
    }

    pub(crate) fn refresh_locale_placeholders(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = current_locale(cx);
        let prev_ready = tr_for(self.applied_locale).status.ready.as_str();
        let m = tr_for(locale);
        self.applied_locale = locale;

        if self.status_level == StatusLevel::Ready && self.status_message.as_ref() == prev_ready {
            self.status_message = m.status.ready.as_str().into();
        }

        self.editor.update(cx, |state, cx| {
            state.set_placeholder(m.editor.placeholder.as_str(), window, cx);
        });
        self.symbol_search_input.update(cx, |state, cx| {
            state.set_placeholder(m.ribbon.search_placeholder.as_str(), window, cx);
        });
        self.snippet_title_input.update(cx, |state, cx| {
            state.set_placeholder(m.snippets.save_title_placeholder.as_str(), window, cx);
        });
        self.snippet_search_input.update(cx, |state, cx| {
            state.set_placeholder(m.snippets.search_templates.as_str(), window, cx);
        });
        self.history_search_input.update(cx, |state, cx| {
            state.set_placeholder(m.snippets.search_history.as_str(), window, cx);
        });
        self.graph_expr_input.update(cx, |state, cx| {
            state.set_placeholder(m.graph.expr_placeholder.as_str(), window, cx);
        });
        self.graph_xmin_input.update(cx, |state, cx| {
            state.set_placeholder(m.graph.xmin_label.as_str(), window, cx);
        });
        self.graph_xmax_input.update(cx, |state, cx| {
            state.set_placeholder(m.graph.xmax_label.as_str(), window, cx);
        });
        self.graph_ymin_input.update(cx, |state, cx| {
            state.set_placeholder(m.graph.ymin_label.as_str(), window, cx);
        });
        self.graph_ymax_input.update(cx, |state, cx| {
            state.set_placeholder(m.graph.ymax_label.as_str(), window, cx);
        });
        self.table_expr_input.update(cx, |state, cx| {
            state.set_placeholder(m.table.expr_placeholder.as_str(), window, cx);
        });
        self.save_dialog_title_input.update(cx, |state, cx| {
            state.set_placeholder(m.dialogs.save_name_placeholder.as_str(), window, cx);
        });
        self.shortcuts_search_input.update(cx, |state, cx| {
            state.set_placeholder(m.dialogs.shortcuts_search_placeholder.as_str(), window, cx);
        });
        self.ocr_latex_input.update(cx, |state, cx| {
            state.set_placeholder(m.dialogs.ocr_latex_placeholder.as_str(), window, cx);
        });
        self.a11y_alt_input.update(cx, |state, cx| {
            state.set_placeholder(m.tools.a11y_alt_placeholder.as_str(), window, cx);
        });
        self.batch_path_input.update(cx, |state, cx| {
            state.set_placeholder(m.tools.convert_path_placeholder.as_str(), window, cx);
        });
        self.persist_preferences(cx);
    }

    pub(crate) fn select_preview_tab(
        &mut self,
        tab: PreviewTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if tab != PreviewTab::Visual {
            self.inline_command = None;
            if self.visual_focus.is_focused(window) {
                self.workspace_focus.focus(window, cx);
            }
        }
        self.preview_tab = tab;
        cx.notify();
    }

    pub(crate) fn toggle_graph_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if self.preview_tab == PreviewTab::Graph {
            PreviewTab::Visual
        } else {
            PreviewTab::Graph
        };
        self.select_preview_tab(next, window, cx);
    }

    pub(crate) fn open_variation_table(
        &mut self,
        mode: VariationTableMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.variation_table_state.mode = mode;
        self.select_preview_tab(PreviewTab::VariationTable, window, cx);
    }

    pub(crate) fn open_right_pane(&mut self, pane: RightPaneMode, cx: &mut Context<Self>) {
        self.right_pane = pane;
        self.sidebar_visible = true;
        match pane {
            RightPaneMode::Snippets => self.sidebar_tab = SidebarTab::Snippets,
            RightPaneMode::History => self.sidebar_tab = SidebarTab::History,
            RightPaneMode::Convert | RightPaneMode::Numbers | RightPaneMode::A11y => {}
        }
        cx.notify();
    }

    pub(crate) fn close_tool_pane(&mut self, cx: &mut Context<Self>) {
        self.right_pane = RightPaneMode::Snippets;
        self.sidebar_tab = SidebarTab::Snippets;
        cx.notify();
    }

    pub(crate) fn open_dialog(
        &mut self,
        dialog: ActiveDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_dialog = dialog;
        match dialog {
            ActiveDialog::SaveTemplate => {
                let raw = self.current_latex(cx);
                let suggested = auto_snippet_title(&raw);
                self.save_dialog_title_input.update(cx, |state, cx| {
                    state.set_value(suggested, window, cx);
                    state.focus(window, cx);
                });
            }
            ActiveDialog::Shortcuts => {
                self.shortcuts_state.filter.clear();
                self.shortcuts_search_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                    state.focus(window, cx);
                });
            }
            ActiveDialog::Ocr { .. } => {
                let latex = self.ocr_state.recognized_latex.clone();
                self.ocr_latex_input.update(cx, |state, cx| {
                    state.set_value(latex, window, cx);
                });
            }
            ActiveDialog::None | ActiveDialog::Welcome | ActiveDialog::Circuit => {}
        }
        cx.notify();
    }

    pub(crate) fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.active_dialog = ActiveDialog::None;
        cx.notify();
    }

    #[allow(dead_code)]
    pub(crate) fn set_status(
        &mut self,
        level: StatusLevel,
        message: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.status_level = level;
        self.status_message = message.into();
        cx.notify();
    }

    #[allow(dead_code)]
    pub(crate) fn sync_graph_inputs_from_state(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.graph_state.sync_parameters(current_locale(cx));
        let expr = self
            .graph_state
            .curves
            .get(self.graph_state.selected_idx)
            .map_or_else(String::new, |curve| curve.expr.clone());
        let x_min = self.graph_state.x_min.clone();
        let x_max = self.graph_state.x_max.clone();
        let y_min = self.graph_state.y_min.clone();
        let y_max = self.graph_state.y_max.clone();

        self.graph_expr_input
            .update(cx, |state, cx| state.set_value(expr, window, cx));
        self.graph_xmin_input
            .update(cx, |state, cx| state.set_value(x_min, window, cx));
        self.graph_xmax_input
            .update(cx, |state, cx| state.set_value(x_max, window, cx));
        self.graph_ymin_input
            .update(cx, |state, cx| state.set_value(y_min, window, cx));
        self.graph_ymax_input
            .update(cx, |state, cx| state.set_value(y_max, window, cx));
        cx.notify();
    }

    fn refresh_suggestions(&mut self, cx: &mut Context<Self>) {
        let state = self.editor.read(cx);
        let text = state.value();
        let prefix = state
            .selected_range()
            .is_empty()
            .then(|| extract_command_prefix(&text, state.cursor()))
            .flatten()
            .map(|(_, prefix)| prefix);
        if self.suggestion_prefix.as_deref() == prefix {
            return;
        }
        self.suggestion_prefix = prefix.map(str::to_owned);
        self.suggestions = prefix.map_or_else(Vec::new, suggest_latex_commands);
        cx.notify();
    }

    fn apply_command_suggestion(
        &mut self,
        suggestion: &CommandSuggestion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.editor.read(cx);
        if !state.selected_range().is_empty() {
            return;
        }
        let Some((next, cursor)) =
            apply_command_completion(&state.value(), state.cursor(), suggestion)
        else {
            self.refresh_suggestions(cx);
            return;
        };
        self.editor.update(cx, |state, cx| {
            if state.value().as_ref() != next {
                state.replace_all(next, window, cx);
            }
            state.set_selected_range(cursor..cursor, cx);
            state.focus(window, cx);
        });
        self.refresh_suggestions(cx);
        self.refresh_preview(cx);
    }

    pub(crate) fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let raw = self.current_latex(cx);
        if self.requested_latex.as_deref() == Some(raw.as_str()) {
            return;
        }
        if self
            .chemistry_edit
            .as_ref()
            .is_some_and(|edit| !edit.is_for_source(&raw))
        {
            self.chemistry_edit = None;
        }
        self.requested_latex = Some(raw.clone());
        self.preview_pending = true;
        let from_visual_editor = self.visual_latex.as_deref() == Some(raw.as_str());
        if !from_visual_editor {
            self.visual_latex = None;
            self.visual_anchor = None;
            self.visual_drag = None;
            self.inline_command = None;
            self.visual_history.clear_autocorrect();
        }
        self.preview_error_dismissed = false;
        self.preview_repair_latex = None;
        self.office_insert_notice = None;
        let gen_id = self.render_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_ref = self.render_generation.clone();
        let job_generation = gen_ref.clone();
        let services = self.services.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let Some((result, repair_latex)) = cx
                .background_executor()
                .spawn(async move {
                    if job_generation.load(Ordering::Relaxed) != gen_id {
                        return None;
                    }
                    let result = services.build_live_preview(&raw);
                    let repair = if matches!(
                        result,
                        Err(AppError::Domain(DomainError::SyntaxError { .. }))
                    ) {
                        brace_repair_candidate(&raw)
                            .filter(|candidate| services.build_live_preview(candidate).is_ok())
                    } else {
                        None
                    };
                    Some((result, repair))
                })
                .await
            else {
                return;
            };

            if gen_ref.load(Ordering::SeqCst) != gen_id {
                return;
            }

            let _ = this.update(cx, |view, cx| {
                view.preview_pending = false;
                match result {
                    Ok(preview) => {
                        view.preview_unicode = preview.unicode_math.into();
                        view.preview_omml = preview.omath_fragment.into();
                        view.preview_mathml = preview.mathml.into();
                        // Visual edits already have the AST and a cursor path into it. Parsing
                        // their serialized LaTeX can regroup rows or remove empty slots.
                        if !from_visual_editor {
                            view.preview_ast = preview.ast.map(|mut ast| {
                                ensure_root_row(&mut ast);
                                ast
                            });
                        }
                        if let Some(ast) = &view.preview_ast {
                            normalize_cursor(ast, &mut view.visual_cursor);
                        }
                        view.preview_error = None;
                        view.preview_elapsed_micros = preview.elapsed_micros;
                    }
                    Err(AppError::Domain(DomainError::EmptyEquation)) => {
                        view.preview_unicode = SharedString::default();
                        view.preview_omml = SharedString::default();
                        view.preview_mathml = SharedString::default();
                        view.preview_ast = None;
                        view.visual_latex = None;
                        view.preview_error = None;
                        view.preview_elapsed_micros = 0;
                    }
                    Err(err) => {
                        let msg: SharedString = err.to_string().into();
                        view.preview_omml = SharedString::default();
                        view.preview_mathml = SharedString::default();
                        view.visual_latex = None;
                        view.preview_error = Some(msg);
                        view.preview_repair_latex = repair_latex;
                        view.preview_elapsed_micros = 0;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_office_status(&mut self, cx: &mut Context<Self>) {
        if self.office_probe == OfficeProbeState::Probing {
            return;
        }
        self.office_probe = OfficeProbeState::Probing;
        let target = self.office_target;
        let services = self.services.clone();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { services.check_office_status(target) })
                .await;

            let _ = this.update(cx, |view, cx| {
                if view.office_target == target {
                    view.office_probe = match result {
                        Ok(ctx) => OfficeProbeState::Ready(ctx),
                        Err(_) => OfficeProbeState::Unknown,
                    };
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_history(&mut self, cx: &mut Context<Self>) {
        let query = self.history_search_input.read(cx).value().to_string();
        self.recent_history = self
            .services
            .search_history(&query, HISTORY_LIMIT)
            .unwrap_or_default();
        cx.notify();
    }

    fn record_recent_symbol(&mut self, display: &str, template: &str) {
        if display.is_empty() || template.is_empty() {
            return;
        }
        self.recent_symbols.retain(|(_, tpl)| tpl != template);
        self.recent_symbols
            .insert(0, (display.to_string(), template.to_string()));
        self.recent_symbols.truncate(RECENT_SYMBOLS_LIMIT);
    }

    pub(crate) fn insert_symbol_template(
        &mut self,
        display: &str,
        template: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.record_recent_symbol(display, template);
        if (self.visual_focus.is_focused(window) || self.last_edit_was_visual)
            && self.preview_tab == PreviewTab::Visual
            && self.can_edit_visual(cx)
        {
            if template == "^{}" || template == "_{}" {
                self.inline_command = None;
                let is_sup = template == "^{}";
                let range = self.visual_range();
                self.apply_visual_mutation(
                    |ast, cur| insert_script(ast, cur, is_sup, range.as_ref()),
                    window,
                    cx,
                );
                self.visual_focus.focus(window, cx);
                return;
            }
            if template == r"\mathbb{}"
                && let Some(node) = resolve_builtin_command("mathbb")
            {
                self.inline_command = None;
                let range = self.visual_range();
                self.apply_visual_mutation(
                    |ast, cur| insert_node_wrapping_selection(ast, cur, range.as_ref(), node),
                    window,
                    cx,
                );
                self.visual_focus.focus(window, cx);
                return;
            }
            if let Ok(preview) = self.services.build_live_preview(template)
                && let Some(mut node) = preview.ast
            {
                self.inline_command = None;
                normalize_editable_ast(&mut node);
                let inserted = match node {
                    MathNode::Row(mut items) if items.len() == 1 => items.remove(0),
                    other => other,
                };
                let is_empty_chem =
                    matches!(&inserted, MathNode::Chemistry(expr) if expr.trim().is_empty());
                let range = self.visual_range();
                self.apply_visual_mutation(
                    |ast, cur| insert_node_wrapping_selection(ast, cur, range.as_ref(), inserted),
                    window,
                    cx,
                );
                if is_empty_chem {
                    self.maybe_open_empty_chemistry_at_cursor(window, cx);
                } else {
                    self.visual_focus.focus(window, cx);
                }
                return;
            }
        }

        self.latex_collapsed = false;
        self.editor.update(cx, |state, cx| {
            let current = state.value().to_string();
            let range = state.selected_range();
            let (next_text, cursor) = apply_template_to_text(&current, range, template);
            state.replace_all(next_text, window, cx);
            state.set_selected_range(cursor..cursor, cx);
            state.focus(window, cx);
        });
        self.refresh_preview(cx);
    }

    fn wrap_editor_selection(
        &mut self,
        left: &str,
        right: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if (self.visual_focus.is_focused(window) || self.last_edit_was_visual)
            && self.preview_tab == PreviewTab::Visual
            && self.can_edit_visual(cx)
            && let Some((left_kind, right_kind)) = delimiter_kinds_from_latex(left, right)
        {
            self.inline_command = None;
            let range = self.visual_range();
            self.apply_visual_mutation(
                |ast, cur| insert_delimiter(ast, cur, left_kind, right_kind, range.as_ref()),
                window,
                cx,
            );
            self.visual_focus.focus(window, cx);
            return;
        }

        self.latex_collapsed = false;
        self.editor.update(cx, |state, cx| {
            let current = state.value().to_string();
            let range = state.selected_range();
            let (next_text, cursor) = wrap_selection(&current, range, left, right);
            state.replace_all(next_text, window, cx);
            state.set_selected_range(cursor..cursor, cx);
            state.focus(window, cx);
        });
        self.refresh_preview(cx);
    }

    fn jump_next_placeholder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if (self.visual_focus.is_focused(window) || self.last_edit_was_visual)
            && self.preview_tab == PreviewTab::Visual
            && self.can_edit_visual(cx)
        {
            let _ = self.navigate_visual_slot(false, cx);
            self.visual_focus.focus(window, cx);
            return;
        }
        self.latex_collapsed = false;
        if !self.navigate_source_placeholder(false, cx) {
            self.status_level = StatusLevel::Ready;
            self.status_message = tr(cx).status.no_placeholder.as_str().into();
        }
        self.editor.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn load_latex(&mut self, latex: &str, window: &mut Window, cx: &mut Context<Self>) {
        let stay_visual = (self.visual_focus.is_focused(window) || self.last_edit_was_visual)
            && self.preview_tab == PreviewTab::Visual;
        self.inline_command = None;
        self.visual_anchor = None;
        self.visual_drag = None;
        self.visual_history.clear_autocorrect();
        self.suggestion_prefix = None;
        self.suggestions.clear();

        if stay_visual {
            if let Some(prev_ast) = self.preview_ast.clone() {
                self.visual_history.push(VisualSnapshot {
                    ast: prev_ast,
                    cursor: self.visual_cursor.clone(),
                    anchor: None,
                });
            }
            self.last_edit_was_visual = true;
            if latex.trim().is_empty() {
                self.preview_ast = None;
                self.visual_latex = Some(String::new());
                self.visual_cursor = VisualCursor::default();
            } else if let Ok(preview) = self.services.build_live_preview(latex)
                && let Some(mut ast) = preview.ast
            {
                normalize_editable_ast(&mut ast);
                let end = match &ast {
                    MathNode::Row(items) => items.len(),
                    _ => 1,
                };
                self.preview_ast = Some(ast);
                self.visual_latex = Some(latex.to_owned());
                self.visual_cursor = VisualCursor {
                    row_path: Vec::new(),
                    index: end,
                };
            } else {
                self.visual_cursor = VisualCursor::default();
                self.visual_latex = None;
            }
            self.editor.update(cx, |state, cx| {
                if state.value().as_ref() != latex {
                    state.replace_all(latex.to_owned(), window, cx);
                }
            });
            self.visual_focus.focus(window, cx);
            self.refresh_preview(cx);
            cx.notify();
            return;
        }

        self.latex_collapsed = false;
        self.visual_cursor = VisualCursor::default();
        self.last_edit_was_visual = false;
        self.editor.update(cx, |state, cx| {
            if state.value().as_ref() != latex {
                state.replace_all(latex.to_owned(), window, cx);
            }
            state.focus(window, cx);
        });
        self.refresh_preview(cx);
        cx.notify();
    }

    fn normalize_vni_in_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let m = tr(cx);
        let current = self.current_latex(cx);
        let converted = self.services.normalize_vni(&current);
        if converted == current {
            self.status_level = StatusLevel::Ready;
            self.status_message = m.status.vni_none.as_str().into();
            cx.notify();
            return;
        }
        self.load_latex(&converted, window, cx);
        self.status_level = StatusLevel::Ready;
        self.status_message = m.status.vni_converted.as_str().into();
        cx.notify();
    }

    fn clear_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_latex("", window, cx);
        self.visual_cursor = VisualCursor::default();
        self.status_level = StatusLevel::Ready;
        self.status_message = tr(cx).status.cleared_equation.as_str().into();
        cx.notify();
    }

    pub(crate) fn trigger_primary_insert(&mut self, cx: &mut Context<Self>) {
        let locale = current_locale(cx);
        let print_design = Design::for_mode(ThemeMode::Light);
        match self.preview_tab {
            PreviewTab::Graph => {
                let (svg, width_pt, height_pt) = if self.graph_state.exam_style {
                    let fig = export_graph_exam_svg(&self.graph_state, locale, true);
                    let (w, h) = fig.size_pt();
                    (fig.svg, w, h)
                } else {
                    let svg = export_graph_svg_with_options_for(
                        &self.graph_state,
                        print_design,
                        locale,
                        true,
                    );
                    (svg, 440.0, 194.0)
                };
                let alt_text = self
                    .graph_state
                    .curves
                    .iter()
                    .filter(|c| c.visible)
                    .map(|c| c.expr.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("; ");
                let graphic = GraphicPayload {
                    png_bytes: Vec::new(),
                    svg,
                    width_pt,
                    height_pt,
                    alt_text: if alt_text.is_empty() {
                        "OpenMathWord graph".to_owned()
                    } else {
                        alt_text
                    },
                };
                self.insert_graphic_into_office(graphic, GraphicKind::Graph, cx);
            }
            PreviewTab::VariationTable => {
                let svg = export_variation_table_svg_with_options_for(
                    &self.variation_table_state,
                    print_design,
                    locale,
                    true,
                );
                let (vw, vh) = variation_table_svg_dimensions(&self.variation_table_state, locale);
                let width_pt = 440.0;
                let height_pt = (440.0 * vh / vw.max(1.0)).round().max(60.0);
                let expr = self.variation_table_state.expr.trim();
                let alt_text = if expr.is_empty() {
                    "OpenMathWord variation table".to_owned()
                } else {
                    format!("f(x) = {expr}")
                };
                let graphic = GraphicPayload {
                    png_bytes: Vec::new(),
                    svg,
                    width_pt,
                    height_pt,
                    alt_text,
                };
                self.insert_graphic_into_office(graphic, GraphicKind::VariationTable, cx);
            }
            PreviewTab::Visual | PreviewTab::Omml | PreviewTab::MathMl => {
                self.trigger_office_insert(cx);
            }
        }
    }

    fn insert_graphic_into_office(
        &mut self,
        graphic: GraphicPayload,
        kind: GraphicKind,
        cx: &mut Context<Self>,
    ) {
        if self.status_level == StatusLevel::Busy {
            return;
        }
        let locale = current_locale(cx);
        let m = tr(cx);
        let target = self.office_target;
        let host = target_label_for(target, m);
        let services = self.services.clone();

        self.status_level = StatusLevel::Busy;
        self.office_insert_notice = None;
        self.status_message = match (locale, kind) {
            (Locale::Vi, GraphicKind::Graph) => format!("Đang chèn đồ thị vào {host}..."),
            (Locale::Vi, GraphicKind::VariationTable) => {
                format!("Đang chèn bảng biến thiên vào {host}...")
            }
            (Locale::En, GraphicKind::Graph) => format!("Inserting graph into {host}..."),
            (Locale::En, GraphicKind::VariationTable) => {
                format!("Inserting variation table into {host}...")
            }
        }
        .into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let started = Instant::now();
            let outcome = cx
                .background_executor()
                .spawn(async move { services.insert_graphic_into_office(target, &graphic) })
                .await;
            let elapsed_ms = started.elapsed().as_millis();

            let _ = this.update(cx, |view, cx| {
                match outcome {
                    Ok(()) => {
                        let loc = current_locale(cx);
                        let m = tr(cx);
                        let host = target_label_for(target, m);
                        view.status_level = StatusLevel::Ready;
                        view.status_message = match (loc, kind) {
                            (Locale::Vi, GraphicKind::Graph) => {
                                format!("Đã chèn đồ thị PNG 300 DPI vào {host} ({elapsed_ms} ms)")
                            }
                            (Locale::Vi, GraphicKind::VariationTable) => format!(
                                "Đã chèn bảng biến thiên PNG 300 DPI vào {host} ({elapsed_ms} ms)"
                            ),
                            (Locale::En, GraphicKind::Graph) => {
                                format!("Inserted 300 DPI graph PNG into {host} ({elapsed_ms} ms)")
                            }
                            (Locale::En, GraphicKind::VariationTable) => format!(
                                "Inserted 300 DPI variation table PNG into {host} ({elapsed_ms} ms)"
                            ),
                        }
                        .into();
                        view.office_insert_notice = Some(target);
                        if view.office_target == target
                            && let OfficeProbeState::Unknown = view.office_probe
                        {
                            view.office_probe = OfficeProbeState::Ready(OfficeContext {
                                running: true,
                                font_size_pt: match target {
                                    OfficeTarget::Word => 12.0,
                                    OfficeTarget::PowerPoint => 28.0,
                                },
                                selection_has_omath: false,
                            });
                        }
                    }
                    Err(err) => {
                        view.status_level = StatusLevel::Error;
                        view.status_message = err.to_string().into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_office_insert(&mut self, cx: &mut Context<Self>) {
        let raw = self.current_latex(cx);
        self.insert_latex_into_office(raw, cx);
    }

    fn insert_latex_into_office(&mut self, raw: String, cx: &mut Context<Self>) {
        if self.status_level == StatusLevel::Busy {
            return;
        }
        let m = tr(cx);
        let target = self.office_target;
        let mode = self.insert_mode;
        let host = target_label_for(target, m);
        let services = self.services.clone();

        self.status_level = StatusLevel::Busy;
        self.office_insert_notice = None;
        self.status_message = tr_fmt(&m.status.inserting_omml_fmt, &[("host", host)]).into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { services.insert_into_office(&raw, target, mode) })
                .await;

            let _ = this.update(cx, |view, cx| {
                match outcome {
                    Ok(info) => {
                        let m = tr(cx);
                        let host = target_label_for(target, m);
                        let pt = info.font_size_pt.to_string();
                        let ms = info.elapsed_ms.to_string();
                        view.status_level = StatusLevel::Ready;
                        view.status_message = tr_fmt(
                            &m.status.inserted_into_fmt,
                            &[("host", host), ("pt", &pt), ("ms", &ms)],
                        )
                        .into();
                        view.office_insert_notice = Some(target);
                        if view.office_target == target {
                            view.office_probe = OfficeProbeState::Ready(OfficeContext {
                                running: true,
                                font_size_pt: info.font_size_pt,
                                selection_has_omath: true,
                            });
                        }
                        view.refresh_history(cx);
                    }
                    Err(err) => {
                        view.status_level = StatusLevel::Error;
                        view.status_message = err.to_string().into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_office_update(&mut self, cx: &mut Context<Self>) {
        if self.status_level == StatusLevel::Busy {
            return;
        }
        let m = tr(cx);
        let raw = self.current_latex(cx);
        let target = self.office_target;
        let mode = self.insert_mode;
        let host = target_label_for(target, m);
        let services = self.services.clone();

        self.status_level = StatusLevel::Busy;
        self.status_message = tr_fmt(&m.status.updating_office_fmt, &[("host", host)]).into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { services.update_selected_in_office(&raw, target, mode) })
                .await;

            let _ = this.update(cx, |view, cx| {
                match outcome {
                    Ok(info) => {
                        let m = tr(cx);
                        let host = target_label_for(target, m);
                        let pt = info.font_size_pt.to_string();
                        let ms = info.elapsed_ms.to_string();
                        view.status_level = StatusLevel::Ready;
                        view.status_message = tr_fmt(
                            &m.status.updated_office_fmt,
                            &[("host", host), ("pt", &pt), ("ms", &ms)],
                        )
                        .into();
                    }
                    Err(err) => {
                        view.status_level = StatusLevel::Error;
                        view.status_message = err.to_string().into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_equation(
        &mut self,
        latex: &str,
        message: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_latex(latex, window, cx);
        self.status_level = StatusLevel::Ready;
        self.status_message = message.into();
        cx.notify();
    }

    pub(crate) fn read_from_office(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let m = tr(cx);
        let host = target_label_for(self.office_target, m);
        match self.services.read_selected_from_office(self.office_target) {
            Ok(Some(latex)) => {
                let msg = tr_fmt(&m.status.read_from_host_fmt, &[("host", host)]);
                self.import_equation(&latex, msg, window, cx);
            }
            Ok(None) => {
                let msg = tr_fmt(&m.status.read_empty_selection_fmt, &[("host", host)]);
                self.report_read_error(msg, cx);
            }
            Err(error) => self.report_read_error(error.to_string(), cx),
        }
    }

    pub(crate) fn read_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let m = tr(cx);
        if let Some(latex) = self.clipboard_equation(cx) {
            self.import_equation(&latex, m.status.read_from_clipboard.as_str(), window, cx);
        } else {
            self.report_read_error(m.status.read_clipboard_invalid.as_str(), cx);
        }
    }

    fn clipboard_equation(&self, cx: &Context<Self>) -> Option<String> {
        let markup = cx.read_from_clipboard()?.text()?;
        self.services.import_omml_or_mathml(&markup).ok()
    }

    fn report_read_error(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.status_level = StatusLevel::Error;
        self.status_message = message.into();
        cx.notify();
    }

    pub(crate) fn trigger_read_from_office_or_clipboard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let m = tr(cx);
        if let Ok(Some(latex)) = self.services.read_selected_from_office(self.office_target) {
            let host = target_label_for(self.office_target, m);
            let msg = tr_fmt(&m.status.read_from_host_fmt, &[("host", host)]);
            self.import_equation(&latex, msg, window, cx);
        } else if let Some(latex) = self.clipboard_equation(cx) {
            self.import_equation(&latex, m.status.read_from_clipboard.as_str(), window, cx);
        } else {
            self.report_read_error(m.status.read_both_failed.as_str(), cx);
        }
    }

    pub(crate) fn trigger_copy(&mut self, format: CopyFormat, cx: &mut Context<Self>) {
        let m = tr(cx);
        let locale = current_locale(cx);
        if self.preview_tab == PreviewTab::Graph && format == CopyFormat::Svg {
            let svg = if self.graph_state.exam_style {
                export_graph_exam_svg(&self.graph_state, locale, false).svg
            } else {
                export_graph_svg_for(&self.graph_state, Design::get(cx), locale)
            };
            cx.write_to_clipboard(ClipboardItem::new_string(svg));
            self.status_level = StatusLevel::Ready;
            self.status_message = m.status.copied_graph_svg.as_str().into();
            cx.notify();
            return;
        }
        if self.preview_tab == PreviewTab::VariationTable {
            match format {
                CopyFormat::Svg => {
                    let svg = export_variation_table_svg_for(
                        &self.variation_table_state,
                        Design::get(cx),
                        locale,
                    );
                    cx.write_to_clipboard(ClipboardItem::new_string(svg));
                    self.status_level = StatusLevel::Ready;
                    self.status_message = tr_fmt(&m.status.copied_fmt, &[("format", "SVG")]).into();
                    cx.notify();
                    return;
                }
                CopyFormat::Omml | CopyFormat::Latex => {
                    let table_latex =
                        variation_table_to_latex_for(&self.variation_table_state, locale);
                    if format == CopyFormat::Omml
                        && self
                            .services
                            .copy_to_clipboard(&table_latex, CopyFormat::Omml, self.insert_mode)
                            .is_ok()
                    {
                        self.status_level = StatusLevel::Ready;
                        self.status_message =
                            tr_fmt(&m.status.copied_fmt, &[("format", "OMML")]).into();
                        cx.notify();
                        return;
                    }
                    cx.write_to_clipboard(ClipboardItem::new_string(table_latex));
                    self.status_level = StatusLevel::Ready;
                    self.status_message = tr_fmt(
                        &m.status.copied_fmt,
                        &[(
                            "format",
                            if format == CopyFormat::Omml {
                                "OMML / LaTeX"
                            } else {
                                m.common.latex.as_str()
                            },
                        )],
                    )
                    .into();
                    cx.notify();
                    return;
                }
                CopyFormat::MathMl => {}
            }
        }
        let raw = self.current_latex(cx);
        let mode = self.insert_mode;
        match self.services.copy_to_clipboard(&raw, format, mode) {
            Ok(_) => {
                let label = match format {
                    CopyFormat::Latex => m.common.latex.as_str(),
                    CopyFormat::MathMl => m.preview.tab_mathml.as_str(),
                    CopyFormat::Omml => m.preview.tab_omml.as_str(),
                    CopyFormat::Svg => "SVG",
                };
                self.status_level = StatusLevel::Ready;
                self.status_message = tr_fmt(&m.status.copied_fmt, &[("format", label)]).into();
            }
            Err(err) => {
                self.status_level = StatusLevel::Error;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    fn default_export_dir(&self) -> PathBuf {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        resolve_default_export_dir(self.last_export_dir.as_deref(), home.as_deref())
    }

    pub(crate) fn trigger_export_file(
        &mut self,
        format: ExportFormat,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.export_error = None;
        let start_dir = self.default_export_dir();
        let active_tab = self.preview_tab;
        let is_graph = active_tab == PreviewTab::Graph;
        let is_table = active_tab == PreviewTab::VariationTable;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let suggested_name = suggested_tab_export_filename(active_tab, format, ts);
        let rx = cx.prompt_for_new_path(&start_dir, Some(&suggested_name));

        let raw = self.current_latex(cx);
        let graph_state = self.graph_state.clone();
        let table_state = self.variation_table_state.clone();
        let design = Design::get(cx);
        let locale = current_locale(cx);
        let font_family = self.math_font.font_family().to_string();
        let services = self.services.clone();

        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut path))) = rx.await else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension(format.ext());
            }

            let export_path = path.clone();
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    if is_graph && format.is_visual_or_vector() {
                        let transparent = format == ExportFormat::PngTransparent;
                        let svg = if graph_state.exam_style {
                            export_graph_exam_svg(&graph_state, locale, transparent).svg
                        } else {
                            export_graph_svg_with_options_for(
                                &graph_state,
                                design,
                                locale,
                                transparent,
                            )
                        };
                        let res = export_visual_svg_to_file(&svg, format, &export_path);
                        return (res, true);
                    }
                    if is_table && format.is_visual_or_vector() {
                        let transparent = format == ExportFormat::PngTransparent;
                        let svg = export_variation_table_svg_with_options_for(
                            &table_state,
                            design,
                            locale,
                            transparent,
                        );
                        let res = export_visual_svg_to_file(&svg, format, &export_path);
                        return (res, true);
                    }

                    let source_latex = if is_graph {
                        graph_state
                            .curves
                            .get(graph_state.selected_idx)
                            .or_else(|| graph_state.curves.first())
                            .map(|c| c.expr.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or(raw.clone())
                    } else if is_table && format == ExportFormat::Latex {
                        variation_table_to_latex_for(&table_state, locale)
                    } else {
                        raw.clone()
                    };

                    let opts = ExportOptions {
                        dpi: 300,
                        transparent_bg: format == ExportFormat::PngTransparent,
                        font_family,
                    };
                    let export_one = |latex: &str| match format {
                        ExportFormat::Svg => {
                            services.export_svg_to_file(latex, &export_path, &opts)
                        }
                        ExportFormat::Png | ExportFormat::PngTransparent => {
                            services.export_png_to_file(latex, &export_path, &opts)
                        }
                        ExportFormat::Pdf => {
                            services.export_pdf_to_file(latex, &export_path, &opts)
                        }
                        ExportFormat::Latex => services.export_latex_to_file(latex, &export_path),
                        ExportFormat::MathMl => services.export_mathml_to_file(latex, &export_path),
                        ExportFormat::Omml => services.export_omml_to_file(latex, &export_path),
                    };

                    let res = match export_one(&source_latex) {
                        Err(_) if is_graph && !raw.trim().is_empty() && source_latex != raw => {
                            export_one(&raw)
                        }
                        other => other,
                    };
                    (res, false)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                let m = tr(cx);
                let (res, is_graph_visual) = outcome;
                match res {
                    Ok(bytes) => {
                        view.last_export_dir = path.parent().map(Path::to_path_buf);
                        view.last_exported_path = Some(path.clone());
                        view.export_error = None;
                        let path_str = path.display().to_string();
                        let bytes_str = bytes.to_string();
                        let template = if is_graph_visual {
                            &m.status.exported_graph_fmt
                        } else {
                            &m.status.exported_fmt
                        };
                        view.status_level = StatusLevel::Ready;
                        view.status_message =
                            tr_fmt(template, &[("path", &path_str), ("bytes", &bytes_str)]).into();
                    }
                    Err(err) => {
                        let msg: SharedString = err.to_string().into();
                        view.export_error = Some(msg.clone());
                        view.status_level = StatusLevel::Error;
                        view.status_message = msg;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn save_current_snippet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed_title = self.snippet_title_input.read(cx).value().to_string();
        self.save_current_snippet_with_title(&typed_title, window, cx);
    }

    pub(crate) fn save_current_snippet_with_title(
        &mut self,
        title: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let raw = self.current_latex(cx);
        let effective_title = if title.trim().is_empty() {
            auto_snippet_title(&raw)
        } else {
            title.trim().to_owned()
        };

        match self.services.save_snippet(&effective_title, &raw) {
            Ok(saved) => {
                let m = tr(cx);
                self.sidebar_previews.dismiss_save();
                self.snippet_title_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.save_dialog_title_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.snippets = self.services.list_snippets().unwrap_or_default();
                self.status_level = StatusLevel::Ready;
                self.status_message = tr_fmt(
                    &m.status.saved_template_fmt,
                    &[("title", saved.title.as_str())],
                )
                .into();
            }
            Err(err) => {
                self.status_level = StatusLevel::Error;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    pub(crate) fn delete_snippet_by_id(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.services.delete_snippet(id) {
            Ok(()) => {
                self.snippets = self.services.list_snippets().unwrap_or_default();
                self.status_level = StatusLevel::Ready;
                self.status_message = tr(cx).status.deleted_template.as_str().into();
            }
            Err(err) => {
                self.status_level = StatusLevel::Error;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    pub(crate) fn export_snippets_json(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        match self.services.export_snippets_json() {
            Ok(json) => {
                let m = tr(cx);
                let count = self.snippets.len().to_string();
                cx.write_to_clipboard(ClipboardItem::new_string(json));
                self.status_level = StatusLevel::Ready;
                self.status_message =
                    tr_fmt(&m.status.exported_snippets_fmt, &[("count", &count)]).into();
            }
            Err(err) => {
                self.status_level = StatusLevel::Error;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    pub(crate) fn import_snippets_json(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let m = tr(cx);
        let Some(raw_json) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            self.status_level = StatusLevel::Error;
            self.status_message = m.status.import_clipboard_empty.as_str().into();
            cx.notify();
            return;
        };

        match self.services.import_snippets_json(&raw_json) {
            Ok(count) => {
                let count_str = count.to_string();
                self.snippets = self.services.list_snippets().unwrap_or_default();
                self.status_level = StatusLevel::Ready;
                self.status_message =
                    tr_fmt(&m.status.imported_snippets_fmt, &[("count", &count_str)]).into();
            }
            Err(err) => {
                self.status_level = StatusLevel::Error;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    pub(super) fn adjust_zoom(&mut self, delta: i16, _: &mut Window, cx: &mut Context<Self>) {
        let next = i32::from(self.preview_zoom_percent) + i32::from(delta);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            self.preview_zoom_percent = next.clamp(50, 300) as u16;
        }
        cx.notify();
    }

    pub(super) fn reset_zoom(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.preview_zoom_percent = DEFAULT_ZOOM;
        cx.notify();
    }

    pub(crate) fn set_editor_valign(&mut self, valign: EditorVAlign, cx: &mut Context<Self>) {
        if self.editor_valign != valign {
            self.editor_valign = valign;
            self.persist_preferences(cx);
            cx.notify();
        }
    }

    pub(crate) fn set_math_font(&mut self, font: MathFontChoice, cx: &mut Context<Self>) {
        if self.math_font != font {
            self.math_font = font;
            self.services.set_office_font(font);
            self.persist_preferences(cx);
            cx.notify();
        }
    }

    #[allow(clippy::too_many_lines)]
    fn render_main_split(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let custom_preview_body = match self.preview_tab {
            PreviewTab::Graph => Some(render_graph_view(self, window, cx)),
            PreviewTab::VariationTable => Some(render_variation_table_view(self, window, cx)),
            PreviewTab::Visual | PreviewTab::Omml | PreviewTab::MathMl => None,
        };

        let preview_error_str = if self.preview_error_dismissed || self.preview_pending {
            None
        } else {
            self.preview_error.as_deref()
        };
        let visual_focused = self.visual_focus.is_focused(window);
        let visual_editable = self.can_edit_visual(cx);
        let empty_source = self.editor.read(cx).value().trim().is_empty();
        let xml_is_current = !self.preview_pending && self.preview_error.is_none();
        let empty_output = SharedString::default();
        let inside_matrix = is_inside_matrix(&self.visual_cursor);
        let visual_range = self.visual_range();
        let ast_for_preview = self.preview_ast.as_ref().filter(|_| !empty_source);
        let locale = current_locale(cx);
        let breadcrumbs = ast_for_preview
            .map_or_default(|ast| cursor_breadcrumbs_for(ast, &self.visual_cursor, locale));
        let inline_suggestions = self.inline_command_suggestions();
        let preview_data = PreviewData {
            active_tab: self.preview_tab,
            insert_mode: self.insert_mode,
            font_choice: self.math_font,
            zoom_percent: self.preview_zoom_percent,
            editor_align: self.editor_align,
            editor_valign: self.editor_valign,
            show_eq_number: self.show_eq_number,
            vertical_rail_visible: self.vertical_rail_visible,
            ast: ast_for_preview,
            syntax_error: preview_error_str,
            repair_latex: self.preview_repair_latex.as_deref(),
            unicode_math: if empty_source {
                &empty_output
            } else {
                &self.preview_unicode
            },
            omml: if xml_is_current {
                &self.preview_omml
            } else {
                &empty_output
            },
            mathml: if xml_is_current {
                &self.preview_mathml
            } else {
                &empty_output
            },
            visual_cursor: &self.visual_cursor,
            visual_range: visual_range.as_ref(),
            visual_focused,
            visual_editable,
            visual_focus_handle: &self.visual_focus,
            inline_command: self.inline_command.as_ref(),
            inline_suggestions: &inline_suggestions,
            breadcrumbs: &breadcrumbs,
            inside_matrix,
            chemistry_edit: self
                .chemistry_edit
                .as_ref()
                .map(chemistry::ChemistryEdit::view),
        };

        let viewport_width = window.viewport_size().width;
        // On short windows (laptops, 720px) the fixed 205px LaTeX pane squeezed the 2D canvas to
        // a sliver that clipped tall formulas: give the canvas priority below ~840px of height.
        let viewport_h = f32::from(window.viewport_size().height);
        let latex_pane_px = ((viewport_h - 580.0) * 0.65).clamp(112.0, 168.0);
        let editor_menu = self.editor_context_menu(cx);
        let left_workspace = v_flex()
            .size_full()
            .min_h_0()
            .gap(px(8.))
            .child(self.render_doc_tabs(cx))
            .child(
                v_flex().flex_1().w_full().min_h_0().child(
                    v_resizable("workspace-v-split")
                        .with_handle_appearance(Rc::new(|handle, _, cx| {
                            let style = Design::get(cx);
                            let color = if handle.is_active() {
                                style.accent_text
                            } else {
                                style.stroke2
                            };
                            Some(
                                h_flex()
                                    .size_full()
                                    .justify_center()
                                    .child(div().w(px(32.)).h(px(3.)).rounded(px(2.)).bg(color))
                                    .into_any_element(),
                            )
                        }))
                        .child(
                            resizable_panel().child(
                                div()
                                    .id("editor-context-area")
                                    .size_full()
                                    .child(render_preview_panel(
                                        &preview_data,
                                        &PreviewHandlers {
                                            select_tab: Self::select_preview_tab,
                                            select_font: |this: &mut Self, font, _, cx| {
                                                this.set_math_font(font, cx);
                                            },
                                            zoom_delta: Self::adjust_zoom,
                                            zoom_reset: Self::reset_zoom,
                                            toggle_vertical_rail: |this: &mut Self, _, cx| {
                                                this.toggle_vertical_rail(cx);
                                            },
                                            set_editor_align: |this: &mut Self, align, _, cx| {
                                                this.set_editor_align(align, cx);
                                            },
                                            set_editor_valign: |this: &mut Self, valign, _, cx| {
                                                this.set_editor_valign(valign, cx);
                                            },
                                            apply_text_style: Self::apply_visual_text_style,
                                            apply_color: Self::apply_visual_color,
                                            insert_new_line: Self::insert_new_equation_line,
                                            toggle_eq_number: |this: &mut Self, _, cx| {
                                                this.toggle_eq_number(cx);
                                            },
                                            insert_quick_template: Self::insert_symbol_template,
                                            copy_format: |this: &mut Self, fmt, _, cx| {
                                                this.trigger_copy(fmt, cx);
                                            },
                                            select_slot: Self::handle_visual_slot_select,
                                            double_click: Self::handle_visual_double_click,
                                            triple_click: Self::handle_visual_triple_click,
                                            jump_to_breadcrumb: Self::jump_to_breadcrumb,
                                            commit_inline_command: Self::commit_inline_command,
                                            cancel_inline_command: Self::cancel_inline_command,
                                            begin_drag: Self::begin_visual_drag,
                                            extend_drag: Self::extend_visual_drag,
                                            finish_drag: Self::finish_visual_drag,
                                            visual_key_down: Self::handle_visual_key_down,
                                            visual_stage_click: Self::handle_visual_stage_click,
                                            matrix_op: Self::handle_matrix_edit_op,
                                            edit_chemistry: Self::edit_chemistry,
                                            save_chemistry: Self::save_chemistry,
                                            cancel_chemistry: Self::cancel_chemistry,
                                            repair: |this, latex, window, cx| {
                                                if this.preview_repair_latex.as_deref()
                                                    == Some(latex)
                                                {
                                                    this.load_latex(latex, window, cx);
                                                }
                                            },
                                            dismiss_error: |this, _, cx| {
                                                this.preview_error_dismissed = true;
                                                cx.notify();
                                            },
                                        },
                                        custom_preview_body,
                                        cx,
                                    ))
                                    .context_menu(editor_menu),
                            ),
                        )
                        .child(
                            resizable_panel()
                                .size(px(latex_pane_px))
                                .size_range(px(100.)..px(340.))
                                .fixed()
                                .visible(!self.latex_collapsed)
                                .child(
                                    div()
                                        .size_full()
                                        .pt(px(8.))
                                        .child(self.render_editor_section(visual_focused, cx)),
                                ),
                        ),
                ),
            )
            .when(self.latex_collapsed, |panel| {
                panel.child(
                    div()
                        .w_full()
                        .h(px(44.))
                        .child(self.render_editor_section(visual_focused, cx)),
                )
            })
            .child(
                div()
                    .relative()
                    .child(self.render_action_bar(viewport_width < px(1020.), cx))
                    .when_some(self.office_insert_notice, |bar, target| {
                        bar.child(self.render_insert_notice(target, cx))
                    }),
            );

        let right_sidebar = if self.right_pane.is_tool_pane() {
            render_tool_pane(self, window, cx)
        } else {
            let current_latex = self.current_latex(cx);
            render_sidebar_panel(
                self.sidebar_tab,
                &self.snippets,
                &self.recent_history,
                &self.snippet_title_input,
                &self.history_search_input,
                &self.snippet_search_input,
                &mut self.sidebar_previews,
                &self.services,
                &current_latex,
                &SidebarHandlers {
                    select_tab: |this: &mut Self, tab, _, cx| {
                        this.sidebar_tab = tab;
                        this.right_pane = match tab {
                            SidebarTab::Snippets => RightPaneMode::Snippets,
                            SidebarTab::History => RightPaneMode::History,
                        };
                        cx.notify();
                    },
                    close: |this: &mut Self, _, cx| {
                        this.sidebar_visible = false;
                        this.sidebar_previews.dismiss_save();
                        cx.notify();
                    },
                    save: Self::save_current_snippet,
                    load: Self::load_latex,
                    delete: Self::delete_snippet_by_id,
                    export_json: Self::export_snippets_json,
                    import_json: Self::import_snippets_json,
                },
                cx,
            )
            .into_any_element()
        };

        if viewport_width < px(960.) {
            return v_flex()
                .id("workspace-stacked-body")
                .size_full()
                .min_h_0()
                .overflow_y_scroll()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .when(self.sidebar_visible, |el| el.min_h(px(320.)))
                        .w_full()
                        .child(left_workspace),
                )
                .when(self.sidebar_visible, |stack| {
                    stack.child(
                        div()
                            .w_full()
                            .h(px(300.))
                            .flex_shrink_0()
                            .child(right_sidebar),
                    )
                })
                .into_any_element();
        }

        h_resizable("workspace-h-split")
            .child(resizable_panel().child(left_workspace))
            .child(
                resizable_panel()
                    .size(px(310.))
                    .size_range(px(248.)..px(428.))
                    .fixed()
                    .visible(self.sidebar_visible)
                    .child(div().size_full().pl(px(8.)).child(right_sidebar)),
            )
            .into_any_element()
    }
}

impl Render for EquationWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.applied_locale != current_locale(cx) {
            self.refresh_locale_placeholders(window, cx);
        }
        let viewport_width = window.viewport_size().width;
        if viewport_width <= px(480.) {
            let narrow = render_narrow_workspace(self, window, cx);
            let modal = render_active_dialog(self, window, cx);
            return div()
                .relative()
                .size_full()
                .id("equation-workspace-narrow")
                .track_focus(&self.workspace_focus)
                .child(narrow)
                .when_some(modal, |root, overlay| root.child(overlay))
                .into_any_element();
        }

        let design = Design::get(cx);
        let search_query = self.symbol_search_input.read(cx).value().to_string();
        let graph_active = self.preview_tab == PreviewTab::Graph;
        let palette = render_symbol_palette(
            self.active_ribbon_tab,
            self.matrix_bracket_style,
            self.matrix_size,
            self.ribbon_collapsed,
            graph_active,
            &self.recent_symbols,
            &self.symbol_search_input,
            &search_query,
            &PaletteHandlers {
                select_tab: |this: &mut Self, tab, _, cx| {
                    this.active_ribbon_tab = tab;
                    this.ribbon_collapsed = false;
                    cx.notify();
                },
                select_matrix_style: |this: &mut Self, style, _, cx| {
                    this.matrix_bracket_style = style;
                    cx.notify();
                },
                select_matrix_size: |this: &mut Self, size, _, cx| {
                    this.matrix_size = size;
                    cx.notify();
                },
                insert_symbol: Self::insert_symbol_template,
                load_preset: Self::load_latex,
                toggle_collapse: |this: &mut Self, _, cx| {
                    this.ribbon_collapsed = !this.ribbon_collapsed;
                    cx.notify();
                },
                toggle_graph: Self::toggle_graph_view,
                save_snippet: |this: &mut Self, window, cx| {
                    this.open_dialog(ActiveDialog::SaveTemplate, window, cx);
                },
                manage_snippets: |this: &mut Self, _, cx| {
                    this.open_right_pane(RightPaneMode::Snippets, cx);
                },
                import_json: Self::import_snippets_json,
                open_variation_table: |this: &mut Self, window, cx| {
                    this.open_variation_table(VariationTableMode::Variation, window, cx);
                },
                open_sign_table: |this: &mut Self, window, cx| {
                    this.open_variation_table(VariationTableMode::Sign, window, cx);
                },
                open_circuit: |this: &mut Self, window, cx| {
                    this.open_dialog(ActiveDialog::Circuit, window, cx);
                },
                open_ocr_image: |this: &mut Self, window, cx| {
                    this.open_dialog(ActiveDialog::Ocr { handwriting: false }, window, cx);
                },
                open_ocr_handwriting: |this: &mut Self, window, cx| {
                    this.open_dialog(ActiveDialog::Ocr { handwriting: true }, window, cx);
                },
                open_batch_convert: |this: &mut Self, _, cx| {
                    this.open_right_pane(RightPaneMode::Convert, cx);
                },
                open_numbering: |this: &mut Self, _, cx| {
                    this.numbering_state.focus_cross_ref = false;
                    this.open_right_pane(RightPaneMode::Numbers, cx);
                },
                open_cross_ref: |this: &mut Self, _, cx| {
                    this.numbering_state.focus_cross_ref = true;
                    this.open_right_pane(RightPaneMode::Numbers, cx);
                },
                open_read_aloud: |this: &mut Self, _, cx| {
                    this.open_right_pane(RightPaneMode::A11y, cx);
                },
                open_alt_text: |this: &mut Self, _, cx| {
                    this.open_right_pane(RightPaneMode::A11y, cx);
                },
                open_shortcuts: |this: &mut Self, window, cx| {
                    this.open_dialog(ActiveDialog::Shortcuts, window, cx);
                },
                open_welcome: |this: &mut Self, window, cx| {
                    this.open_dialog(ActiveDialog::Welcome, window, cx);
                },
            },
            cx,
        )
        .into_any_element();

        let title_bar = self.render_title_bar(window, cx).into_any_element();
        let main_split = self.render_main_split(window, cx).into_any_element();
        let status_bar = self.render_status_bar(cx).into_any_element();
        let modal = render_active_dialog(self, window, cx);

        div()
            .relative()
            .size_full()
            .id("equation-workspace")
            .track_focus(&self.workspace_focus)
            .bg(design.bg)
            .text_color(design.text)
            .text_size(px(13.))
            .line_height(px(20.))
            .child(
                v_flex()
                    .size_full()
                    .child(title_bar)
                    .child(div().w_full().flex_shrink_0().px(px(8.)).child(palette))
                    .child(
                        h_flex()
                            .flex_1()
                            .w_full()
                            .min_h_0()
                            .p(px(8.))
                            .child(main_split),
                    )
                    .child(status_bar),
            )
            .when_some(modal, |root, overlay| root.child(overlay))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{
        ExportFormat, PreviewTab, resolve_default_export_dir, suggested_export_filename,
        suggested_tab_export_filename,
    };

    #[test]
    fn suggested_export_filename_uses_graph_prefix_only_for_visual_formats() {
        assert_eq!(
            suggested_export_filename(true, ExportFormat::Svg, 42),
            "openmath-graph-42.svg"
        );
        assert_eq!(
            suggested_export_filename(true, ExportFormat::Pdf, 42),
            "openmath-graph-42.pdf"
        );
        assert_eq!(
            suggested_export_filename(true, ExportFormat::Latex, 42),
            "openmath-equation-42.tex"
        );
        assert_eq!(
            suggested_export_filename(false, ExportFormat::PngTransparent, 99),
            "openmath-equation-99.png"
        );
        assert_eq!(
            suggested_tab_export_filename(PreviewTab::VariationTable, ExportFormat::Png, 7),
            "openmath-table-7.png"
        );
        assert_eq!(
            suggested_tab_export_filename(PreviewTab::VariationTable, ExportFormat::Latex, 7),
            "openmath-equation-7.tex"
        );
    }

    #[test]
    fn resolve_default_export_dir_prefers_last_dir_then_desktop_then_home() {
        let base = std::env::temp_dir().join(format!("openmath_dir_test_{}", std::process::id()));
        let last = base.join("last");
        let home = base.join("home");
        let desktop = home.join("Desktop");
        let _ = std::fs::create_dir_all(&last);
        let _ = std::fs::create_dir_all(&desktop);

        assert_eq!(resolve_default_export_dir(Some(&last), Some(&home)), last);

        let missing = base.join("missing");
        assert_eq!(
            resolve_default_export_dir(Some(&missing), Some(&home)),
            desktop
        );

        let _ = std::fs::remove_dir_all(&desktop);
        assert_eq!(resolve_default_export_dir(None, Some(&home)), home);
        assert_eq!(resolve_default_export_dir(None, None), PathBuf::from("."));

        let _ = std::fs::remove_dir_all(&base);
    }
}
