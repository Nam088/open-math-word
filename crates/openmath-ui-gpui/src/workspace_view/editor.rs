use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::input::{Editor, GutterStyle};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, Context, Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, px, relative, transparent_black,
};

use crate::design::{Design, MATH_FONT, MONO_FONT};
use crate::i18n::tr;
use crate::preview_view::PreviewTab;

use super::{EquationWorkspace, INITIAL_LATEX};

impl EquationWorkspace {
    pub(super) fn render_editor_section(
        &self,
        visual_focused: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let style = Design::get(cx);
        style
            .card()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(self.render_editor_toolbar(visual_focused, style, cx))
            .when(!self.latex_collapsed, |panel| {
                panel
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .w_full()
                            .overflow_hidden()
                            .mt(px(4.))
                            .px(px(6.))
                            .child(
                            Editor::new(&self.editor)
                                .h(relative(1.))
                                .appearance(false)
                                .bordered(false)
                                .font_family(MONO_FONT)
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .px_0()
                                .gutter_style(
                                    GutterStyle::default()
                                        .with_gap(px(6.))
                                        .with_line_number_font_size(px(12.))
                                        .with_line_number_color(style.text3.into())
                                        .with_active_line_number_color(style.text.into()),
                                ),
                        ),
                    )
                    .when(
                        self.preview_tab == PreviewTab::Visual && !self.suggestions.is_empty(),
                        |panel| panel.child(self.render_suggestions(style, cx)),
                    )
            })
    }

    fn render_editor_toolbar(
        &self,
        visual_focused: bool,
        style: Design,
        cx: &mut Context<Self>,
    ) -> Div {
        let m = tr(cx);
        let weak = cx.entity().downgrade();
        let is_empty = self.editor.read(cx).value().trim().is_empty();
        let choices = [
            (
                "wrap-parens",
                "( )",
                m.editor.wrap_paren.as_str(),
                "\\left( ",
                " \\right)",
            ),
            (
                "wrap-brackets",
                "[ ]",
                m.editor.wrap_bracket.as_str(),
                "\\left[ ",
                " \\right]",
            ),
            (
                "wrap-bars",
                "| |",
                m.editor.wrap_abs.as_str(),
                "\\left| ",
                " \\right|",
            ),
        ];

        h_flex()
            .flex_wrap()
            .min_h(px(40.))
            .flex_shrink_0()
            .gap(px(8.))
            .px(px(12.))
            .py(px(4.))
            .child(
                style
                    .icon_button(
                        "collapse-latex",
                        if self.latex_collapsed {
                            IconName::ChevronRight
                        } else {
                            IconName::ChevronDown
                        },
                        if self.latex_collapsed {
                            m.editor.expand_latex.as_str()
                        } else {
                            m.editor.collapse_latex.as_str()
                        },
                        28.,
                    )
                    .aria_expanded(!self.latex_collapsed)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.latex_collapsed = !this.latex_collapsed;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(m.editor.title_latex.as_str()),
            )
            .when(!self.latex_collapsed, |toolbar| {
                let context_badge = match self.preview_tab {
                    PreviewTab::Graph => Some(
                        h_flex()
                            .gap(px(4.))
                            .text_color(style.text3)
                            .text_size(px(12.))
                            .child(Icon::new(IconName::RefreshCw).with_size(px(14.)))
                            .child(m.editor.sync_graph.as_str()),
                    ),
                    PreviewTab::VariationTable => Some(
                        h_flex()
                            .gap(px(4.))
                            .text_color(style.text3)
                            .text_size(px(12.))
                            .child(m.editor.sync_table.as_str()),
                    ),
                    PreviewTab::Visual | PreviewTab::Omml | PreviewTab::MathMl => {
                        if self.preview_pending {
                            Some(
                                h_flex()
                                    .gap(px(4.))
                                    .text_color(style.text3)
                                    .text_size(px(12.))
                                    .child(Icon::new(IconName::RefreshCw).with_size(px(14.)))
                                    .child(m.editor.syncing.as_str()),
                            )
                        } else if visual_focused {
                            Some(
                                h_flex()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .gap(px(6.))
                                    .rounded(px(6.))
                                    .bg(style.subtle)
                                    .when(style.is_hc, |badge| {
                                        badge.border_1().border_color(style.stroke)
                                    })
                                    .text_size(px(12.))
                                    .text_color(style.text2)
                                    .child(
                                        div()
                                            .size(px(6.))
                                            .rounded(px(3.))
                                            .bg(style.accent_text),
                                    )
                                    .child(m.editor.sync_2d_active.as_str()),
                            )
                        } else if !is_empty || !self.last_edit_was_visual {
                            Some(
                                h_flex()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .gap(px(6.))
                                    .rounded(px(6.))
                                    .bg(style.subtle)
                                    .when(style.is_hc, |badge| {
                                        badge.border_1().border_color(style.stroke)
                                    })
                                    .text_size(px(12.))
                                    .text_color(style.text2)
                                    .child(
                                        div()
                                            .size(px(6.))
                                            .rounded(px(3.))
                                            .bg(style.success),
                                    )
                                    .child(m.editor.sync_latex_active.as_str()),
                            )
                        } else {
                            Some(
                                h_flex()
                                    .h(px(24.))
                                    .px(px(8.))
                                    .rounded(px(6.))
                                    .bg(style.subtle)
                                    .when(style.is_hc, |badge| {
                                        badge.border_1().border_color(style.stroke)
                                    })
                                    .font_family(MONO_FONT)
                                    .text_size(px(12.))
                                    .text_color(style.text3)
                                    .child(m.editor.empty_code_hint.as_str()),
                            )
                        }
                    }
                };
                toolbar
                    .when_some(context_badge, |toolbar, badge| toolbar.child(badge))
                    .child(div().flex_1())
                    .child(
                        tool("jump-slot")
                            .gap(px(6.))
                            .text_color(style.text)
                            .child(
                                div()
                                    .font_family(MONO_FONT)
                                    .text_size(px(12.))
                                    // Icons take their text role's color, like every
                                    // other toolbar glyph.
                                    .text_color(style.text3)
                                    .child("{}"),
                            )
                            .child(m.editor.next_slot.as_str())
                            .child(style.keycap("Tab"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.jump_next_placeholder(window, cx)
                            })),
                    )
                    .child(style.separator(20.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(style.text2)
                            .child(m.editor.wrap_label.as_str()),
                    )
                    .child(h_flex().gap(px(2.)).children(choices.into_iter().map(
                        |(id, glyph, label, left, right)| {
                            wrap_rb_button(id, style, cx)
                                .accessibility_label(label)
                                .tooltip(label)
                                .child(
                                    div()
                                        .font_family(MONO_FONT)
                                        .text_size(px(13.))
                                        .child(glyph),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.wrap_editor_selection(left, right, window, cx);
                                }))
                        },
                    )))
            })
            .when(self.latex_collapsed, |toolbar| {
                toolbar
                    .when(is_empty, |toolbar| {
                        toolbar.child(
                            h_flex()
                                .h(px(24.))
                                .px(px(8.))
                                .rounded(px(4.))
                                .bg(style.subtle)
                                .font_family(MONO_FONT)
                                .text_size(px(12.))
                                .text_color(style.text3)
                                .child(m.editor.empty_code_hint.as_str()),
                        )
                    })
                    .child(div().flex_1())
            })
            .child(
                style
                    .icon_button(
                        "latex-more",
                        IconName::Ellipsis,
                        m.editor.more_options_tooltip.as_str(),
                        26.,
                    )
                    .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, cx| {
                        let m = tr(cx);
                        let reset = weak.clone();
                        let clear = weak.clone();
                        menu.item(
                            PopupMenuItem::new(m.editor.more_restore_sample.as_str())
                                .icon(IconName::RotateCw)
                                .on_click(move |_, window, cx| {
                                    if let Some(view) = reset.upgrade() {
                                        view.update(cx, |this, cx| {
                                            this.load_latex(INITIAL_LATEX, window, cx)
                                        });
                                    }
                                }),
                        )
                        .item(
                            PopupMenuItem::new(m.editor.more_clear.as_str())
                                .icon(IconName::Delete)
                                .on_click(move |_, window, cx| {
                                    if let Some(view) = clear.upgrade() {
                                        view.update(cx, |this, cx| this.clear_editor(window, cx));
                                    }
                                }),
                        )
                    }),
            )
    }

    fn render_suggestions(&self, style: Design, cx: &mut Context<Self>) -> Stateful<Div> {
        let m = tr(cx);
        h_flex()
            .id("latex-suggestions-scroll")
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .items_center()
            .overflow_x_scroll()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .border_t_1()
            .border_color(style.stroke)
            .child(
                div()
                    .flex_shrink_0()
                    .mr(px(2.))
                    .text_size(px(12.))
                    .text_color(style.text2)
                    .whitespace_nowrap()
                    .child(m.editor.suggestions_label.as_str()),
            )
            .children(self.suggestions.iter().enumerate().map(|(index, item)| {
                let suggestion = item.clone();
                let selected = index == 0;
                Button::new(("latex-suggestion", index))
                    .ghost()
                    .flex_shrink_0()
                    .with_size(px(28.))
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(6.))
                    .border_1()
                    .border_color(if selected {
                        style.accent_line
                    } else {
                        style.stroke2
                    })
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .text_color(if selected {
                        style.accent_text
                    } else {
                        style.text
                    })
                    .when(selected, |button| button.bg(style.accent_soft))
                    .child(div().font_family(MONO_FONT).child(item.command))
                    .child(
                        div()
                            .font_family(MATH_FONT)
                            .text_size(px(14.))
                            .child(item.preview),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_command_suggestion(&suggestion, window, cx);
                    }))
            }))
    }
}

fn tool(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .ghost()
        .with_size(px(28.))
        .h(px(28.))
        .px(px(8.))
        .rounded(px(6.))
        .text_size(px(13.))
}

fn wrap_rb_button(id: impl Into<ElementId>, style: Design, cx: &App) -> Button {
    Button::new(id)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(transparent_black())
                .foreground(style.text.into())
                .hover(style.hover.into())
                .active(style.subtle.into()),
        )
        .with_size(px(28.))
        .h(px(28.))
        .min_w(px(28.))
        .px(px(6.))
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(style.text)
}
