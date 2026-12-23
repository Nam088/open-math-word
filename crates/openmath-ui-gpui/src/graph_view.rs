#![allow(clippy::large_types_passed_by_value)]

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Context, Corners, Edges, ElementId,
    FontStyle, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, PathBuilder, Pixels, Point, Role, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, Window, canvas, div, point,
    px, quad, size, transparent_black,
};

use crate::design::{Design, MATH_FONT, MONO_FONT};
use crate::graph_eval::{
    GRAPH_EXAMPLES, GraphAnalysis, GraphCurve, GraphExample, GraphMode, GraphParameter, GraphState,
    MAX_TOTAL_CURVES, MAX_VISIBLE_CURVES, ParsedCurve, SampledCurve, analyze_graph_for, axis_ticks,
    curve_color, export_graph_svg_for, format_curve_display, format_vi_compact, format_vi_fixed,
    is_implicit_curve_input, normalize_math_input, validate_domain_for,
};
use crate::graph_exam::{
    Features, Label, curve_name_positions, exam_features, exam_plot_box, with_origin_in_view,
};
use crate::i18n::{Locale, Messages, current_locale, fmt, tr};
use crate::workspace_view::{EquationWorkspace, StatusLevel};

const PLOT_PAD_LEFT: f32 = 40.0;
const PLOT_PAD_RIGHT: f32 = 16.0;
const PLOT_PAD_TOP: f32 = 16.0;
const PLOT_PAD_BOTTOM: f32 = 24.0;
const MAX_CURVE_LABELS: [&str; 6] = ["f(x)", "g(x)", "h(x)", "k(x)", "p(x)", "q(x)"];

/// Generates a standalone `680x300` SVG document representing the current graph state
/// with optional transparent background, using [`Locale::Vi`] for metadata.
#[must_use]
#[allow(clippy::large_types_passed_by_value, dead_code)]
pub(crate) fn export_graph_svg_with_options(
    state: &GraphState,
    style: Design,
    transparent_bg: bool,
) -> String {
    export_graph_svg_with_options_for(state, style, Locale::Vi, transparent_bg)
}

/// Generates a standalone `680x300` SVG document representing the current graph state
/// localized for `locale` with optional transparent background.
#[must_use]
#[allow(clippy::large_types_passed_by_value)]
pub(crate) fn export_graph_svg_with_options_for(
    state: &GraphState,
    style: Design,
    locale: Locale,
    transparent_bg: bool,
) -> String {
    let svg = export_graph_svg_for(state, style, locale);
    if !transparent_bg {
        return svg;
    }
    let mut out = String::with_capacity(svg.len());
    for line in svg.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with(r#"<rect x="0" y="0" width="680" height="300" fill=""#) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Renders the full v2.1 Graph View inside the preview card body (Artboards 04, 21, 33, 35).
pub(crate) fn render_graph_view(
    workspace: &mut EquationWorkspace,
    _window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let design = Design::get(cx);
    if workspace.graph_state.curves.is_empty() {
        workspace.graph_state.selected_idx = 0;
    } else if workspace.graph_state.selected_idx >= workspace.graph_state.curves.len() {
        workspace.graph_state.selected_idx = workspace.graph_state.curves.len() - 1;
    }

    let locale = current_locale(cx);
    workspace.graph_state.sync_parameters(locale);
    // Exam style always shows `O`, so it samples the domain widened to contain it.
    let analysis = Rc::new(if workspace.graph_state.exam_style {
        analyze_graph_for(&with_origin_in_view(&workspace.graph_state), locale)
    } else {
        analyze_graph_for(&workspace.graph_state, locale)
    });
    let left_panel = render_left_panel(workspace, &analysis, design, cx);
    let right_panel = render_right_panel(workspace, &analysis, design, cx);

    h_flex()
        .size_full()
        .flex_1()
        .min_h_0()
        .gap(px(12.0))
        .p(px(12.0))
        .bg(design.canvas)
        .child(left_panel)
        .child(right_panel)
        .into_any_element()
}

#[allow(clippy::too_many_lines)]
fn render_left_panel(
    workspace: &EquationWorkspace,
    analysis: &GraphAnalysis,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let mode = workspace.graph_state.mode;
    let selected_idx = workspace.graph_state.selected_idx;
    let curves_len = workspace.graph_state.curves.len();
    let is_empty = curves_len == 0;
    let examples_open = workspace.graph_state.examples_open;
    let at_visible_cap = analysis.visible_count >= MAX_VISIBLE_CURVES;
    let at_total_cap = curves_len >= MAX_TOTAL_CURVES;
    let add_disabled = at_visible_cap || at_total_cap;

    let selected_sampled = analysis.curves.get(selected_idx);
    let selected_error = selected_sampled.and_then(|s| s.error.as_ref());
    let selected_note = selected_sampled.and_then(|s| s.discontinuity_note.as_deref());
    let selected_curve = workspace.graph_state.curves.get(selected_idx);
    let selected_swatch_color = selected_sampled.map_or(design.c1, |s| {
        if workspace
            .graph_state
            .curves
            .get(s.curve_idx)
            .is_some_and(|c| c.visible)
        {
            curve_color(design, s.color_slot)
        } else {
            design.text3
        }
    });

    let mut scroll_body = v_flex()
        .id("graph-left-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .gap(px(8.0));

    if is_empty {
        scroll_body = scroll_body
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .p(px(12.0))
                    .gap(px(4.0))
                    .rounded(px(8.0))
                    .bg(design.subtle)
                    .border_1()
                    .border_color(design.stroke)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design.text)
                            .child(m.graph.empty_list_title.as_str()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .text_color(design.text2)
                            .child(m.graph.empty_list_subtitle.as_str()),
                    ),
            )
            .child(render_add_curve_section(
                add_disabled,
                at_visible_cap,
                design,
                cx,
            ))
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(design.stroke)
                    .gap(px(4.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .px(px(4.0))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(design.text2)
                            .child(m.graph.try_example.as_str()),
                    )
                    .child(render_example_list("graph-example-empty", design, cx)),
            );
    } else {
        scroll_body = scroll_body
            .child(
                v_flex()
                    .id("graph-function-list")
                    .w_full()
                    .min_w_0()
                    .gap(px(4.0))
                    .children(workspace.graph_state.curves.iter().enumerate().map(
                        |(idx, curve)| {
                            let sampled = analysis.curves.get(idx);
                            render_curve_row(
                                idx,
                                curve,
                                sampled,
                                idx == selected_idx,
                                true,
                                at_visible_cap,
                                mode,
                                design,
                                cx,
                            )
                        },
                    )),
            )
            .when_some(selected_curve, |panel, curve| {
                panel.child(render_selected_expr_editor(
                    workspace,
                    curve,
                    mode,
                    selected_swatch_color,
                    selected_error.map(|e| e.message.as_str()),
                    selected_note,
                    workspace.graph_state.parameters.is_empty(),
                    m,
                    design,
                ))
            })
            .when(!workspace.graph_state.parameters.is_empty(), |panel| {
                panel.child(render_parameter_sliders(
                    &workspace.graph_state.parameters,
                    design,
                    cx,
                ))
            })
            .child(render_add_curve_section(
                add_disabled,
                at_visible_cap,
                design,
                cx,
            ))
            .when(examples_open, |panel| {
                panel.child(
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(design.stroke)
                        .gap(px(4.0))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .px(px(4.0))
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(design.text2)
                                .child(m.graph.try_example.as_str()),
                        )
                        .child(render_example_list("graph-example-drawer", design, cx)),
                )
            });
    }

    let mut footer = v_flex()
        .w_full()
        .flex_shrink_0()
        .pt(px(8.0))
        .border_t_1()
        .border_color(design.stroke)
        .gap(px(8.0));

    if !is_empty {
        footer = footer.child(render_examples_and_clear_row(examples_open, design, cx));
    }
    footer = footer.child(render_plot_from_equation_button(design, cx));

    let mut panel = v_flex()
        .w(px(256.0))
        .flex_shrink_0()
        .h_full()
        .min_h_0()
        .overflow_hidden()
        .bg(design.surface)
        .border_1()
        .border_color(design.stroke)
        .rounded(px(12.0))
        .p(px(8.0))
        .gap(px(8.0))
        .child(render_mode_switch(mode, design, cx))
        .child(scroll_body)
        .child(footer);

    if !design.is_dark {
        panel = panel.shadow(vec![design.drop_shadow(1.0, 2.0)]);
    }

    panel.into_any_element()
}

fn render_parameter_sliders(
    parameters: &[GraphParameter],
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    v_flex()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .children(
            parameters
                .iter()
                .enumerate()
                .map(|(idx, param)| render_single_parameter_slider(idx, param, design, cx)),
        )
        .into_any_element()
}

fn render_single_parameter_slider(
    idx: usize,
    param: &GraphParameter,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let span = (param.max - param.min).max(1e-9);
    #[allow(clippy::cast_possible_truncation)]
    let ratio = ((param.value - param.min) / span).clamp(0.0, 1.0) as f32;
    let value_label = format_vi_compact(param.value);
    let step = param.step;
    let min_val = param.min;
    let max_val = param.max;

    let track_bounds_cell = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let prepaint_bounds = Rc::clone(&track_bounds_cell);
    let down_bounds = Rc::clone(&track_bounds_cell);
    let move_bounds = Rc::clone(&track_bounds_cell);

    let scrub_canvas = canvas(
        move |bounds, _, _| {
            prepaint_bounds.set(Some(bounds));
            bounds
        },
        move |_, bounds, window, _| {
            paint_parameter_track(bounds, ratio, design, window);
        },
    )
    .size_full();

    let scrub_track = div()
        .id(("graph-param-scrub", idx))
        .role(Role::Slider)
        .aria_label(param.name.clone())
        .flex_1()
        .min_w(px(56.0))
        .h(px(24.0))
        .cursor_pointer()
        .child(scrub_canvas)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if let Some(bounds) = down_bounds.get() {
                    update_param_from_pointer(this, idx, event.position.x, bounds, cx);
                }
            }),
        )
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if event.pressed_button == Some(MouseButton::Left)
                && let Some(bounds) = move_bounds.get()
            {
                update_param_from_pointer(this, idx, event.position.x, bounds, cx);
            }
        }));

    let dec_btn = div()
        .id(("graph-param-dec", idx))
        .role(Role::Button)
        .aria_label(format!("Decrease {}", param.name))
        .w(px(20.0))
        .h(px(24.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .flex()
        .items_center()
        .justify_center()
        .text_color(design.text2)
        .cursor_pointer()
        .hover(move |s| {
            s.bg(design.hover)
                .border_color(design.hover_border())
                .text_color(design.text)
        })
        .child(Icon::new(IconName::Minus).with_size(px(14.0)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(p) = this.graph_state.parameters.get_mut(idx) {
                p.value = p.snap((p.value - step).clamp(min_val, max_val));
                cx.notify();
            }
        }));

    let inc_btn = div()
        .id(("graph-param-inc", idx))
        .role(Role::Button)
        .aria_label(format!("Increase {}", param.name))
        .w(px(20.0))
        .h(px(24.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .flex()
        .items_center()
        .justify_center()
        .text_color(design.text2)
        .cursor_pointer()
        .hover(move |s| {
            s.bg(design.hover)
                .border_color(design.hover_border())
                .text_color(design.text)
        })
        .child(Icon::new(IconName::Plus).with_size(px(14.0)))
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(p) = this.graph_state.parameters.get_mut(idx) {
                p.value = p.snap((p.value + step).clamp(min_val, max_val));
                cx.notify();
            }
        }));

    h_flex()
        .w_full()
        .min_w_0()
        .h(px(32.0))
        .px(px(8.0))
        .gap(px(4.0))
        .items_center()
        .rounded(px(8.0))
        .bg(design.subtle)
        .border_1()
        .border_color(design.stroke)
        .child(
            div()
                .w(px(12.0))
                .flex_shrink_0()
                .font_family(MATH_FONT)
                .italic()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(design.text)
                .child(param.name.clone()),
        )
        .child(scrub_track)
        .child(dec_btn)
        .child(
            h_flex()
                .h(px(24.0))
                .min_w(px(40.0))
                .px(px(4.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .border_1()
                .border_color(design.stroke)
                .bg(design.surface)
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(design.text)
                .child(value_label),
        )
        .child(inc_btn)
        .into_any_element()
}

fn update_param_from_pointer(
    workspace: &mut EquationWorkspace,
    idx: usize,
    pointer_x: Pixels,
    bounds: Bounds<Pixels>,
    cx: &mut Context<EquationWorkspace>,
) {
    let Some(param) = workspace.graph_state.parameters.get_mut(idx) else {
        return;
    };
    let left: f32 = bounds.origin.x.into();
    let width: f32 = bounds.size.width.into();
    if width <= 2.0 {
        return;
    }
    let px_x: f32 = pointer_x.into();
    let pad = 6.0_f32;
    let usable = (width - pad * 2.0).max(2.0);
    let ratio = f64::from(((px_x - (left + pad)) / usable).clamp(0.0, 1.0));
    let raw = param.min + ratio * (param.max - param.min);
    let next = param.snap(raw);
    if (param.value - next).abs() > 1e-9 {
        param.value = next;
        cx.notify();
    }
}

fn paint_parameter_track(bounds: Bounds<Pixels>, ratio: f32, design: Design, window: &mut Window) {
    let left: f32 = bounds.origin.x.into();
    let top: f32 = bounds.origin.y.into();
    let width: f32 = bounds.size.width.into();
    let height: f32 = bounds.size.height.into();
    if width <= 16.0 || height <= 4.0 {
        return;
    }
    let pad = 6.0_f32;
    let track_x = left + pad;
    let track_w = (width - pad * 2.0).max(2.0);
    let track_h = 4.0_f32;
    let track_y = top + (height - track_h) * 0.5;

    window.paint_quad(quad(
        Bounds {
            origin: point(px(track_x), px(track_y)),
            size: size(px(track_w), px(track_h)),
        },
        Corners::all(px(2.0)),
        design.stroke2,
        Edges::default(),
        transparent_black(),
        BorderStyle::Solid,
    ));

    let fill_w = (track_w * ratio).clamp(0.0, track_w);
    if fill_w > 0.5 {
        window.paint_quad(quad(
            Bounds {
                origin: point(px(track_x), px(track_y)),
                size: size(px(fill_w), px(track_h)),
            },
            Corners::all(px(2.0)),
            design.accent,
            Edges::default(),
            transparent_black(),
            BorderStyle::Solid,
        ));
    }

    let knob_x = track_x + fill_w;
    let knob_y = top + height * 0.5;
    paint_circle(
        point(px(knob_x), px(knob_y)),
        6.0,
        design.surface.into(),
        2.0,
        design.accent.into(),
        window,
    );
}

fn render_example_list(
    id_prefix: &'static str,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    v_flex()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .children(GRAPH_EXAMPLES.iter().enumerate().map(|(idx, example)| {
            let title = example.title(m);
            let preview = example.preview_expr();
            let example_copy = *example;
            v_flex()
                .id((id_prefix, idx))
                .role(Role::Button)
                .aria_label(title)
                .w_full()
                .min_w_0()
                .px(px(8.0))
                .py(px(8.0))
                .gap(px(4.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(design.stroke)
                .bg(design.surface)
                .cursor_pointer()
                .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text)
                        .child(title),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .font_family(MATH_FONT)
                        .text_size(px(12.0))
                        .text_color(design.text3)
                        .child(preview),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    apply_graph_example(this, &example_copy, window, cx);
                }))
        }))
        .into_any_element()
}

fn render_examples_and_clear_row(
    examples_open: bool,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let mut examples_btn = h_flex()
        .id("graph-toggle-examples")
        .role(Role::Button)
        .aria_label(m.graph.examples_btn_aria.as_str())
        .flex_1()
        .min_w_0()
        .h(px(28.0))
        .px(px(8.0))
        .gap(px(4.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .text_size(px(12.0))
        .cursor_pointer()
        .child(Icon::new(IconName::Lightbulb).with_size(px(14.0)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(m.graph.examples_btn.as_str()),
        )
        .child(
            Icon::new(if examples_open {
                IconName::ChevronUp
            } else {
                IconName::ChevronDown
            })
            .with_size(px(14.0)),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.graph_state.examples_open = !this.graph_state.examples_open;
            cx.notify();
        }));

    if examples_open {
        examples_btn = examples_btn
            .bg(design.subtle)
            .border_color(if design.is_hc {
                design.accent_line
            } else {
                design.stroke2
            })
            .text_color(if design.is_hc {
                design.accent_text
            } else {
                design.text
            })
            .font_weight(FontWeight::MEDIUM);
    } else {
        examples_btn = examples_btn
            .bg(design.surface)
            .border_color(design.stroke)
            .text_color(design.text2)
            .hover(move |style| {
                style
                    .bg(design.hover)
                    .border_color(design.hover_border())
                    .text_color(design.text)
            });
    }

    let clear_tip: SharedString = m.graph.clear_all_aria.as_str().into();
    let clear_btn = h_flex()
        .id("graph-clear-all")
        .role(Role::Button)
        .aria_label(m.graph.clear_all_aria.as_str())
        .flex_shrink_0()
        .h(px(28.0))
        .px(px(8.0))
        .gap(px(4.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .text_size(px(12.0))
        .text_color(design.text2)
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(clear_tip.clone()).build(window, cx))
        .hover(move |style| {
            style
                .bg(design.danger_soft)
                .border_color(design.danger_line)
                .text_color(design.danger)
        })
        .child(Icon::new(IconName::Delete).with_size(px(14.0)))
        .child(m.graph.clear_all.as_str())
        .on_click(cx.listener(|this, _, window, cx| {
            let m = tr(cx);
            this.graph_state.clear_curves();
            this.sync_graph_inputs_from_state(window, cx);
            this.set_status(StatusLevel::Ready, m.graph.status_cleared.as_str(), cx);
        }));

    h_flex()
        .w_full()
        .min_w_0()
        .gap(px(4.0))
        .child(examples_btn)
        .child(clear_btn)
        .into_any_element()
}

fn apply_graph_example(
    workspace: &mut EquationWorkspace,
    example: &GraphExample,
    window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) {
    let m = tr(cx);
    workspace.graph_state.apply_example(example);
    workspace.sync_graph_inputs_from_state(window, cx);
    let title = example.title(m);
    workspace.set_status(
        StatusLevel::Ready,
        fmt(&m.graph.status_example_loaded_fmt, &[("name", title)]),
        cx,
    );
}

fn render_mode_switch(
    active: GraphMode,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let mut track = h_flex()
        .w_full()
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(design.seg)
        .gap(px(2.0));
    if design.is_hc {
        track = track.border_1().border_color(design.stroke);
    }

    let m = tr(cx);
    for mode in GraphMode::ALL {
        let is_selected = mode == active;
        let mode_label = mode.label(m);
        let mut btn = div()
            .id(("graph-mode-tab", mode as usize))
            .role(Role::Button)
            .aria_label(mode_label)
            .flex_1()
            .h(px(28.0))
            .px(px(4.0))
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.0))
            .cursor_pointer()
            .child(mode_label)
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.graph_state.mode != mode {
                    this.graph_state.mode = mode;
                    this.graph_state.hover_x = None;
                    this.graph_state.hover_y = None;
                    this.graph_state.error_banner_dismissed = false;
                    // Provide an idiomatic starter expression when switching into non-function modes
                    // if the selected curve still looks like a default y = f(x) expression.
                    if let Some(curve) = this
                        .graph_state
                        .curves
                        .get_mut(this.graph_state.selected_idx)
                    {
                        let needs_seed = match mode {
                            GraphMode::Parametric => {
                                !curve.expr.contains(';') && !curve.expr.contains(',')
                            }
                            GraphMode::Points => !curve.expr.contains('('),
                            GraphMode::Function | GraphMode::Polar => false,
                        };
                        if needs_seed {
                            mode.default_new_expr(0).clone_into(&mut curve.expr);
                            this.sync_graph_inputs_from_state(window, cx);
                            return;
                        }
                    }
                    cx.notify();
                }
            }));

        if is_selected {
            btn = btn
                .bg(design.surface)
                .text_color(if design.is_hc {
                    design.accent_text
                } else {
                    design.text
                })
                .font_weight(FontWeight::MEDIUM);
            if design.is_hc {
                btn = btn.border_1().border_color(design.accent_line);
            } else if !design.is_dark {
                btn = btn.shadow(vec![design.drop_shadow(1.0, 2.0)]);
            }
        } else {
            btn = btn
                .text_color(design.text2)
                .hover(move |style| style.bg(design.hover).text_color(design.text));
        }
        track = track.child(btn);
    }

    track.into_any_element()
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn render_curve_row(
    idx: usize,
    curve: &GraphCurve,
    sampled: Option<&SampledCurve>,
    is_selected: bool,
    can_delete: bool,
    at_visible_cap: bool,
    mode: GraphMode,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let has_error = sampled.is_some_and(|s| s.error.is_some());
    let color = if curve.visible {
        curve_color(design, sampled.and_then(|s| s.color_slot))
    } else {
        design.text3
    };
    let display_text = format_curve_display(curve, mode);
    let eye_label: SharedString = if curve.visible {
        fmt(&m.graph.hide_curve_fmt, &[("label", &curve.label)]).into()
    } else if at_visible_cap {
        m.graph.max_visible_tip.as_str().into()
    } else {
        fmt(&m.graph.show_curve_fmt, &[("label", &curve.label)]).into()
    };
    let eye_tip = eye_label.clone();

    let swatch = render_line_swatch(idx, color, curve.dashed, curve.visible, design, cx);

    let mut label_el = div()
        .flex_1()
        .min_w_0()
        .font_family(MATH_FONT)
        .text_size(px(14.0))
        .truncate()
        .text_color(if has_error && curve.visible {
            design.danger
        } else {
            design.text
        })
        .child(display_text);
    if !curve.visible {
        label_el = label_el.opacity(0.55);
    }

    let eye_disabled = !curve.visible && at_visible_cap;
    let mut eye_btn = div()
        .id(("graph-curve-eye", curve.id))
        .role(Role::Button)
        .aria_label(eye_label)
        .w(px(28.0))
        .h(px(28.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .text_color(if eye_disabled {
            design.text3
        } else {
            design.text2
        })
        .tooltip(move |window, cx| Tooltip::new(eye_tip.clone()).build(window, cx))
        .child(
            Icon::new(if curve.visible {
                IconName::Eye
            } else {
                IconName::EyeOff
            })
            .with_size(px(14.0)),
        );

    if eye_disabled {
        eye_btn = eye_btn.opacity(0.45).cursor_not_allowed();
    } else {
        eye_btn = eye_btn
            .cursor_pointer()
            .hover(move |style| style.bg(design.hover).text_color(design.text))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                let current_visible = this.graph_state.curves.iter().filter(|c| c.visible).count();
                if let Some(c) = this.graph_state.curves.get_mut(idx) {
                    if c.visible {
                        c.visible = false;
                        this.graph_state.error_banner_dismissed = false;
                        cx.notify();
                    } else if current_visible < MAX_VISIBLE_CURVES {
                        c.visible = true;
                        this.graph_state.error_banner_dismissed = false;
                        cx.notify();
                    }
                }
            }));
    }

    let mut row = h_flex()
        .id(("graph-curve-row", curve.id))
        .w_full()
        .min_w_0()
        .min_h(px(40.0))
        .pl(px(8.0))
        .pr(px(4.0))
        .gap(px(8.0))
        .items_center()
        .rounded(px(8.0))
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, window, cx| {
            if idx < this.graph_state.curves.len() {
                this.graph_state.selected_idx = idx;
                this.sync_graph_inputs_from_state(window, cx);
            }
        }));

    if is_selected {
        row = row.bg(design.subtle);
        if design.is_hc {
            row = row.border_1().border_color(design.accent_line);
        }
    } else {
        row = row.hover(move |style| style.bg(design.hover));
    }

    row = row.child(swatch).child(label_el).child(eye_btn);

    if can_delete {
        let del_tip: SharedString =
            fmt(&m.graph.delete_curve_fmt, &[("label", &curve.label)]).into();
        let del_btn = div()
            .id(("graph-curve-del", curve.id))
            .role(Role::Button)
            .aria_label(del_tip.clone())
            .w(px(24.0))
            .h(px(24.0))
            .flex_shrink_0()
            .rounded(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .text_color(design.text3)
            .cursor_pointer()
            .hover(move |style| style.bg(design.danger_soft).text_color(design.danger))
            .tooltip(move |window, cx| Tooltip::new(del_tip.clone()).build(window, cx))
            .child(Icon::new(IconName::X).with_size(px(14.0)))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if idx < this.graph_state.curves.len() {
                    this.graph_state.curves.remove(idx);
                    if this.graph_state.curves.is_empty() {
                        this.graph_state.selected_idx = 0;
                        this.graph_state.hover_x = None;
                        this.graph_state.hover_y = None;
                        this.graph_state.examples_open = false;
                    } else if this.graph_state.selected_idx >= this.graph_state.curves.len() {
                        this.graph_state.selected_idx = this.graph_state.curves.len() - 1;
                    }
                    this.graph_state.error_banner_dismissed = false;
                    this.sync_graph_inputs_from_state(window, cx);
                }
            }));
        row = row.child(del_btn);
    }

    row.into_any_element()
}

fn render_line_swatch(
    idx: usize,
    color: gpui_kit::Rgba,
    dashed: bool,
    visible: bool,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let tip: SharedString = if dashed {
        m.graph.swatch_dashed_tip.as_str().into()
    } else {
        m.graph.swatch_solid_tip.as_str().into()
    };

    let mut holder = h_flex()
        .id(("graph-curve-swatch", idx))
        .w(px(20.0))
        .h(px(20.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(2.0))
        .rounded(px(4.0))
        .cursor_pointer()
        .hover(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            if let Some(c) = this.graph_state.curves.get_mut(idx) {
                c.dashed = !c.dashed;
                cx.notify();
            }
        }));

    if !visible {
        holder = holder.opacity(0.55);
    }

    if dashed {
        holder = holder
            .child(div().w(px(4.5)).h(px(3.0)).rounded(px(1.5)).bg(color))
            .child(div().w(px(4.5)).h(px(3.0)).rounded(px(1.5)).bg(color))
            .child(div().w(px(4.5)).h(px(3.0)).rounded(px(1.5)).bg(color));
    } else {
        holder = holder.child(div().w(px(18.0)).h(px(3.0)).rounded(px(2.0)).bg(color));
    }

    holder.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_selected_expr_editor(
    workspace: &EquationWorkspace,
    curve: &GraphCurve,
    mode: GraphMode,
    swatch_color: gpui_kit::Rgba,
    error_message: Option<&str>,
    discontinuity_note: Option<&str>,
    show_hint: bool,
    m: &'static Messages,
    design: Design,
) -> AnyElement {
    let has_error = error_message.is_some();
    let prefix = match mode {
        GraphMode::Function => {
            if is_implicit_curve_input(&curve.expr) {
                m.graph.implicit_prefix.clone()
            } else {
                format!("{} =", curve.label)
            }
        }
        GraphMode::Parametric => "(x; y) =".to_owned(),
        GraphMode::Polar => "r(θ) =".to_owned(),
        GraphMode::Points => m.graph.points_prefix.clone(),
    };

    let mut input_box = h_flex()
        .flex_1()
        .min_w_0()
        .h(px(32.0))
        .px(px(8.0))
        .items_center()
        .gap(px(4.0))
        .rounded(px(8.0))
        .bg(design.surface)
        .border_1()
        .border_b_2();

    if has_error {
        input_box = input_box.border_color(design.danger);
    } else {
        input_box = input_box.border_color(design.stroke2);
    }

    input_box = input_box
        .child(
            div()
                .flex_shrink_0()
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(design.text2)
                .child(prefix),
        )
        .child(
            Input::new(&workspace.graph_expr_input)
                .aria_label(m.graph.expr_input_aria.as_str())
                .appearance(false)
                .flex_1()
                .min_w_0()
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(design.text),
        );

    v_flex()
        .w_full()
        .gap(px(4.0))
        .pt(px(8.0))
        .border_t_1()
        .border_color(design.stroke)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(16.0))
                        .h(px(16.0))
                        .flex_shrink_0()
                        .rounded(px(4.0))
                        .bg(swatch_color),
                )
                .child(input_box),
        )
        .when_some(error_message, |col, msg| {
            col.child(
                div()
                    .pl(px(24.0))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(design.danger)
                    .child(msg.to_owned()),
            )
        })
        .when(error_message.is_none(), |col| {
            col.when_some(discontinuity_note, |inner, note| {
                inner.child(
                    div()
                        .pl(px(24.0))
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(design.text2)
                        .child(note.to_owned()),
                )
            })
            .when(discontinuity_note.is_none() && show_hint, |inner| {
                inner.child(
                    div()
                        .pl(px(24.0))
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(design.text3)
                        .child(mode.input_hint(m)),
                )
            })
        })
        .into_any_element()
}

fn render_add_curve_section(
    disabled: bool,
    at_visible_cap: bool,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let mut col = v_flex().w_full().gap(px(4.0));

    if disabled {
        let btn = h_flex()
            .id("graph-add-curve-disabled")
            .role(Role::Button)
            .aria_label(m.graph.max_curves_aria.as_str())
            .h(px(32.0))
            .px(px(12.0))
            .gap(px(8.0))
            .items_center()
            .rounded(px(6.0))
            .border_1()
            .border_color(design.stroke)
            .bg(design.subtle)
            .text_color(design.text3)
            .text_size(px(13.0))
            .cursor_not_allowed()
            .child(Icon::new(IconName::Plus).with_size(px(16.0)))
            .child(m.graph.add_function.as_str());

        col = col.child(btn);
        if at_visible_cap {
            col = col.child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(design.text2)
                    .child(m.graph.max_curves_hint.as_str()),
            );
        }
    } else {
        let btn = h_flex()
            .id("graph-add-curve")
            .role(Role::Button)
            .aria_label(m.graph.add_function_aria.as_str())
            .h(px(32.0))
            .px(px(12.0))
            .gap(px(8.0))
            .items_center()
            .rounded(px(6.0))
            .text_color(design.text)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(13.0))
            .cursor_pointer()
            .hover(move |style| style.bg(design.hover))
            .child(
                Icon::new(IconName::Plus)
                    .with_size(px(16.0))
                    .text_color(design.text2),
            )
            .child(m.graph.add_function.as_str())
            .on_click(cx.listener(|this, _, window, cx| {
                let visible_count = this.graph_state.curves.iter().filter(|c| c.visible).count();
                if visible_count >= MAX_VISIBLE_CURVES
                    || this.graph_state.curves.len() >= MAX_TOTAL_CURVES
                {
                    return;
                }
                let id = this.graph_state.next_curve_id;
                this.graph_state.next_curve_id += 1;
                let label = next_curve_label(&this.graph_state.curves, id);
                let expr = this.graph_state.mode.default_new_expr(id).to_owned();
                this.graph_state.curves.push(GraphCurve {
                    id,
                    label,
                    expr,
                    visible: true,
                    dashed: false,
                });
                this.graph_state.selected_idx = this.graph_state.curves.len() - 1;
                this.graph_state.error_banner_dismissed = false;
                this.sync_graph_inputs_from_state(window, cx);
            }));
        col = col.child(btn);
    }

    col.into_any_element()
}

fn next_curve_label(curves: &[GraphCurve], fallback_id: usize) -> String {
    for candidate in MAX_CURVE_LABELS {
        if !curves.iter().any(|c| c.label == candidate) {
            return candidate.to_owned();
        }
    }
    format!("f{fallback_id}(x)")
}

fn render_plot_from_equation_button(
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    h_flex()
        .id("graph-plot-from-equation")
        .role(Role::Button)
        .aria_label(m.graph.plot_from_editor.as_str())
        .w_full()
        .h(px(32.0))
        .px(px(8.0))
        .gap(px(8.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_color(design.text)
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
        .child(
            Icon::new(IconName::ChartSpline)
                .with_size(px(16.0))
                .text_color(design.text2),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(m.graph.plot_from_editor.as_str()),
        )
        .on_click(cx.listener(|this, _, window, cx| {
            let m = tr(cx);
            let latex = this.current_latex(cx);
            let normalized = normalize_math_input(&latex, true).trim().to_owned();
            if normalized.is_empty() {
                this.set_status(StatusLevel::Error, m.graph.status_no_equation.as_str(), cx);
                return;
            }
            this.graph_state.mode = GraphMode::Function;
            this.graph_state.examples_open = false;
            let idx = this
                .graph_state
                .selected_idx
                .min(this.graph_state.curves.len().saturating_sub(1));
            if this.graph_state.curves.is_empty() {
                let id = this.graph_state.next_curve_id;
                this.graph_state.next_curve_id += 1;
                this.graph_state.curves.push(GraphCurve {
                    id,
                    label: "f(x)".to_owned(),
                    expr: normalized,
                    visible: true,
                    dashed: false,
                });
                this.graph_state.selected_idx = 0;
            } else {
                let will_need_slot = !this.graph_state.curves[idx].visible;
                if will_need_slot {
                    let visible_count =
                        this.graph_state.curves.iter().filter(|c| c.visible).count();
                    if visible_count >= MAX_VISIBLE_CURVES
                        && let Some((hide_idx, _)) = this
                            .graph_state
                            .curves
                            .iter()
                            .enumerate()
                            .rev()
                            .find(|&(i, c)| i != idx && c.visible)
                    {
                        this.graph_state.curves[hide_idx].visible = false;
                    }
                }
                if let Some(curve) = this.graph_state.curves.get_mut(idx) {
                    curve.expr = normalized;
                    curve.visible = true;
                }
                this.graph_state.selected_idx = idx;
            }
            this.graph_state.error_banner_dismissed = false;
            this.sync_graph_inputs_from_state(window, cx);
            this.set_status(StatusLevel::Ready, m.graph.status_plotted.as_str(), cx);
        }))
        .into_any_element()
}

fn render_right_panel(
    workspace: &EquationWorkspace,
    analysis: &Rc<GraphAnalysis>,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let domain_invalid = !analysis.domain.is_valid();
    let domain_error = analysis.domain.first_error().map(str::to_owned);
    let show_overflow = !domain_invalid
        && !workspace.graph_state.error_banner_dismissed
        && analysis.y_overflow.is_some();

    let mut panel = v_flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .min_h_0()
        .bg(design.paper)
        .border_1()
        .border_color(design.stroke)
        .rounded(px(12.0))
        .overflow_hidden();

    if !design.is_dark {
        panel = panel.shadow(vec![design.drop_shadow(1.0, 2.0)]);
    }

    panel = panel
        .child(render_plot_toolbar(workspace, analysis, design, cx))
        .when_some(domain_error, |p, err| {
            p.child(
                h_flex()
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .gap(px(8.0))
                    .items_center()
                    .bg(design.danger_soft)
                    .border_b_1()
                    .border_color(design.danger_line)
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .with_size(px(14.0))
                            .text_color(design.danger),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(design.danger)
                            .child(err),
                    ),
            )
        })
        .when(show_overflow, |p| {
            if let Some(overflow) = analysis.y_overflow.as_ref() {
                p.child(render_overflow_banner(
                    &overflow.subtitle,
                    analysis.suggested_y,
                    design,
                    cx,
                ))
            } else {
                p
            }
        })
        .child(render_plot_canvas(
            workspace,
            Rc::clone(analysis),
            design,
            cx,
        ));

    panel.into_any_element()
}

#[allow(clippy::too_many_lines)]
fn render_plot_toolbar(
    workspace: &EquationWorkspace,
    analysis: &GraphAnalysis,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let x_err = analysis.domain.x_error.is_some();
    let y_err = analysis.domain.y_error.is_some();
    let suggested_y = analysis.suggested_y;

    h_flex()
        .w_full()
        .min_h(px(40.0))
        .px(px(12.0))
        .py(px(4.0))
        .gap(px(12.0))
        .items_center()
        .border_b_1()
        .border_color(design.stroke)
        .child(render_domain_pair(
            "x",
            &workspace.graph_xmin_input,
            &workspace.graph_xmax_input,
            m.graph.xmin_label.as_str(),
            m.graph.xmax_label.as_str(),
            x_err,
            design,
        ))
        .child(render_domain_pair(
            "y",
            &workspace.graph_ymin_input,
            &workspace.graph_ymax_input,
            m.graph.ymin_label.as_str(),
            m.graph.ymax_label.as_str(),
            y_err,
            design,
        ))
        .child(div().flex_1())
        .child(
            h_flex()
                .items_center()
                .gap(px(4.0))
                .child(render_toolbar_toggle(
                    "graph-toggle-exam",
                    IconName::FileText,
                    m.graph.exam_style.as_str(),
                    workspace.graph_state.exam_style,
                    design,
                    cx.listener(|this, _, _, cx| {
                        this.graph_state.exam_style = !this.graph_state.exam_style;
                        cx.notify();
                    }),
                ))
                .child(render_toolbar_toggle(
                    "graph-toggle-grid",
                    IconName::Grid2x2,
                    m.graph.show_grid.as_str(),
                    workspace.graph_state.show_grid,
                    design,
                    cx.listener(|this, _, _, cx| {
                        this.graph_state.show_grid = !this.graph_state.show_grid;
                        cx.notify();
                    }),
                ))
                .child(render_toolbar_toggle(
                    "graph-toggle-aspect",
                    IconName::Ruler,
                    m.graph.keep_aspect.as_str(),
                    workspace.graph_state.equal_aspect,
                    design,
                    cx.listener(|this, _, _, cx| {
                        this.graph_state.equal_aspect = !this.graph_state.equal_aspect;
                        cx.notify();
                    }),
                ))
                .child(render_toolbar_toggle(
                    "graph-toggle-intersections",
                    IconName::Crosshair,
                    m.graph.find_intersections.as_str(),
                    workspace.graph_state.show_intersections,
                    design,
                    cx.listener(|this, _, _, cx| {
                        this.graph_state.show_intersections = !this.graph_state.show_intersections;
                        cx.notify();
                    }),
                ))
                .child(render_toolbar_toggle(
                    "graph-fit-view",
                    IconName::Maximize2,
                    m.graph.fit_view.as_str(),
                    false,
                    design,
                    cx.listener(move |this, _, window, cx| {
                        let locale = current_locale(cx);
                        if this.graph_state.x_min.trim().is_empty()
                            || this.graph_state.x_max.trim().is_empty()
                            || !validate_domain_for(&this.graph_state, locale).is_valid()
                        {
                            "-6".clone_into(&mut this.graph_state.x_min);
                            "6".clone_into(&mut this.graph_state.x_max);
                        }
                        this.graph_state.y_min = format_bound_input(suggested_y.0);
                        this.graph_state.y_max = format_bound_input(suggested_y.1);
                        this.graph_state.error_banner_dismissed = false;
                        this.sync_graph_inputs_from_state(window, cx);
                    }),
                )),
        )
        .into_any_element()
}

fn render_domain_pair(
    axis: &'static str,
    min_input: &gpui_kit::Entity<gpui_kit::component::input::InputState>,
    max_input: &gpui_kit::Entity<gpui_kit::component::input::InputState>,
    min_label: &'static str,
    max_label: &'static str,
    has_error: bool,
    design: Design,
) -> AnyElement {
    let min_box = domain_input_box(min_input, min_label, has_error, design);
    let max_box = domain_input_box(max_input, max_label, false, design);

    h_flex()
        .items_center()
        .gap(px(4.0))
        .child(
            div()
                .font_family(MATH_FONT)
                .italic()
                .text_size(px(14.0))
                .text_color(if has_error {
                    design.danger
                } else {
                    design.text2
                })
                .child(axis),
        )
        .child(min_box)
        .child(
            div()
                .text_size(px(12.0))
                .text_color(design.text3)
                .child("…"),
        )
        .child(max_box)
        .into_any_element()
}

fn domain_input_box(
    input: &gpui_kit::Entity<gpui_kit::component::input::InputState>,
    label: &'static str,
    is_error: bool,
    design: Design,
) -> AnyElement {
    let mut box_el = h_flex()
        .w(px(60.0))
        .h(px(28.0))
        .px(px(4.0))
        .items_center()
        .rounded(px(8.0))
        .bg(design.surface)
        .border_1();

    if is_error {
        box_el = box_el.border_b_2().border_color(design.danger);
    } else {
        box_el = box_el.border_color(design.stroke2);
    }

    box_el
        .child(
            Input::new(input)
                .aria_label(label)
                .appearance(false)
                .size_full()
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .text_color(design.text),
        )
        .into_any_element()
}

fn render_toolbar_toggle(
    id: impl Into<ElementId>,
    icon: IconName,
    label: &'static str,
    active: bool,
    design: Design,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let tip: SharedString = label.into();
    let mut btn = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(28.0))
        .h(px(28.0))
        .flex_shrink_0()
        .rounded(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(Icon::new(icon).with_size(px(16.0)))
        .on_click(on_click);

    if active {
        btn = btn
            .bg(design.subtle)
            .border_1()
            .border_color(if design.is_hc {
                design.accent_line
            } else {
                design.stroke2
            })
            .text_color(if design.is_hc {
                design.accent_text
            } else {
                design.text
            });
    } else {
        btn = btn
            .border_1()
            .border_color(transparent_black())
            .text_color(design.text2)
            .hover(move |style| {
                style
                    .bg(design.hover)
                    .border_color(design.hover_border())
                    .text_color(design.text)
            });
    }

    btn.into_any_element()
}

fn render_overflow_banner(
    subtitle: &str,
    suggested_y: (f64, f64),
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let m = tr(cx);
    let subtitle_owned = subtitle.to_owned();
    let dismiss_tip: SharedString = m.graph.dismiss_warning.as_str().into();

    h_flex()
        .mx(px(12.0))
        .mt(px(8.0))
        .p(px(12.0))
        .gap(px(8.0))
        .items_start()
        .rounded(px(8.0))
        .bg(design.warn_bg)
        .border_1()
        .border_color(design.warn_line)
        .child(
            h_flex().h(px(20.0)).items_center().flex_shrink_0().child(
                Icon::new(IconName::TriangleAlert)
                    .with_size(px(16.0))
                    .text_color(design.warn),
            ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(4.0))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(13.0))
                        .text_color(design.text)
                        .child(m.graph.warn_overflow_title.as_str()),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(design.text2)
                        .child(subtitle_owned),
                ),
        )
        .child(
            h_flex()
                .items_center()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(
                    div()
                        .id("graph-autofit-y")
                        .role(Role::Button)
                        .aria_label(m.graph.btn_auto_fit_y.as_str())
                        .h(px(28.0))
                        .px(px(12.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(design.stroke2)
                        .bg(design.surface)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text)
                        .cursor_pointer()
                        .hover(move |style| {
                            style.bg(design.hover).border_color(design.hover_border())
                        })
                        .child(m.graph.btn_auto_fit_y.as_str())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.graph_state.y_min = format_bound_input(suggested_y.0);
                            this.graph_state.y_max = format_bound_input(suggested_y.1);
                            this.graph_state.error_banner_dismissed = false;
                            this.sync_graph_inputs_from_state(window, cx);
                        })),
                )
                .child(
                    div()
                        .id("graph-dismiss-overflow")
                        .role(Role::Button)
                        .aria_label(m.graph.dismiss_warning.as_str())
                        .w(px(24.0))
                        .h(px(24.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(design.text2)
                        .cursor_pointer()
                        .hover(move |style| style.bg(design.hover).text_color(design.text))
                        .tooltip(move |window, cx| {
                            Tooltip::new(dismiss_tip.clone()).build(window, cx)
                        })
                        .child(Icon::new(IconName::X).with_size(px(14.0)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.graph_state.error_banner_dismissed = true;
                            cx.notify();
                        })),
                ),
        )
        .into_any_element()
}

fn format_bound_input(val: f64) -> String {
    if (val - val.round()).abs() < 1e-6 {
        format!("{:.0}", val.round())
    } else {
        let s = format!("{val:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

#[derive(Clone)]
struct PlotSnapshot {
    analysis: Rc<GraphAnalysis>,
    curves_meta: Vec<(String, bool, bool)>,
    mode: GraphMode,
    selected_idx: usize,
    show_grid: bool,
    equal_aspect: bool,
    hover_x: Option<f64>,
    hover_y: Option<f64>,
    design: Design,
    /// Axis names (`t`/`v` for physics `v(t) = …` curves, otherwise `x`/`y`).
    axis_names: (String, String),
    /// Exam style: the state widened to show `O` (what `analysis` was computed from).
    exam: Option<Rc<GraphState>>,
    /// Vietnamese decimal comma in exam labels.
    comma: bool,
}

#[allow(clippy::too_many_lines)]
fn render_plot_canvas(
    workspace: &EquationWorkspace,
    analysis: Rc<GraphAnalysis>,
    design: Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let domain_valid = analysis.domain.is_valid();
    let is_empty = workspace.graph_state.curves.is_empty();
    let equal_aspect = workspace.graph_state.equal_aspect;
    let base_bounds = analysis.domain.bounds;
    let exam_on = workspace.graph_state.exam_style;
    let curves_meta: Vec<(String, bool, bool)> = workspace
        .graph_state
        .curves
        .iter()
        .map(|c| (c.label.clone(), c.visible, c.dashed))
        .collect();

    let snapshot = PlotSnapshot {
        analysis,
        curves_meta,
        mode: workspace.graph_state.mode,
        selected_idx: workspace.graph_state.selected_idx,
        show_grid: workspace.graph_state.show_grid,
        equal_aspect,
        hover_x: workspace.graph_state.hover_x,
        hover_y: workspace.graph_state.hover_y,
        design,
        axis_names: if workspace.graph_state.mode == GraphMode::Function {
            crate::graph_eval::function_axis_names(&workspace.graph_state.curves)
        } else {
            ("x".to_owned(), "y".to_owned())
        },
        exam: exam_on.then(|| Rc::new(with_origin_in_view(&workspace.graph_state))),
        comma: current_locale(cx) == Locale::Vi,
    };

    let plot_rect_cell = Rc::new(Cell::new(None::<Bounds<Pixels>>));
    let prepaint_cell = Rc::clone(&plot_rect_cell);
    let move_cell = Rc::clone(&plot_rect_cell);

    let plot_canvas = canvas(
        move |bounds, _, _| {
            let inner = if exam_on {
                exam_plot_rect(bounds, base_bounds, equal_aspect)
            } else {
                compute_plot_rect(bounds)
            };
            prepaint_cell.set(Some(inner));
            inner
        },
        move |outer_bounds, inner_rect, window, cx| {
            paint_graph_scene(&snapshot, outer_bounds, inner_rect, window, cx);
        },
    )
    .size_full();

    let mut stage = div()
        .id("graph-plot-stage")
        .relative()
        .flex_1()
        .min_h(px(240.0))
        .w_full()
        .overflow_hidden()
        .p(px(8.0))
        .child(plot_canvas)
        .when(is_empty && domain_valid, |el| {
            el.child(render_empty_canvas_overlay(design, cx))
        })
        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
            if !domain_valid
                || this.graph_state.mode != GraphMode::Function
                || this.graph_state.curves.is_empty()
            {
                return;
            }
            let Some(rect) = move_cell.get() else {
                return;
            };
            let w: f32 = rect.size.width.into();
            let h: f32 = rect.size.height.into();
            if w <= 2.0 || h <= 2.0 {
                return;
            }
            let eff = if exam_on {
                base_bounds
            } else if equal_aspect {
                base_bounds.with_equal_aspect(f64::from(w), f64::from(h))
            } else {
                base_bounds
            };
            let mx: f32 = event.position.x.into();
            let my: f32 = event.position.y.into();
            let left: f32 = rect.origin.x.into();
            let top: f32 = rect.origin.y.into();
            if mx >= left && mx <= left + w && my >= top && my <= top + h {
                let rx = f64::from((mx - left) / w).clamp(0.0, 1.0);
                let ry = f64::from((my - top) / h).clamp(0.0, 1.0);
                let next_x = eff.x_min + rx * eff.x_span();
                let next_y = eff.y_max - ry * eff.y_span();
                let x_changed = this
                    .graph_state
                    .hover_x
                    .is_none_or(|prev| (prev - next_x).abs() > eff.x_span() / 450.0);
                let y_changed = this
                    .graph_state
                    .hover_y
                    .is_none_or(|prev| (prev - next_y).abs() > eff.y_span() / 450.0);
                if x_changed || y_changed {
                    this.graph_state.hover_x = Some(next_x);
                    this.graph_state.hover_y = Some(next_y);
                    cx.notify();
                }
            } else if this.graph_state.hover_x.is_some() || this.graph_state.hover_y.is_some() {
                this.graph_state.hover_x = None;
                this.graph_state.hover_y = None;
                cx.notify();
            }
        }))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            if !*hovered
                && (this.graph_state.hover_x.is_some() || this.graph_state.hover_y.is_some())
            {
                this.graph_state.hover_x = None;
                this.graph_state.hover_y = None;
                cx.notify();
            }
        }));

    if !domain_valid {
        stage = stage.opacity(0.35);
    }

    stage.into_any_element()
}

fn render_empty_canvas_overlay(design: Design, cx: &mut Context<EquationWorkspace>) -> AnyElement {
    let m = tr(cx);
    let mut card = v_flex()
        .max_w(px(360.0))
        .w_full()
        .p(px(16.0))
        .gap(px(12.0))
        .items_center()
        .rounded(px(12.0))
        .bg(design.surface)
        .border_1()
        .border_color(design.stroke);

    if !design.is_dark {
        card = card.shadow(vec![design.drop_shadow(2.0, 8.0)]);
    }

    card = card
        .child(
            div()
                .w(px(36.0))
                .h(px(36.0))
                .rounded(px(8.0))
                .bg(design.subtle)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::ChartSpline)
                        .with_size(px(16.0))
                        .text_color(design.text2),
                ),
        )
        .child(
            v_flex()
                .w_full()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text)
                        .child(m.graph.empty_canvas_title.as_str()),
                )
                .child(
                    div()
                        .text_center()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(design.text2)
                        .child(m.graph.empty_canvas_desc.as_str()),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .justify_center()
                .gap(px(8.0))
                .children(
                    GRAPH_EXAMPLES
                        .iter()
                        .take(3)
                        .enumerate()
                        .map(|(idx, example)| {
                            let title = example.title(m);
                            let example_copy = *example;
                            h_flex()
                                .id(("graph-canvas-quick-example", idx))
                                .role(Role::Button)
                                .aria_label(title)
                                .h(px(28.0))
                                .px(px(12.0))
                                .items_center()
                                .justify_center()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(design.stroke2)
                                .bg(design.paper)
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(design.text)
                                .cursor_pointer()
                                .hover(move |style| {
                                    style.bg(design.hover).border_color(design.hover_border())
                                })
                                .child(title)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    apply_graph_example(this, &example_copy, window, cx);
                                }))
                        }),
                ),
        );

    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .p(px(16.0))
        .child(card)
        .into_any_element()
}

/// The exam-style plot box inside the canvas: equal units, centred, room for arrows and labels.
#[allow(clippy::cast_possible_truncation)]
fn exam_plot_rect(
    bounds: Bounds<Pixels>,
    domain: crate::graph_eval::PlotBounds,
    equal_aspect: bool,
) -> Bounds<Pixels> {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();
    let (x, y, bw, bh) = exam_plot_box(f64::from(w), f64::from(h), domain, equal_aspect);
    Bounds {
        origin: point(px(ox + x as f32), px(oy + y as f32)),
        size: size(px(bw as f32), px(bh as f32)),
    }
}

fn compute_plot_rect(bounds: Bounds<Pixels>) -> Bounds<Pixels> {
    let w: f32 = bounds.size.width.into();
    let h: f32 = bounds.size.height.into();
    let ox: f32 = bounds.origin.x.into();
    let oy: f32 = bounds.origin.y.into();
    let inner_w = (w - PLOT_PAD_LEFT - PLOT_PAD_RIGHT).max(20.0);
    let inner_h = (h - PLOT_PAD_TOP - PLOT_PAD_BOTTOM).max(20.0);
    Bounds {
        origin: point(px(ox + PLOT_PAD_LEFT), px(oy + PLOT_PAD_TOP)),
        size: size(px(inner_w), px(inner_h)),
    }
}

#[allow(clippy::too_many_lines)]
fn paint_graph_scene(
    snap: &PlotSnapshot,
    _outer: Bounds<Pixels>,
    rect: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let left: f32 = rect.origin.x.into();
    let top: f32 = rect.origin.y.into();
    let width: f32 = rect.size.width.into();
    let height: f32 = rect.size.height.into();
    if width <= 4.0 || height <= 4.0 {
        return;
    }

    let bounds = if snap.exam.is_some() {
        snap.analysis.domain.bounds
    } else if snap.equal_aspect {
        snap.analysis
            .domain
            .bounds
            .with_equal_aspect(f64::from(width), f64::from(height))
    } else {
        snap.analysis.domain.bounds
    };

    let map_x = |x: f64| -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        let norm = ((x - bounds.x_min) / bounds.x_span()) as f32;
        left + norm * width
    };
    let map_y = |y: f64| -> f32 {
        #[allow(clippy::cast_possible_truncation)]
        let norm = ((bounds.y_max - y) / bounds.y_span()) as f32;
        top + norm * height
    };

    let x_ticks = axis_ticks(
        bounds.x_min,
        bounds.x_max,
        (f64::from(width) / 60.0).clamp(5.0, 12.0),
    );
    let y_ticks = axis_ticks(
        bounds.y_min,
        bounds.y_max,
        (f64::from(height) / 48.0).clamp(4.0, 8.0),
    );

    let design = snap.design;

    if let Some(exam_state) = snap.exam.as_ref() {
        let features = exam_features(
            exam_state,
            &snap.analysis,
            f64::from(width) / bounds.x_span(),
            f64::from(height) / bounds.y_span(),
            snap.comma,
        );
        paint_exam_scene(snap, exam_state, &features, rect, bounds, window, cx);
    }

    // 1. Clipped interior: grid, axes, asymptotes, curves, points.
    window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
        if snap.exam.is_none() {
            if snap.show_grid {
                let grid_hsla: Hsla = design.grid.into();
                for &tx in &x_ticks {
                    let sx = map_x(tx);
                    stroke_segment(
                        point(px(sx), px(top)),
                        point(px(sx), px(top + height)),
                        1.0,
                        None,
                        grid_hsla,
                        window,
                    );
                }
                for &ty in &y_ticks {
                    let sy = map_y(ty);
                    stroke_segment(
                        point(px(left), px(sy)),
                        point(px(left + width), px(sy)),
                        1.0,
                        None,
                        grid_hsla,
                        window,
                    );
                }
            }

            // Coordinate axes.
            let axis_hsla: Hsla = design.axis.into();
            if bounds.y_min <= 0.0 && bounds.y_max >= 0.0 {
                let ay = map_y(0.0);
                stroke_segment(
                    point(px(left), px(ay)),
                    point(px(left + width), px(ay)),
                    1.2,
                    None,
                    axis_hsla,
                    window,
                );
            }
            if bounds.x_min <= 0.0 && bounds.x_max >= 0.0 {
                let ax = map_x(0.0);
                stroke_segment(
                    point(px(ax), px(top)),
                    point(px(ax), px(top + height)),
                    1.2,
                    None,
                    axis_hsla,
                    window,
                );
            }

            // Vertical asymptotes (dashed --warn).
            let warn_hsla: Hsla = design.warn.into();
            for sampled in &snap.analysis.curves {
                for &ax in &sampled.asymptotes {
                    let sx = map_x(ax);
                    stroke_segment(
                        point(px(sx), px(top)),
                        point(px(sx), px(top + height)),
                        1.5,
                        Some(&[px(5.0), px(4.0)]),
                        warn_hsla,
                        window,
                    );
                }
            }

            // Curves & points.
            for sampled in &snap.analysis.curves {
                if sampled.color_slot.is_none() {
                    continue;
                }
                let color_rgba = curve_color(design, sampled.color_slot);
                let color_hsla: Hsla = color_rgba.into();
                let dashed = snap.curves_meta.get(sampled.curve_idx).is_some_and(|m| m.2);
                let stroke_w = if sampled.curve_idx == snap.selected_idx {
                    3.0
                } else {
                    2.2
                };

                for seg in &sampled.segments {
                    if seg.len() < 2 {
                        continue;
                    }
                    let mut builder = PathBuilder::stroke(px(stroke_w));
                    if dashed {
                        builder = builder.dash_array(&[px(6.0), px(4.0)]);
                    }
                    let mut started = false;
                    for &(x, y) in seg {
                        let sx = map_x(x);
                        let sy = map_y(y).clamp(top - 80.0, top + height + 80.0);
                        let pt = point(px(sx), px(sy));
                        if started {
                            builder.line_to(pt);
                        } else {
                            builder.move_to(pt);
                            started = true;
                        }
                    }
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, color_hsla);
                    }
                }

                // Discrete points (Points mode).
                let paper_hsla: Hsla = design.paper.into();
                for &(px_val, py_val) in &sampled.points {
                    let sx = map_x(px_val);
                    let sy = map_y(py_val);
                    paint_circle(
                        point(px(sx), px(sy)),
                        4.5,
                        color_hsla,
                        1.5,
                        paper_hsla,
                        window,
                    );
                }
            }

            // Intersection markers.
            let paper_hsla: Hsla = design.paper.into();
            let text2_hsla: Hsla = design.text2.into();
            for pt in &snap.analysis.intersections {
                let sx = map_x(pt.x);
                let sy = map_y(pt.y);
                paint_circle(
                    point(px(sx), px(sy)),
                    4.0,
                    paper_hsla,
                    1.5,
                    text2_hsla,
                    window,
                );
                let label_x = if sx + 88.0 > left + width {
                    sx - 82.0
                } else {
                    sx + 7.0
                };
                let label_y = (sy - 16.0).clamp(top + 2.0, top + height - 16.0);
                paint_text(
                    &pt.label,
                    point(px(label_x), px(label_y)),
                    11.0,
                    text2_hsla,
                    None,
                    PlotFont::Mono,
                    TextAlign::Left,
                    window,
                    cx,
                );
            }
        }

        let paper_hsla: Hsla = design.paper.into();

        // Hover trace line / crosshair, active point dot, and floating readout tooltip.
        if snap.mode == GraphMode::Function
            && snap.analysis.domain.is_valid()
            && let Some(hx) = snap.hover_x
            && let Some(target) = active_trace_target(snap)
        {
            match target {
                ActiveTrace::Explicit(trace_curve, expr) => {
                    let hy = expr.eval_x_with_params(hx, &snap.analysis.param_values);
                    if hy.is_finite() {
                        let trace_color: Hsla = curve_color(design, trace_curve.color_slot).into();
                        let sx = map_x(hx);
                        stroke_segment(
                            point(px(sx), px(top)),
                            point(px(sx), px(top + height)),
                            1.0,
                            Some(&[px(3.0), px(3.0)]),
                            trace_color,
                            window,
                        );

                        let sy = map_y(hy);
                        if sy >= top - 4.0 && sy <= top + height + 4.0 {
                            paint_circle(
                                point(px(sx), px(sy)),
                                5.0,
                                trace_color,
                                2.0,
                                paper_hsla,
                                window,
                            );
                        }

                        let curve_label = snap
                            .curves_meta
                            .get(trace_curve.curve_idx)
                            .map_or("f(x)", |m| m.0.as_str());
                        paint_hover_tooltip(
                            sx,
                            sy.clamp(top + 24.0, top + height - 24.0),
                            rect,
                            &format!("x = {}", format_vi_fixed(hx, 2)),
                            &format!("{curve_label} = {}", format_vi_fixed(hy, 3)),
                            design,
                            window,
                            cx,
                        );
                    }
                }
                ActiveTrace::Implicit(trace_curve) => {
                    let cursor_y = snap.hover_y.unwrap_or(0.0);
                    let cursor_px = (map_x(hx), map_y(cursor_y));
                    if let Some((cx_val, cy_val)) =
                        closest_contour_point(&trace_curve.segments, cursor_px, &map_x, &map_y)
                    {
                        let trace_color: Hsla = curve_color(design, trace_curve.color_slot).into();
                        let sx = map_x(cx_val);
                        let sy = map_y(cy_val);
                        stroke_segment(
                            point(px(sx), px(top)),
                            point(px(sx), px(top + height)),
                            1.0,
                            Some(&[px(3.0), px(3.0)]),
                            trace_color,
                            window,
                        );
                        stroke_segment(
                            point(px(left), px(sy)),
                            point(px(left + width), px(sy)),
                            1.0,
                            Some(&[px(3.0), px(3.0)]),
                            trace_color,
                            window,
                        );
                        if sy >= top - 4.0 && sy <= top + height + 4.0 {
                            paint_circle(
                                point(px(sx), px(sy)),
                                5.0,
                                trace_color,
                                2.0,
                                paper_hsla,
                                window,
                            );
                        }
                        paint_hover_tooltip(
                            sx,
                            sy.clamp(top + 24.0, top + height - 24.0),
                            rect,
                            &format!("x = {}", format_vi_fixed(cx_val, 2)),
                            &format!("y = {}", format_vi_fixed(cy_val, 2)),
                            design,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    });

    // 2. Unclipped tick labels & axis names around the plot perimeter.
    if snap.exam.is_some() {
        return;
    }
    let tick_color: Hsla = design.text3.into();
    let x_label_y = top + height + 5.0;
    for &tx in &x_ticks {
        if tx.abs() < 1e-6 && bounds.x_min < 0.0 && bounds.x_max > 0.0 {
            continue;
        }
        let sx = map_x(tx);
        let text = format_vi_compact(tx);
        paint_text(
            &text,
            point(px(sx - 20.0), px(x_label_y)),
            11.0,
            tick_color,
            Some(40.0),
            PlotFont::Mono,
            TextAlign::Center,
            window,
            cx,
        );
    }

    for &ty in &y_ticks {
        if ty.abs() < 1e-6 && bounds.y_min < 0.0 && bounds.y_max > 0.0 {
            continue;
        }
        let sy = map_y(ty);
        let text = format_vi_compact(ty);
        paint_text(
            &text,
            point(px(left - 38.0), px(sy - 7.0)),
            11.0,
            tick_color,
            Some(33.0),
            PlotFont::Mono,
            TextAlign::Right,
            window,
            cx,
        );
    }

    // Italic x and y axis labels.
    let x_axis_y = if bounds.y_min <= 0.0 && bounds.y_max >= 0.0 {
        map_y(0.0)
    } else {
        top + height
    };
    let y_axis_x = if bounds.x_min <= 0.0 && bounds.x_max >= 0.0 {
        map_x(0.0)
    } else {
        left
    };

    paint_text(
        &snap.axis_names.0,
        point(
            px(left + width - 14.0),
            px((x_axis_y - 19.0).clamp(top + 2.0, top + height - 18.0)),
        ),
        14.0,
        tick_color,
        Some(24.0),
        PlotFont::MathItalic,
        TextAlign::Right,
        window,
        cx,
    );
    paint_text(
        &snap.axis_names.1,
        point(
            px((y_axis_x + 6.0).clamp(left + 4.0, left + width - 14.0)),
            px(top + 2.0),
        ),
        14.0,
        tick_color,
        Some(24.0),
        PlotFont::MathItalic,
        TextAlign::Left,
        window,
        cx,
    );
}

const EXAM_NUM_PX: f32 = 14.0;
const EXAM_FRAC_PX: f32 = 12.0;
const EXAM_NAME_PX: f32 = 16.0;
const EXAM_ARROW_EXT: f32 = 16.0;

/// Exam-style figure on the live canvas: the same marks as the Word picture
/// ([`crate::graph_exam`]), in theme ink so it reads in light and dark mode.
#[allow(clippy::too_many_lines, clippy::cast_possible_truncation)]
fn paint_exam_scene(
    snap: &PlotSnapshot,
    state: &GraphState,
    features: &Features,
    rect: Bounds<Pixels>,
    bounds: crate::graph_eval::PlotBounds,
    window: &mut Window,
    cx: &mut App,
) {
    let left: f32 = rect.origin.x.into();
    let top: f32 = rect.origin.y.into();
    let width: f32 = rect.size.width.into();
    let height: f32 = rect.size.height.into();
    let map_x = |x: f64| left + ((x - bounds.x_min) / bounds.x_span()) as f32 * width;
    let map_y = |y: f64| top + ((bounds.y_max - y) / bounds.y_span()) as f32 * height;
    let design = snap.design;
    let ink: Hsla = design.text.into();
    let paper: Hsla = design.paper.into();
    let (ox, oy) = (map_x(0.0), map_y(0.0));
    let dash_guide = [px(3.0), px(2.5)];

    // Dashed projections from extrema and intersections to both axes.
    for &(gx, gy) in &features.guides {
        let (x, y) = (map_x(gx), map_y(gy));
        if (y - oy).abs() > 0.5 {
            stroke_segment(
                point(px(x), px(y)),
                point(px(x), px(oy)),
                0.8,
                Some(&dash_guide),
                ink,
                window,
            );
        }
        if (x - ox).abs() > 0.5 {
            stroke_segment(
                point(px(x), px(y)),
                point(px(ox), px(y)),
                0.8,
                Some(&dash_guide),
                ink,
                window,
            );
        }
    }

    // Axes with arrowheads on the positive ends.
    let x_end = left + width + EXAM_ARROW_EXT;
    let y_end = top - EXAM_ARROW_EXT;
    stroke_segment(
        point(px(left - 4.0), px(oy)),
        point(px(x_end - 1.0), px(oy)),
        1.0,
        None,
        ink,
        window,
    );
    stroke_segment(
        point(px(ox), px(top + height + 4.0)),
        point(px(ox), px(y_end + 1.0)),
        1.0,
        None,
        ink,
        window,
    );
    for tri in [
        [
            (x_end, oy),
            (x_end - 8.0, oy - 3.2),
            (x_end - 8.0, oy + 3.2),
        ],
        [
            (ox, y_end),
            (ox - 3.2, y_end + 8.0),
            (ox + 3.2, y_end + 8.0),
        ],
    ] {
        let mut builder = PathBuilder::fill();
        builder.move_to(point(px(tri[0].0), px(tri[0].1)));
        builder.line_to(point(px(tri[1].0), px(tri[1].1)));
        builder.line_to(point(px(tri[2].0), px(tri[2].1)));
        builder.close();
        if let Ok(path) = builder.build() {
            window.paint_path(path, ink);
        }
    }

    // Asymptotes and curves, clipped to the plot box.
    window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
        let dash_asym = [px(5.0), px(3.0)];
        for &ax in &features.vertical_asymptotes {
            let x = map_x(ax);
            stroke_segment(
                point(px(x), px(top)),
                point(px(x), px(top + height)),
                0.9,
                Some(&dash_asym),
                ink,
                window,
            );
        }
        for &(a, b) in &features.slant_asymptotes {
            let (x1, x2) = (bounds.x_min, bounds.x_max);
            stroke_segment(
                point(px(map_x(x1)), px(map_y(a * x1 + b))),
                point(px(map_x(x2)), px(map_y(a * x2 + b))),
                0.9,
                Some(&dash_asym),
                ink,
                window,
            );
        }
        for sampled in &snap.analysis.curves {
            if sampled.color_slot.is_none() {
                continue;
            }
            let dashed = snap.curves_meta.get(sampled.curve_idx).is_some_and(|m| m.2);
            let stroke_w = if sampled.curve_idx == snap.selected_idx {
                2.0
            } else {
                1.6
            };
            for seg in &sampled.segments {
                if seg.len() < 2 {
                    continue;
                }
                let mut builder = PathBuilder::stroke(px(stroke_w));
                if dashed {
                    builder = builder.dash_array(&[px(6.0), px(3.5)]);
                }
                for (i, &(x, y)) in seg.iter().enumerate() {
                    let pt = point(
                        px(map_x(x)),
                        px(map_y(y).clamp(top - 400.0, top + height + 400.0)),
                    );
                    if i == 0 {
                        builder.move_to(pt);
                    } else {
                        builder.line_to(pt);
                    }
                }
                if let Ok(path) = builder.build() {
                    window.paint_path(path, ink);
                }
            }
        }
    });
    for &(dx, dy) in &features.dots {
        paint_circle(
            point(px(map_x(dx)), px(map_y(dy))),
            2.6,
            ink,
            0.0,
            ink,
            window,
        );
    }

    // Values on the axes, each on a small paper patch so a curve never runs through it.
    for mark in &features.x_marks {
        let x = map_x(mark.value);
        stroke_segment(
            point(px(x), px(oy - 2.5)),
            point(px(x), px(oy + 2.5)),
            1.0,
            None,
            ink,
            window,
        );
        let half = if mark.label.is_frac() { 17.0 } else { 12.0 };
        let cy = if mark.flip { oy - half } else { oy + half };
        paint_exam_label(
            &mark.label,
            x + mark.nudge as f32,
            cy,
            TextAlign::Center,
            ink,
            paper,
            window,
            cx,
        );
    }
    for mark in &features.y_marks {
        let y = map_y(mark.value);
        stroke_segment(
            point(px(ox - 2.5), px(y)),
            point(px(ox + 2.5), px(y)),
            1.0,
            None,
            ink,
            window,
        );
        let cy = y + mark.nudge as f32;
        if mark.flip {
            paint_exam_label(
                &mark.label,
                ox + 6.0,
                cy,
                TextAlign::Left,
                ink,
                paper,
                window,
                cx,
            );
        } else {
            paint_exam_label(
                &mark.label,
                ox - 6.0,
                cy,
                TextAlign::Right,
                ink,
                paper,
                window,
                cx,
            );
        }
    }

    // Axis names and the origin.
    let line_h = EXAM_NAME_PX * 1.25;
    paint_text(
        &snap.axis_names.0,
        point(px(x_end - 40.0), px(oy + 3.0)),
        EXAM_NAME_PX,
        ink,
        Some(40.0),
        PlotFont::MathItalic,
        TextAlign::Right,
        window,
        cx,
    );
    paint_text(
        &snap.axis_names.1,
        point(px(ox - 47.0), px(y_end - line_h * 0.5 + 6.0)),
        EXAM_NAME_PX,
        ink,
        Some(40.0),
        PlotFont::MathItalic,
        TextAlign::Right,
        window,
        cx,
    );
    paint_text(
        "O",
        point(px(ox - 44.0), px(oy + 1.0)),
        EXAM_NAME_PX,
        ink,
        Some(40.0),
        PlotFont::MathItalic,
        TextAlign::Right,
        window,
        cx,
    );

    // Curve names when several curves share the frame.
    let names = curve_name_positions(
        state,
        &snap.analysis.curves,
        bounds,
        &|x| f64::from(map_x(x)),
        &|y| f64::from(map_y(y)),
        f64::from(left),
    );
    for (name, nx, ny) in names {
        let (nx, ny) = (nx as f32, ny as f32);
        paint_text(
            &name,
            point(px(nx - 160.0), px(ny - EXAM_NUM_PX * 1.05)),
            EXAM_NUM_PX,
            ink,
            Some(160.0),
            PlotFont::MathItalic,
            TextAlign::Right,
            window,
            cx,
        );
    }
}

/// Paints an axis value centred vertically on `cy`; `align` says which side of `x` it sits on.
#[allow(clippy::too_many_arguments, clippy::cast_possible_truncation)]
fn paint_exam_label(
    label: &Label,
    x: f32,
    cy: f32,
    align: TextAlign,
    ink: Hsla,
    paper: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let w = label.approx_width() as f32 + 2.0;
    let left = match align {
        TextAlign::Left => x,
        TextAlign::Right => x - w,
        TextAlign::Center => x - w * 0.5,
    };
    let half_h = if label.is_frac() { 14.0 } else { 8.0 };
    window.paint_quad(quad(
        Bounds {
            origin: point(px(left - 2.0), px(cy - half_h)),
            size: size(px(w + 4.0), px(half_h * 2.0)),
        },
        Corners::all(px(2.0)),
        paper,
        Edges::all(px(0.0)),
        transparent_black(),
        BorderStyle::Solid,
    ));
    match label {
        Label::Text(text) => {
            paint_text(
                text,
                point(px(left - 10.0), px(cy - EXAM_NUM_PX * 0.66)),
                EXAM_NUM_PX,
                ink,
                Some(w + 20.0),
                PlotFont::Math,
                TextAlign::Center,
                window,
                cx,
            );
        }
        Label::Frac { negative, num, den } => {
            let sign_w = if *negative { EXAM_NUM_PX * 0.6 } else { 0.0 };
            let bar_left = left + sign_w;
            let bar_w = w - sign_w - 2.0;
            if *negative {
                paint_text(
                    "−",
                    point(px(left - 4.0), px(cy - EXAM_NUM_PX * 0.66)),
                    EXAM_NUM_PX,
                    ink,
                    Some(sign_w + 8.0),
                    PlotFont::Math,
                    TextAlign::Center,
                    window,
                    cx,
                );
            }
            paint_text(
                num,
                point(px(bar_left - 10.0), px(cy - EXAM_FRAC_PX * 1.25 - 1.0)),
                EXAM_FRAC_PX,
                ink,
                Some(bar_w + 20.0),
                PlotFont::Math,
                TextAlign::Center,
                window,
                cx,
            );
            stroke_segment(
                point(px(bar_left), px(cy)),
                point(px(bar_left + bar_w), px(cy)),
                0.8,
                None,
                ink,
                window,
            );
            paint_text(
                den,
                point(px(bar_left - 10.0), px(cy + 1.0)),
                EXAM_FRAC_PX,
                ink,
                Some(bar_w + 20.0),
                PlotFont::Math,
                TextAlign::Center,
                window,
                cx,
            );
        }
    }
}

enum ActiveTrace<'a> {
    Explicit(&'a SampledCurve, &'a crate::graph_eval::Expr),
    Implicit(&'a SampledCurve),
}

fn active_trace_target(snap: &PlotSnapshot) -> Option<ActiveTrace<'_>> {
    if let Some(selected) = snap.analysis.curves.get(snap.selected_idx)
        && selected.color_slot.is_some()
    {
        match selected.parsed.as_ref() {
            Some(ParsedCurve::Explicit(expr)) => {
                return Some(ActiveTrace::Explicit(selected, expr));
            }
            Some(ParsedCurve::Implicit(_)) if !selected.segments.is_empty() => {
                return Some(ActiveTrace::Implicit(selected));
            }
            _ => {}
        }
    }
    snap.analysis.curves.iter().find_map(|c| {
        c.color_slot?;
        match c.parsed.as_ref() {
            Some(ParsedCurve::Explicit(expr)) => Some(ActiveTrace::Explicit(c, expr)),
            Some(ParsedCurve::Implicit(_)) if !c.segments.is_empty() => {
                Some(ActiveTrace::Implicit(c))
            }
            _ => None,
        }
    })
}

/// Projects screen cursor `cursor_px` onto the closest point across all implicit contour segments.
fn closest_contour_point(
    segments: &[Vec<(f64, f64)>],
    cursor_px: (f32, f32),
    map_x: &impl Fn(f64) -> f32,
    map_y: &impl Fn(f64) -> f32,
) -> Option<(f64, f64)> {
    let mut best_dist_sq = f32::INFINITY;
    let mut best_pt: Option<(f64, f64)> = None;

    for seg in segments {
        for win in seg.windows(2) {
            let (ax, ay) = win[0];
            let (bx, by) = win[1];
            let sax = map_x(ax);
            let say = map_y(ay);
            let sbx = map_x(bx);
            let sby = map_y(by);
            let dx = sbx - sax;
            let dy = sby - say;
            let len_sq = dx * dx + dy * dy;
            let t = if len_sq > 1e-6 {
                (((cursor_px.0 - sax) * dx + (cursor_px.1 - say) * dy) / len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let px_proj = sax + dx * t;
            let py_proj = say + dy * t;
            let dist_sq = (cursor_px.0 - px_proj).powi(2) + (cursor_px.1 - py_proj).powi(2);
            if dist_sq < best_dist_sq {
                best_dist_sq = dist_sq;
                let tf = f64::from(t);
                best_pt = Some((ax + (bx - ax) * tf, ay + (by - ay) * tf));
            }
        }
    }

    best_pt
}

#[allow(clippy::too_many_arguments)]
fn paint_hover_tooltip(
    sx: f32,
    sy: f32,
    rect: Bounds<Pixels>,
    line1: &str,
    line2: &str,
    design: Design,
    window: &mut Window,
    cx: &mut App,
) {
    let card_w = 148.0_f32;
    let card_h = 44.0_f32;
    let left: f32 = rect.origin.x.into();
    let top: f32 = rect.origin.y.into();
    let width: f32 = rect.size.width.into();
    let height: f32 = rect.size.height.into();

    let card_x = if sx + 12.0 + card_w <= left + width - 4.0 {
        sx + 12.0
    } else {
        (sx - 12.0 - card_w).max(left + 4.0)
    };
    let card_y = (sy - card_h * 0.5).clamp(top + 4.0, top + height - card_h - 4.0);

    let card_bounds = Bounds {
        origin: point(px(card_x), px(card_y)),
        size: size(px(card_w), px(card_h)),
    };
    window.paint_quad(quad(
        card_bounds,
        Corners::all(px(8.0)),
        design.surface,
        Edges::all(px(1.0)),
        design.stroke,
        BorderStyle::Solid,
    ));

    let text_hsla: Hsla = design.text.into();
    paint_text(
        line1,
        point(px(card_x + 12.0), px(card_y + 6.0)),
        12.0,
        text_hsla,
        Some(card_w - 24.0),
        PlotFont::Mono,
        TextAlign::Left,
        window,
        cx,
    );
    paint_text(
        line2,
        point(px(card_x + 12.0), px(card_y + 23.0)),
        12.0,
        text_hsla,
        Some(card_w - 24.0),
        PlotFont::Mono,
        TextAlign::Left,
        window,
        cx,
    );
}

fn stroke_segment(
    from: Point<Pixels>,
    to: Point<Pixels>,
    width: f32,
    dash: Option<&[Pixels]>,
    color: Hsla,
    window: &mut Window,
) {
    let mut builder = PathBuilder::stroke(px(width));
    if let Some(d) = dash {
        builder = builder.dash_array(d);
    }
    builder.move_to(from);
    builder.line_to(to);
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn paint_circle(
    center: Point<Pixels>,
    radius: f32,
    fill_color: Hsla,
    border_width: f32,
    border_color: Hsla,
    window: &mut Window,
) {
    let center_x: f32 = center.x.into();
    let center_y: f32 = center.y.into();
    let d = radius * 2.0;
    let circle_bounds = Bounds {
        origin: point(px(center_x - radius), px(center_y - radius)),
        size: Size {
            width: px(d),
            height: px(d),
        },
    };
    window.paint_quad(quad(
        circle_bounds,
        Corners::all(px(radius)),
        fill_color,
        Edges::all(px(border_width)),
        border_color,
        BorderStyle::Solid,
    ));
}

#[derive(Clone, Copy)]
enum PlotFont {
    Mono,
    Math,
    MathItalic,
}

#[allow(clippy::too_many_arguments)]
fn paint_text(
    text: &str,
    origin: Point<Pixels>,
    font_size: f32,
    color: Hsla,
    align_width: Option<f32>,
    plot_font: PlotFont,
    align: TextAlign,
    window: &mut Window,
    cx: &mut App,
) {
    let mut font = window.text_style().font();
    match plot_font {
        PlotFont::Mono => {
            font.family = MONO_FONT.into();
        }
        PlotFont::Math => {
            font.family = MATH_FONT.into();
        }
        PlotFont::MathItalic => {
            font.family = MATH_FONT.into();
            font.style = FontStyle::Italic;
        }
    }
    let label_str: SharedString = text.to_owned().into();
    let run = TextRun {
        len: label_str.len(),
        font,
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let shaped = window
        .text_system()
        .shape_line(label_str, px(font_size), &[run], None);
    let _ = shaped.paint(
        origin,
        px(font_size * 1.25),
        align,
        align_width.map(px),
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use crate::design::{Design, ThemeMode};
    use crate::graph_eval::GraphState;
    use crate::i18n::Locale;

    use super::{export_graph_svg_with_options, export_graph_svg_with_options_for};

    #[test]
    fn graph_export_supports_transparent_bg_png_and_pdf() {
        let state = GraphState::default();
        let design = Design::for_mode(ThemeMode::Light);

        let opaque_svg = export_graph_svg_with_options(&state, design, false);
        assert!(opaque_svg.contains(r#"<rect x="0" y="0" width="680" height="300" fill=""#));

        let transparent_svg = export_graph_svg_with_options_for(&state, design, Locale::En, true);
        assert!(!transparent_svg.contains(r#"<rect x="0" y="0" width="680" height="300" fill=""#));
        assert!(transparent_svg.contains("Function graph"));

        let png = openmath_adapter_omml::svg_to_png_bytes(&transparent_svg, 150);
        assert!(png.is_ok());

        let pdf = openmath_adapter_omml::svg_to_pdf_bytes(&opaque_svg, 150);
        assert!(
            pdf.as_ref()
                .is_ok_and(|bytes| bytes.starts_with(b"%PDF-1.4"))
        );
    }
}
