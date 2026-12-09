# OpenMathWord (Pure Rust + GPUI Kit)

Trình soạn thảo công thức Toán/Lý/Hóa miễn phí, mã nguồn mở, chèn **Word Native Equations (`OMath` / OMML / MathML)** trực tiếp vào Microsoft Word trên Windows (Win32 COM) và macOS (AppleScript + Pasteboard).

## Kiến trúc Clean Architecture (9 Workspace Crates)
- `openmath-domain`: AST công thức, Value Objects, lỗi miền (`#![forbid(unsafe_code)]`)
- `openmath-app`: Use Cases & Driven Port Traits (`#![forbid(unsafe_code)]`)
- `openmath-adapter-omml`: Parser LaTeX → AST → OMML (`quick-xml`) & MathML Core
- `openmath-adapter-office-win`: Cầu nối Word COM trên STA Thread riêng cho Windows (`windows` crate + RAII)
- `openmath-adapter-office-mac`: Cầu nối Microsoft Word/PowerPoint cho macOS qua `osascript` + `pbcopy`/`pbpaste` (`#![forbid(unsafe_code)]`)
- `openmath-adapter-storage`: Lưu lịch sử & mẫu cục bộ dạng JSON atomic (`%APPDATA%` / `~/Library/Application Support` / `$XDG_DATA_HOME`)
- `openmath-adapter-clipboard`: Copy LaTeX / MathML / OMML ra Clipboard
- `openmath-ui-gpui`: Giao diện GPU bằng `gpui-kit`
- `openmath-desktop`: Composition Root (`main.rs`) tự chọn adapter Office theo hệ điều hành

## Tài liệu (Documentation)
- **PRD / Yêu cầu sản phẩm (`OpenMathWord`)**: [Markdown](docs/FREE_MATH_EDITOR_REQUIREMENTS.md) | [HTML](docs/FREE_MATH_EDITOR_REQUIREMENTS.html)
- **Kiến trúc Clean Architecture (Rust + GPUI Kit)**: [Markdown](docs/OPENMATHWORD_CLEAN_ARCHITECTURE.md) | [HTML](docs/OPENMATHWORD_CLEAN_ARCHITECTURE.html)

## Cài đặt & Build trên máy khác

### Trên macOS (Apple Silicon / Intel)
- Cài Xcode Command Line Tools (`xcode-select --install`) và Rust stable (`rustup`).
- Chạy:
  ```bash
  cargo test --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  cargo run -p openmath-desktop
  ```
- **Quyền chèn tự động vào Word for Mac**: Lần đầu bấm chèn công thức vào Word trên macOS, hệ thống có thể yêu cầu cấp quyền **Automation** (điều khiển Microsoft Word & System Events) và **Accessibility** trong **System Settings → Privacy & Security**.

### Trên Windows
- **Rust stable MSVC toolchain** (khuyến nghị `1.97+`, phù hợp `edition = "2024"` trong workspace)
- **Visual Studio 2022 Build Tools** với workload **Desktop development with C++** và **Windows 10/11 SDK** (cần thiết để link `gpui-kit` và `openmath-desktop`)
- *(Tùy chọn)* Microsoft Word (Windows) để kiểm thử tích hợp chèn Native Equations (`OMath` / OMML) qua COM

> **Lưu ý:** Trên máy khởi tạo ban đầu chưa cài Visual Studio C++ Build Tools nên `openmath-ui-gpui` và `openmath-desktop` chưa được biên dịch thử. Trên máy mới có đầy đủ MSVC + Windows SDK, hãy chạy `cargo check --workspace` hoặc `cargo run -p openmath-desktop` ngay sau khi clone/copy repo.

## Kiểm thử & Chạy thử
```powershell
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p openmath-desktop
```
