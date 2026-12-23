# Danh sách biểu thức cần test khi chèn vào Word và in ra giấy

Tổng cộng 81 biểu thức, chia theo 11 nhóm. Mục tiêu: công thức chèn từ OpenMath Word ở chế độ font **Times New Roman** khi in ra giấy phải giống MathType.

## Cách test

1. Trong app, chọn font công thức **Times New Roman**.
2. Dán từng biểu thức ở cột LaTeX vào ô soạn, bấm **Chèn** vào Word (hoặc **Sao chép OMML** rồi dán vào Word).
3. Xuất Word ra PDF hoặc in thử, đối chiếu với cột "Cần kiểm tra".
4. Nếu có bản MathType cùng biểu thức, đặt cạnh nhau để so.
5. Ghi kết quả vào cột cuối: ✅ đạt, ❌ lỗi (ghi chú ngắn lỗi gì).

Quy ước chung của kiểu MathType cần thấy ở mọi biểu thức:

* Chữ biến Latin in nghiêng (x, y, a, b); số, chữ Hy Lạp, tên hàm (sin, log, lim) in đứng.
* Có khoảng cách quanh = + − × ≤ ≥ ∈ ∪ ⇒ ∥ ∽; dấu trừ đứng đầu (−b, −2, −∞) viết liền.
* Dấu trừ là dấu dài "−", không phải gạch nối "-".
* Số thập phân dùng dấu phẩy và viết liền: 1,5 và 2,25.

Lưu ý: trên Mac, bản hiện tại chỉ ra kiểu Times khi dùng **Sao chép OMML**; nút **Chèn** trên Mac vẫn cho ra Cambria Math. Trên Windows cả hai cách đều ra kiểu Times.

## 1. Số và phép tính cơ bản

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 1 | `y = x^3 - 3x + 1,5` | Dấu phẩy thập phân 1,5 liền, có khoảng cách quanh = + −, dấu trừ dài | |
| 2 | `0,25 + 1,75 = 2` | Số thập phân Việt Nam, không chèn khoảng sau dấu phẩy | |
| 3 | `x = -2` | Dấu trừ đầu số liền với 2 | |
| 4 | `a \cdot b = 12, \; a \times b` | Dấu nhân chấm giữa và dấu × | |
| 5 | `15 : 3 = 5` | Dấu chia hai chấm | |
| 6 | `x \ne 1, \; x \le 2, \; x \ge -3` | Các dấu ≠ ≤ ≥ có khoảng cách | |
| 7 | `a \approx 3,14` | Dấu xấp xỉ | |
| 8 | `\|x - 1\| + \|x + 2\| = 5` | Trị tuyệt đối | |
| 9 | `x \pm \sqrt{2}` | Dấu ± | |
| 10 | `50\%` | Phần trăm | |
| 11 | `30^\circ` | Độ | |

## 2. Phân số và căn

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 12 | `\frac{1}{2} + \frac{3}{4} = \frac{5}{4}` | Gạch phân số, tử mẫu cân giữa | |
| 13 | `x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}` | Công thức nghiệm: −b liền, căn phủ hết b² − 4ac, số mũ không chạm nét căn | |
| 14 | `\frac{1}{1 + \frac{1}{x}}` | Phân số lồng nhau | |
| 15 | `\sqrt{2}, \; \sqrt[3]{x}, \; \sqrt[n]{a^m}` | Căn bậc hai, bậc ba, bậc n: chỉ số căn đúng vị trí | |
| 16 | `\sqrt{x^2 + 1}` | Căn chứa số mũ | |
| 17 | `\dfrac{2x - 1}{x + 1}` | Phân số cỡ lớn | |
| 18 | `\tfrac{1}{2}x` | Phân số cỡ nhỏ | |
| 19 | `\binom{n}{k} = C_n^k` | Tổ hợp | |

## 3. Số mũ, chỉ số, lũy thừa

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 20 | `x^2, \; x^{10}, \; x^{-1}` | Số mũ nhiều chữ số, mũ âm | |
| 21 | `a_1, \; a_{n+1}, \; u_n` | Chỉ số dưới | |
| 22 | `x_1^2 + x_2^2` | Mũ và chỉ số cùng lúc, thẳng hàng | |
| 23 | `e^{-x^2}` | Mũ chứa mũ | |
| 24 | `2^{x+1} = 8` | Phương trình mũ | |
| 25 | `f'(x), \; f''(x)` | Đạo hàm phẩy | |

## 4. Hàm số, đạo hàm, giới hạn

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 26 | `f'(x) = 3x^2 - 6x` | Đạo hàm | |
| 27 | `\lim_{x \to +\infty} \frac{2x - 1}{x + 1} = 2` | Giới hạn: x → +∞ nằm dưới lim | |
| 28 | `\lim_{x \to 0} \frac{\sin x}{x} = 1` | lim và sin in đứng, x nghiêng | |
| 29 | `\log_2 8 = 3, \; \ln e = 1` | log có cơ số, ln in đứng | |
| 30 | `\sin^2 x + \cos^2 x = 1` | sin cos in đứng, mũ 2 sau tên hàm | |
| 31 | `\tan x = \frac{\sin x}{\cos x}` | tan | |
| 32 | `\cot \alpha` | cot với chữ Hy Lạp | |
| 33 | `y = \frac{ax + b}{cx + d}` | Hàm phân thức | |
| 34 | `D = \mathbb{R} \backslash \{1\}` | Tập ℝ nét kép, dấu \ và ngoặc nhọn | |
| 35 | `\max_{[0;2]} f(x) = 4` | max có chỉ số dưới | |

## 5. Tích phân, tổng, tích

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 36 | `\int_0^1 f(x)\,dx = 2,25` | Dấu tích phân, cận 0 và 1, khoảng trước dx | |
| 37 | `\int x^2 \, dx = \frac{x^3}{3} + C` | Nguyên hàm | |
| 38 | `\int_{-\infty}^{+\infty} e^{-x^2} \, dx = \sqrt{\pi}` | Cận vô cực | |
| 39 | `\iint_D f(x,y)\,dx\,dy` | Tích phân kép | |
| 40 | `\sum_{k=1}^{n} k = \frac{n(n+1)}{2}` | Tổng sigma, cận trên dưới | |
| 41 | `\prod_{i=1}^{n} a_i` | Tích | |
| 42 | `\left. F(x) \right\|_0^1` | Thế cận | |

## 6. Tập hợp, logic, khoảng

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 43 | `x \in (-\infty; 2] \cup [3; +\infty)` | Khoảng nửa mở, ∪, dấu chấm phẩy kiểu Việt Nam | |
| 44 | `A \cap B = \varnothing` | Giao, tập rỗng | |
| 45 | `A \subset B, \; x \notin A` | Tập con, không thuộc | |
| 46 | `\mathbb{N} \subset \mathbb{Z} \subset \mathbb{Q} \subset \mathbb{R}` | Các tập số nét kép | |
| 47 | `\forall x \in \mathbb{R}, \; \exists y` | Với mọi, tồn tại | |
| 48 | `P \Rightarrow Q, \; P \Leftrightarrow Q` | Suy ra, tương đương | |
| 49 | `\{x \in \mathbb{R} \mid x > 0\}` | Tập hợp có điều kiện | |

## 7. Hệ phương trình, ma trận

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 50 | `\begin{cases} x + y = 3 \\ 2x - y = 0 \end{cases}` | Hệ phương trình: ngoặc nhọn trái cao đủ hai dòng | |
| 51 | `\begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}` | Hàm từng khúc, hai cột thẳng hàng | |
| 52 | `\left[ \begin{array}{l} x = 1 \\ x = 2 \end{array} \right.` | Ngoặc vuông hoặc (tuyển nghiệm) | |
| 53 | `\begin{aligned} x &= 2 \\ y &= 3 \end{aligned}` | Căn thẳng dấu =, có khoảng cách quanh = | |
| 54 | `\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}` | Ma trận ngoặc tròn | |
| 55 | `\begin{vmatrix} a & b \\ c & d \end{vmatrix} = ad - bc` | Định thức | |

## 8. Hình học

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 56 | `AB \parallel CD` | Song song ∥ có khoảng cách | |
| 57 | `AB \perp CD` | Vuông góc | |
| 58 | `\triangle ABC \backsim \triangle DEF` | Đồng dạng ∽ | |
| 59 | `\widehat{ABC} = 90^\circ` | Góc có mũ rộng phủ cả ABC | |
| 60 | `\overrightarrow{AB} + \overrightarrow{BC} = \overrightarrow{AC}` | Vectơ mũi tên phủ hết hai chữ | |
| 61 | `\vec{a} \cdot \vec{b} = 0` | Vectơ một chữ | |
| 62 | `\overline{AB}` | Gạch trên | |
| 63 | `\overset\frown{AB}` | Cung AB | |
| 64 | `S = \pi r^2, \; V = \frac{4}{3}\pi R^3` | π in đứng | |
| 65 | `\cos \widehat{A} = \frac{b^2 + c^2 - a^2}{2bc}` | Định lý côsin | |

## 9. Chữ Hy Lạp, chữ thường trong công thức

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 66 | `\alpha + \beta = \pi` | Chữ Hy Lạp in đứng (kiểu MathType) | |
| 67 | `\Delta = b^2 - 4ac` | Delta hoa | |
| 68 | `\varphi, \; \theta, \; \lambda, \; \omega` | Các chữ Hy Lạp hay dùng | |
| 69 | `\text{khi } x > 0` | Chữ tiếng Việt in đứng, có dấu cách | |
| 70 | `\mathbf{v} = \mathrm{const}` | Chữ đậm, chữ đứng | |

## 10. Hoá học, vật lý

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 71 | `\ce{2H2 + O2 -> 2H2O}` | Dấu + và → có khoảng cách, chỉ số dưới đúng | |
| 72 | `\ce{SO4^2-}` | Điện tích 2− dùng dấu trừ | |
| 73 | `\ce{N2 + 3H2 <=> 2NH3}` | Mũi tên thuận nghịch | |
| 74 | `\ce{CaCO3 ->[t^\circ] CaO + CO2 ^}` | Điều kiện trên mũi tên, khí bay lên | |
| 75 | `x \xrightarrow{t^\circ} y` | Mũi tên có chữ, khoảng cách hai bên | |
| 76 | `v = \frac{s}{t}, \; F = ma` | Công thức vật lý | |
| 77 | `E = mc^2` | Mũ cuối dòng | |

## 11. Ngoặc tự giãn

| # | LaTeX | Cần kiểm tra | Kết quả |
|---:|---|---|:---:|
| 78 | `\left( \frac{a}{b} \right)^2` | Ngoặc tròn cao bằng phân số | |
| 79 | `\left[ \frac{1}{2}; 3 \right]` | Ngoặc vuông giãn | |
| 80 | `\left\{ \frac{1}{2} \right\}` | Ngoặc nhọn giãn | |
| 81 | `\left\| \frac{x}{2} \right\|` | Trị tuyệt đối giãn | |

## Lỗi đã biết và tình trạng (14/12/2026)

Đã chạy cả danh sách qua bộ chuyển đổi của app ở chế độ Times và xem ảnh xuất ra. Các lỗi tìm thấy đều đã sửa:

| Biểu thức | Lỗi cũ | Tình trạng |
|---|---|---|
| #74 `\ce{CaCO3 ->[t^\circ] ...}` | Khi chèn Word, chữ `[t\circ]` hiện nguyên văn | Đã sửa: t° nằm trên mũi tên |
| #5 `15 : 3 = 5` | Dấu chia không có khoảng cách | Đã sửa |
| #25, #26 `f'(x)` | Dấu nháy thẳng ', f′′ bị hở | Đã sửa: dùng dấu ′, hai dấu sát nhau |
| #13 Công thức nghiệm | Trong căn `b²−4ac` không có khoảng cách | Đã sửa |
| #15 `\sqrt[3]{x}` | Chỉ số căn nằm tách rời | Đã sửa: nép vào góc căn |
| #36 đến #39 Tích phân | Dấu ∫ nhỏ, cận đè lên dấu | Đã sửa: ∫ cỡ lớn, cận nằm bên phải |
| #66 đến #68 Chữ Hy Lạp | Ảnh xuất in nghiêng, Word in đứng | Đã sửa: cả hai đều in đứng như MathType |
| #58 `\triangle` | △ to hơn chữ hoa | Đã sửa |
| #34 `\mathbb{R} \backslash \{1\}` | Khoảng quanh dấu \ quá rộng | Đã thu hẹp; giữa \ và { vẫn hơi thưa, cần xem bản in |

Các mục trên đã được kiểm tra trên ảnh do app xuất ra và trên cấu trúc OMML, **chưa** kiểm tra trên Word thật.
