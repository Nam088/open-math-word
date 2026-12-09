use openmath_domain::{SymbolCategory, SymbolItem};

const SYMBOLS: &[SymbolItem] = &[
    // Cơ bản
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
        id: "vec",
        category: SymbolCategory::Basic,
        display: "v⃗",
        template: "\\vec{}",
        tooltip: "Vector (\\vec{v})",
    },
    SymbolItem {
        id: "text_vi",
        category: SymbolCategory::Basic,
        display: "Văn bản",
        template: "\\text{}",
        tooltip: "Văn bản tiếng Việt (\\text{...})",
    },
    // Giải tích
    SymbolItem {
        id: "int",
        category: SymbolCategory::Calculus,
        display: "∫",
        template: "\\int_{}^{}",
        tooltip: "Tích phân xác định",
    },
    SymbolItem {
        id: "sum",
        category: SymbolCategory::Calculus,
        display: "∑",
        template: "\\sum_{i=1}^{n}",
        tooltip: "Tổng Sigma",
    },
    SymbolItem {
        id: "prod",
        category: SymbolCategory::Calculus,
        display: "∏",
        template: "\\prod_{i=1}^{n}",
        tooltip: "Tích Pi",
    },
    SymbolItem {
        id: "lim",
        category: SymbolCategory::Calculus,
        display: "lim",
        template: "\\lim_{x \\to \\infty}",
        tooltip: "Giới hạn (lim)",
    },
    SymbolItem {
        id: "partial",
        category: SymbolCategory::Calculus,
        display: "∂",
        template: "\\frac{\\partial }{\\partial x}",
        tooltip: "Đạo hàm riêng",
    },
    // Ma trận & Hệ phương trình
    SymbolItem {
        id: "cases",
        category: SymbolCategory::Matrices,
        display: "{Hệ PT",
        template: "\\begin{cases}  \\\\  \\end{cases}",
        tooltip: "Hệ phương trình / Hàm từng mảnh",
    },
    SymbolItem {
        id: "pmatrix",
        category: SymbolCategory::Matrices,
        display: "(M)",
        template: "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        tooltip: "Ma trận ngoặc tròn",
    },
    SymbolItem {
        id: "bmatrix",
        category: SymbolCategory::Matrices,
        display: "[M]",
        template: "\\begin{bmatrix} a & b \\\\ c & d \\end{bmatrix}",
        tooltip: "Ma trận ngoặc vuông",
    },
    // Hy Lạp
    SymbolItem {
        id: "alpha",
        category: SymbolCategory::Greek,
        display: "α",
        template: "\\alpha",
        tooltip: "Alpha",
    },
    SymbolItem {
        id: "beta",
        category: SymbolCategory::Greek,
        display: "β",
        template: "\\beta",
        tooltip: "Beta",
    },
    SymbolItem {
        id: "gamma",
        category: SymbolCategory::Greek,
        display: "γ",
        template: "\\gamma",
        tooltip: "Gamma",
    },
    SymbolItem {
        id: "delta",
        category: SymbolCategory::Greek,
        display: "Δ",
        template: "\\Delta",
        tooltip: "Delta hoa",
    },
    SymbolItem {
        id: "theta",
        category: SymbolCategory::Greek,
        display: "θ",
        template: "\\theta",
        tooltip: "Theta",
    },
    SymbolItem {
        id: "pi",
        category: SymbolCategory::Greek,
        display: "π",
        template: "\\pi",
        tooltip: "Pi",
    },
    SymbolItem {
        id: "omega",
        category: SymbolCategory::Greek,
        display: "ω",
        template: "\\omega",
        tooltip: "Omega",
    },
    // Quan hệ
    SymbolItem {
        id: "le",
        category: SymbolCategory::Relations,
        display: "≤",
        template: "\\le",
        tooltip: "Nhỏ hơn hoặc bằng",
    },
    SymbolItem {
        id: "ge",
        category: SymbolCategory::Relations,
        display: "≥",
        template: "\\ge",
        tooltip: "Lớn hơn hoặc bằng",
    },
    SymbolItem {
        id: "neq",
        category: SymbolCategory::Relations,
        display: "≠",
        template: "\\neq",
        tooltip: "Khác",
    },
    SymbolItem {
        id: "approx",
        category: SymbolCategory::Relations,
        display: "≈",
        template: "\\approx",
        tooltip: "Xấp xỉ",
    },
    SymbolItem {
        id: "implies",
        category: SymbolCategory::Relations,
        display: "⇒",
        template: "\\Rightarrow",
        tooltip: "Suy ra",
    },
    SymbolItem {
        id: "iff",
        category: SymbolCategory::Relations,
        display: "⇔",
        template: "\\Leftrightarrow",
        tooltip: "Tương đương",
    },
    SymbolItem {
        id: "in",
        category: SymbolCategory::Relations,
        display: "∈",
        template: "\\in",
        tooltip: "Thuộc tập hợp",
    },
    SymbolItem {
        id: "infty",
        category: SymbolCategory::Relations,
        display: "∞",
        template: "\\infty",
        tooltip: "Vô cực",
    },
    // Hóa học
    SymbolItem {
        id: "chem_ce",
        category: SymbolCategory::Chemistry,
        display: "H₂SO₄",
        template: "\\ce{H2SO4}",
        tooltip: "Công thức hóa học",
    },
    SymbolItem {
        id: "chem_rxn",
        category: SymbolCategory::Chemistry,
        display: "A → B",
        template: "\\ce{2H2 + O2 -> 2H2O}",
        tooltip: "Phương trình phản ứng",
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
