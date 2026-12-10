//! Presentation layer built exclusively on `gpui-kit` and `openmath-app` traits.
//!
//! Never references concrete infrastructure adapters or Windows COM APIs directly.

mod assets;
mod design;
mod graph_eval;
mod graph_view;
pub(crate) mod i18n;
mod latex_assist;
mod latex_editor;
mod math_render;
mod narrow_view;
mod palette_view;
mod preview_view;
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
                    size(px(1280.0), px(840.0)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("OpenMathWord".into()),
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
                #[cfg(target_os = "macos")]
                window.set_native_titlebar_visibility(false);
                cx.new(|cx| EquationWorkspace::new(services, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
