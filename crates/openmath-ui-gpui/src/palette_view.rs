use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName as AssetIconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, IconName, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, ElementId, Entity, FontWeight, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Window, anchored, deferred, div, point, px,
};
use openmath_app::{AppServices, all_symbols, search_symbols};
use openmath_domain::{MathNode, SymbolCategory, SymbolItem};

use crate::design::{Design, MATH_FONT};
use crate::i18n::{Locale, Messages, fmt, tr, tr_for};
use crate::latex_assist::{QUICK_PRESETS, QuickPreset};
use crate::math_render::{MathRenderStyle, render_math_ast};

mod basic;
mod calculus;
mod chemistry;
pub(super) mod common;
mod delimiters;
mod functions;
mod greek;
mod matrix;
mod presets;
mod relations;
mod tools;

use common::{
    ClickFn, InsertFn, LoadPresetFn, PresetActions, ToolsActions, render_graph_group,
    render_recent_group, ribbon_divider,
};
use functions::render_functions_gallery;
use matrix::render_matrix_groups;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RibbonTab {
    Category(SymbolCategory),
    QuickPresets,
    Tools,
}

impl RibbonTab {
    /// Dev hook for UI review screenshots: `OPENMATH_UI_RIBBON=<n>` opens the n-th ribbon tab.
    pub(crate) fn from_review_env() -> Option<Self> {
        let index: usize = std::env::var("OPENMATH_UI_RIBBON").ok()?.parse().ok()?;
        Self::all().nth(index)
    }

    fn all() -> impl Iterator<Item = Self> {
        SymbolCategory::ALL
            .into_iter()
            .map(Self::Category)
            .chain([Self::QuickPresets, Self::Tools])
    }

    #[allow(dead_code)]
    pub(crate) fn label(self) -> &'static str {
        self.label_for(tr_for(Locale::Vi))
    }

    pub(crate) fn label_for(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Category(category) => category_label_for(category, m),
            Self::QuickPresets => m.ribbon.tab_preset.as_str(),
            Self::Tools => m.ribbon.tab_tools.as_str(),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn short_label_for(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Category(SymbolCategory::Basic) => m.ribbon.short_basic.as_str(),
            Self::Category(SymbolCategory::Calculus) => m.ribbon.short_calc.as_str(),
            Self::Category(SymbolCategory::Matrices) => m.ribbon.short_matrix.as_str(),
            Self::Category(SymbolCategory::Functions) => m.ribbon.short_func.as_str(),
            Self::Category(SymbolCategory::Greek) => m.ribbon.short_greek.as_str(),
            Self::Category(SymbolCategory::Relations) => m.ribbon.short_rel.as_str(),
            Self::Category(SymbolCategory::Delimiters) => m.ribbon.short_delim.as_str(),
            Self::Category(SymbolCategory::Chemistry) => m.ribbon.short_sci.as_str(),
            Self::QuickPresets => m.ribbon.short_preset.as_str(),
            Self::Tools => m.ribbon.short_tools.as_str(),
        }
    }
}

fn category_label_for(category: SymbolCategory, m: &'static Messages) -> &'static str {
    match category {
        SymbolCategory::Basic => m.ribbon.tab_basic.as_str(),
        SymbolCategory::Calculus => m.ribbon.tab_calc.as_str(),
        SymbolCategory::Matrices => m.ribbon.tab_matrix.as_str(),
        SymbolCategory::Functions => m.ribbon.tab_func.as_str(),
        SymbolCategory::Greek => m.ribbon.tab_greek.as_str(),
        SymbolCategory::Relations => m.ribbon.tab_rel.as_str(),
        SymbolCategory::Delimiters => m.ribbon.tab_delim.as_str(),
        SymbolCategory::Chemistry => m.ribbon.tab_sci.as_str(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatrixBracketStyle {
    Parentheses,
    Brackets,
    VerticalBars,
    Braces,
    Cases,
}

impl MatrixBracketStyle {
    const fn label(self) -> &'static str {
        match self {
            Self::Parentheses => "( )",
            Self::Brackets => "[ ]",
            Self::VerticalBars => "| |",
            Self::Braces => "{ }",
            Self::Cases => "cases",
        }
    }

    fn description_for(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Parentheses => m.ribbon.mat_paren.as_str(),
            Self::Brackets => m.ribbon.mat_bracket.as_str(),
            Self::VerticalBars => m.ribbon.mat_det.as_str(),
            Self::Braces => m.ribbon.mat_brace.as_str(),
            Self::Cases => m.ribbon.mat_cases.as_str(),
        }
    }

    const fn env_name(self) -> &'static str {
        match self {
            Self::Parentheses => "pmatrix",
            Self::Brackets => "bmatrix",
            Self::VerticalBars => "vmatrix",
            Self::Braces => "Bmatrix",
            Self::Cases => "cases",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MatrixSize {
    rows: usize,
    cols: usize,
}

impl MatrixSize {
    pub(crate) const DEFAULT: Self = Self { rows: 2, cols: 2 };
    const THREE: Self = Self { rows: 3, cols: 3 };
    const GRID_ROWS: usize = 4;
    const GRID_COLS: usize = 5;

    fn label(self) -> String {
        format!("{} × {}", self.rows, self.cols)
    }
}

type InsertSymbol<T> = fn(&mut T, &str, &str, &mut Window, &mut Context<T>);
type PaletteAction<T> = fn(&mut T, &mut Window, &mut Context<T>);

pub(crate) struct PaletteHandlers<T> {
    pub(crate) select_tab: fn(&mut T, RibbonTab, &mut Window, &mut Context<T>),
    pub(crate) select_matrix_style: fn(&mut T, MatrixBracketStyle, &mut Window, &mut Context<T>),
    pub(crate) select_matrix_size: fn(&mut T, MatrixSize, &mut Window, &mut Context<T>),
    pub(crate) insert_symbol: InsertSymbol<T>,
    pub(crate) load_preset: fn(&mut T, &str, &mut Window, &mut Context<T>),
    pub(crate) toggle_collapse: PaletteAction<T>,
    pub(crate) toggle_graph: PaletteAction<T>,
    pub(crate) save_snippet: PaletteAction<T>,
    pub(crate) manage_snippets: PaletteAction<T>,
    pub(crate) import_json: PaletteAction<T>,
    pub(crate) open_variation_table: PaletteAction<T>,
    pub(crate) open_sign_table: PaletteAction<T>,
    pub(crate) open_circuit: PaletteAction<T>,
    pub(crate) open_ocr_image: PaletteAction<T>,
    pub(crate) open_ocr_handwriting: PaletteAction<T>,
    pub(crate) open_batch_convert: PaletteAction<T>,
    pub(crate) open_numbering: PaletteAction<T>,
    pub(crate) open_cross_ref: PaletteAction<T>,
    pub(crate) open_read_aloud: PaletteAction<T>,
    pub(crate) open_alt_text: PaletteAction<T>,
    pub(crate) open_shortcuts: PaletteAction<T>,
    pub(crate) open_welcome: PaletteAction<T>,
}

pub(super) fn make_insert_fn<T: Render>(
    insert_symbol: InsertSymbol<T>,
    cx: &Context<T>,
) -> InsertFn {
    let weak = cx.entity().downgrade();
    Rc::new(move |display, template, window, cx| {
        if let Some(view) = weak.upgrade() {
            view.update(cx, |this, cx| {
                insert_symbol(this, &display, &template, window, cx);
            });
        }
    })
}

fn make_load_preset_fn<T: Render>(
    load_preset: fn(&mut T, &str, &mut Window, &mut Context<T>),
    cx: &Context<T>,
) -> LoadPresetFn {
    let weak = cx.entity().downgrade();
    Rc::new(move |latex, window, cx| {
        if let Some(view) = weak.upgrade() {
            view.update(cx, |this, cx| {
                load_preset(this, &latex, window, cx);
            });
        }
    })
}

fn make_action_fn<T: Render>(action: PaletteAction<T>, cx: &Context<T>) -> ClickFn {
    let weak = cx.entity().downgrade();
    Rc::new(move |window, cx| {
        if let Some(view) = weak.upgrade() {
            view.update(cx, |this, cx| {
                action(this, window, cx);
            });
        }
    })
}

/// Cached parsed 2D math ASTs and Unicode fallbacks for curated `QUICK_PRESETS`.
struct PresetPreviewCache {
    entries: HashMap<&'static str, (Option<MathNode>, String)>,
}

impl Global for PresetPreviewCache {}

/// Populates the global preset 2D preview cache once from [`AppServices`].
pub(crate) fn ensure_preset_preview_cache(services: &AppServices, cx: &mut App) {
    if cx.try_global::<PresetPreviewCache>().is_some() {
        return;
    }
    let mut entries = HashMap::with_capacity(QUICK_PRESETS.len());
    for preset in QUICK_PRESETS {
        let rendered = services
            .build_live_preview(preset.latex)
            .ok()
            .map_or_else(|| (None, String::new()), |p| (p.ast, p.unicode_math));
        entries.insert(preset.id, rendered);
    }
    cx.set_global(PresetPreviewCache { entries });
}

fn fallback_preset_unicode(preset: &QuickPreset) -> &'static str {
    match preset.id {
        "preset_quadratic" => "x₁,₂ = (−b ± √(b² − 4ac)) / 2a",
        "preset_viete" => "x₁ + x₂ = −b/a,  x₁x₂ = c/a",
        "preset_newton_leibniz" => "∫ₐᵇ f(x) dx = F(b) − F(a)",
        "preset_cauchy" => "(∑ aᵢbᵢ)² ≤ (∑ aᵢ²)(∑ bᵢ²)",
        "preset_cosines" => "a² = b² + c² − 2bc cos Â",
        "preset_harmonic" => "x = A cos(ωt + φ)",
        "preset_ohm" => "I = ε / (R + r)",
        "preset_kinetic" => "W = ½mv² + mgh",
        "preset_ideal_gas" => "pV = nRT",
        "preset_ester" => "RCOOH + R'OH ⇌ RCOOR' + H₂O",
        "preset_combustion" => "CₙH₂ₙ₊₂ + (3n+1)/2 O₂ → nCO₂ + (n+1)H₂O",
        _ => preset.title,
    }
}

/// Renders a clean compact 2D math preview for a curated preset without dumping raw LaTeX.
pub(super) fn render_preset_math_preview(
    preset: &QuickPreset,
    font_px: f32,
    design: Design,
    cx: &App,
) -> AnyElement {
    if let Some(cache) = cx.try_global::<PresetPreviewCache>()
        && let Some((ast, unicode)) = cache.entries.get(preset.id)
    {
        if let Some(node) = ast {
            return div()
                .w_full()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .child(render_math_ast(
                    node,
                    MathRenderStyle::new(design, font_px, MATH_FONT),
                ))
                .into_any_element();
        }
        if !unicode.trim().is_empty() {
            return div()
                .w_full()
                .min_w_0()
                .truncate()
                .font_family(MATH_FONT)
                .text_size(px(font_px))
                .text_color(design.text)
                .child(unicode.clone())
                .into_any_element();
        }
    }

    div()
        .w_full()
        .min_w_0()
        .truncate()
        .font_family(MATH_FONT)
        .text_size(px(font_px))
        .text_color(design.text)
        .child(fallback_preset_unicode(preset))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_symbol_palette<T: Render>(
    active_tab: RibbonTab,
    matrix_style: MatrixBracketStyle,
    matrix_size: MatrixSize,
    collapsed: bool,
    graph_active: bool,
    recent_symbols: &[(String, String)],
    search_input: &Entity<InputState>,
    search_query: &str,
    handlers: &PaletteHandlers<T>,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let design = Design::get(cx);
    let m = tr(cx);
    let query = search_query.trim();
    let card = design
        .card()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .child(render_header(
            active_tab,
            collapsed,
            search_input,
            query,
            handlers,
            design,
            m,
            cx,
        ));
    if collapsed {
        return card;
    }

    let on_insert = make_insert_fn(handlers.insert_symbol, cx);
    let on_toggle_graph = make_action_fn(handlers.toggle_graph, cx);
    let tab_elements: Vec<AnyElement> = match active_tab {
        RibbonTab::Category(SymbolCategory::Basic) => basic::render(&on_insert, design, m),
        RibbonTab::Category(SymbolCategory::Calculus) => calculus::render(&on_insert, design, m),
        RibbonTab::Category(SymbolCategory::Matrices) => vec![render_matrix_groups(
            matrix_style,
            matrix_size,
            handlers,
            design,
            m,
            cx,
        )],
        RibbonTab::Category(SymbolCategory::Functions) => {
            vec![render_functions_gallery(
                handlers.insert_symbol,
                design,
                m,
                cx,
            )]
        }
        RibbonTab::Category(SymbolCategory::Greek) => greek::render(&on_insert, design, m),
        RibbonTab::Category(SymbolCategory::Relations) => relations::render(&on_insert, design, m),
        RibbonTab::Category(SymbolCategory::Delimiters) => {
            delimiters::render(&on_insert, design, m)
        }
        RibbonTab::Category(SymbolCategory::Chemistry) => chemistry::render(&on_insert, design, m),
        RibbonTab::QuickPresets => {
            let actions = PresetActions {
                load_preset: make_load_preset_fn(handlers.load_preset, cx),
                save_snippet: make_action_fn(handlers.save_snippet, cx),
                manage_snippets: make_action_fn(handlers.manage_snippets, cx),
                import_json: make_action_fn(handlers.import_json, cx),
            };
            presets::render(&actions, design, m)
        }
        RibbonTab::Tools => {
            let actions = ToolsActions {
                open_variation_table: make_action_fn(handlers.open_variation_table, cx),
                open_sign_table: make_action_fn(handlers.open_sign_table, cx),
                open_circuit: make_action_fn(handlers.open_circuit, cx),
                open_ocr_image: make_action_fn(handlers.open_ocr_image, cx),
                open_ocr_handwriting: make_action_fn(handlers.open_ocr_handwriting, cx),
                open_batch_convert: make_action_fn(handlers.open_batch_convert, cx),
                open_numbering: make_action_fn(handlers.open_numbering, cx),
                open_cross_ref: make_action_fn(handlers.open_cross_ref, cx),
                open_read_aloud: make_action_fn(handlers.open_read_aloud, cx),
                open_alt_text: make_action_fn(handlers.open_alt_text, cx),
                open_shortcuts: make_action_fn(handlers.open_shortcuts, cx),
                open_welcome: make_action_fn(handlers.open_welcome, cx),
            };
            tools::render(&actions, design, m)
        }
    };

    let body = h_flex()
        .id("ribbon-content-scroll")
        .w_full()
        .min_w_0()
        // Fixed height equal to the tallest tab (3x22 stacked rows + 28px group chrome <= 96px),
        // so switching tabs never makes the ribbon or canvas jump vertically.
        .h(px(96.0))
        .items_stretch()
        .overflow_x_scroll()
        .children(tab_elements)
        .child(ribbon_divider(design))
        .child(render_graph_group(
            graph_active,
            &on_toggle_graph,
            design,
            m,
        ))
        .child(ribbon_divider(design))
        .child(render_recent_group(recent_symbols, &on_insert, design, m))
        .into_any_element();

    card.child(
        div()
            .w_full()
            .min_w_0()
            .border_t_1()
            .border_color(design.stroke)
            .px(px(8.0))
            .pt(px(4.0))
            .pb(px(8.0))
            .child(body),
    )
}

#[allow(clippy::too_many_arguments)]
fn render_header<T: Render>(
    active_tab: RibbonTab,
    collapsed: bool,
    search_input: &Entity<InputState>,
    query: &str,
    handlers: &PaletteHandlers<T>,
    design: Design,
    m: &'static Messages,
    cx: &mut Context<T>,
) -> Div {
    let empty_query = query.is_empty();
    let select_tab = handlers.select_tab;
    let toggle_collapse = handlers.toggle_collapse;
    let tabs = h_flex()
        .id("ribbon-tabs")
        .role(Role::TabList)
        .aria_label(m.ribbon.tabs_aria.as_str())
        .min_w_0()
        .flex_1()
        .gap(px(4.0))
        .overflow_x_scroll()
        .children(RibbonTab::all().enumerate().map(|(index, tab)| {
            let selected = tab == active_tab;
            let tab_label = tab.label_for(m);
            let label = div()
                .relative()
                .h_full()
                .px(px(12.0))
                .flex()
                .items_center()
                .whitespace_nowrap()
                .text_size(px(13.0))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if selected { design.text } else { design.text2 })
                .child(tab_label);
            ribbon_button(("ribbon-tab", index), 32.0, design, cx)
                .role(Role::Tab)
                .selected(selected)
                .bg(gpui_kit::transparent_black())
                .accessibility_label(tab_label)
                .child(if selected {
                    label.child(
                        div()
                            .absolute()
                            .left(px(12.0))
                            .right(px(12.0))
                            .bottom(px(0.0))
                            .h(px(2.0))
                            .rounded(px(1.0))
                            .bg(if design.is_hc {
                                design.accent_text
                            } else {
                                design.text
                            }),
                    )
                } else {
                    label
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    select_tab(this, tab, window, cx);
                }))
        }));

    let mut input = Input::new(search_input)
        .aria_label(m.ribbon.search_placeholder.as_str())
        .appearance(true)
        .cleanable(true)
        .size_full()
        .px(px(8.0))
        .rounded(px(8.0))
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_size(px(13.0))
        .text_color(design.text)
        .prefix(
            Icon::new(IconName::Search)
                .with_size(px(16.0))
                .text_color(design.text2),
        );
    if empty_query {
        input = input.suffix(design.keycap(if cfg!(target_os = "macos") {
            "⌘K"
        } else {
            "Ctrl K"
        }));
    }

    let search_dropdown = (!empty_query).then(|| {
        render_search_dropdown(
            query,
            search_input,
            handlers.insert_symbol,
            handlers.load_preset,
            design,
            m,
            cx,
        )
    });

    let collapse_label = if collapsed {
        m.ribbon.expand_ribbon.as_str()
    } else {
        m.ribbon.collapse_ribbon.as_str()
    };
    h_flex()
        .w_full()
        .min_w_0()
        .min_h(px(40.0))
        .px(px(12.0))
        .py(px(4.0))
        .gap(px(8.0))
        .child(tabs)
        .child(
            div()
                .w(px(240.0))
                .min_w(px(140.0))
                .h(px(32.0))
                .flex_shrink_0()
                .relative()
                .child(input)
                .when_some(search_dropdown, |wrapper, dropdown| {
                    wrapper.child(
                        div().absolute().top_full().right_0().child(
                            deferred(
                                anchored()
                                    .anchor(Anchor::TopRight)
                                    .offset(point(px(0.0), px(4.0)))
                                    .snap_to_window_with_margin(px(8.0))
                                    .child(dropdown),
                            )
                            .with_priority(10),
                        ),
                    )
                }),
        )
        .child(
            ribbon_button("ribbon-collapse", 32.0, design, cx)
                .w(px(32.0))
                .flex_shrink_0()
                .aria_expanded(!collapsed)
                .accessibility_label(collapse_label)
                .tooltip(collapse_label)
                .child(
                    Icon::new(if collapsed {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronUp
                    })
                    .with_size(px(16.0))
                    .text_color(design.text2),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    toggle_collapse(this, window, cx);
                })),
        )
}

fn ribbon_button(id: impl Into<ElementId>, height: f32, design: Design, cx: &App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(design.text.into())
                .hover(design.hover.into())
                .active(design.subtle.into()),
        )
        .rounded(px(6.0))
        .h(px(height))
        .px_0()
}

fn catalog_item(id: &str) -> Option<&'static SymbolItem> {
    all_symbols().iter().find(|item| item.id == id)
}

fn matching_presets(query: &str) -> Vec<&'static QuickPreset> {
    let needle = query.to_lowercase();
    QUICK_PRESETS
        .iter()
        .filter(|preset| {
            preset.title.to_lowercase().contains(&needle)
                || preset.subject.to_lowercase().contains(&needle)
                || preset.latex.to_lowercase().contains(&needle)
        })
        .collect()
}

/// Icon of a search result, drawn the way the ribbon draws it: structures with empty slots
/// (fractions, roots, scripts, integrals) render as the real formula with placeholder boxes,
/// plain symbols keep their glyph. Multi line environments keep the glyph so the row stays
/// one line tall.
fn search_icon(display: &'static str, template: &'static str, design: Design) -> AnyElement {
    let template = match template.trim() {
        // Scripts have no base in the catalog; the ribbon draws them on an x.
        "^{}" => "x^{}",
        "_{}" => "x_{}",
        "_{}^{}" => "x_{}^{}",
        other => other,
    };
    let has_slot = template.contains("{}") || template.contains("[]");
    let multi_line = template.contains(r"\begin") || template.contains(r"\\");
    // An empty text or bold box says nothing; their word labels read better.
    let word_label = template.starts_with(r"\text") || template.starts_with(r"\mathbf");
    if has_slot && !multi_line && !word_label {
        let base = if template.contains(r"\frac") || template.contains(r"\binom") {
            11.0
        } else {
            13.0
        };
        common::math_icon(template, design, base)
    } else {
        div().child(display).into_any_element()
    }
}

/// The Vietnamese symbol name without its trailing LaTeX part such as `(\\frac{a}{b})` or
/// `(x_{n})`: teachers search and read by name, the glyph already shows the symbol.
fn short_name(tooltip: &str) -> &str {
    match tooltip.rfind(" (") {
        Some(i) if tooltip.ends_with(')') && tooltip[i..].contains(['\\', '_', '^', '{']) => {
            &tooltip[..i]
        }
        _ => tooltip,
    }
}

const EMPTY_SEARCH_CHIPS: [(&str, &str, &str); 3] = [
    ("∬", r"\iint", r"\iint"),
    ("∭", r"\iiint", r"\iiint"),
    ("∮", r"\oint", r"\oint"),
];

#[allow(clippy::too_many_lines)]
fn render_search_dropdown<T: Render>(
    query: &str,
    search_input: &Entity<InputState>,
    on_insert: InsertSymbol<T>,
    on_load_preset: fn(&mut T, &str, &mut Window, &mut Context<T>),
    design: Design,
    m: &'static Messages,
    cx: &mut Context<T>,
) -> AnyElement {
    let symbol_matches = search_symbols(query);
    let preset_matches = matching_presets(query);

    let panel = v_flex()
        .id("ribbon-search-dropdown")
        .occlude()
        .w(px(400.0))
        .max_w(px(400.0))
        .p(px(4.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(design.stroke)
        .bg(design.surface)
        .shadow(design.shadow16())
        .on_click(|_, _, cx| cx.stop_propagation());

    if symbol_matches.is_empty() && preset_matches.is_empty() {
        return panel
            .child(
                v_flex()
                    .id("ribbon-search-empty")
                    .w_full()
                    .py(px(16.0))
                    .px(px(16.0))
                    .items_center()
                    .justify_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .w(px(40.0))
                            .h(px(40.0))
                            .rounded_full()
                            .bg(design.subtle)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(AssetIconName::FileSearch)
                                    .with_size(px(20.0))
                                    .text_color(design.text2),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(design.text)
                            .text_center()
                            .child(m.ribbon.search_empty_title.as_str()),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(design.text2)
                            .text_center()
                            .child(m.ribbon.search_empty_desc.as_str()),
                    )
                    .child(
                        h_flex()
                            .mt(px(6.0))
                            .flex_wrap()
                            .justify_center()
                            .gap(px(6.0))
                            .children(EMPTY_SEARCH_CHIPS.into_iter().enumerate().map(
                                |(index, (glyph, template, label))| {
                                    let clear_input = search_input.clone();
                                    div()
                                        .id(("search-empty-chip", index))
                                        .role(Role::Button)
                                        .aria_label(fmt(
                                            &m.ribbon.search_insert_chip_fmt,
                                            &[("label", label)],
                                        ))
                                        .cursor_pointer()
                                        .child(design.keycap(label))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            on_insert(this, glyph, template, window, cx);
                                            clear_input.update(cx, |input, cx| {
                                                input.set_value("", window, cx);
                                            });
                                        }))
                                },
                            )),
                    ),
            )
            .into_any_element();
    }

    let mut list = v_flex()
        .id("ribbon-search-listbox-content")
        .role(Role::List)
        .aria_label(m.ribbon.search_results_aria.as_str())
        .w_full()
        .max_h(px(348.0))
        .px(px(2.0))
        .gap(px(2.0))
        .overflow_y_scrollbar()
        .id("ribbon-search-listbox");

    if !symbol_matches.is_empty() {
        list = list
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(10.0))
                    .py(px(4.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(design.text2)
                    .child(m.ribbon.search_section_symbols.as_str()),
            )
            .children(
                symbol_matches
                    .iter()
                    .take(12)
                    .enumerate()
                    .map(|(index, item)| {
                        let selected = index == 0;
                        let display = item.display;
                        let template = item.template;
                        let clear_input = search_input.clone();
                        let mut row = h_flex()
                            .id((ElementId::from("search-symbol-row"), item.id))
                            .role(Role::Button)
                            .aria_selected(selected)
                            .aria_label(item.tooltip)
                            .flex_shrink_0()
                            .w_full()
                            .min_w_0()
                            .h(px(36.0))
                            .px(px(10.0))
                            .gap(px(10.0))
                            .items_center()
                            .overflow_hidden()
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(move |style| style.bg(design.hover))
                            .active(move |style| style.bg(design.subtle))
                            .child(
                                div()
                                    .w(px(56.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_center()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .font_family(MATH_FONT)
                                    // Long glyphs such as "arccos" shrink instead of wrapping.
                                    .text_size(px(match item.display.chars().count() {
                                        0..=3 => 17.0,
                                        4..=5 => 13.0,
                                        _ => 11.0,
                                    }))
                                    .text_color(design.text)
                                    .child(search_icon(item.display, item.template, design)),
                            )
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .gap(px(6.0))
                                    .items_center()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(13.0))
                                            .text_color(design.text)
                                            .child(short_name(item.tooltip)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.5))
                                    .text_color(design.text3)
                                    .whitespace_nowrap()
                                    .child(category_label_for(item.category, m)),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_insert(this, display, template, window, cx);
                                clear_input.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                });
                            }));
                        if selected {
                            row = row.bg(design.accent_soft);
                        }
                        row
                    }),
            );
    }

    if !symbol_matches.is_empty() && !preset_matches.is_empty() {
        list = list.child(
            div()
                .flex_shrink_0()
                .w_full()
                .h(px(1.0))
                .my(px(4.0))
                .bg(design.stroke),
        );
    }

    if !preset_matches.is_empty() {
        let first_preset_selected = symbol_matches.is_empty();
        list = list
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(10.0))
                    .py(px(4.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(design.text2)
                    .child(m.ribbon.search_section_presets.as_str()),
            )
            .children(
                preset_matches
                    .iter()
                    .take(6)
                    .enumerate()
                    .map(|(index, preset)| {
                        let selected = first_preset_selected && index == 0;
                        let latex = preset.latex;
                        let clear_input = search_input.clone();
                        let preview_el = render_preset_math_preview(preset, 14.0, design, cx);
                        let mut row = v_flex()
                            .id((ElementId::from("search-preset-row"), preset.id))
                            .role(Role::Button)
                            .aria_selected(selected)
                            .aria_label(preset.title)
                            .flex_shrink_0()
                            .w_full()
                            .min_w_0()
                            .px(px(10.0))
                            .py(px(6.0))
                            .gap(px(4.0))
                            .overflow_hidden()
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .hover(move |style| style.bg(design.hover))
                            .active(move |style| style.bg(design.subtle))
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w_0()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .line_height(px(17.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(design.text)
                                            .child(preset.title),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .px(px(5.0))
                                            .rounded(px(3.0))
                                            .bg(design.subtle)
                                            .text_size(px(10.5))
                                            .line_height(px(15.0))
                                            .text_color(design.text2)
                                            .whitespace_nowrap()
                                            .child(preset.subject),
                                    ),
                            )
                            .child(div().w_full().min_w_0().overflow_hidden().child(preview_el))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                on_load_preset(this, latex, window, cx);
                                clear_input.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                });
                            }));
                        if selected {
                            row = row.bg(design.accent_soft);
                        }
                        row
                    }),
            );
    }

    panel.child(list).into_any_element()
}

#[cfg(test)]
mod short_name_tests {
    use super::short_name;

    #[test]
    fn drops_the_latex_part_of_a_symbol_name() {
        assert_eq!(short_name("Phân số (\\frac{a}{b})"), "Phân số");
        assert_eq!(short_name("Chỉ số dưới (x_{n})"), "Chỉ số dưới");
        assert_eq!(
            short_name("Hệ hai phương trình bậc nhất hai ẩn"),
            "Hệ hai phương trình bậc nhất hai ẩn"
        );
        assert_eq!(short_name("Khoảng (a; b)"), "Khoảng (a; b)");
    }
}
