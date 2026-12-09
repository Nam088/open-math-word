//! System clipboard adapter using `arboard`.

use std::sync::Mutex;

use arboard::Clipboard;
use openmath_app::{AppError, ClipboardPort};

/// Thread-safe clipboard adapter.
pub struct ArboardClipboard {
    lock: Mutex<()>,
}

impl ArboardClipboard {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            lock: Mutex::new(()),
        }
    }
}

impl Default for ArboardClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipboardPort for ArboardClipboard {
    fn copy_text(&self, text: &str) -> Result<(), AppError> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| AppError::ClipboardError("Clipboard lock poisoned".into()))?;
        let mut board =
            Clipboard::new().map_err(|e| AppError::ClipboardError(e.to_string()))?;
        board
            .set_text(text.to_string())
            .map_err(|e| AppError::ClipboardError(e.to_string()))
    }
}
