use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px, transparent_black,
};

use crate::design::{Design, MATH_FONT, MATH_FONT_STIX_MATH, UI_FONT};
use crate::i18n::{Messages, fmt};
use crate::math_render::{MathRenderStyle, render_math_ast};

pub(super) type InsertFn = Rc<dyn Fn(String, String, &mut Window, &mut App)>;
pub(super) type ClickFn = Rc<dyn Fn(&mut Window, &mut App)>;
pub(super) type LoadPresetFn = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub(super) struct PresetActions {
    pub(super) load_preset: LoadPresetFn,
    pub(super) save_snippet: ClickFn,
    pub(super) manage_snippets: ClickFn,
    pub(super) import_json: ClickFn,
}

pub(super) struct ToolsActions {
    pub(super) open_variation_table: ClickFn,
    pub(super) open_sign_table: ClickFn,
    pub(super) open_circuit: ClickFn,
    pub(super) open_ocr_image: ClickFn,
    pub(super) open_ocr_handwriting: ClickFn,
    pub(super) open_batch_convert: ClickFn,
    pub(super) open_numbering: ClickFn,
    pub(super) open_cross_ref: ClickFn,
    pub(super) open_read_aloud: ClickFn,
    pub(super) open_alt_text: ClickFn,
    pub(super) open_shortcuts: ClickFn,
    pub(super) open_welcome: ClickFn,
}

pub(super) fn insert_cb(
    on_insert: &InsertFn,
    display: impl Into<String>,
    template: impl Into<String>,
) -> ClickFn {
    let on_insert = Rc::clone(on_insert);
    let display = display.into();
    let template = template.into();
    Rc::new(move |window, cx| {
        on_insert(display.clone(), template.clone(), window, cx);
    })
}

pub(super) fn load_preset_cb(on_load: &LoadPresetFn, latex: impl Into<String>) -> ClickFn {
    let on_load = Rc::clone(on_load);
    let latex = latex.into();
    Rc::new(move |window, cx| {
        on_load(latex.clone(), window, cx);
    })
}

/// 1px vertical separator stretched between ribbon groups.
pub(super) fn ribbon_divider(design: Design) -> AnyElement {
    div()
        .w(px(1.0))
        .my(px(4.0))
        .flex_shrink_0()
        .bg(design.stroke)
        .into_any_element()
}

/// Standard Fluent 2 ribbon group container with centered controls and an 11px muted caption.
pub(super) fn ribbon_group(
    design: Design,
    caption: &'static str,
    compact_px: bool,
    content: impl IntoElement,
) -> AnyElement {
    v_flex()
        .id((ElementId::from("ribbon-group"), caption))
        .flex_shrink_0()
        .role(Role::Group)
        .aria_label(caption)
        .items_center()
        .gap(px(4.0))
        .px(px(if compact_px { 6.0 } else { 10.0 }))
        .py(px(2.0))
        .child(h_flex().flex_1().items_center().gap(px(2.0)).child(content))
        .child(
            div()
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(design.text3)
                .whitespace_nowrap()
                .child(caption),
        )
        .into_any_element()
}

/// 64x62 large visual structure button with a 30px math glyph preview and 12px caption.
#[allow(dead_code)]
pub(super) fn large_struct_btn(
    id: impl Into<ElementId>,
    tooltip: impl Into<SharedString>,
    label: &'static str,
    preview: impl IntoElement,
    design: Design,
    on_click: ClickFn,
) -> AnyElement {
    let tooltip: SharedString = tooltip.into();
    let tip = tooltip.clone();
    v_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(tooltip)
        .w(px(64.0))
        .h(px(62.0))
        .flex_shrink_0()
        .items_center()
        // Top-anchored with a fixed two-line caption slot: centring let a wrapped caption
        // ("Phân số chéo") push its icon up, so a row of buttons had ragged icons and labels.
        .justify_start()
        .pt(px(2.0))
        .gap(px(2.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
        .active(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(
            div()
                // Caption shrinks to 11px so the icon gets 32px: at 30px with 12px captions the
                // typeset icons read too small next to their labels.
                .h(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .font_family(MATH_FONT)
                .text_size(px(20.0))
                .text_color(design.text)
                .child(preview),
        )
        .child(
            div()
                .w_full()
                .h(px(26.0))
                .text_center()
                .text_size(px(11.0))
                .line_height(px(13.0))
                .text_color(design.text)
                .child(label),
        )
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

/// 28x28 square ribbon symbol button (`.sym`).
pub(super) fn sym_btn(
    id: impl Into<ElementId>,
    tooltip: impl Into<SharedString>,
    content: impl IntoElement,
    design: Design,
    on_click: ClickFn,
) -> AnyElement {
    let tooltip: SharedString = tooltip.into();
    let tip = tooltip.clone();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(tooltip)
        .w(px(28.0))
        .h(px(28.0))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .cursor_pointer()
        // STIX Two Math covers every operator/relation glyph; the text face lacks many (≅ ∝ ≙ ∡)
        // and the system fallback drew them visibly smaller than their neighbours.
        .font_family(MATH_FONT_STIX_MATH)
        .text_size(px(16.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .hover(move |style| style.bg(design.hover))
        .active(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(content)
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

/// 28px-tall structured/wide ribbon button (`.rb`) with optional selected accent styling.
#[allow(dead_code, clippy::too_many_arguments)]
pub(super) fn rb_btn(
    id: impl Into<ElementId>,
    tooltip: impl Into<SharedString>,
    min_w: f32,
    selected: bool,
    content: impl IntoElement,
    design: Design,
    on_click: ClickFn,
) -> AnyElement {
    let tooltip: SharedString = tooltip.into();
    let tip = tooltip.clone();
    let base = div()
        .id(id)
        .role(Role::Button)
        .aria_label(tooltip)
        .aria_selected(selected)
        .h(px(28.0))
        .min_w(px(min_w))
        .px(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .rounded(px(4.0))
        .border_1()
        .cursor_pointer()
        .font_family(MATH_FONT)
        .text_size(px(15.0))
        .line_height(px(16.0))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx));

    let styled = if selected {
        base.bg(design.accent_soft)
            .border_color(design.accent_line)
            .text_color(design.accent_text)
    } else {
        base.border_color(transparent_black())
            .text_color(design.text)
            .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
            .active(move |style| style.bg(design.subtle))
    };

    styled
        .child(content)
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

/// 22px-tall compact stacked row button for 3-row ribbon columns.
pub(super) fn stacked_row_btn(
    id: impl Into<ElementId>,
    tooltip: impl Into<SharedString>,
    leading: impl IntoElement,
    label: &'static str,
    design: Design,
    on_click: ClickFn,
) -> AnyElement {
    let tooltip: SharedString = tooltip.into();
    let tip = tooltip.clone();
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(tooltip)
        .h(px(22.0))
        .px(px(6.0))
        .items_center()
        .gap(px(6.0))
        .rounded(px(4.0))
        .cursor_pointer()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .whitespace_nowrap()
        .hover(move |style| style.bg(design.hover))
        .active(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(leading)
        .child(label)
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

thread_local! {
    /// Parsed ribbon icon templates; the ribbon re-renders every frame, the LaTeX never changes.
    static ICON_ASTS: std::cell::RefCell<std::collections::HashMap<&'static str, Option<openmath_domain::MathNode>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Ribbon icon typeset from `latex` by the 2D formula renderer (empty `{}` become hollow
/// slots), with letters in the UI sans for a cleaner look and ∫ ∑ kept in STIX Two Math.
pub(super) fn math_icon(latex: &'static str, design: Design, base_px: f32) -> AnyElement {
    let ast = ICON_ASTS.with(|cache| {
        cache
            .borrow_mut()
            .entry(latex)
            .or_insert_with(|| openmath_adapter_omml::parse_latex_ast(latex).ok())
            .clone()
    });
    match ast {
        Some(ast) => render_math_ast(
            &ast,
            MathRenderStyle::new(design, base_px, MATH_FONT_STIX_MATH).for_icon(UI_FONT),
        ),
        None => div().child(latex).into_any_element(),
    }
}

/// Hollow light-grey box standing for an empty slot in a ribbon icon. A dashed outline broke
/// into loose dots at these sizes, and a filled block read as a heavy dark square.
fn slot_block(design: Design, w: f32, h: f32) -> AnyElement {
    let ink: gpui_kit::Hsla = design.text2.into();
    div()
        .w(px(w))
        .h(px(h))
        .flex_shrink_0()
        .rounded(px(1.5))
        .border_1()
        .border_color(gpui_kit::Hsla {
            a: ink.a * 0.6,
            ..ink
        })
        .into_any_element()
}

/// 8x10 placeholder slot used inside visual ribbon icons.
#[allow(dead_code)]
pub(super) fn dashed_slot(design: Design) -> AnyElement {
    slot_block(design, 8.0, 10.0)
}

/// 5x6 compact placeholder slot used for scripts, limits, and bracket previews.
#[allow(dead_code)]
pub(super) fn dashed_slot_sm(design: Design) -> AnyElement {
    slot_block(design, 5.0, 6.0)
}

/// Lays out row-major `items` into `cols` aligned columns (2-row convenience alias).
pub(super) fn grid_2_rows(cols: usize, gap_px: f32, items: Vec<AnyElement>) -> AnyElement {
    grid_n_rows(cols, gap_px, items)
}

/// Lays out row-major `items` into `cols` vertically aligned columns without Taffy CSS grid collapse.
pub(super) fn grid_n_rows(cols: usize, gap_px: f32, items: Vec<AnyElement>) -> AnyElement {
    if cols == 0 || items.is_empty() {
        return div().into_any_element();
    }
    let col_count = cols.min(items.len());
    let mut columns: Vec<Vec<AnyElement>> = (0..col_count).map(|_| Vec::new()).collect();
    for (idx, item) in items.into_iter().enumerate() {
        if let Some(column) = columns.get_mut(idx % col_count) {
            column.push(item);
        }
    }
    h_flex()
        .items_start()
        .gap(px(gap_px))
        .children(
            columns
                .into_iter()
                .map(|column| v_flex().items_stretch().gap(px(gap_px)).children(column)),
        )
        .into_any_element()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecentEntry {
    display: String,
    template: String,
    tooltip: String,
    italic: bool,
}

struct DefaultRecentSymbol {
    display: &'static str,
    template: &'static str,
    tooltip: fn(&'static Messages) -> &'static str,
    italic: bool,
}

const DEFAULT_RECENT_SYMBOLS: [DefaultRecentSymbol; 12] = [
    DefaultRecentSymbol {
        display: "∫",
        template: r"\int_{}^{}",
        tooltip: |m| m.ribbon.recent_integral.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "√",
        template: r"\sqrt{}",
        tooltip: |m| m.ribbon.recent_sqrt.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "θ",
        template: r"\theta",
        tooltip: |_| "theta",
        italic: true,
    },
    DefaultRecentSymbol {
        display: "λ",
        template: r"\lambda",
        tooltip: |_| "lambda",
        italic: true,
    },
    DefaultRecentSymbol {
        display: "∞",
        template: r"\infty",
        tooltip: |m| m.ribbon.recent_infinity.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "∑",
        template: r"\sum_{}^{}",
        tooltip: |m| m.ribbon.recent_sum.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "→",
        template: r"\to",
        tooltip: |m| m.ribbon.recent_arrow_right.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "≤",
        template: r"\le",
        tooltip: |m| m.ribbon.recent_le.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "≠",
        template: r"\ne",
        tooltip: |m| m.ribbon.recent_ne.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "∂",
        template: r"\partial",
        tooltip: |m| m.ribbon.recent_partial.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "∇",
        template: r"\nabla",
        tooltip: |m| m.ribbon.recent_nabla.as_str(),
        italic: false,
    },
    DefaultRecentSymbol {
        display: "π",
        template: r"\pi",
        tooltip: |_| "pi",
        italic: true,
    },
];

fn is_italic_math_glyph(display: &str) -> bool {
    let mut chars = display.chars();
    let Some(ch) = chars.next() else {
        return false;
    };
    if chars.next().is_some() {
        return false;
    }
    ('\u{03B1}'..='\u{03C9}').contains(&ch) || matches!(ch, 'ϵ' | 'ϑ' | 'ϰ' | 'ϖ' | 'ϱ' | 'ϕ')
}

fn resolve_recent_entries(
    recent_symbols: &[(String, String)],
    m: &'static Messages,
) -> Vec<RecentEntry> {
    let mut entries = Vec::with_capacity(DEFAULT_RECENT_SYMBOLS.len());
    let mut seen_templates = HashSet::new();
    let mut seen_displays = HashSet::new();

    for (display, template) in recent_symbols {
        let disp = display.trim();
        let tpl = template.trim();
        if disp.is_empty() || tpl.is_empty() {
            continue;
        }
        if !seen_templates.insert(tpl.to_owned()) || !seen_displays.insert(disp.to_owned()) {
            continue;
        }
        let default_meta = DEFAULT_RECENT_SYMBOLS
            .iter()
            .find(|item| item.display == disp || item.template.trim() == tpl);
        let (tooltip, italic) = match default_meta {
            Some(item) => ((item.tooltip)(m).to_owned(), item.italic),
            None => (template.clone(), is_italic_math_glyph(disp)),
        };
        entries.push(RecentEntry {
            display: display.clone(),
            template: template.clone(),
            tooltip,
            italic,
        });
        if entries.len() == DEFAULT_RECENT_SYMBOLS.len() {
            return entries;
        }
    }

    for item in &DEFAULT_RECENT_SYMBOLS {
        if entries.len() == DEFAULT_RECENT_SYMBOLS.len() {
            break;
        }
        let tpl = item.template.trim();
        if seen_templates.contains(tpl) || seen_displays.contains(item.display) {
            continue;
        }
        seen_templates.insert(tpl.to_owned());
        seen_displays.insert(item.display.to_owned());
        entries.push(RecentEntry {
            display: item.display.to_owned(),
            template: item.template.to_owned(),
            tooltip: (item.tooltip)(m).to_owned(),
            italic: item.italic,
        });
    }

    entries
}

/// Persistent `Vẽ đồ thị` ribbon group rendered on all 10 tabs before `Gần đây` (v1.4 / v2.1 B.2).
pub(super) fn render_graph_group(
    graph_active: bool,
    on_toggle: &ClickFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let shortcut = if cfg!(target_os = "macos") {
        "⌘G"
    } else {
        "Ctrl+G"
    };
    let tooltip: SharedString =
        fmt(&m.ribbon.tooltip_plot_graph_fmt, &[("shortcut", shortcut)]).into();
    let tip = tooltip.clone();
    let on_toggle = Rc::clone(on_toggle);
    let base = v_flex()
        .id("ribbon-toggle-graph")
        .role(Role::Button)
        .aria_label(tooltip)
        .aria_selected(graph_active)
        .w(px(64.0))
        .h(px(62.0))
        .flex_shrink_0()
        .items_center()
        // Top-anchored with a fixed two-line caption slot: centring let a wrapped caption
        // ("Phân số chéo") push its icon up, so a row of buttons had ragged icons and labels.
        .justify_start()
        .pt(px(2.0))
        .gap(px(2.0))
        .rounded(px(4.0))
        .border_1()
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx));

    let icon_color = if graph_active {
        design.accent_text
    } else {
        design.text
    };
    let styled = if graph_active {
        base.bg(design.accent_soft)
            .border_color(design.accent_line)
            .text_color(design.accent_text)
    } else {
        base.border_color(transparent_black())
            .text_color(design.text)
            .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
            .active(move |style| style.bg(design.subtle))
    };

    let button = styled
        .child(
            Icon::new(IconName::ChartSpline)
                .with_size(px(22.0))
                .text_color(icon_color),
        )
        .child(
            div()
                .w_full()
                .text_center()
                .text_size(px(12.0))
                .line_height(px(14.0))
                .child(m.ribbon.btn_plot_graph.as_str()),
        )
        .on_click(move |_, window, cx| on_toggle(window, cx));

    ribbon_group(design, m.ribbon.group_graph.as_str(), true, button)
}

/// Persistent right-side `Gần đây` group (`6 cols x 2 rows`, 12 `.sym` buttons).
pub(super) fn render_recent_group(
    recent_symbols: &[(String, String)],
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let buttons = resolve_recent_entries(recent_symbols, m)
        .into_iter()
        .enumerate()
        .map(|(index, entry)| {
            let content = if entry.italic {
                div()
                    .italic()
                    .child(entry.display.clone())
                    .into_any_element()
            } else {
                div().child(entry.display.clone()).into_any_element()
            };
            sym_btn(
                ("ribbon-recent", index),
                entry.tooltip,
                content,
                design,
                insert_cb(on_insert, entry.display, entry.template),
            )
        })
        .collect();

    ribbon_group(
        design,
        m.ribbon.group_recent.as_str(),
        false,
        grid_2_rows(6, 2.0, buttons),
    )
}

#[cfg(test)]
mod tests {
    use crate::i18n::{Locale, tr_for};

    use super::{DEFAULT_RECENT_SYMBOLS, resolve_recent_entries};

    #[test]
    fn recent_entries_default_to_twelve_spec_symbols() {
        let vi = tr_for(Locale::Vi);
        let entries = resolve_recent_entries(&[], vi);
        assert_eq!(entries.len(), 12);
        let glyphs: Vec<&str> = entries.iter().map(|e| e.display.as_str()).collect();
        assert_eq!(
            glyphs,
            vec!["∫", "√", "θ", "λ", "∞", "∑", "→", "≤", "≠", "∂", "∇", "π"]
        );
        assert_eq!(entries[0].tooltip, vi.ribbon.recent_integral);
        assert!(entries[2].italic); // θ
        assert!(entries[3].italic); // λ
        assert!(entries[11].italic); // π
        assert!(!entries[0].italic); // ∫

        let en = tr_for(Locale::En);
        let en_entries = resolve_recent_entries(&[], en);
        assert_eq!(en_entries[0].tooltip, en.ribbon.recent_integral);
    }

    #[test]
    fn recent_entries_prepend_and_deduplicate_user_symbols() {
        let recent = vec![
            ("α".to_owned(), r"\alpha".to_owned()),
            ("θ".to_owned(), r"\theta".to_owned()),
            ("α".to_owned(), r"\alpha".to_owned()),
        ];
        let entries = resolve_recent_entries(&recent, tr_for(Locale::Vi));
        assert_eq!(entries.len(), DEFAULT_RECENT_SYMBOLS.len());
        assert_eq!(entries[0].display, "α");
        assert!(entries[0].italic);
        assert_eq!(entries[1].display, "θ");
        assert_eq!(entries[1].tooltip, "theta");
        assert!(entries[1].italic);
        assert_eq!(entries.iter().filter(|e| e.display == "θ").count(), 1);
    }
}
