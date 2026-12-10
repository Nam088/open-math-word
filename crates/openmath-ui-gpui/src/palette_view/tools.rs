use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px, transparent_black,
};

use crate::design::Design;
use crate::i18n::Messages;

use super::common::{ClickFn, ToolsActions, ribbon_divider};

/// Renders Tab 10 `Công cụ` (Artboard 23: 5 groups — Bảng, Nhập, Tài liệu, Trợ năng, Trợ giúp).
///
/// Emits zero trailing divider because `palette_view.rs` appends the persistent
/// `Vẽ đồ thị` and `Gần đây` groups centrally.
#[allow(clippy::too_many_lines)]
pub(super) fn render(
    actions: &ToolsActions,
    design: Design,
    m: &'static Messages,
) -> Vec<AnyElement> {
    let tables = tools_group(
        design,
        m.ribbon.grp_tables.as_str(),
        h_flex()
            .items_center()
            .gap(px(2.0))
            .child(large_tool_btn(
                "tool-variation-table",
                m.ribbon.tip_variation_table.as_str(),
                m.ribbon.tool_variation_table.as_str(),
                IconName::TrendingUpDown,
                design,
                Rc::clone(&actions.open_variation_table),
            ))
            .child(large_tool_btn(
                "tool-sign-table",
                m.ribbon.tip_sign_table.as_str(),
                m.ribbon.tool_sign_table.as_str(),
                IconName::Table2,
                design,
                Rc::clone(&actions.open_sign_table),
            )),
    );

    let physics = tools_group(
        design,
        m.ribbon.grp_physics.as_str(),
        h_flex().items_center().child(large_tool_btn(
            "tool-circuit",
            m.ribbon.tip_circuit.as_str(),
            m.ribbon.tool_circuit.as_str(),
            gpui_kit::assets::IconName::CircuitBoard,
            design,
            Rc::clone(&actions.open_circuit),
        )),
    );

    let import_group = tools_group(
        design,
        m.ribbon.grp_import.as_str(),
        h_flex()
            .items_center()
            .gap(px(2.0))
            .child(large_tool_btn(
                "tool-ocr-image",
                m.ribbon.tip_ocr_image.as_str(),
                m.ribbon.tool_ocr_image.as_str(),
                IconName::Image,
                design,
                Rc::clone(&actions.open_ocr_image),
            ))
            .child(large_tool_btn(
                "tool-ocr-handwriting",
                m.ribbon.tip_ocr_handwriting.as_str(),
                m.ribbon.tool_ocr_handwriting.as_str(),
                IconName::PenTool,
                design,
                Rc::clone(&actions.open_ocr_handwriting),
            )),
    );

    let document_group = tools_group(
        design,
        m.ribbon.grp_document.as_str(),
        v_flex()
            .items_stretch()
            .child(tools_row_btn(
                "tool-batch-convert",
                m.ribbon.tip_batch_convert.as_str(),
                IconName::RefreshCw,
                m.ribbon.tool_batch_convert.as_str(),
                design,
                Rc::clone(&actions.open_batch_convert),
            ))
            .child(tools_row_btn(
                "tool-numbering",
                m.ribbon.tip_numbering.as_str(),
                IconName::Hash,
                m.ribbon.tool_numbering.as_str(),
                design,
                Rc::clone(&actions.open_numbering),
            ))
            .child(tools_row_btn(
                "tool-cross-ref",
                m.ribbon.tip_cross_ref.as_str(),
                IconName::Link2,
                m.ribbon.tool_cross_ref.as_str(),
                design,
                Rc::clone(&actions.open_cross_ref),
            )),
    );

    let a11y_group = tools_group(
        design,
        m.ribbon.grp_a11y.as_str(),
        v_flex()
            .items_stretch()
            .child(tools_row_btn(
                "tool-read-aloud",
                m.ribbon.tip_read_aloud.as_str(),
                IconName::Volume2,
                m.ribbon.tool_read_aloud.as_str(),
                design,
                Rc::clone(&actions.open_read_aloud),
            ))
            .child(tools_row_btn(
                "tool-alt-text",
                m.ribbon.tip_alt_text.as_str(),
                IconName::FileText,
                m.ribbon.tool_alt_text.as_str(),
                design,
                Rc::clone(&actions.open_alt_text),
            )),
    );

    let help_group = tools_group(
        design,
        m.ribbon.grp_help.as_str(),
        v_flex()
            .items_stretch()
            .child(tools_row_btn(
                "tool-shortcuts",
                m.ribbon.tip_shortcuts.as_str(),
                IconName::Keyboard,
                m.ribbon.tool_shortcuts.as_str(),
                design,
                Rc::clone(&actions.open_shortcuts),
            ))
            .child(tools_row_btn(
                "tool-welcome",
                m.ribbon.tip_welcome.as_str(),
                IconName::Lightbulb,
                m.ribbon.tool_welcome.as_str(),
                design,
                Rc::clone(&actions.open_welcome),
            )),
    );

    vec![
        tables,
        ribbon_divider(design),
        physics,
        ribbon_divider(design),
        import_group,
        ribbon_divider(design),
        document_group,
        ribbon_divider(design),
        a11y_group,
        ribbon_divider(design),
        help_group,
    ]
}

/// Tab 10 ribbon group wrapper matching v2.1 B.3 (`padding: 2px 8px; gap: 4px`).
fn tools_group(design: Design, caption: &'static str, content: impl IntoElement) -> AnyElement {
    v_flex()
        .id((ElementId::from("tools-ribbon-group"), caption))
        .flex_shrink_0()
        .role(Role::Group)
        .aria_label(caption)
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(2.0))
        .child(
            h_flex()
                .flex_1()
                .items_center()
                .gap(px(2.0))
                .child(content),
        )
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

/// 70x62 large Tools ribbon button with a 26x26 accent icon and 12px/14px centered caption.
fn large_tool_btn(
    id: impl Into<ElementId>,
    tooltip: impl Into<SharedString>,
    label: &'static str,
    icon: impl Into<Icon>,
    design: Design,
    on_click: ClickFn,
) -> AnyElement {
    let tooltip: SharedString = tooltip.into();
    let tip = tooltip.clone();
    v_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(tooltip)
        .w(px(70.0))
        .h(px(62.0))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .px(px(2.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
        .active(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(
            Icon::new(icon)
                .with_size(px(22.0))
                .text_color(design.accent_text),
        )
        .child(
            div()
                .w_full()
                .text_center()
                .text_size(px(12.0))
                .line_height(px(14.0))
                .text_color(design.text)
                .child(label),
        )
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}

/// 22px stacked Tools row button with 16x16 leading icon and HC-aware hover border.
fn tools_row_btn(
    id: impl Into<ElementId>,
    tooltip: impl Into<SharedString>,
    icon: IconName,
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
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(design.text)
        .whitespace_nowrap()
        .hover(move |style| style.bg(design.hover).border_color(design.hover_border()))
        .active(move |style| style.bg(design.subtle))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(Icon::new(icon).with_size(px(15.0)).text_color(design.text2))
        .child(label)
        .on_click(move |_, window, cx| on_click(window, cx))
        .into_any_element()
}
