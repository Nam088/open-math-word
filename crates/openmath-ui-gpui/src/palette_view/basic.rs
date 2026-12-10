use gpui_kit::component::h_flex;
use gpui_kit::{AnyElement, FontWeight, ParentElement as _, Styled as _, div, px};

use crate::design::Design;
use crate::i18n::Messages;

use super::common::{
    InsertFn, grid_2_rows, insert_cb, large_struct_btn, math_icon, rb_btn, ribbon_divider,
    ribbon_group, sym_btn,
};

use crate::design::UI_FONT;

type MsgFn = fn(&'static Messages) -> &'static str;

const BASIC_STRUCTURES: [(MsgFn, MsgFn, &str, &str); 6] = [
    (
        |m| m.ribbon.struct_frac.as_str(),
        |m| m.ribbon.struct_frac_tip.as_str(),
        "a/b",
        r"\frac{}{}",
    ),
    (
        |m| m.ribbon.struct_sfrac.as_str(),
        |m| m.ribbon.struct_sfrac_tip.as_str(),
        "a⁄b",
        r"\sfrac{}{}",
    ),
    (
        |m| m.ribbon.struct_binom.as_str(),
        |m| m.ribbon.struct_binom_tip.as_str(),
        "C(n,k)",
        r"\binom{}{}",
    ),
    (
        |m| m.ribbon.struct_scripts.as_str(),
        |m| m.ribbon.struct_scripts_tip.as_str(),
        "xⁿ",
        "{}^{}_{}",
    ),
    (
        |m| m.ribbon.struct_sqrt.as_str(),
        |m| m.ribbon.struct_sqrt_tip.as_str(),
        "√",
        r"\sqrt{}",
    ),
    (
        |m| m.ribbon.struct_nthroot.as_str(),
        |m| m.ribbon.struct_nthroot_tip.as_str(),
        "ⁿ√",
        r"\sqrt[]{}",
    ),
];

const BASIC_OPERATORS: [(&str, &str, MsgFn); 12] = [
    ("+", "+", |m| m.ribbon.op_plus.as_str()),
    ("−", "-", |m| m.ribbon.op_minus.as_str()),
    ("×", r"\times", |m| m.ribbon.op_times.as_str()),
    ("÷", r"\div", |m| m.ribbon.op_div.as_str()),
    ("±", r"\pm", |m| m.ribbon.op_pm.as_str()),
    ("·", r"\cdot", |m| m.ribbon.op_cdot.as_str()),
    ("∓", r"\mp", |m| m.ribbon.op_mp.as_str()),
    ("=", "=", |m| m.ribbon.op_eq.as_str()),
    ("≠", r"\ne", |m| m.ribbon.op_ne.as_str()),
    ("≈", r"\approx", |m| m.ribbon.op_approx.as_str()),
    ("%", r"\%", |m| m.ribbon.op_percent.as_str()),
    ("°", r"^\circ", |m| m.ribbon.op_degree.as_str()),
];

const BASIC_FORMATS: [(&str, &str, MsgFn); 6] = [
    ("abc", r"\text{}", |m| m.ribbon.fmt_text.as_str()),
    // Same "B" / "rm" vocabulary as the editor style strip, so the two buttons read apart.
    ("B", r"\mathbf{}", |m| m.ribbon.fmt_bf.as_str()),
    ("rm", r"\mathrm{}", |m| m.ribbon.fmt_rm.as_str()),
    (r"\,", r"\,", |m| m.ribbon.fmt_thin.as_str()),
    (r"\quad", r"\quad", |m| m.ribbon.fmt_quad.as_str()),
    ("𝔼", r"\mathbb{}", |m| m.ribbon.fmt_bb.as_str()),
];

/// Pictures a math space as `a␣b` with an accent tick the width of the gap, instead of
/// printing the raw `\,` / `\quad` command.
fn spacing_icon(gap_px: f32, design: &Design) -> gpui_kit::Div {
    gpui_kit::div()
        .flex()
        .items_end()
        .text_size(px(14.0))
        .child("a")
        .child(
            gpui_kit::div()
                .w(px(gap_px))
                .h(px(4.0))
                .mb(px(2.0))
                .border_b_1()
                .border_l_1()
                .border_r_1()
                .border_color(design.accent_text),
        )
        .child("b")
}

pub(super) fn render(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    vec![
        render_structures_group(on_insert, design, m),
        ribbon_divider(design),
        render_operators_group(on_insert, design, m),
        ribbon_divider(design),
        render_format_group(on_insert, design, m),
    ]
}

fn render_structures_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    // Typeset by the formula renderer itself, so the icons share STIX metrics and script
    // placement with the canvas instead of hand-placed boxes that drifted into each other.
    let frac_preview = math_icon(r"\frac{}{}", design, 17.0);
    let sfrac_preview = math_icon(r"\sfrac{}{}", design, 19.0);
    let binom_preview = math_icon(r"\binom{}{}", design, 17.0);
    let scripts_preview = math_icon(r"x_{}^{}", design, 17.0);
    let sqrt_preview = math_icon(r"\sqrt{}", design, 21.0);
    let nthroot_preview = math_icon(r"\sqrt[]{}", design, 21.0);

    let content = h_flex()
        .items_center()
        .gap(px(super::common::LARGE_BTN_GAP))
        .child(large_struct_btn(
            "basic-struct-frac",
            (BASIC_STRUCTURES[0].1)(m),
            (BASIC_STRUCTURES[0].0)(m),
            frac_preview,
            design,
            insert_cb(on_insert, BASIC_STRUCTURES[0].2, BASIC_STRUCTURES[0].3),
        ))
        .child(large_struct_btn(
            "basic-struct-sfrac",
            (BASIC_STRUCTURES[1].1)(m),
            (BASIC_STRUCTURES[1].0)(m),
            sfrac_preview,
            design,
            insert_cb(on_insert, BASIC_STRUCTURES[1].2, BASIC_STRUCTURES[1].3),
        ))
        .child(large_struct_btn(
            "basic-struct-binom",
            (BASIC_STRUCTURES[2].1)(m),
            (BASIC_STRUCTURES[2].0)(m),
            binom_preview,
            design,
            insert_cb(on_insert, BASIC_STRUCTURES[2].2, BASIC_STRUCTURES[2].3),
        ))
        .child(large_struct_btn(
            "basic-struct-scripts",
            (BASIC_STRUCTURES[3].1)(m),
            (BASIC_STRUCTURES[3].0)(m),
            scripts_preview,
            design,
            insert_cb(on_insert, BASIC_STRUCTURES[3].2, BASIC_STRUCTURES[3].3),
        ))
        .child(large_struct_btn(
            "basic-struct-sqrt",
            (BASIC_STRUCTURES[4].1)(m),
            (BASIC_STRUCTURES[4].0)(m),
            sqrt_preview,
            design,
            insert_cb(on_insert, BASIC_STRUCTURES[4].2, BASIC_STRUCTURES[4].3),
        ))
        .child(large_struct_btn(
            "basic-struct-nthroot",
            (BASIC_STRUCTURES[5].1)(m),
            (BASIC_STRUCTURES[5].0)(m),
            nthroot_preview,
            design,
            insert_cb(on_insert, BASIC_STRUCTURES[5].2, BASIC_STRUCTURES[5].3),
        ));

    ribbon_group(design, m.ribbon.grp_structures.as_str(), true, content)
}

fn render_operators_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items = BASIC_OPERATORS
        .into_iter()
        .enumerate()
        .map(|(index, (glyph, template, tooltip))| {
            sym_btn(
                ("basic-op", index),
                tooltip(m),
                glyph,
                design,
                insert_cb(on_insert, glyph, template),
            )
        })
        .collect();

    ribbon_group(
        design,
        m.ribbon.grp_operators.as_str(),
        false,
        grid_2_rows(6, 2.0, items),
    )
}

fn render_format_group(on_insert: &InsertFn, design: Design, m: &'static Messages) -> AnyElement {
    let items = vec![
        rb_btn(
            "basic-fmt-text",
            (BASIC_FORMATS[0].2)(m),
            38.0,
            false,
            div()
                .font_family(UI_FONT)
                .text_size(px(12.0))
                .child(BASIC_FORMATS[0].0),
            design,
            insert_cb(on_insert, BASIC_FORMATS[0].0, BASIC_FORMATS[0].1),
        ),
        rb_btn(
            "basic-fmt-bf",
            (BASIC_FORMATS[1].2)(m),
            38.0,
            false,
            div()
                .font_weight(FontWeight::BOLD)
                .text_size(px(15.0))
                .child(BASIC_FORMATS[1].0),
            design,
            insert_cb(on_insert, BASIC_FORMATS[1].0, BASIC_FORMATS[1].1),
        ),
        rb_btn(
            "basic-fmt-rm",
            (BASIC_FORMATS[2].2)(m),
            38.0,
            false,
            div().text_size(px(15.0)).child(BASIC_FORMATS[2].0),
            design,
            insert_cb(on_insert, BASIC_FORMATS[2].0, BASIC_FORMATS[2].1),
        ),
        rb_btn(
            "basic-fmt-thin",
            (BASIC_FORMATS[3].2)(m),
            38.0,
            false,
            spacing_icon(3.0, &design),
            design,
            insert_cb(on_insert, BASIC_FORMATS[3].0, BASIC_FORMATS[3].1),
        ),
        rb_btn(
            "basic-fmt-quad",
            (BASIC_FORMATS[4].2)(m),
            38.0,
            false,
            spacing_icon(12.0, &design),
            design,
            insert_cb(on_insert, BASIC_FORMATS[4].0, BASIC_FORMATS[4].1),
        ),
        rb_btn(
            "basic-fmt-bb",
            (BASIC_FORMATS[5].2)(m),
            38.0,
            false,
            div().text_size(px(15.0)).child(BASIC_FORMATS[5].0),
            design,
            insert_cb(on_insert, BASIC_FORMATS[5].0, BASIC_FORMATS[5].1),
        ),
    ];

    ribbon_group(
        design,
        m.ribbon.grp_format.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

#[cfg(test)]
mod tests {
    use super::{BASIC_FORMATS, BASIC_OPERATORS, BASIC_STRUCTURES};

    #[test]
    fn basic_tab_matches_spec_button_counts() {
        assert_eq!(BASIC_STRUCTURES.len(), 6);
        assert_eq!(BASIC_OPERATORS.len(), 12);
        assert_eq!(BASIC_FORMATS.len(), 6);
        assert_eq!(
            BASIC_STRUCTURES.len() + BASIC_OPERATORS.len() + BASIC_FORMATS.len(),
            24
        );
        for &(_, _, _, template) in &BASIC_STRUCTURES {
            assert!(!template.trim().is_empty());
            assert!(openmath_domain::LatexSource::parse(template).is_ok());
        }
        for &(_, template, _) in &BASIC_OPERATORS {
            assert!(!template.trim().is_empty());
        }
        for &(_, template, _) in &BASIC_FORMATS {
            assert!(!template.trim().is_empty());
        }
    }
}
