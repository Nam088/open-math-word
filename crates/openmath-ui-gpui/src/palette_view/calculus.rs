use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::design::{Design, MATH_FONT};
use crate::i18n::Messages;

use super::common::{
    InsertFn, dashed_slot, dashed_slot_sm, grid_2_rows, grid_n_rows, insert_cb, large_struct_btn,
    ribbon_divider, ribbon_group, sym_btn,
};

type MsgFn = fn(&'static Messages) -> &'static str;

const INTEGRALS: [(&str, &str, MsgFn); 5] = [
    ("∫", r"\int_{}^{}", |m| m.ribbon.int_single.as_str()),
    ("∬", r"\iint_{}^{}", |m| m.ribbon.int_double.as_str()),
    ("∭", r"\iiint_{}^{}", |m| m.ribbon.int_triple.as_str()),
    ("∮", r"\oint_{}^{}", |m| m.ribbon.int_contour.as_str()),
    ("∯", r"\oiint_{}^{}", |m| m.ribbon.int_surface.as_str()),
];

const BIG_OPS: [(&str, &str, MsgFn); 6] = [
    ("∑", r"\sum_{}^{}", |m| m.ribbon.big_sum.as_str()),
    ("∏", r"\prod_{}^{}", |m| m.ribbon.big_prod.as_str()),
    ("∐", r"\coprod_{}^{}", |m| m.ribbon.big_coprod.as_str()),
    ("⋃", r"\bigcup_{}^{}", |m| m.ribbon.big_cup.as_str()),
    ("⋂", r"\bigcap_{}^{}", |m| m.ribbon.big_cap.as_str()),
    ("⨁", r"\bigoplus_{}^{}", |m| m.ribbon.big_oplus.as_str()),
];

const INFINITY_ITEMS: [(&str, &str, MsgFn); 3] = [
    ("∞", r"\infty", |m| m.ribbon.inf_infinity.as_str()),
    ("→", r"\to", |m| m.ribbon.inf_to.as_str()),
    ("↗", r"\nearrow", |m| m.ribbon.inf_nearrow.as_str()),
];

pub(super) fn render(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    vec![
        render_structures_group(on_insert, design, m),
        ribbon_divider(design),
        render_integrals_group(on_insert, design, m),
        ribbon_divider(design),
        render_big_operators_group(on_insert, design, m),
        ribbon_divider(design),
        render_differentials_group(on_insert, design, m),
        ribbon_divider(design),
        render_infinity_group(on_insert, design, m),
    ]
}

fn render_structures_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let int_preview = h_flex()
        .items_center()
        .child(div().text_size(px(26.0)).line_height(px(26.0)).child("∫"))
        .child(
            v_flex()
                .gap(px(10.0))
                .ml(px(-2.0))
                .child(dashed_slot_sm(design))
                .child(dashed_slot_sm(design)),
        )
        .child(div().ml(px(3.0)).child(dashed_slot(design)));

    let sum_preview = h_flex()
        .items_center()
        .gap(px(3.0))
        .child(
            v_flex()
                .items_center()
                .gap(px(1.0))
                .child(dashed_slot_sm(design))
                .child(div().text_size(px(20.0)).line_height(px(18.0)).child("∑"))
                .child(dashed_slot_sm(design)),
        )
        .child(dashed_slot(design));

    let lim_preview = h_flex()
        .items_center()
        .gap(px(3.0))
        .child(
            v_flex()
                .items_center()
                .gap(px(1.0))
                .child(div().text_size(px(14.0)).line_height(px(14.0)).child("lim"))
                .child(dashed_slot_sm(design)),
        )
        .child(dashed_slot(design));

    let deriv_preview = v_flex()
        .items_center()
        .gap(px(2.0))
        .child(div().text_size(px(14.0)).line_height(px(13.0)).child("d"))
        .child(div().w(px(18.0)).h(px(1.2)).bg(design.text))
        .child(
            h_flex()
                .items_center()
                .gap(px(1.0))
                .text_size(px(14.0))
                .line_height(px(13.0))
                .child("d")
                .child(dashed_slot_sm(design)),
        );

    let content = h_flex()
        .items_center()
        .gap(px(2.0))
        .child(large_struct_btn(
            "calc-struct-int",
            m.ribbon.calc_int_tip.as_str(),
            m.ribbon.calc_int.as_str(),
            int_preview,
            design,
            insert_cb(on_insert, "∫", r"\int_{}^{} {}"),
        ))
        .child(large_struct_btn(
            "calc-struct-sum",
            m.ribbon.calc_sum_tip.as_str(),
            m.ribbon.calc_sum.as_str(),
            sum_preview,
            design,
            insert_cb(on_insert, "∑", r"\sum_{}^{} {}"),
        ))
        .child(large_struct_btn(
            "calc-struct-lim",
            m.ribbon.calc_lim_tip.as_str(),
            m.ribbon.calc_lim.as_str(),
            lim_preview,
            design,
            insert_cb(on_insert, "lim", r"\lim_{}"),
        ))
        .child(large_struct_btn(
            "calc-struct-deriv",
            m.ribbon.calc_deriv_tip.as_str(),
            m.ribbon.calc_deriv.as_str(),
            deriv_preview,
            design,
            insert_cb(
                on_insert,
                "d/dx",
                r"\frac{d}{d\left.  \right.}\left(  \right)",
            ),
        ));

    ribbon_group(design, m.ribbon.grp_structures.as_str(), true, content)
}

fn render_integrals_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let mut items: Vec<AnyElement> = INTEGRALS
        .into_iter()
        .enumerate()
        .map(|(index, (glyph, template, tooltip))| {
            sym_btn(
                ("calc-int", index),
                tooltip(m),
                glyph,
                design,
                insert_cb(on_insert, glyph, template),
            )
        })
        .collect();

    let definite_preview = h_flex()
        .items_center()
        .child(div().text_size(px(16.0)).line_height(px(16.0)).child("∫"))
        .child(
            v_flex()
                .ml(px(-1.0))
                .text_size(px(8.0))
                .line_height(px(9.0))
                .child(div().italic().child("b"))
                .child(div().italic().child("a")),
        );

    items.push(sym_btn(
        "calc-int-definite",
        m.ribbon.int_definite.as_str(),
        definite_preview,
        design,
        insert_cb(on_insert, "∫ₐᵇ", r"\int_{}^{}"),
    ));

    ribbon_group(
        design,
        m.ribbon.grp_integrals.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

fn render_big_operators_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items = BIG_OPS
        .into_iter()
        .enumerate()
        .map(|(index, (glyph, template, tooltip))| {
            sym_btn(
                ("calc-bigop", index),
                tooltip(m),
                glyph,
                design,
                insert_cb(on_insert, glyph, template),
            )
        })
        .collect();

    ribbon_group(
        design,
        m.ribbon.grp_big_ops.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

fn render_differentials_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items = vec![
        sym_btn(
            "calc-diff-partial",
            m.ribbon.diff_partial.as_str(),
            "∂",
            design,
            insert_cb(on_insert, "∂", r"\partial "),
        ),
        sym_btn(
            "calc-diff-nabla",
            m.ribbon.diff_nabla.as_str(),
            "∇",
            design,
            insert_cb(on_insert, "∇", r"\nabla "),
        ),
        sym_btn(
            "calc-diff-delta",
            m.ribbon.diff_delta.as_str(),
            "Δ",
            design,
            insert_cb(on_insert, "Δ", r"\Delta "),
        ),
        sym_btn(
            "calc-diff-prime",
            m.ribbon.diff_prime.as_str(),
            h_flex()
                .items_center()
                .child(div().italic().child("f"))
                .child("′"),
            design,
            insert_cb(on_insert, "f′", r"{}^{\prime}"),
        ),
        sym_btn(
            "calc-diff-dx",
            m.ribbon.diff_dx.as_str(),
            h_flex()
                .items_center()
                .text_size(px(13.0))
                .child("d")
                .child(div().italic().child("x")),
            design,
            insert_cb(on_insert, "dx", r"\, dx"),
        ),
        sym_btn(
            "calc-diff-dotx",
            m.ribbon.diff_dotx.as_str(),
            div().italic().child("ẋ"),
            design,
            insert_cb(on_insert, "ẋ", r"\dot{}"),
        ),
    ];

    ribbon_group(
        design,
        m.ribbon.grp_differentials.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

fn render_infinity_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    // 3 stacked compact symbol buttons (20px * 3 + 2px * 2 = 64px) match the ribbon height
    // alongside the 62px large structure buttons and 58px 2-row symbol grids.
    let items = INFINITY_ITEMS
        .into_iter()
        .enumerate()
        .map(|(index, (glyph, template, tooltip))| {
            let label = tooltip(m);
            let tip = SharedString::from(label);
            let on_click = insert_cb(on_insert, glyph, template);
            div()
                .id(("calc-inf", index))
                .role(Role::Button)
                .aria_label(label)
                .w(px(28.0))
                .h(px(20.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .cursor_pointer()
                .font_family(MATH_FONT)
                .text_size(px(15.0))
                .line_height(px(16.0))
                .text_color(design.text)
                .hover(move |style| style.bg(design.hover))
                .active(move |style| style.bg(design.subtle))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(glyph)
                .on_click(move |_, window, cx| on_click(window, cx))
                .into_any_element()
        })
        .collect();

    ribbon_group(
        design,
        m.ribbon.grp_infinity.as_str(),
        false,
        grid_n_rows(1, 2.0, items),
    )
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::{BIG_OPS, INFINITY_ITEMS, INTEGRALS};

    #[test]
    fn calculus_tab_matches_spec_button_counts() {
        let structures = 4;
        let integrals = INTEGRALS.len() + 1;
        let big_ops = BIG_OPS.len();
        let differentials = 6;
        let infinity = INFINITY_ITEMS.len();
        assert_eq!(integrals, 6);
        assert_eq!(big_ops, 6);
        assert_eq!(infinity, 3);
        assert_eq!(structures + integrals + big_ops + differentials + infinity, 25);
        let extra = [
            r"\int_{}^{} {}",
            r"\sum_{}^{} {}",
            r"\lim_{}",
            r"\frac{d}{d\left.  \right.}\left(  \right)",
            r"\int_{}^{}",
            r"\partial ",
            r"\nabla ",
            r"\Delta ",
            r"{}^{\prime}",
            r"\, dx",
            r"\dot{}",
        ];
        for template in INTEGRALS
            .iter()
            .chain(BIG_OPS.iter())
            .chain(INFINITY_ITEMS.iter())
            .map(|&(_, template, _)| template)
            .chain(extra)
        {
            assert!(!template.trim().is_empty());
            assert!(
                LatexSource::parse(template).is_ok(),
                "invalid calculus template: {template}"
            );
        }
    }
}
