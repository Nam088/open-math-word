//! Presentation layer built exclusively on `gpui-kit` and `openmath-app` traits.
//!
//! Never references concrete infrastructure adapters or Windows COM APIs directly.

mod palette_view;
mod preview_view;
mod snippets_view;
mod text_util;
mod workspace_view;

use std::sync::Arc;

use gpui_kit::component::Theme;
use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};
use openmath_app::AppServices;

use crate::workspace_view::EquationWorkspace;

/// Starts the `GPUI` application event loop and opens the main equation editor window.
pub fn run_app(services: Arc<AppServices>) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1160.0), px(760.0)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some("OpenMathWord — Trình soạn thảo công thức".into()),
                    ..TitlebarOptions::default()
                }),
                window_min_size: Some(size(px(840.0), px(620.0))),
                ..WindowOptions::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
                cx.new(|cx| EquationWorkspace::new(services, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
