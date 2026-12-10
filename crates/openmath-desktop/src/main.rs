//! Composition Root for `OpenMathWord`.
//!
//! Wires concrete infrastructure adapters into `AppServices` and starts the GPUI desktop UI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use openmath_adapter_clipboard::ArboardClipboard;
use openmath_adapter_omml::{QuickXmlOmmlCodec, StructuredPreviewRenderer};
use openmath_adapter_storage::JsonFileStorage;
use openmath_app::{AppServices, OfficeBridgePort};

fn main() {
    let omml_codec = Arc::new(QuickXmlOmmlCodec::new());
    let preview_renderer = Arc::new(StructuredPreviewRenderer::new());

    #[cfg(windows)]
    let win_bridge = Arc::new(openmath_adapter_office_win::WindowsOfficeBridge::spawn_sta());
    #[cfg(windows)]
    let office_bridge: Arc<dyn OfficeBridgePort> = win_bridge.clone();
    #[cfg(not(windows))]
    let office_bridge: Arc<dyn OfficeBridgePort> =
        Arc::new(openmath_adapter_office_mac::MacOsOfficeBridge::new());

    let storage = Arc::new(JsonFileStorage::open_default());
    let clipboard = Arc::new(ArboardClipboard::new());

    let services = Arc::new(AppServices::new(
        omml_codec,
        preview_renderer,
        office_bridge,
        storage.clone(),
        storage,
        clipboard,
    ));

    openmath_ui_gpui::run_app(services);
    #[cfg(windows)]
    win_bridge.shutdown();
}
