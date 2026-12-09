use std::ptr;
use std::thread;
use std::time::Duration;

use openmath_app::AppError;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const CLIPBOARD_OPEN_RETRIES: u8 = 5;
const CLIPBOARD_RETRY_DELAY: Duration = Duration::from_millis(20);
const PASTE_SETTLE_DELAY: Duration = Duration::from_millis(80);

/// RAII guard ensuring `CloseClipboard` is always paired with a successful `OpenClipboard`.
struct ClipboardOpenGuard;

impl ClipboardOpenGuard {
    fn open() -> Result<Self, AppError> {
        for attempt in 0..CLIPBOARD_OPEN_RETRIES {
            // SAFETY: Passing `None` associates the clipboard lock with the current task; paired with `CloseClipboard` in `Drop`.
            let opened = unsafe { OpenClipboard(None) };
            if opened.is_ok() {
                return Ok(Self);
            }
            if attempt + 1 < CLIPBOARD_OPEN_RETRIES {
                thread::sleep(CLIPBOARD_RETRY_DELAY);
            }
        }
        Err(AppError::ClipboardError(
            "Không thể mở Clipboard Windows (đang bị ứng dụng khác khóa)".to_string(),
        ))
    }
}

impl Drop for ClipboardOpenGuard {
    fn drop(&mut self) {
        // SAFETY: Called only after a matching successful `OpenClipboard` on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// RAII guard that captures prior Unicode text from the Windows clipboard and restores it on drop.
pub(crate) struct ClipboardRestoreGuard {
    previous: Option<String>,
    wait_before_restore: bool,
}

impl ClipboardRestoreGuard {
    pub(crate) fn capture_and_write(text: &str) -> Result<Self, AppError> {
        let previous = read_unicode_text_best_effort();
        let guard = Self {
            previous,
            wait_before_restore: false,
        };
        write_unicode_text(text)?;
        Ok(guard)
    }

    pub(crate) fn mark_paste_succeeded(&mut self) {
        self.wait_before_restore = true;
    }
}

impl Drop for ClipboardRestoreGuard {
    fn drop(&mut self) {
        if self.wait_before_restore {
            thread::sleep(PASTE_SETTLE_DELAY);
        }
        if let Some(prev) = self.previous.take() {
            let _ = write_unicode_text(&prev);
        }
    }
}

fn read_unicode_text_best_effort() -> Option<String> {
    let _open = ClipboardOpenGuard::open().ok()?;
    let format = u32::from(CF_UNICODETEXT.0);

    // SAFETY: Clipboard is open via `_open`; returned handle is owned by the system and valid until `CloseClipboard`.
    let handle = unsafe { GetClipboardData(format) }.ok()?;
    if handle.0.is_null() {
        return None;
    }

    let hglobal = HGLOBAL(handle.0);
    // SAFETY: `hglobal` is a valid clipboard global memory handle while the clipboard remains open.
    let byte_len = unsafe { GlobalSize(hglobal) };
    let max_u16_units = byte_len / std::mem::size_of::<u16>();
    if max_u16_units == 0 {
        return Some(String::new());
    }

    // SAFETY: `hglobal` is a valid global memory handle; pointer is checked for null and unlocked before closing clipboard.
    let locked_ptr = unsafe { GlobalLock(hglobal) };
    if locked_ptr.is_null() {
        return None;
    }

    let u16_ptr = locked_ptr.cast::<u16>();
    let text = if u16_ptr.is_aligned() {
        // SAFETY: `u16_ptr` is non-null, aligned for `u16`, and points to `max_u16_units` elements for the lock duration.
        let raw_slice = unsafe { std::slice::from_raw_parts(u16_ptr, max_u16_units) };
        let end = raw_slice
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(raw_slice.len());
        Some(String::from_utf16_lossy(&raw_slice[..end]))
    } else {
        None
    };

    // SAFETY: Matches the successful `GlobalLock` call on `hglobal`.
    unsafe {
        let _ = GlobalUnlock(hglobal);
    }

    text
}

fn write_unicode_text(text: &str) -> Result<(), AppError> {
    let _open = ClipboardOpenGuard::open()?;
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);

    let byte_len = utf16
        .len()
        .checked_mul(std::mem::size_of::<u16>())
        .ok_or_else(|| AppError::ClipboardError("Kích thước dữ liệu Clipboard quá lớn".into()))?;

    // SAFETY: Allocating movable global memory block of exact byte size required for UTF-16 + NUL.
    let hglobal = unsafe { GlobalAlloc(GMEM_MOVEABLE, byte_len) }
        .map_err(|_| AppError::ClipboardError("Không thể cấp phát bộ nhớ Clipboard".into()))?;

    // SAFETY: `hglobal` was just allocated by `GlobalAlloc` and is non-null.
    let dst_ptr = unsafe { GlobalLock(hglobal) };
    if dst_ptr.is_null() {
        // SAFETY: `hglobal` has not been transferred to the clipboard, so caller must free it.
        unsafe {
            let _ = GlobalFree(Some(hglobal));
        }
        return Err(AppError::ClipboardError(
            "Không thể khóa vùng nhớ Clipboard".into(),
        ));
    }

    // SAFETY: `utf16.as_ptr()` has `utf16.len()` readable `u16`s and `dst_ptr` has `utf16.len()` writable `u16`s, non-overlapping.
    unsafe {
        ptr::copy_nonoverlapping(utf16.as_ptr(), dst_ptr.cast::<u16>(), utf16.len());
    }

    // SAFETY: Matches the successful `GlobalLock` on `hglobal` prior to transferring ownership.
    unsafe {
        let _ = GlobalUnlock(hglobal);
    }

    // SAFETY: Clipboard is open via `_open`.
    if unsafe { EmptyClipboard() }.is_err() {
        // SAFETY: Ownership was not transferred to the clipboard; free the allocation.
        unsafe {
            let _ = GlobalFree(Some(hglobal));
        }
        return Err(AppError::ClipboardError(
            "Không thể xóa dữ liệu cũ trên Clipboard".into(),
        ));
    }

    let format = u32::from(CF_UNICODETEXT.0);
    // SAFETY: Clipboard is open and emptied; `hglobal` is unlocked movable memory with valid NUL-terminated UTF-16.
    if unsafe { SetClipboardData(format, Some(HANDLE(hglobal.0))) }.is_err() {
        // SAFETY: `SetClipboardData` failed, so ownership remains with caller and must be freed.
        unsafe {
            let _ = GlobalFree(Some(hglobal));
        }
        return Err(AppError::ClipboardError(
            "Không thể ghi công thức vào Clipboard Windows".into(),
        ));
    }

    Ok(())
}
