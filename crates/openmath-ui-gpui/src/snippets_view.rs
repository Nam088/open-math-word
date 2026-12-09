use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, Theme};
use gpui_kit::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use openmath_domain::Snippet;

use crate::text_util::truncate_chars;

/// Callback bundle for the Snippet Library sidebar panel.
pub(crate) struct SnippetHandlers<T> {
    pub(crate) on_save: fn(&mut T, &mut Window, &mut Context<T>),
    pub(crate) on_load: fn(&mut T, &str, &mut Window, &mut Context<T>),
    pub(crate) on_delete: fn(&mut T, &str, &mut Context<T>),
}

fn render_snippet_row<T: Render>(
    idx: usize,
    snippet: &Snippet,
    theme: &Theme,
    handlers: &SnippetHandlers<T>,
    cx: &Context<T>,
) -> impl IntoElement {
    let title_display = truncate_chars(&snippet.title, 26);
    let latex_preview = truncate_chars(&snippet.latex, 44);
    let latex_to_load = snippet.latex.clone();
    let id_to_delete = snippet.id.clone();
    let on_load = handlers.on_load;
    let on_delete = handlers.on_delete;

    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    Button::new(("snip-load", idx))
                        .small()
                        .ghost()
                        .label(title_display)
                        .tooltip("Nhấn để nạp công thức vào trình soạn thảo")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_load(this, &latex_to_load, window, cx);
                        })),
                )
                .child(
                    Button::new(("snip-del", idx))
                        .xsmall()
                        .ghost()
                        .icon(IconName::Delete)
                        .tooltip("Xóa mẫu này")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            on_delete(this, &id_to_delete, cx);
                        })),
                ),
        )
        .child(
            div()
                .px_2()
                .font_family(theme.mono_font_family.clone())
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(latex_preview),
        )
}

/// Renders the reusable Snippet Library sidebar (save current formula, load, and delete).
pub(crate) fn render_snippets_panel<T: Render>(
    snippets: &[Snippet],
    title_input: &Entity<InputState>,
    handlers: &SnippetHandlers<T>,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let count_label = format!("{} mẫu", snippets.len());
    let on_save = handlers.on_save;

    let list_content = if snippets.is_empty() {
        div()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .child(
                "Chưa có mẫu nào. Nhập công thức bên trái rồi bấm \"Lưu công thức hiện tại\" để tái sử dụng nhanh.",
            )
            .into_any_element()
    } else {
        div()
            .id("snippets-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .children(
                snippets
                    .iter()
                    .enumerate()
                    .map(|(idx, snippet)| render_snippet_row(idx, snippet, &theme, handlers, cx)),
            )
            .into_any_element()
    };

    div()
        .w(px(300.0))
        .flex_shrink_0()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary.opacity(0.18))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(Label::new("Thư viện mẫu công thức").text_sm())
                .child(
                    Label::new(count_label)
                        .text_xs()
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(Input::new(title_input).small().cleanable(true))
                .child(
                    Button::new("save-snippet")
                        .small()
                        .primary()
                        .icon(IconName::Plus)
                        .label("Lưu công thức hiện tại")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_save(this, window, cx);
                        })),
                ),
        )
        .child(list_content)
}
