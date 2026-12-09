use openmath_domain::DomainError;
use thiserror::Error;

/// Application-level errors surfaced cleanly to the presentation layer.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AppError {
    #[error("{0}")]
    Domain(#[from] DomainError),

    #[error("Không thể chuyển đổi sang Word OMML: {0}")]
    ConversionFailed(String),

    #[error("Không tìm thấy Microsoft Word/PowerPoint đang mở. Hãy mở tài liệu rồi thử lại.")]
    OfficeNotRunning,

    #[error("Microsoft Word đang bận hoặc đang mở hộp thoại. Hãy đóng hộp thoại rồi thử lại.")]
    OfficeBusy,

    #[error("Lỗi giao tiếp với Microsoft Office: {0}")]
    OfficeComError(String),

    #[error("Lỗi lưu trữ dữ liệu cục bộ: {0}")]
    StorageError(String),

    #[error("Không thể ghi vào Clipboard: {0}")]
    ClipboardError(String),
}
