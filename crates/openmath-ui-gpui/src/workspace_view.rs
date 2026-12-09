use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div, px,
};
use openmath_app::AppServices;
use openmath_domain::{CopyFormat, HistoryEntry, InsertMode, OfficeTarget, SymbolCategory};

use crate::palette_view::render_symbol_palette;

const INITIAL_LATEX: &str = "\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}";

/// Main GPUI window view for composing equations and sending them to Microsoft Word.
pub struct EquationWorkspace {
    services: Arc<AppServices>,
    editor: Entity<TextareaState>,
    active_category: SymbolCategory,
    insert_mode: InsertMode,
    preview_unicode: SharedString,
    preview_omml: SharedString,
    status_message: SharedString,
    status_is_error: bool,
    busy_inserting: bool,
    recent_history: Vec<HistoryEntry>,
    render_generation: Arc<AtomicU64>,
    _subscriptions: Vec<Subscription>,
}

impl EquationWorkspace {
    pub fn new(services: Arc<AppServices>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Nhập LaTeX tại đây (ví dụ: \\frac{a}{b}, \\int_0^1 x^2 dx, \\text{tiếng Việt})...")
                .default_value(INITIAL_LATEX)
        });

        let subscription = cx.subscribe_in(&editor, window, |this, _, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.refresh_preview(cx);
            }
        });

        let recent_history = services.list_recent_history(6).unwrap_or_default();

        let mut workspace = Self {
            services,
            editor,
            active_category: SymbolCategory::Basic,
            insert_mode: InsertMode::Inline,
            preview_unicode: SharedString::default(),
            preview_omml: SharedString::default(),
            status_message: "Sẵn sàng · Nhập công thức rồi bấm \"Chèn vào Word\"".into(),
            status_is_error: false,
            busy_inserting: false,
            recent_history,
            render_generation: Arc::new(AtomicU64::new(0)),
            _subscriptions: vec![subscription],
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
                        if view.status_is_error {
                            view.status_message = "Cú pháp hợp lệ".into();
                            view.status_is_error = false;
                        }
                    }
                    Err(err) => {
                        view.preview_unicode = "—".into();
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

    fn trigger_word_insert(&mut self, cx: &mut Context<Self>) {
        if self.busy_inserting {
            return;
        }
        let raw = self.current_latex(cx);
        let mode = self.insert_mode;
        let services = self.services.clone();

        self.busy_inserting = true;
        self.status_is_error = false;
        self.status_message = "Đang chèn công thức OMML vào Microsoft Word...".into();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { services.insert_into_office(&raw, OfficeTarget::Word, mode) })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.busy_inserting = false;
                match outcome {
                    Ok(info) => {
                        view.status_is_error = false;
                        view.status_message = format!(
                            "Đã chèn công thức Word (cỡ chữ {}pt · {}ms)",
                            info.font_size_pt, info.elapsed_ms
                        )
                        .into();
                        view.recent_history =
                            view.services.list_recent_history(6).unwrap_or_default();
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

    fn load_history_item(
        &mut self,
        latex: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor.update(cx, |state, cx| {
            state.set_value(latex, window, cx);
            state.focus(window, cx);
        });
        self.refresh_preview(cx);
    }
}

impl Render for EquationWorkspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let status_color = if self.status_is_error {
            theme.danger
        } else {
            theme.muted_foreground
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_3()
            .bg(theme.background)
            .text_color(theme.foreground)
            // Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(Label::new("OpenMathWord — Trình soạn thảo công thức miễn phí").text_lg())
                            .child(
                                Label::new("100% Pure Rust + GPUI Kit · Chèn Native Equation (OMML) vào Microsoft Word")
                                    .text_xs()
                                    .text_color(theme.muted_foreground),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child({
                                let btn = Button::new("mode-inline")
                                    .small()
                                    .label("Inline (Cùng dòng)")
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
                                    .label("Display (Căn giữa)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.insert_mode = InsertMode::Display;
                                        cx.notify();
                                    }));
                                if self.insert_mode == InsertMode::Display {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            }),
                    ),
            )
            // Symbol Palette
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
            // LaTeX Input
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(Label::new("Mã LaTeX (Hỗ trợ tiếng Việt trong \\text{...})").text_sm())
                    .child(Textarea::new(&self.editor).h(px(120.0))),
            )
            // Live Preview Box
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary.opacity(0.2))
                    .child(
                        Label::new("Xem trước công thức")
                            .text_xs()
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .min_h(px(56.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xl()
                            .child(self.preview_unicode.clone()),
                    ),
            )
            // Action Bar
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("insert-word")
                                    .primary()
                                    .icon(IconName::Check)
                                    .label(if self.busy_inserting {
                                        "Đang chèn..."
                                    } else {
                                        "Chèn vào Word (OMML)"
                                    })
                                    .disabled(self.busy_inserting)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_word_insert(cx);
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
                    ),
            )
            // Recent History Strip
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        Label::new("Lịch sử gần đây (nhấn để nạp lại)")
                            .text_xs()
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .children(self.recent_history.iter().enumerate().map(|(idx, item)| {
                                let latex_copy = item.latex.clone();
                                let preview_label = if item.latex.len() > 36 {
                                    format!("{}...", &item.latex[..33])
                                } else {
                                    item.latex.clone()
                                };
                                Button::new(("hist", idx))
                                    .small()
                                    .ghost()
                                    .label(preview_label)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.load_history_item(latex_copy.clone(), window, cx);
                                    }))
                            })),
                    ),
            )
    }
}
