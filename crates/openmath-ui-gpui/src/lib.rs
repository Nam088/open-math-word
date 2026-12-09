//! Presentation layer built exclusively on `gpui-kit` and `openmath-app` traits.
//!
//! Never references concrete infrastructure adapters or Windows COM APIs directly.

mod palette_view;
mod workspace_view;

use std::sync::Arc;

use gpui_kit::{WindowOptions, size, px};
use openmath_app::AppServices;

use crate::workspace_view::EquationWorkspace;

/// Starts the GPUI application event loop and opens the main equation editor window.
pub fn run_app(services: Arc<AppServices>) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let options = WindowOptions {
                window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::centered(
                    None,
                    size(px(960.0), px(680.0)),
                    cx,
                ))),
                ..WindowOptions::default()
            };

            let svc = services.clone();
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| EquationWorkspace::new(svc.clone(), window, cx))
            })
            .detach_and_log_err(cx);
        });
}
