//! Windows Microsoft Office COM automation bridge isolated on a dedicated STA thread.
//!
//! This is the ONLY crate in the workspace permitted to use `unsafe` for Win32 COM FFI.

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(windows)]
mod com_dispatch;
mod sta_worker;
#[cfg(windows)]
mod win_clipboard;

pub use sta_worker::WindowsOfficeBridge;
