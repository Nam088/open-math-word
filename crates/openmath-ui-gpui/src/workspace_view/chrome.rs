use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _, TitleBar, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, WindowControlArea, div, px,
};
use openmath_domain::{InsertMode, OfficeTarget};

use crate::assets::equation_mark;
use crate::design::{Design, MONO_FONT, ThemeMode};
use crate::i18n::{Messages, current_locale, fmt, toggle_locale, tr, tr_for};
use crate::preview_view::{WorkspaceChromeSnapshot, format_font_size_pt};

use super::{EquationWorkspace, OfficeProbeState, SHORTCUT_MODIFIER, StatusLevel};

impl EquationWorkspace {
    pub(super) fn render_title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let font_size_pt = match self.office_probe {
            OfficeProbeState::Ready(ctx) if ctx.running => ctx.font_size_pt,
            _ => match self.office_target {
                OfficeTarget::Word => 12.0,
                OfficeTarget::PowerPoint => 28.0,
            },
        };
        cx.set_global(WorkspaceChromeSnapshot {
            office_target: self.office_target,
            office_font_size_pt: font_size_pt,
            library_loading: self.library_loading,
        });

        let style = Design::get(cx);
        let m = tr(cx);
        let locale = current_locale(cx);
        let next_locale = locale.toggle();
        let theme_mode = style.mode;
        let next_mode = theme_mode.next();
        let theme_tooltip = fmt(
            &m.chrome.theme_tooltip_fmt,
            &[
                ("current", theme_mode.label_for(m)),
                ("next", next_mode.label_for(m)),
            ],
        );
        let lang_tooltip = fmt(
            &m.chrome.lang_switch_fmt,
            &[
                ("current", locale.native_name()),
                ("next", next_locale.native_name()),
            ],
        );
        let theme_icon = match theme_mode {
            ThemeMode::Light => Icon::new(IconName::Sun)
                .with_size(px(16.))
                .text_color(style.text2),
            ThemeMode::Dark => Icon::new(IconName::Moon)
                .with_size(px(16.))
                .text_color(style.text2),
            ThemeMode::HighContrast => Icon::new(IconName::Contrast)
                .with_size(px(16.))
                .text_color(style.accent_text),
        };
        let target_switch = style.segmented().children(
            [
                (
                    "target-word",
                    OfficeTarget::Word,
                    IconName::FileText,
                    m.common.word.as_str(),
                ),
                (
                    "target-powerpoint",
                    OfficeTarget::PowerPoint,
                    IconName::Presentation,
                    m.common.powerpoint.as_str(),
                ),
            ]
            .into_iter()
            .map(|(id, target, icon, label)| {
                let selected = target == self.office_target;
                style
                    .segment(id, selected)
                    .accessibility_label(label)
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(Icon::new(icon).with_size(px(16.)).text_color(if selected {
                                if style.is_hc {
                                    style.accent_text
                                } else {
                                    style.text
                                }
                            } else {
                                style.text2
                            }))
                            .child(div().text_size(px(13.)).child(label)),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if target != this.office_target {
                            this.office_target = target;
                            this.office_probe = OfficeProbeState::Unknown;
                            this.persist_preferences(cx);
                            this.refresh_office_status(cx);
                            cx.notify();
                        }
                    }))
            }),
        );
        let mode_switch = style.segmented().children(
            [
                (
                    "mode-inline",
                    m.common.inline_mode.as_str(),
                    InsertMode::Inline,
                ),
                (
                    "mode-display",
                    m.common.display_mode.as_str(),
                    InsertMode::Display,
                ),
            ]
            .into_iter()
            .map(|(id, label, mode)| {
                style
                    .segment(id, mode == self.insert_mode)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.insert_mode = mode;
                        cx.notify();
                    }))
            }),
        );

        let lang_button = hc_hover_wrap(
            style,
            Button::new("toggle-locale")
                .ghost()
                .with_size(px(32.))
                .h(px(32.))
                .min_w(px(36.))
                .px(px(8.))
                .rounded(px(6.))
                .text_color(if style.is_hc {
                    style.accent_text
                } else {
                    style.text2
                })
                .accessibility_label(lang_tooltip.clone())
                .tooltip(lang_tooltip)
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(locale.short_label()),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    let prev_locale = current_locale(cx);
                    let next_locale = toggle_locale(cx);
                    let prev_m = tr_for(prev_locale);
                    let next_m = tr_for(next_locale);
                    if this.status_level == StatusLevel::Ready
                        && (this.status_message.as_ref() == prev_m.status.ready.as_str()
                            || this.status_message.is_empty())
                    {
                        this.status_message = next_m.status.ready.as_str().into();
                    }
                    this.persist_preferences(cx);
                    window.refresh();
                    cx.notify();
                })),
        );

        let theme_button = hc_hover_wrap(
            style,
            Button::new("toggle-theme")
                .ghost()
                .with_size(px(32.))
                .h(px(32.))
                .w(px(32.))
                .p(px(0.))
                .rounded(px(6.))
                .text_color(if style.is_hc {
                    style.accent_text
                } else {
                    style.text2
                })
                .accessibility_label(theme_tooltip.clone())
                .tooltip(theme_tooltip)
                .child(theme_icon)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.cycle_theme(window, cx);
                })),
        );

        let sidebar_label = if self.sidebar_visible {
            m.chrome.hide_sidebar.as_str()
        } else {
            m.chrome.show_sidebar.as_str()
        };
        let sidebar_button = hc_hover_wrap(
            style,
            Button::new("toggle-sidebar")
                .ghost()
                .with_size(px(32.))
                .h(px(32.))
                .w(px(32.))
                .p(px(0.))
                .rounded(px(6.))
                .when(self.sidebar_visible && !style.is_hc, |btn| {
                    btn.bg(style.subtle)
                })
                .accessibility_label(sidebar_label)
                .tooltip(sidebar_label)
                .aria_expanded(self.sidebar_visible)
                .text_color(if self.sidebar_visible {
                    if style.is_hc {
                        style.accent_text
                    } else {
                        style.text
                    }
                } else {
                    style.text2
                })
                .child(
                    Icon::new(IconName::PanelRight)
                        .with_size(px(16.))
                        .text_color(if self.sidebar_visible {
                            if style.is_hc {
                                style.accent_text
                            } else {
                                style.text
                            }
                        } else {
                            style.text2
                        }),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.sidebar_visible = !this.sidebar_visible;
                    cx.notify();
                })),
        );

        TitleBar::new()
            .window_controls(false)
            .h(px(40.))
            // macOS keeps its native traffic lights on the left: leave TitleBar's own
            // inset for them. Windows and Linux draw our controls on the right.
            .when(!cfg!(target_os = "macos"), |bar| bar.pl(px(12.)))
            .when(!style.is_hc, |bar| bar.border_b_0())
            .when(style.is_hc, |bar| {
                bar.border_b_1().border_color(style.stroke)
            })
            .bg(style.bg)
            .child(
                h_flex()
                    .size_full()
                    .gap(px(12.))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                h_flex()
                                    .size(px(20.))
                                    .justify_center()
                                    .items_center()
                                    .child(equation_mark().size(px(18.)).text_color(style.text)),
                            )
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(m.chrome.app_title.as_str()),
                            ),
                    )
                    .child(style.separator(20.))
                    .child(target_switch)
                    .child(hc_hover_wrap(style, self.render_office_status(cx)))
                    .child(div().flex_1())
                    .child(mode_switch)
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .child(lang_button)
                            .child(theme_button)
                            .child(sidebar_button),
                    )
                    .map(|row| {
                        if cfg!(target_os = "macos") {
                            row.pr(px(8.))
                        } else {
                            row.child(window_controls(style, window, m))
                        }
                    }),
            )
    }

    fn render_office_status(&self, cx: &mut Context<Self>) -> Button {
        let style = Design::get(cx);
        let m = tr(cx);
        let host = match self.office_target {
            OfficeTarget::Word => m.common.word.as_str(),
            OfficeTarget::PowerPoint => m.common.powerpoint.as_str(),
        };
        let (dot_color, label) = if self.offline_mode {
            (
                style.warn,
                fmt(&m.chrome.status_offline_fmt, &[("host", host)]),
            )
        } else {
            match self.office_probe {
                OfficeProbeState::Ready(ctx) if ctx.running => {
                    let text = match self.office_target {
                        OfficeTarget::PowerPoint => {
                            let pt = if ctx.font_size_pt > 12.0 {
                                ctx.font_size_pt
                            } else {
                                28.0
                            };
                            let pt_str = format_font_size_pt(pt);
                            fmt(
                                &m.chrome.status_connected_ppt_fmt,
                                &[("pt", pt_str.as_str())],
                            )
                        }
                        OfficeTarget::Word => {
                            let pt_str = format_font_size_pt(ctx.font_size_pt);
                            fmt(
                                &m.chrome.status_connected_word_fmt,
                                &[("pt", pt_str.as_str())],
                            )
                        }
                    };
                    (style.success, text)
                }
                OfficeProbeState::Ready(_) | OfficeProbeState::Unknown => (
                    style.warn,
                    fmt(&m.chrome.status_disconnected_fmt, &[("host", host)]),
                ),
                OfficeProbeState::Probing => (
                    style.warn,
                    fmt(&m.chrome.status_probing_fmt, &[("host", host)]),
                ),
            }
        };

        Button::new("refresh-office-status")
            .ghost()
            .with_size(px(28.))
            .h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .tooltip(m.chrome.office_refresh_tooltip.as_str())
            .on_click(cx.listener(|this, _, _, cx| {
                this.offline_mode = false;
                this.refresh_office_status(cx);
            }))
            .child(
                h_flex()
                    .gap(px(6.))
                    .child(div().size(px(6.)).rounded_full().bg(dot_color))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(style.text2)
                            .child(label),
                    ),
            )
    }

    pub(super) fn render_status_bar(&self, cx: &Context<Self>) -> Div {
        let style = Design::get(cx);
        let m = tr(cx);
        let preview_error = self
            .preview_error
            .as_ref()
            .filter(|_| !self.preview_pending);
        let (status_icon, status_color, message) = match (self.status_level, preview_error) {
            (StatusLevel::Error, _) => (IconName::CircleAlert, style.danger, &self.status_message),
            (StatusLevel::Busy, _) => (IconName::Clock, style.warn, &self.status_message),
            (StatusLevel::Ready, Some(error)) => (IconName::CircleAlert, style.danger, error),
            (StatusLevel::Ready, None) => {
                (IconName::CircleCheck, style.success, &self.status_message)
            }
        };
        let char_count = self.editor.read(cx).value().chars().count();
        let char_count_str = char_count.to_string();
        let zoom_str = self.preview_zoom_percent.to_string();
        let ms_str = format!("{:.1}", self.preview_elapsed_micros as f64 / 1_000.);

        h_flex()
            .w_full()
            .h(px(32.))
            .flex_shrink_0()
            .border_t_1()
            .border_color(style.stroke)
            .gap(px(16.))
            .px(px(12.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(style.text2)
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(6.))
                    .child(
                        Icon::new(status_icon)
                            .with_size(px(16.))
                            .text_color(status_color),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(if self.status_level == StatusLevel::Error {
                                style.danger
                            } else {
                                style.text2
                            })
                            .child(message.clone()),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .font_family(MONO_FONT)
                    .text_color(style.text3)
                    .child(fmt(
                        &m.chrome.status_chars_fmt,
                        &[("count", char_count_str.as_str())],
                    )),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .font_family(MONO_FONT)
                    .text_color(style.text3)
                    .child(fmt(
                        &m.chrome.status_zoom_fmt,
                        &[("percent", zoom_str.as_str())],
                    )),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .font_family(MONO_FONT)
                    .text_color(style.text3)
                    .child(fmt(
                        &m.chrome.status_render_ms_fmt,
                        &[("ms", ms_str.as_str())],
                    )),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(style.keycap(SHORTCUT_MODIFIER))
                    .child(style.keycap("Enter"))
                    .child(m.chrome.status_insert_hint.as_str()),
            )
    }
}

fn hc_hover_wrap(style: Design, child: impl IntoElement) -> Div {
    let base = div().rounded(px(4.)).child(child);
    if style.is_hc {
        base.border_1()
            .border_color(style.stroke)
            .hover(move |hovered| hovered.border_color(style.hover_border()))
    } else {
        base
    }
}

fn window_controls(style: Design, window: &Window, m: &'static Messages) -> Div {
    let (zoom_icon, zoom_label) = if window.is_maximized() {
        (IconName::WindowRestore, m.chrome.win_restore.as_str())
    } else {
        (IconName::WindowMaximize, m.chrome.win_max.as_str())
    };
    h_flex()
        .h_full()
        .child(window_control(
            style,
            "win-minimize",
            WindowControlArea::Min,
            IconName::WindowMinimize,
            m.chrome.win_min.as_str(),
            |window| window.minimize_window(),
        ))
        .child(window_control(
            style,
            "win-maximize",
            WindowControlArea::Max,
            zoom_icon,
            zoom_label,
            |window| window.zoom_window(),
        ))
        .child(window_control(
            style,
            "win-close",
            WindowControlArea::Close,
            IconName::WindowClose,
            m.chrome.win_close.as_str(),
            |window| window.remove_window(),
        ))
}

fn window_control(
    style: Design,
    id: &'static str,
    area: WindowControlArea,
    icon: IconName,
    label: &'static str,
    on_click: impl Fn(&mut Window) + 'static,
) -> Div {
    div()
        .when(cfg!(target_os = "windows"), |this| {
            this.window_control_area(area)
        })
        .child(
            style
                .icon_button(id, icon, label, 40.)
                .w(px(44.))
                .rounded_none()
                .on_click(move |_, window, _| on_click(window)),
        )
}
