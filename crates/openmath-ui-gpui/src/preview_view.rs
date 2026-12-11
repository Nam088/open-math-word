use std::{cell::Cell, rc::Rc, sync::OnceLock};

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Anchor, AnyElement, App, ClickEvent, Context, Entity, FocusHandle, FontWeight, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, PinchEvent, Pixels, Point, Render, Role,
    ScrollDelta, ScrollEvent, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, anchored, deferred, div, point, prelude::FluentBuilder as _, px, rgb,
};
use openmath_app::all_symbols;
use openmath_domain::{CopyFormat, InsertMode, MathFontChoice, MathNode, MatrixKind, OfficeTarget};

use crate::design::{Design, MATH_FONT, MATH_FONT_STIX_TEXT, MONO_FONT};
use crate::i18n::{Messages, fmt, tr};
use crate::latex_editor::CommandSuggestion;
use crate::math_render::{
    ChemistryClick, ChemistryInteraction, MathHitTargets, MathInteraction, MathRenderStyle,
    VisualCursorClick, VisualSlotClick, render_interactive_math_ast, render_math_ast,
};
use crate::visual_editor::{
    BreadcrumbItem, EditorAlign, InlineCommandState, MatrixEditOp, PathStep, VisualCursor,
    VisualRange,
};
use crate::workspace_view::EditorVAlign;

/// Shared chrome snapshot published on every render pass for child panels without changing
/// existing `PreviewData` / `render_sidebar_panel` signatures.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WorkspaceChromeSnapshot {
    pub(crate) office_target: OfficeTarget,
    pub(crate) office_font_size_pt: f64,
    pub(crate) library_loading: bool,
}

impl Default for WorkspaceChromeSnapshot {
    fn default() -> Self {
        Self {
            office_target: OfficeTarget::Word,
            office_font_size_pt: 12.0,
            library_loading: false,
        }
    }
}

impl Global for WorkspaceChromeSnapshot {}

/// Formats a point size compactly (`12`, `28`, or `12.5`).
pub(crate) fn format_font_size_pt(pt: f64) -> String {
    let clamped = if pt.is_finite() && pt > 0.0 { pt } else { 12.0 };
    if (clamped.fract()).abs() < 0.05 {
        format!("{clamped:.0}")
    } else {
        format!("{clamped:.1}")
    }
}

/// Active tab displayed in the Hero Stage / Preview pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewTab {
    Visual,
    Omml,
    MathMl,
    Graph,
    VariationTable,
}

impl PreviewTab {
    const ALL: [Self; 4] = [Self::Visual, Self::Omml, Self::MathMl, Self::Graph];

    fn label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Visual => m.preview.tab_2d.as_str(),
            Self::Omml => m.preview.tab_omml.as_str(),
            Self::MathMl => m.preview.tab_mathml.as_str(),
            Self::Graph => m.preview.tab_graph.as_str(),
            Self::VariationTable => m.preview.tab_variation_table.as_str(),
        }
    }
}

/// Snapshot of live conversion outputs and visual-edit state rendered by [`render_preview_panel`].
pub(crate) struct PreviewData<'a> {
    pub(crate) active_tab: PreviewTab,
    pub(crate) insert_mode: InsertMode,
    pub(crate) font_choice: MathFontChoice,
    pub(crate) zoom_percent: u16,
    pub(crate) editor_align: EditorAlign,
    pub(crate) editor_valign: EditorVAlign,
    pub(crate) show_eq_number: bool,
    pub(crate) vertical_rail_visible: bool,
    pub(crate) ast: Option<&'a MathNode>,
    pub(crate) syntax_error: Option<&'a str>,
    pub(crate) repair_latex: Option<&'a str>,
    pub(crate) unicode_math: &'a SharedString,
    pub(crate) omml: &'a SharedString,
    pub(crate) mathml: &'a SharedString,
    pub(crate) visual_cursor: &'a VisualCursor,
    pub(crate) visual_range: Option<&'a VisualRange>,
    pub(crate) visual_focused: bool,
    pub(crate) visual_editable: bool,
    pub(crate) visual_focus_handle: &'a FocusHandle,
    pub(crate) inline_command: Option<&'a InlineCommandState>,
    pub(crate) inline_suggestions: &'a [CommandSuggestion],
    pub(crate) breadcrumbs: &'a [BreadcrumbItem],
    pub(crate) inside_matrix: bool,
    pub(crate) chemistry_edit: Option<ChemistryEditView<'a>>,
}

pub(crate) struct ChemistryEditView<'a> {
    pub(crate) path: &'a [PathStep],
    pub(crate) input: &'a Entity<InputState>,
    pub(crate) error: Option<&'a str>,
}

/// Callback bundle for [`render_preview_panel`].
pub(crate) struct PreviewHandlers<T> {
    pub(crate) select_tab: fn(&mut T, PreviewTab, &mut Window, &mut Context<T>),
    pub(crate) select_font: fn(&mut T, MathFontChoice, &mut Window, &mut Context<T>),
    pub(crate) zoom_delta: fn(&mut T, i16, &mut Window, &mut Context<T>),
    pub(crate) zoom_reset: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) toggle_vertical_rail: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) set_editor_align: fn(&mut T, EditorAlign, &mut Window, &mut Context<T>),
    pub(crate) set_editor_valign: fn(&mut T, EditorVAlign, &mut Window, &mut Context<T>),
    pub(crate) apply_text_style: fn(&mut T, &str, &mut Window, &mut Context<T>),
    pub(crate) apply_color: fn(&mut T, &str, &mut Window, &mut Context<T>),
    pub(crate) insert_new_line: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) toggle_eq_number: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) insert_quick_template: fn(&mut T, &str, &str, &mut Window, &mut Context<T>),
    pub(crate) copy_format: fn(&mut T, CopyFormat, &mut Window, &mut Context<T>),
    pub(crate) select_slot: fn(&mut T, VisualCursor, bool, &mut Window, &mut Context<T>),
    pub(crate) double_click: fn(&mut T, &VisualCursor, &mut Window, &mut Context<T>),
    pub(crate) triple_click: fn(&mut T, &VisualCursor, &mut Window, &mut Context<T>),
    pub(crate) jump_to_breadcrumb: fn(&mut T, VisualCursor, &mut Window, &mut Context<T>),
    pub(crate) commit_inline_command: fn(&mut T, usize, &mut Window, &mut Context<T>),
    pub(crate) cancel_inline_command: fn(&mut T, &mut Context<T>),
    pub(crate) begin_drag: fn(&mut T, Point<Pixels>, Option<VisualCursor>),
    pub(crate) extend_drag: fn(&mut T, Point<Pixels>, VisualCursor, &mut Window, &mut Context<T>),
    pub(crate) finish_drag: fn(&mut T) -> bool,
    pub(crate) visual_key_down: fn(&mut T, &KeyDownEvent, &mut Window, &mut Context<T>),
    pub(crate) visual_stage_click: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) matrix_op: fn(&mut T, MatrixEditOp, &mut Window, &mut Context<T>),
    pub(crate) edit_chemistry: fn(&mut T, Vec<PathStep>, &mut Window, &mut Context<T>),
    pub(crate) save_chemistry: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) cancel_chemistry: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) repair: fn(&mut T, &str, &mut Window, &mut Context<T>),
    pub(crate) dismiss_error: fn(&mut T, &mut Window, &mut Context<T>),
}

/// Proposes appending missing group closers. The caller validates the result with the parser.
pub(crate) fn brace_repair_candidate(latex: &str) -> Option<String> {
    let before_space = latex.trim_end();
    let mut depth = 0usize;
    let mut chars = before_space.chars();
    while let Some(character) = chars.next() {
        match character {
            '\\' => {
                chars.next()?;
            }
            '{' => depth += 1,
            '}' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    (depth > 0).then(|| {
        let mut repaired = before_space.to_owned();
        repaired.extend(std::iter::repeat_n('}', depth));
        repaired.push_str(&latex[before_space.len()..]);
        repaired
    })
}

fn non_empty_or_dash(text: &SharedString) -> SharedString {
    if text.is_empty() {
        SharedString::new_static("—")
    } else {
        text.clone()
    }
}

/// Base control for the preview, with native keyboard, focus and accessibility behavior.
fn control(id: impl Into<gpui_kit::ElementId>, design: Design, cx: &App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(design.text2.into())
                .hover(design.hover.into())
                .active(design.seg.into()),
        )
        .rounded(px(6.0))
        .text_size(px(13.0))
}

fn preview_icon(name: IconName, size: f32) -> Icon {
    Icon::new(name).size(px(size)).flex_shrink_0()
}

fn math_font(choice: MathFontChoice, cx: &App) -> &'static str {
    static CAMBRIA: OnceLock<bool> = OnceLock::new();
    static STIX_MATH: OnceLock<bool> = OnceLock::new();
    let requested = choice.font_family();
    match choice {
        MathFontChoice::CambriaMath => {
            if *CAMBRIA.get_or_init(|| {
                cx.text_system()
                    .all_font_names()
                    .iter()
                    .any(|font| font == requested)
            }) {
                requested
            } else {
                MATH_FONT
            }
        }
        MathFontChoice::StixTwo => {
            if *STIX_MATH.get_or_init(|| {
                cx.text_system()
                    .all_font_names()
                    .iter()
                    .any(|font| font == requested)
            }) {
                requested
            } else {
                MATH_FONT_STIX_TEXT
            }
        }
        MathFontChoice::SystemSerif | MathFontChoice::TimesNewRoman => requested,
    }
}

fn inline_command_label(command: &str, m: &'static Messages) -> &'static str {
    match command {
        "\\frac" => m.preview.cmd_frac.as_str(),
        "\\dfrac" => m.preview.cmd_dfrac.as_str(),
        "\\sqrt" => m.preview.cmd_sqrt.as_str(),
        "\\int" => m.preview.cmd_int.as_str(),
        "\\iint" => m.preview.cmd_iint.as_str(),
        "\\oint" => m.preview.cmd_oint.as_str(),
        "\\sum" => m.preview.cmd_sum.as_str(),
        "\\prod" => m.preview.cmd_prod.as_str(),
        "\\lim" => m.preview.cmd_lim.as_str(),
        "\\boxed" => m.preview.cmd_boxed.as_str(),
        "\\cancel" => m.preview.cmd_cancel.as_str(),
        "\\overbrace" => m.preview.cmd_overbrace.as_str(),
        "\\underbrace" => m.preview.cmd_underbrace.as_str(),
        "\\overset" => m.preview.cmd_overset.as_str(),
        "\\underset" => m.preview.cmd_underset.as_str(),
        "\\substack" => m.preview.cmd_substack.as_str(),
        "\\pmod" => m.preview.cmd_pmod.as_str(),
        "\\begin{bmatrix}" => m.preview.cmd_bmatrix.as_str(),
        "\\begin{pmatrix}" => m.preview.cmd_pmatrix.as_str(),
        "\\begin{cases}" => m.preview.cmd_cases.as_str(),
        "\\begin{array}" => m.preview.cmd_array.as_str(),
        "\\ce" => m.preview.cmd_ce.as_str(),
        _ => {
            for symbol in all_symbols() {
                if symbol.template == command
                    || symbol.template.strip_prefix(command).is_some_and(|rest| {
                        rest.is_empty() || rest.starts_with(['{', '_', '^', ' '])
                    })
                {
                    return symbol.tooltip.split(" (").next().unwrap_or(symbol.tooltip);
                }
            }
            ""
        }
    }
}

fn render_visual_stage_content<T: Render>(
    data: &PreviewData<'_>,
    handlers: &PreviewHandlers<T>,
    design: Design,
    hit_targets: &Rc<MathHitTargets>,
    cx: &Context<T>,
) -> AnyElement {
    let base_px = 28.0 * (f32::from(data.zoom_percent) / 100.0);
    let math_style = MathRenderStyle::new(design, base_px, math_font(data.font_choice, cx))
        .with_align(data.editor_align);

    let empty_ast = MathNode::Row(Vec::new());
    let ast = data
        .ast
        .or_else(|| (data.visual_editable && data.unicode_math.is_empty()).then_some(&empty_ast));
    let Some(ast) = ast else {
        return div()
            .font_family(MATH_FONT)
            .text_size(px(base_px))
            .text_color(design.text)
            .child(non_empty_or_dash(data.unicode_math))
            .into_any_element();
    };

    if !data.visual_editable {
        return render_math_ast(ast, math_style);
    }

    let weak = cx.entity().downgrade();
    let double_view = weak.clone();
    let triple_view = weak.clone();
    let chemistry_view = weak.clone();
    let on_slot = handlers.select_slot;
    let click_cb: VisualSlotClick = Rc::new(move |cursor, extend, window, app| {
        if let Some(view) = weak.upgrade() {
            view.update(app, |this, cx| on_slot(this, cursor, extend, window, cx));
        }
    });
    let on_double = handlers.double_click;
    let double_cb: VisualCursorClick = Rc::new(move |cursor, window, app| {
        if let Some(view) = double_view.upgrade() {
            view.update(app, |this, cx| on_double(this, &cursor, window, cx));
        }
    });
    let on_triple = handlers.triple_click;
    let triple_cb: VisualCursorClick = Rc::new(move |cursor, window, app| {
        if let Some(view) = triple_view.upgrade() {
            view.update(app, |this, cx| on_triple(this, &cursor, window, cx));
        }
    });
    let edit = handlers.edit_chemistry;
    let open_chemistry: ChemistryClick = Rc::new(move |path, window, app| {
        if let Some(view) = chemistry_view.upgrade() {
            view.update(app, |this, cx| edit(this, path, window, cx));
        }
    });
    let render_field = |path: &[PathStep]| {
        data.chemistry_edit
            .as_ref()
            .filter(|edit| edit.path == path)
            .map(|edit| render_chemistry_field(edit, handlers, design, cx))
    };
    let toolbar = |kind| render_matrix_toolbar::<T>(kind, handlers.matrix_op, design, cx);
    render_interactive_math_ast(
        ast,
        math_style,
        MathInteraction {
            cursor: data.visual_cursor,
            focused: data.visual_focused,
            selection: data.visual_range,
            inline_command: data.inline_command,
            hit_targets,
            select: &click_cb,
            double_click: &double_cb,
            triple_click: &triple_cb,
            matrix_toolbar: data
                .inside_matrix
                .then_some(&toolbar as &dyn Fn(Option<MatrixKind>) -> AnyElement),
            chemistry: ChemistryInteraction {
                open: &open_chemistry,
                render_field: &render_field,
                aria_label: tr(cx).preview.chemistry_input_aria.as_str(),
            },
        },
    )
}

fn render_chemistry_field<T: Render>(
    edit: &ChemistryEditView<'_>,
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let save = handlers.save_chemistry;
    let cancel = handlers.cancel_chemistry;
    design
        .card()
        .id("chemistry-inline-editor")
        .w(px(296.0))
        .p(px(8.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .cursor_default()
        .text_size(px(13.0))
        .on_click(|_, _, cx| cx.stop_propagation())
        .on_action(
            cx.listener(move |this, _: &gpui_kit::base::input::Escape, window, cx| {
                cancel(this, window, cx);
            }),
        )
        .child(
            Input::new(edit.input)
                .aria_label(m.preview.chemistry_input_aria.as_str())
                .small()
                .w_full()
                .font_family(MONO_FONT),
        )
        .when_some(edit.error, |field, error| {
            field.child(
                div()
                    .text_size(px(12.0))
                    .text_color(design.danger)
                    .child(error.to_owned()),
            )
        })
        .child(
            h_flex()
                .justify_end()
                .gap(px(6.0))
                .child(
                    Button::new("chemistry-cancel")
                        .ghost()
                        .label(m.common.cancel.as_str())
                        .on_click(cx.listener(move |this, _, window, cx| cancel(this, window, cx))),
                )
                .child(
                    Button::new("chemistry-save")
                        .primary()
                        .label(m.common.save.as_str())
                        .on_click(cx.listener(move |this, _, window, cx| save(this, window, cx))),
                ),
        )
        .into_any_element()
}

fn render_inline_command_popover<T: Render>(
    cmd: &InlineCommandState,
    suggestions: &[CommandSuggestion],
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &mut Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let commit = handlers.commit_inline_command;
    let cancel = handlers.cancel_inline_command;
    let visible = suggestions.iter().take(6).collect::<Vec<_>>();
    let selected_idx = if visible.is_empty() {
        0
    } else {
        cmd.selected_idx.min(visible.len() - 1)
    };

    let card = v_flex()
        .id("inline-command-popover")
        .occlude()
        .role(Role::Menu)
        .aria_label(m.preview.inline_cmd_menu_aria.as_str())
        .w(px(280.0))
        .max_w(px(280.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .bg(design.surface)
        .border_1()
        .border_color(design.stroke)
        .shadow(design.shadow16())
        .cursor_default()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(4.0))
                .mb(px(2.0))
                .border_b_1()
                .border_color(design.stroke)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(MONO_FONT)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(design.accent_text)
                        .child(format!("\\{}", cmd.query)),
                )
                .child(
                    div()
                        .id("inline-command-cancel")
                        .flex_shrink_0()
                        .px(px(4.0))
                        .py(px(1.0))
                        .rounded(px(3.0))
                        .text_size(px(11.0))
                        .text_color(design.text3)
                        .cursor_pointer()
                        .hover(move |style| style.bg(design.hover).text_color(design.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            cancel(this, cx);
                        }))
                        .child("Esc"),
                ),
        )
        .when(visible.is_empty(), |card| {
            card.child(
                div()
                    .px(px(8.0))
                    .py(px(8.0))
                    .text_size(px(12.0))
                    .text_color(design.text3)
                    .child(m.preview.inline_cmd_empty.as_str()),
            )
        })
        .when(!visible.is_empty(), |card| {
            card.child(
                v_flex()
                    .w_full()
                    .max_h(px(220.0))
                    .overflow_y_scrollbar()
                    .id("inline-command-scroll")
                    .children(visible.into_iter().enumerate().map(|(idx, item)| {
                        let is_selected = idx == selected_idx;
                        let cmd_label = inline_command_label(item.command, m);
                        h_flex()
                            .id(("inline-command-option", idx))
                            .role(Role::MenuItem)
                            .flex_shrink_0()
                            .w_full()
                            .min_w_0()
                            .h(px(30.0))
                            .px(px(8.0))
                            .gap(px(8.0))
                            .rounded(px(4.0))
                            .items_center()
                            .overflow_hidden()
                            .cursor_pointer()
                            .when(is_selected, |row| {
                                row.bg(design.accent_soft).when(design.is_hc, |row| {
                                    row.border_1().border_color(design.accent_line)
                                })
                            })
                            .when(!is_selected, |row| {
                                row.hover(move |style| style.bg(design.hover))
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                commit(this, idx, window, cx);
                            }))
                            .child(
                                div()
                                    .w(px(28.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(MATH_FONT)
                                    .text_size(px(15.0))
                                    .text_color(if is_selected {
                                        design.accent_text
                                    } else {
                                        design.text
                                    })
                                    .child(item.preview),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(MONO_FONT)
                                    .text_size(px(12.5))
                                    .font_weight(if is_selected {
                                        FontWeight::SEMIBOLD
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if is_selected {
                                        design.accent_text
                                    } else {
                                        design.command
                                    })
                                    .child(item.command),
                            )
                            .when(!cmd_label.is_empty(), |row| {
                                row.child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_right()
                                        .text_size(px(11.5))
                                        .text_color(design.text3)
                                        .child(cmd_label),
                                )
                            })
                    })),
            )
        });

    div()
        .absolute()
        .left_0()
        .bottom_0()
        .child(
            deferred(
                anchored()
                    .anchor(Anchor::BottomLeft)
                    .offset(point(px(16.0), px(-38.0)))
                    .snap_to_window_with_margin(px(8.0))
                    .child(card),
            )
            .with_priority(10),
        )
        .into_any_element()
}

fn render_paper_footer<T: Render>(
    data: &PreviewData<'_>,
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &mut Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let jump = handlers.jump_to_breadcrumb;
    let border_col = if design.is_hc {
        design.stroke.into()
    } else {
        gpui_kit::Hsla::from(design.stroke).opacity(0.6)
    };

    let mut crumbs = h_flex()
        .flex_1()
        .min_w_0()
        .flex_wrap()
        .items_center()
        .gap(px(4.0))
        .text_size(px(12.0));

    let at_root = data.breadcrumbs.len() <= 1;
    // At the top level the trail is just "Formula", which says nothing: show it only once the
    // cursor is inside a structure (Formula › Fraction › Numerator).
    if at_root {
    } else if data.breadcrumbs.is_empty() {
        crumbs = crumbs.child(
            div()
                .px(px(4.0))
                .py(px(2.0))
                .text_color(design.text3)
                .child(m.breadcrumbs.root.as_str()),
        );
    } else {
        for (idx, item) in data.breadcrumbs.iter().enumerate() {
            if idx > 0 {
                crumbs = crumbs.child(div().px(px(2.0)).text_color(design.text3).child("›"));
            }
            if item.is_current {
                crumbs = crumbs.child(
                    div()
                        .px(px(4.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .font_weight(if at_root {
                            FontWeight::NORMAL
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if at_root {
                            design.text3
                        } else if design.is_hc {
                            design.accent_text
                        } else {
                            design.text
                        })
                        .child(item.label),
                );
            } else {
                let target = item.target_cursor.clone();
                crumbs = crumbs.child(
                    div()
                        .id(("visual-breadcrumb", idx))
                        .px(px(4.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .text_color(design.text3)
                        .cursor_pointer()
                        .hover(move |style| style.bg(design.hover).text_color(design.text))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            jump(this, target.clone(), window, cx);
                        }))
                        .child(item.label),
                );
            }
        }
    }

    let hint_text = data
        .visual_focused
        .then_some(if data.inline_command.is_some() {
            m.preview.hint_inline_cmd.as_str()
        } else {
            m.preview.hint_visual_focus.as_str()
        });

    h_flex()
        .id("preview-paper-footer")
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .px(px(16.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(border_col)
        .bg(design.paper)
        .cursor_default()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(crumbs)
        .when_some(hint_text, |footer, hint| {
            footer.child(
                div()
                    .flex_shrink_0()
                    .text_size(px(12.0))
                    .text_color(design.text3)
                    .child(hint),
            )
        })
        .into_any_element()
}

fn toggled_control(
    id: impl Into<gpui_kit::ElementId>,
    active: bool,
    design: Design,
    cx: &App,
) -> Button {
    if active {
        Button::new(id)
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(design.subtle.into())
                    .foreground(if design.is_hc {
                        design.accent_text.into()
                    } else {
                        design.text.into()
                    })
                    .hover(design.hover.into())
                    .active(design.seg.into()),
            )
            .rounded(px(6.0))
            .border_1()
            .border_color(if design.is_hc {
                design.accent_line
            } else {
                design.stroke2
            })
            .text_size(px(13.0))
    } else {
        control(id, design, cx)
    }
}

fn render_align_segment_content(
    icon_name: IconName,
    selected: bool,
    design: Design,
) -> impl IntoElement {
    Icon::new(icon_name)
        .with_size(px(14.0))
        .text_color(if selected {
            if design.is_hc {
                design.accent_text
            } else {
                design.text
            }
        } else {
            design.text2
        })
}

fn render_editor_format_strip<T: Render>(
    data: &PreviewData<'_>,
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let on_toggle_rail = handlers.toggle_vertical_rail;
    let on_align = handlers.set_editor_align;
    let on_valign = handlers.set_editor_valign;
    let on_style = handlers.apply_text_style;
    let on_color = handlers.apply_color;
    let on_new_line = handlers.insert_new_line;
    let on_toggle_num = handlers.toggle_eq_number;

    let rail_btn = toggled_control("editor-toggle-rail", data.vertical_rail_visible, design, cx)
        .w(px(28.0))
        .h(px(28.0))
        .p_0()
        .flex_shrink_0()
        .accessibility_label(m.preview.toggle_rail.as_str())
        .tooltip(m.preview.toggle_rail.as_str())
        .child(
            Icon::new(IconName::PanelLeft)
                .with_size(px(16.0))
                .text_color(if data.vertical_rail_visible {
                    if design.is_hc {
                        design.accent_text
                    } else {
                        design.text
                    }
                } else {
                    design.text2
                }),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            on_toggle_rail(this, window, cx);
        }));

    let align_options = [
        (
            EditorAlign::Left,
            IconName::TextAlignStart,
            m.preview.align_left_tip.as_str(),
        ),
        (
            EditorAlign::Center,
            IconName::TextAlignCenter,
            m.preview.align_center_tip.as_str(),
        ),
        (
            EditorAlign::Right,
            IconName::TextAlignEnd,
            m.preview.align_right_tip.as_str(),
        ),
    ];

    let align_group =
        design
            .segmented()
            .id("editor-align-group")
            .role(Role::Group)
            .aria_label(m.preview.align_group_aria.as_str())
            .flex_shrink_0()
            .children(align_options.into_iter().enumerate().map(
                |(idx, (align, icon_name, tip))| {
                    let selected = data.editor_align == align;
                    design
                        .segment(("editor-align-btn", idx), selected)
                        .w(px(28.0))
                        .h(px(24.0))
                        .px(px(0.0))
                        .selected(selected)
                        .accessibility_label(tip)
                        .tooltip(tip)
                        .child(render_align_segment_content(icon_name, selected, design))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_align(this, align, window, cx);
                        }))
                },
            ));

    let valign_options = [
        (
            EditorVAlign::Top,
            IconName::AlignStartHorizontal,
            m.preview.valign_top_tooltip.as_str(),
        ),
        (
            EditorVAlign::Middle,
            IconName::AlignCenterHorizontal,
            m.preview.valign_middle_tooltip.as_str(),
        ),
        (
            EditorVAlign::Bottom,
            IconName::AlignEndHorizontal,
            m.preview.valign_bottom_tooltip.as_str(),
        ),
    ];

    let valign_group =
        design
            .segmented()
            .id("editor-valign-group")
            .role(Role::Group)
            .aria_label(m.preview.valign_group_aria.as_str())
            .flex_shrink_0()
            .children(valign_options.into_iter().enumerate().map(
                |(idx, (valign, icon_name, tip))| {
                    let selected = data.editor_valign == valign;
                    design
                        .segment(("editor-valign-btn", idx), selected)
                        .w(px(28.0))
                        .h(px(24.0))
                        .px(px(0.0))
                        .selected(selected)
                        .accessibility_label(tip)
                        .tooltip(tip)
                        .child(render_align_segment_content(icon_name, selected, design))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_valign(this, valign, window, cx);
                        }))
                },
            ));

    let style_buttons = h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(2.0))
        .child(
            control("editor-style-rm", design, cx)
                .h(px(28.0))
                .px(px(8.0))
                .font_family(MATH_FONT)
                .text_size(px(13.0))
                .text_color(design.text)
                .accessibility_label(m.preview.style_rm_tip.as_str())
                .tooltip(m.preview.style_rm_tip.as_str())
                .child("rm")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_style(this, "\\mathrm", window, cx);
                })),
        )
        .child(
            control("editor-style-bf", design, cx)
                .h(px(28.0))
                .px(px(8.0))
                .font_family(MATH_FONT)
                .text_size(px(13.0))
                .font_weight(FontWeight::BOLD)
                .text_color(design.text)
                .accessibility_label(m.preview.style_bf_tip.as_str())
                .tooltip(m.preview.style_bf_tip.as_str())
                .child("B")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_style(this, "\\mathbf", window, cx);
                })),
        )
        .child(
            control("editor-style-text", design, cx)
                .h(px(28.0))
                .px(px(8.0))
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design.text)
                .accessibility_label(m.preview.style_text_tip.as_str())
                .tooltip(m.preview.style_text_tip.as_str())
                .child("T")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_style(this, "\\text", window, cx);
                })),
        );

    let default_ink = if design.is_dark {
        0x00ED_EDED
    } else {
        0x0017_1717
    };
    let color_options: [(&'static str, u32, &'static str); 6] = [
        ("black", default_ink, m.preview.color_black_tip.as_str()),
        ("red", 0x00C5_0F1F, m.preview.color_red_tip.as_str()),
        ("blue", 0x000F_6CBD, m.preview.color_blue_tip.as_str()),
        ("green", 0x0010_7C10, m.preview.color_green_tip.as_str()),
        ("orange", 0x00CA_5010, m.preview.color_orange_tip.as_str()),
        ("purple", 0x0076_53A8, m.preview.color_purple_tip.as_str()),
    ];

    let color_group = h_flex()
        .id("editor-color-group")
        .role(Role::Group)
        .aria_label(m.preview.color_group_aria.as_str())
        .flex_shrink_0()
        .items_center()
        .gap(px(2.0))
        .children(
            color_options
                .into_iter()
                .enumerate()
                .map(|(idx, (name, hex, tip))| {
                    control(("editor-color", idx), design, cx)
                        .w(px(24.0))
                        .h(px(24.0))
                        .p_0()
                        .accessibility_label(tip)
                        .tooltip(tip)
                        .child(
                            div()
                                .size(px(12.0))
                                .rounded_full()
                                .bg(rgb(hex))
                                .border_1()
                                .border_color(design.stroke2),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_color(this, name, window, cx);
                        }))
                }),
        );

    let multiline_tools = h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.0))
        .child(
            control("editor-new-line", design, cx)
                .h(px(28.0))
                .px(px(8.0))
                .gap(px(6.0))
                .text_size(px(12.0))
                .text_color(design.text)
                .accessibility_label(m.preview.new_line_tip.as_str())
                .tooltip(m.preview.new_line_tip.as_str())
                .child(
                    Icon::new(IconName::CornerDownLeft)
                        .with_size(px(14.0))
                        .text_color(design.text2),
                )
                .child(m.preview.new_line_btn.as_str())
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_new_line(this, window, cx);
                })),
        )
        .child(
            toggled_control("editor-toggle-eq-num", data.show_eq_number, design, cx)
                .h(px(28.0))
                .px(px(8.0))
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(if data.show_eq_number {
                    if design.is_hc {
                        design.accent_text
                    } else {
                        design.text
                    }
                } else {
                    design.text2
                })
                .accessibility_label(m.preview.toggle_eq_number_tip.as_str())
                .tooltip(m.preview.toggle_eq_number_tip.as_str())
                .child("(1)")
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_toggle_num(this, window, cx);
                })),
        );

    h_flex()
        .id("preview-format-strip")
        .role(Role::Toolbar)
        .aria_label(m.preview.format_strip_aria.as_str())
        .h(px(40.0))
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .border_b_1()
        .border_color(design.stroke)
        .bg(design.subtle)
        .overflow_x_scroll()
        .child(rail_btn)
        .child(design.separator(16.0))
        .child(align_group)
        .child(design.separator(16.0))
        .child(valign_group)
        .child(design.separator(16.0))
        .child(style_buttons)
        .child(design.separator(16.0))
        .child(color_group)
        .child(design.separator(16.0))
        .child(multiline_tools)
}

fn render_vertical_rail<T: Render>(
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &mut Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let on_insert = handlers.insert_quick_template;
    let on_new_line = handlers.insert_new_line;

    let items: [(&'static str, &'static str, &'static str, &'static str); 8] = [
        (
            "rail-frac",
            "a/b",
            r"\frac{}{}",
            m.preview.rail_frac.as_str(),
        ),
        ("rail-sup", "xⁿ", "^{}", m.preview.rail_sup.as_str()),
        ("rail-sub", "xₙ", "_{}", m.preview.rail_sub.as_str()),
        ("rail-sqrt", "√", r"\sqrt{}", m.preview.rail_sqrt.as_str()),
        (
            "rail-delim",
            "( )",
            r"\left(  \right)",
            m.preview.rail_delim.as_str(),
        ),
        ("rail-int", "∫", r"\int_{}^{}", m.preview.rail_int.as_str()),
        ("rail-sum", "∑", r"\sum_{}^{}", m.preview.rail_sum.as_str()),
        (
            "rail-matrix",
            "[⋮]",
            r"\begin{bmatrix}  &  \\  &  \end{bmatrix}",
            m.preview.rail_matrix.as_str(),
        ),
    ];

    let mut rail = v_flex()
        .id("visual-quick-rail")
        .role(Role::Toolbar)
        .aria_label(m.preview.rail_aria.as_str())
        .flex_shrink_0()
        .w(px(44.0))
        .h_full()
        .min_h_0()
        .items_center()
        .py(px(8.0))
        .gap(px(4.0))
        .bg(design.surface)
        .border_r_1()
        .border_color(design.stroke)
        .overflow_y_scroll();

    for (id, glyph, template, tip) in items {
        rail = rail.child(
            control(id, design, cx)
                .flex_shrink_0()
                .w(px(32.0))
                .h(px(32.0))
                .p_0()
                .font_family(MATH_FONT)
                .text_size(px(14.0))
                .text_color(design.text)
                .accessibility_label(tip)
                .tooltip(tip)
                .child(glyph)
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_insert(this, glyph, template, window, cx);
                })),
        );
    }

    rail = rail
        .child(
            div()
                .w(px(24.0))
                .h(px(1.0))
                .my(px(4.0))
                .flex_shrink_0()
                .bg(design.stroke),
        )
        .child(
            control("rail-newline", design, cx)
                .flex_shrink_0()
                .w(px(32.0))
                .h(px(32.0))
                .p_0()
                .text_color(design.text2)
                .accessibility_label(m.preview.rail_newline.as_str())
                .tooltip(m.preview.rail_newline.as_str())
                .child(Icon::new(IconName::CornerDownLeft).with_size(px(16.0)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_new_line(this, window, cx);
                })),
        );

    rail.into_any_element()
}

fn is_multiline_root_ast(ast: Option<&MathNode>) -> bool {
    matches!(
        ast,
        Some(MathNode::Row(items))
            if items.len() == 1 && matches!(items.first(), Some(MathNode::AlignedArray { .. }))
    ) || matches!(ast, Some(MathNode::AlignedArray { .. }))
}

fn apply_editor_valign(child: AnyElement, valign: EditorVAlign) -> AnyElement {
    let wrapper = div().w_full().min_w_0().flex_shrink_0().child(child);
    match valign {
        EditorVAlign::Top => wrapper.mt_0(),
        EditorVAlign::Middle => wrapper.my_auto(),
        EditorVAlign::Bottom => wrapper.mt_auto(),
    }
    .into_any_element()
}

fn zoom_delta_from_scroll(delta: ScrollDelta, accum_px: &mut f32) -> i16 {
    const PX_PER_ZOOM_PERCENT: f32 = 4.0;
    match delta {
        ScrollDelta::Lines(pt) => {
            *accum_px = 0.0;
            if pt.y.abs() < f32::EPSILON {
                0
            } else {
                #[allow(clippy::cast_possible_truncation)]
                {
                    (pt.y * 10.0).round().clamp(-30.0, 30.0) as i16
                }
            }
        }
        ScrollDelta::Pixels(pt) => {
            let py = f32::from(pt.y);
            if py.abs() < f32::EPSILON {
                return 0;
            }
            if (py > 0.0 && *accum_px < 0.0) || (py < 0.0 && *accum_px > 0.0) {
                *accum_px = 0.0;
            }
            *accum_px += py;
            let steps = (*accum_px / PX_PER_ZOOM_PERCENT).trunc();
            if steps.abs() >= 1.0 {
                *accum_px -= steps * PX_PER_ZOOM_PERCENT;
                #[allow(clippy::cast_possible_truncation)]
                {
                    steps.clamp(-30.0, 30.0) as i16
                }
            } else {
                0
            }
        }
    }
}

fn zoom_delta_from_pinch(delta: f32, accum_pct: &mut f32) -> i16 {
    if delta.abs() < f32::EPSILON {
        return 0;
    }
    let pct = delta * 100.0;
    if (pct > 0.0 && *accum_pct < 0.0) || (pct < 0.0 && *accum_pct > 0.0) {
        *accum_pct = 0.0;
    }
    *accum_pct += pct;
    let steps = accum_pct.trunc();
    if steps.abs() >= 1.0 {
        *accum_pct -= steps;
        #[allow(clippy::cast_possible_truncation)]
        {
            steps.clamp(-30.0, 30.0) as i16
        }
    } else {
        0
    }
}

fn render_visual_preview<T: Render>(
    data: &PreviewData<'_>,
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &mut Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let _ = data.insert_mode;
    let hit_targets = Rc::new(MathHitTargets::default());
    let is_empty_canvas =
        data.ast.is_none() && data.unicode_math.is_empty() && data.inline_command.is_none();
    let chrome = cx
        .try_global::<WorkspaceChromeSnapshot>()
        .copied()
        .unwrap_or_default();
    let is_ppt = chrome.office_target == OfficeTarget::PowerPoint;
    let ppt_pt = if chrome.office_font_size_pt > 12.0 {
        chrome.office_font_size_pt
    } else {
        28.0
    };
    let font_family = math_font(data.font_choice, cx);

    let press_targets = hit_targets.clone();
    let click_targets = hit_targets.clone();
    let begin_drag = handlers.begin_drag;
    let extend_drag = handlers.extend_drag;
    let finish_drag = handlers.finish_drag;
    let on_slot = handlers.select_slot;
    let on_double = handlers.double_click;
    let on_triple = handlers.triple_click;
    let on_stage_click = handlers.visual_stage_click;
    let on_key_down = handlers.visual_key_down;
    let zoom_delta = handlers.zoom_delta;
    let show_number = data.show_eq_number && data.ast.is_some();
    let visual_focus = data.visual_focus_handle.clone();
    let editable = data.visual_editable;
    let is_multiline = is_multiline_root_ast(data.ast);

    let top_pad = if is_ppt { 48.0 } else { 24.0 };
    let bottom_pad = 24.0;

    let stage_body = if is_empty_canvas {
        let placeholder_line = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(4.0))
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(4.0))
            .when(data.visual_focused && editable, |line| {
                line.bg(design.active_line).when(design.is_hc, |line| {
                    line.border_1().border_color(design.accent_line)
                })
            })
            .child(
                div()
                    .w(px(2.0))
                    .h(px(28.0))
                    .rounded(px(1.0))
                    .bg(design.accent),
            )
            .child(
                div()
                    .font_family(font_family)
                    .text_size(px(26.0))
                    .line_height(px(34.0))
                    .text_color(design.ghost)
                    .child(m.preview.empty_canvas_placeholder.as_str()),
            );

        let aligned_line = match data.editor_align {
            EditorAlign::Left => div().w_full().flex().items_start().child(placeholder_line),
            EditorAlign::Center => div()
                .w_full()
                .flex()
                .items_center()
                .child(placeholder_line.mx_auto()),
            EditorAlign::Right => div()
                .w_full()
                .flex()
                .items_center()
                .child(placeholder_line.ml_auto()),
        };

        v_flex()
            .flex_shrink_0()
            .min_w_full()
            .min_h_full()
            .justify_start()
            .pt(px(top_pad))
            .pb(px(bottom_pad))
            .px(px(32.0))
            .child(apply_editor_valign(
                aligned_line.into_any_element(),
                data.editor_valign,
            ))
    } else {
        let stage_content = render_visual_stage_content(data, handlers, design, &hit_targets, cx);
        let content_row: AnyElement = if is_multiline {
            let multiline_row = h_flex().w_full().min_w_0().gap(px(16.0));
            let multiline_row = match data.editor_valign {
                EditorVAlign::Top => multiline_row.items_start(),
                EditorVAlign::Middle => multiline_row.items_center(),
                EditorVAlign::Bottom => multiline_row.items_end(),
            };
            multiline_row
                .child(div().flex_1().min_w_0().child(stage_content))
                .when(show_number, |row| {
                    let eq_num = div()
                        .flex_shrink_0()
                        .font_family(MATH_FONT)
                        .text_size(px(16.0))
                        .text_color(design.text2)
                        .child("(1)");
                    let eq_num = match data.editor_valign {
                        EditorVAlign::Top => eq_num.pt(px(6.0)),
                        EditorVAlign::Middle => eq_num,
                        EditorVAlign::Bottom => eq_num.pb(px(6.0)),
                    };
                    row.child(eq_num)
                })
                .into_any_element()
        } else {
            let aligned_formula = match data.editor_align {
                EditorAlign::Left => div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .justify_start()
                    .child(div().flex_shrink_0().child(stage_content)),
                EditorAlign::Center => div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(div().flex_shrink_0().mx_auto().child(stage_content)),
                EditorAlign::Right => div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .child(div().flex_shrink_0().ml_auto().child(stage_content)),
            };
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap(px(16.0))
                .rounded(px(4.0))
                .px(px(8.0))
                .py(px(4.0))
                .child(aligned_formula)
                .when(show_number, |row| {
                    row.child(
                        div()
                            .flex_shrink_0()
                            .font_family(MATH_FONT)
                            .text_size(px(16.0))
                            .text_color(design.text2)
                            .child("(1)"),
                    )
                })
                .into_any_element()
        };

        v_flex()
            .flex_shrink_0()
            .min_w_full()
            .min_h_full()
            .justify_start()
            .pt(px(top_pad))
            .pb(px(bottom_pad))
            .px(px(32.0))
            .child(apply_editor_valign(content_row, data.editor_valign))
    }
    .on_scroll(cx.listener(move |this, event: &ScrollEvent, window, cx| {
        if event.modifiers.platform || event.modifiers.control {
            thread_local! {
                static SCROLL_ZOOM_ACCUM: Cell<f32> = const { Cell::new(0.0) };
            }
            let delta = SCROLL_ZOOM_ACCUM.with(|cell| {
                let mut accum = cell.get();
                let step = zoom_delta_from_scroll(event.delta, &mut accum);
                cell.set(accum);
                step
            });
            if delta != 0 {
                zoom_delta(this, delta, window, cx);
            }
            cx.stop_propagation();
        }
    }))
    .on_pinch(cx.listener(move |this, event: &PinchEvent, window, cx| {
        thread_local! {
            static PINCH_ZOOM_ACCUM: Cell<f32> = const { Cell::new(0.0) };
        }
        let delta = PINCH_ZOOM_ACCUM.with(|cell| {
            let mut accum = cell.get();
            let step = zoom_delta_from_pinch(event.delta, &mut accum);
            cell.set(accum);
            step
        });
        if delta != 0 {
            zoom_delta(this, delta, window, cx);
        }
        cx.stop_propagation();
    }));

    let scroll_stage = div()
        .id("preview-visual-scroll")
        .when(editable, |paper| {
            paper.track_focus(data.visual_focus_handle)
        })
        .when(editable && data.chemistry_edit.is_none(), |paper| {
            paper
                .capture_any_mouse_down(cx.listener(move |this, event: &MouseDownEvent, _, _| {
                    if event.button == MouseButton::Left {
                        begin_drag(
                            this,
                            event.position,
                            press_targets.cursor_at(event.position, true),
                        );
                    }
                }))
                .on_mouse_move(
                    cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                        if event.dragging()
                            && let Some(cursor) = hit_targets.cursor_at(event.position, true)
                        {
                            extend_drag(this, event.position, cursor, window, cx);
                        }
                    }),
                )
                .capture_any_mouse_up(cx.listener(move |this, event: &MouseUpEvent, _, cx| {
                    if event.button == MouseButton::Left && finish_drag(this) {
                        cx.stop_propagation();
                    }
                }))
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, _| {
                        finish_drag(this);
                    }),
                )
        })
        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
            if editable && visual_focus.is_focused(window) {
                on_key_down(this, ev, window, cx);
            }
        }))
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if !editable {
                return;
            }
            if let Some(position) = event.mouse_position()
                && let Some(cursor) = click_targets.cursor_at(position, true)
            {
                let clicks = event.click_count();
                if clicks >= 3 {
                    on_triple(this, &cursor, window, cx);
                } else if clicks == 2 {
                    on_double(this, &cursor, window, cx);
                } else {
                    on_slot(this, cursor, event.modifiers().shift, window, cx);
                }
            } else {
                on_stage_click(this, window, cx);
            }
        }))
        .relative()
        .flex_1()
        .w_full()
        .min_h_0()
        .min_w_0()
        .overflow_scrollbar()
        .flex()
        .flex_col()
        .items_start()
        .when(editable, |paper| paper.cursor_text())
        .when(is_ppt, |paper| {
            paper.child(
                h_flex()
                    .id("ppt-slide-badge")
                    .absolute()
                    .left(px(16.0))
                    .top(px(10.0))
                    .h(px(24.0))
                    .px(px(8.0))
                    .gap(px(6.0))
                    .rounded(px(4.0))
                    .bg(design.subtle)
                    .when(design.is_hc, |badge| {
                        badge.border_1().border_color(design.stroke)
                    })
                    .text_size(px(12.0))
                    .text_color(design.text2)
                    .child(
                        Icon::new(IconName::Presentation)
                            .with_size(px(14.0))
                            .text_color(design.text2),
                    )
                    .child({
                        let pt_str = format_font_size_pt(ppt_pt);
                        fmt(&m.preview.ppt_slide_badge_fmt, &[("pt", pt_str.as_str())])
                    }),
            )
        })
        .child(stage_body);

    let inline_popover = data
        .inline_command
        .filter(|_| data.visual_focused && editable)
        .map(|cmd| {
            render_inline_command_popover(cmd, data.inline_suggestions, handlers, design, cx)
        });

    let document_sheet = v_flex()
        .relative()
        .flex_1()
        .h_full()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .bg(design.paper)
        .when(data.visual_focused && editable && design.is_hc, |sheet| {
            sheet.border_1().border_color(design.focus_ring())
        })
        .child(scroll_stage)
        .when_some(inline_popover, gpui_kit::ParentElement::child)
        .when(editable, |sheet| {
            sheet.child(render_paper_footer(data, handlers, design, cx))
        });

    h_flex()
        .flex_1()
        .size_full()
        .min_h_0()
        .min_w_0()
        .items_stretch()
        .overflow_hidden()
        .bg(design.paper)
        .when(data.vertical_rail_visible && editable, |row| {
            row.child(render_vertical_rail(handlers, design, cx))
        })
        .child(document_sheet)
        .into_any_element()
}

fn render_error_banner<T: Render>(
    error: &str,
    repair: Option<&str>,
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let repair_latex = handlers.repair;
    let dismiss_error = handlers.dismiss_error;
    let message = match error.split_once(": ") {
        Some((heading, detail)) => h_flex()
            .flex_wrap()
            .gap(px(4.0))
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{heading}:")),
            )
            .child(div().min_w_0().child(detail.to_owned())),
        None => div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(error.to_owned()),
    };
    h_flex()
        .id("preview-error-banner")
        .role(Role::Alert)
        .min_h(px(40.0))
        .gap(px(10.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .py(px(6.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(design.danger_line)
        .bg(design.danger_soft)
        .text_size(px(13.0))
        .text_color(design.text)
        .child(preview_icon(IconName::CircleAlert, 18.0).text_color(design.destructive))
        .child(message.flex_1().min_w_0())
        .when_some(repair, |banner, latex| {
            let latex = latex.to_owned();
            banner.child(
                Button::new("preview-repair")
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(design.destructive.into())
                            .hover(design.hover.into())
                            .active(design.seg.into()),
                    )
                    .rounded(px(4.0))
                    .h(px(28.0))
                    .px(px(10.0))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(design.destructive)
                    .label(m.preview.error_auto_fix.as_str())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        repair_latex(this, &latex, window, cx);
                    })),
            )
        })
        .child(
            control("preview-hide-error", design, cx)
                .size(px(28.0))
                .p_0()
                .accessibility_label(m.preview.dismiss_notice.as_str())
                .tooltip(m.preview.dismiss_notice.as_str())
                .child(preview_icon(IconName::Close, 14.0).text_color(design.text2))
                .on_click(cx.listener(move |this, _, window, cx| dismiss_error(this, window, cx))),
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum XmlTokenKind {
    Plain,
    TagName,
    AttrName,
    AttrValue,
}

fn format_xml_lines(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.lines().count() >= 3 {
        return trimmed.lines().map(ToOwned::to_owned).collect();
    }

    let mut lines = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let bytes = trimmed.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            let is_closing = i + 1 < bytes.len() && bytes[i + 1] == b'/';
            let Some(rel_end) = trimmed[i..].find('>') else {
                current.push_str(&trimmed[i..]);
                break;
            };
            let end = i + rel_end;
            let tag = &trimmed[i..=end];
            let is_self_closing =
                tag.ends_with("/>") || tag.starts_with("<?") || tag.starts_with("<!");

            if is_closing {
                if !current.trim().is_empty() {
                    current.push_str(tag);
                    lines.push(current);
                    current = String::new();
                    depth = depth.saturating_sub(1);
                } else {
                    depth = depth.saturating_sub(1);
                    let mut line = "  ".repeat(depth);
                    line.push_str(tag);
                    lines.push(line);
                }
            } else {
                if !current.trim().is_empty() {
                    lines.push(current);
                    current = String::new();
                }
                let next_is_text_then_close = !is_self_closing
                    && trimmed.get(end + 1..).is_some_and(|rest| {
                        let next_lt = rest.find('<');
                        match next_lt {
                            Some(pos) if pos > 0 => rest[pos..].starts_with("</"),
                            _ => false,
                        }
                    });
                let mut line = "  ".repeat(depth);
                line.push_str(tag);
                if is_self_closing {
                    lines.push(line);
                } else if next_is_text_then_close {
                    current = line;
                    depth += 1;
                } else {
                    lines.push(line);
                    depth += 1;
                }
            }
            i = end + 1;
        } else {
            let next_lt = trimmed[i..].find('<').map_or(trimmed.len(), |pos| i + pos);
            let text = &trimmed[i..next_lt];
            if !text.trim().is_empty() {
                if current.is_empty() {
                    current = "  ".repeat(depth);
                }
                current.push_str(text.trim());
            }
            i = next_lt;
        }
    }
    if !current.trim().is_empty() {
        lines.push(current);
    }
    lines
}

fn tokenize_xml_line(line: &str) -> Vec<(XmlTokenKind, String)> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        if chars[i] == '<' {
            let mut prefix = String::from("<");
            i += 1;
            if i < chars.len() && matches!(chars[i], '/' | '?' | '!') {
                prefix.push(chars[i]);
                i += 1;
            }
            tokens.push((XmlTokenKind::Plain, prefix));

            let name_start = i;
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !matches!(chars[i], '>' | '/' | '=')
            {
                i += 1;
            }
            if i > name_start {
                tokens.push((XmlTokenKind::TagName, chars[name_start..i].iter().collect()));
            }

            while i < chars.len() && chars[i] != '>' {
                if chars[i].is_whitespace() {
                    let ws_start = i;
                    while i < chars.len() && chars[i].is_whitespace() {
                        i += 1;
                    }
                    tokens.push((XmlTokenKind::Plain, chars[ws_start..i].iter().collect()));
                } else if chars[i] == '/' || chars[i] == '?' {
                    tokens.push((XmlTokenKind::Plain, chars[i].to_string()));
                    i += 1;
                } else if chars[i] == '"' || chars[i] == '\'' {
                    let quote = chars[i];
                    let val_start = i;
                    i += 1;
                    while i < chars.len() && chars[i] != quote {
                        i += 1;
                    }
                    if i < chars.len() {
                        i += 1;
                    }
                    tokens.push((
                        XmlTokenKind::AttrValue,
                        chars[val_start..i].iter().collect(),
                    ));
                } else if chars[i] == '=' {
                    tokens.push((XmlTokenKind::Plain, "=".to_owned()));
                    i += 1;
                } else {
                    let attr_start = i;
                    while i < chars.len()
                        && !chars[i].is_whitespace()
                        && !matches!(chars[i], '=' | '>' | '/' | '"' | '\'')
                    {
                        i += 1;
                    }
                    tokens.push((
                        XmlTokenKind::AttrName,
                        chars[attr_start..i].iter().collect(),
                    ));
                }
            }

            if i < chars.len() && chars[i] == '>' {
                tokens.push((XmlTokenKind::Plain, ">".to_owned()));
                i += 1;
            }
        } else {
            let text_start = i;
            while i < chars.len() && chars[i] != '<' {
                i += 1;
            }
            tokens.push((XmlTokenKind::Plain, chars[text_start..i].iter().collect()));
        }
    }

    tokens
}

fn render_code_preview<T: Render>(
    raw_markup: &SharedString,
    format: CopyFormat,
    on_copy: fn(&mut T, CopyFormat, &mut Window, &mut Context<T>),
    design: Design,
    cx: &mut Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let (title, copy_label) = match format {
        CopyFormat::Omml => (m.preview.tab_omml.as_str(), m.preview.copy_omml.as_str()),
        CopyFormat::MathMl => (
            m.preview.tab_mathml.as_str(),
            m.preview.copy_mathml.as_str(),
        ),
        CopyFormat::Latex => (m.common.latex.as_str(), m.preview.copy_latex.as_str()),
        CopyFormat::Svg => ("SVG", m.preview.copy_svg.as_str()),
    };
    let formatted_lines = format_xml_lines(raw_markup);
    let has_code = !formatted_lines.is_empty();
    let line_count = formatted_lines.len().max(1);

    let sub_header = h_flex()
        .min_h(px(40.0))
        .flex_shrink_0()
        .flex_wrap()
        .items_center()
        .gap(px(10.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .py(px(4.0))
        .border_b_1()
        .border_color(design.stroke)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(design.text)
                .child(title),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(design.text3)
                .child(m.preview.readonly_subtitle.as_str()),
        )
        .child(div().flex_1())
        .child(
            control("preview-copy-xml", design, cx)
                .h(px(28.0))
                .px(px(10.0))
                .gap(px(6.0))
                .text_color(design.text)
                .bg(design.surface)
                .border_1()
                .border_color(design.stroke2)
                .child(preview_icon(IconName::Copy, 16.0).text_color(design.text))
                .child(copy_label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_copy(this, format, window, cx);
                })),
        );

    let gutter = v_flex()
        .flex_shrink_0()
        .w(px(40.0))
        .py(px(6.0))
        .pr(px(8.0))
        .items_end()
        .font_family(MONO_FONT)
        .text_size(px(11.5))
        .line_height(px(17.0))
        .text_color(design.text3)
        .children((1..=line_count).map(|num| {
            div()
                .flex_shrink_0()
                .h(px(17.0))
                .line_height(px(17.0))
                .child(num.to_string())
        }));

    let code_column = v_flex()
        .flex_shrink_0()
        .py(px(6.0))
        .font_family(MONO_FONT)
        .text_size(px(12.0))
        .line_height(px(17.0))
        .text_color(design.text)
        .when(!has_code, |col| {
            col.child(
                div()
                    .flex_shrink_0()
                    .pl(px(10.0))
                    .h(px(17.0))
                    .line_height(px(17.0))
                    .text_color(design.text3)
                    .child(m.preview.empty_code.as_str()),
            )
        })
        .when(has_code, |col| {
            col.children(formatted_lines.into_iter().map(|line| {
                let tokens = tokenize_xml_line(&line);
                h_flex()
                    .flex_shrink_0()
                    .pl(px(10.0))
                    .pr(px(16.0))
                    .h(px(17.0))
                    .line_height(px(17.0))
                    .whitespace_nowrap()
                    .children(tokens.into_iter().map(|(kind, text)| {
                        let color = match kind {
                            XmlTokenKind::Plain => design.text,
                            XmlTokenKind::TagName => design.command,
                            XmlTokenKind::AttrName => design.brace,
                            XmlTokenKind::AttrValue => design.number,
                        };
                        div().flex_shrink_0().text_color(color).child(text)
                    }))
            }))
        });

    let code_body = h_flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .items_start()
        .overflow_scrollbar()
        .id("preview-code-scroll")
        .child(gutter)
        .child(code_column);

    let card = v_flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .bg(design.paper)
        .border_1()
        .border_color(design.stroke)
        .rounded(px(6.0))
        .when(!design.is_hc, |card| {
            card.shadow(vec![design.drop_shadow(2.0, 4.0)])
        })
        .overflow_hidden()
        .child(sub_header)
        .child(code_body);

    v_flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .p(px(12.0))
        .bg(design.canvas)
        .child(card)
        .into_any_element()
}

fn dismiss_font_popover(popover: &WeakEntity<PopoverState>, window: &mut Window, cx: &mut App) {
    if let Some(popover) = popover.upgrade() {
        popover.update(cx, |state, cx| state.dismiss(window, cx));
    }
}

fn render_font_selector<T: Render>(
    current_font: MathFontChoice,
    on_select: fn(&mut T, MathFontChoice, &mut Window, &mut Context<T>),
    design: Design,
    cx: &Context<T>,
) -> impl IntoElement {
    const FONT_ORDER: [MathFontChoice; 4] = [
        MathFontChoice::CambriaMath,
        MathFontChoice::SystemSerif,
        MathFontChoice::StixTwo,
        MathFontChoice::TimesNewRoman,
    ];
    let m = tr(cx);
    let weak = cx.entity().downgrade();
    let trigger_font = math_font(current_font, cx);

    let trigger = control("math-font-menu", design, cx)
        .h(px(32.0))
        .min_w(px(124.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .gap(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .font_family(trigger_font)
        .text_size(px(13.0))
        .text_color(design.text)
        .accessibility_label(m.preview.choose_math_font.as_str())
        .child(
            div()
                .font_family(trigger_font)
                .text_size(px(13.0))
                .line_height(px(18.0))
                .child(current_font.label()),
        )
        .child(preview_icon(IconName::ChevronDown, 14.0).text_color(design.text2));

    let popover = Popover::new("math-font-popover")
        .appearance(false)
        .anchor(Anchor::TopLeft)
        .offset(px(6.0))
        .trigger(trigger)
        .content(move |_, _, cx| {
            let popover_state = cx.entity().downgrade();
            let design = Design::get(cx);
            let m = tr(cx);
            v_flex()
                .id("math-font-listbox")
                .role(Role::Menu)
                .aria_label(m.preview.math_font_label.as_str())
                .w(px(280.0))
                .p(px(4.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(design.stroke)
                .bg(design.surface)
                .shadow(design.shadow8())
                .child(
                    v_flex()
                        .w_full()
                        .max_h(px(260.0))
                        .overflow_y_scrollbar()
                        .id("math-font-scroll")
                        .children(FONT_ORDER.into_iter().enumerate().map(|(index, choice)| {
                            let weak_item = weak.clone();
                            let popover_item = popover_state.clone();
                            let selected = choice == current_font;
                            let row_font = math_font(choice, cx);

                            let mut variant = ButtonCustomVariant::new(cx)
                                .foreground(design.text.into())
                                .hover(design.hover.into())
                                .active(design.subtle.into());
                            if selected {
                                variant = variant
                                    .color(design.accent_soft.into())
                                    .hover(design.accent_soft.into());
                            }

                            Button::new(("math-font-option", index))
                                .custom(variant)
                                .role(Role::MenuItem)
                                .flex_shrink_0()
                                .w_full()
                                .h(px(40.0))
                                .px(px(10.0))
                                .rounded(px(4.0))
                                .when(selected && design.is_hc, |btn| {
                                    btn.border_1().border_color(design.accent_line)
                                })
                                .accessibility_label(choice.label())
                                .child(
                                    h_flex()
                                        .w_full()
                                        .min_w_0()
                                        .items_center()
                                        .gap(px(10.0))
                                        .child(if selected {
                                            preview_icon(IconName::Check, 14.0)
                                                .text_color(design.accent_text)
                                                .into_any_element()
                                        } else {
                                            div().w(px(14.0)).flex_shrink_0().into_any_element()
                                        })
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .font_family(row_font)
                                                .text_size(px(15.0))
                                                .text_color(design.text)
                                                .child(choice.label()),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .font_family(row_font)
                                                .text_size(px(17.0))
                                                .text_color(design.text2)
                                                .child("∫ ")
                                                .child(div().italic().child("x"))
                                                .child("² d")
                                                .child(div().italic().child("x")),
                                        ),
                                )
                                .on_click(move |_, window, app| {
                                    dismiss_font_popover(&popover_item, window, app);
                                    if let Some(view) = weak_item.upgrade() {
                                        view.update(app, |this, cx| {
                                            on_select(this, choice, window, cx);
                                        });
                                    }
                                })
                        })),
                )
        });

    h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(6.0))
        .text_color(design.text2)
        .child(m.preview.math_font_label.as_str())
        .child(popover)
}

fn render_zoom<T: Render>(
    percent: u16,
    handlers: &PreviewHandlers<T>,
    design: Design,
    cx: &Context<T>,
) -> impl IntoElement {
    let m = tr(cx);
    let zoom_delta = handlers.zoom_delta;
    let zoom_reset = handlers.zoom_reset;
    h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.0))
        .child(
            design
                .icon_button(
                    "zoom-out",
                    Icon::new(IconName::Minus),
                    m.preview.zoom_out.as_str(),
                    32.0,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    zoom_delta(this, -15, window, cx);
                })),
        )
        .child(
            div()
                .min_w(px(48.0))
                .text_center()
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(design.text2)
                .child(format!("{percent}%")),
        )
        .child(
            design
                .icon_button(
                    "zoom-in",
                    Icon::new(IconName::Plus),
                    m.preview.zoom_in.as_str(),
                    32.0,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    zoom_delta(this, 15, window, cx);
                })),
        )
        .child(
            design
                .icon_button(
                    "zoom-reset",
                    Icon::new(IconName::Scan),
                    m.preview.zoom_fit.as_str(),
                    32.0,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    zoom_reset(this, window, cx);
                })),
        )
}

fn matrix_brackets(kind: MatrixKind, m: &'static Messages) -> (&'static str, &'static str) {
    match kind {
        MatrixKind::Plain => ("· ·", m.ribbon.mat_plain.as_str()),
        MatrixKind::Parentheses => ("( )", m.ribbon.mat_paren.as_str()),
        MatrixKind::Brackets => ("[ ]", m.ribbon.mat_bracket.as_str()),
        MatrixKind::Braces => ("{ }", m.ribbon.mat_brace.as_str()),
        MatrixKind::VerticalBars => ("| |", m.ribbon.mat_det.as_str()),
        MatrixKind::DoubleVerticalBars => ("‖ ‖", m.ribbon.mat_norm.as_str()),
        MatrixKind::Cases => ("{", m.ribbon.sys_piecewise.as_str()),
    }
}

fn render_matrix_toolbar<T: Render>(
    kind: Option<MatrixKind>,
    on_edit: fn(&mut T, MatrixEditOp, &mut Window, &mut Context<T>),
    design: Design,
    cx: &Context<T>,
) -> AnyElement {
    let m = tr(cx);
    let buttons = [
        (
            "mat-add-row",
            MatrixEditOp::AddRow,
            IconName::Plus,
            m.preview.matrix_row_short.as_str(),
            m.preview.matrix_add_row.as_str(),
        ),
        (
            "mat-rm-row",
            MatrixEditOp::RemoveRow,
            IconName::Minus,
            m.preview.matrix_row_short.as_str(),
            m.preview.matrix_del_row.as_str(),
        ),
        (
            "mat-add-col",
            MatrixEditOp::AddCol,
            IconName::Plus,
            m.preview.matrix_col_short.as_str(),
            m.preview.matrix_add_col.as_str(),
        ),
        (
            "mat-rm-col",
            MatrixEditOp::RemoveCol,
            IconName::Minus,
            m.preview.matrix_col_short.as_str(),
            m.preview.matrix_del_col.as_str(),
        ),
    ];
    let mut toolbar = h_flex()
        .flex_shrink_0()
        .items_center()
        .p(px(4.0))
        .gap(px(2.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .shadow(design.shadow8())
        .line_height(px(16.0))
        .text_color(design.text);

    for (id, op, icon, label, action) in buttons {
        toolbar = toolbar.child(
            control(id, design, cx)
                .h(px(26.0))
                .px(px(6.0))
                .gap(px(4.0))
                .text_size(px(12.0))
                .text_color(design.text)
                .accessibility_label(action)
                .tooltip(action)
                .child(preview_icon(icon, 14.0).text_color(design.text))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    on_edit(this, op, window, cx);
                })),
        );
    }

    if let Some(current) = kind {
        let weak = cx.entity().downgrade();
        let kinds = [
            MatrixKind::Plain,
            MatrixKind::Parentheses,
            MatrixKind::Brackets,
            MatrixKind::Braces,
            MatrixKind::VerticalBars,
            MatrixKind::DoubleVerticalBars,
            MatrixKind::Cases,
        ];
        toolbar = toolbar
            .child(
                div()
                    .w(px(1.0))
                    .h(px(18.0))
                    .flex_shrink_0()
                    .bg(design.stroke),
            )
            .child(
                control("math-matrix-brackets", design, cx)
                    .h(px(26.0))
                    .pl(px(8.0))
                    .pr(px(4.0))
                    .gap(px(2.0))
                    .font_family(MATH_FONT)
                    .text_size(px(14.0))
                    .text_color(design.text)
                    .accessibility_label(m.preview.matrix_bracket_style.as_str())
                    .child(matrix_brackets(current, m).0)
                    .child(preview_icon(IconName::ChevronDown, 12.0))
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                        let m = tr(cx);
                        kinds.into_iter().fold(menu, |menu, kind| {
                            let weak_item = weak.clone();
                            menu.item(
                                PopupMenuItem::new(matrix_brackets(kind, m).1)
                                    .checked(kind == current)
                                    .on_click(move |_, window, app| {
                                        if let Some(view) = weak_item.upgrade() {
                                            view.update(app, |this, cx| {
                                                on_edit(
                                                    this,
                                                    MatrixEditOp::SetKind(kind),
                                                    window,
                                                    cx,
                                                );
                                            });
                                        }
                                    }),
                            )
                        })
                    }),
            );
    }
    toolbar
        .id("visual-matrix-tools")
        .role(Role::Toolbar)
        .aria_label(m.preview.matrix_toolbar_label.as_str())
        .on_click(|_, _, cx| cx.stop_propagation())
        .into_any_element()
}

/// Renders the interactive 2D equation canvas, XML views, and optional custom stage body (Graph / Variation Table).
pub(crate) fn render_preview_panel<T: Render>(
    data: &PreviewData<'_>,
    handlers: &PreviewHandlers<T>,
    custom_body: Option<AnyElement>,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let design = Design::get(cx);
    let m = tr(cx);
    let on_select_tab = handlers.select_tab;

    let body = match data.active_tab {
        PreviewTab::Visual => render_visual_preview(data, handlers, design, cx),
        PreviewTab::Omml => render_code_preview(
            data.omml,
            CopyFormat::Omml,
            handlers.copy_format,
            design,
            cx,
        ),
        PreviewTab::MathMl => render_code_preview(
            data.mathml,
            CopyFormat::MathMl,
            handlers.copy_format,
            design,
            cx,
        ),
        PreviewTab::Graph | PreviewTab::VariationTable => custom_body.unwrap_or_else(|| {
            div()
                .flex_1()
                .size_full()
                .min_h_0()
                .min_w_0()
                .bg(design.canvas)
                .into_any_element()
        }),
    };

    let tabs = design
        .segmented()
        .id("preview-view-tabs")
        .role(Role::TabList)
        .aria_label(m.preview.view_mode_aria.as_str())
        .flex_shrink_0()
        .children(PreviewTab::ALL.into_iter().enumerate().map(|(index, tab)| {
            let selected = tab == data.active_tab;
            let tab_label = tab.label(m);
            let btn = design
                .segment(("preview-tab", index), selected)
                .h(px(26.0))
                .role(Role::Tab)
                .selected(selected)
                .accessibility_label(tab_label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_select_tab(this, tab, window, cx);
                }));
            if tab == PreviewTab::Graph {
                btn.child(
                    h_flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            Icon::new(IconName::ChartSpline)
                                .with_size(px(16.0))
                                .text_color(if selected {
                                    if design.is_hc {
                                        design.accent_text
                                    } else {
                                        design.text
                                    }
                                } else {
                                    design.text2
                                }),
                        )
                        .child(tab_label),
                )
            } else {
                btn.label(tab_label)
            }
        }));

    let mut header = h_flex()
        .min_h(px(44.0))
        .flex_shrink_0()
        .flex_wrap()
        .items_center()
        .gap(px(12.0))
        .px(px(12.0))
        .py(px(8.0))
        .border_b_1()
        .border_color(design.stroke)
        .text_size(px(13.0))
        .child(tabs);
    if data.active_tab == PreviewTab::Visual {
        header = header
            .child(design.separator(20.0))
            .child(render_font_selector(
                data.font_choice,
                handlers.select_font,
                design,
                cx,
            ))
            .child(div().flex_1())
            .child(render_zoom(data.zoom_percent, handlers, design, cx));
    }

    let show_equation_error = matches!(
        data.active_tab,
        PreviewTab::Visual | PreviewTab::Omml | PreviewTab::MathMl
    );

    let format_strip = (data.active_tab == PreviewTab::Visual)
        .then(|| render_editor_format_strip(data, handlers, design, cx));

    design
        .card()
        .size_full()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .child(header)
        .when_some(format_strip, gpui_kit::ParentElement::child)
        .when_some(
            data.syntax_error.filter(|_| show_equation_error),
            |panel, error| {
                panel.child(
                    div()
                        .flex_shrink_0()
                        .px(px(20.0))
                        .pt(px(16.0))
                        .bg(design.paper)
                        .child(render_error_banner(
                            error,
                            data.repair_latex,
                            handlers,
                            design,
                            cx,
                        )),
                )
            },
        )
        .child(body)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{ScrollDelta, point, px};

    use crate::i18n::{Locale, tr_for};

    use super::{
        XmlTokenKind, brace_repair_candidate, format_font_size_pt, format_xml_lines,
        inline_command_label, tokenize_xml_line, zoom_delta_from_pinch, zoom_delta_from_scroll,
    };

    #[test]
    fn proposes_only_missing_unescaped_group_closers() {
        assert_eq!(
            brace_repair_candidate(r"\frac{a}{b  ").as_deref(),
            Some(r"\frac{a}{b}  ")
        );
        assert_eq!(
            brace_repair_candidate(r"x_{\sqrt{b").as_deref(),
            Some(r"x_{\sqrt{b}}")
        );
        assert_eq!(brace_repair_candidate(r"\left\{x\right\}"), None);
        assert_eq!(brace_repair_candidate("}{a"), None);
        assert_eq!(brace_repair_candidate(r"{a\"), None);
    }

    #[test]
    fn formats_and_tokenizes_omml_and_mathml_lines() {
        let xml = r#"<math display="block"><mi mathvariant="bold">M</mi><mo>=</mo></math>"#;
        let lines = format_xml_lines(xml);
        assert!(lines.len() >= 3);
        assert_eq!(lines[0], r#"<math display="block">"#);

        let tokens = tokenize_xml_line(&lines[0]);
        assert!(tokens.contains(&(XmlTokenKind::TagName, "math".to_owned())));
        assert!(tokens.contains(&(XmlTokenKind::AttrName, "display".to_owned())));
        assert!(tokens.contains(&(XmlTokenKind::AttrValue, "\"block\"".to_owned())));
    }

    #[test]
    fn formats_font_size_pt_cleanly() {
        assert_eq!(format_font_size_pt(12.0), "12");
        assert_eq!(format_font_size_pt(28.0), "28");
        assert_eq!(format_font_size_pt(12.5), "12.5");
        assert_eq!(format_font_size_pt(0.0), "12");
    }

    #[test]
    fn resolves_localized_labels_for_inline_commands() {
        let vi = tr_for(Locale::Vi);
        assert_eq!(inline_command_label("\\frac", vi), "Phân số");
        assert_eq!(inline_command_label("\\sqrt", vi), "Căn bậc hai");
        assert_eq!(inline_command_label("\\int", vi), "Tích phân");
        assert!(!inline_command_label("\\alpha", vi).is_empty());

        let en = tr_for(Locale::En);
        assert_eq!(inline_command_label("\\frac", en), "Fraction");
        assert_eq!(inline_command_label("\\sqrt", en), "Square root");
        assert_eq!(inline_command_label("\\int", en), "Integral");
    }

    #[test]
    fn converts_scroll_and_pinch_deltas_to_zoom_steps() {
        let mut accum = 0.0;
        assert_eq!(
            zoom_delta_from_scroll(ScrollDelta::Lines(point(0.0, 1.0)), &mut accum),
            10
        );
        assert_eq!(
            zoom_delta_from_scroll(ScrollDelta::Lines(point(0.0, -1.0)), &mut accum),
            -10
        );

        assert_eq!(
            zoom_delta_from_scroll(ScrollDelta::Pixels(point(px(0.0), px(2.0))), &mut accum),
            0
        );
        assert_eq!(
            zoom_delta_from_scroll(ScrollDelta::Pixels(point(px(0.0), px(6.0))), &mut accum),
            2
        );
        // Reversing direction discards residual accumulator immediately.
        assert_eq!(
            zoom_delta_from_scroll(ScrollDelta::Pixels(point(px(0.0), px(-4.0))), &mut accum),
            -1
        );

        let mut pinch_accum = 0.0;
        assert_eq!(zoom_delta_from_pinch(0.005, &mut pinch_accum), 0);
        assert_eq!(zoom_delta_from_pinch(0.01, &mut pinch_accum), 1);
        assert_eq!(zoom_delta_from_pinch(-0.12, &mut pinch_accum), -12);
    }
}
