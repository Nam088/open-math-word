use std::rc::Rc;

use gpui_kit::assets::IconName as AssetIconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Anchor, AnyElement, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::design::{Design, MATH_FONT};
use crate::i18n::{Messages, fmt};
use crate::latex_assist::QUICK_PRESETS;

use super::common::{
    ClickFn, LoadPresetFn, PresetActions, load_preset_cb, ribbon_divider, ribbon_group,
    stacked_row_btn,
};
use super::render_preset_math_preview;

struct FeaturedPreset {
    id: &'static str,
    caption: fn(&'static Messages) -> &'static str,
    latex: &'static str,
}

const FEATURED_PRESETS: [FeaturedPreset; 5] = [
    FeaturedPreset {
        id: "preset-card-quadratic",
        caption: |m| m.ribbon.preset_quadratic.as_str(),
        latex: r"x = \frac{-b \pm \sqrt{\Delta}}{2a}",
    },
    FeaturedPreset {
        id: "preset-card-pythagore",
        caption: |m| m.ribbon.preset_pythagore.as_str(),
        latex: r"a^2 + b^2 = c^2",
    },
    FeaturedPreset {
        id: "preset-card-derivative",
        caption: |m| m.ribbon.preset_derivative.as_str(),
        latex: r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}",
    },
    FeaturedPreset {
        id: "preset-card-taylor",
        caption: |m| m.ribbon.preset_taylor.as_str(),
        latex: r"e^x = \sum_{n=0}^{\infty} \frac{x^n}{n!}",
    },
    FeaturedPreset {
        id: "preset-card-gauss",
        caption: |m| m.ribbon.preset_gauss.as_str(),
        latex: r"\int_{-\infty}^{\infty} e^{-x^2} \, dx = \sqrt{\pi}",
    },
];

pub(super) fn render(
    actions: &PresetActions,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    let library = render_library_group(&actions.load_preset, design, m);
    let my_presets = render_my_presets_group(actions, design, m);

    vec![library, ribbon_divider(design), my_presets]
}

fn render_library_group(
    load_preset: &LoadPresetFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let cards = h_flex()
        .items_center()
        .gap(px(4.0))
        .child(preset_card(
            &FEATURED_PRESETS[0],
            render_quadratic_preview(design),
            design,
            m,
            load_preset_cb(load_preset, FEATURED_PRESETS[0].latex),
        ))
        .child(preset_card(
            &FEATURED_PRESETS[1],
            render_pythagore_preview(),
            design,
            m,
            load_preset_cb(load_preset, FEATURED_PRESETS[1].latex),
        ))
        .child(preset_card(
            &FEATURED_PRESETS[2],
            render_derivative_preview(design),
            design,
            m,
            load_preset_cb(load_preset, FEATURED_PRESETS[2].latex),
        ))
        .child(preset_card(
            &FEATURED_PRESETS[3],
            render_taylor_preview(design),
            design,
            m,
            load_preset_cb(load_preset, FEATURED_PRESETS[3].latex),
        ))
        .child(preset_card(
            &FEATURED_PRESETS[4],
            render_gauss_preview(design),
            design,
            m,
            load_preset_cb(load_preset, FEATURED_PRESETS[4].latex),
        ))
        .child(render_more_presets_popover(load_preset, design, m));

    ribbon_group(design, m.ribbon.grp_preset_library.as_str(), false, cards)
}

fn preset_card(
    preset: &FeaturedPreset,
    preview: impl IntoElement,
    design: Design,
    m: &'static Messages,
    on_click: ClickFn,
) -> AnyElement {
    let caption = (preset.caption)(m);
    let aria_label = fmt(&m.ribbon.preset_aria_fmt, &[("caption", caption)]);
    let tooltip = format!("{caption} — {}", preset.latex);
    v_flex()
        .id(preset.id)
        .role(Role::Button)
        .aria_label(aria_label)
        .w(px(140.0))
        .h(px(64.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(2.0))
        .px(px(4.0))
        .border_1()
        .border_color(design.stroke)
        .rounded(px(8.0))
        .bg(design.surface)
        .overflow_hidden()
        .cursor_pointer()
        .hover(move |style| style.bg(design.hover))
        .active(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .h(px(34.0))
                .items_center()
                .justify_center()
                .overflow_hidden()
                .gap(px(2.0))
                .font_family(MATH_FONT)
                .text_size(px(13.0))
                .line_height(px(16.0))
                .text_color(design.text)
                .whitespace_nowrap()
                .child(preview),
        )
        .child(
            div()
                .max_w_full()
                .truncate()
                .text_size(px(11.0))
                .line_height(px(13.0))
                .text_color(design.text2)
                .whitespace_nowrap()
                .child(caption),
        )
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

fn mini_fraction(
    numerator: impl IntoElement,
    denominator: impl IntoElement,
    design: Design,
) -> AnyElement {
    v_flex()
        .items_center()
        .justify_center()
        .text_size(px(10.0))
        .line_height(px(12.0))
        .child(
            div()
                .border_b_1()
                .border_color(design.text)
                .px(px(2.0))
                .child(numerator),
        )
        .child(div().px(px(2.0)).child(denominator))
        .into_any_element()
}

fn render_quadratic_preview(design: Design) -> AnyElement {
    let numerator = h_flex()
        .items_center()
        .child("−")
        .child(div().italic().child("b"))
        .child(" ± √Δ");
    let denominator = h_flex()
        .items_center()
        .child("2")
        .child(div().italic().child("a"));

    h_flex()
        .items_center()
        .gap(px(2.0))
        .child(div().italic().child("x"))
        .child(" = ")
        .child(mini_fraction(numerator, denominator, design))
        .into_any_element()
}

fn render_pythagore_preview() -> AnyElement {
    let squared = |var: &'static str| {
        h_flex()
            .items_center()
            .child(div().italic().child(var))
            .child(
                div()
                    .text_size(px(8.0))
                    .line_height(px(8.0))
                    .mb(px(6.0))
                    .child("2"),
            )
    };

    h_flex()
        .items_center()
        .gap(px(2.0))
        .child(squared("a"))
        .child(" + ")
        .child(squared("b"))
        .child(" = ")
        .child(squared("c"))
        .into_any_element()
}

fn render_derivative_preview(design: Design) -> AnyElement {
    let lhs = h_flex()
        .items_center()
        .child(div().italic().child("f"))
        .child("′(")
        .child(div().italic().child("x"))
        .child(") =");

    let lim = v_flex()
        .items_center()
        .line_height(px(11.0))
        .child(div().text_size(px(11.0)).line_height(px(11.0)).child("lim"))
        .child(div().text_size(px(7.0)).line_height(px(8.0)).child("h→0"));

    let numerator = h_flex()
        .items_center()
        .child(div().italic().child("f"))
        .child("(")
        .child(div().italic().child("x"))
        .child("+")
        .child(div().italic().child("h"))
        .child(")−")
        .child(div().italic().child("f"))
        .child("(")
        .child(div().italic().child("x"))
        .child(")");
    let denominator = div().italic().child("h");

    h_flex()
        .items_center()
        .gap(px(2.0))
        .child(lhs)
        .child(lim)
        .child(mini_fraction(numerator, denominator, design))
        .into_any_element()
}

fn render_taylor_preview(design: Design) -> AnyElement {
    let exp_x = h_flex()
        .items_center()
        .child(div().italic().child("e"))
        .child(
            div()
                .italic()
                .text_size(px(8.0))
                .line_height(px(8.0))
                .mb(px(6.0))
                .child("x"),
        );

    let sum = v_flex()
        .items_center()
        .gap(px(1.0))
        .child(div().text_size(px(7.0)).line_height(px(7.0)).child("∞"))
        .child(div().text_size(px(15.0)).line_height(px(13.0)).child("∑"))
        .child(
            h_flex()
                .items_center()
                .text_size(px(7.0))
                .line_height(px(7.0))
                .child(div().italic().child("n"))
                .child("=0"),
        );

    let numerator = h_flex()
        .items_center()
        .child(div().italic().child("x"))
        .child(
            div()
                .italic()
                .text_size(px(7.0))
                .line_height(px(7.0))
                .mb(px(4.0))
                .child("n"),
        );
    let denominator = h_flex()
        .items_center()
        .child(div().italic().child("n"))
        .child("!");

    h_flex()
        .items_center()
        .gap(px(2.0))
        .child(exp_x)
        .child(" = ")
        .child(sum)
        .child(mini_fraction(numerator, denominator, design))
        .into_any_element()
}

fn render_gauss_preview(design: Design) -> AnyElement {
    let integral = h_flex()
        .items_center()
        .child(div().text_size(px(18.0)).line_height(px(18.0)).child("∫"))
        .child(
            v_flex()
                .text_size(px(7.0))
                .line_height(px(9.0))
                .child("∞")
                .child("−∞"),
        );

    let exp_neg_sq = h_flex()
        .items_center()
        .child(div().italic().child("e"))
        .child(
            h_flex()
                .items_center()
                .text_size(px(8.0))
                .line_height(px(8.0))
                .mb(px(6.0))
                .child("−")
                .child(div().italic().child("x"))
                .child("²"),
        );

    let sqrt_pi = h_flex()
        .items_center()
        .child("√")
        .child(
            div()
                .border_t_1()
                .border_color(design.text)
                .px(px(1.0))
                .italic()
                .child("π"),
        );

    h_flex()
        .items_center()
        .gap(px(2.0))
        .child(integral)
        .child(exp_neg_sq)
        .child("d")
        .child(div().italic().child("x"))
        .child(" = ")
        .child(sqrt_pi)
        .into_any_element()
}

fn render_more_presets_popover(
    load_preset: &LoadPresetFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let load_preset = Rc::clone(load_preset);

    let trigger = Button::new("preset-more-btn")
        .ghost()
        .w(px(24.0))
        .h(px(64.0))
        .p_0()
        .border_1()
        .border_color(design.stroke)
        .rounded(px(8.0))
        .bg(design.surface)
        .text_color(design.text2)
        .accessibility_label(m.ribbon.btn_more_presets.as_str())
        .tooltip(m.ribbon.btn_more_presets.as_str())
        .child(Icon::new(AssetIconName::ChevronDown).with_size(px(14.0)));

    Popover::new("preset-more-popover")
        .anchor(Anchor::TopRight)
        .p(px(4.0))
        .bg(design.surface)
        .border_1()
        .border_color(design.stroke)
        .rounded(px(8.0))
        .shadow(design.shadow16())
        .trigger(trigger)
        .content(move |_, _, cx| {
            let load_preset = Rc::clone(&load_preset);
            v_flex()
                .w(px(360.0))
                .max_h(px(340.0))
                .gap(px(2.0))
                .overflow_y_scrollbar()
                .id("preset-more-list")
                .children(QUICK_PRESETS.iter().map(|preset| {
                    let load = Rc::clone(&load_preset);
                    let latex = preset.latex;
                    let preview_el = render_preset_math_preview(preset, 14.0, design, cx);
                    v_flex()
                        .id((ElementId::from("preset-more-item"), preset.id))
                        .role(Role::MenuItem)
                        .aria_label(preset.title)
                        .flex_shrink_0()
                        .w_full()
                        .min_w_0()
                        .overflow_hidden()
                        .px(px(8.0))
                        .py(px(6.0))
                        .gap(px(4.0))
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
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(12.0))
                                        .line_height(px(16.0))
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
                                        .text_size(px(10.0))
                                        .line_height(px(14.0))
                                        .text_color(design.text2)
                                        .whitespace_nowrap()
                                        .child(preset.subject),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .overflow_hidden()
                                .child(preview_el),
                        )
                        .on_click(cx.listener(move |state, _, window, cx| {
                            load(latex.to_owned(), window, cx);
                            state.dismiss(window, cx);
                        }))
                }))
        })
        .into_any_element()
}

fn render_my_presets_group(
    actions: &PresetActions,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let column = v_flex()
        .child(stacked_row_btn(
            "preset-save-snippet",
            m.ribbon.tip_save_preset.as_str(),
            Icon::new(AssetIconName::Bookmark).with_size(px(16.0)),
            m.ribbon.btn_save_preset.as_str(),
            design,
            Rc::clone(&actions.save_snippet),
        ))
        .child(stacked_row_btn(
            "preset-manage-snippets",
            m.ribbon.tip_manage_presets.as_str(),
            Icon::new(AssetIconName::List).with_size(px(16.0)),
            m.ribbon.btn_manage_presets.as_str(),
            design,
            Rc::clone(&actions.manage_snippets),
        ))
        .child(stacked_row_btn(
            "preset-import-json",
            m.ribbon.tip_import_json.as_str(),
            Icon::new(AssetIconName::Import).with_size(px(16.0)),
            m.ribbon.btn_import_json.as_str(),
            design,
            Rc::clone(&actions.import_json),
        ));

    ribbon_group(design, m.ribbon.grp_my_presets.as_str(), false, column)
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::FEATURED_PRESETS;

    #[test]
    fn all_featured_presets_are_valid_latex() {
        assert_eq!(FEATURED_PRESETS.len(), 5);
        for preset in FEATURED_PRESETS {
            assert!(
                LatexSource::parse(preset.latex).is_ok(),
                "invalid featured preset {}",
                preset.id
            );
        }
    }
}
