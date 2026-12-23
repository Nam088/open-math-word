//! Presentation layer built exclusively on `gpui-kit` and `openmath-app` traits.
//!
//! Never references concrete infrastructure adapters or Windows COM APIs directly.

mod assets;
mod circuit;
mod circuit_editor;
mod design;
mod figures;
mod graph_eval;
mod graph_exam;
mod graph_view;
pub(crate) mod i18n;
mod latex_assist;
mod latex_editor;
mod math_glyphs;
mod math_render;
mod narrow_view;
mod palette_view;
mod preview_view;
mod redox_overlay;
mod render_gallery;
mod snippets_view;
mod text_util;
mod tool_dialogs;
mod tool_panes;
mod variation_table_view;
mod visual_editor;
mod workspace_view;

use std::sync::Arc;

use gpui_kit::component::{Theme, TitleBar};
use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use openmath_app::AppServices;

pub use crate::render_gallery::run_render_gallery;
use crate::workspace_view::EquationWorkspace;

/// Starts the `GPUI` application event loop and opens the main equation editor window.
pub fn run_app(services: Arc<AppServices>) {
    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx| {
            assets::register_fonts(cx);
            gpui_kit::init(cx);
            cx.set_global(i18n::AppLocale(i18n::Locale::default()));

            let base_options = TitleBar::window_options();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    initial_window_size(),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("OpenMathWord".into()),
                    // Native traffic lights, centered in our 40px title bar (12px buttons).
                    traffic_light_position: Some(gpui_kit::point(px(14.0), px(14.0))),
                    ..TitleBar::title_bar_options()
                }),
                window_min_size: Some(size(px(360.0), px(640.0))),
                ..base_options
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
                let initial_mode = design::Design::current_mode(cx);
                cx.set_global(design::AppThemeMode(initial_mode));
                design::Design::apply(cx);
                let workspace = cx.new(|cx| EquationWorkspace::new(services, window, cx));
                // After the workspace: it re-applies the saved theme while it starts up.
                render_gallery::maybe_capture_app(window, cx);
                workspace
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

/// Default window size; `OPENMATH_UI_SIZE=WxH` overrides it (UI review screenshots).
fn initial_window_size() -> gpui_kit::Size<gpui_kit::Pixels> {
    let (w, h) = std::env::var("OPENMATH_UI_SIZE")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?))
        })
        .unwrap_or((1280.0, 840.0));
    size(px(w), px(h))
}
