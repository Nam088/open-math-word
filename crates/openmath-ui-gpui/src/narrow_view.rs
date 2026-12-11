use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Editor, GutterStyle};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled,
    Window, div, px, relative, rgba, transparent_black,
};
use openmath_domain::{InsertMode, OfficeTarget, SymbolCategory};

use crate::assets::equation_mark;
use crate::design::{Design, MATH_FONT, MONO_FONT, ThemeMode};
use crate::i18n::{current_locale, fmt, toggle_locale, tr};
use crate::math_render::{MathRenderStyle, fit_font_px, render_math_ast};
use crate::palette_view::{RibbonTab, ensure_preset_preview_cache};
use crate::snippets_view::SidebarTab;
use crate::text_util::truncate_chars;
use crate::tool_dialogs::ActiveDialog;
use crate::tool_panes::RightPaneMode;
use crate::workspace_view::{EquationWorkspace, OfficeProbeState, StatusLevel};

/// Default 16 quick symbols matching Artboards 36 & 37 (`8×2`).
const DEFAULT_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("α", r"\alpha"),
    ("β", r"\beta"),
    ("π", r"\pi"),
    ("∑", r"\sum_{i=1}^{n}"),
    ("∫", r"\int_{a}^{b}"),
    ("√", r"\sqrt{}"),
    ("≤", r"\le"),
    ("≥", r"\ge"),
    ("≠", r"\ne"),
    ("∞", r"\infty"),
    ("→", r"\to"),
    ("±", r"\pm"),
    ("×", r"\times"),
    ("÷", r"\div"),
    ("∂", r"\partial"),
    ("Δ", r"\Delta"),
];

const CALCULUS_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("∫", r"\int_{a}^{b}"),
    ("∬", r"\iint"),
    ("∮", r"\oint"),
    ("∑", r"\sum_{i=1}^{n}"),
    ("∏", r"\prod_{i=1}^{n}"),
    ("lim", r"\lim_{x \to 0}"),
    ("∂", r"\partial"),
    ("∇", r"\nabla"),
    ("∞", r"\infty"),
    ("dx", r"\,dx"),
    ("d/dx", r"\frac{d}{dx}"),
    ("∂/∂x", r"\frac{\partial}{\partial x}"),
    ("f′", r"f'(x)"),
    ("→", r"\to"),
    ("∈", r"\in"),
    ("∀", r"\forall"),
];

const FUNCTIONS_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("sin", r"\sin "),
    ("cos", r"\cos "),
    ("tan", r"\tan "),
    ("cot", r"\cot "),
    ("ln", r"\ln "),
    ("log", r"\log_{a}"),
    ("eˣ", r"e^{x}"),
    ("xⁿ", r"x^{n}"),
    ("a/b", r"\frac{a}{b}"),
    ("√", r"\sqrt{}"),
    ("ⁿ√", r"\sqrt[n]{}"),
    ("x̂", r"\hat{x}"),
    ("x̄", r"\bar{x}"),
    ("x⃗", r"\vec{x}"),
    ("ẋ", r"\dot{x}"),
    ("|x|", r"\left| x \right|"),
];

const GREEK_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("α", r"\alpha"),
    ("β", r"\beta"),
    ("γ", r"\gamma"),
    ("δ", r"\delta"),
    ("ε", r"\varepsilon"),
    ("θ", r"\theta"),
    ("λ", r"\lambda"),
    ("μ", r"\mu"),
    ("π", r"\pi"),
    ("ρ", r"\rho"),
    ("σ", r"\sigma"),
    ("φ", r"\varphi"),
    ("ω", r"\omega"),
    ("Δ", r"\Delta"),
    ("Σ", r"\Sigma"),
    ("Ω", r"\Omega"),
];

const RELATIONS_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("≤", r"\le"),
    ("≥", r"\ge"),
    ("≠", r"\ne"),
    ("≈", r"\approx"),
    ("≡", r"\equiv"),
    ("∝", r"\propto"),
    ("∈", r"\in"),
    ("∉", r"\notin"),
    ("⊂", r"\subset"),
    ("⊆", r"\subseteq"),
    ("∪", r"\cup"),
    ("∩", r"\cap"),
    ("⇒", r"\Rightarrow"),
    ("⇔", r"\Leftrightarrow"),
    ("∀", r"\forall"),
    ("∃", r"\exists"),
];

const DELIMITERS_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("( )", r"\left(  \right)"),
    ("[ ]", r"\left[  \right]"),
    ("{ }", r"\left\{  \right\}"),
    ("| |", r"\left|  \right|"),
    ("‖ ‖", r"\left\|  \right\|"),
    ("⟨ ⟩", r"\left\langle  \right\rangle"),
    ("⌊ ⌋", r"\left\lfloor  \right\rfloor"),
    ("⌈ ⌉", r"\left\lceil  \right\rceil"),
    ("(", "("),
    (")", ")"),
    ("[", "["),
    ("]", "]"),
    ("↑", r"\uparrow"),
    ("↓", r"\downarrow"),
    ("↔", r"\leftrightarrow"),
    ("↦", r"\mapsto"),
];

const CHEMISTRY_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("H₂O", r"\ce{H2O}"),
    ("CO₂", r"\ce{CO2}"),
    ("H⁺", r"\ce{H+}"),
    ("OH⁻", r"\ce{OH-}"),
    ("→", r"\rightarrow"),
    ("⇌", r"\rightleftharpoons"),
    ("↑", r"\uparrow"),
    ("↓", r"\downarrow"),
    ("ΔH", r"\Delta H"),
    ("°C", r"^{\circ}\text{C}"),
    ("ħ", r"\hbar"),
    ("Ω", r"\Omega"),
    ("μ", r"\mu"),
    ("λ", r"\lambda"),
    ("ν", r"\nu"),
    ("Å", r"\text{\AA}"),
];

const PRESET_QUICK_SYMBOLS: [(&str, &str); 16] = [
    ("a/b", r"\frac{a}{b}"),
    ("x²", r"x^{2}"),
    ("xᵢ", r"x_{i}"),
    ("√x", r"\sqrt{x}"),
    ("2×2", r"\begin{bmatrix} a & b \\ c & d \end{bmatrix}"),
    ("{x}", r"\begin{cases} x + y = 1 \\ x - y = 0 \end{cases}"),
    ("∫", r"\int_{0}^{\infty} f(x)\,dx"),
    ("∑", r"\sum_{k=1}^{n} a_k"),
    ("lim", r"\lim_{x \to 0} \frac{\sin x}{x}"),
    ("x₁,₂", r"x = \frac{-b \pm \sqrt{b^{2}-4ac}}{2a}"),
    ("eⁱᵖ", r"e^{i\pi} + 1 = 0"),
    ("a²+b²", r"a^{2} + b^{2} = c^{2}"),
    ("Cₙᵏ", r"\binom{n}{k}"),
    ("sin²", r"\sin^{2}x + \cos^{2}x = 1"),
    ("Δ", r"\Delta = b^{2} - 4ac"),
    ("v⃗", r"\vec{v} = \frac{d\vec{r}}{dt}"),
];

/// Renders the narrow `<= 480px` Word Task Pane layout (Artboards 36–37, Light/Dark/HC).
pub(crate) fn render_narrow_workspace(
    workspace: &mut EquationWorkspace,
    window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    ensure_preset_preview_cache(&workspace.services, cx);
    let viewport_w = f32::from(window.viewport_size().width);
    let design = Design::get(cx);

    v_flex()
        .id("narrow-workspace")
        .size_full()
        .min_h_0()
        .min_w_0()
        .bg(design.bg)
        .text_color(design.text)
        .text_size(px(13.0))
        .line_height(px(20.0))
        .overflow_hidden()
        .child(render_compact_header(workspace, &design, cx))
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .overflow_y_scrollbar()
                .id("narrow-workspace-scroll")
                .child(
                    v_flex()
                        .flex_shrink_0()
                        .min_h_full()
                        .w_full()
                        .min_w_0()
                        .child(render_display_mode_bar(workspace, &design, cx))
                        .child(render_compact_tab_strip(workspace, &design, cx))
                        .child(render_quick_symbol_grid(workspace, &design, cx))
                        .child(render_compact_canvas(workspace, &design, viewport_w, cx))
                        .child(render_collapsible_latex_bar(workspace, &design, cx))
                        .child(render_compact_action_row(workspace, &design, cx))
                        .child(render_embedded_library_card(workspace, &design, cx)),
                ),
        )
        .into_any_element()
}

/// 1. Compact Header (`40px`, brand badge + title + host status + theme + lang + shortcuts).
fn render_compact_header(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let locale = current_locale(cx);
    let hover = design.hover;
    let hover_border = design.hover_border();
    let host = match workspace.office_target {
        OfficeTarget::Word => m.common.word.as_str(),
        OfficeTarget::PowerPoint => m.common.powerpoint.as_str(),
    };
    let dot_color = match workspace.office_probe {
        OfficeProbeState::Ready(ctx) if ctx.running => design.success,
        OfficeProbeState::Probing => design.warning,
        OfficeProbeState::Ready(_) | OfficeProbeState::Unknown => design.text3,
    };

    let (theme_icon, next_theme) = match design.mode {
        ThemeMode::Light => (IconName::Moon, m.chrome.theme_dark.as_str()),
        ThemeMode::Dark => (IconName::Contrast, m.chrome.theme_hc.as_str()),
        ThemeMode::HighContrast => (IconName::Sun, m.chrome.theme_light.as_str()),
    };
    let theme_label = fmt(&m.chrome.narrow_theme_switch_fmt, &[("next", next_theme)]);

    let next_locale = locale.toggle();
    let lang_tip: SharedString = fmt(
        &m.chrome.lang_switch_fmt,
        &[
            ("current", locale.native_name()),
            ("next", next_locale.native_name()),
        ],
    )
    .into();
    let lang_btn = h_flex()
        .id("narrow-lang-toggle")
        .role(Role::Button)
        .aria_label(lang_tip.clone())
        .w(px(28.0))
        .h(px(28.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(transparent_black())
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(design.text2)
        .cursor_pointer()
        .hover(move |s| s.bg(hover).border_color(hover_border))
        .tooltip(move |window, cx| Tooltip::new(lang_tip.clone()).build(window, cx))
        .on_click(cx.listener(|_this, _, _, cx| {
            toggle_locale(cx);
            cx.notify();
        }))
        .child(locale.short_label());

    h_flex()
        .w_full()
        .min_w_0()
        .h(px(40.0))
        .flex_shrink_0()
        .items_center()
        .gap(px(8.0))
        .pl(px(12.0))
        .pr(px(8.0))
        .border_b_1()
        .border_color(design.stroke)
        .child(
            h_flex()
                .size(px(20.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(equation_mark().size(px(18.0)).text_color(design.text)),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(13.0))
                .text_color(design.text)
                .whitespace_nowrap()
                .child(m.chrome.app_title.as_str()),
        )
        .child(
            h_flex()
                .id("narrow-host-toggle")
                .role(Role::Button)
                .aria_label(fmt(&m.chrome.narrow_host_toggle_fmt, &[("host", host)]))
                .min_w_0()
                .flex_shrink_0()
                .h(px(24.0))
                .px(px(8.0))
                .gap(px(4.0))
                .items_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.office_target = match this.office_target {
                        OfficeTarget::Word => OfficeTarget::PowerPoint,
                        OfficeTarget::PowerPoint => OfficeTarget::Word,
                    };
                    this.office_probe = OfficeProbeState::Unknown;
                    this.refresh_office_status(cx);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded_full()
                        .bg(dot_color),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.0))
                        .text_color(design.text2)
                        .whitespace_nowrap()
                        .child(host),
                ),
        )
        .child(div().flex_1())
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(4.0))
                .child(
                    compact_icon_button(
                        "narrow-theme-cycle",
                        theme_icon,
                        theme_label,
                        28.0,
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.cycle_theme(window, cx);
                    })),
                )
                .child(lang_btn)
                .child(
                    compact_icon_button(
                        "narrow-open-shortcuts",
                        IconName::Keyboard,
                        m.chrome.narrow_shortcuts_tooltip.as_str(),
                        28.0,
                        design,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(ActiveDialog::Shortcuts, window, cx);
                    })),
                ),
        )
}

/// 2. Full-width segmented switch: Inline | Display (`h(26)`).
fn render_display_mode_bar(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let hover = design.hover;
    let modes = [
        (
            "narrow-mode-inline",
            m.common.inline_mode.as_str(),
            InsertMode::Inline,
        ),
        (
            "narrow-mode-display",
            m.common.display_mode.as_str(),
            InsertMode::Display,
        ),
    ];

    div()
        .w_full()
        .flex_shrink_0()
        .px(px(12.0))
        .pt(px(8.0))
        .child(
            design
                .segmented()
                .w_full()
                .children(modes.into_iter().map(|(id, label, mode)| {
                    let selected = workspace.insert_mode == mode;
                    h_flex()
                        .id(id)
                        .role(Role::Button)
                        .aria_label(label)
                        .flex_1()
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
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.insert_mode = mode;
                            cx.notify();
                        }))
                        .child(label)
                })),
        )
}

/// 3. Compact Horizontal Tab Strip (`h(32)`, 10 short labels, `2px` active bottom bar).
fn render_compact_tab_strip(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let hover = design.hover;
    let active_tab = workspace.active_ribbon_tab;
    let tabs = [
        (
            RibbonTab::Category(SymbolCategory::Basic),
            m.ribbon.short_basic.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Calculus),
            m.ribbon.short_calc.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Matrices),
            m.ribbon.short_matrix.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Functions),
            m.ribbon.short_func.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Greek),
            m.ribbon.short_greek.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Relations),
            m.ribbon.short_rel.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Delimiters),
            m.ribbon.short_delim.as_str(),
        ),
        (
            RibbonTab::Category(SymbolCategory::Chemistry),
            m.ribbon.short_sci.as_str(),
        ),
        (RibbonTab::QuickPresets, m.ribbon.short_preset.as_str()),
        (RibbonTab::Tools, m.ribbon.short_tools.as_str()),
    ];

    // Fade the right edge: ten tabs never fit a narrow window, and a hard cut ("Ngo") gave no
    // hint that the strip scrolls sideways.
    let fade_to: gpui_kit::Hsla = design.bg.into();
    let fade_from = gpui_kit::Hsla { a: 0.0, ..fade_to };
    div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .mt(px(8.0))
        .px(px(4.0))
        .border_b_1()
        .border_color(design.stroke)
        .child(
            h_flex()
                .id("narrow-ribbon-tabs")
                .role(Role::TabList)
                .aria_label(m.ribbon.narrow_tabs_aria.as_str())
                .w_full()
                .overflow_x_scroll()
                .children(tabs.into_iter().enumerate().map(|(idx, (tab, label))| {
                    let selected = tab == active_tab;
                    div()
                        .id(("narrow-tab", idx))
                        .role(Role::Tab)
                        .aria_label(label)
                        .relative()
                        .flex_shrink_0()
                        .h(px(32.0))
                        .px(px(12.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .whitespace_nowrap()
                        .text_size(px(13.0))
                        .font_weight(if selected {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if selected { design.text } else { design.text2 })
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.active_ribbon_tab = tab;
                            cx.notify();
                        }))
                        .child(label)
                        .when(selected, |tab_el| {
                            tab_el.child(
                                div()
                                    .absolute()
                                    .left(px(12.0))
                                    .right(px(12.0))
                                    .bottom_0()
                                    .h(px(2.0))
                                    .rounded(px(1.0))
                                    .bg(if design.is_hc {
                                        design.accent_text
                                    } else {
                                        design.text
                                    }),
                            )
                        })
                })),
        )
        // Painted after the tabs so it sits on top of them.
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(36.0))
                .bg(gpui_kit::linear_gradient(
                    90.0,
                    gpui_kit::linear_color_stop(fade_from, 0.0),
                    gpui_kit::linear_color_stop(fade_to, 1.0),
                )),
        )
}

/// 4. Quick Symbol Grid (`8×2` = 16 compact `32px` buttons, contextual to active narrow tab).
fn render_quick_symbol_grid(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    if workspace.active_ribbon_tab == RibbonTab::Tools {
        return render_narrow_tools_grid(design, cx);
    }

    let hover = design.hover;
    let hover_border = design.hover_border();
    let subtle = design.subtle;
    let text = design.text;

    let symbols: &[(&str, &str); 16] = match workspace.active_ribbon_tab {
        RibbonTab::Category(SymbolCategory::Basic | SymbolCategory::Matrices) => {
            &DEFAULT_QUICK_SYMBOLS
        }
        RibbonTab::Category(SymbolCategory::Calculus) => &CALCULUS_QUICK_SYMBOLS,
        RibbonTab::Category(SymbolCategory::Functions) => &FUNCTIONS_QUICK_SYMBOLS,
        RibbonTab::Category(SymbolCategory::Greek) => &GREEK_QUICK_SYMBOLS,
        RibbonTab::Category(SymbolCategory::Relations) => &RELATIONS_QUICK_SYMBOLS,
        RibbonTab::Category(SymbolCategory::Delimiters) => &DELIMITERS_QUICK_SYMBOLS,
        RibbonTab::Category(SymbolCategory::Chemistry) => &CHEMISTRY_QUICK_SYMBOLS,
        RibbonTab::QuickPresets => &PRESET_QUICK_SYMBOLS,
        RibbonTab::Tools => &DEFAULT_QUICK_SYMBOLS,
    };

    let m = tr(cx);
    let render_row = |offset: usize,
                      slice: &[(&'static str, &'static str)],
                      cx: &mut Context<EquationWorkspace>| {
        h_flex()
            .w_full()
            .gap(px(4.0))
            .children(slice.iter().enumerate().map(|(i, &(display, template))| {
                let display_str = display.to_owned();
                let template_str = template.to_owned();
                let font_size = if display.chars().count() > 2 {
                    12.0
                } else {
                    16.0
                };
                h_flex()
                    .id(("narrow-sym", offset + i))
                    .role(Role::Button)
                    .aria_label(fmt(
                        &m.chrome.narrow_symbol_aria_fmt,
                        &[("symbol", display)],
                    ))
                    .flex_1()
                    .min_w_0()
                    .h(px(32.0))
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(transparent_black())
                    .font_family(MATH_FONT)
                    .text_size(px(font_size))
                    .text_color(text)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover).border_color(hover_border))
                    .active(move |s| s.bg(subtle))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.insert_symbol_template(&display_str, &template_str, window, cx);
                    }))
                    .child(display)
            }))
    };

    let top_row = render_row(0, &symbols[..8], cx);
    let bottom_row = render_row(8, &symbols[8..], cx);

    v_flex()
        .w_full()
        .flex_shrink_0()
        .px(px(12.0))
        .py(px(8.0))
        .gap(px(4.0))
        .child(top_row)
        .child(bottom_row)
        .into_any_element()
}

/// Compact `2×2` quick tools launcher when `Công cụ` tab is selected in narrow pane.
fn render_narrow_tools_grid(design: &Design, cx: &mut Context<EquationWorkspace>) -> AnyElement {
    let m = tr(cx);
    let hover = design.hover;
    let hover_border = design.hover_border();
    let stroke = design.stroke;
    let surface = design.surface;
    let text = design.text;
    let text2 = design.text2;
    let tool_btn = move |id: &'static str, icon: IconName, label: &'static str| {
        h_flex()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .flex_1()
            .min_w_0()
            .h(px(32.0))
            .px(px(8.0))
            .gap(px(8.0))
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .border_1()
            .border_color(stroke)
            .bg(surface)
            .text_size(px(12.0))
            .text_color(text)
            .cursor_pointer()
            .hover(move |s| s.bg(hover).border_color(hover_border))
            .child(Icon::new(icon).with_size(px(14.0)).text_color(text2))
            .child(div().truncate().child(label))
    };

    v_flex()
        .w_full()
        .flex_shrink_0()
        .px(px(12.0))
        .py(px(8.0))
        .gap(px(4.0))
        .child(
            h_flex()
                .w_full()
                .gap(px(4.0))
                .child(
                    tool_btn(
                        "narrow-tool-ocr-img",
                        IconName::Image,
                        m.ribbon.tool_ocr_image.as_str(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(ActiveDialog::Ocr { handwriting: false }, window, cx);
                    })),
                )
                .child(
                    tool_btn(
                        "narrow-tool-ocr-ink",
                        IconName::PenTool,
                        m.ribbon.tool_ocr_handwriting.as_str(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(ActiveDialog::Ocr { handwriting: true }, window, cx);
                    })),
                )
                .child(
                    tool_btn(
                        "narrow-tool-save",
                        IconName::Check,
                        m.snippets.save_confirm.as_str(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(ActiveDialog::SaveTemplate, window, cx);
                    })),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .gap(px(4.0))
                .child(
                    tool_btn(
                        "narrow-tool-shortcuts",
                        IconName::Keyboard,
                        m.ribbon.tool_shortcuts.as_str(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(ActiveDialog::Shortcuts, window, cx);
                    })),
                )
                .child(
                    tool_btn(
                        "narrow-tool-welcome",
                        IconName::Lightbulb,
                        m.ribbon.tool_welcome.as_str(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_dialog(ActiveDialog::Welcome, window, cx);
                    })),
                ),
        )
        .into_any_element()
}

/// 5. Compact 2D Canvas (`mx(12)`, `h(144)`, live 2D AST or empty placeholder).
fn render_compact_canvas(
    workspace: &EquationWorkspace,
    design: &Design,
    viewport_w: f32,
    cx: &Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let raw = workspace.current_latex(cx);
    let is_empty = raw.trim().is_empty();

    let content = if is_empty {
        h_flex()
            .items_center()
            .justify_center()
            .gap(px(2.0))
            .child(
                div()
                    .font_family(MATH_FONT)
                    .text_size(px(22.0))
                    .text_color(design.ghost)
                    .child(m.preview.empty_canvas_placeholder.as_str()),
            )
            .child(
                div()
                    .w(px(2.0))
                    .h(px(24.0))
                    .rounded(px(1.0))
                    .bg(design.accent),
            )
            .into_any_element()
    } else if let Some(ast) = &workspace.preview_ast {
        // Shrink long formulas to fit the stage (12px margins + 12px padding each side) rather
        // than clipping them; very long ones still scroll at the 13px floor.
        let available = (viewport_w - 48.0).max(120.0);
        render_math_ast(
            ast,
            MathRenderStyle::new(
                *design,
                fit_font_px(ast, available, 21.0, 13.0),
                workspace.math_font.font_family(),
            ),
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
            .child(truncate_chars(&raw, 40))
            .into_any_element()
    };

    let mut stage = div()
        .relative()
        .flex_shrink_0()
        .mx(px(12.0))
        .h(px(144.0))
        .flex()
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_empty {
            design.stroke2
        } else {
            design.stroke
        })
        .when(is_empty, Styled::border_dashed)
        .bg(design.paper)
        .overflow_hidden()
        .child(
            div()
                .id("narrow-canvas-scroll")
                .flex_1()
                .size_full()
                .min_w_0()
                .min_h_0()
                .overflow_scroll()
                .flex()
                .items_center()
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .min_w_full()
                        .min_h_full()
                        .items_center()
                        .px(px(12.0))
                        .py(px(8.0))
                        .child(div().flex_shrink_0().mx_auto().my_auto().child(content)),
                ),
        );

    if !design.is_dark {
        stage = stage.shadow(vec![design.drop_shadow(1.0, 2.0)]);
    }

    if let Some(err) = workspace
        .preview_error
        .as_ref()
        .filter(|_| !workspace.preview_pending && !is_empty)
    {
        stage = stage.child(
            div()
                .absolute()
                .left(px(8.0))
                .right(px(8.0))
                .bottom(px(8.0))
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(design.danger_soft)
                .border_1()
                .border_color(design.danger_line)
                .text_size(px(12.0))
                .text_color(design.danger)
                .truncate()
                .child(err.clone()),
        );
    }

    stage
}

/// 6. Collapsible Single-Line LaTeX Bar (`mx(12)`, `mt(8)`, expands to live `workspace.editor`).
#[allow(clippy::too_many_lines)]
fn render_collapsible_latex_bar(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let expanded = workspace.narrow_latex_expanded;
    let raw = workspace.current_latex(cx);
    let single_line: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");

    v_flex()
        .flex_shrink_0()
        .mx(px(12.0))
        .mt(px(8.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .mb(px(4.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text2)
                        .child(m.common.latex.as_str()),
                )
                .child(
                    compact_icon_button(
                        "narrow-latex-toggle",
                        if expanded {
                            IconName::ChevronUp
                        } else {
                            IconName::ChevronDown
                        },
                        if expanded {
                            m.editor.narrow_collapse_latex.as_str()
                        } else {
                            m.editor.narrow_expand_latex.as_str()
                        },
                        28.0,
                        design,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.narrow_latex_expanded = !this.narrow_latex_expanded;
                        cx.notify();
                    })),
                ),
        )
        .when(!expanded, |card| {
            card.child(
                div()
                    .id("narrow-latex-collapsed-line")
                    .w_full()
                    .font_family(MONO_FONT)
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(if single_line.is_empty() {
                        design.text3
                    } else {
                        design.text
                    })
                    .truncate()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.narrow_latex_expanded = true;
                        cx.notify();
                    }))
                    .child(if single_line.is_empty() {
                        m.editor.empty_code_hint.clone()
                    } else {
                        single_line
                    }),
            )
        })
        .when(expanded, |card| {
            card.child(
                div()
                    .w_full()
                    .h(px(96.0))
                    .mt(px(4.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(design.stroke2)
                    .bg(design.paper)
                    .px(px(8.0))
                    .py(px(4.0))
                    .child(
                        Editor::new(&workspace.editor)
                            .h(relative(1.0))
                            .appearance(false)
                            .bordered(false)
                            .font_family(MONO_FONT)
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .px_0()
                            .gutter_style(
                                GutterStyle::default()
                                    .with_gap(px(4.0))
                                    .with_line_number_font_size(px(12.0))
                                    .with_line_number_color(design.text3.into())
                                    .with_active_line_number_color(design.text.into()),
                            ),
                    ),
            )
        })
}

/// 7. Compact Action Row (Insert into Word/PowerPoint + `34x34` Copy + `34x34` Export).
fn render_compact_action_row(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let accent_pressed = design.accent_pressed;
    let host = match workspace.office_target {
        OfficeTarget::Word => m.common.word.as_str(),
        OfficeTarget::PowerPoint => m.common.powerpoint.as_str(),
    };
    let busy = workspace.status_level == StatusLevel::Busy;
    let primary_label = if busy {
        m.actions.inserting_busy.clone()
    } else {
        fmt(&m.actions.insert_into_fmt, &[("host", host)])
    };

    h_flex()
        .w_full()
        .flex_shrink_0()
        .items_center()
        .px(px(12.0))
        .py(px(8.0))
        .gap(px(8.0))
        .child(
            h_flex()
                .id("narrow-insert-primary")
                .role(Role::Button)
                .aria_label(primary_label.clone())
                .flex_1()
                .min_w_0()
                .h(px(36.0))
                .px(px(12.0))
                .gap(px(8.0))
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .border_1()
                .border_color(if design.is_hc {
                    design.accent_line
                } else {
                    rgba(0x0000_0000)
                })
                .bg(design.accent)
                .text_color(design.on_accent)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .when(busy, |btn| btn.opacity(0.72))
                .when(!busy, |btn| {
                    btn.cursor_pointer()
                        .hover(move |s| s.opacity(0.92))
                        .active(move |s| s.bg(accent_pressed))
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.status_level != StatusLevel::Busy {
                        this.trigger_primary_insert(cx);
                    }
                }))
                .when(busy, |btn| {
                    btn.child(
                        Icon::new(IconName::LoaderCircle)
                            .with_size(px(14.0))
                            .text_color(design.on_accent),
                    )
                })
                .child(div().min_w_0().truncate().child(primary_label)),
        )
        .child(
            bordered_icon_button(
                "narrow-copy-btn",
                IconName::Copy,
                m.common.copy.as_str(),
                36.0,
                design,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.trigger_copy(this.copy_format, cx);
            })),
        )
        .child(
            bordered_icon_button(
                "narrow-export-btn",
                IconName::Download,
                m.common.export.as_str(),
                36.0,
                design,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.trigger_export_file(this.export_format, window, cx);
            })),
        )
}

/// 8. Bottom Embedded Library Card (Templates | History + scrollable `44px` compact rows).
#[allow(clippy::too_many_lines)]
fn render_embedded_library_card(
    workspace: &EquationWorkspace,
    design: &Design,
    cx: &mut Context<EquationWorkspace>,
) -> Div {
    let m = tr(cx);
    let hover = design.hover;
    let active_tab = workspace.sidebar_tab;
    let current_latex = workspace.current_latex(cx);

    let tabs = h_flex()
        .w_full()
        .flex_shrink_0()
        .px(px(8.0))
        .border_b_1()
        .border_color(design.stroke)
        .children(
            [
                (
                    "narrow-lib-snippets",
                    SidebarTab::Snippets,
                    m.snippets.tab_templates.as_str(),
                ),
                (
                    "narrow-lib-history",
                    SidebarTab::History,
                    m.snippets.tab_history.as_str(),
                ),
            ]
            .into_iter()
            .map(|(id, tab, label)| {
                let selected = tab == active_tab;
                div()
                    .id(id)
                    .role(Role::Tab)
                    .aria_label(label)
                    .relative()
                    .h(px(36.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .font_weight(if selected {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if selected { design.text } else { design.text2 })
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.sidebar_tab = tab;
                        this.right_pane = match tab {
                            SidebarTab::Snippets => RightPaneMode::Snippets,
                            SidebarTab::History => RightPaneMode::History,
                        };
                        cx.notify();
                    }))
                    .child(label)
                    .when(selected, |tab_el| {
                        tab_el.child(
                            div()
                                .absolute()
                                .left(px(12.0))
                                .right(px(12.0))
                                .bottom_0()
                                .h(px(2.0))
                                .rounded(px(1.0))
                                .bg(if design.is_hc {
                                    design.accent_text
                                } else {
                                    design.text
                                }),
                        )
                    })
            }),
        );

    let list_body =
        match active_tab {
            SidebarTab::Snippets => {
                if workspace.snippets.is_empty() {
                    empty_library_notice(m.snippets.empty_templates_title.as_str(), design)
                        .into_any_element()
                } else {
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .min_w_0()
                        .p(px(8.0))
                        .gap(px(4.0))
                        .overflow_y_scrollbar()
                        .id("narrow-snippets-list")
                        .children(workspace.snippets.iter().enumerate().map(|(idx, snippet)| {
                            let is_active = snippet.latex == current_latex;
                            let latex_to_load = snippet.latex.clone();
                            let preview_el =
                                render_compact_formula_cell(&snippet.latex, workspace, design);
                            narrow_library_row(
                                ("narrow-snippet-row", idx),
                                is_active,
                                preview_el,
                                snippet.title.clone(),
                                design,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.load_latex(&latex_to_load, window, cx);
                                },
                            ))
                        }))
                        .into_any_element()
                }
            }
            SidebarTab::History => {
                if workspace.recent_history.is_empty() {
                    empty_library_notice(m.snippets.empty_history_title.as_str(), design)
                        .into_any_element()
                } else {
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .min_w_0()
                        .p(px(8.0))
                        .gap(px(4.0))
                        .overflow_y_scrollbar()
                        .id("narrow-history-list")
                        .children(workspace.recent_history.iter().enumerate().map(
                            |(idx, entry)| {
                                let is_active = entry.latex == current_latex;
                                let latex_to_load = entry.latex.clone();
                                let mode_label = match entry.mode {
                                    InsertMode::Inline => m.common.inline_mode.as_str(),
                                    InsertMode::Display => m.common.display_mode.as_str(),
                                };
                                let (preview_el, readable_label) =
                                    render_compact_history_cell(&entry.latex, workspace, design);
                                let row_label = if readable_label.is_empty() {
                                    mode_label.to_owned()
                                } else {
                                    format!("{mode_label} · {readable_label}")
                                };
                                narrow_library_row(
                                    ("narrow-history-row", idx),
                                    is_active,
                                    preview_el,
                                    row_label,
                                    design,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.load_latex(&latex_to_load, window, cx);
                                    },
                                ))
                            },
                        ))
                        .into_any_element()
                }
            }
        };

    let mut card = v_flex()
        .flex_1()
        .min_h(px(152.0))
        .min_w_0()
        .mx(px(12.0))
        .mb(px(12.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .overflow_hidden()
        .child(tabs)
        .child(list_body);
    if !design.is_dark {
        card = card.shadow(vec![design.drop_shadow(1.0, 2.0)]);
    }
    card
}

fn render_compact_history_cell(
    latex: &str,
    workspace: &EquationWorkspace,
    design: &Design,
) -> (AnyElement, String) {
    if let Ok(preview) = workspace.services.build_live_preview(latex) {
        let readable = if preview.unicode_math.trim().is_empty() {
            String::new()
        } else {
            truncate_chars(preview.unicode_math.trim(), 22)
        };
        if let Some(ast) = &preview.ast {
            return (
                render_math_ast(
                    ast,
                    MathRenderStyle::new(
                        *design,
                        fit_font_px(ast, 80.0, 13.0, 6.0),
                        workspace.math_font.font_family(),
                    ),
                ),
                readable,
            );
        }
        if !preview.unicode_math.is_empty() {
            return (
                div()
                    .font_family(MATH_FONT)
                    .text_size(px(14.0))
                    .text_color(design.text)
                    .truncate()
                    .child(preview.unicode_math)
                    .into_any_element(),
                readable,
            );
        }
    }
    (
        div()
            .font_family(MONO_FONT)
            .text_size(px(12.0))
            .text_color(design.text2)
            .truncate()
            .child(truncate_chars(latex, 16))
            .into_any_element(),
        String::new(),
    )
}

fn render_compact_formula_cell(
    latex: &str,
    workspace: &EquationWorkspace,
    design: &Design,
) -> AnyElement {
    if let Ok(preview) = workspace.services.build_live_preview(latex) {
        if let Some(ast) = &preview.ast {
            // Thumbnails are 84px wide: scale the formula down to fit instead of cropping it.
            return render_math_ast(
                ast,
                MathRenderStyle::new(
                    *design,
                    fit_font_px(ast, 80.0, 13.0, 6.0),
                    workspace.math_font.font_family(),
                ),
            );
        }
        if !preview.unicode_math.is_empty() {
            return div()
                .font_family(MATH_FONT)
                .text_size(px(14.0))
                .text_color(design.text)
                .truncate()
                .child(preview.unicode_math)
                .into_any_element();
        }
    }
    div()
        .font_family(MONO_FONT)
        .text_size(px(12.0))
        .text_color(design.text2)
        .truncate()
        .child(truncate_chars(latex, 16))
        .into_any_element()
}

fn narrow_library_row(
    id: impl Into<ElementId>,
    active: bool,
    preview: AnyElement,
    label: String,
    design: &Design,
) -> Stateful<Div> {
    let hover = design.hover;
    let hover_border = design.hover_border();
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .min_h(px(44.0))
        .px(px(8.0))
        .gap(px(8.0))
        .items_center()
        .overflow_hidden()
        .rounded(px(8.0))
        .border_1()
        .border_color(if active && design.is_hc {
            design.accent_line
        } else {
            rgba(0x0000_0000)
        })
        .bg(if active {
            if design.is_hc {
                design.accent_soft
            } else {
                design.subtle
            }
        } else {
            rgba(0x0000_0000)
        })
        .cursor_pointer()
        .hover(move |s| {
            if active {
                s.border_color(hover_border)
            } else {
                s.bg(hover).border_color(hover_border)
            }
        })
        .child(
            div()
                .w(px(84.0))
                .flex_shrink_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_start()
                .child(preview),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.0))
                .text_color(if active && design.is_hc {
                    design.accent_text
                } else {
                    design.text2
                })
                .child(label),
        )
}

fn empty_library_notice(message: &'static str, design: &Design) -> Div {
    v_flex()
        .flex_1()
        .w_full()
        .p(px(16.0))
        .items_center()
        .justify_center()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(design.text3)
                .text_center()
                .child(message),
        )
}

fn compact_icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<SharedString>,
    size_px: f32,
    design: &Design,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let tip = label.clone();
    let hover = design.hover;
    let hover_border = design.hover_border();
    let icon_px = if size_px <= 28.0 { 14.0 } else { 16.0 };
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(transparent_black())
        .text_color(design.text2)
        .cursor_pointer()
        .hover(move |s| s.bg(hover).border_color(hover_border))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(Icon::new(icon).with_size(px(icon_px)))
}

fn bordered_icon_button(
    id: impl Into<ElementId>,
    icon: IconName,
    label: &'static str,
    size_px: f32,
    design: &Design,
) -> Stateful<Div> {
    let hover = design.hover;
    let hover_border = design.hover_border();
    let subtle = design.subtle;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_color(design.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover).border_color(hover_border))
        .active(move |s| s.bg(subtle))
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
        .child(Icon::new(icon).with_size(px(16.0)))
}
