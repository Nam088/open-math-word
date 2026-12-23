# OpenMathWord

**Tiếng Việt** | [English](README.md)

**Gõ công thức Toán, Lý, Hóa thật nhanh rồi chèn thẳng vào Word.** Miễn phí, mã nguồn mở, chạy trên Windows và macOS.

Công thức được chèn vào Word và PowerPoint dưới dạng **công thức gốc của Word**: vẫn sửa được ngay trong Word, in sắc nét, gửi cho người khác không bị lỗi font hay biến thành ảnh mờ.

## Tải về

Vào trang **[Releases](https://github.com/Nam088/open-math-word/releases)** và tải bản mới nhất:

| Máy | Tệp cần tải |
| --- | --- |
| macOS (chip Apple M1 trở lên) | `OpenMathWord-…-macos-arm64.dmg` |
| Windows 10/11 (64 bit) | `OpenMathWord-…-windows-x64.exe` (hoặc bản `.zip` không cần cài) |

**Lần đầu mở trên macOS:** ứng dụng chưa được Apple chứng nhận, nên macOS sẽ chặn. Bấm chuột phải vào OpenMathWord, chọn **Open**, rồi chọn **Open** lần nữa. Nếu vẫn bị chặn, vào **System Settings → Privacy & Security** và bấm **Open Anyway**.

**Lần đầu mở trên Windows:** nếu hiện cảnh báo SmartScreen, bấm **More info** rồi **Run anyway**.

## Bắt đầu trong 1 phút

1. Mở Word và đặt con trỏ ở chỗ cần chèn công thức.
2. Mở OpenMathWord và gõ công thức: bấm các nút trên ribbon, gõ trực tiếp vào khung 2D, hoặc gõ mã LaTeX ở khung bên dưới.
3. Bấm **Chèn vào Word** (hoặc **Ctrl+Enter**, trên Mac là **Cmd+Enter**). Xong.

Muốn sửa một công thức đã chèn: chọn nó trong Word, bấm **Đọc từ Word**. Sửa xong, bấm mũi tên cạnh nút **Chèn vào Word** và chọn **Cập nhật phương trình đang chọn**.

## Làm được gì

### Toán
* Phân số, căn, mũ, chỉ số, tích phân, tổng, giới hạn, ma trận, hệ phương trình, ngoặc tự giãn… đều có nút bấm sẵn trên **10 tab ribbon**.
* **Soạn trực tiếp trên công thức** như khi viết tay: bấm vào đâu sửa ở đó, Tab để nhảy sang ô kế tiếp.
* Công thức **nhiều dòng**, căn trái, giữa, phải, **đánh số** (1), (2)…
* **Vẽ đồ thị** hàm số (kể cả hàm ẩn). Bật **Chuẩn đề thi** để có hình nét đen như đề in: trục Oxy, gốc O, giá trị đặc biệt (½, √2…), đường gióng, tiệm cận nét đứt.
* **Bảng biến thiên** tự tính từ hàm số, hoặc **nhập tay** từng dòng (được ghi chữ như 2m − 1, để trống ô bằng `?`).
* **Bảng xét dấu**: xét dấu **f(x)** để giải bất phương trình (nghiệm ghi 0, điểm loại trừ ghi ||), hoặc xét dấu đạo hàm f′(x).
* Chữ đẹp kiểu sách giáo khoa: dùng font STIX Two Math có sẵn trong app, hoặc Cambria Math, Times New Roman.
* Chọn font **Times New Roman** thì công thức chèn vào Word (Windows) in ra giống kiểu MathType: chữ Times, biến in nghiêng, số và hàm số in đứng.

### Hóa học
* Gõ công thức hóa học nhanh với `\ce{...}`, ví dụ `\ce{2H2 + O2 -> 2H2O}`: chỉ số, điện tích, mũi tên, điều kiện phản ứng.
* **Phương trình oxi hóa khử** có đường nối "nhường e / nhận e" giữa các nguyên tử: tab **Lý & Hóa → Oxi hóa khử**.
* Phương trình dài có thể xuống dòng (dán được cả `\begin{multline*} … \end{multline*}` từ tài liệu LaTeX).

### Vật lý
* **Đồ thị theo thời gian**: gõ `x(t) = 4cos(2t + π/3)` là trục tự đổi thành t và x. Có sẵn mẫu dao động điều hòa, tắt dần, điện xoay chiều, phóng xạ.
* **Sơ đồ vật lý** (tab **Công cụ → Sơ đồ vật lý**), chia theo 5 môn, vẽ theo kiểu sách giáo khoa và dán thẳng vào Word:
  * **Mạch điện**: điện trở, biến trở, đèn, nguồn, khóa K, ampe kế, vôn kế, tụ, cuộn cảm, điốt, LED, cầu chì, động cơ, điện kế, dây chéo không nối. Dây tự hút vào chân linh kiện và tự thêm chấm nối. Có 6 mạch mẫu.
  * **Cơ học**: con lắc đơn, con lắc đôi, con lắc lò xo treo và nằm ngang, ròng rọc cố định, ròng rọc động, máy Atwood, mặt phẳng nghiêng có các vectơ lực.
  * **Quang học**: thấu kính hội tụ, thấu kính phân kì (dựng ảnh bằng tia đặc biệt), gương phẳng, gương cầu lõm, khúc xạ ánh sáng, lăng kính.
  * **Sóng**: sóng ngang (λ, A, v), sóng dừng trên dây (nút, bụng).
  * **Điện từ**: điện trường điện tích điểm, đường sức hai điện tích, điện trường đều giữa hai bản tụ, từ trường quanh dây dẫn thẳng, máy biến áp.
  * Bấm vào hình mẫu để **sửa nhãn** (gõ cách nhau dấu phẩy, `m_1` ra chỉ số dưới), **đổi góc** α, i, **lật ngang**. Kéo thêm lò xo, vectơ lực, tia sáng, chữ hay tên điểm A, B, M, N vào bất cứ đâu.
  * Bấm **Sao chép để dán vào Word** rồi dán vào bài.

### Tiện ích
* **Nhiều tab**: soạn nhiều công thức cùng lúc, mỗi tab giữ công thức và cách hiển thị riêng.
* **Chuột phải** vào vùng soạn để thấy mọi thao tác: chép, dán, chép dạng LaTeX/MathML, chèn vào Word, căn lề, đánh số…
* **Thư viện mẫu** để lưu công thức hay dùng, và **lịch sử** các công thức đã chèn.
* **Chuyển công thức MathType cũ** trong file `.docx` sang công thức Word.
* Xuất ảnh **SVG, PNG, PDF**. Chèn được vào cả **PowerPoint**.
* Giao diện tiếng Việt và tiếng Anh, có chế độ sáng, tối, tương phản cao.

## Phím tắt hay dùng

| Phím | Tác dụng |
| --- | --- |
| Ctrl/Cmd+Enter | Chèn công thức vào Word |
| Ctrl/Cmd+Shift+C | Sao chép dạng công thức Word (OMML) |
| Ctrl/Cmd+T | Mở tab công thức mới |
| Ctrl/Cmd+Z | Hoàn tác |
| Tab | Nhảy sang ô trống kế tiếp |
| `\` | Gõ lệnh nhanh, ví dụ `\alpha`, `\frac` |
| Chuột phải | Mở menu thao tác |

Trong trình vẽ sơ đồ: **W** để vẽ dây, **R** để xoay, **Delete** để xóa, **Esc** để quay lại chế độ chọn.

## Câu hỏi thường gặp

**Bấm "Chèn vào Word" trên Mac mà không có gì xảy ra?**
Lần đầu chèn, macOS sẽ hỏi quyền cho OpenMathWord điều khiển Word. Hãy bấm **OK**. Nếu đã lỡ từ chối, vào **System Settings → Privacy & Security → Automation** (và **Accessibility**) rồi bật quyền cho OpenMathWord.

**Thanh trạng thái báo "Mất kết nối · Word"?**
Hãy mở Word và mở sẵn một tài liệu. App sẽ tự kết nối lại.

**Công thức chèn vào có sửa được trong Word không?**
Có. Đây là công thức gốc của Word, không phải ảnh. Riêng sơ đồ mạch điện được chèn dưới dạng ảnh.

**Có cần mạng không?**
Không. Mọi thứ chạy trên máy của bạn.

## Góp ý và báo lỗi

Gửi góp ý hoặc báo lỗi tại **[GitHub Issues](https://github.com/Nam088/open-math-word/issues)**. Nếu được, hãy kèm ảnh chụp màn hình và mã LaTeX của công thức bị lỗi.

## Dành cho nhà phát triển

Hướng dẫn build từ mã nguồn, kiến trúc và cách chạy kiểm thử nằm trong [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
