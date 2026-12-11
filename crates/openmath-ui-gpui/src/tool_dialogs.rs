use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, PathBuilder,
    Pixels, Point, Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, div, fill, point, px, relative, rgba, size, transparent_black,
};
use openmath_domain::OfficeTarget;

use crate::design::{Design, MATH_FONT, MONO_FONT};
use crate::i18n::{Locale, current_locale, fmt, set_locale, tr, tr_for};
use crate::math_render::{MathRenderStyle, render_math_ast};
use crate::text_util::truncate_chars;
use crate::workspace_view::{EquationWorkspace, OfficeProbeState, StatusLevel};

#[cfg(target_os = "macos")]
const PRIMARY_MOD_KEY: &str = "⌘";
#[cfg(not(target_os = "macos"))]
const PRIMARY_MOD_KEY: &str = "Ctrl";

/// Currently open centered modal dialog (Artboards 19, 26, 29, 30).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ActiveDialog {
    #[default]
    None,
    SaveTemplate,
    Ocr {
        handwriting: bool,
    },
    Welcome,
    Shortcuts,
    Circuit,
}

/// Active tool inside the OCR / Handwriting modal (Artboard 26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum OcrTool {
    #[default]
    Pen,
    Eraser,
    Select,
}

/// Single ink polyline stroke captured on the handwriting canvas.
#[derive(Debug, Clone, Default)]
pub(crate) struct OcrStroke {
    pub(crate) points: Vec<(f32, f32)>,
}

/// Shared state for OCR / Handwriting modal (Artboard 26 + Artboard 32 State A).
#[derive(Debug, Clone)]
pub(crate) struct OcrState {
    pub(crate) strokes: Vec<OcrStroke>,
    pub(crate) current_stroke: Option<OcrStroke>,
    pub(crate) tool: OcrTool,
    pub(crate) recognizing: bool,
    pub(crate) progress: f32,
    pub(crate) recognized_latex: String,
    pub(crate) confidence_high: bool,
    pub(crate) alternatives: Vec<(String, String)>,
}

impl Default for OcrState {
    fn default() -> Self {
        Self {
            strokes: Vec::new(),
            current_stroke: None,
            tool: OcrTool::Pen,
            recognizing: false,
            progress: 0.62,
            recognized_latex: "y = x^{2} + 2x + 1".to_owned(),
            confidence_high: true,
            alternatives: vec![
                (
                    "y = x² + 2x + l".to_owned(),
                    "y = x^{2} + 2x + l".to_owned(),
                ),
                ("y = x² + 2x+1".to_owned(), "y = x^{2} + 2x+1".to_owned()),
            ],
        }
    }
}

/// Shared state for Save Template modal (Artboard 19).
#[derive(Debug, Clone)]
pub(crate) struct SaveDialogState {
    pub(crate) category_idx: usize,
    pub(crate) include_latex: bool,
    pub(crate) pin_to_ribbon: bool,
}

impl Default for SaveDialogState {
    fn default() -> Self {
        Self {
            category_idx: 0,
            include_latex: true,
            pin_to_ribbon: false,
        }
    }
}

/// Vietnamese text input preference inside `\text{...}` (Artboard 29).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum TextInputMode {
    #[default]
    Unicode,
    Telex,
    Vni,
}

impl TextInputMode {
    pub(crate) const ALL: [Self; 3] = [Self::Unicode, Self::Telex, Self::Vni];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Unicode => "Unicode",
            Self::Telex => "Telex",
            Self::Vni => "VNI",
        }
    }
}

/// Quick preferences chosen in the Welcome / Onboarding modal (Artboard 29).
#[derive(Debug, Clone, Default)]
pub(crate) struct WelcomePrefs {
    pub(crate) text_input_mode: TextInputMode,
}

/// Filter state for the Keyboard Shortcuts modal (Artboard 30).
#[derive(Debug, Clone, Default)]
pub(crate) struct ShortcutsState {
    pub(crate) filter: String,
}

/// Single shortcut definition in the Keyboard Shortcuts modal (Artboard 30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShortcutEntry {
    pub(crate) label: &'static str,
    pub(crate) keys: &'static [&'static str],
}

/// Returns all 3 localized shortcut columns (18 entries total) for `locale`.
#[must_use]
pub(crate) fn shortcut_groups_for(locale: Locale) -> [(&'static str, Vec<ShortcutEntry>); 3] {
    let d = &tr_for(locale).dialogs;
    let items = &d.shortcuts_items;
    [
        (
            d.shortcuts_col_edit.as_str(),
            vec![
                ShortcutEntry {
                    label: items.fraction.as_str(),
                    keys: &["/"],
                },
                ShortcutEntry {
                    label: items.superscript.as_str(),
                    keys: &["^"],
                },
                ShortcutEntry {
                    label: items.subscript.as_str(),
                    keys: &["_"],
                },
                ShortcutEntry {
                    label: items.next_slot.as_str(),
                    keys: &["Tab"],
                },
                ShortcutEntry {
                    label: items.prev_slot.as_str(),
                    keys: &["Shift", "Tab"],
                },
                ShortcutEntry {
                    label: items.command_suggestions.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "Space"],
                },
                ShortcutEntry {
                    label: items.undo.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "Z"],
                },
            ],
        ),
        (
            d.shortcuts_col_insert.as_str(),
            vec![
                ShortcutEntry {
                    label: items.insert_doc.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "Enter"],
                },
                ShortcutEntry {
                    label: items.update_eq.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "Shift", "Enter"],
                },
                ShortcutEntry {
                    label: items.read_word.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "Shift", "R"],
                },
                ShortcutEntry {
                    label: items.copy_omml.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "Shift", "C"],
                },
                ShortcutEntry {
                    label: items.save_template.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "S"],
                },
            ],
        ),
        (
            d.shortcuts_col_view.as_str(),
            vec![
                ShortcutEntry {
                    label: items.search_symbols.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "K"],
                },
                ShortcutEntry {
                    label: items.view_2d.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "1"],
                },
                ShortcutEntry {
                    label: items.view_omml.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "2"],
                },
                ShortcutEntry {
                    label: items.view_mathml.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "3"],
                },
                ShortcutEntry {
                    label: items.view_graph.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "G"],
                },
                ShortcutEntry {
                    label: items.collapse_ribbon.as_str(),
                    keys: &[PRIMARY_MOD_KEY, "F1"],
                },
            ],
        ),
    ]
}

/// Filters the 3 localized shortcut groups (18 entries total) case-insensitively across
/// descriptions (both exact and Vietnamese accent-folded), group names, and keycap tokens.
#[must_use]
pub(crate) fn filter_shortcut_groups_for(
    query: &str,
    locale: Locale,
) -> Vec<(&'static str, Vec<ShortcutEntry>)> {
    let groups = shortcut_groups_for(locale);
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return groups.into_iter().collect();
    }

    let needle_lower = trimmed.to_lowercase();
    let needle_folded = fold_vietnamese(&needle_lower);

    groups
        .into_iter()
        .map(|(title, group_items)| {
            let group_lower = title.to_lowercase();
            let group_folded = fold_vietnamese(&group_lower);
            let group_matches =
                group_lower.contains(&needle_lower) || group_folded.contains(&needle_folded);

            let items = group_items
                .into_iter()
                .filter(|entry| {
                    if group_matches {
                        return true;
                    }
                    shortcut_matches_query(entry, &needle_lower, &needle_folded)
                })
                .collect::<Vec<_>>();
            (title, items)
        })
        .collect()
}

/// Filters the 3 shortcut groups using [`Locale::Vi`].
#[allow(dead_code)]
#[must_use]
pub(crate) fn filter_shortcut_groups(query: &str) -> Vec<(&'static str, Vec<ShortcutEntry>)> {
    filter_shortcut_groups_for(query, Locale::Vi)
}

fn shortcut_matches_query(entry: &ShortcutEntry, needle_lower: &str, needle_folded: &str) -> bool {
    let label_lower = entry.label.to_lowercase();
    if label_lower.contains(needle_lower) || fold_vietnamese(&label_lower).contains(needle_folded) {
        return true;
    }

    let mut joined_keys = String::new();
    let mut joined_ctrl = String::new();
    for (idx, key) in entry.keys.iter().enumerate() {
        if idx > 0 {
            joined_keys.push(' ');
            joined_ctrl.push(' ');
        }
        let key_lower = key.to_lowercase();
        if key_lower.contains(needle_lower) {
            return true;
        }
        joined_keys.push_str(&key_lower);
        if *key == "⌘" {
            joined_ctrl.push_str("ctrl cmd");
            if "ctrl".contains(needle_lower) || "cmd".contains(needle_lower) {
                return true;
            }
        } else {
            joined_ctrl.push_str(&key_lower);
        }
    }

    let joined_plus = joined_keys.replace(' ', "+");
    let ctrl_plus = joined_ctrl.replace(' ', "+");
    joined_keys.contains(needle_lower)
        || joined_plus.contains(needle_lower)
        || joined_ctrl.contains(needle_lower)
        || ctrl_plus.contains(needle_lower)
}

fn fold_vietnamese(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ'
            | 'ặ' | 'ẳ' | 'ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => {
                'e'
            }
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ'
            | 'ợ' | 'ở' | 'ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => {
                'u'
            }
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
            'đ' => 'd',
            other => other,
        })
        .collect()
}

/// Renders the currently active centered modal overlay, if any (Artboards 19, 26, 29, 30).
pub(crate) fn render_active_dialog(
    workspace: &mut EquationWorkspace,
    window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> Option<AnyElement> {
    let m = tr(cx);
    let (title, desired_width): (&'static str, f32) = match workspace.active_dialog {
        ActiveDialog::None => return None,
        ActiveDialog::SaveTemplate => (m.dialogs.save_title.as_str(), 480.0),
        ActiveDialog::Ocr { .. } => (m.dialogs.ocr_title.as_str(), 760.0),
        ActiveDialog::Welcome => (m.dialogs.welcome_title.as_str(), 640.0),
        ActiveDialog::Shortcuts => (m.dialogs.shortcuts_title.as_str(), 840.0),
        ActiveDialog::Circuit => (m.dialogs.circuit_title.as_str(), 940.0),
    };

    let design = Design::get(cx);
    let viewport = window.viewport_size();
    let max_w = (f32::from(viewport.width) - 32.0).clamp(280.0, 860.0);
    let max_h = (f32::from(viewport.height) - 48.0).max(260.0);
    let card_width = desired_width.min(max_w);

    let body = match workspace.active_dialog {
        ActiveDialog::None => return None,
        ActiveDialog::SaveTemplate => render_save_template_body(workspace, &design, cx),
        ActiveDialog::Ocr { handwriting } => render_ocr_body(workspace, handwriting, &design, cx),
        ActiveDialog::Welcome => render_welcome_body(workspace, &design, cx),
        ActiveDialog::Shortcuts => render_shortcuts_body(workspace, &design, cx),
        ActiveDialog::Circuit => render_circuit_body(workspace, &design, cx),
    };

    Some(
        div()
            .id("active-dialog-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(16.0))
            .bg(rgba(0x0000_0066))
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_dialog(cx);
            }))
            .child(
                v_flex()
                    .id("active-dialog-card")
                    .role(Role::Dialog)
                    .aria_label(title)
                    .w(px(card_width))
                    .max_w(px(860.0))
                    .max_h(px(max_h))
                    .overflow_hidden()
                    .rounded(px(16.0))
                    .border_1()
                    .border_color(design.stroke)
                    .bg(design.surface)
                    .text_color(design.text)
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .when(!design.is_dark, |card| card.shadow(design.shadow16()))
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .w_full()
                            .min_w_0()
                            .items_start()
                            .justify_between()
                            .gap(px(8.0))
                            .px(px(24.0))
                            .pt(px(20.0))
                            .pb(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(20.0))
                                    .line_height(px(28.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(design.text)
                                    .child(title),
                            )
                            .child(
                                design
                                    .icon_button(
                                        "close-dialog",
                                        IconName::X,
                                        m.common.close.as_str(),
                                        32.0,
                                    )
                                    .flex_shrink_0()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_dialog(cx);
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .min_w_0()
                            .px(px(24.0))
                            .pb(px(24.0))
                            .overflow_y_scrollbar()
                            .id("active-dialog-body-scroll")
                            .child(body),
                    ),
            )
            .into_any_element(),
    )
}

/// Dialog A: `Lưu vào Mẫu` (Artboard 19, `480px`).
#[allow(clippy::too_many_lines)]
fn render_save_template_body(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let hover = design.hover;
    let hover_border = design.hover_border();
    let raw_latex = workspace.current_latex(cx);
    let preview_el = if raw_latex.trim().is_empty() {
        div()
            .text_size(px(13.0))
            .text_color(design.text3)
            .child(m.dialogs.save_empty_preview.as_str())
            .into_any_element()
    } else if let Some(ast) = &workspace.preview_ast {
        render_math_ast(
            ast,
            MathRenderStyle::new(*design, 19.0, workspace.math_font.font_family()),
        )
    } else if !workspace.preview_unicode.is_empty() {
        div()
            .font_family(MATH_FONT)
            .text_size(px(20.0))
            .text_color(design.text)
            .child(workspace.preview_unicode.clone())
            .into_any_element()
    } else {
        div()
            .font_family(MONO_FONT)
            .text_size(px(13.0))
            .text_color(design.text2)
            .child(truncate_chars(&raw_latex, 44))
            .into_any_element()
    };

    let categories = m.dialogs.save_groups.as_array();
    let active_cat_idx = workspace.save_dialog_state.category_idx % categories.len();
    let current_category = categories[active_cat_idx].to_owned();
    let include_latex = workspace.save_dialog_state.include_latex;
    let pin_to_ribbon = workspace.save_dialog_state.pin_to_ribbon;

    let category_pills =
        h_flex()
            .flex_wrap()
            .gap(px(4.0))
            .children(categories.into_iter().enumerate().map(|(idx, cat)| {
                let active = idx == active_cat_idx;
                div()
                    .id(("save-cat-chip", idx))
                    .role(Role::Button)
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .when(active, |chip| chip.font_weight(FontWeight::MEDIUM))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if active {
                        if design.is_hc {
                            design.accent_line
                        } else {
                            design.stroke2
                        }
                    } else {
                        design.stroke
                    })
                    .bg(if active && !design.is_hc {
                        design.subtle
                    } else {
                        design.surface
                    })
                    .text_color(if active {
                        if design.is_hc {
                            design.accent_text
                        } else {
                            design.text
                        }
                    } else {
                        design.text2
                    })
                    .hover(move |s| {
                        if active {
                            s.border_color(hover_border)
                        } else {
                            s.bg(hover).border_color(hover_border)
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save_dialog_state.category_idx = idx;
                        cx.notify();
                    }))
                    .child(cat.to_owned())
            }));

    v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(16.0))
        .child(
            h_flex()
                .id("save-preview-scroll")
                .flex_shrink_0()
                .w_full()
                .min_w_0()
                .h(px(72.0))
                .px(px(12.0))
                .items_center()
                .rounded(px(8.0))
                .bg(design.subtle)
                .when(design.is_hc, |box_el| {
                    box_el.border_1().border_color(design.stroke)
                })
                .overflow_x_scroll()
                .child(div().flex_shrink_0().mx_auto().child(preview_el)),
        )
        .child(
            v_flex()
                .w_full()
                .gap(px(8.0))
                .child(field_label(m.dialogs.save_name_label.as_str(), design))
                .child(
                    div()
                        .w_full()
                        .h(px(32.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(design.stroke2)
                        .bg(design.surface)
                        .flex()
                        .items_center()
                        .px(px(4.0))
                        .child(
                            Input::new(&workspace.save_dialog_title_input)
                                .aria_label(m.dialogs.save_name_label.as_str())
                                .appearance(false)
                                .size_full()
                                .px(px(8.0))
                                .text_size(px(13.0))
                                .text_color(design.text),
                        ),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .gap(px(8.0))
                .child(field_label(m.dialogs.save_group_label.as_str(), design))
                .child(
                    h_flex()
                        .id("save-category-selector")
                        .role(Role::Button)
                        .aria_label(m.dialogs.save_group_aria.as_str())
                        .w_full()
                        .h(px(32.0))
                        .px(px(12.0))
                        .pr(px(8.0))
                        .items_center()
                        .justify_between()
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(design.stroke2)
                        .bg(design.surface)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover).border_color(hover_border))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let count = tr(cx).dialogs.save_groups.as_array().len();
                            this.save_dialog_state.category_idx =
                                (this.save_dialog_state.category_idx + 1) % count;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.0))
                                .child(current_category),
                        )
                        .child(
                            Icon::new(IconName::ChevronDown)
                                .with_size(px(16.0))
                                .text_color(design.text2),
                        ),
                )
                .child(category_pills),
        )
        .child(
            v_flex()
                .w_full()
                .gap(px(4.0))
                .child(
                    dialog_checkbox(
                        "save-opt-latex",
                        m.dialogs.save_chk_latex.as_str(),
                        include_latex,
                        design,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_dialog_state.include_latex =
                            !this.save_dialog_state.include_latex;
                        cx.notify();
                    })),
                )
                .child(
                    dialog_checkbox(
                        "save-opt-pin",
                        m.dialogs.save_chk_pin.as_str(),
                        pin_to_ribbon,
                        design,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_dialog_state.pin_to_ribbon =
                            !this.save_dialog_state.pin_to_ribbon;
                        cx.notify();
                    })),
                ),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .flex_wrap()
                .justify_end()
                .gap(px(8.0))
                .child(
                    secondary_button("save-dialog-cancel", m.common.cancel.as_str(), None, design)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.close_dialog(cx);
                        })),
                )
                .child(
                    primary_button("save-dialog-confirm", m.common.save.as_str(), design).on_click(
                        cx.listener(|this, _, window, cx| {
                            let title = this.save_dialog_title_input.read(cx).value().to_string();
                            this.save_current_snippet_with_title(&title, window, cx);
                            this.close_dialog(cx);
                        }),
                    ),
                ),
        )
        .into_any_element()
}

/// Dialog B: `Nhập từ ảnh hoặc chữ viết tay` (Artboard 26 + Artboard 32A, `760px`).
#[allow(clippy::too_many_lines)]
fn render_ocr_body(
    workspace: &EquationWorkspace,
    handwriting: bool,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let hover = design.hover;
    let hover_border = design.hover_border();
    let mode_bar = h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
        .child(
            design
                .segmented()
                .child(
                    modal_segment(
                        "ocr-mode-image",
                        m.dialogs.ocr_tab_image.as_str(),
                        !handwriting,
                        design,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_dialog = ActiveDialog::Ocr { handwriting: false };
                        cx.notify();
                    })),
                )
                .child(
                    modal_segment(
                        "ocr-mode-handwriting",
                        m.dialogs.ocr_tab_handwriting.as_str(),
                        handwriting,
                        design,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_dialog = ActiveDialog::Ocr { handwriting: true };
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(design.text3)
                .child(m.dialogs.ocr_hint.as_str()),
        );

    let left_surface = if handwriting {
        render_handwriting_pad(workspace, design, cx)
    } else if workspace.ocr_state.recognizing {
        render_ocr_scanning_state(workspace, design, cx)
    } else {
        render_ocr_image_dropzone(design, cx)
    };

    let active_tool = workspace.ocr_state.tool;
    let draw_toolbar = h_flex()
        .w_full()
        .items_center()
        .gap(px(4.0))
        .child(
            ocr_tool_button(
                "ocr-tool-pen",
                m.dialogs.ocr_tool_pen.as_str(),
                IconName::Pencil,
                active_tool == OcrTool::Pen,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.ocr_state.tool = OcrTool::Pen;
                cx.notify();
            })),
        )
        .child(
            ocr_tool_button(
                "ocr-tool-eraser",
                m.dialogs.ocr_tool_eraser.as_str(),
                IconName::Eraser,
                active_tool == OcrTool::Eraser,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.ocr_state.tool = OcrTool::Eraser;
                cx.notify();
            })),
        )
        .child(
            ocr_tool_button(
                "ocr-tool-undo",
                m.dialogs.ocr_tool_undo.as_str(),
                IconName::Undo2,
                false,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.ocr_state.strokes.pop();
                cx.notify();
            })),
        )
        .child(
            ocr_tool_button(
                "ocr-tool-select",
                m.dialogs.ocr_tool_select.as_str(),
                IconName::Crop,
                active_tool == OcrTool::Select,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.ocr_state.tool = OcrTool::Select;
                cx.notify();
            })),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("ocr-clear-all")
                .role(Role::Button)
                .aria_label(m.dialogs.ocr_clear_all_aria.as_str())
                .h(px(32.0))
                .px(px(12.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(design.text2)
                .cursor_pointer()
                .border_1()
                .border_color(transparent_black())
                .hover(move |s| s.bg(hover).border_color(hover_border))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.ocr_state.strokes.clear();
                    this.ocr_state.current_stroke = None;
                    cx.notify();
                }))
                .child(m.dialogs.ocr_clear_all.as_str()),
        );

    let left_col = v_flex()
        .flex_1()
        .min_w(px(240.0))
        .gap(px(8.0))
        .child(left_surface)
        .child(draw_toolbar);

    let recognized_latex = workspace.ocr_state.recognized_latex.clone();
    let recognized_preview = render_inline_latex_preview(
        &recognized_latex,
        workspace,
        22.0,
        design,
        m.dialogs.ocr_result_empty.as_str(),
    );

    let confidence_row = if workspace.ocr_state.confidence_high {
        h_flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .line_height(px(16.0))
            .text_color(design.success)
            .child(
                Icon::new(IconName::CircleCheck)
                    .with_size(px(14.0))
                    .text_color(design.success),
            )
            .child(m.dialogs.ocr_confidence_high.as_str())
    } else {
        h_flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .line_height(px(16.0))
            .text_color(design.warn)
            .child(
                Icon::new(IconName::TriangleAlert)
                    .with_size(px(14.0))
                    .text_color(design.warn),
            )
            .child(m.dialogs.ocr_confidence_medium.as_str())
    };

    let alt_chips = h_flex().flex_wrap().gap(px(8.0)).children(
        workspace
            .ocr_state
            .alternatives
            .iter()
            .enumerate()
            .map(|(idx, (display, latex))| {
                let alt_latex = latex.clone();
                let is_current = recognized_latex == *latex;
                div()
                    .id(("ocr-alt-chip", idx))
                    .role(Role::Button)
                    .h(px(28.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(if is_current {
                        if design.is_hc {
                            design.accent_line
                        } else {
                            design.stroke2
                        }
                    } else {
                        design.stroke
                    })
                    .bg(if is_current && !design.is_hc {
                        design.subtle
                    } else {
                        design.surface
                    })
                    .font_family(MATH_FONT)
                    .text_size(px(14.0))
                    .when(is_current, |chip| chip.font_weight(FontWeight::MEDIUM))
                    .text_color(if is_current {
                        if design.is_hc {
                            design.accent_text
                        } else {
                            design.text
                        }
                    } else {
                        design.text2
                    })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover).border_color(hover_border))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        alt_latex.clone_into(&mut this.ocr_state.recognized_latex);
                        this.ocr_latex_input.update(cx, |state, cx| {
                            state.set_value(alt_latex.clone(), window, cx);
                        });
                        cx.notify();
                    }))
                    .child(display.clone())
            }),
    );

    let right_col = v_flex()
        .flex_1()
        .min_w(px(240.0))
        .gap(px(12.0))
        .child(field_label(m.dialogs.ocr_result_label.as_str(), design))
        .child(
            h_flex()
                .id("ocr-preview-scroll")
                .flex_shrink_0()
                .w_full()
                .min_w_0()
                .h(px(72.0))
                .px(px(12.0))
                .items_center()
                .rounded(px(8.0))
                .bg(design.subtle)
                .when(design.is_hc, |box_el| {
                    box_el.border_1().border_color(design.stroke)
                })
                .overflow_x_scroll()
                .child(div().flex_shrink_0().mx_auto().child(recognized_preview)),
        )
        .child(
            div()
                .w_full()
                .h(px(32.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(design.stroke2)
                .bg(design.surface)
                .flex()
                .items_center()
                .px(px(4.0))
                .child(
                    Input::new(&workspace.ocr_latex_input)
                        .aria_label(m.dialogs.ocr_latex_placeholder.as_str())
                        .appearance(false)
                        .size_full()
                        .px(px(8.0))
                        .font_family(MONO_FONT)
                        .text_size(px(12.0))
                        .text_color(design.text),
                ),
        )
        .child(confidence_row)
        .child(field_label(
            m.dialogs.ocr_alternatives_label.as_str(),
            design,
        ))
        .child(alt_chips);

    let footer = h_flex()
        .flex_shrink_0()
        .w_full()
        .flex_wrap()
        .justify_end()
        .gap(px(8.0))
        .child(
            secondary_button("ocr-cancel", m.common.cancel.as_str(), None, design).on_click(
                cx.listener(|this, _, _, cx| {
                    this.ocr_state.recognizing = false;
                    this.close_dialog(cx);
                }),
            ),
        )
        .child(
            primary_button("ocr-insert", m.dialogs.ocr_btn_insert.as_str(), design).on_click(
                cx.listener(|this, _, window, cx| {
                    let latex = this.ocr_latex_input.read(cx).value().to_string();
                    let trimmed = latex.trim();
                    if !trimmed.is_empty() {
                        let m = tr(cx);
                        this.load_latex(trimmed, window, cx);
                        this.set_status(
                            StatusLevel::Ready,
                            m.dialogs.ocr_status_inserted.as_str(),
                            cx,
                        );
                    }
                    this.ocr_state.recognizing = false;
                    this.close_dialog(cx);
                }),
            ),
        );

    v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(16.0))
        .child(mode_bar)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .flex_wrap()
                .items_start()
                .gap(px(16.0))
                .child(left_col)
                .child(right_col),
        )
        .child(footer)
        .into_any_element()
}

/// Interactive `200px` GPUI `canvas(...)` handwriting pad with 16px dot grid and ink strokes.
#[allow(clippy::too_many_lines)]
fn render_handwriting_pad(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let strokes = workspace.ocr_state.strokes.clone();
    let current_stroke = workspace.ocr_state.current_stroke.clone();
    let is_empty = strokes.is_empty() && current_stroke.is_none();
    let grid_dot_color = design.stroke2;
    let ink_color = design.ink;
    let pad_bounds: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let prepaint_bounds = Rc::clone(&pad_bounds);
    let down_bounds = Rc::clone(&pad_bounds);
    let move_bounds = Rc::clone(&pad_bounds);

    let pad_canvas = canvas(
        move |bounds, _, _| {
            prepaint_bounds.set(bounds);
            bounds
        },
        move |bounds, _, window, _| {
            // Paint subtle 16px dot grid.
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let origin_x = f32::from(bounds.origin.x);
            let origin_y = f32::from(bounds.origin.y);
            let step = 16.0_f32;
            let mut y = step;
            while y < height - 2.0 {
                let mut x = step;
                while x < width - 2.0 {
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(origin_x + x), px(origin_y + y)),
                            size(px(1.5), px(1.5)),
                        ),
                        grid_dot_color,
                    ));
                    x += step;
                }
                y += step;
            }

            // Paint saved strokes + active stroke in `design.ink`.
            let all_strokes = strokes.iter().chain(current_stroke.iter());
            for stroke in all_strokes {
                paint_ink_stroke(stroke, bounds.origin, ink_color, window);
            }
        },
    )
    .size_full();

    div()
        .id("ocr-handwriting-pad")
        .relative()
        .w_full()
        .h(px(200.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.paper)
        .overflow_hidden()
        .cursor_crosshair()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let origin = down_bounds.get().origin;
                let local = (
                    f32::from(event.position.x - origin.x),
                    f32::from(event.position.y - origin.y),
                );
                match this.ocr_state.tool {
                    OcrTool::Pen => {
                        finish_ink_stroke(this, cx);
                        this.ocr_state.current_stroke = Some(OcrStroke {
                            points: vec![local],
                        });
                    }
                    OcrTool::Eraser => {
                        finish_ink_stroke(this, cx);
                        erase_strokes_near(&mut this.ocr_state.strokes, local, 14.0);
                    }
                    OcrTool::Select => {
                        finish_ink_stroke(this, cx);
                    }
                }
                cx.notify();
            }),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            let origin = move_bounds.get().origin;
            let local = (
                f32::from(event.position.x - origin.x),
                f32::from(event.position.y - origin.y),
            );
            match this.ocr_state.tool {
                OcrTool::Pen => {
                    if event.pressed_button != Some(MouseButton::Left) {
                        finish_ink_stroke(this, cx);
                        return;
                    }
                    if let Some(stroke) = &mut this.ocr_state.current_stroke {
                        let should_push = stroke.points.last().is_none_or(|&(px_last, py_last)| {
                            let dx = local.0 - px_last;
                            let dy = local.1 - py_last;
                            dx * dx + dy * dy >= 4.0
                        });
                        if should_push {
                            stroke.points.push(local);
                            cx.notify();
                        }
                    }
                }
                OcrTool::Eraser => {
                    if event.pressed_button == Some(MouseButton::Left)
                        && erase_strokes_near(&mut this.ocr_state.strokes, local, 14.0)
                    {
                        cx.notify();
                    }
                }
                OcrTool::Select => {}
            }
        }))
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                cx.stop_propagation();
                finish_ink_stroke(this, cx);
            }),
        )
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                finish_ink_stroke(this, cx);
            }),
        )
        .child(pad_canvas)
        .when(is_empty, |pad| {
            let pad_hint = tr(cx).dialogs.ocr_pad_hint.as_str();
            pad.child(
                v_flex()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .font_family(MATH_FONT)
                            .italic()
                            .text_size(px(28.0))
                            .text_color(design.ink)
                            .opacity(0.32)
                            .child("y = x² + 2x + 1"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(design.ghost)
                            .child(pad_hint),
                    ),
            )
        })
        .into_any_element()
}

fn finish_ink_stroke(workspace: &mut EquationWorkspace, cx: &mut Context<EquationWorkspace>) {
    if let Some(stroke) = workspace.ocr_state.current_stroke.take()
        && !stroke.points.is_empty()
    {
        workspace.ocr_state.strokes.push(stroke);
        cx.notify();
    }
}

fn erase_strokes_near(strokes: &mut Vec<OcrStroke>, target: (f32, f32), radius: f32) -> bool {
    let r2 = radius * radius;
    let before = strokes.len();
    strokes.retain(|stroke| {
        !stroke.points.iter().any(|&(x, y)| {
            let dx = x - target.0;
            let dy = y - target.1;
            dx * dx + dy * dy <= r2
        })
    });
    strokes.len() != before
}

fn paint_ink_stroke(
    stroke: &OcrStroke,
    origin: Point<Pixels>,
    color: gpui_kit::Rgba,
    window: &mut Window,
) {
    if stroke.points.is_empty() {
        return;
    }
    if stroke.points.len() == 1 {
        let (x, y) = stroke.points[0];
        window.paint_quad(fill(
            Bounds::new(
                point(origin.x + px(x - 1.5), origin.y + px(y - 1.5)),
                size(px(3.0), px(3.0)),
            ),
            color,
        ));
        return;
    }

    let mut builder = PathBuilder::stroke(px(2.4));
    let (start_x, start_y) = stroke.points[0];
    builder.move_to(point(origin.x + px(start_x), origin.y + px(start_y)));
    for &(x, y) in &stroke.points[1..] {
        builder.line_to(point(origin.x + px(x), origin.y + px(y)));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Idle `Ảnh` drop/paste area inside the OCR modal (`200px`).
fn render_ocr_image_dropzone(design: &Design, cx: &mut Context<EquationWorkspace>) -> AnyElement {
    let m = tr(cx);
    v_flex()
        .w_full()
        .h(px(200.0))
        .p(px(16.0))
        .gap(px(8.0))
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .border_1()
        .border_dashed()
        .border_color(design.stroke2)
        .bg(design.paper)
        .child(
            Icon::new(IconName::Image)
                .with_size(px(24.0))
                .text_color(design.text2),
        )
        .child(
            div()
                .text_center()
                .text_size(px(13.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design.text)
                .child(m.dialogs.ocr_drop_hint.as_str()),
        )
        .child(
            div()
                .text_center()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .text_color(design.text3)
                .child(m.dialogs.ocr_drop_sub.as_str()),
        )
        .child(
            h_flex()
                .flex_wrap()
                .justify_center()
                .gap(px(8.0))
                .mt(px(4.0))
                .child(
                    secondary_button(
                        "ocr-paste-run",
                        m.dialogs.ocr_btn_scan_sample.as_str(),
                        Some(IconName::Scan),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        start_ocr_image_scan(this, window, cx);
                    })),
                )
                .child(
                    secondary_button(
                        "ocr-clipboard-paste",
                        m.dialogs.ocr_btn_paste_clipboard.as_str(),
                        Some(IconName::ClipboardPaste),
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            let trimmed = text.trim();
                            if !trimmed.is_empty() {
                                trimmed.clone_into(&mut this.ocr_state.recognized_latex);
                                this.ocr_state.confidence_high = true;
                                this.ocr_latex_input.update(cx, |state, cx| {
                                    state.set_value(trimmed.to_owned(), window, cx);
                                });
                                cx.notify();
                                return;
                            }
                        }
                        start_ocr_image_scan(this, window, cx);
                    })),
                ),
        )
        .into_any_element()
}

/// Starts the Artboard 32A OCR scanning progress workflow asynchronously.
fn start_ocr_image_scan(
    workspace: &mut EquationWorkspace,
    window: &Window,
    cx: &mut Context<EquationWorkspace>,
) {
    workspace.ocr_state.recognizing = true;
    workspace.ocr_state.progress = 0.62;
    cx.notify();

    cx.spawn_in(window, async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(1400))
            .await;
        let still_running = this
            .update(cx, |view, cx| {
                if !view.ocr_state.recognizing {
                    return false;
                }
                view.ocr_state.progress = 0.88;
                cx.notify();
                true
            })
            .unwrap_or(false);
        if !still_running {
            return;
        }
        cx.background_executor()
            .timer(Duration::from_millis(900))
            .await;
        let _ = this.update_in(cx, |view, window, cx| {
            if !view.ocr_state.recognizing {
                return;
            }
            let result = "x^{2} + 3x - 4 = 0";
            view.ocr_state.recognizing = false;
            view.ocr_state.progress = 1.0;
            result.clone_into(&mut view.ocr_state.recognized_latex);
            view.ocr_state.confidence_high = true;
            view.ocr_state.alternatives = vec![
                ("x² + 3x − 4 = 0".to_owned(), result.to_owned()),
                (
                    "x² + 3x - 4 = O".to_owned(),
                    "x^{2} + 3x - 4 = O".to_owned(),
                ),
            ];
            view.ocr_latex_input.update(cx, |state, cx| {
                state.set_value(result.to_owned(), window, cx);
            });
            cx.notify();
        });
    })
    .detach();
}

/// Artboard 32 State A: OCR in progress scanning UI.
#[allow(clippy::too_many_lines)]
fn render_ocr_scanning_state(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let progress = workspace.ocr_state.progress.clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = (progress * 100.0).round() as u32;
    let scan_top = progress.clamp(0.12, 0.88);

    v_flex()
        .w_full()
        .min_h(px(200.0))
        .p(px(12.0))
        .gap(px(12.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .child(
            div()
                .relative()
                .w_full()
                .h(px(112.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(design.stroke)
                .bg(design.paper)
                .flex()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(
                    div()
                        .font_family(MATH_FONT)
                        .italic()
                        .text_size(px(28.0))
                        .text_color(design.ink)
                        .child("x² + 3x − 4 = 0"),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(relative(scan_top))
                        .h(px(2.0))
                        .bg(design.accent),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    Icon::new(IconName::LoaderCircle)
                        .with_size(px(16.0))
                        .text_color(design.text2),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text)
                        .child(m.dialogs.ocr_scanning_title.as_str()),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .font_family(MONO_FONT)
                        .text_size(px(12.0))
                        .text_color(design.text2)
                        .child(format!("{percent}%")),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(design.seg)
                .overflow_hidden()
                .child(
                    div()
                        .w(relative(progress))
                        .h_full()
                        .rounded(px(2.0))
                        .bg(design.accent),
                ),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(design.text2)
                .child(m.dialogs.ocr_scanning_hint.as_str()),
        )
        .child(h_flex().w_full().justify_end().child(
            secondary_button("ocr-scan-cancel", m.common.cancel.as_str(), None, design).on_click(
                cx.listener(|this, _, _, cx| {
                    this.ocr_state.recognizing = false;
                    cx.notify();
                }),
            ),
        ))
        .into_any_element()
}

/// Dialog C: `Chào mừng đến với OpenMathWord` (Artboard 29, `640px`).
#[allow(clippy::too_many_lines)]
fn render_welcome_body(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let active_locale = current_locale(cx);
    let cards = [
        (
            IconName::Pencil,
            m.dialogs.welcome_card1_title.as_str(),
            m.dialogs.welcome_card1_desc.as_str(),
        ),
        (
            IconName::RefreshCw,
            m.dialogs.welcome_card2_title.as_str(),
            m.dialogs.welcome_card2_desc.as_str(),
        ),
        (
            IconName::ArrowRightToLine,
            m.dialogs.welcome_card3_title.as_str(),
            m.dialogs.welcome_card3_desc.as_str(),
        ),
    ];

    let feature_row = h_flex()
        .w_full()
        .flex_wrap()
        .items_stretch()
        .gap(px(12.0))
        .children(cards.into_iter().map(|(icon, heading, body)| {
            v_flex()
                .flex_1()
                .min_w(px(160.0))
                .p(px(16.0))
                .gap(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(design.stroke)
                .bg(design.surface)
                .child(
                    div()
                        .w(px(32.0))
                        .h(px(32.0))
                        .rounded(px(6.0))
                        .bg(design.subtle)
                        .when(design.is_hc, |b| b.border_1().border_color(design.stroke))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).with_size(px(16.0)).text_color(design.text2)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(design.text)
                        .child(heading),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(design.text2)
                        .child(body),
                )
        }));

    let active_target = workspace.office_target;
    let active_input_mode = workspace.welcome_prefs.text_input_mode;

    let prefs_row = h_flex()
        .w_full()
        .flex_wrap()
        .gap(px(20.0))
        .child(
            v_flex()
                .gap(px(8.0))
                .child(field_label(m.dialogs.welcome_default_app.as_str(), design))
                .child(
                    design
                        .segmented()
                        .child(
                            modal_segment(
                                "welcome-host-word",
                                m.common.word.as_str(),
                                active_target == OfficeTarget::Word,
                                design,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.office_target != OfficeTarget::Word {
                                    this.office_target = OfficeTarget::Word;
                                    this.office_probe = OfficeProbeState::Unknown;
                                    this.refresh_office_status(cx);
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            modal_segment(
                                "welcome-host-ppt",
                                m.common.powerpoint.as_str(),
                                active_target == OfficeTarget::PowerPoint,
                                design,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.office_target != OfficeTarget::PowerPoint {
                                    this.office_target = OfficeTarget::PowerPoint;
                                    this.office_probe = OfficeProbeState::Unknown;
                                    this.refresh_office_status(cx);
                                    cx.notify();
                                }
                            })),
                        ),
                ),
        )
        .child(
            v_flex()
                .gap(px(8.0))
                .child(field_label(m.dialogs.welcome_typing_mode.as_str(), design))
                .child(
                    design
                        .segmented()
                        .children(
                            TextInputMode::ALL
                                .into_iter()
                                .enumerate()
                                .map(|(idx, mode)| {
                                    modal_segment(
                                        ("welcome-input-mode", idx),
                                        mode.label(),
                                        active_input_mode == mode,
                                        design,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.welcome_prefs.text_input_mode = mode;
                                            cx.notify();
                                        },
                                    ))
                                }),
                        ),
                ),
        )
        .child(
            v_flex()
                .gap(px(8.0))
                .child(field_label(m.dialogs.welcome_language.as_str(), design))
                .child(
                    design
                        .segmented()
                        .children(Locale::ALL.into_iter().enumerate().map(|(idx, loc)| {
                            modal_segment(
                                ("welcome-locale", idx),
                                loc.native_name(),
                                active_locale == loc,
                                design,
                            )
                            .on_click(cx.listener(
                                move |_this, _, _, cx| {
                                    if current_locale(cx) != loc {
                                        set_locale(loc, cx);
                                        cx.notify();
                                    }
                                },
                            ))
                        })),
                ),
        );

    let footer = h_flex()
        .flex_shrink_0()
        .w_full()
        .flex_wrap()
        .justify_end()
        .gap(px(8.0))
        .child(
            secondary_button(
                "welcome-open-shortcuts",
                m.dialogs.welcome_btn_shortcuts.as_str(),
                Some(IconName::Keyboard),
                design,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_dialog(ActiveDialog::Shortcuts, window, cx);
            })),
        )
        .child(
            primary_button(
                "welcome-start",
                m.dialogs.welcome_btn_start.as_str(),
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_dialog(cx);
            })),
        );

    v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(16.0))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(design.text2)
                .child(m.dialogs.welcome_subtitle.as_str()),
        )
        .child(feature_row)
        .child(prefs_row)
        .child(footer)
        .into_any_element()
}

/// Dialog D: `Phím tắt` (Artboard 30, `840px`).
#[allow(clippy::too_many_lines)]
fn render_shortcuts_body(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let locale = current_locale(cx);
    let m = tr(cx);
    let query = workspace.shortcuts_state.filter.clone();
    let groups = filter_shortcut_groups_for(&query, locale);
    let total_matches: usize = groups.iter().map(|(_, items)| items.len()).sum();

    let search_bar = h_flex()
        .w_full()
        .h(px(32.0))
        .px(px(12.0))
        .gap(px(8.0))
        .items_center()
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .child(
            Icon::new(IconName::Search)
                .with_size(px(16.0))
                .text_color(design.text2),
        )
        .child(
            div().flex_1().min_w_0().h_full().child(
                Input::new(&workspace.shortcuts_search_input)
                    .aria_label(m.dialogs.shortcuts_search_placeholder.as_str())
                    .appearance(false)
                    .cleanable(true)
                    .size_full()
                    .px(px(4.0))
                    .text_size(px(13.0))
                    .text_color(design.text),
            ),
        );

    let grid =
        if total_matches == 0 {
            v_flex()
                .w_full()
                .py(px(28.0))
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text)
                        .child(m.dialogs.shortcuts_empty_title.as_str()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(design.text2)
                        .child(fmt(
                            &m.dialogs.shortcuts_empty_desc_fmt,
                            &[("query", query.trim())],
                        )),
                )
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .flex_wrap()
                .items_start()
                .gap(px(24.0))
                .children(
                    groups
                        .into_iter()
                        .filter(|(_, items)| !items.is_empty())
                        .map(|(group_title, items)| {
                            v_flex()
                                .flex_1()
                                .min_w(px(200.0))
                                .child(
                                    div()
                                        .mb(px(8.0))
                                        .text_size(px(12.0))
                                        .line_height(px(16.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(design.text2)
                                        .child(group_title),
                                )
                                .children(items.into_iter().map(|entry| {
                                    h_flex()
                                        .w_full()
                                        .min_w_0()
                                        .min_h(px(32.0))
                                        .items_center()
                                        .justify_between()
                                        .gap(px(12.0))
                                        .text_size(px(13.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_color(design.text)
                                                .child(entry.label),
                                        )
                                        .child(h_flex().flex_shrink_0().gap(px(4.0)).children(
                                            entry.keys.iter().map(|&key| design.keycap(key)),
                                        ))
                                }))
                        }),
                )
                .into_any_element()
        };

    v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .gap(px(16.0))
        .child(search_bar)
        .child(grid)
        .child(h_flex().flex_shrink_0().w_full().justify_end().child(
            primary_button("shortcuts-close", m.common.close.as_str(), design).on_click(
                cx.listener(|this, _, _, cx| {
                    this.close_dialog(cx);
                }),
            ),
        ))
        .into_any_element()
}

fn render_inline_latex_preview(
    latex: &str,
    workspace: &EquationWorkspace,
    font_px: f32,
    design: &Design,
    empty_label: &'static str,
) -> AnyElement {
    let trimmed = latex.trim();
    if trimmed.is_empty() {
        return div()
            .text_size(px(13.0))
            .text_color(design.text3)
            .child(empty_label)
            .into_any_element();
    }
    if let Ok(preview) = workspace.services.build_live_preview(trimmed) {
        if let Some(ast) = &preview.ast {
            return render_math_ast(
                ast,
                MathRenderStyle::new(*design, font_px, workspace.math_font.font_family()),
            );
        }
        if !preview.unicode_math.is_empty() {
            return div()
                .font_family(MATH_FONT)
                .text_size(px(font_px))
                .text_color(design.text)
                .child(preview.unicode_math)
                .into_any_element();
        }
    }
    div()
        .font_family(MONO_FONT)
        .text_size(px(13.0))
        .text_color(design.text2)
        .child(truncate_chars(trimmed, 36))
        .into_any_element()
}

/// Circuit diagram dialog: template gallery on the left, large preview and copy on the right.
fn render_circuit_body(
    workspace: &EquationWorkspace,
    _design: &Design,
    _cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    workspace.circuit_editor.clone().into_any_element()
}

fn field_label(label: &'static str, design: &Design) -> Div {
    div()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(design.text2)
        .child(label)
}

fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    design: &Design,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let is_hc = design.is_hc;
    let hover_border = design.hover_border();
    let accent_pressed = design.accent_pressed;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(32.0))
        .px(px(16.0))
        .gap(px(8.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(if is_hc {
            design.accent_line
        } else {
            rgba(0x0000_0000)
        })
        .bg(design.accent)
        .text_color(design.on_accent)
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |s| {
            let s = s.opacity(0.92);
            if is_hc {
                s.border_color(hover_border)
            } else {
                s
            }
        })
        .active(move |s| s.bg(accent_pressed))
        .child(label)
}

fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    design: &Design,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let hover = design.hover;
    let hover_border = design.hover_border();
    let subtle = design.subtle;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(32.0))
        .px(px(16.0))
        .gap(px(8.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_color(design.text)
        .text_size(px(13.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover).border_color(hover_border))
        .active(move |s| s.bg(subtle))
        .when_some(icon, |btn, icon_name| {
            btn.child(
                Icon::new(icon_name)
                    .with_size(px(16.0))
                    .text_color(design.text2),
            )
        })
        .child(label)
}

fn modal_segment(
    id: impl Into<ElementId>,
    label: &'static str,
    selected: bool,
    design: &Design,
) -> Stateful<Div> {
    let hover = design.hover;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .h(px(28.0))
        .px(px(12.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .text_size(px(13.0))
        .whitespace_nowrap()
        .cursor_pointer()
        .when(selected, |seg| {
            seg.bg(design.surface)
                .font_weight(FontWeight::MEDIUM)
                .text_color(if design.is_hc {
                    design.accent_text
                } else {
                    design.text
                })
                .when(design.is_hc, |s| {
                    s.border_1().border_color(design.accent_line)
                })
                .when(!design.is_dark, |s| {
                    s.shadow(vec![design.drop_shadow(1.0, 2.0)])
                })
        })
        .when(!selected, |seg| {
            seg.text_color(design.text2).hover(move |s| s.bg(hover))
        })
        .child(label)
}

fn ocr_tool_button(
    id: impl Into<ElementId>,
    label: &'static str,
    icon: IconName,
    active: bool,
    design: &Design,
) -> Stateful<Div> {
    let hover = design.hover;
    let hover_border = design.hover_border();
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(32.0))
        .h(px(32.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(if active {
            if design.is_hc {
                design.accent_line
            } else {
                design.stroke2
            }
        } else {
            rgba(0x0000_0000)
        })
        .bg(if active && !design.is_hc {
            design.subtle
        } else {
            rgba(0x0000_0000)
        })
        .text_color(if active {
            if design.is_hc {
                design.accent_text
            } else {
                design.text
            }
        } else {
            design.text2
        })
        .cursor_pointer()
        .hover(move |s| {
            if active {
                s.border_color(hover_border)
            } else {
                s.bg(hover).border_color(hover_border)
            }
        })
        .child(Icon::new(icon).with_size(px(16.0)))
}

fn dialog_checkbox(
    id: impl Into<ElementId>,
    label: &'static str,
    checked: bool,
    design: &Design,
) -> Stateful<Div> {
    let hover = design.hover;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .min_h(px(28.0))
        .gap(px(8.0))
        .items_center()
        .cursor_pointer()
        .rounded(px(6.0))
        .px(px(4.0))
        .hover(move |s| s.bg(hover))
        .child(
            h_flex()
                .w(px(16.0))
                .h(px(16.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .when(checked, |box_el| {
                    box_el
                        .bg(if design.is_hc {
                            design.accent
                        } else {
                            design.text
                        })
                        .child(Icon::new(IconName::Check).with_size(px(12.0)).text_color(
                            if design.is_hc {
                                design.on_accent
                            } else {
                                design.surface
                            },
                        ))
                })
                .when(!checked, |box_el| {
                    box_el.border_1().border_color(design.text3)
                }),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(design.text)
                .child(label),
        )
}

#[cfg(test)]
mod tests {
    use crate::i18n::Locale;

    use super::{filter_shortcut_groups, filter_shortcut_groups_for, shortcut_groups_for};

    fn total_filtered(query: &str) -> usize {
        filter_shortcut_groups(query)
            .iter()
            .map(|(_, items)| items.len())
            .sum()
    }

    fn total_filtered_for(query: &str, locale: Locale) -> usize {
        filter_shortcut_groups_for(query, locale)
            .iter()
            .map(|(_, items)| items.len())
            .sum()
    }

    #[test]
    fn shortcuts_catalog_has_exact_v21_groups_and_18_entries() {
        let vi_groups = shortcut_groups_for(Locale::Vi);
        assert_eq!(vi_groups.len(), 3);
        assert_eq!(vi_groups[0].0, "Soạn thảo");
        assert_eq!(vi_groups[0].1.len(), 7);
        assert_eq!(vi_groups[1].0, "Chèn và sao chép");
        assert_eq!(vi_groups[1].1.len(), 5);
        assert_eq!(vi_groups[2].0, "Xem và tìm");
        assert_eq!(vi_groups[2].1.len(), 6);
        assert_eq!(total_filtered(""), 18);
        assert_eq!(total_filtered("   "), 18);

        let en_groups = shortcut_groups_for(Locale::En);
        assert_eq!(en_groups[0].0, "Editing");
        assert_eq!(en_groups[1].0, "Insert & Copy");
        assert_eq!(en_groups[2].0, "View & Search");
        assert_eq!(total_filtered_for("fraction", Locale::En), 1);
        assert_eq!(total_filtered_for("editing", Locale::En), 7);
    }

    #[test]
    fn filter_matches_vietnamese_labels_case_and_diacritic_insensitively() {
        assert_eq!(total_filtered("PHÂN SỐ"), 1);
        assert_eq!(total_filtered("phan so"), 1);
        assert_eq!(total_filtered("đồ thị"), 1);
        assert_eq!(total_filtered("do thi"), 1);
        assert_eq!(total_filtered("Đọc từ Word"), 1);
        assert_eq!(total_filtered("soạn thảo"), 7);
    }

    #[test]
    fn filter_matches_key_names_and_returns_empty_for_unknown() {
        assert_eq!(total_filtered("f1"), 1);
        assert_eq!(total_filtered("TAB"), 2);
        assert_eq!(total_filtered("shift"), 4);
        assert_eq!(total_filtered("omml"), 2);
        assert_eq!(total_filtered("enter"), 2);
        assert_eq!(total_filtered("ctrl"), 13);
        assert_eq!(total_filtered("không-tồn-tại-xyz"), 0);
    }
}
