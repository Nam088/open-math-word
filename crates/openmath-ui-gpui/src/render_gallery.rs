//! Developer-only visual regression gallery for the native 2D math renderer.
//!
//! Opens one window that paints a grid of LaTeX cases through the same
//! [`render_math_ast`] path the app uses, so every operation can be inspected
//! (or captured with `screencapture`) side by side. Not reachable from the app UI.

use gpui_kit::{
    AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _,
    TaskExt as _, Window, WindowBounds, WindowOptions, div, px, size,
};
use openmath_adapter_omml::parse_latex_ast;

use crate::design::{Design, MATH_FONT_STIX_TEXT, MONO_FONT, ThemeMode};
use crate::math_render::{MathRenderStyle, render_math_ast};

struct Gallery {
    title: String,
    cases: Vec<(String, String)>,
    columns: usize,
    /// Batch mode: further pages captured by the same process, one PNG each. Only read by
    /// the `gallery-capture` build.
    #[cfg_attr(not(feature = "gallery-capture"), allow(dead_code))]
    rest: Vec<Vec<(String, String)>>,
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let design = Design::get(cx);
        let mut grid = div().flex().flex_wrap().w_full();
        let cell_w = 1440.0 / self.columns as f32;
        // OPENMATH_GALLERY_PX / OPENMATH_GALLERY_FONT=math reproduce small previews and the
        // single-face math font (STIX Two Math) path.
        let base_px = std::env::var("OPENMATH_GALLERY_PX")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(22.0);
        let font = if std::env::var("OPENMATH_GALLERY_FONT").as_deref() == Ok("math") {
            crate::design::MATH_FONT_STIX_MATH
        } else {
            MATH_FONT_STIX_TEXT
        };
        for (label, src) in &self.cases {
            let body =
                match parse_latex_ast(src) {
                    Ok(ast) => div().flex().items_center().justify_center().flex_1().child(
                        render_math_ast(&ast, MathRenderStyle::new(design, base_px, font)),
                    ),
                    Err(err) => div()
                        .flex_1()
                        .text_color(design.destructive)
                        .text_size(px(11.0))
                        .child(format!("PARSE ERROR: {err}")),
                };
            grid = grid.child(
                div()
                    .w(px(cell_w))
                    .h(px(140.0))
                    .p(px(6.0))
                    .border_1()
                    .border_color(design.stroke2)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_family(MONO_FONT)
                            .text_color(design.text3)
                            .child(format!("{label}  {src}")),
                    )
                    .child(body),
            );
        }
        div()
            .size_full()
            .bg(design.bg)
            .text_color(design.text)
            .flex()
            .flex_col()
            .child(
                div()
                    .p(px(6.0))
                    .text_size(px(12.0))
                    .font_family(MONO_FONT)
                    .child(self.title.clone()),
            )
            .child(grid)
    }
}

/// Opens the render gallery window with the given `(label, latex)` cases.
#[doc(hidden)]
pub fn run_render_gallery(title: String, cases: Vec<(String, String)>, columns: usize) {
    gpui_kit::application()
        .with_assets(crate::assets::Assets)
        .run(move |cx| {
            crate::assets::register_fonts(cx);
            gpui_kit::init(cx);
            cx.set_global(crate::i18n::AppLocale(crate::i18n::Locale::default()));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1440.0), px(900.0)),
                    cx,
                ))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                // OPENMATH_GALLERY_THEME=dark|hc checks stroke contrast in the other themes.
                let mode = match std::env::var("OPENMATH_GALLERY_THEME").as_deref() {
                    Ok("dark") => ThemeMode::Dark,
                    Ok("hc") => ThemeMode::HighContrast,
                    _ => ThemeMode::Light,
                };
                Design::apply_mode(mode, Some(window), cx);
                let out = std::env::var("OPENMATH_GALLERY_OUT").ok();
                // OPENMATH_GALLERY_ROWS=<n> with `{n}` in the output path splits the cases
                // into pages of n and captures them all in one run: starting the app once
                // instead of once per page is what made batch reviews slow.
                let rows = std::env::var("OPENMATH_GALLERY_ROWS")
                    .ok()
                    .and_then(|r| r.parse::<usize>().ok())
                    .filter(|r| *r > 0 && out.as_deref().is_some_and(|o| o.contains("{n}")));
                let mut pages: Vec<Vec<(String, String)>> = match rows {
                    Some(rows) => cases.chunks(rows).map(<[_]>::to_vec).collect(),
                    None => vec![cases],
                };
                let first = if pages.is_empty() {
                    Vec::new()
                } else {
                    pages.remove(0)
                };
                cx.new(|cx| {
                    if let Some(out) = out {
                        schedule_capture(out, window, cx);
                    }
                    Gallery {
                        title,
                        cases: first,
                        columns: columns.max(1),
                        rest: pages,
                    }
                })
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

/// Saves the rendered window to `out` as PNG once layout has settled, then quits. In batch
/// mode (`{n}` in `out`) it saves page 1, swaps in the next page, and repeats.
#[cfg(feature = "gallery-capture")]
fn schedule_capture(out: String, window: &mut Window, cx: &mut Context<Gallery>) {
    use std::time::Duration;
    cx.spawn_in(window, async move |this, cx| {
        // Fonts and the first layout need a moment; later pages only need a frame or two.
        cx.background_executor()
            .timer(Duration::from_millis(500))
            .await;
        let mut page = 1usize;
        loop {
            let path = out.replace("{n}", &page.to_string());
            let more = cx
                .update(|window, cx| {
                    match window.render_to_image() {
                        Ok(img) => {
                            if let Err(err) = img.save(&path) {
                                eprintln!("gallery: failed to save {path}: {err}");
                            }
                        }
                        Err(err) => eprintln!("gallery: render_to_image failed: {err}"),
                    }
                    this.update(cx, |gallery, cx| {
                        if gallery.rest.is_empty() {
                            return false;
                        }
                        gallery.cases = gallery.rest.remove(0);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false)
                })
                .unwrap_or(false);
            if !more {
                break;
            }
            page += 1;
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
        }
        let _ = cx.update(|_, cx| cx.quit());
    })
    .detach();
}

#[cfg(not(feature = "gallery-capture"))]
fn schedule_capture(_out: String, _window: &mut Window, _cx: &mut Context<Gallery>) {
    eprintln!("gallery: rebuild with --features gallery-capture to save PNG snapshots");
}

/// Dev hook for UI review: `OPENMATH_UI_SHOT=<png>` saves the main window shortly after
/// startup and quits; `OPENMATH_UI_THEME=dark|hc` picks the theme. Built only with the
/// `gallery-capture` feature (see `scripts/render-gallery.sh`), a no-op otherwise.
pub(crate) fn maybe_capture_app(window: &mut Window, cx: &mut gpui_kit::App) {
    match std::env::var("OPENMATH_UI_THEME").as_deref() {
        Ok("dark") => Design::apply_mode(ThemeMode::Dark, Some(window), cx),
        Ok("hc") => Design::apply_mode(ThemeMode::HighContrast, Some(window), cx),
        Ok("light") => Design::apply_mode(ThemeMode::Light, Some(window), cx),
        _ => {}
    }
    let Ok(out) = std::env::var("OPENMATH_UI_SHOT") else {
        return;
    };
    capture_app_after_startup(out, window, cx);
}

#[cfg(feature = "gallery-capture")]
fn capture_app_after_startup(out: String, window: &mut Window, cx: &mut gpui_kit::App) {
    let delay_ms = std::env::var("OPENMATH_UI_SHOT_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2500);
    window
        .spawn(cx, async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(delay_ms))
                .await;
            let _ = cx.update(|window, cx| {
                match window.render_to_image() {
                    Ok(img) => {
                        if let Err(err) = img.save(&out) {
                            eprintln!("ui-shot: failed to save {out}: {err}");
                        }
                    }
                    Err(err) => eprintln!("ui-shot: render_to_image failed: {err}"),
                }
                cx.quit();
            });
        })
        .detach();
}

#[cfg(not(feature = "gallery-capture"))]
fn capture_app_after_startup(_out: String, _window: &mut Window, _cx: &mut gpui_kit::App) {
    eprintln!("ui-shot: rebuild with --features gallery-capture to save screenshots");
}
