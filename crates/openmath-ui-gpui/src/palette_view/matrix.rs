use std::rc::Rc;

use gpui_kit::assets::IconName as AssetIconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px, transparent_black,
};

use crate::design::{Design, MONO_FONT};
use crate::i18n::{Messages, fmt};
use crate::latex_assist::build_matrix_template;

use super::common::{
    ClickFn, InsertFn, grid_2_rows, insert_cb, rb_btn, ribbon_divider, ribbon_group,
    stacked_row_btn,
};
use super::{MatrixBracketStyle, MatrixSize, PaletteHandlers, catalog_item, make_insert_fn};

const UI_FONT: &str = ".SystemUIFont";

type MsgFn = fn(&'static Messages) -> &'static str;

const MATRIX_SYSTEM_ROWS: [(&str, MsgFn, &str, &str, AssetIconName); 3] = [
    (
        "linear_sys",
        |m| m.ribbon.sys_linear.as_str(),
        "{",
        r"\begin{cases}  \\  \end{cases}",
        AssetIconName::Braces,
    ),
    (
        "cases3",
        |m| m.ribbon.sys_piecewise.as_str(),
        "{x",
        r"\begin{cases}  &  \\  &  \end{cases}",
        AssetIconName::FileBraces,
    ),
    (
        "aligned",
        |m| m.ribbon.sys_aligned.as_str(),
        "&=",
        r"\begin{aligned}  &=  \\  &=  \end{aligned}",
        AssetIconName::TextAlignStart,
    ),
];

const MATRIX_ELEMENT_TEMPLATES: [(&str, &str, MsgFn); 6] = [
    ("⋯", r"\cdots", |m| m.ribbon.el_cdots.as_str()),
    ("⋮", r"\vdots", |m| m.ribbon.el_vdots.as_str()),
    ("⋱", r"\ddots", |m| m.ribbon.el_ddots.as_str()),
    ("Aᵀ", r"{}^{\top}", |m| m.ribbon.el_transpose.as_str()),
    ("Iₙ", r"I_{}", |m| m.ribbon.el_identity.as_str()),
    ("det", r"\det\left(  \right)", |m| m.ribbon.el_det.as_str()),
];

pub(super) fn render_matrix_groups<T: Render>(
    style: MatrixBracketStyle,
    size: MatrixSize,
    handlers: &PaletteHandlers<T>,
    design: Design,
    m: &'static Messages,
    cx: &mut Context<T>,
) -> AnyElement {
    let on_insert = make_insert_fn(handlers.insert_symbol, cx);

    h_flex()
        .flex_shrink_0()
        .items_stretch()
        .child(render_bracket_group(
            style,
            handlers.select_matrix_style,
            design,
            m,
            cx,
        ))
        .child(ribbon_divider(design))
        .child(render_dimension_group(
            size,
            handlers.select_matrix_size,
            design,
            m,
            cx,
        ))
        .child(render_insert_cta(style, size, &on_insert, design, m))
        .child(ribbon_divider(design))
        .child(render_systems_group(&on_insert, design, m))
        .child(ribbon_divider(design))
        .child(render_elements_group(&on_insert, design, m))
        .into_any_element()
}

fn select_style_cb<T: Render>(
    select_style: fn(&mut T, MatrixBracketStyle, &mut Window, &mut Context<T>),
    option: MatrixBracketStyle,
    cx: &Context<T>,
) -> ClickFn {
    let weak = cx.entity().downgrade();
    Rc::new(move |window, cx| {
        if let Some(view) = weak.upgrade() {
            view.update(cx, |this, cx| {
                select_style(this, option, window, cx);
            });
        }
    })
}

fn select_size_cb<T: Render>(
    select_size: fn(&mut T, MatrixSize, &mut Window, &mut Context<T>),
    option: MatrixSize,
    cx: &Context<T>,
) -> ClickFn {
    let weak = cx.entity().downgrade();
    Rc::new(move |window, cx| {
        if let Some(view) = weak.upgrade() {
            view.update(cx, |this, cx| {
                select_size(this, option, window, cx);
            });
        }
    })
}

fn render_bracket_group<T: Render>(
    active_style: MatrixBracketStyle,
    select_style: fn(&mut T, MatrixBracketStyle, &mut Window, &mut Context<T>),
    design: Design,
    m: &'static Messages,
    cx: &Context<T>,
) -> AnyElement {
    let make_bracket = |option: MatrixBracketStyle, min_w: f32| {
        let content = if option == MatrixBracketStyle::Cases {
            div()
                .font_family(MONO_FONT)
                .text_size(px(12.0))
                .child(option.label())
                .into_any_element()
        } else {
            div().child(option.label()).into_any_element()
        };
        rb_btn(
            (ElementId::from("matrix-bracket"), option.label()),
            option.description_for(m),
            min_w,
            option == active_style,
            content,
            design,
            select_style_cb(select_style, option, cx),
        )
    };

    // 3x2 grid with 4px gap: single-column buttons are 36px wide, `cases` spans 2 cols (36 + 4 + 36 = 76px).
    let content = v_flex()
        .gap(px(4.0))
        .child(
            h_flex()
                .gap(px(4.0))
                .child(make_bracket(MatrixBracketStyle::Parentheses, 36.0))
                .child(make_bracket(MatrixBracketStyle::Brackets, 36.0))
                .child(make_bracket(MatrixBracketStyle::VerticalBars, 36.0)),
        )
        .child(
            h_flex()
                .gap(px(4.0))
                .child(make_bracket(MatrixBracketStyle::Braces, 36.0))
                .child(make_bracket(MatrixBracketStyle::Cases, 76.0)),
        );

    ribbon_group(design, m.ribbon.grp_brackets.as_str(), false, content)
}

fn render_dimension_group<T: Render>(
    active_size: MatrixSize,
    select_size: fn(&mut T, MatrixSize, &mut Window, &mut Context<T>),
    design: Design,
    m: &'static Messages,
    cx: &Context<T>,
) -> AnyElement {
    let mini_grid = v_flex()
        .w(px(64.0))
        .gap(px(2.0))
        .children((1..=MatrixSize::GRID_ROWS).map(|rows| {
            h_flex()
                .gap(px(2.0))
                .children((1..=MatrixSize::GRID_COLS).map(|cols| {
                    let option = MatrixSize { rows, cols };
                    let selected = rows <= active_size.rows && cols <= active_size.cols;
                    let label = option.label();
                    let tip = SharedString::from(label.clone());
                    let on_click = select_size_cb(select_size, option, cx);
                    let cell = div()
                        .id(("matrix-size-cell", rows * MatrixSize::GRID_COLS + cols))
                        .role(Role::Button)
                        .aria_label(label)
                        .aria_selected(option == active_size)
                        .w(px(11.2))
                        .h(px(10.0))
                        .rounded(px(2.0))
                        .border_1()
                        .cursor_pointer()
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        .on_click(move |_, window, cx| on_click(window, cx));
                    if selected {
                        cell.border_color(design.accent_text).bg(design.accent_text)
                    } else {
                        cell.border_color(design.stroke2)
                            .bg(transparent_black())
                            .hover(move |style| {
                                style
                                    .border_color(design.accent_line)
                                    .bg(design.accent_soft)
                            })
                    }
                }))
        }));

    let presets = v_flex().gap(px(4.0)).children(
        [MatrixSize::DEFAULT, MatrixSize::THREE]
            .into_iter()
            .enumerate()
            .map(|(index, option)| {
                let selected = option == active_size;
                let label = option.label();
                rb_btn(
                    ("matrix-size-preset", index),
                    label.clone(),
                    46.0,
                    selected,
                    div()
                        .font_family(UI_FONT)
                        .text_size(px(12.0))
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .child(label),
                    design,
                    select_size_cb(select_size, option, cx),
                )
            }),
    );

    ribbon_group(
        design,
        m.ribbon.grp_dimensions.as_str(),
        false,
        h_flex().items_center().gap(px(10.0)).child(mini_grid).child(presets),
    )
}

fn render_insert_cta(
    style: MatrixBracketStyle,
    size: MatrixSize,
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let matrix_template = build_matrix_template(style.env_name(), size.rows, size.cols);
    let size_label = size.label();
    let tip = SharedString::from(fmt(
        &m.ribbon.tip_insert_matrix_fmt,
        &[
            ("size", size_label.as_str()),
            ("style", style.description_for(m)),
        ],
    ));
    let on_click = insert_cb(on_insert, "[M]", matrix_template);

    v_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.0))
        .px(px(6.0))
        .py(px(2.0))
        .child(
            v_flex()
                .id("insert-matrix")
                .role(Role::Button)
                .aria_label(m.ribbon.btn_insert_matrix.as_str())
                .flex_1()
                .w(px(72.0))
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(transparent_black())
                .cursor_pointer()
                .hover(move |s| s.bg(design.hover).border_color(design.stroke))
                .active(move |s| s.bg(design.subtle))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .child(
                    Icon::new(AssetIconName::Grid3x3)
                        .with_size(px(28.0))
                        .text_color(design.accent_text),
                )
                .child(
                    div()
                        .w(px(58.0))
                        .text_center()
                        .text_size(px(12.0))
                        .line_height(px(15.0))
                        .text_color(design.text)
                        .child(m.ribbon.btn_insert_matrix.as_str()),
                )
                .on_click(move |_, window, cx| on_click(window, cx)),
        )
        .child(
            div()
                .h(px(14.0))
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(transparent_black())
                .child("."),
        )
        .into_any_element()
}

fn render_systems_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let rows = MATRIX_SYSTEM_ROWS
        .into_iter()
        .map(|(id, label_fn, display, template, icon)| {
            let label = label_fn(m);
            let _ = catalog_item(id);
            stacked_row_btn(
                (ElementId::from("matrix-structure"), id),
                label,
                Icon::new(icon)
                    .with_size(px(16.0))
                    .text_color(design.text),
                label,
                design,
                insert_cb(on_insert, display, template),
            )
        });

    ribbon_group(
        design,
        m.ribbon.grp_systems.as_str(),
        false,
        v_flex().items_stretch().gap(px(0.0)).children(rows),
    )
}

fn render_elements_group(
    on_insert: &InsertFn,
    design: Design,
    m: &'static Messages,
) -> AnyElement {
    let items = vec![
        rb_btn(
            "matrix-el-cdots",
            (MATRIX_ELEMENT_TEMPLATES[0].2)(m),
            34.0,
            false,
            MATRIX_ELEMENT_TEMPLATES[0].0,
            design,
            insert_cb(
                on_insert,
                MATRIX_ELEMENT_TEMPLATES[0].0,
                MATRIX_ELEMENT_TEMPLATES[0].1,
            ),
        ),
        rb_btn(
            "matrix-el-vdots",
            (MATRIX_ELEMENT_TEMPLATES[1].2)(m),
            34.0,
            false,
            MATRIX_ELEMENT_TEMPLATES[1].0,
            design,
            insert_cb(
                on_insert,
                MATRIX_ELEMENT_TEMPLATES[1].0,
                MATRIX_ELEMENT_TEMPLATES[1].1,
            ),
        ),
        rb_btn(
            "matrix-el-ddots",
            (MATRIX_ELEMENT_TEMPLATES[2].2)(m),
            34.0,
            false,
            MATRIX_ELEMENT_TEMPLATES[2].0,
            design,
            insert_cb(
                on_insert,
                MATRIX_ELEMENT_TEMPLATES[2].0,
                MATRIX_ELEMENT_TEMPLATES[2].1,
            ),
        ),
        rb_btn(
            "matrix-el-transpose",
            (MATRIX_ELEMENT_TEMPLATES[3].2)(m),
            34.0,
            false,
            h_flex()
                .items_start()
                .child(div().italic().child("A"))
                .child(
                    div()
                        .text_size(px(10.0))
                        .line_height(px(10.0))
                        .mt(px(-1.0))
                        .child("T"),
                ),
            design,
            insert_cb(
                on_insert,
                MATRIX_ELEMENT_TEMPLATES[3].0,
                MATRIX_ELEMENT_TEMPLATES[3].1,
            ),
        ),
        rb_btn(
            "matrix-el-identity",
            (MATRIX_ELEMENT_TEMPLATES[4].2)(m),
            34.0,
            false,
            h_flex()
                .items_end()
                .child(div().italic().child("I"))
                .child(
                    div()
                        .italic()
                        .text_size(px(10.0))
                        .line_height(px(10.0))
                        .mb(px(-1.0))
                        .child("n"),
                ),
            design,
            insert_cb(
                on_insert,
                MATRIX_ELEMENT_TEMPLATES[4].0,
                MATRIX_ELEMENT_TEMPLATES[4].1,
            ),
        ),
        rb_btn(
            "matrix-el-det",
            (MATRIX_ELEMENT_TEMPLATES[5].2)(m),
            34.0,
            false,
            div().text_size(px(13.0)).child("det"),
            design,
            insert_cb(
                on_insert,
                MATRIX_ELEMENT_TEMPLATES[5].0,
                MATRIX_ELEMENT_TEMPLATES[5].1,
            ),
        ),
    ];

    ribbon_group(
        design,
        m.ribbon.grp_elements.as_str(),
        false,
        grid_2_rows(3, 4.0, items),
    )
}

#[cfg(test)]
mod tests {
    use openmath_domain::LatexSource;

    use super::{MATRIX_ELEMENT_TEMPLATES, MATRIX_SYSTEM_ROWS};

    #[test]
    fn matrix_tab_matches_spec_button_counts_and_valid_templates() {
        let brackets = 5;
        let size_presets = 2;
        let insert_cta = 1;
        assert_eq!(MATRIX_SYSTEM_ROWS.len(), 3);
        assert_eq!(MATRIX_ELEMENT_TEMPLATES.len(), 6);
        assert_eq!(
            brackets
                + size_presets
                + insert_cta
                + MATRIX_SYSTEM_ROWS.len()
                + MATRIX_ELEMENT_TEMPLATES.len(),
            17
        );
        for &(_, _, _, fallback, _) in &MATRIX_SYSTEM_ROWS {
            assert!(LatexSource::parse(fallback).is_ok());
        }
        for &(_, template, _) in &MATRIX_ELEMENT_TEMPLATES {
            assert!(LatexSource::parse(template).is_ok());
        }
    }
}
