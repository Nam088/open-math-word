# Đặc tả Yêu cầu Sản phẩm & Kỹ thuật (PRD / SRS): OpenMathWord (Pure Rust + GPUI Kit)

> [!NOTE]
> Tài liệu này thiết kế một ứng dụng desktop **100% thuần Rust + GPUI Kit (`longbridge/gpui-kit`)**, **100% Clean-Room**, **miễn phí & mã nguồn mở**, render trực tiếp bằng GPU (DirectX / DirectWrite trên Windows) — **không dùng Electron, không WebView2, không Node.js, không PowerShell** — để soạn thảo và chèn công thức bản địa (**OMML**) vào Microsoft Word & PowerPoint.

---

## 1. Tầm nhìn, Mục tiêu & Nguyên tắc Thiết kế

### 1.1. Tầm nhìn
Xây dựng trình soạn thảo công thức Toán/Lý/Hóa trên Windows nhẹ như phần mềm native cổ điển (mở app `< 250ms`, RAM `< 50 MB`, 1 file `.exe` duy nhất ~10–20 MB), cho phép soạn thảo bằng LaTeX + thanh công cụ trực quan (hoặc WYSIWYG AST ở v1.5) với bản xem trước GPU sắc nét, bấm 1 phím tắt để chèn thẳng thành **Word Native Equation (`OMath`)** đúng cỡ chữ tại vị trí con trỏ.

### 1.2. Nguyên tắc Cốt lõi
1. **100% Miễn phí & Mã nguồn Mở**: Giấy phép **MIT** hoặc **Apache-2.0**. Không khóa tính năng, không quảng cáo, không giới hạn công thức.
2. **100% Native Rust + GPUI Kit**: Giao diện dựng bằng `gpui-kit` (trên nền `gpui` của Zed + `gpui-component` của Longbridge), render trực tiếp qua GPU (DirectX / DirectWrite), không nhúng trình duyệt Chromium/WebView2.
3. **100% Offline-First & Không Telemetry**: Chạy cục bộ hoàn toàn, không thu thập `machineId`/HWID, không gọi API kích hoạt, không mở cổng mạng công cộng.
4. **Không cần quyền Administrator**: Chạy được ngay từ 1 file portable hoặc cài vào `%LOCALAPPDATA%`, đăng ký COM Add-in (v2.0) dưới `HKCU`.
5. **Chuẩn tiếng Việt & Clean-Room**: Hỗ trợ bộ gõ tiếng Việt Unicode (Telex/VNI) trong `\text{...}`, chỉ dùng crate và font giấy phép mở (`SIL OFL`, `MIT`, `Apache-2.0`).

---

## 2. Đối tượng Người dùng & Use Cases Chính

| Nhóm người dùng | Nhu cầu thực tế | Giá trị cốt lõi cần đạt |
| :--- | :--- | :--- |
| **Giáo viên / Giảng viên** | Soạn đề thi, giáo án Word có hàng chục công thức/trang; mở app nhiều lần/ngày cần bật lên tức thì. | App mở `< 250ms`, chèn vào Word `<= 100ms`, chuyển hàng loạt `$...$`/`$$...$$` ↔ Word Equation, đồng bộ cỡ chữ/màu. |
| **Sinh viên / Nghiên cứu sinh** | Viết khóa luận, luận văn trên Word; hay dán công thức LaTeX từ tài liệu/AI vào Word. | Dán LaTeX là thấy preview GPU tức thì, chèn thành `OMath` chuẩn Word để giảng viên mở máy nào cũng sửa được. |
| **Người làm Slide PowerPoint** | Chèn công thức rõ nét vào slide, không vỡ hình khi phóng to trình chiếu. | Chèn OMML vào TextBox hoặc xuất SVG/PNG DPI cao (từ `resvg`/`typst`) có căn baseline. |

---

## 3. Lộ trình Phiên bản (Phased Roadmap)

Chiến lược làm Editor trên **GPUI Kit** được chia làm 2 bước thông minh để ra bản dùng thật cực nhanh ở MVP v1.0, rồi nâng lên WYSIWYG thuần GPUI ở v1.5:

| Phiên bản | Mục tiêu chính | Phạm vi tính năng |
| :--- | :--- | :--- |
| **MVP v1.0** | **Siêu nhẹ, dùng ngay với Word** | - Giao diện GPUI Kit: LaTeX code input + thanh công cụ Symbol Palette bấm là chèn template & đặt con trỏ đúng chỗ.<br>- **Live GPU Preview thuần Rust**: LaTeX → Typst (`mitex`) → SVG/Image (`typst` + `resvg`) hiển thị sắc nét HiDPI trên GPUI.<br>- Engine `LaTeX → MathML → OMML` thuần Rust (`pulldown-latex` + `quick-xml`).<br>- Cầu nối `windows` crate (STA COM Thread) chèn Inline/Display OMML vào Word + khớp cỡ chữ.<br>- Phím tắt nhanh, mẫu cơ bản, tiếng Việt `\text{...}`, 1 file portable `.exe`. |
| **v1.5** | **WYSIWYG AST thuần GPUI & Xử lý hàng loạt** | - **Trình soạn thảo trực quan (WYSIWYG)** bằng custom `gpui::Element` trên cây AST công thức (`Row`, `Frac`, `Sqrt`, `SupSub`, `Matrix`, `Delim`, `Text`) đồng bộ 2 chiều với LaTeX.<br>- Đọc `OMath` đang chọn trong Word để sửa lại (Round-trip Editing).<br>- Batch Convert `$...$`/`$$...$$` ↔ OMML trong Word + đổi cỡ chữ/màu hàng loạt (có Undo 1 bước).<br>- Tích hợp PowerPoint + Lịch sử & Thư viện mẫu SQLite (`rusqlite`). |
| **v2.0** | **Word Ribbon Add-in & Mở rộng** | - Word COM Add-in gọn nhẹ (`HKCU`) giao tiếp qua Named Pipe (`\\.\pipe\openmathword`) để thêm tab Ribbon + bắt double-click.<br>- Hỗ trợ Hóa học (`\ce{...}`), xuất SVG/PNG/PDF, kiểm tra cập nhật opt-in qua GitHub Releases xác thực `SHA-512`. |

---

## 4. Yêu cầu Chức năng Chi tiết (FR-01 → FR-10)

### FR-01: Trình soạn thảo GPUI Native & Live Preview GPU
- **Mô tả**:
  - **MVP v1.0**: Cung cấp vùng nhập LaTeX nhanh (kèm syntax highlight/autocomplete lệnh `\frac`, `\sqrt`, `\int`, `\sum`, `\begin{cases}`...), thanh Symbol Palette phân nhóm theo tab (`gpui-kit` Button/Tabs/Tooltip) và khung **Preview thời gian thực** dựng trực tiếp bằng Rust (`mitex` + `typst` + `resvg` → bitmap HiDPI hoặc SVG trong GPUI).
  - **v1.5**: Bổ sung chế độ **Visual WYSIWYG Editor** bằng custom `gpui::Element` vẽ trực tiếp cây AST công thức toán (`Frac`, `Sqrt`, `SupSub`, `Matrix`, `Delim`, `Text`) và xử lý con trỏ/selection trực tiếp trên GPU.
- **Acceptance Criteria**:
  - Thời gian từ lúc gõ phím đến khi cập nhật Preview **< 16ms** (đạt chuẩn 60fps trên mọi công thức phổ thông).
  - Hỗ trợ Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), di chuyển con trỏ qua các placeholder `{}` bằng `Tab` / phím mũi tên.
  - Gõ tiếng Việt Unicode (Telex/VNI qua Windows IME) trong `\text{...}` không mất dấu, không lặp ký tự composition.

### FR-02: Bộ Chuyển đổi Thuần Rust `LaTeX ↔ MathML ↔ OMML` (`crates/omml`)
- **Mô tả**: Viết thành crate nội bộ thuần Rust, không phụ thuộc Node.js hay file `MML2OMML.XSL` bên ngoài của Office.
- **Chi tiết kỹ thuật**:
  - Chiều xuôi (MVP v1.0): Dùng `pulldown-latex` (hoặc `math-core`) tạo luồng sự kiện / MathML Core, sau đó biến đổi trực tiếp sang cây **OMML** (`<m:oMath>`, `<m:oMathPara>`, `<m:f>`, `<m:rad>`, `<m:sSup>`, `<m:sSub>`, `<m:nary>`, `<m:m>`, `<m:d>`, `<m:r>`) bằng `quick-xml`.
  - Chiều ngược (v1.5): Parse `WordOpenXML` / `<m:oMath>` bằng `quick-xml` → tái tạo AST → xuất lại LaTeX.
- **Acceptance Criteria**:
  - Tốc độ chuyển đổi < 1ms / công thức.
  - Pass bộ unit test **≥ 50 biểu thức chuẩn**: phân số lồng nhau, căn bậc n, ma trận `pmatrix`/`bmatrix`, hệ phương trình `cases`, tích phân/tổng có cận, vector `\vec`, ngoặc co giãn `\left(...\right)`, phương trình hóa học `\ce{...}`, văn bản tiếng Việt `\text{...}`.
  - XML đầu ra bọc trong `WordOpenXML` hợp lệ, nạp qua `Word.Selection.InsertXML(...)` không lỗi schema.

### FR-03: Cầu nối Windows Office COM Thuần Rust (`crates/office-win`)
- **Mô tả**: Sử dụng trực tiếp crate **`windows`** chính chủ Microsoft để gọi COM Automation (`Word.Application`), **không qua PowerShell, không qua `.NET` trung gian ở MVP**.
- **Chi tiết kỹ thuật**:
  - Chạy trên **một luồng STA (Single-Threaded Apartment) chuyên biệt** (`CoInitializeEx(COINIT_APARTMENTTHREADED)`), giao tiếp bất đồng bộ với UI thread của GPUI qua kênh `mpsc` / `async` channel (tuyệt đối không block UI render thread).
  - Dùng `GetActiveObject` (`CLSIDFromProgID("Word.Application")`) gắn vào Word đang chạy; bọc `IDispatch` an toàn bằng RAII (`VariantClear`, release COM pointer khi drop).
  - Đọc `Selection.Range.Font.Size`, tắt `ScreenUpdating` khi chèn và bật lại trong `Drop`/cleanup.
  - Hỗ trợ 2 chế độ: **Inline** (`<m:oMath>`) và **Display** (`<m:oMathPara>` căn giữa).
- **Acceptance Criteria**:
  - Độ trễ từ lúc bấm Chèn đến khi `OMath` hiện trong Word **≤ 100ms** (khi Word đang mở).
  - Tự động khớp cỡ chữ tại vị trí con trỏ trong Word.
  - Không làm rò rỉ COM reference: đóng Word thoát sạch `WINWORD.EXE` khỏi Task Manager.

### FR-04: Chỉnh sửa Hai chiều (Round-trip Editing — v1.5)
- **Mô tả**: Đọc công thức `OMath` đang được chọn trong Word (`Selection.OMaths(1).Range.WordOpenXML`) đưa ngược vào editor GPUI để sửa, sau đó cập nhật lại đúng vị trí trong Word.
- **Acceptance Criteria**:
  - Giữ nguyên vị trí con trỏ và định dạng đoạn văn xung quanh sau khi cập nhật.

### FR-05: Tích hợp Microsoft PowerPoint (v1.5)
- **Mô tả**: Qua `PowerPoint.Application` trên STA COM thread: chèn OMML vào `TextRange` đang chọn (Office 2016+/365) hoặc chèn ảnh vector SVG/PNG DPI cao căn giữa slide.
- **Acceptance Criteria**:
  - Tự nhận diện cỡ chữ của TextBox đang chọn; nếu không chọn TextBox, đặt công thức vào giữa slide hiện hành.

### FR-06: Xử lý & Chuyển đổi Hàng loạt trong Word (Batch Operations — v1.5)
- **Mô tả**: Quét tài liệu hoặc vùng chọn trong Word: chuyển `$...$`/`$$...$$` ↔ `OMath`, hoặc đổi cỡ chữ/màu sắc tất cả công thức cùng lúc.
- **Acceptance Criteria**:
  - Hiển thị preview số lượng công thức trước khi chạy và bọc toàn bộ thao tác vào **1 bước Undo** (`Word.Application.UndoRecord.StartCustomRecord`).
  - Có heuristic lọc ký hiệu tiền tệ (`$50`, `$100`) để không chuyển nhầm.

### FR-07: Thư viện Mẫu, Lịch sử & Phím tắt Tùy chỉnh
- **Mô tả**: Lưu lịch sử và snippet cục bộ bằng **`rusqlite`** (SQLite nhúng) hoặc JSON trong `%APPDATA%\OpenMathWord`; hỗ trợ gán phím tắt (`gpui::Action` / Keymap) và lệnh gõ tắt.
- **Acceptance Criteria**:
  - Dữ liệu 100% cục bộ, có Export/Import JSON.

### FR-08: Word Ribbon Add-in Gọn nhẹ (v2.0)
- **Mô tả**: COM Add-in nhỏ gọn (C# hoặc Rust COM DLL) đăng ký ở `HKCU\Software\Microsoft\Office\Word\Addins` thêm tab "OpenMath" trên Ribbon Word và gửi lệnh tới app GPUI đang chạy qua Windows Named Pipe (`\\.\pipe\openmathword`).
- **Acceptance Criteria**:
  - Cài/gỡ ngay từ Cài đặt app không cần Admin; không làm chậm khởi động Word quá `200ms`.

### FR-09: Đóng gói & Cập nhật Minh bạch
- **Mô tả**: Phát hành trên GitHub Releases dạng **1 file Portable `.exe`/`.zip`** và **NSIS per-user installer** (`%LOCALAPPDATA%`).
- **Acceptance Criteria**:
  - Cập nhật là tùy chọn (opt-in), luôn kiểm tra chữ ký/hash `SHA-512` trước khi thay thế file chạy.

### FR-10: Xuất Đa định dạng ra Clipboard / File
- **Mô tả**: Copy hoặc lưu file: LaTeX, MathML Core, OMML XML, SVG (qua `typst`) và PNG HiDPI (qua `resvg`, tùy chọn nền trong suốt/trắng, 150–600 DPI).
- **Acceptance Criteria**:
  - Dán mượt vào Word, PowerPoint, Google Docs, Notion, Obsidian, Canva.

---

## 5. Yêu cầu Phi chức năng (Non-Functional Requirements)

| Nhóm | Yêu cầu cụ thể |
| :--- | :--- |
| **Hiệu năng (Native GPU)** | - Thời gian khởi động lạnh (cold start): **< 250ms**.<br>- RAM lúc nghỉ: **< 50 MB** (lúc render preview: **< 100 MB**).<br>- Dung lượng bản portable / bộ cài: **~10 – 20 MB**.<br>- Độ trễ chèn công thức vào Word: **≤ 100ms**. |
| **Bảo mật & An toàn Bộ nhớ** | - Lập trình bằng Rust với `#[forbid(unsafe_code)]` ở tất cả crate logic (`omml`, `preview`, `storage`); chỉ cô lập `unsafe` FFI/COM tối thiểu trong `crates/office-win` kèm wrapper RAII.<br>- **Không bao giờ** gọi shell (`cmd.exe` / `powershell.exe`) để chèn công thức.<br>- Không thu thập `machineId`, không telemetry, không mở socket mạng công cộng. |
| **Ký số & Tin cậy** | - Build minh bạch trên **GitHub Actions** kèm `SHA256SUMS.txt` và GitHub Artifact Attestations.<br>- Khuyến nghị đăng ký ký số Authenticode miễn phí cho Open Source qua **SignPath.io** để tránh SmartScreen và vượt qua Word Trust Center. |
| **Pháp lý & Clean-Room** | - Chỉ nhúng font giấy phép **SIL OFL** / **MIT** (*New Computer Modern Math*, *STIX Two Math*, *Latin Modern Math*) hoặc dùng *Cambria Math* có sẵn trên Windows.<br>- Kiểm tra tương thích giấy phép toàn bộ dependency bằng `cargo-deny`. |
| **Tương thích** | - Windows 10 (1903+) & Windows 11 (x64, ARM64).<br>- Microsoft Office 2016, 2019, 2021, 2024 và Microsoft 365 (cả Office 32-bit và 64-bit). |

---

## 6. Kiến trúc & Tech Stack Rust + GPUI Kit

### 6.1. Bộ Crate Cốt lõi Đề xuất

| Lớp | Crate đề xuất | Vai trò |
| :--- | :--- | :--- |
| **UI Framework** | `gpui-kit` (`0.13.x`, kèm `gpui` & `gpui-component`) | Cửa sổ Win32, DirectX/DirectWrite GPU rendering, Input, Tabs, Buttons, Modal, Theme, Keybindings. |
| **LaTeX → MathML / AST** | `pulldown-latex` (hoặc `math-core`) | Pull-parser LaTeX tốc độ cao, tách luồng sự kiện (`Event`) để sinh MathML Core và OMML. |
| **XML / OMML Serializer** | `quick-xml` | Đọc/ghi XML `<m:oMath>` & `WordOpenXML` cực nhanh, không cấp phát thừa. |
| **GPU Math Preview** | `mitex` + `typst` / `typst-svg` + `resvg` | Biên dịch LaTeX sang bố cục toán chuẩn Typst, xuất SVG/raster PNG HiDPI để hiển thị mượt trong GPUI. |
| **Office COM Bridge** | `windows` (Microsoft official crate) | `CoInitializeEx(COINIT_APARTMENTTHREADED)`, `GetActiveObject`, `IDispatch` gọi `Word.Application` & `PowerPoint.Application`. |
| **Lưu trữ cục bộ** | `rusqlite` (`bundled`) + `serde` / `serde_json` | Lưu lịch sử, snippet cá nhân, cấu hình phím tắt trong `%APPDATA%\OpenMathWord`. |

### 6.2. Sơ đồ Kiến trúc Luồng Dữ liệu

```mermaid
flowchart TD
    UI["GPUI Kit UI Thread (Win32 + DirectX/DirectWrite)"] -->|"Live Input / Keymap"| Preview["Preview Engine (mitex + typst + resvg)"]
    Preview -->|"HiDPI Image / SVG"| UI
    UI -->|"LaTeX / AST"| Omml["OMML Converter (pulldown-latex + quick-xml)"]
    Omml -->|"WordOpenXML m:oMath"| UI
    UI -->|"Bounded Channel (OfficeCmd)"| Sta["Dedicated STA COM Thread (windows crate)"]
    Sta -->|"IDispatch / Selection.InsertXML"| Word["Microsoft Word & PowerPoint"]
    UI <-->|"Read/Write Local"| Store["Local Storage (rusqlite + JSON)"]
    Addin["Word Ribbon Add-in (HKCU, v2.0)"] <-->|"Named Pipe"| UI
```

### 6.3. Mẫu `Cargo.toml` & Giao thức Nội bộ (`UI Thread ↔ STA COM Thread`)

```toml
# apps/desktop/Cargo.toml (tham khảo khởi tạo workspace)
[package]
name = "open-math-word"
version = "0.1.0"
edition = "2024"

[dependencies]
gpui-kit = "0.13.0"
pulldown-latex = "0.6"
quick-xml = "0.37"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
rusqlite = { version = "0.32", features = ["bundled"] }

[target.'cfg(windows)'.dependencies.windows]
version = "0.61"
features = [
  "Win32_Foundation",
  "Win32_System_Com",
  "Win32_System_Ole",
  "Win32_System_Variant",
]
```

```rust
// crates/office-win/src/protocol.rs — Giao tiếp an toàn giữa GPUI UI Thread và STA COM Thread
pub enum OfficeHost {
    Word,
    PowerPoint,
}

pub enum OfficeCommand {
    GetContext { host: OfficeHost },
    InsertOmml { host: OfficeHost, word_open_xml: String, display: bool },
    ReadSelectedOmml { host: OfficeHost },
    UpdateSelectedOmml { host: OfficeHost, word_open_xml: String },
}

pub enum OfficeReply {
    Context { running: bool, font_size_pt: f64, selection_has_omath: bool },
    Inserted { elapsed_ms: u64 },
    SelectedOmml { word_open_xml: Option<String> },
    Error(String),
}
```

### 6.4. Cấu trúc Thư mục Cargo Workspace

```text
open-math-word/
├── Cargo.toml                   # Cargo workspace root + pinned dependencies
├── Cargo.lock                   # BẮT BUỘC commit để khóa snapshot gpui-kit
├── crates/
│   ├── app/                     # Binary chính GPUI Kit (UI, Editor, Symbol Palette, Preview)
│   ├── omml/                    # Thuần Rust: LaTeX <-> MathML Core <-> OMML + 50+ unit tests
│   ├── preview/                 # Thuần Rust: mitex + typst + resvg render HiDPI cho GPUI
│   ├── office-win/              # Windows crate: Dedicated STA COM Thread + safe IDispatch wrapper
│   └── storage/                 # rusqlite + JSON export/import templates & history
├── packages/
│   └── word-addin/              # (v2.0) Word Ribbon COM Add-in (HKCU + Named Pipe)
├── tests/
│   └── fixtures/                # Bộ mẫu test Toán, Lý, Hóa, Tiếng Việt
└── .github/workflows/           # CI: cargo test, clippy, cargo-deny, build release + SHA-256
```

### 6.5. Lưu ý Kỹ thuật Quan trọng khi dùng GPUI Kit trên Windows
1. **Khóa chặt phiên bản `gpui-kit` bằng `Cargo.lock`**: Hệ sinh thái `gpui` / `gpui-kit` đang ở giai đoạn pre-1.0 và cập nhật rất nhanh theo Zed; luôn dùng đúng 1 phiên bản `gpui-kit` làm umbrella crate để tránh lệch version giữa `gpui` và `gpui-component`.
2. **Cô lập COM trên STA Thread riêng**: COM của Microsoft Word/Office yêu cầu mô hình **Single-Threaded Apartment (`COINIT_APARTMENTTHREADED`)**. Tuyệt đối không khởi tạo COM trên thread render chính của GPUI — hãy tạo một `std::thread::spawn` riêng gọi `CoInitializeEx`, giữ message loop hoặc chờ nhận `OfficeCommand` qua channel, rồi trả kết quả về `cx.spawn(...)` của GPUI.
3. **Kiểm thử sớm Windows IME tiếng Việt**: Vì GPUI tự quản lý text input trên Win32/DirectWrite, cần test ngay từ MVP v1.0 việc nhập tiếng Việt qua **Unikey / Windows Vietnamese Telex IME** vào ô nhập LaTeX để đảm bảo không bị nuốt dấu hoặc lỗi composition.

---

## 7. Kế hoạch Kiểm thử & Tiêu chí Nghiệm thu (Definition of Done)

1. **Unit Test OMML & Preview (`cargo test`)**:
   - Tối thiểu **50 biểu thức chuẩn** (phân số lồng, ma trận, `cases`, tích phân cận, giới hạn, tập hợp, Hóa học, tiếng Việt `\text{...}`) chuyển đổi ra `<m:oMath>` hợp lệ và render preview không panic.
2. **Integration Test trên Microsoft Office thật**:
   - Chèn thành công cả **Inline** và **Display** trên **Word 2016, 2019/2021 và Microsoft 365** (cả bản 32-bit và 64-bit).
   - Mở file `.docx` đã chèn công thức trên một máy sạch (chưa cài OpenMathWord): Word vẫn hiển thị sắc nét và cho phép nhấp vào sửa công thức bình thường.
3. **Kiểm thử IME Tiếng Việt & Stability**:
   - Gõ liên tục tiếng Việt có dấu bằng Telex/VNI trong GPUI Input không lỗi dấu.
   - Chèn liên tiếp 100 công thức không tăng RAM bất thường, không rò rỉ COM object và `WINWORD.EXE` tắt sạch khi đóng Word.
4. **Kiểm thử Đóng gói & An toàn**:
   - `cargo clippy --all-targets -- -D warnings` và `cargo deny check` pass 100%.
   - Chạy bản portable hoặc cài đặt/gỡ sạch sẽ trên tài khoản Windows **Standard User (không có quyền Admin)**.
