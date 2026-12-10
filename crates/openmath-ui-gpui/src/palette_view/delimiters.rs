use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{AnyElement, ParentElement as _, Styled as _, div, px};

use crate::design::{Design, MATH_FONT};
use crate::i18n::Messages;

use super::common::{
    InsertFn, dashed_slot, dashed_slot_sm, grid_2_rows, insert_cb, large_struct_btn, rb_btn,
    ribbon_divider, ribbon_group, stacked_row_btn,
};

struct DelimiterPair {
    id: &'static str,
    open: &'static str,
    close: &'static str,
    tooltip: fn(&'static Messages) -> &'static str,
    display: &'static str,
    template: &'static str,
}

const DELIMITER_PAIRS: [DelimiterPair; 8] = [
    DelimiterPair {
        id: "delim-paren",
        open: "(",
        close: ")",
        tooltip: |m| m.ribbon.delim_paren.as_str(),
        display: "( )",
        template: r"\left(  \right)",
    },
    DelimiterPair {
        id: "delim-bracket",
        open: "[",
        close: "]",
        tooltip: |m| m.ribbon.delim_bracket.as_str(),
        display: "[ ]",
        template: r"\left[  \right]",
    },
    DelimiterPair {
        id: "delim-brace",
        open: "{",
        close: "}",
        tooltip: |m| m.ribbon.delim_brace.as_str(),
        display: "{ }",
        template: r"\left\{  \right\}",
    },
    DelimiterPair {
        id: "delim-angle",
        open: "⟨",
        close: "⟩",
        tooltip: |m| m.ribbon.delim_angle.as_str(),
        display: "⟨ ⟩",
        template: r"\left\langle  \right\rangle",
    },
    DelimiterPair {
        id: "delim-abs",
        open: "|",
        close: "|",
        tooltip: |m| m.ribbon.delim_abs.as_str(),
        display: "| |",
        template: r"\left|  \right|",
    },
    DelimiterPair {
        id: "delim-norm",
        open: "‖",
        close: "‖",
        tooltip: |m| m.ribbon.delim_norm.as_str(),
        display: "‖ ‖",
        template: r"\left\|  \right\|",
    },
    DelimiterPair {
        id: "delim-floor",
        open: "⌊",
        close: "⌋",
        tooltip: |m| m.ribbon.delim_floor.as_str(),
        display: "⌊ ⌋",
        template: r"\left\lfloor  \right\rfloor",
    },
    DelimiterPair {
        id: "delim-ceil",
        open: "⌈",
        close: "⌉",
        tooltip: |m| m.ribbon.delim_ceil.as_str(),
        display: "⌈ ⌉",
        template: r"\left\lceil  \right\rceil",
    },
];

pub(super) fn render(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    let auto_scale = render_auto_scale_group(on_insert, design, m);
    let pairs = render_pairs_group(on_insert, design, m);
    let one_sided = render_one_sided_group(on_insert, design, m);
    let enclosures = render_enclosures_group(on_insert, design, m);

    vec![
        auto_scale,
        ribbon_divider(design),
        pairs,
        ribbon_divider(design),
        one_sided,
        ribbon_divider(design),
        enclosures,
    ]
}

fn render_auto_scale_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let preview = h_flex()
        .items_center()
        .gap(px(1.0))
        .child(
            div()
                .text_size(px(30.0))
                .line_height(px(30.0))
                .text_color(design.text)
                .child("("),
        )
        .child(
            v_flex()
                .items_center()
                .gap(px(2.0))
                .child(dashed_slot(design))
                .child(div().w(px(14.0)).h(px(1.2)).bg(design.text))
                .child(dashed_slot(design)),
        )
        .child(
            div()
                .text_size(px(30.0))
                .line_height(px(30.0))
                .text_color(design.text)
                .child(")"),
        );

    let button = large_struct_btn(
        "delim-auto-scale",
        m.ribbon.delim_auto_scale.as_str(),
        m.ribbon.delim_auto_scale.as_str(),
        preview,
        design,
        insert_cb(on_insert, "(□/□)", r"\left( \frac{}{} \right)"),
    );

    ribbon_group(design, m.ribbon.grp_auto_scale.as_str(), false, button)
}

fn render_pairs_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items: Vec<AnyElement> = DELIMITER_PAIRS
        .iter()
        .map(|pair| {
            let preview = h_flex()
                .items_center()
                .gap(px(1.0))
                .text_size(px(15.0))
                .line_height(px(16.0))
                .child(pair.open)
                .child(dashed_slot_sm(design))
                .child(pair.close);
            rb_btn(
                pair.id,
                (pair.tooltip)(m),
                40.0,
                false,
                preview,
                design,
                insert_cb(on_insert, pair.display, pair.template),
            )
        })
        .collect();

    ribbon_group(
        design,
        m.ribbon.grp_pairs.as_str(),
        false,
        grid_2_rows(4, 2.0, items),
    )
}

fn render_one_sided_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let eval_bar_preview = h_flex()
        .w(px(22.0))
        .items_center()
        .justify_center()
        .font_family(MATH_FONT)
        .text_size(px(14.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .child(dashed_slot_sm(design))
        .child("|")
        .child(
            div()
                .text_size(px(8.0))
                .line_height(px(9.0))
                .italic()
                .mt(px(5.0))
                .child("a"),
        );

    let left_only_preview = h_flex()
        .w(px(22.0))
        .items_center()
        .justify_center()
        .font_family(MATH_FONT)
        .text_size(px(14.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .child("{")
        .child(dashed_slot_sm(design));

    let right_only_preview = h_flex()
        .w(px(22.0))
        .items_center()
        .justify_center()
        .font_family(MATH_FONT)
        .text_size(px(14.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .child(dashed_slot_sm(design))
        .child("}");

    let column = v_flex()
        .child(stacked_row_btn(
            "delim-eval-bar",
            m.ribbon.delim_eval_bar.as_str(),
            eval_bar_preview,
            m.ribbon.delim_eval_bar.as_str(),
            design,
            insert_cb(on_insert, "|_a", r"\left.  \right|_{}"),
        ))
        .child(stacked_row_btn(
            "delim-left-only",
            m.ribbon.delim_left_only.as_str(),
            left_only_preview,
            m.ribbon.delim_left_only.as_str(),
            design,
            insert_cb(on_insert, "{", r"\left\{  \right."),
        ))
        .child(stacked_row_btn(
            "delim-right-only",
            m.ribbon.delim_right_only.as_str(),
            right_only_preview,
            m.ribbon.delim_right_only.as_str(),
            design,
            insert_cb(on_insert, "}", r"\left.  \right\}"),
        ));

    ribbon_group(design, m.ribbon.grp_one_sided.as_str(), false, column)
}

fn render_enclosures_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let rect_box = rb_btn(
        "delim-boxed",
        m.ribbon.enc_rect.as_str(),
        38.0,
        false,
        div()
            .px(px(3.0))
            .py(px(1.0))
            .border_1()
            .border_color(design.text)
            .flex()
            .items_center()
            .justify_center()
            .child(dashed_slot_sm(design)),
        design,
        insert_cb(on_insert, "□", r"\boxed{}"),
    );

    let circle_box = rb_btn(
        "delim-circle",
        m.ribbon.enc_circle.as_str(),
        38.0,
        false,
        div()
            .px(px(3.0))
            .py(px(1.0))
            .border_1()
            .border_color(design.text)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .child(dashed_slot_sm(design)),
        design,
        insert_cb(on_insert, "○", r"\bigcirc"),
    );

    let overline = rb_btn(
        "delim-overline",
        m.ribbon.enc_overline.as_str(),
        38.0,
        false,
        div()
            .border_t_1()
            .border_color(design.text)
            .pt(px(1.0))
            .px(px(2.0))
            .flex()
            .items_center()
            .justify_center()
            .child(dashed_slot_sm(design)),
        design,
        insert_cb(on_insert, "x̄", r"\overline{}"),
    );

    let underline = rb_btn(
        "delim-underline",
        m.ribbon.enc_underline.as_str(),
        38.0,
        false,
        div()
            .border_b_1()
            .border_color(design.text)
            .pb(px(1.0))
            .px(px(2.0))
            .flex()
            .items_center()
            .justify_center()
            .child(dashed_slot_sm(design)),
        design,
        insert_cb(on_insert, "x̲", r"\underline{}"),
    );

    let strike = rb_btn(
        "delim-cancel",
        m.ribbon.enc_strike.as_str(),
        38.0,
        false,
        div()
            .relative()
            .px(px(2.0))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(14.0))
            .line_height(px(16.0))
            .child(div().italic().child("x"))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(8.0))
                    .h(px(1.0))
                    .bg(design.text),
            ),
        design,
        insert_cb(on_insert, "x̸", r"\cancel{}"),
    );

    let bra = rb_btn(
        "delim-bra",
        m.ribbon.enc_bra.as_str(),
        38.0,
        false,
        h_flex()
            .items_center()
            .text_size(px(13.0))
            .line_height(px(16.0))
            .child("⟨")
            .child(div().italic().child("ψ"))
            .child("|"),
        design,
        insert_cb(on_insert, "⟨ψ|", r"\left\langle  \right|"),
    );

    let items = vec![rect_box, circle_box, overline, underline, strike, bra];
    ribbon_group(
        design,
        m.ribbon.grp_enclosures.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::DELIMITER_PAIRS;

    #[test]
    fn all_delimiter_templates_are_non_empty_latex() {
        assert_eq!(DELIMITER_PAIRS.len(), 8);
        let extra = [
            r"\left( \frac{}{} \right)",
            r"\left.  \right|_{}",
            r"\left\{  \right.",
            r"\left.  \right\}",
            r"\boxed{}",
            r"\bigcirc",
            r"\overline{}",
            r"\underline{}",
            r"\cancel{}",
            r"\left\langle  \right|",
        ];
        for template in DELIMITER_PAIRS
            .iter()
            .map(|pair| pair.template)
            .chain(extra)
        {
            assert!(
                LatexSource::parse(template).is_ok(),
                "invalid delimiter template: {template}"
            );
        }
    }
}
