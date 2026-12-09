use gpui_kit::component::label::Label;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, Theme};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

/// Active tab displayed in the Live Preview panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewTab {
    Visual,
    Omml,
    MathMl,
}

impl PreviewTab {
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Visual => 0,
            Self::Omml => 1,
            Self::MathMl => 2,
        }
    }

    pub(crate) const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Omml,
            2 => Self::MathMl,
            _ => Self::Visual,
        }
    }
}

/// Snapshot of live conversion outputs rendered by [`render_preview_panel`].
pub(crate) struct PreviewData<'a> {
    pub(crate) active_tab: PreviewTab,
    pub(crate) unicode_math: &'a SharedString,
    pub(crate) omml: &'a SharedString,
    pub(crate) mathml: &'a SharedString,
    pub(crate) elapsed_micros: u64,
}

fn non_empty_or_dash(text: &SharedString) -> SharedString {
    if text.is_empty() {
        SharedString::new_static("—")
    } else {
        text.clone()
    }
}

fn render_visual_preview(unicode_math: &SharedString) -> AnyElement {
    div()
        .min_h(px(64.0))
        .flex()
        .items_center()
        .justify_center()
        .p_2()
        .text_xl()
        .child(non_empty_or_dash(unicode_math))
        .into_any_element()
}

fn render_code_preview(raw_markup: &SharedString, theme: &Theme) -> AnyElement {
    div()
        .id("preview-code-scroll")
        .min_h(px(64.0))
        .max_h(px(148.0))
        .overflow_y_scroll()
        .p_2()
        .rounded_md()
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted.opacity(0.45))
        .font_family(theme.mono_font_family.clone())
        .text_xs()
        .text_color(theme.foreground)
        .child(non_empty_or_dash(raw_markup))
        .into_any_element()
}

/// Renders the Live Preview panel with Visual / `OMML` XML / `MathML` Core tabs and latency readout.
pub(crate) fn render_preview_panel<T: Render>(
    data: &PreviewData<'_>,
    on_select_tab: impl Fn(&mut T, PreviewTab, &mut Window, &mut Context<T>) + Copy + 'static,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let latency_label = format!("{} µs", data.elapsed_micros);

    let body = match data.active_tab {
        PreviewTab::Visual => render_visual_preview(data.unicode_math),
        PreviewTab::Omml => render_code_preview(data.omml, &theme),
        PreviewTab::MathMl => render_code_preview(data.mathml, &theme),
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary.opacity(0.2))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    TabBar::new("preview-tabs")
                        .segmented()
                        .small()
                        .selected_index(data.active_tab.index())
                        .child(Tab::new().label("Xem trước"))
                        .child(Tab::new().label("OMML XML"))
                        .child(Tab::new().label("MathML"))
                        .on_click(cx.listener(move |this, ix: &usize, window, cx| {
                            on_select_tab(this, PreviewTab::from_index(*ix), window, cx);
                        })),
                )
                .child(
                    Label::new(latency_label)
                        .text_xs()
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(body)
}
