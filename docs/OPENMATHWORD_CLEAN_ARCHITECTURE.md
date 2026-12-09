# Kiến trúc Sạch (Clean Architecture / Hexagonal): OpenMathWord (Rust + GPUI Kit)

> [!NOTE]
> Kiến trúc này áp dụng **Clean Architecture (Ports & Adapters)** và ép buộc **Dependency Rule** trực tiếp bằng **Cargo Workspace Crates**. Trình biên dịch Rust (`rustc`) sẽ tự động từ chối mọi phụ thuộc ngược chiều (ví dụ: Domain hay Use Cases không bao giờ có thể `use` được `gpui_kit` hay `windows::Win32::System::Com`).

---

## 1. Quy tắc Phụ thuộc (The Dependency Rule)

Nguyên tắc tối thượng: **Mọi mũi tên phụ thuộc chỉ được hướng từ ngoài vào trong.**

1. **`openmath-domain` (Core thuần túy)**: Không phụ thuộc bất kỳ crate UI, OS, XML, SQLite hay COM nào. Chứa `MathNode` AST, `EquationDocument`, `InsertMode`, `Snippet`, `HistoryEntry`, `DomainError`. Bật `#![forbid(unsafe_code)]`.
2. **`openmath-app` (Application / Use Cases + Ports)**: Chỉ phụ thuộc `openmath-domain`. Định nghĩa các **Port Traits** (`OmmlCodecPort`, `PreviewRendererPort`, `OfficeBridgePort`, `SnippetRepositoryPort`, `HistoryRepositoryPort`, `ClipboardPort`) và các **Use Case Services**. Bật `#![forbid(unsafe_code)]`.
3. **Adapters (`openmath-adapter-*`)**: Mỗi adapter nằm ở một crate riêng, **chỉ phụ thuộc `openmath-domain` và `openmath-app`**, tuyệt đối **không** phụ thuộc `gpui-kit` và **không** phụ thuộc chéo sang adapter khác.
   - Chỉ duy nhất `openmath-adapter-office-win` được phép dùng `unsafe` (được kiểm soát chặt qua RAII wrapper cho Win32 COM). Tất cả các crate còn lại đều đặt `#![forbid(unsafe_code)]`.
4. **Presentation (`openmath-ui-gpui`)**: Chỉ phụ thuộc `gpui-kit`, `openmath-domain`, `openmath-app` (chỉ gọi qua trait/service trong `Arc<AppServices>`, **không** biết đến `rusqlite`, `windows`, `quick-xml`, hay `typst`).
5. **Composition Root (`openmath-desktop`)**: Crate binary mỏng nhất (`main.rs`), làm nhiệm vụ duy nhất là khởi tạo các adapter cụ thể, tiêm vào `AppServices`, khởi chạy `gpui-kit`, và tắt STA COM thread an toàn khi thoát.

### Sơ đồ Phụ thuộc Giữa các Crates

```mermaid
flowchart TD
    Root["openmath-desktop (Composition Root: main.rs)"] --> UI["openmath-ui-gpui (GPUI Kit Views, Entities, Keymaps)"]
    Root --> AdOmml["openmath-adapter-omml (pulldown-latex + quick-xml)"]
    Root --> AdPrev["openmath-adapter-preview (mitex + typst + resvg)"]
    Root --> AdOffice["openmath-adapter-office-win (windows crate STA COM)"]
    Root --> AdStore["openmath-adapter-storage (rusqlite + JSON)"]
    Root --> AdClip["openmath-adapter-clipboard (Win32 Clipboard)"]

    UI --> App["openmath-app (Use Cases + Port Traits)"]
    AdOmml --> App
    AdPrev --> App
    AdOffice --> App
    AdStore --> App
    AdClip --> App

    App --> Domain["openmath-domain (AST, Entities, Value Objects, Errors)"]
    UI --> Domain
    AdOmml --> Domain
    AdPrev --> Domain
    AdOffice --> Domain
    AdStore --> Domain
    AdClip --> Domain
```

### Ma trận Kiểm soát Ranh giới (Crate Boundary Matrix)

| Crate | Phụ thuộc nội bộ cho phép | Thư viện ngoài chính | `unsafe_code` |
| :--- | :--- | :--- | :--- |
| `openmath-domain` | *(Không)* | `thiserror` (tùy chọn), `serde` | **`forbid`** |
| `openmath-app` | `openmath-domain` | `thiserror` | **`forbid`** |
| `openmath-adapter-omml` | `openmath-domain`, `openmath-app` | `pulldown-latex` / `math-core`, `quick-xml` | **`forbid`** |
| `openmath-adapter-preview` | `openmath-domain`, `openmath-app` | `mitex`, `typst`, `resvg`, `lru` | **`forbid`** |
| `openmath-adapter-office-win` | `openmath-domain`, `openmath-app` | `windows` (COM, Variant, Ole) | **Cô lập có kiểm duyệt** |
| `openmath-adapter-storage` | `openmath-domain`, `openmath-app` | `rusqlite` (`bundled`), `serde_json` | **`forbid`** |
| `openmath-adapter-clipboard` | `openmath-domain`, `openmath-app` | Win32 clipboard / `arboard` | **Cô lập hoặc `forbid`** |
| `openmath-ui-gpui` | `openmath-domain`, `openmath-app` | `gpui-kit` | **`forbid`** |
| `openmath-desktop` | Tất cả các crate trên (chỉ để lắp ghép) | `gpui-kit` | **`forbid`** |

---

## 2. Thiết kế Chi tiết Từng Tầng

### 2.1. Tầng 1: `openmath-domain` (Core thuần túy)
Chứa các kiểu dữ liệu bất biến theo quy tắc nghiệp vụ, hoàn toàn độc lập nền tảng:
- **`LatexSource`**: Newtype bọc chuỗi LaTeX đã chuẩn hóa dòng (`\r\n` → `\n`), giữ metadata con trỏ.
- **`MathNode` (AST cho Editor v1.5 & OMML)**:
  - `Row(Vec<MathNode>)`
  - `Text { content: String, style: TextStyle }` (hỗ trợ tiếng Việt UTF-8)
  - `Number(String)` / `Symbol(SymbolKind)`
  - `Fraction { num: Box<MathNode>, den: Box<MathNode>, bar: bool }`
  - `Radical { index: Option<Box<MathNode>>, radicand: Box<MathNode> }`
  - `Script { base: Box<MathNode>, sub: Option<Box<MathNode>>, sup: Option<Box<MathNode>> }`
  - `Nary { op: NaryOp, sub: Option<Box<MathNode>>, sup: Option<Box<MathNode>>, body: Box<MathNode> }`
  - `Matrix { kind: MatrixKind, rows: Vec<Vec<MathNode>> }`
  - `Delimiter { left: Delim, right: Delim, body: Box<MathNode> }`
- **`OmmlPayload` / `WordOpenXml`**: Kiểu giá trị đại diện XML OMML hợp lệ (`<m:oMath>` hoặc `<m:oMathPara>`).
- **`InsertMode`**: `Inline` | `Display`.
- **`OfficeTarget`**: `Word` | `PowerPoint`.
- **`DomainError`**: `EmptyEquation`, `SyntaxError { line, col, message }`, `UnsupportedConstruct(String)`.

### 2.2. Tầng 2: `openmath-app` (Ports & Use Cases)
Tất cả giao tiếp ra thế giới bên ngoài đi qua **Traits** (Driven Ports). Nhờ dùng trait object (`Arc<dyn ... + Send + Sync>`), việc viết test bằng mock (`FakeOfficeBridge`, `InMemorySnippetRepo`) mất < 1ms mà không cần mở Microsoft Word.

```rust
// crates/openmath-app/src/ports.rs
use openmath_domain::{
    EquationFormat, HistoryEntry, InsertMode, LatexSource, MathNode, OfficeContext,
    OfficeTarget, OmmlPayload, RenderedPreview, Snippet,
};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Lỗi cú pháp công thức: {0}")]
    InvalidFormula(String),
    #[error("Không thể chuyển sang định dạng Word OMML: {0}")]
    ConversionFailed(String),
    #[error("Không tìm thấy Microsoft Word/PowerPoint đang mở")]
    OfficeNotRunning,
    #[error("Lỗi giao tiếp Office COM: {0}")]
    OfficeComError(String),
    #[error("Lỗi lưu trữ cục bộ: {0}")]
    StorageError(String),
}

pub trait MathParserPort: Send + Sync {
    fn parse_latex(&self, src: &LatexSource) -> Result<Vec<MathNode>, AppError>;
    fn to_latex(&self, nodes: &[MathNode]) -> Result<LatexSource, AppError>;
}

pub trait OmmlCodecPort: Send + Sync {
    fn latex_to_omml(&self, src: &LatexSource, mode: InsertMode) -> Result<OmmlPayload, AppError>;
    fn latex_to_mathml(&self, src: &LatexSource) -> Result<String, AppError>;
    fn omml_to_latex(&self, word_open_xml: &str) -> Result<LatexSource, AppError>;
}

pub trait PreviewRendererPort: Send + Sync {
    fn render_preview(&self, src: &LatexSource, scale_factor: f32, dark_mode: bool)
        -> Result<RenderedPreview, AppError>;
}

pub trait OfficeBridgePort: Send + Sync {
    fn get_context(&self, target: OfficeTarget) -> Result<OfficeContext, AppError>;
    fn insert_omml(&self, target: OfficeTarget, omml: &OmmlPayload, mode: InsertMode) -> Result<u64, AppError>;
    fn read_selected_omml(&self, target: OfficeTarget) -> Result<Option<String>, AppError>;
    fn update_selected_omml(&self, target: OfficeTarget, omml: &OmmlPayload) -> Result<(), AppError>;
    fn batch_convert_latex(&self, inline_delim: (&str, &str), display_delim: (&str, &str))
        -> Result<BatchReport, AppError>;
}

pub trait HistoryRepositoryPort: Send + Sync {
    fn record(&self, entry: &HistoryEntry) -> Result<(), AppError>;
    fn list_recent(&self, limit: usize) -> Result<Vec<HistoryEntry>, AppError>;
}

pub trait SnippetRepositoryPort: Send + Sync {
    fn list_all(&self) -> Result<Vec<Snippet>, AppError>;
    fn save(&self, snippet: &Snippet) -> Result<(), AppError>;
    fn delete(&self, id: &str) -> Result<(), AppError>;
}
```

**Các Use Case chính trong `openmath-app`**:
1. `InsertEquationToOfficeUseCase`:
   - Kiểm tra `LatexSource` không rỗng → gọi `OfficeBridgePort::get_context` lấy `font_size_pt` tại con trỏ → gọi `OmmlCodecPort::latex_to_omml` bọc đúng cỡ chữ/mode → gọi `OfficeBridgePort::insert_omml` → lưu `HistoryRepositoryPort::record`.
2. `RenderLivePreviewUseCase`:
   - Kiểm tra generation counter (`AtomicU64`) để bỏ qua các tác vụ gõ phím cũ nếu người dùng đã gõ ký tự mới → gọi `PreviewRendererPort::render_preview`.
3. `EditSelectedWordEquationUseCase` (v1.5):
   - Gọi `OfficeBridgePort::read_selected_omml` → `OmmlCodecPort::omml_to_latex` → trả về UI để nạp vào Editor.
4. `ExportEquationUseCase`:
   - Xuất sang LaTeX / MathML / OMML / SVG / PNG HiDPI và đẩy vào `ClipboardPort` hoặc ghi file.

### 2.3. Tầng 3: Infrastructure Adapters (`crates/openmath-adapter-*`)
- **`openmath-adapter-omml`**:
  - Chuyển sự kiện từ `pulldown-latex` (hoặc `math-core`) thẳng sang XML OMML bằng `quick-xml::Writer` (< 1ms).
  - Bọc `<m:oMath>` trong `WordOpenXML` (`<pkg:package>` hoặc `<w:p>` tối giản mà `Selection.InsertXML` chấp nhận) kèm font mặc định *Cambria Math* và cỡ chữ lấy từ `OfficeContext`.
- **`openmath-adapter-preview`**:
  - Dùng `mitex` chuyển LaTeX → mã Typst toán, render với thư viện `typst` sang SVG, và khi cần bitmap HiDPI cho GPUI dùng `resvg` + `tiny-skia`.
  - Tích hợp **LRU Cache (tối đa ~128 mục)** theo khóa `(hash(latex), scale_factor, dark_mode)` để chuyển qua lại giữa các công thức cũ tốn `0ms`.
- **`openmath-adapter-office-win`**:
  - Cô lập hoàn toàn `unsafe` FFI/COM tại đây.
  - Khởi tạo **1 STA thread chuyên biệt** trong constructor `WindowsOfficeBridge::new()`. Thread này giữ một vòng lặp đọc `std::sync::mpsc::Receiver<StaRequest>`, thực thi COM trên cùng apartment thread đó và trả kết quả qua `oneshot` channel.
  - Mọi pointer COM (`IDispatch`, `VARIANT`, `BSTR`) được bọc trong RAII struct tự gọi `VariantClear` / `SysFreeString` / `Release()` khi ra khỏi scope.
  - Bọc thao tác Word trong `ScreenUpdatingGuard` để đảm bảo dù có lỗi COM giữa chừng thì `Word.ScreenUpdating` vẫn được bật lại `true`.
- **`openmath-adapter-storage`**:
  - Dùng `rusqlite` với migration theo `PRAGMA user_version` (tạo bảng `history`, `snippets`, `settings`).
  - Export/Import JSON ghi qua file tạm `.tmp` rồi `std::fs::rename` (atomic write) để không hỏng file nếu mất điện.

### 2.4. Tầng 4: Presentation (`openmath-ui-gpui`) & Composition Root (`openmath-desktop`)
- `openmath-ui-gpui` quản lý state bằng `gpui::Entity<EditorState>`:
  - UI Thread **chỉ xử lý vẽ và nhận phím/chuột**.
  - Mọi lệnh gọi `RenderLivePreviewUseCase` hoặc `InsertEquationToOfficeUseCase` chạy trên `cx.background_executor().spawn(...)`, sau đó gọi `entity.update(cx, ...)` để cập nhật kết quả lên màn hình.
  - Định nghĩa `gpui::actions!` (`InsertInline`, `InsertDisplay`, `CopyOmml`, `CopyLatex`, `TogglePreview`, `Undo`, `Redo`) tách biệt khỏi logic xử lý.

---

## 3. Mô hình Đa luồng & Cô lập STA COM (Concurrency Architecture)

Đây là phần quan trọng nhất để app GPUI **không bao giờ bị giật khung hình (UI freeze)** khi Microsoft Word phản hồi chậm hoặc đang bận lưu file:

```mermaid
flowchart LR
    UI["GPUI Main UI Thread (60fps Render + Keyboard/IME)"] -->|"Debounce 40ms + AtomicU64 gen"| BG["GPUI Background Executor Pool"]
    BG -->|"Render SVG/PNG (mitex+typst+resvg)"| UI
    UI -->|"Click Insert / Ctrl+Enter"| BG
    BG -->|"mpsc::SyncSender (bounded=16)"| STA["Dedicated STA COM Thread (COINIT_APARTMENTTHREADED)"]
    STA -->|"GetActiveObject + IDispatch (RAII)"| Word["WINWORD.EXE / POWERPNT.EXE"]
    Word -->|"Result / FontSize / OMath XML"| STA
    STA -->|"oneshot Reply"| BG
    BG -->|"cx.spawn -> entity.update"| UI
```

### Quy tắc Chống Treo & Chống Rò rỉ
1. **Generation Counter (`AtomicU64`) cho Live Preview**: Mỗi lần gõ phím tăng `render_gen` lên 1. Worker background nếu tính xong thấy `my_gen != current_gen` thì hủy kết quả, không vẽ đè lên khung hình mới hơn.
2. **Bounded Channel tới STA COM Thread**: Giới hạn hàng đợi lệnh COM (ví dụ capacity `16`) và timeout hợp lý (ví dụ `3s`) để tránh xếp chồng hàng trăm lệnh nếu Word đang bị kẹt hộp thoại modal (Save As / Print).
3. **Graceful Shutdown**: Khi đóng cửa sổ chính GPUI, `openmath-desktop` drop sender channel và gọi `sta_handle.join()` để luồng COM thực hiện `CoUninitialize()` sạch sẽ trước khi tiến trình thoát.

---

## 4. Composition Root & Cargo Workspace Cấu hình Chuẩn

### 4.1. Root `Cargo.toml`
```toml
[workspace]
resolver = "2"
members = [
  "crates/openmath-domain",
  "crates/openmath-app",
  "crates/openmath-adapter-omml",
  "crates/openmath-adapter-preview",
  "crates/openmath-adapter-office-win",
  "crates/openmath-adapter-storage",
  "crates/openmath-adapter-clipboard",
  "crates/openmath-ui-gpui",
  "crates/openmath-desktop",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "MIT OR Apache-2.0"

[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = "warn"
pedantic = "warn"
unwrap_used = "deny"
expect_used = "deny"

[workspace.dependencies]
gpui-kit = "0.13.0"
pulldown-latex = "0.6"
quick-xml = "0.37"
thiserror = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.32", features = ["bundled"] }
windows = "0.61"
```

> [!TIP]
> Với `[workspace.lints.rust] unsafe_code = "forbid"` ở root, mặc định mọi crate đều bị cấm `unsafe` và `.unwrap()`. Riêng `crates/openmath-adapter-office-win/Cargo.toml` sẽ override `unsafe_code = "warn"` (kèm `#![deny(unsafe_op_in_unsafe_fn)]` trong `lib.rs` để mọi khối `unsafe` đều phải giải trình `// SAFETY: ...`).

### 4.2. Composition Root (`crates/openmath-desktop/src/main.rs`)
```rust
fn main() {
    let omml_codec = Arc::new(QuickXmlOmmlCodec::new());
    let preview = Arc::new(TypstPreviewRenderer::new(128));
    let office_bridge = Arc::new(WindowsOfficeBridge::spawn_sta());
    let storage = Arc::new(SqliteStorage::open_default());
    let clipboard = Arc::new(WinClipboard::new());

    let services = Arc::new(AppServices::new(
        omml_codec,
        preview,
        office_bridge.clone(),
        storage,
        clipboard,
    ));

    // Khởi chạy GPUI Kit trên UI thread chính; chỉ truyền Arc<AppServices>
    openmath_ui_gpui::run_app(services);

    // Đảm bảo đóng STA COM thread sạch sẽ sau khi UI đóng
    office_bridge.shutdown();
}
```

---

## 5. Chiến lược Xử lý Lỗi & Kiểm thử theo Clean Architecture

### 5.1. Ranh giới Lỗi (Error Boundary)
- Không bao giờ để `HRESULT` thô (như `0x80010001 RPC_E_CALL_REJECTED`) hoặc thông báo panic văng thẳng lên giao diện người dùng.
- `openmath-adapter-office-win` dịch mã lỗi Win32/COM sang `AppError` rõ nghĩa tiếng Việt:
  - `MK_E_UNAVAILABLE` → `AppError::OfficeNotRunning` (*"Hãy mở Microsoft Word trước khi chèn công thức"*).
  - `RPC_E_CALL_REJECTED` → *Retry ngắn 2 lần cách 50ms* (xử lý lúc Word đang bận), nếu vẫn lỗi báo *"Word đang mở hộp thoại hoặc đang bận"*.

### 5.2. Kim tự tháp Kiểm thử (Testing Pyramid)
1. **Domain & Use Case Unit Tests (`openmath-domain`, `openmath-app`)**:
   - Dùng `FakeOfficeBridge` và `InMemoryStorage` chạy trong bộ nhớ (< 5ms cho toàn bộ test suite trên Linux/Windows CI mà **không cần cài Microsoft Office**).
2. **Golden Snapshot Tests (`openmath-adapter-omml`)**:
   - Đọc 50+ file `.tex` trong `tests/fixtures/` và so sánh từng dòng với XML `<m:oMath>` chuẩn đã xác minh bằng Microsoft Word thật.
3. **Live Office Integration Tests (`#[ignore]` trong `openmath-adapter-office-win`)**:
   - Chạy thủ công/self-hosted runner có cài Word (`cargo test -p openmath-adapter-office-win -- --ignored`) để kiểm tra `InsertXML`, khớp cỡ chữ, và xác minh `WINWORD.EXE` không bị giữ reference sau khi đóng.
