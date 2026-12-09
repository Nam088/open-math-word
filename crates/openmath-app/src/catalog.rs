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
        id: "vec",
        category: SymbolCategory::Basic,
        display: "v⃗",
        template: "\\vec{}",
        tooltip: "Vector (\\vec{v})",
    },
    SymbolItem {
        id: "overvec",
        category: SymbolCategory::Basic,
        display: "AB→",
        template: "\\overrightarrow{AB}",
        tooltip: "Vector hai điểm (\\overrightarrow{AB})",
    },
    SymbolItem {
        id: "angle",
        category: SymbolCategory::Basic,
        display: "∠",
        template: "\\angle",
        tooltip: "Ký hiệu góc (\\angle)",
    },
    SymbolItem {
        id: "widehat",
        category: SymbolCategory::Basic,
        display: "Â",
        template: "\\widehat{ABC}",
        tooltip: "Góc hình học (\\widehat{ABC})",
    },
    SymbolItem {
        id: "overline",
        category: SymbolCategory::Basic,
        display: "x̄",
        template: "\\overline{x}",
        tooltip: "Gạch ngang trên / Trung bình / Số phức liên hợp (\\overline{x})",
    },
    SymbolItem {
        id: "abs",
        category: SymbolCategory::Basic,
        display: "|x|",
        template: "\\left| x \\right|",
        tooltip: "Giá trị tuyệt đối / Mô-đun (\\left| x \\right|)",
    },
    SymbolItem {
        id: "paren",
        category: SymbolCategory::Basic,
        display: "( )",
        template: "\\left(  \\right)",
        tooltip: "Ngoặc tròn co giãn (\\left( ... \\right))",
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
        id: "degree",
        category: SymbolCategory::Basic,
        display: "°",
        template: "^{\\circ}",
        tooltip: "Đơn vị độ (^{\\circ})",
    },
    SymbolItem {
        id: "log",
        category: SymbolCategory::Basic,
        display: "log",
        template: "\\log_{a}{b}",
        tooltip: "Logarit cơ số a (\\log_{a}{b})",
    },
    SymbolItem {
        id: "ln",
        category: SymbolCategory::Basic,
        display: "ln",
        template: "\\ln{x}",
        tooltip: "Logarit tự nhiên (\\ln{x})",
    },
    SymbolItem {
        id: "sin",
        category: SymbolCategory::Basic,
        display: "sin",
        template: "\\sin{x}",
        tooltip: "Hàm lượng giác sin (\\sin{x})",
    },
    SymbolItem {
        id: "cos",
        category: SymbolCategory::Basic,
        display: "cos",
        template: "\\cos{x}",
        tooltip: "Hàm lượng giác cos (\\cos{x})",
    },
    SymbolItem {
        id: "text_vi",
        category: SymbolCategory::Basic,
        display: "Văn bản",
        template: "\\text{}",
        tooltip: "Văn bản tiếng Việt (\\text{...})",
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
        id: "lim",
        category: SymbolCategory::Calculus,
        display: "lim",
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
        display: "∂",
        template: "\\frac{\\partial }{\\partial x}",
        tooltip: "Đạo hàm riêng (\\frac{\\partial}{\\partial x})",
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
        id: "aligned",
        category: SymbolCategory::Matrices,
        display: "Căn =",
        template: "\\begin{aligned} x + y &= 1 \\\\ x - y &= 0 \\end{aligned}",
        tooltip: "Căn thẳng hàng nhiều dòng theo dấu bằng (\\begin{aligned})",
    },
    SymbolItem {
        id: "pmatrix",
        category: SymbolCategory::Matrices,
        display: "(M)",
        template: "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        tooltip: "Ma trận 2×2 ngoặc tròn (\\begin{pmatrix})",
    },
    SymbolItem {
        id: "bmatrix",
        category: SymbolCategory::Matrices,
        display: "[M]",
        template: "\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}",
        tooltip: "Ma trận 2×2 ngoặc vuông (\\begin{bmatrix})",
    },
    SymbolItem {
        id: "vmatrix",
        category: SymbolCategory::Matrices,
        display: "|M|",
        template: "\\begin{vmatrix} a & b \\\\ c & d \\end{vmatrix}",
        tooltip: "Định thức ma trận (\\begin{vmatrix})",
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
        id: "colvec",
        category: SymbolCategory::Matrices,
        display: "[v]",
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
        tooltip: "Gamma (\\gamma)",
    },
    SymbolItem {
        id: "delta",
        category: SymbolCategory::Greek,
        display: "Δ",
        template: "\\Delta",
        tooltip: "Delta hoa / Biệt thức / Độ biến thiên (\\Delta)",
    },
    SymbolItem {
        id: "delta_lower",
        category: SymbolCategory::Greek,
        display: "δ",
        template: "\\delta",
        tooltip: "Delta thường (\\delta)",
    },
    SymbolItem {
        id: "epsilon",
        category: SymbolCategory::Greek,
        display: "ε",
        template: "\\varepsilon",
        tooltip: "Epsilon / Suất điện động (\\varepsilon)",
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
        tooltip: "Theta / Góc (\\theta)",
    },
    SymbolItem {
        id: "lambda",
        category: SymbolCategory::Greek,
        display: "λ",
        template: "\\lambda",
        tooltip: "Lambda / Bước sóng / Giá trị riêng (\\lambda)",
    },
    SymbolItem {
        id: "mu",
        category: SymbolCategory::Greek,
        display: "μ",
        template: "\\mu",
        tooltip: "Mu / Hệ số ma sát / Kỳ vọng (\\mu)",
    },
    SymbolItem {
        id: "pi",
        category: SymbolCategory::Greek,
        display: "π",
        template: "\\pi",
        tooltip: "Pi (\\pi)",
    },
    SymbolItem {
        id: "rho",
        category: SymbolCategory::Greek,
        display: "ρ",
        template: "\\rho",
        tooltip: "Rho / Khối lượng riêng / Điện trở suất (\\rho)",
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
        id: "phi",
        category: SymbolCategory::Greek,
        display: "φ",
        template: "\\varphi",
        tooltip: "Phi / Pha ban đầu (\\varphi)",
    },
    SymbolItem {
        id: "phi_upper",
        category: SymbolCategory::Greek,
        display: "Φ",
        template: "\\Phi",
        tooltip: "Phi hoa / Từ thông (\\Phi)",
    },
    SymbolItem {
        id: "psi",
        category: SymbolCategory::Greek,
        display: "ψ",
        template: "\\psi",
        tooltip: "Psi / Hàm sóng lượng tử (\\psi)",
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
    // Quan hệ & Tập hợp (Relations)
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
    // Hóa học (Chemistry)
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
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return SYMBOLS.iter().collect();
    }

    SYMBOLS
        .iter()
        .filter(|item| {
            item.id.to_lowercase().contains(&needle)
                || item.display.to_lowercase().contains(&needle)
                || item.template.to_lowercase().contains(&needle)
                || item.tooltip.to_lowercase().contains(&needle)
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
        let categories = [
            SymbolCategory::Basic,
            SymbolCategory::Calculus,
            SymbolCategory::Matrices,
            SymbolCategory::Greek,
            SymbolCategory::Relations,
            SymbolCategory::Chemistry,
        ];

        for category in categories {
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

        // Non-matching query returns empty.
        assert_eq!(
            search_symbols("khong_ton_tai_xyz_123"),
            Vec::<&SymbolItem>::new()
        );
    }
}
