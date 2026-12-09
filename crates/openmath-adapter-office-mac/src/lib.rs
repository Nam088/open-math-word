//! macOS Microsoft Office automation bridge via `AppleScript` (`osascript`) and `NSPasteboard`.
//!
//! Uses only safe Rust standard-library process invocations (`#![forbid(unsafe_code)]`).

mod script;

use openmath_app::{AppError, OfficeBridgePort};
use openmath_domain::{InsertMode, OfficeContext, OfficeTarget, OmmlPayload};

/// macOS bridge for Microsoft Word and `PowerPoint` using `osascript` and `pbcopy`/`pbpaste`.
#[derive(Debug, Default)]
pub struct MacOsOfficeBridge;

impl MacOsOfficeBridge {
    /// Creates a new stateless macOS Office bridge instance.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(target_os = "macos")]
impl OfficeBridgePort for MacOsOfficeBridge {
    fn get_context(&self, target: OfficeTarget) -> Result<OfficeContext, AppError> {
        let apple_script = script::build_context_script(target);
        let stdout = run_osascript(&apple_script)?;
        Ok(script::parse_context_output(&stdout))
    }

    fn insert_omml(
        &self,
        target: OfficeTarget,
        payload: &OmmlPayload,
        mode: InsertMode,
    ) -> Result<u64, AppError> {
        let start = std::time::Instant::now();
        let context = self.get_context(target)?;
        if !context.running {
            return Err(AppError::OfficeNotRunning);
        }

        let previous_clipboard = read_clipboard_best_effort();
        let mathml = script::prepare_mathml_for_macos(payload, mode);
        write_clipboard(&mathml)?;

        let paste_result = run_osascript(&script::build_paste_script(target));
        std::thread::sleep(std::time::Duration::from_millis(150));

        if let Some(prev) = previous_clipboard {
            let _ = write_clipboard(&prev);
        }

        paste_result?;
        Ok(u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX))
    }
}

#[cfg(not(target_os = "macos"))]
impl OfficeBridgePort for MacOsOfficeBridge {
    fn get_context(&self, _target: OfficeTarget) -> Result<OfficeContext, AppError> {
        Ok(OfficeContext::default())
    }

    fn insert_omml(
        &self,
        _target: OfficeTarget,
        _payload: &OmmlPayload,
        _mode: InsertMode,
    ) -> Result<u64, AppError> {
        Err(AppError::OfficeNotRunning)
    }
}

#[cfg(target_os = "macos")]
fn run_osascript(apple_script: &str) -> Result<String, AppError> {
    let output = std::process::Command::new("osascript")
        .arg("-e")
        .arg(apple_script)
        .output()
        .map_err(|e| AppError::OfficeComError(format!("Không thể chạy osascript: {e}")))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(script::classify_osascript_error(&stderr))
    }
}

#[cfg(target_os = "macos")]
fn read_clipboard_best_effort() -> Option<String> {
    let output = std::process::Command::new("pbpaste")
        .env("LANG", "en_US.UTF-8")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

#[cfg(target_os = "macos")]
fn write_clipboard(text: &str) -> Result<(), AppError> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new("pbcopy")
        .env("LANG", "en_US.UTF-8")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::ClipboardError(format!("Không thể chạy pbcopy: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| AppError::ClipboardError(e.to_string()))?;
    }

    let status = child
        .wait()
        .map_err(|e| AppError::ClipboardError(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(AppError::ClipboardError(
            "pbcopy kết thúc với mã lỗi".to_string(),
        ))
    }
}
