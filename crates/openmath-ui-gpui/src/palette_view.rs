use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::{
    Context, ElementId, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
};
use openmath_app::symbols_for_category;
use openmath_domain::SymbolCategory;

const CATEGORIES: [SymbolCategory; 6] = [
    SymbolCategory::Basic,
    SymbolCategory::Calculus,
    SymbolCategory::Matrices,
    SymbolCategory::Greek,
    SymbolCategory::Relations,
    SymbolCategory::Chemistry,
];

/// Renders category tabs and clickable template buttons for the Symbol Palette.
pub(crate) fn render_symbol_palette<T: Render>(
    active: SymbolCategory,
    on_select_category: impl Fn(&mut T, SymbolCategory, &mut Window, &mut Context<T>) + Copy + 'static,
    on_insert_template: impl Fn(&mut T, &'static str, &mut Window, &mut Context<T>) + Copy + 'static,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let theme = cx.theme();
    let symbols = symbols_for_category(active);

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary.opacity(0.25))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .children(CATEGORIES.into_iter().map(|cat| {
                    let is_active = cat == active;
                    let btn = Button::new(("cat", cat as usize))
                        .small()
                        .label(cat.label())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_select_category(this, cat, window, cx);
                        }));
                    if is_active {
                        btn.primary()
                    } else {
                        btn.ghost()
                    }
                })),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_1()
                .children(symbols.into_iter().map(|item| {
                    let template = item.template;
                    Button::new((ElementId::from("sym"), item.id))
                        .small()
                        .outline()
                        .label(item.display)
                        .tooltip(item.tooltip)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_insert_template(this, template, window, cx);
                        }))
                })),
        )
}
