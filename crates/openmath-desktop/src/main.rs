//! Composition Root for `OpenMathWord`.
//!
//! Wires concrete infrastructure adapters into `AppServices` and starts the GPUI desktop UI.

use std::sync::Arc;

use openmath_adapter_clipboard::ArboardClipboard;
use openmath_adapter_office_win::WindowsOfficeBridge;
use openmath_adapter_omml::{QuickXmlOmmlCodec, StructuredPreviewRenderer};
use openmath_adapter_storage::JsonFileStorage;
use openmath_app::AppServices;

fn main() {
    let omml_codec = Arc::new(QuickXmlOmmlCodec::new());
    let preview_renderer = Arc::new(StructuredPreviewRenderer::new());
    let office_bridge = Arc::new(WindowsOfficeBridge::spawn_sta());
    let storage = Arc::new(JsonFileStorage::open_default());
    let clipboard = Arc::new(ArboardClipboard::new());

    let services = Arc::new(AppServices::new(
        omml_codec,
        preview_renderer,
        office_bridge.clone(),
        storage.clone(),
        storage,
        clipboard,
    ));

    openmath_ui_gpui::run_app(services);
    office_bridge.shutdown();
}
