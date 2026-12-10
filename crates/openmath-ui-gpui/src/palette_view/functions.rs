use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, ElementId, IntoElement, ParentElement as _, Render, Styled as _, div, px,
    svg,
};

use crate::design::Design;
use crate::i18n::Messages;

use super::common::{
    InsertFn, grid_2_rows, insert_cb, rb_btn, ribbon_divider, ribbon_group, sym_btn,
};
use super::{InsertSymbol, make_insert_fn};

const FUNCTIONS: [(&str, &str); 12] = [
    ("sin", r"\sin\left(  \right)"),
    ("cos", r"\cos\left(  \right)"),
    ("tan", r"\tan\left(  \right)"),
    ("cot", r"\cot\left(  \right)"),
    ("ln", r"\ln\left(  \right)"),
    ("log", r"\log_{}\left(  \right)"),
    ("exp", r"\exp\left(  \right)"),
    ("arcsin", r"\arcsin\left(  \right)"),
    ("arccos", r"\arccos\left(  \right)"),
    ("arctan", r"\arctan\left(  \right)"),
    ("sinh", r"\sinh\left(  \right)"),
    ("max", r"\max\left(  \right)"),
];

struct AccentSpec {
    id: &'static str,
    mark: &'static str,
    mark_size: f32,
    letter: &'static str,
    display: &'static str,
    template: &'static str,
    tooltip: fn(&'static Messages) -> &'static str,
}

const ACCENTS: [AccentSpec; 8] = [
    AccentSpec {
        id: "vec",
        mark: "→",
        mark_size: 11.0,
        letter: "v",
        display: "v⃗",
        template: r"\vec{}",
        tooltip: |m| m.ribbon.acc_vec.as_str(),
    },
    AccentSpec {
        id: "hat",
        mark: "ˆ",
        mark_size: 11.0,
        letter: "x",
        display: "x̂",
        template: r"\hat{}",
        tooltip: |m| m.ribbon.acc_hat.as_str(),
    },
    AccentSpec {
        id: "widehat",
        mark: "ˆ",
        mark_size: 14.0,
        letter: "AB",
        display: "AB̂",
        template: r"\widehat{}",
        tooltip: |m| m.ribbon.acc_widehat.as_str(),
    },
    AccentSpec {
        id: "overarc",
        mark: "⌒",
        mark_size: 12.0,
        letter: "AB",
        display: "⌒AB",
        template: r"\overarc{}",
        tooltip: |m| m.ribbon.acc_overarc.as_str(),
    },
    AccentSpec {
        id: "bar",
        mark: "‾",
        mark_size: 11.0,
        letter: "x",
        display: "x̄",
        template: r"\bar{}",
        tooltip: |m| m.ribbon.acc_bar.as_str(),
    },
    AccentSpec {
        id: "tilde",
        mark: "˜",
        mark_size: 11.0,
        letter: "x",
        display: "x̃",
        template: r"\tilde{}",
        tooltip: |m| m.ribbon.acc_tilde.as_str(),
    },
    AccentSpec {
        id: "dot",
        mark: "˙",
        mark_size: 13.0,
        letter: "x",
        display: "ẋ",
        template: r"\dot{}",
        tooltip: |m| m.ribbon.acc_dot.as_str(),
    },
    AccentSpec {
        id: "ddot",
        mark: "¨",
        mark_size: 13.0,
        letter: "x",
        display: "ẍ",
        template: r"\ddot{}",
        tooltip: |m| m.ribbon.acc_ddot.as_str(),
    },
];

type MsgFn = fn(&'static Messages) -> &'static str;

const GEOMETRY_SYMBOLS: [(&str, &str, MsgFn); 6] = [
    ("△", r"\triangle", |m| m.ribbon.geom_triangle.as_str()),
    ("∠", r"\angle", |m| m.ribbon.geom_angle.as_str()),
    ("⊥", r"\perp", |m| m.ribbon.geom_perp.as_str()),
    ("∥", r"\parallel", |m| m.ribbon.geom_parallel.as_str()),
    ("∡", r"\measuredangle", |m| {
        m.ribbon.geom_measuredangle.as_str()
    }),
    ("∢", r"\sphericalangle", |m| {
        m.ribbon.geom_sphericalangle.as_str()
    }),
];

const CANCEL_SLASH_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 18">
  <path d="M1 17L13 1" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>
</svg>"#;

const OVERBRACE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 5">
  <path d="M1 4.5c0-2 1-2.5 3-2.5h4c2 0 3-.5 3-1.5 0 1 1 1.5 3 1.5h4c2 0 3 .5 3 2.5" fill="none" stroke="currentColor" stroke-width="1"/>
</svg>"#;

const UNDERBRACE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 22 5">
  <path d="M1 .5c0 2 1 2.5 3 2.5h4c2 0 3 .5 3 1.5 0-1 1-1.5 3-1.5h4c2 0 3-.5 3-2.5" fill="none" stroke="currentColor" stroke-width="1"/>
</svg>"#;

pub(super) fn render_functions_gallery<T: Render>(
    on_insert: InsertSymbol<T>,
    design: Design,
    m: &'static Messages,
    cx: &mut Context<T>,
) -> AnyElement {
    let on_insert = make_insert_fn(on_insert, cx);
    h_flex()
        .items_stretch()
        .flex_shrink_0()
        .child(render_functions_group(&on_insert, design, m))
        .child(ribbon_divider(design))
        .child(render_accents_group(&on_insert, design, m))
        .child(ribbon_divider(design))
        .child(render_box_cancel_group(&on_insert, design, m))
        .child(ribbon_divider(design))
        .child(render_over_under_group(&on_insert, design, m))
        .child(ribbon_divider(design))
        .child(render_geometry_group(&on_insert, design, m))
        .into_any_element()
}

fn render_functions_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items: Vec<AnyElement> = FUNCTIONS
        .iter()
        .map(|&(name, template)| {
            rb_btn(
                (ElementId::from("ribbon-func"), name),
                name,
                40.0,
                false,
                div().text_size(px(14.0)).child(name),
                design,
                insert_cb(on_insert, name, template),
            )
        })
        .collect();
    ribbon_group(
        design,
        m.ribbon.grp_functions.as_str(),
        false,
        grid_2_rows(6, 2.0, items),
    )
}

fn render_accents_group(on_insert: &InsertFn, design: Design, m: &'static Messages) -> AnyElement {
    let items: Vec<AnyElement> = ACCENTS
        .iter()
        .map(|accent| {
            let wide = accent.letter.len() > 1;
            let visual = v_flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(accent.mark_size))
                        .line_height(px(9.0))
                        .child(accent.mark),
                )
                .child(
                    div()
                        .italic()
                        .text_size(px(if wide { 12.0 } else { 15.0 }))
                        .line_height(px(14.0))
                        .child(accent.letter),
                );
            rb_btn(
                (ElementId::from("ribbon-accent"), accent.id),
                (accent.tooltip)(m),
                if wide { 38.0 } else { 34.0 },
                false,
                visual,
                design,
                insert_cb(on_insert, accent.display, accent.template),
            )
        })
        .collect();
    ribbon_group(
        design,
        m.ribbon.grp_accents.as_str(),
        false,
        // Extra row gap: a lower-row mark (¯ ˜ ˙) otherwise reads as belonging to the letter
        // directly above it.
        grid_2_rows(4, 6.0, items),
    )
}

fn render_box_cancel_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let boxed = rb_btn(
        "ribbon-func-boxed",
        m.ribbon.fn_boxed.as_str(),
        38.0,
        false,
        div()
            .text_size(px(13.0))
            .line_height(px(15.0))
            .px(px(4.0))
            .py(px(0.0))
            .border_1()
            .border_color(design.text)
            .italic()
            .child("x"),
        design,
        insert_cb(on_insert, "□", r"\boxed{}"),
    );

    let cancel = rb_btn(
        "ribbon-func-cancel",
        m.ribbon.fn_cancel.as_str(),
        38.0,
        false,
        div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .px(px(3.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .child(div().italic().child("x"))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .flex_shrink_0()
                            .w(px(14.0))
                            .h(px(18.0))
                            .text_color(design.destructive)
                            .data(CANCEL_SLASH_SVG),
                    ),
            ),
        design,
        insert_cb(on_insert, "x̸", r"\cancel{}"),
    );

    ribbon_group(
        design,
        m.ribbon.grp_box_cancel.as_str(),
        false,
        grid_2_rows(1, 2.0, vec![boxed, cancel]),
    )
}

fn render_over_under_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let ab_expr = || {
        h_flex()
            .items_center()
            .text_size(px(12.0))
            .line_height(px(13.0))
            .child(div().italic().child("a"))
            .child("+")
            .child(div().italic().child("b"))
    };

    let overbrace = rb_btn(
        "ribbon-func-overbrace",
        m.ribbon.fn_overbrace.as_str(),
        44.0,
        false,
        v_flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .flex_shrink_0()
                    .w(px(22.0))
                    .h(px(5.0))
                    .text_color(design.text)
                    .data(OVERBRACE_SVG),
            )
            .child(ab_expr()),
        design,
        insert_cb(on_insert, "⏞", r"\overbrace{}^{}"),
    );

    let underbrace = rb_btn(
        "ribbon-func-underbrace",
        m.ribbon.fn_underbrace.as_str(),
        44.0,
        false,
        v_flex()
            .items_center()
            .justify_center()
            .child(ab_expr())
            .child(
                svg()
                    .flex_shrink_0()
                    .w(px(22.0))
                    .h(px(5.0))
                    .text_color(design.text)
                    .data(UNDERBRACE_SVG),
            ),
        design,
        insert_cb(on_insert, "⏟", r"\underbrace{}_{}"),
    );

    let overset = rb_btn(
        "ribbon-func-overset",
        m.ribbon.fn_overset.as_str(),
        44.0,
        false,
        v_flex()
            .items_center()
            .justify_center()
            .child(div().text_size(px(8.0)).line_height(px(8.0)).child("def"))
            .child(div().text_size(px(15.0)).line_height(px(14.0)).child("=")),
        design,
        insert_cb(on_insert, "≜", r"\overset{}{}"),
    );

    let underset = rb_btn(
        "ribbon-func-underset",
        m.ribbon.fn_underset.as_str(),
        44.0,
        false,
        v_flex()
            .items_center()
            .justify_center()
            .child(div().text_size(px(12.0)).line_height(px(13.0)).child("max"))
            .child(
                div()
                    .italic()
                    .text_size(px(8.0))
                    .line_height(px(9.0))
                    .child("x"),
            ),
        design,
        insert_cb(on_insert, "max", r"\underset{}{}"),
    );

    ribbon_group(
        design,
        m.ribbon.grp_over_under.as_str(),
        false,
        grid_2_rows(2, 2.0, vec![overbrace, underbrace, overset, underset]),
    )
}

fn render_geometry_group(on_insert: &InsertFn, design: Design, m: &'static Messages) -> AnyElement {
    let items: Vec<AnyElement> = GEOMETRY_SYMBOLS
        .iter()
        .enumerate()
        .map(|(idx, &(glyph, template, tooltip))| {
            sym_btn(
                ("ribbon-geom", idx),
                tooltip(m),
                glyph,
                design,
                insert_cb(on_insert, glyph, template),
            )
        })
        .collect();

    ribbon_group(
        design,
        m.ribbon.grp_geometry.as_str(),
        false,
        grid_2_rows(3, 2.0, items),
    )
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::{ACCENTS, FUNCTIONS, GEOMETRY_SYMBOLS};

    #[test]
    fn functions_tab_matches_spec_button_counts() {
        assert_eq!(FUNCTIONS.len(), 12);
        assert_eq!(ACCENTS.len(), 8);
        assert_eq!(GEOMETRY_SYMBOLS.len(), 6);
        assert_eq!(
            FUNCTIONS.len() + ACCENTS.len() + GEOMETRY_SYMBOLS.len() + 2 + 4,
            32
        );
        for &(_, template) in &FUNCTIONS {
            assert!(template.contains(r"\left(  \right)"));
            assert!(LatexSource::parse(template).is_ok());
        }
        for accent in &ACCENTS {
            assert!(LatexSource::parse(accent.template).is_ok());
        }
        for &(_, template, _) in &GEOMETRY_SYMBOLS {
            assert!(LatexSource::parse(template).is_ok());
        }
    }
}
