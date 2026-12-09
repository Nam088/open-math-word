use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _, Theme, ThemeMode,
};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    px,
};
use openmath_app::AppServices;
use openmath_domain::{
    CopyFormat, HistoryEntry, InsertMode, OfficeTarget, Snippet, SymbolCategory,
};

use crate::palette_view::render_symbol_palette;
use crate::preview_view::{PreviewData, PreviewTab, render_preview_panel};
use crate::snippets_view::{SnippetHandlers, render_snippets_panel};
use crate::text_util::{auto_snippet_title, truncate_chars};

const INITIAL_LATEX: &str = "\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}";
const HISTORY_LIMIT: usize = 8;

const INSERT_SHORTCUT_HINT: &str = if cfg!(target_os = "macos") {
    "⌘+Enter"
} else {
    "Ctrl+Enter"
};

const fn target_label(target: OfficeTarget) -> &'static str {
    match target {
        OfficeTarget::Word => "Word",
        OfficeTarget::PowerPoint => "PowerPoint",
    }
}

/// Main `GPUI` window view for composing equations and sending them to Microsoft Word or `PowerPoint`.
pub(crate) struct EquationWorkspace {
    services: Arc<AppServices>,
    editor: Entity<TextareaState>,
    snippet_title_input: Entity<InputState>,
    active_category: SymbolCategory,
    office_target: OfficeTarget,
    insert_mode: InsertMode,
    preview_tab: PreviewTab,
    preview_unicode: SharedString,
    preview_omml: SharedString,
    preview_mathml: SharedString,
    preview_elapsed_micros: u64,
    status_message: SharedString,
    status_is_error: bool,
    busy_inserting: bool,
    recent_history: Vec<HistoryEntry>,
    snippets: Vec<Snippet>,
    render_generation: Arc<AtomicU64>,
    _subscriptions: Vec<Subscription>,
}

impl EquationWorkspace {
    pub(crate) fn new(
        services: Arc<AppServices>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(
                    "Nhập LaTeX tại đây (ví dụ: \\frac{a}{b}, \\int_0^1 x^2 dx, \\text{tiếng Việt})...",
                )
                .default_value(INITIAL_LATEX)
        });

        let snippet_title_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Tên mẫu (để trống để tự đặt)..."));

        let editor_sub = cx.subscribe_in(&editor, window, |this, _, event, _, cx| match event {
            InputEvent::Change => this.refresh_preview(cx),
            InputEvent::PressEnter {
                secondary: true, ..
            } => this.trigger_office_insert(cx),
            InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
        });

        let snippet_sub = cx.subscribe_in(
            &snippet_title_input,
            window,
            |this, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.save_current_snippet(window, cx);
                }
            },
        );

        let recent_history = services
            .list_recent_history(HISTORY_LIMIT)
            .unwrap_or_default();
        let snippets = services.list_snippets().unwrap_or_default();

        let mut workspace = Self {
            services,
            editor,
            snippet_title_input,
            active_category: SymbolCategory::Basic,
            office_target: OfficeTarget::Word,
            insert_mode: InsertMode::Inline,
            preview_tab: PreviewTab::Visual,
            preview_unicode: SharedString::default(),
            preview_omml: SharedString::default(),
            preview_mathml: SharedString::default(),
            preview_elapsed_micros: 0,
            status_message: format!(
                "Sẵn sàng · Nhập công thức rồi nhấn {INSERT_SHORTCUT_HINT} hoặc bấm \"Chèn vào Word\""
            )
            .into(),
            status_is_error: false,
            busy_inserting: false,
            recent_history,
            snippets,
            render_generation: Arc::new(AtomicU64::new(0)),
            _subscriptions: vec![editor_sub, snippet_sub],
        };
        workspace.refresh_preview(cx);
        workspace
    }

    fn current_latex(&self, cx: &Context<Self>) -> String {
        self.editor.read(cx).value().to_string()
    }

    fn refresh_preview(&mut self, cx: &mut Context<Self>) {
        let raw = self.current_latex(cx);
        let gen_id = self.render_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_ref = self.render_generation.clone();
        let services = self.services.clone();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { services.build_live_preview(&raw) })
                .await;

            if gen_ref.load(Ordering::SeqCst) != gen_id {
                return;
            }

            let _ = this.update(cx, |view, cx| {
                match result {
                    Ok(preview) => {
                        view.preview_unicode = preview.unicode_math.into();
                        view.preview_omml = preview.omath_fragment.into();
                        view.preview_mathml = preview.mathml.into();
                        view.preview_elapsed_micros = preview.elapsed_micros;
                        if view.status_is_error {
                            view.status_message = "Cú pháp hợp lệ".into();
                            view.status_is_error = false;
                        }
                    }
                    Err(err) => {
                        view.preview_unicode = "—".into();
                        view.preview_omml = SharedString::default();
                        view.preview_mathml = SharedString::default();
                        view.preview_elapsed_micros = 0;
                        view.status_message = err.to_string().into();
                        view.status_is_error = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn insert_template(
        &mut self,
        template: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor.update(cx, |state, cx| {
            state.insert(template, window, cx);
            state.focus(window, cx);
        });
        self.refresh_preview(cx);
    }

    fn load_latex(&mut self, latex: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.editor.update(cx, |state, cx| {
            state.set_value(latex, window, cx);
            state.focus(window, cx);
        });
        self.refresh_preview(cx);
    }

    fn clear_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_latex("", window, cx);
        self.status_is_error = false;
        self.status_message = "Đã xóa nội dung trình soạn thảo".into();
        cx.notify();
    }

    fn trigger_office_insert(&mut self, cx: &mut Context<Self>) {
        if self.busy_inserting {
            return;
        }
        let raw = self.current_latex(cx);
        let target = self.office_target;
        let mode = self.insert_mode;
        let host = target_label(target);
        let services = self.services.clone();

        self.busy_inserting = true;
        self.status_is_error = false;
        self.status_message = format!("Đang chèn công thức OMML vào Microsoft {host}...").into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { services.insert_into_office(&raw, target, mode) })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.busy_inserting = false;
                match outcome {
                    Ok(info) => {
                        view.status_is_error = false;
                        view.status_message = format!(
                            "Đã chèn vào {host} (cỡ chữ {}pt · {}ms)",
                            info.font_size_pt, info.elapsed_ms
                        )
                        .into();
                        view.recent_history = view
                            .services
                            .list_recent_history(HISTORY_LIMIT)
                            .unwrap_or_default();
                    }
                    Err(err) => {
                        view.status_is_error = true;
                        view.status_message = err.to_string().into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_copy(&mut self, format: CopyFormat, cx: &mut Context<Self>) {
        let raw = self.current_latex(cx);
        let mode = self.insert_mode;
        match self.services.copy_to_clipboard(&raw, format, mode) {
            Ok(_) => {
                let label = match format {
                    CopyFormat::Latex => "LaTeX",
                    CopyFormat::MathMl => "MathML",
                    CopyFormat::Omml => "OMML XML",
                };
                self.status_is_error = false;
                self.status_message = format!("Đã copy {label} vào Clipboard").into();
            }
            Err(err) => {
                self.status_is_error = true;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    fn save_current_snippet(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.current_latex(cx);
        let typed_title = self.snippet_title_input.read(cx).value().to_string();
        let effective_title = if typed_title.trim().is_empty() {
            auto_snippet_title(&raw)
        } else {
            typed_title
        };

        match self.services.save_snippet(&effective_title, &raw) {
            Ok(saved) => {
                self.snippet_title_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.snippets = self.services.list_snippets().unwrap_or_default();
                self.status_is_error = false;
                self.status_message = format!("Đã lưu mẫu \"{}\"", saved.title).into();
            }
            Err(err) => {
                self.status_is_error = true;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    fn delete_snippet_by_id(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.services.delete_snippet(id) {
            Ok(()) => {
                self.snippets = self.services.list_snippets().unwrap_or_default();
                self.status_is_error = false;
                self.status_message = "Đã xóa mẫu công thức".into();
            }
            Err(err) => {
                self.status_is_error = true;
                self.status_message = err.to_string().into();
            }
        }
        cx.notify();
    }

    fn toggle_theme(window: &mut Window, cx: &mut Context<Self>) {
        let next_mode = if cx.theme().is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Theme::change(next_mode, Some(window), cx);
        cx.notify();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let is_dark = theme.is_dark();

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(Label::new("OpenMathWord — Trình soạn thảo công thức").text_lg())
                    .child(
                        Label::new(
                            "100% Pure Rust + GPUI Kit · Chèn Native Equation (OMML) vào Word & PowerPoint",
                        )
                        .text_xs()
                        .text_color(theme.muted_foreground),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(self.render_target_selector(cx))
                    .child(self.render_mode_selector(cx))
                    .child(
                        Button::new("toggle-theme")
                            .small()
                            .outline()
                            .icon(if is_dark {
                                IconName::Sun
                            } else {
                                IconName::Moon
                            })
                            .tooltip(if is_dark {
                                "Chuyển sang giao diện Sáng"
                            } else {
                                "Chuyển sang giao diện Tối"
                            })
                            .on_click(cx.listener(|_, _, window, cx| {
                                Self::toggle_theme(window, cx);
                            })),
                    ),
            )
    }

    fn render_target_selector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_1()
            .child({
                let btn = Button::new("target-word")
                    .small()
                    .label("Word")
                    .tooltip("Chèn công thức vào Microsoft Word")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.office_target = OfficeTarget::Word;
                        cx.notify();
                    }));
                if self.office_target == OfficeTarget::Word {
                    btn.primary()
                } else {
                    btn.outline()
                }
            })
            .child({
                let btn = Button::new("target-powerpoint")
                    .small()
                    .label("PowerPoint")
                    .tooltip("Chèn công thức vào Microsoft PowerPoint")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.office_target = OfficeTarget::PowerPoint;
                        cx.notify();
                    }));
                if self.office_target == OfficeTarget::PowerPoint {
                    btn.primary()
                } else {
                    btn.outline()
                }
            })
    }

    fn render_mode_selector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap_1()
            .child({
                let btn = Button::new("mode-inline")
                    .small()
                    .label("Inline")
                    .tooltip("Cùng dòng với văn bản (m:oMath)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.insert_mode = InsertMode::Inline;
                        cx.notify();
                    }));
                if self.insert_mode == InsertMode::Inline {
                    btn.primary()
                } else {
                    btn.outline()
                }
            })
            .child({
                let btn = Button::new("mode-display")
                    .small()
                    .label("Display")
                    .tooltip("Căn giữa đoạn riêng (m:oMathPara)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.insert_mode = InsertMode::Display;
                        cx.notify();
                    }));
                if self.insert_mode == InsertMode::Display {
                    btn.primary()
                } else {
                    btn.outline()
                }
            })
    }

    fn render_editor_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let shortcut_caption = format!("Phím tắt: {INSERT_SHORTCUT_HINT} để chèn nhanh");

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(Label::new("Mã LaTeX (Hỗ trợ tiếng Việt trong \\text{...})").text_sm())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Label::new(shortcut_caption)
                                    .text_xs()
                                    .text_color(theme.muted_foreground),
                            )
                            .child(
                                Button::new("reset-sample")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::RotateCw)
                                    .label("Mẫu chuẩn")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.load_latex(INITIAL_LATEX, window, cx);
                                    })),
                            )
                            .child(
                                Button::new("clear-editor")
                                    .xsmall()
                                    .ghost()
                                    .icon(IconName::Close)
                                    .label("Xóa")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.clear_editor(window, cx);
                                    })),
                            ),
                    ),
            )
            .child(Textarea::new(&self.editor).h(px(120.0)))
    }

    fn render_action_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let status_color = if self.status_is_error {
            theme.danger
        } else {
            theme.muted_foreground
        };
        let host = target_label(self.office_target);
        let insert_label = if self.busy_inserting {
            format!("Đang chèn vào {host}...")
        } else {
            format!("Chèn vào {host} (OMML)")
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("insert-office")
                            .primary()
                            .icon(IconName::Check)
                            .label(insert_label)
                            .tooltip(format!(
                                "Chèn công thức OMML vào {host} ({INSERT_SHORTCUT_HINT})"
                            ))
                            .disabled(self.busy_inserting)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_office_insert(cx);
                            })),
                    )
                    .child(
                        Button::new("copy-omml")
                            .outline()
                            .icon(IconName::Copy)
                            .label("Copy OMML")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_copy(CopyFormat::Omml, cx);
                            })),
                    )
                    .child(
                        Button::new("copy-mathml")
                            .outline()
                            .label("Copy MathML")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_copy(CopyFormat::MathMl, cx);
                            })),
                    )
                    .child(
                        Button::new("copy-latex")
                            .outline()
                            .label("Copy LaTeX")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_copy(CopyFormat::Latex, cx);
                            })),
                    ),
            )
            .child(
                Label::new(self.status_message.clone())
                    .text_xs()
                    .text_color(status_color),
            )
    }

    fn render_history_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                Label::new("Lịch sử gần đây (nhấn để nạp lại)")
                    .text_xs()
                    .text_color(theme.muted_foreground),
            )
            .child(div().flex().flex_wrap().gap_1().children(
                self.recent_history.iter().enumerate().map(|(idx, item)| {
                    let latex_copy = item.latex.clone();
                    let preview_label = truncate_chars(&item.latex, 32);
                    Button::new(("hist", idx))
                        .small()
                        .ghost()
                        .label(preview_label)
                        .tooltip(item.latex.clone())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.load_latex(&latex_copy, window, cx);
                        }))
                }),
            ))
    }
}

impl Render for EquationWorkspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let preview_data = PreviewData {
            active_tab: self.preview_tab,
            unicode_math: &self.preview_unicode,
            omml: &self.preview_omml,
            mathml: &self.preview_mathml,
            elapsed_micros: self.preview_elapsed_micros,
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_3()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(self.render_header(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .child(
                        div()
                            .id("main-workspace-scroll")
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(render_symbol_palette(
                                self.active_category,
                                |this, category, _, cx| {
                                    this.active_category = category;
                                    cx.notify();
                                },
                                |this, template, window, cx| {
                                    this.insert_template(template, window, cx);
                                },
                                cx,
                            ))
                            .child(self.render_editor_section(cx))
                            .child(render_preview_panel(
                                &preview_data,
                                |this, tab, _, cx| {
                                    this.preview_tab = tab;
                                    cx.notify();
                                },
                                cx,
                            ))
                            .child(self.render_action_bar(cx))
                            .child(self.render_history_strip(cx)),
                    )
                    .child(render_snippets_panel(
                        &self.snippets,
                        &self.snippet_title_input,
                        &SnippetHandlers {
                            on_save: Self::save_current_snippet,
                            on_load: Self::load_latex,
                            on_delete: Self::delete_snippet_by_id,
                        },
                        cx,
                    )),
            )
    }
}
