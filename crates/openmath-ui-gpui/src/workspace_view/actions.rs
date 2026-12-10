use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, Stateful, StatefulInteractiveElement as _, Styled as _, WeakEntity,
    Window, div, px,
};
use openmath_domain::{CopyFormat, OfficeTarget};

use crate::design::{Design, MONO_FONT};
use crate::i18n::{Locale, Messages, fmt, tr, tr_for};
use crate::palette_view::ensure_preset_preview_cache;
use crate::preview_view::PreviewTab;

use super::{EquationWorkspace, INSERT_SHORTCUT_HINT, OfficeProbeState, StatusLevel, target_label};

const WARNING_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M7.37 3.56a3 3 0 0 1 5.26 0l5.5 10A3 3 0 0 1 15.5 18h-11a3 3 0 0 1-2.63-4.44zm4.38.48a2 2 0 0 0-3.5 0l-5.5 10A2 2 0 0 0 4.5 17h11a2 2 0 0 0 1.75-2.96zM10 12.75a.75.75 0 1 1 0 1.5.75.75 0 0 1 0-1.5m0-6.25c.28 0 .5.22.5.5v4a.5.5 0 0 1-1 0V7c0-.28.22-.5.5-.5"/>
</svg>"#;

const PLUG_ICON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M17.85 2.15c.2.2.2.5 0 .7L16.2 4.52a4.04 4.04 0 0 1-.34 5.33l-.3.3-.3.31c-.42.41-1.08.41-1.5 0L9.55 6.24a1.05 1.05 0 0 1 0-1.48l.6-.61a4.04 4.04 0 0 1 5.34-.34l1.67-1.66c.2-.2.5-.2.7 0m-2.71 2.7a3.04 3.04 0 0 0-4.29 0l-.3.3c-.19.2-.19.5 0 .7l3.6 3.6c.2.19.5.19.7 0l.3-.3a3.04 3.04 0 0 0 0-4.29zm-5.79 3.8c.2.2.2.5 0 .7L7.71 11 9 12.3l1.65-1.65a.5.5 0 0 1 .7.7L9.71 13l.44.45c.59.58.59 1.52 0 2.1l-.3.3a4.04 4.04 0 0 1-5.33.34l-1.67 1.66a.5.5 0 0 1-.7-.7l1.66-1.67a4.04 4.04 0 0 1 .34-5.33l.3-.3a1.5 1.5 0 0 1 2.1 0l.45.44 1.65-1.64c.2-.2.5-.2.7 0m-4.5 6.5a3.04 3.04 0 0 0 4.3 0l.3-.3c.19-.2.19-.5 0-.7l-3.6-3.6c-.2-.19-.5-.19-.7 0l-.3.3a3.04 3.04 0 0 0 0 4.3"/>
</svg>"#;

const SPINNER_ICON: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none">
  <circle cx="8" cy="8" r="6" stroke="currentColor" stroke-opacity="0.3" stroke-width="2"/>
  <path d="M8 2a6 6 0 0 1 6 6" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
</svg>"#;

pub(crate) fn primary_insert_label_for(
    tab: PreviewTab,
    host: &str,
    m: &'static Messages,
) -> String {
    let template = match tab {
        PreviewTab::Graph => &m.actions.insert_graph_into_fmt,
        PreviewTab::VariationTable => &m.actions.insert_table_into_fmt,
        PreviewTab::Visual | PreviewTab::Omml | PreviewTab::MathMl => &m.actions.insert_into_fmt,
    };
    fmt(template, &[("host", host)])
}

#[allow(dead_code)]
pub(crate) fn primary_insert_label(tab: PreviewTab, host: &str) -> String {
    primary_insert_label_for(tab, host, tr_for(Locale::Vi))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    Svg,
    Png,
    PngTransparent,
    Pdf,
    Latex,
    MathMl,
    Omml,
}

impl ExportFormat {
    pub(crate) const fn ext(self) -> &'static str {
        match self {
            Self::Svg => "svg",
            Self::Png | Self::PngTransparent => "png",
            Self::Pdf => "pdf",
            Self::Latex => "tex",
            Self::MathMl => "mml",
            Self::Omml => "xml",
        }
    }

    pub(crate) const fn is_visual_or_vector(self) -> bool {
        matches!(
            self,
            Self::Svg | Self::Png | Self::PngTransparent | Self::Pdf
        )
    }

    pub(crate) fn short_label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Svg => m.actions.export_short_svg.as_str(),
            Self::Png => m.actions.export_short_png.as_str(),
            Self::PngTransparent => m.actions.export_short_png_transparent.as_str(),
            Self::Pdf => m.actions.export_short_pdf.as_str(),
            Self::Latex => m.actions.export_short_latex.as_str(),
            Self::MathMl => m.actions.export_short_mathml.as_str(),
            Self::Omml => m.actions.export_short_omml.as_str(),
        }
    }

    fn menu_label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Svg => m.actions.export_svg_label.as_str(),
            Self::Png => m.actions.export_png_label.as_str(),
            Self::PngTransparent => m.actions.export_png_transparent_label.as_str(),
            Self::Pdf => m.actions.export_pdf_label.as_str(),
            Self::Latex => m.actions.export_latex_label.as_str(),
            Self::MathMl => m.actions.export_mathml_label.as_str(),
            Self::Omml => m.actions.export_omml_label.as_str(),
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Svg => IconName::FileOutput,
            Self::Png => IconName::Image,
            Self::PngTransparent => IconName::FileImage,
            Self::Pdf => IconName::FileText,
            Self::Latex => IconName::Code,
            Self::MathMl | Self::Omml => IconName::CodeXml,
        }
    }
}

impl EquationWorkspace {
    pub(super) fn render_action_bar(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        ensure_preset_preview_cache(&self.services, cx);
        let style = Design::get(cx);
        let m = tr(cx);
        let host = target_label(self.office_target);
        let busy = self.status_level == StatusLevel::Busy;
        let disconnected = matches!(self.office_probe, OfficeProbeState::Ready(ctx) if !ctx.running)
            && !self.offline_mode;

        let mut container = v_flex().w_full().min_w_0().flex_shrink_0().gap(px(8.));

        if disconnected {
            container = container.child(self.render_disconnected_banner(style, host, cx));
        }

        if let Some(error) = self.export_error.as_ref() {
            container = container.child(self.render_export_error_banner(style, error.clone(), cx));
        }

        let read_label = fmt(&m.actions.read_from_fmt, &[("host", host)]);
        let bar = h_flex()
            .w_full()
            .min_w_0()
            .min_h(px(36.))
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(self.render_insert_split(cx))
            .child(self.render_copy_split(cx))
            .child(self.render_export_split(cx))
            .when_some(self.last_exported_path.clone(), |row, exported_path| {
                row.child(self.render_reveal_export_pill(style, exported_path, cx))
            })
            .when(busy, |row| {
                row.child(
                    h_flex()
                        .h(px(28.))
                        .px(px(10.))
                        .gap(px(6.))
                        .rounded(px(4.))
                        .bg(style.subtle)
                        .when(style.is_hc, |pill| {
                            pill.border_1().border_color(style.stroke)
                        })
                        .text_size(px(12.))
                        .text_color(style.text2)
                        .child(
                            Icon::default()
                                .data(SPINNER_ICON)
                                .size(px(12.))
                                .text_color(style.accent_text),
                        )
                        .child(fmt(&m.actions.sending_to_fmt, &[("host", host)])),
                )
            })
            .child(div().flex_1())
            .child(
                action_button("read-from-office", false)
                    .text_color(style.text2)
                    .accessibility_label(read_label.clone())
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .child(Icon::new(IconName::FileInput).with_size(px(18.)))
                            .when(!compact, |label| label.child(read_label)),
                    )
                    .tooltip(m.actions.read_tooltip.as_str())
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.trigger_read_from_office_or_clipboard(window, cx);
                    })),
            );

        container.child(bar)
    }

    fn render_disconnected_banner(
        &self,
        style: Design,
        host: &'static str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let m = tr(cx);
        h_flex()
            .id("office-disconnected-banner")
            .role(Role::Alert)
            .w_full()
            .items_center()
            .flex_wrap()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(style.warn_line)
            .bg(style.warn_bg)
            .text_size(px(13.))
            .text_color(style.text)
            .child(
                Icon::default()
                    .data(WARNING_ICON)
                    .size(px(16.))
                    .text_color(style.warn),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_w(px(200.))
                    .flex_wrap()
                    .gap(px(6.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(style.text)
                            .child(fmt(&m.actions.disconnected_title_fmt, &[("host", host)])),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(style.text2)
                            .child(m.actions.disconnected_desc.as_str()),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .child(
                        Button::new("office-reconnect")
                            .primary()
                            .with_size(px(28.))
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(4.))
                            .bg(style.accent)
                            .text_color(style.on_accent)
                            .text_size(px(12.))
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        Icon::default()
                                            .data(PLUG_ICON)
                                            .size(px(14.))
                                            .text_color(style.on_accent),
                                    )
                                    .child(m.actions.btn_reconnect.as_str()),
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.offline_mode = false;
                                this.refresh_office_status(cx);
                            })),
                    )
                    .child(
                        Button::new("office-work-offline")
                            .custom(secondary_banner_variant(style, cx))
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(style.stroke2)
                            .text_size(px(12.))
                            .label(m.actions.btn_work_offline.as_str())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.offline_mode = true;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_export_error_banner(
        &self,
        style: Design,
        error: gpui_kit::SharedString,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let m = tr(cx);
        let export_format = self.export_format;
        h_flex()
            .id("export-error-banner")
            .role(Role::Alert)
            .w_full()
            .items_center()
            .flex_wrap()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(style.danger_line)
            .bg(style.danger_soft)
            .text_size(px(13.))
            .text_color(style.text)
            .child(
                Icon::new(IconName::CircleAlert)
                    .with_size(px(16.))
                    .text_color(style.danger),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(200.))
                    .gap(px(2.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(style.text)
                            .child(m.actions.export_err_title.as_str()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(style.text2)
                            .child(error),
                    ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .child(
                        Button::new("export-error-retry")
                            .primary()
                            .with_size(px(28.))
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(4.))
                            .bg(style.accent)
                            .text_color(style.on_accent)
                            .text_size(px(12.))
                            .child(
                                h_flex()
                                    .gap(px(6.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        Icon::new(IconName::RotateCw)
                                            .with_size(px(14.))
                                            .text_color(style.on_accent),
                                    )
                                    .child(m.common.retry.as_str()),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.trigger_export_file(export_format, window, cx);
                            })),
                    )
                    .child(
                        Button::new("export-error-dismiss")
                            .custom(secondary_banner_variant(style, cx))
                            .h(px(28.))
                            .px(px(10.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(style.stroke2)
                            .text_size(px(12.))
                            .label(m.common.close.as_str())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_error = None;
                                cx.notify();
                            })),
                    ),
            )
    }

    pub(super) fn render_insert_notice(
        &self,
        target: OfficeTarget,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let style = Design::get(cx);
        let m = tr(cx);
        let host = target_label(target);
        let subtitle = if self.status_message.is_empty() {
            gpui_kit::SharedString::new_static(m.actions.inserted_sub.as_str())
        } else {
            self.status_message.clone()
        };

        h_flex()
            .id("office-insert-notice")
            .role(Role::Status)
            .absolute()
            .bottom(px(44.))
            .right_0()
            .items_start()
            .min_w(px(260.))
            .max_w(px(440.))
            .gap(px(10.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(6.))
            .border_1()
            .border_color(style.success_line)
            .bg(style.success_soft)
            .shadow(style.shadow8())
            .text_size(px(13.))
            .text_color(style.text)
            .child(
                div().mt(px(2.)).child(
                    Icon::new(IconName::CircleCheck)
                        .with_size(px(16.))
                        .text_color(style.success),
                ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(style.text)
                            .child(fmt(&m.actions.inserted_title_fmt, &[("host", host)])),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(style.text2)
                            .child(subtitle),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .mt(px(6.))
                            .child(
                                Button::new("insert-notice-undo")
                                    .custom(secondary_banner_variant(style, cx))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(style.stroke2)
                                    .text_size(px(12.))
                                    .child(
                                        h_flex()
                                            .gap(px(6.))
                                            .child(
                                                Icon::new(IconName::RotateCw)
                                                    .with_size(px(14.))
                                                    .text_color(style.text),
                                            )
                                            .child(m.common.undo.as_str()),
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.office_insert_notice = None;
                                        let msg = fmt(
                                            &tr(cx).actions.undo_in_host_fmt,
                                            &[("host", host)],
                                        );
                                        this.set_status(StatusLevel::Ready, msg, cx);
                                    })),
                            )
                            .child(
                                Button::new("insert-notice-next")
                                    .ghost()
                                    .with_size(px(28.))
                                    .h(px(28.))
                                    .px(px(10.))
                                    .rounded(px(4.))
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(style.accent_text)
                                    .label(m.actions.btn_insert_more.as_str())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.office_insert_notice = None;
                                        this.editor.update(cx, |state, cx| state.focus(window, cx));
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                style
                    .icon_button(
                        "dismiss-insert-notice",
                        IconName::X,
                        m.preview.dismiss_notice.as_str(),
                        28.,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.office_insert_notice = None;
                        cx.notify();
                    })),
            )
    }

    fn render_insert_split(&self, cx: &mut Context<Self>) -> Div {
        let style = Design::get(cx);
        let m = tr(cx);
        let host = target_label(self.office_target);
        let preview_tab = self.preview_tab;
        let cta_label = primary_insert_label_for(preview_tab, host, m);
        let busy = self.status_level == StatusLevel::Busy;
        let weak = cx.entity().downgrade();

        let trigger = menu_trigger(
            "insert-options",
            m.actions.insert_options_aria.as_str(),
            true,
            style,
            cx,
        )
        .disabled(busy);

        let menu = Popover::new("insert-options-popover")
            .appearance(false)
            .anchor(Anchor::BottomLeft)
            .offset(px(6.))
            .trigger(trigger)
            .content(move |_, _, cx| {
                let popover = cx.entity().downgrade();
                let style = Design::get(cx);
                let m = tr(cx);
                let insert = weak.clone();
                let update = weak.clone();
                let read = weak.clone();
                let clipboard = weak.clone();
                let normalize = weak.clone();
                let p_insert = popover.clone();
                let p_update = popover.clone();
                let p_read = popover.clone();
                let p_clipboard = popover.clone();
                let p_normalize = popover;
                let primary_label = primary_insert_label_for(preview_tab, host, m);
                let read_office_label = fmt(&m.actions.menu_read_office_fmt, &[("host", host)]);
                let read_clipboard_aria = format!(
                    "{} {}",
                    m.actions.menu_read_clipboard, m.actions.menu_read_clipboard_hint
                );

                action_menu_container("insert-options-menu", 370., style)
                    .aria_label(m.actions.insert_options_aria.as_str())
                    .child(
                        action_menu_item("insert-menu-primary", style, true, cx)
                            .accessibility_label(primary_label.clone())
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        Icon::new(IconName::ArrowRightToLine)
                                            .with_size(px(16.))
                                            .text_color(style.accent_text),
                                    )
                                    .child(div().flex_1().min_w_0().truncate().child(primary_label))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(12.))
                                            .text_color(style.text3)
                                            .child(INSERT_SHORTCUT_HINT),
                                    ),
                            )
                            .on_click(move |_, window, cx| {
                                dismiss_popover(&p_insert, window, cx);
                                if let Some(view) = insert.upgrade() {
                                    view.update(cx, Self::trigger_primary_insert);
                                }
                            }),
                    )
                    .child(
                        action_menu_item("insert-menu-update", style, false, cx)
                            .accessibility_label(m.actions.menu_update_selected.as_str())
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        Icon::new(IconName::RotateCw)
                                            .with_size(px(16.))
                                            .text_color(style.text),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(m.actions.menu_update_selected.as_str()),
                                    ),
                            )
                            .on_click(move |_, window, cx| {
                                dismiss_popover(&p_update, window, cx);
                                if let Some(view) = update.upgrade() {
                                    view.update(cx, Self::trigger_office_update);
                                }
                            }),
                    )
                    .child(menu_separator(style))
                    .child(
                        action_menu_item("insert-menu-read-office", style, false, cx)
                            .accessibility_label(read_office_label.clone())
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        Icon::new(IconName::FileInput)
                                            .with_size(px(16.))
                                            .text_color(style.text),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .child(read_office_label),
                                    ),
                            )
                            .on_click(move |_, window, cx| {
                                dismiss_popover(&p_read, window, cx);
                                if let Some(view) = read.upgrade() {
                                    view.update(cx, |this, cx| {
                                        this.read_from_office(window, cx);
                                    });
                                }
                            }),
                    )
                    .child(
                        action_menu_item("insert-menu-read-clipboard", style, false, cx)
                            .accessibility_label(read_clipboard_aria)
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        Icon::new(IconName::ClipboardPaste)
                                            .with_size(px(16.))
                                            .text_color(style.text),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .gap(px(4.))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .child(m.actions.menu_read_clipboard.as_str()),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_color(style.text3)
                                                    .child(
                                                        m.actions.menu_read_clipboard_hint.as_str(),
                                                    ),
                                            ),
                                    ),
                            )
                            .on_click(move |_, window, cx| {
                                dismiss_popover(&p_clipboard, window, cx);
                                if let Some(view) = clipboard.upgrade() {
                                    view.update(cx, |this, cx| {
                                        this.read_from_clipboard(window, cx);
                                    });
                                }
                            }),
                    )
                    .child(menu_separator(style))
                    .child(
                        action_menu_item("insert-menu-vni", style, false, cx)
                            .h(px(44.))
                            .accessibility_label(m.actions.menu_vni_aria.as_str())
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        Icon::new(IconName::Languages)
                                            .with_size(px(16.))
                                            .text_color(style.text),
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .line_height(px(16.))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(13.))
                                                    .text_color(style.text)
                                                    .child(m.actions.menu_vni_title.as_str()),
                                            )
                                            .child(
                                                div()
                                                    .truncate()
                                                    .font_family(MONO_FONT)
                                                    .text_size(px(12.))
                                                    .text_color(style.text3)
                                                    .child(m.actions.menu_vni_sub.as_str()),
                                            ),
                                    ),
                            )
                            .on_click(move |_, window, cx| {
                                dismiss_popover(&p_normalize, window, cx);
                                if let Some(view) = normalize.upgrade() {
                                    view.update(cx, |this, cx| {
                                        this.normalize_vni_in_editor(window, cx);
                                    });
                                }
                            }),
                    )
            });

        let primary_content = if busy {
            h_flex()
                .gap(px(8.))
                .text_size(px(13.))
                .child(
                    Icon::default()
                        .data(SPINNER_ICON)
                        .size(px(14.))
                        .text_color(style.on_accent),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(m.actions.inserting_busy.as_str()),
                )
        } else {
            action_label(
                IconName::ArrowRightToLine,
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(cta_label.clone()),
            )
        };

        split(
            style,
            true,
            action_button("insert-office", true)
                .disabled(busy)
                .when(busy, |btn| btn.opacity(0.72))
                .pl(px(12.))
                .pr(px(14.))
                .accessibility_label(cta_label.clone())
                .tooltip(format!("{cta_label} ({INSERT_SHORTCUT_HINT})"))
                .child(primary_content)
                .on_click(cx.listener(|this, _, _, cx| this.trigger_primary_insert(cx))),
            menu,
        )
    }

    fn render_copy_split(&self, cx: &mut Context<Self>) -> Div {
        let style = Design::get(cx);
        let m = tr(cx);
        let format = self.copy_format;
        let weak = cx.entity().downgrade();

        let trigger = menu_trigger(
            "copy-options",
            m.actions.copy_options_aria.as_str(),
            false,
            style,
            cx,
        );
        let menu = Popover::new("copy-options-popover")
            .appearance(false)
            .anchor(Anchor::BottomLeft)
            .offset(px(6.))
            .trigger(trigger)
            .content(move |_, _, cx| {
                let popover = cx.entity().downgrade();
                let style = Design::get(cx);
                let m = tr(cx);
                let choices = [
                    CopyFormat::Omml,
                    CopyFormat::MathMl,
                    CopyFormat::Svg,
                    CopyFormat::Latex,
                ];
                action_menu_container("copy-options-menu", 250., style)
                    .aria_label(m.actions.copy_options_aria.as_str())
                    .children(choices.into_iter().enumerate().map(|(index, choice)| {
                        let weak = weak.clone();
                        let popover = popover.clone();
                        let checked = choice == format;
                        let label = copy_label(choice);
                        action_menu_item(("copy-format", index), style, false, cx)
                            .accessibility_label(label)
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(if checked {
                                        Icon::new(IconName::Check)
                                            .with_size(px(16.))
                                            .text_color(style.accent_text)
                                            .into_any_element()
                                    } else {
                                        div().w(px(16.)).flex_shrink_0().into_any_element()
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .font_weight(if checked {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .child(label),
                                    ),
                            )
                            .on_click(move |_, window, cx| {
                                dismiss_popover(&popover, window, cx);
                                if let Some(view) = weak.upgrade() {
                                    view.update(cx, |this, cx| {
                                        this.copy_format = choice;
                                        this.trigger_copy(choice, cx);
                                    });
                                }
                            })
                    }))
            });

        split(
            style,
            false,
            action_button("copy-equation", false)
                .pl(px(10.))
                .pr(px(12.))
                .accessibility_label(fmt(
                    &m.actions.copy_format_aria_fmt,
                    &[("format", copy_label(format))],
                ))
                .child(action_label(
                    IconName::Copy,
                    label_with_detail(m.actions.copy_prefix.as_str(), copy_label(format), style),
                ))
                .on_click(cx.listener(move |this, _, _, cx| this.trigger_copy(format, cx))),
            menu,
        )
    }

    fn render_reveal_export_pill(
        &self,
        style: Design,
        exported_path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) -> Div {
        let m = tr(cx);
        let file_name = exported_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("export")
            .to_string();
        let reveal_tip: gpui_kit::SharedString = fmt(
            &m.actions.reveal_folder_tooltip_fmt,
            &[("file", &file_name)],
        )
        .into();
        let reveal_target = exported_path;

        h_flex()
            .h(px(28.))
            .flex_shrink_0()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(style.stroke)
            .bg(style.subtle)
            .overflow_hidden()
            .child(
                h_flex()
                    .id("export-reveal-folder")
                    .role(Role::Button)
                    .aria_label(reveal_tip.clone())
                    .h_full()
                    .px(px(8.))
                    .gap(px(5.))
                    .items_center()
                    .text_size(px(12.))
                    .text_color(style.accent_text)
                    .cursor_pointer()
                    .hover(move |s| s.bg(style.hover))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(reveal_tip.clone())
                            .build(window, cx)
                    })
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.reveal_path(&reveal_target);
                    }))
                    .child(Icon::new(IconName::FolderOpen).with_size(px(14.)))
                    .child(m.actions.btn_reveal_folder.as_str()),
            )
            .child(div().w(px(1.)).h_full().bg(style.stroke))
            .child(
                h_flex()
                    .id("export-reveal-dismiss")
                    .role(Role::Button)
                    .aria_label(m.actions.dismiss_export_notice.as_str())
                    .w(px(22.))
                    .h_full()
                    .items_center()
                    .justify_center()
                    .text_color(style.text3)
                    .cursor_pointer()
                    .hover(move |s| s.bg(style.hover).text_color(style.text))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.last_exported_path = None;
                        cx.notify();
                    }))
                    .child(Icon::new(IconName::X).with_size(px(12.))),
            )
    }

    fn render_export_split(&self, cx: &mut Context<Self>) -> Div {
        let style = Design::get(cx);
        let m = tr(cx);
        let format = self.export_format;
        let short_label = format.short_label(m);
        let weak = cx.entity().downgrade();

        let trigger = menu_trigger(
            "export-options",
            m.actions.export_options_aria.as_str(),
            false,
            style,
            cx,
        );
        let menu = Popover::new("export-options-popover")
            .appearance(false)
            .anchor(Anchor::BottomLeft)
            .offset(px(6.))
            .trigger(trigger)
            .content(move |_, _, cx| {
                let popover = cx.entity().downgrade();
                let style = Design::get(cx);
                let m = tr(cx);
                let visual_choices = [
                    ExportFormat::Svg,
                    ExportFormat::Png,
                    ExportFormat::PngTransparent,
                    ExportFormat::Pdf,
                ];
                let source_choices = [
                    ExportFormat::Latex,
                    ExportFormat::MathMl,
                    ExportFormat::Omml,
                ];

                let render_item = |index: usize, choice: ExportFormat| {
                    let weak = weak.clone();
                    let popover = popover.clone();
                    let label = choice.menu_label(m);
                    let ext = format!(".{}", choice.ext());
                    let checked = choice == format;
                    action_menu_item(("export-format", index), style, checked, cx)
                        .accessibility_label(label)
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .gap(px(10.))
                                .child(Icon::new(choice.icon()).with_size(px(16.)).text_color(
                                    if checked {
                                        style.accent_text
                                    } else {
                                        style.text
                                    },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(if checked {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_family(MONO_FONT)
                                        .text_size(px(11.5))
                                        .text_color(style.text3)
                                        .child(ext),
                                ),
                        )
                        .on_click(move |_, window, cx: &mut App| {
                            dismiss_popover(&popover, window, cx);
                            if let Some(view) = weak.upgrade() {
                                view.update(cx, |this, cx| {
                                    this.export_format = choice;
                                    this.trigger_export_file(choice, window, cx);
                                });
                            }
                        })
                };

                action_menu_container("export-options-menu", 270., style)
                    .aria_label(m.actions.export_options_aria.as_str())
                    .child(menu_group_label(
                        m.actions.export_group_visual.as_str(),
                        style,
                    ))
                    .children(
                        visual_choices
                            .into_iter()
                            .enumerate()
                            .map(|(i, c)| render_item(i, c)),
                    )
                    .child(menu_separator(style))
                    .child(menu_group_label(
                        m.actions.export_group_source.as_str(),
                        style,
                    ))
                    .children(
                        source_choices
                            .into_iter()
                            .enumerate()
                            .map(|(i, c)| render_item(visual_choices.len() + i, c)),
                    )
            });

        split(
            style,
            false,
            action_button("export-equation", false)
                .pl(px(10.))
                .pr(px(12.))
                .accessibility_label(fmt(
                    &m.actions.export_format_aria_fmt,
                    &[("format", short_label)],
                ))
                .child(action_label(
                    IconName::ArrowRightToLine,
                    label_with_detail(m.actions.export_prefix.as_str(), short_label, style),
                ))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.trigger_export_file(format, window, cx);
                })),
            menu,
        )
    }
}

fn menu_group_label(label: &'static str, style: Design) -> Div {
    div()
        .flex_shrink_0()
        .px(px(10.))
        .pt(px(4.))
        .pb(px(2.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(style.text3)
        .child(label)
}

fn dismiss_popover(popover: &WeakEntity<PopoverState>, window: &mut Window, cx: &mut App) {
    if let Some(popover) = popover.upgrade() {
        popover.update(cx, |state, cx| state.dismiss(window, cx));
    }
}

fn action_menu_container(id: &'static str, width: f32, style: Design) -> Stateful<Div> {
    v_flex()
        .id(id)
        .w(px(width))
        .max_w(px(width))
        .max_h(px(340.))
        .overflow_y_scroll()
        .p(px(4.))
        .rounded(px(8.))
        .border_1()
        .border_color(style.stroke)
        .bg(style.surface)
        .shadow(style.shadow16())
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(style.text)
        .role(Role::Menu)
}

fn secondary_banner_variant(style: Design, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(style.surface.into())
        .foreground(style.text.into())
        .hover(style.hover.into())
        .active(style.subtle.into())
}

fn action_menu_item(
    id: impl Into<ElementId>,
    style: Design,
    highlighted: bool,
    cx: &App,
) -> Button {
    let mut variant = ButtonCustomVariant::new(cx)
        .foreground(style.text.into())
        .hover(style.hover.into())
        .active(style.subtle.into());
    if highlighted {
        variant = variant
            .color(style.accent_soft.into())
            .hover(style.accent_soft.into());
    }
    Button::new(id)
        .custom(variant)
        .role(Role::MenuItem)
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .h(px(32.))
        .px(px(10.))
        .rounded(px(4.))
        .when(highlighted && style.is_hc, |btn| {
            btn.border_1().border_color(style.accent_line)
        })
        .text_size(px(13.))
        .text_color(style.text)
}

fn menu_separator(style: Design) -> Div {
    div()
        .flex_shrink_0()
        .w_full()
        .h(px(1.))
        .my(px(4.))
        .bg(style.stroke)
}

fn copy_label(format: CopyFormat) -> &'static str {
    match format {
        CopyFormat::Omml => "OMML",
        CopyFormat::MathMl => "MathML",
        CopyFormat::Svg => "SVG",
        CopyFormat::Latex => "LaTeX",
    }
}

fn label_with_detail(label: &'static str, detail: &'static str, style: Design) -> Div {
    h_flex()
        .gap(px(4.))
        .child(label)
        .child(div().text_color(style.text2).child(detail))
}

fn action_label(icon: IconName, label: impl IntoElement) -> Div {
    h_flex()
        .gap(px(8.))
        .text_size(px(13.))
        .child(Icon::new(icon).with_size(px(18.)))
        .child(label)
}

fn action_button(id: impl Into<ElementId>, primary: bool) -> Button {
    Button::new(id)
        .when(primary, ButtonVariants::primary)
        .when(!primary, ButtonVariants::ghost)
        .with_size(px(if primary { 36. } else { 34. }))
        .h(px(if primary { 36. } else { 34. }))
        .px(px(10.))
        .gap(px(8.))
        .text_size(px(13.))
}

fn menu_trigger(
    id: &'static str,
    label: &'static str,
    primary: bool,
    style: Design,
    cx: &App,
) -> Button {
    let variant = if primary {
        ButtonCustomVariant::new(cx)
            .color(style.accent.into())
            .foreground(style.on_accent.into())
            .hover(cx.theme().button_primary_hover)
            .active(style.accent_pressed.into())
    } else {
        ButtonCustomVariant::new(cx)
            .foreground(style.text.into())
            .hover(style.hover.into())
            .active(style.hover.into())
    };
    Button::new(id)
        .custom(variant)
        .with_size(px(if primary { 36. } else { 34. }))
        .h(px(if primary { 36. } else { 34. }))
        .w(px(if primary { 32. } else { 30. }))
        .p_0()
        .rounded_tl(px(0.))
        .rounded_bl(px(0.))
        .rounded_tr(px(4.))
        .rounded_br(px(4.))
        .child(Icon::new(IconName::ChevronDown).with_size(px(14.)))
        .accessibility_label(label)
}

fn split(style: Design, primary: bool, action: Button, menu: impl IntoElement) -> Div {
    let divider_color: Hsla = if primary {
        Hsla::from(style.on_accent).opacity(if style.is_hc { 1.0 } else { 0.35 })
    } else {
        style.stroke2.into()
    };
    h_flex()
        .h(px(36.))
        .rounded(px(4.))
        .when(primary, |split| {
            split
                .bg(style.accent)
                .when(style.is_hc, |s| s.border_1().border_color(style.stroke))
                .when(!style.is_hc, |s| s.shadow(vec![style.drop_shadow(2., 4.)]))
        })
        .when(!primary, |split| {
            split
                .bg(style.surface)
                .border_1()
                .border_color(style.stroke2)
        })
        .child(action.rounded_tr(px(0.)).rounded_br(px(0.)))
        .child(div().w(px(1.)).h_full().bg(divider_color))
        .child(menu)
}

#[cfg(test)]
mod tests {
    use crate::i18n::{Locale, tr_for};
    use crate::preview_view::PreviewTab;

    use super::{primary_insert_label, primary_insert_label_for};

    #[test]
    fn primary_insert_label_tracks_view_mode_and_host() {
        assert_eq!(
            primary_insert_label(PreviewTab::Visual, "Word"),
            "Chèn vào Word"
        );
        assert_eq!(
            primary_insert_label(PreviewTab::Visual, "PowerPoint"),
            "Chèn vào PowerPoint"
        );
        assert_eq!(
            primary_insert_label(PreviewTab::Graph, "Word"),
            "Chèn đồ thị vào Word"
        );
        assert_eq!(
            primary_insert_label(PreviewTab::Graph, "PowerPoint"),
            "Chèn đồ thị vào PowerPoint"
        );
        assert_eq!(
            primary_insert_label(PreviewTab::VariationTable, "Word"),
            "Chèn bảng vào Word"
        );
        assert_eq!(
            primary_insert_label(PreviewTab::VariationTable, "PowerPoint"),
            "Chèn bảng vào PowerPoint"
        );

        let en = tr_for(Locale::En);
        assert_eq!(
            primary_insert_label_for(PreviewTab::Visual, "Word", en),
            "Insert into Word"
        );
        assert_eq!(
            primary_insert_label_for(PreviewTab::Graph, "PowerPoint", en),
            "Insert graph into PowerPoint"
        );
        assert_eq!(
            primary_insert_label_for(PreviewTab::VariationTable, "Word", en),
            "Insert table into Word"
        );
    }

    #[test]
    fn export_format_extensions_and_i18n_labels_match_spec() {
        use super::ExportFormat;

        let cases = [
            (ExportFormat::Svg, "svg", true),
            (ExportFormat::Png, "png", true),
            (ExportFormat::PngTransparent, "png", true),
            (ExportFormat::Pdf, "pdf", true),
            (ExportFormat::Latex, "tex", false),
            (ExportFormat::MathMl, "mml", false),
            (ExportFormat::Omml, "xml", false),
        ];

        let vi = tr_for(Locale::Vi);
        let en = tr_for(Locale::En);
        for (fmt, expected_ext, expected_visual) in cases {
            assert_eq!(fmt.ext(), expected_ext);
            assert_eq!(fmt.is_visual_or_vector(), expected_visual);
            assert!(!fmt.short_label(vi).is_empty());
            assert!(!fmt.short_label(en).is_empty());
            assert!(!fmt.menu_label(vi).is_empty());
            assert!(!fmt.menu_label(en).is_empty());
        }
        assert_eq!(
            ExportFormat::PngTransparent.menu_label(vi),
            "PNG nền trong suốt"
        );
        assert_eq!(ExportFormat::Pdf.menu_label(vi), "PDF in ấn");
        assert_eq!(ExportFormat::Latex.menu_label(vi), "Mã LaTeX");
        assert_eq!(ExportFormat::MathMl.menu_label(vi), "Mã MathML");
        assert_eq!(ExportFormat::Omml.menu_label(vi), "Mã OMML XML");
    }
}
