use openmath_domain::{SymbolCategory, SymbolItem};

const SYMBOLS: &[SymbolItem] = &[
    // =========================================================================
    // Cơ bản (Basic)
    // =========================================================================
    SymbolItem {
        id: "frac",
        category: SymbolCategory::Basic,
        display: "a/b",
        template: "\\frac{}{}",
        tooltip: "Phân số (\\frac{a}{b})",
    },
    SymbolItem {
        id: "dfrac",
        category: SymbolCategory::Basic,
        display: "A/B",
        template: "\\dfrac{}{}",
        tooltip: "Phân số cỡ lớn (\\dfrac{a}{b})",
    },
    SymbolItem {
        id: "sqrt",
        category: SymbolCategory::Basic,
        display: "√x",
        template: "\\sqrt{}",
        tooltip: "Căn bậc hai (\\sqrt{x})",
    },
    SymbolItem {
        id: "nthroot",
        category: SymbolCategory::Basic,
        display: "ⁿ√x",
        template: "\\sqrt[]{}",
        tooltip: "Căn bậc n (\\sqrt[n]{x})",
    },
    SymbolItem {
        id: "sup",
        category: SymbolCategory::Basic,
        display: "xⁿ",
        template: "^{}",
        tooltip: "Số mũ (x^{n})",
    },
    SymbolItem {
        id: "sub",
        category: SymbolCategory::Basic,
        display: "xₙ",
        template: "_{}",
        tooltip: "Chỉ số dưới (x_{n})",
    },
    SymbolItem {
        id: "sub_sup",
        category: SymbolCategory::Basic,
        display: "xₙᵐ",
        template: "_{}^{}",
        tooltip: "Chỉ số dưới và số mũ (x_{n}^{m})",
    },
    SymbolItem {
        id: "binom",
        category: SymbolCategory::Basic,
        display: "Cₙᵏ",
        template: "\\binom{n}{k}",
        tooltip: "Tổ hợp chập k của n (\\binom{n}{k})",
    },
    SymbolItem {
        id: "pm",
        category: SymbolCategory::Basic,
        display: "±",
        template: "\\pm",
        tooltip: "Cộng trừ (\\pm)",
    },
    SymbolItem {
        id: "mp",
        category: SymbolCategory::Basic,
        display: "∓",
        template: "\\mp",
        tooltip: "Trừ cộng (\\mp)",
    },
    SymbolItem {
        id: "cdot",
        category: SymbolCategory::Basic,
        display: "·",
        template: "\\cdot",
        tooltip: "Dấu nhân chấm / Tích vô hướng (\\cdot)",
    },
    SymbolItem {
        id: "times",
        category: SymbolCategory::Basic,
        display: "×",
        template: "\\times",
        tooltip: "Dấu nhân chéo / Tích có hướng (\\times)",
    },
    SymbolItem {
        id: "div",
        category: SymbolCategory::Basic,
        display: "÷",
        template: "\\div",
        tooltip: "Phép chia (\\div)",
    },
    SymbolItem {
        id: "ast",
        category: SymbolCategory::Basic,
        display: "∗",
        template: "\\ast",
        tooltip: "Toán tử sao / Tích chập (\\ast)",
    },
    SymbolItem {
        id: "oplus",
        category: SymbolCategory::Basic,
        display: "⊕",
        template: "\\oplus",
        tooltip: "Tổng trực tiếp / XOR (\\oplus)",
    },
    SymbolItem {
        id: "otimes",
        category: SymbolCategory::Basic,
        display: "⊗",
        template: "\\otimes",
        tooltip: "Tích tenxơ (\\otimes)",
    },
    SymbolItem {
        id: "degree",
        category: SymbolCategory::Basic,
        display: "°",
        template: "^{\\circ}",
        tooltip: "Đơn vị độ (^{\\circ})",
    },
    SymbolItem {
        id: "prime",
        category: SymbolCategory::Basic,
        display: "′",
        template: "\\prime",
        tooltip: "Dấu phẩy đạo hàm / phút (\\prime)",
    },
    SymbolItem {
        id: "percent",
        category: SymbolCategory::Basic,
        display: "%",
        template: "\\%",
        tooltip: "Phần trăm (\\%)",
    },
    SymbolItem {
        id: "ldots",
        category: SymbolCategory::Basic,
        display: "…",
        template: "\\ldots",
        tooltip: "Ba chấm dưới (\\ldots)",
    },
    SymbolItem {
        id: "cdots",
        category: SymbolCategory::Basic,
        display: "⋯",
        template: "\\cdots",
        tooltip: "Ba chấm giữa (\\cdots)",
    },
    SymbolItem {
        id: "text_vi",
        category: SymbolCategory::Basic,
        display: "Văn bản",
        template: "\\text{}",
        tooltip: "Văn bản tiếng Việt (\\text{...})",
    },
    SymbolItem {
        id: "mathbf",
        category: SymbolCategory::Basic,
        display: "Đậm",
        template: "\\mathbf{}",
        tooltip: "Chữ in đậm (\\mathbf{...})",
    },
    SymbolItem {
        id: "quad",
        category: SymbolCategory::Basic,
        display: "Khoảng trắng",
        template: "\\quad",
        tooltip: "Khoảng trắng rộng (\\quad)",
    },
    // =========================================================================
    // Giải tích (Calculus)
    // =========================================================================
    SymbolItem {
        id: "int",
        category: SymbolCategory::Calculus,
        display: "∫",
        template: "\\int_{}^{}",
        tooltip: "Tích phân xác định (\\int_{a}^{b})",
    },
    SymbolItem {
        id: "int_indef",
        category: SymbolCategory::Calculus,
        display: "∫dx",
        template: "\\int f(x)\\,dx",
        tooltip: "Nguyên hàm / Tích phân bất định",
    },
    SymbolItem {
        id: "iint",
        category: SymbolCategory::Calculus,
        display: "∬",
        template: "\\iint_{D}",
        tooltip: "Tích phân bội hai (\\iint_{D})",
    },
    SymbolItem {
        id: "iiint",
        category: SymbolCategory::Calculus,
        display: "∭",
        template: "\\iiint_{V}",
        tooltip: "Tích phân bội ba (\\iiint_{V})",
    },
    SymbolItem {
        id: "oint",
        category: SymbolCategory::Calculus,
        display: "∮",
        template: "\\oint_{C}",
        tooltip: "Tích phân đường kín (\\oint_{C})",
    },
    SymbolItem {
        id: "sum",
        category: SymbolCategory::Calculus,
        display: "∑",
        template: "\\sum_{i=1}^{n}",
        tooltip: "Tổng Sigma (\\sum_{i=1}^{n})",
    },
    SymbolItem {
        id: "prod",
        category: SymbolCategory::Calculus,
        display: "∏",
        template: "\\prod_{i=1}^{n}",
        tooltip: "Tích Pi (\\prod_{i=1}^{n})",
    },
    SymbolItem {
        id: "coprod",
        category: SymbolCategory::Calculus,
        display: "∐",
        template: "\\coprod_{i=1}^{n}",
        tooltip: "Đối tích (\\coprod_{i=1}^{n})",
    },
    SymbolItem {
        id: "lim",
        category: SymbolCategory::Calculus,
        display: "lim ∞",
        template: "\\lim_{x \\to \\infty}",
        tooltip: "Giới hạn khi x tiến ra vô cực (\\lim_{x \\to \\infty})",
    },
    SymbolItem {
        id: "lim_zero",
        category: SymbolCategory::Calculus,
        display: "lim₀",
        template: "\\lim_{x \\to 0}",
        tooltip: "Giới hạn khi x tiến tới 0 (\\lim_{x \\to 0})",
    },
    SymbolItem {
        id: "limsup",
        category: SymbolCategory::Calculus,
        display: "lim sup",
        template: "\\limsup_{n \\to \\infty}",
        tooltip: "Giới hạn trên (\\limsup)",
    },
    SymbolItem {
        id: "liminf",
        category: SymbolCategory::Calculus,
        display: "lim inf",
        template: "\\liminf_{n \\to \\infty}",
        tooltip: "Giới hạn dưới (\\liminf)",
    },
    SymbolItem {
        id: "deriv",
        category: SymbolCategory::Calculus,
        display: "d/dx",
        template: "\\frac{d}{dx}",
        tooltip: "Đạo hàm bậc nhất (\\frac{d}{dx})",
    },
    SymbolItem {
        id: "deriv2",
        category: SymbolCategory::Calculus,
        display: "d²/dx²",
        template: "\\frac{d^{2}}{dx^{2}}",
        tooltip: "Đạo hàm bậc hai (\\frac{d^{2}}{dx^{2}})",
    },
    SymbolItem {
        id: "partial",
        category: SymbolCategory::Calculus,
        display: "∂f/∂x",
        template: "\\frac{\\partial }{\\partial x}",
        tooltip: "Đạo hàm riêng (\\frac{\\partial}{\\partial x})",
    },
    SymbolItem {
        id: "partial_sym",
        category: SymbolCategory::Calculus,
        display: "∂",
        template: "\\partial",
        tooltip: "Ký hiệu đạo hàm riêng (\\partial)",
    },
    SymbolItem {
        id: "nabla",
        category: SymbolCategory::Calculus,
        display: "∇",
        template: "\\nabla",
        tooltip: "Toán tử Nabla / Gradient (\\nabla)",
    },
    SymbolItem {
        id: "eval_bar",
        category: SymbolCategory::Calculus,
        display: "|ₐᵇ",
        template: "\\left. F(x) \\right|_{a}^{b}",
        tooltip: "Thế cận tích phân Newton-Leibniz",
    },
    SymbolItem {
        id: "bigcup",
        category: SymbolCategory::Calculus,
        display: "⋃",
        template: "\\bigcup_{i=1}^{n}",
        tooltip: "Hợp tổng quát (\\bigcup_{i=1}^{n})",
    },
    SymbolItem {
        id: "bigcap",
        category: SymbolCategory::Calculus,
        display: "⋂",
        template: "\\bigcap_{i=1}^{n}",
        tooltip: "Giao tổng quát (\\bigcap_{i=1}^{n})",
    },
    // =========================================================================
    // Ma trận & Hệ phương trình (Matrices)
    // =========================================================================
    SymbolItem {
        id: "cases",
        category: SymbolCategory::Matrices,
        display: "{Hệ PT",
        template: "\\begin{cases}  \\\\  \\end{cases}",
        tooltip: "Hệ phương trình / Hàm từng mảnh (\\begin{cases})",
    },
    SymbolItem {
        id: "cases3",
        category: SymbolCategory::Matrices,
        display: "{3 nhánh",
        template: "\\begin{cases}  \\\\  \\\\  \\end{cases}",
        tooltip: "Hàm từng mảnh 3 nhánh (\\begin{cases})",
    },
    SymbolItem {
        id: "aligned",
        category: SymbolCategory::Matrices,
        display: "Căn =",
        template: "\\begin{aligned} x + y &= 1 \\\\ x - y &= 0 \\end{aligned}",
        tooltip: "Căn thẳng hàng nhiều dòng theo dấu bằng (\\begin{aligned})",
    },
    SymbolItem {
        id: "gathered",
        category: SymbolCategory::Matrices,
        display: "Nhiều dòng",
        template: "\\begin{gathered}  \\\\  \\end{gathered}",
        tooltip: "Nhóm công thức nhiều dòng căn giữa (\\begin{gathered})",
    },
    SymbolItem {
        id: "pmatrix",
        category: SymbolCategory::Matrices,
        display: "(2×2)",
        template: "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        tooltip: "Ma trận 2×2 ngoặc tròn (\\begin{pmatrix})",
    },
    SymbolItem {
        id: "bmatrix",
        category: SymbolCategory::Matrices,
        display: "[2×2]",
        template: "\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}",
        tooltip: "Ma trận 2×2 ngoặc vuông (\\begin{bmatrix})",
    },
    SymbolItem {
        id: "vmatrix",
        category: SymbolCategory::Matrices,
        display: "|2×2|",
        template: "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix}",
        tooltip: "Định thức 2×2 (\\begin{vmatrix})",
    },
    SymbolItem {
        id: "Vmatrix",
        category: SymbolCategory::Matrices,
        display: "‖M‖",
        template: "\\begin{Vmatrix} a & b \\\\ c & d \\end{Vmatrix}",
        tooltip: "Ma trận vạch kép (\\begin{Vmatrix})",
    },
    SymbolItem {
        id: "Bmatrix",
        category: SymbolCategory::Matrices,
        display: "{M}",
        template: "\\begin{Bmatrix} a & b \\\\ c & d \\end{Bmatrix}",
        tooltip: "Ma trận ngoặc nhọn (\\begin{Bmatrix})",
    },
    SymbolItem {
        id: "pmatrix3",
        category: SymbolCategory::Matrices,
        display: "(3×3)",
        template: "\\begin{pmatrix} a_{11} & a_{12} & a_{13} \\\\ a_{21} & a_{22} & a_{23} \\\\ a_{31} & a_{32} & a_{33} \\end{pmatrix}",
        tooltip: "Ma trận vuông 3×3 ngoặc tròn",
    },
    SymbolItem {
        id: "bmatrix3",
        category: SymbolCategory::Matrices,
        display: "[3×3]",
        template: "\\begin{bmatrix} a_{11} & a_{12} & a_{13} \\\\ a_{21} & a_{22} & a_{23} \\\\ a_{31} & a_{32} & a_{33} \\end{bmatrix}",
        tooltip: "Ma trận vuông 3×3 ngoặc vuông",
    },
    SymbolItem {
        id: "colvec",
        category: SymbolCategory::Matrices,
        display: "[v]₃",
        template: "\\begin{bmatrix} x \\\\ y \\\\ z \\end{bmatrix}",
        tooltip: "Vector cột 3 chiều",
    },
    SymbolItem {
        id: "linear_sys",
        category: SymbolCategory::Matrices,
        display: "{2 ẩn",
        template: "\\begin{cases} a_{1}x + b_{1}y = c_{1} \\\\ a_{2}x + b_{2}y = c_{2} \\end{cases}",
        tooltip: "Hệ hai phương trình bậc nhất hai ẩn",
    },
    SymbolItem {
        id: "vdots",
        category: SymbolCategory::Matrices,
        display: "⋮",
        template: "\\vdots",
        tooltip: "Ba chấm dọc trong ma trận (\\vdots)",
    },
    SymbolItem {
        id: "ddots",
        category: SymbolCategory::Matrices,
        display: "⋱",
        template: "\\ddots",
        tooltip: "Ba chấm chéo trong ma trận (\\ddots)",
    },
    SymbolItem {
        id: "array_lcr",
        category: SymbolCategory::Matrices,
        display: "Bảng lcr",
        template: "\\begin{array}{cc} a & b \\\\ c & d \\end{array}",
        tooltip: "Bảng căn cột tùy chọn (\\begin{array}{cc})",
    },
    SymbolItem {
        id: "substack",
        category: SymbolCategory::Calculus,
        display: "Xếp dòng",
        template: "\\substack{i=1 \\\\ i \\neq j}",
        tooltip: "Xếp nhiều dòng trong cận tổng/tích phân (\\substack)",
    },
    // =========================================================================
    // Hàm số & Dấu mũ / Vector (Functions)
    // =========================================================================
    SymbolItem {
        id: "boxed",
        category: SymbolCategory::Basic,
        display: "[Khung]",
        template: "\\boxed{}",
        tooltip: "Đóng khung công thức (\\boxed{...})",
    },
    SymbolItem {
        id: "cancel",
        category: SymbolCategory::Basic,
        display: "x̸",
        template: "\\cancel{}",
        tooltip: "Gạch chéo rút gọn (\\cancel{...})",
    },
    SymbolItem {
        id: "overbrace",
        category: SymbolCategory::Functions,
        display: "⏞x",
        template: "\\overbrace{}^{}",
        tooltip: "Ngoặc nhọn phía trên có nhãn (\\overbrace{a+b}^{n})",
    },
    SymbolItem {
        id: "underbrace",
        category: SymbolCategory::Functions,
        display: "⏟x",
        template: "\\underbrace{}_{}",
        tooltip: "Ngoặc nhọn phía dưới có nhãn (\\underbrace{a+b}_{n})",
    },
    SymbolItem {
        id: "overset",
        category: SymbolCategory::Functions,
        display: "ᵃb",
        template: "\\overset{}{}",
        tooltip: "Đặt ký hiệu lên trên (\\overset{top}{base})",
    },
    SymbolItem {
        id: "underset",
        category: SymbolCategory::Functions,
        display: "ₐb",
        template: "\\underset{}{}",
        tooltip: "Đặt ký hiệu xuống dưới (\\underset{bot}{base})",
    },
    SymbolItem {
        id: "pmod",
        category: SymbolCategory::Relations,
        display: "(mod n)",
        template: "\\pmod{n}",
        tooltip: "Đồng dư mô-đun (\\pmod{n})",
    },
    SymbolItem {
        id: "vec",
        category: SymbolCategory::Functions,
        display: "v⃗",
        template: "\\vec{}",
        tooltip: "Vector 1 ký tự (\\vec{v})",
    },
    SymbolItem {
        id: "overvec",
        category: SymbolCategory::Functions,
        display: "AB→",
        template: "\\overrightarrow{AB}",
        tooltip: "Vector hai điểm (\\overrightarrow{AB})",
    },
    SymbolItem {
        id: "overleftvec",
        category: SymbolCategory::Functions,
        display: "←AB",
        template: "\\overleftarrow{AB}",
        tooltip: "Mũi tên trái trên (\\overleftarrow{AB})",
    },
    SymbolItem {
        id: "widehat",
        category: SymbolCategory::Functions,
        display: "ÂBC",
        template: "\\widehat{ABC}",
        tooltip: "Góc hình học / Mũ rộng (\\widehat{ABC})",
    },
    SymbolItem {
        id: "hat",
        category: SymbolCategory::Functions,
        display: "x̂",
        template: "\\hat{}",
        tooltip: "Mũ đơn / Vector đơn vị (\\hat{i})",
    },
    SymbolItem {
        id: "overline",
        category: SymbolCategory::Functions,
        display: "x̄",
        template: "\\overline{x}",
        tooltip: "Gạch ngang trên / Trung bình / Liên hợp (\\overline{x})",
    },
    SymbolItem {
        id: "underline",
        category: SymbolCategory::Functions,
        display: "x̲",
        template: "\\underline{}",
        tooltip: "Gạch chân dưới (\\underline{x})",
    },
    SymbolItem {
        id: "widetilde",
        category: SymbolCategory::Functions,
        display: "x̃",
        template: "\\widetilde{}",
        tooltip: "Dấu ngã rộng trên (\\widetilde{x})",
    },
    SymbolItem {
        id: "dot",
        category: SymbolCategory::Functions,
        display: "ẋ",
        template: "\\dot{}",
        tooltip: "Chấm trên / Đạo hàm theo thời gian (\\dot{x})",
    },
    SymbolItem {
        id: "ddot",
        category: SymbolCategory::Functions,
        display: "ẍ",
        template: "\\ddot{}",
        tooltip: "Hai chấm trên / Gia tốc (\\ddot{x})",
    },
    SymbolItem {
        id: "sin",
        category: SymbolCategory::Functions,
        display: "sin",
        template: "\\sin{x}",
        tooltip: "Hàm sin (\\sin{x})",
    },
    SymbolItem {
        id: "cos",
        category: SymbolCategory::Functions,
        display: "cos",
        template: "\\cos{x}",
        tooltip: "Hàm cos (\\cos{x})",
    },
    SymbolItem {
        id: "tan",
        category: SymbolCategory::Functions,
        display: "tan",
        template: "\\tan{x}",
        tooltip: "Hàm tan (\\tan{x})",
    },
    SymbolItem {
        id: "cot",
        category: SymbolCategory::Functions,
        display: "cot",
        template: "\\cot{x}",
        tooltip: "Hàm cot (\\cot{x})",
    },
    SymbolItem {
        id: "arcsin",
        category: SymbolCategory::Functions,
        display: "arcsin",
        template: "\\arcsin{x}",
        tooltip: "Hàm lượng giác ngược arcsin (\\arcsin{x})",
    },
    SymbolItem {
        id: "arccos",
        category: SymbolCategory::Functions,
        display: "arccos",
        template: "\\arccos{x}",
        tooltip: "Hàm lượng giác ngược arccos (\\arccos{x})",
    },
    SymbolItem {
        id: "arctan",
        category: SymbolCategory::Functions,
        display: "arctan",
        template: "\\arctan{x}",
        tooltip: "Hàm lượng giác ngược arctan (\\arctan{x})",
    },
    SymbolItem {
        id: "sinh",
        category: SymbolCategory::Functions,
        display: "sinh",
        template: "\\sinh{x}",
        tooltip: "Hàm hypebol sinh (\\sinh{x})",
    },
    SymbolItem {
        id: "cosh",
        category: SymbolCategory::Functions,
        display: "cosh",
        template: "\\cosh{x}",
        tooltip: "Hàm hypebol cosh (\\cosh{x})",
    },
    SymbolItem {
        id: "log",
        category: SymbolCategory::Functions,
        display: "logₐ",
        template: "\\log_{a}{b}",
        tooltip: "Logarit cơ số a (\\log_{a}{b})",
    },
    SymbolItem {
        id: "ln",
        category: SymbolCategory::Functions,
        display: "ln",
        template: "\\ln{x}",
        tooltip: "Logarit tự nhiên (\\ln{x})",
    },
    SymbolItem {
        id: "exp",
        category: SymbolCategory::Functions,
        display: "exp",
        template: "\\exp(x)",
        tooltip: "Hàm mũ e^x (\\exp(x))",
    },
    SymbolItem {
        id: "max_fn",
        category: SymbolCategory::Functions,
        display: "max",
        template: "\\max_{x}",
        tooltip: "Giá trị lớn nhất (\\max_{x})",
    },
    SymbolItem {
        id: "min_fn",
        category: SymbolCategory::Functions,
        display: "min",
        template: "\\min_{x}",
        tooltip: "Giá trị nhỏ nhất (\\min_{x})",
    },
    SymbolItem {
        id: "argmax",
        category: SymbolCategory::Functions,
        display: "argmax",
        template: "\\operatorname*{argmax}_{x}",
        tooltip: "Đối số đạt cực đại (\\operatorname*{argmax}_{x})",
    },
    SymbolItem {
        id: "det",
        category: SymbolCategory::Functions,
        display: "det",
        template: "\\det(A)",
        tooltip: "Định thức ma trận (\\det(A))",
    },
    // =========================================================================
    // Hy Lạp (Greek)
    // =========================================================================
    SymbolItem {
        id: "alpha",
        category: SymbolCategory::Greek,
        display: "α",
        template: "\\alpha",
        tooltip: "Alpha (\\alpha)",
    },
    SymbolItem {
        id: "beta",
        category: SymbolCategory::Greek,
        display: "β",
        template: "\\beta",
        tooltip: "Beta (\\beta)",
    },
    SymbolItem {
        id: "gamma",
        category: SymbolCategory::Greek,
        display: "γ",
        template: "\\gamma",
        tooltip: "Gamma thường (\\gamma)",
    },
    SymbolItem {
        id: "gamma_upper",
        category: SymbolCategory::Greek,
        display: "Γ",
        template: "\\Gamma",
        tooltip: "Gamma hoa (\\Gamma)",
    },
    SymbolItem {
        id: "delta_lower",
        category: SymbolCategory::Greek,
        display: "δ",
        template: "\\delta",
        tooltip: "Delta thường (\\delta)",
    },
    SymbolItem {
        id: "delta",
        category: SymbolCategory::Greek,
        display: "Δ",
        template: "\\Delta",
        tooltip: "Delta hoa / Biệt thức / Độ biến thiên (\\Delta)",
    },
    SymbolItem {
        id: "epsilon",
        category: SymbolCategory::Greek,
        display: "ε",
        template: "\\varepsilon",
        tooltip: "Epsilon / Suất điện động (\\varepsilon)",
    },
    SymbolItem {
        id: "zeta",
        category: SymbolCategory::Greek,
        display: "ζ",
        template: "\\zeta",
        tooltip: "Zeta (\\zeta)",
    },
    SymbolItem {
        id: "eta",
        category: SymbolCategory::Greek,
        display: "η",
        template: "\\eta",
        tooltip: "Eta / Hiệu suất (\\eta)",
    },
    SymbolItem {
        id: "theta",
        category: SymbolCategory::Greek,
        display: "θ",
        template: "\\theta",
        tooltip: "Theta thường / Góc (\\theta)",
    },
    SymbolItem {
        id: "theta_upper",
        category: SymbolCategory::Greek,
        display: "Θ",
        template: "\\Theta",
        tooltip: "Theta hoa (\\Theta)",
    },
    SymbolItem {
        id: "iota",
        category: SymbolCategory::Greek,
        display: "ι",
        template: "\\iota",
        tooltip: "Iota (\\iota)",
    },
    SymbolItem {
        id: "kappa",
        category: SymbolCategory::Greek,
        display: "κ",
        template: "\\kappa",
        tooltip: "Kappa (\\kappa)",
    },
    SymbolItem {
        id: "lambda",
        category: SymbolCategory::Greek,
        display: "λ",
        template: "\\lambda",
        tooltip: "Lambda / Bước sóng / Giá trị riêng (\\lambda)",
    },
    SymbolItem {
        id: "lambda_upper",
        category: SymbolCategory::Greek,
        display: "Λ",
        template: "\\Lambda",
        tooltip: "Lambda hoa (\\Lambda)",
    },
    SymbolItem {
        id: "mu",
        category: SymbolCategory::Greek,
        display: "μ",
        template: "\\mu",
        tooltip: "Mu / Hệ số ma sát / Kỳ vọng (\\mu)",
    },
    SymbolItem {
        id: "nu",
        category: SymbolCategory::Greek,
        display: "ν",
        template: "\\nu",
        tooltip: "Nu / Tần số sóng (\\nu)",
    },
    SymbolItem {
        id: "xi",
        category: SymbolCategory::Greek,
        display: "ξ",
        template: "\\xi",
        tooltip: "Xi thường (\\xi)",
    },
    SymbolItem {
        id: "xi_upper",
        category: SymbolCategory::Greek,
        display: "Ξ",
        template: "\\Xi",
        tooltip: "Xi hoa (\\Xi)",
    },
    SymbolItem {
        id: "pi",
        category: SymbolCategory::Greek,
        display: "π",
        template: "\\pi",
        tooltip: "Pi thường (\\pi)",
    },
    SymbolItem {
        id: "pi_upper",
        category: SymbolCategory::Greek,
        display: "Π",
        template: "\\Pi",
        tooltip: "Pi hoa (\\Pi)",
    },
    SymbolItem {
        id: "rho",
        category: SymbolCategory::Greek,
        display: "ρ",
        tooltip: "Rho / Khối lượng riêng / Điện trở suất (\\rho)",
        template: "\\rho",
    },
    SymbolItem {
        id: "sigma",
        category: SymbolCategory::Greek,
        display: "σ",
        template: "\\sigma",
        tooltip: "Sigma thường / Độ lệch chuẩn (\\sigma)",
    },
    SymbolItem {
        id: "sigma_upper",
        category: SymbolCategory::Greek,
        display: "Σ",
        template: "\\Sigma",
        tooltip: "Sigma hoa (\\Sigma)",
    },
    SymbolItem {
        id: "tau",
        category: SymbolCategory::Greek,
        display: "τ",
        template: "\\tau",
        tooltip: "Tau / Mô-men lực / Thời gian sống (\\tau)",
    },
    SymbolItem {
        id: "upsilon",
        category: SymbolCategory::Greek,
        display: "υ",
        template: "\\upsilon",
        tooltip: "Upsilon (\\upsilon)",
    },
    SymbolItem {
        id: "phi",
        category: SymbolCategory::Greek,
        display: "φ",
        template: "\\varphi",
        tooltip: "Phi thường / Pha ban đầu (\\varphi)",
    },
    SymbolItem {
        id: "phi_upper",
        category: SymbolCategory::Greek,
        display: "Φ",
        template: "\\Phi",
        tooltip: "Phi hoa / Từ thông (\\Phi)",
    },
    SymbolItem {
        id: "chi",
        category: SymbolCategory::Greek,
        display: "χ",
        template: "\\chi",
        tooltip: "Chi / Phân bố Chi-bình phương (\\chi)",
    },
    SymbolItem {
        id: "psi",
        category: SymbolCategory::Greek,
        display: "ψ",
        template: "\\psi",
        tooltip: "Psi thường / Hàm sóng lượng tử (\\psi)",
    },
    SymbolItem {
        id: "psi_upper",
        category: SymbolCategory::Greek,
        display: "Ψ",
        template: "\\Psi",
        tooltip: "Psi hoa (\\Psi)",
    },
    SymbolItem {
        id: "omega",
        category: SymbolCategory::Greek,
        display: "ω",
        template: "\\omega",
        tooltip: "Omega thường / Tần số góc (\\omega)",
    },
    SymbolItem {
        id: "omega_upper",
        category: SymbolCategory::Greek,
        display: "Ω",
        template: "\\Omega",
        tooltip: "Omega hoa / Đơn vị điện trở Ohm (\\Omega)",
    },
    // =========================================================================
    // Quan hệ, Tập hợp & Logic (Relations)
    // =========================================================================
    SymbolItem {
        id: "le",
        category: SymbolCategory::Relations,
        display: "≤",
        template: "\\le",
        tooltip: "Nhỏ hơn hoặc bằng (\\le)",
    },
    SymbolItem {
        id: "ge",
        category: SymbolCategory::Relations,
        display: "≥",
        template: "\\ge",
        tooltip: "Lớn hơn hoặc bằng (\\ge)",
    },
    SymbolItem {
        id: "neq",
        category: SymbolCategory::Relations,
        display: "≠",
        template: "\\neq",
        tooltip: "Khác (\\neq)",
    },
    SymbolItem {
        id: "approx",
        category: SymbolCategory::Relations,
        display: "≈",
        template: "\\approx",
        tooltip: "Xấp xỉ (\\approx)",
    },
    SymbolItem {
        id: "equiv",
        category: SymbolCategory::Relations,
        display: "≡",
        template: "\\equiv",
        tooltip: "Đồng dư / Đồng nhất (\\equiv)",
    },
    SymbolItem {
        id: "simeq",
        category: SymbolCategory::Relations,
        display: "≃",
        template: "\\simeq",
        tooltip: "Tương đương tiệm cận (\\simeq)",
    },
    SymbolItem {
        id: "cong",
        category: SymbolCategory::Relations,
        display: "≅",
        template: "\\cong",
        tooltip: "Bằng nhau hình học / Đẳng cấu (\\cong)",
    },
    SymbolItem {
        id: "propto",
        category: SymbolCategory::Relations,
        display: "∝",
        template: "\\propto",
        tooltip: "Tỉ lệ thuận (\\propto)",
    },
    SymbolItem {
        id: "implies",
        category: SymbolCategory::Relations,
        display: "⇒",
        template: "\\Rightarrow",
        tooltip: "Suy ra (\\Rightarrow)",
    },
    SymbolItem {
        id: "impliedby",
        category: SymbolCategory::Relations,
        display: "⇐",
        template: "\\Leftarrow",
        tooltip: "Được suy ra từ (\\Leftarrow)",
    },
    SymbolItem {
        id: "iff",
        category: SymbolCategory::Relations,
        display: "⇔",
        template: "\\Leftrightarrow",
        tooltip: "Tương đương (\\Leftrightarrow)",
    },
    SymbolItem {
        id: "to",
        category: SymbolCategory::Relations,
        display: "→",
        template: "\\to",
        tooltip: "Ánh xạ / Tiến tới (\\to)",
    },
    SymbolItem {
        id: "leftarrow",
        category: SymbolCategory::Relations,
        display: "←",
        template: "\\leftarrow",
        tooltip: "Mũi tên trái (\\leftarrow)",
    },
    SymbolItem {
        id: "leftrightarrow",
        category: SymbolCategory::Relations,
        display: "↔",
        template: "\\leftrightarrow",
        tooltip: "Mũi tên hai chiều (\\leftrightarrow)",
    },
    SymbolItem {
        id: "mapsto",
        category: SymbolCategory::Relations,
        display: "↦",
        template: "\\mapsto",
        tooltip: "Ánh xạ phần tử (\\mapsto)",
    },
    SymbolItem {
        id: "in",
        category: SymbolCategory::Relations,
        display: "∈",
        template: "\\in",
        tooltip: "Thuộc tập hợp (\\in)",
    },
    SymbolItem {
        id: "notin",
        category: SymbolCategory::Relations,
        display: "∉",
        template: "\\notin",
        tooltip: "Không thuộc tập hợp (\\notin)",
    },
    SymbolItem {
        id: "subset",
        category: SymbolCategory::Relations,
        display: "⊂",
        template: "\\subset",
        tooltip: "Tập con thực sự (\\subset)",
    },
    SymbolItem {
        id: "subseteq",
        category: SymbolCategory::Relations,
        display: "⊆",
        template: "\\subseteq",
        tooltip: "Tập con (\\subseteq)",
    },
    SymbolItem {
        id: "supset",
        category: SymbolCategory::Relations,
        display: "⊃",
        template: "\\supset",
        tooltip: "Tập cha thực sự (\\supset)",
    },
    SymbolItem {
        id: "supseteq",
        category: SymbolCategory::Relations,
        display: "⊇",
        template: "\\supseteq",
        tooltip: "Tập cha (\\supseteq)",
    },
    SymbolItem {
        id: "cup",
        category: SymbolCategory::Relations,
        display: "∪",
        template: "\\cup",
        tooltip: "Hợp hai tập hợp (\\cup)",
    },
    SymbolItem {
        id: "cap",
        category: SymbolCategory::Relations,
        display: "∩",
        template: "\\cap",
        tooltip: "Giao hai tập hợp (\\cap)",
    },
    SymbolItem {
        id: "setminus",
        category: SymbolCategory::Relations,
        display: "∖",
        template: "\\setminus",
        tooltip: "Hiệu hai tập hợp (\\setminus)",
    },
    SymbolItem {
        id: "emptyset",
        category: SymbolCategory::Relations,
        display: "∅",
        template: "\\emptyset",
        tooltip: "Tập rỗng (\\emptyset)",
    },
    SymbolItem {
        id: "forall",
        category: SymbolCategory::Relations,
        display: "∀",
        template: "\\forall",
        tooltip: "Với mọi (\\forall)",
    },
    SymbolItem {
        id: "exists",
        category: SymbolCategory::Relations,
        display: "∃",
        template: "\\exists",
        tooltip: "Tồn tại (\\exists)",
    },
    SymbolItem {
        id: "nexists",
        category: SymbolCategory::Relations,
        display: "∄",
        template: "\\nexists",
        tooltip: "Không tồn tại (\\nexists)",
    },
    SymbolItem {
        id: "neg",
        category: SymbolCategory::Relations,
        display: "¬",
        template: "\\neg",
        tooltip: "Phủ định logic (\\neg)",
    },
    SymbolItem {
        id: "land",
        category: SymbolCategory::Relations,
        display: "∧",
        template: "\\land",
        tooltip: "Hội logic AND (\\land)",
    },
    SymbolItem {
        id: "lor",
        category: SymbolCategory::Relations,
        display: "∨",
        template: "\\lor",
        tooltip: "Tuyển logic OR (\\lor)",
    },
    SymbolItem {
        id: "therefore",
        category: SymbolCategory::Relations,
        display: "∴",
        template: "\\therefore",
        tooltip: "Do đó / Suy ra (\\therefore)",
    },
    SymbolItem {
        id: "because",
        category: SymbolCategory::Relations,
        display: "∵",
        template: "\\because",
        tooltip: "Bởi vì (\\because)",
    },
    SymbolItem {
        id: "angle",
        category: SymbolCategory::Relations,
        display: "∠",
        template: "\\angle",
        tooltip: "Ký hiệu góc (\\angle)",
    },
    SymbolItem {
        id: "triangle",
        category: SymbolCategory::Relations,
        display: "△",
        template: "\\triangle",
        tooltip: "Tam giác (\\triangle)",
    },
    SymbolItem {
        id: "perp",
        category: SymbolCategory::Relations,
        display: "⊥",
        template: "\\perp",
        tooltip: "Vuông góc (\\perp)",
    },
    SymbolItem {
        id: "parallel",
        category: SymbolCategory::Relations,
        display: "∥",
        template: "\\parallel",
        tooltip: "Song song (\\parallel)",
    },
    SymbolItem {
        id: "infty",
        category: SymbolCategory::Relations,
        display: "∞",
        template: "\\infty",
        tooltip: "Vô cực (\\infty)",
    },
    SymbolItem {
        id: "set_r",
        category: SymbolCategory::Relations,
        display: "ℝ",
        template: "\\mathbb{R}",
        tooltip: "Tập số thực (\\mathbb{R})",
    },
    SymbolItem {
        id: "set_n",
        category: SymbolCategory::Relations,
        display: "ℕ",
        template: "\\mathbb{N}",
        tooltip: "Tập số tự nhiên (\\mathbb{N})",
    },
    SymbolItem {
        id: "set_z",
        category: SymbolCategory::Relations,
        display: "ℤ",
        template: "\\mathbb{Z}",
        tooltip: "Tập số nguyên (\\mathbb{Z})",
    },
    SymbolItem {
        id: "set_q",
        category: SymbolCategory::Relations,
        display: "ℚ",
        template: "\\mathbb{Q}",
        tooltip: "Tập số hữu tỉ (\\mathbb{Q})",
    },
    SymbolItem {
        id: "set_c",
        category: SymbolCategory::Relations,
        display: "ℂ",
        template: "\\mathbb{C}",
        tooltip: "Tập số phức (\\mathbb{C})",
    },
    // =========================================================================
    // Ngoặc & Bao (Delimiters)
    // =========================================================================
    SymbolItem {
        id: "paren",
        category: SymbolCategory::Delimiters,
        display: "( )",
        template: "\\left(  \\right)",
        tooltip: "Ngoặc tròn co giãn (\\left( ... \\right))",
    },
    SymbolItem {
        id: "bracket",
        category: SymbolCategory::Delimiters,
        display: "[ ]",
        template: "\\left[  \\right]",
        tooltip: "Ngoặc vuông co giãn (\\left[ ... \\right])",
    },
    SymbolItem {
        id: "brace",
        category: SymbolCategory::Delimiters,
        display: "{ }",
        template: "\\left\\{  \\right\\}",
        tooltip: "Ngoặc nhọn tập hợp co giãn (\\left\\{ ... \\right\\})",
    },
    SymbolItem {
        id: "abs",
        category: SymbolCategory::Delimiters,
        display: "|x|",
        template: "\\left| x \\right|",
        tooltip: "Giá trị tuyệt đối / Mô-đun (\\left| x \\right|)",
    },
    SymbolItem {
        id: "norm",
        category: SymbolCategory::Delimiters,
        display: "‖x‖",
        template: "\\left\\| x \\right\\|",
        tooltip: "Chuẩn vector (\\left\\| x \\right\\|)",
    },
    SymbolItem {
        id: "langle_rangle",
        category: SymbolCategory::Delimiters,
        display: "⟨x⟩",
        template: "\\left\\langle x, y \\right\\rangle",
        tooltip: "Tích vô hướng / Bra-ket (\\left\\langle ... \\right\\rangle)",
    },
    SymbolItem {
        id: "floor",
        category: SymbolCategory::Delimiters,
        display: "⌊x⌋",
        template: "\\left\\lfloor x \\right\\rfloor",
        tooltip: "Hàm phần nguyên dưới Floor (\\left\\lfloor x \\right\\rfloor)",
    },
    SymbolItem {
        id: "ceil",
        category: SymbolCategory::Delimiters,
        display: "⌈x⌉",
        template: "\\left\\lceil x \\right\\rceil",
        tooltip: "Hàm phần nguyên trên Ceil (\\left\\lceil x \\right\\rceil)",
    },
    SymbolItem {
        id: "half_open_right",
        category: SymbolCategory::Delimiters,
        display: "[a; b)",
        template: "\\left[ a; b \\right)",
        tooltip: "Nửa khoảng [a; b)",
    },
    SymbolItem {
        id: "half_open_left",
        category: SymbolCategory::Delimiters,
        display: "(a; b]",
        template: "\\left( a; b \\right]",
        tooltip: "Nửa khoảng (a; b]",
    },
    // =========================================================================
    // Vật lý & Hóa học (Chemistry & Physics)
    // =========================================================================
    SymbolItem {
        id: "chem_ce",
        category: SymbolCategory::Chemistry,
        display: "H₂SO₄",
        template: "\\ce{H2SO4}",
        tooltip: "Công thức hóa học (\\ce{...})",
    },
    SymbolItem {
        id: "chem_rxn",
        category: SymbolCategory::Chemistry,
        display: "A → B",
        template: "\\ce{2H2 + O2 -> 2H2O}",
        tooltip: "Phương trình phản ứng hóa học",
    },
    SymbolItem {
        id: "chem_eq",
        category: SymbolCategory::Chemistry,
        display: "A ⇌ B",
        template: "\\ce{N2 + 3H2 <=> 2NH3}",
        tooltip: "Phản ứng thuận nghịch (\\ce{<=>})",
    },
    SymbolItem {
        id: "chem_heat",
        category: SymbolCategory::Chemistry,
        display: "t°→",
        template: "\\ce{CaCO3 ->[t^\\circ] CaO + CO2 ^}",
        tooltip: "Phản ứng nhiệt phân có nhiệt độ và khí thoát ra",
    },
    SymbolItem {
        id: "chem_catalyst",
        category: SymbolCategory::Chemistry,
        display: "xt→",
        template: "\\ce{A + B ->[\\text{xt}, t^\\circ] C}",
        tooltip: "Phản ứng có xúc tác và nhiệt độ",
    },
    SymbolItem {
        id: "chem_cation",
        category: SymbolCategory::Chemistry,
        display: "Fe³⁺",
        template: "\\ce{Fe^{3+}}",
        tooltip: "Ion dương / Cation (\\ce{Fe^{3+}})",
    },
    SymbolItem {
        id: "chem_anion",
        category: SymbolCategory::Chemistry,
        display: "SO₄²⁻",
        template: "\\ce{SO4^{2-}}",
        tooltip: "Ion âm / Anion (\\ce{SO4^{2-}})",
    },
    SymbolItem {
        id: "chem_precip",
        category: SymbolCategory::Chemistry,
        display: "↓",
        template: "\\ce{Ag+ + Cl- -> AgCl v}",
        tooltip: "Phản ứng tạo kết tủa (\\ce{v})",
    },
    SymbolItem {
        id: "chem_gas",
        category: SymbolCategory::Chemistry,
        display: "↑",
        template: "\\ce{Zn + 2HCl -> ZnCl2 + H2 ^}",
        tooltip: "Phản ứng giải phóng chất khí (\\ce{^})",
    },
    SymbolItem {
        id: "chem_isotope",
        category: SymbolCategory::Chemistry,
        display: "¹⁴₆C",
        template: "\\ce{^{14}_{6}C}",
        tooltip: "Ký hiệu đồng vị hạt nhân (\\ce{^{A}_{Z}X})",
    },
    SymbolItem {
        id: "chem_hydrate",
        category: SymbolCategory::Chemistry,
        display: "CuSO₄·5H₂O",
        template: "\\ce{CuSO4.5H2O}",
        tooltip: "Muối ngậm nước (\\ce{CuSO4.5H2O})",
    },
    SymbolItem {
        id: "chem_ph",
        category: SymbolCategory::Chemistry,
        display: "pH",
        template: "\\text{pH} = -\\log[\\ce{H+}]",
        tooltip: "Công thức tính độ pH dung dịch",
    },
    SymbolItem {
        id: "chem_bond_double",
        category: SymbolCategory::Chemistry,
        display: "C=C",
        template: "\\ce{CH2=CH2}",
        tooltip: "Liên kết đôi hữu cơ (\\ce{=})",
    },
    SymbolItem {
        id: "chem_bond_triple",
        category: SymbolCategory::Chemistry,
        display: "C≡C",
        template: "\\ce{HC#CH}",
        tooltip: "Liên kết ba hữu cơ (\\ce{#})",
    },
    SymbolItem {
        id: "phys_hbar",
        category: SymbolCategory::Chemistry,
        display: "ℏ",
        template: "\\hbar",
        tooltip: "Hằng số Planck rút gọn (\\hbar)",
    },
    SymbolItem {
        id: "phys_deg_c",
        category: SymbolCategory::Chemistry,
        display: "°C",
        template: "^{\\circ}\\text{C}",
        tooltip: "Độ Celsius (^{\\circ}\\text{C})",
    },
    SymbolItem {
        id: "phys_e_mc2",
        category: SymbolCategory::Chemistry,
        display: "E = mc²",
        template: "E = mc^{2}",
        tooltip: "Hệ thức Anh-xtanh (E = mc^{2})",
    },
    SymbolItem {
        id: "phys_ideal_gas",
        category: SymbolCategory::Chemistry,
        display: "pV = nRT",
        template: "pV = nRT",
        tooltip: "Phương trình Clapeyron-Mendeleev",
    },
];

/// Returns the complete built-in symbol catalog.
#[must_use]
pub fn all_symbols() -> &'static [SymbolItem] {
    SYMBOLS
}

/// Returns built-in symbol templates filtered by category.
#[must_use]
pub fn symbols_for_category(category: SymbolCategory) -> Vec<&'static SymbolItem> {
    SYMBOLS
        .iter()
        .filter(|item| item.category == category)
        .collect()
}

/// Searches built-in symbols case-insensitively across `id`, `display`, `template`, and `tooltip`.
#[must_use]
pub fn search_symbols(query: &str) -> Vec<&'static SymbolItem> {
    let needle = fold(query.trim());
    if needle.is_empty() {
        return SYMBOLS.iter().collect();
    }
    let mut scored: Vec<(u32, usize, &'static SymbolItem)> = SYMBOLS
        .iter()
        .enumerate()
        .filter_map(|(order, item)| match_score(item, &needle).map(|s| (s, order, item)))
        .collect();
    // Best match first; catalog order breaks ties so related symbols stay together.
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, item)| item).collect()
}

/// How well `item` matches the folded query, or `None` when it does not match.
///
/// Whole names and command prefixes rank first, then words of the Vietnamese name that start
/// with the query (so `can` finds "Căn bậc hai" and `h` finds "hai", "hợp", not every name
/// that merely contains an h). Plain substrings count only for queries of three or more
/// characters, so one typed letter does not match the whole catalog.
fn match_score(item: &SymbolItem, needle: &str) -> Option<u32> {
    let command = fold(
        item.template
            .trim()
            .trim_start_matches('\\')
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or(""),
    );
    let id = fold(item.id);
    let display = fold(item.display);
    let name = fold(item.tooltip);
    let template = fold(item.template);
    let bare = needle.trim_start_matches('\\');
    if display == needle || id == needle || (!bare.is_empty() && command == bare) {
        return Some(100);
    }
    // A typed backslash means a LaTeX command; otherwise the Vietnamese name comes first.
    let command_prefix = !bare.is_empty() && (command.starts_with(bare) || id.starts_with(bare));
    if command_prefix && needle.starts_with('\\') {
        return Some(90);
    }
    let words = |text: &str| -> bool {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|w| !w.is_empty() && w.starts_with(needle))
    };
    if name.starts_with(needle) {
        return Some(85);
    }
    if words(&name) {
        return Some(75);
    }
    if command_prefix {
        return Some(70);
    }
    if needle.chars().count() >= 3
        && (name.contains(needle) || template.contains(needle) || id.contains(needle))
    {
        return Some(30);
    }
    if !needle.chars().any(char::is_alphanumeric) && display.contains(needle) {
        return Some(50);
    }
    None
}

/// Lowercase without Vietnamese diacritics, so `can bac` matches "Căn bậc".
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ'
            | 'ặ' | 'ẳ' | 'ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => 'e',
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ'
            | 'ợ' | 'ở' | 'ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => 'u',
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
            'đ' => 'd',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use openmath_domain::LatexSource;

    use super::*;

    #[test]
    fn all_categories_are_richly_populated_with_unique_valid_templates() {
        for category in SymbolCategory::ALL {
            let items = symbols_for_category(category);
            assert!(
                items.len() >= 8,
                "category {category:?} should have at least 8 symbols, found {}",
                items.len()
            );
        }

        let mut seen_ids = HashSet::new();
        for item in all_symbols() {
            assert!(seen_ids.insert(item.id), "duplicate symbol id: {}", item.id);
            assert!(
                LatexSource::parse(item.template).is_ok(),
                "symbol {} has invalid/blank template",
                item.id
            );
        }
    }

    #[test]
    fn includes_required_math_physics_chemistry_templates() {
        let templates: Vec<&str> = all_symbols().iter().map(|s| s.template).collect();
        for required in [
            "\\overrightarrow{AB}",
            "\\widehat{ABC}",
            "\\ce{H2SO4}",
            "\\begin{aligned}",
            "\\begin{cases}",
            "\\mathbb{R}",
            "\\lim_{x \\to 0}",
            "\\iint_{D}",
            "\\oint_{C}",
        ] {
            assert!(
                templates.iter().any(|tpl| tpl.contains(required)),
                "missing expected template containing {required}"
            );
        }
    }

    #[test]
    fn search_symbols_matches_case_insensitively_across_all_fields() {
        // Blank query returns full catalog.
        assert_eq!(search_symbols("   ").len(), all_symbols().len());

        // Match by id (mixed case).
        let by_id = search_symbols("OINT");
        assert!(by_id.iter().any(|item| item.id == "oint"));

        // Match by template.
        let by_template = search_symbols("\\MATHBB{R}");
        assert!(by_template.iter().any(|item| item.id == "set_r"));

        // Match by Vietnamese tooltip (Unicode case folding).
        let by_tooltip = search_symbols("THUẬN NGHỊCH");
        assert!(by_tooltip.iter().any(|item| item.id == "chem_eq"));

        // Match by display symbol.
        let by_display = search_symbols("∬");
        assert!(by_display.iter().any(|item| item.id == "iint"));

        // Diacritic-free and ranked: `can` puts square roots first.
        let roots = search_symbols("can");
        assert!(roots.first().is_some_and(|item| item.tooltip.starts_with("Căn")));
        // One letter matches word starts only, names that begin with it first.
        let h = search_symbols("h");
        assert!(h.len() < all_symbols().len() / 2, "{} matches for h", h.len());
        assert!(h.first().is_some_and(|item| fold(item.tooltip).starts_with('h')));
        assert!(h.iter().all(|item| !item.tooltip.starts_with("Phân số (")));
        // A command name wins over names that only mention it.
        assert_eq!(search_symbols("frac").first().map(|i| i.id), Some("frac"));

        // Non-matching query returns empty.
        assert_eq!(
            search_symbols("khong_ton_tai_xyz_123"),
            Vec::<&SymbolItem>::new()
        );
    }
}
