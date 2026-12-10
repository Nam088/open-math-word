// Shared `(label, latex)` cases for the 2D GPUI gallery and the SVG export gallery.

#[allow(dead_code)]
pub const PER_PAGE: usize = 30;

pub const CASES: &[(&str, &str)] = &[
    // ── Page 1: fractions, radicals, scripts ──
    ("frac", r"\frac{a+b}{c}"),
    ("frac-empty", r"\frac{}{}"),
    ("frac-nested", r"\frac{1}{1+\frac{1}{x}}"),
    ("binom", r"\binom{n}{k}"),
    ("binom-empty", r"\binom{}{}"),
    ("sfrac", r"\sfrac{1}{2}"),
    ("sfrac-empty", r"\sfrac{}{}"),
    ("sqrt", r"\sqrt{x^2+1}"),
    ("sqrt-empty", r"\sqrt{}"),
    ("nroot", r"\sqrt[3]{x}"),
    ("nroot-empty", r"\sqrt[]{}"),
    ("sqrt-frac", r"\sqrt{\frac{a}{b}}"),
    ("sup", r"x^{2}"),
    ("sub", r"x_{i}"),
    ("subsup", r"x_{i}^{2}"),
    ("sup-empty", r"{}^{}"),
    ("subsup-empty", r"{}_{}^{}"),
    ("transpose", r"A^{\top}"),
    ("identity", r"I_{n}"),
    ("nested-sup", r"e^{x^{2}}"),
    ("quadratic", r"x = \frac{-b \pm \sqrt{\Delta}}{2a}"),
    ("pythag", r"a^2 + b^2 = c^2"),
    ("deriv-lim", r"f'(x) = \lim_{h \to 0} \frac{f(x+h) - f(x)}{h}"),
    ("taylor", r"e^x = \sum_{n=0}^{\infty} \frac{x^n}{n!}"),
    ("gauss", r"\int_{-\infty}^{\infty} e^{-x^2} \, dx = \sqrt{\pi}"),
    ("frac-sup", r"\left(\frac{a}{b}\right)^{2}"),
    ("sqrt-tall", r"\sqrt{\frac{\frac{a}{b}}{c}}"),
    ("prime", r"f''(x)"),
    ("dydx", r"\frac{dy}{dx}"),
    ("deriv-tpl", r"\frac{d}{d\left.  \right.}\left(  \right)"),
    // ── Page 2: n-ary operators ──
    ("int", r"\int_{0}^{1} f(x)\,dx"),
    ("int-empty", r"\int_{}^{}"),
    ("int-body-empty", r"\int_{}^{} {}"),
    ("iint", r"\iint_{D} f\,dA"),
    ("iint-empty", r"\iint_{}^{}"),
    ("iiint", r"\iiint_{V} f\,dV"),
    ("iiint-empty", r"\iiint_{}^{}"),
    ("oint", r"\oint_{C} F\cdot dr"),
    ("oint-empty", r"\oint_{}^{}"),
    ("oiint", r"\oiint_{S} F\cdot dS"),
    ("oiint-empty", r"\oiint_{}^{}"),
    ("sum", r"\sum_{i=1}^{n} i^2"),
    ("sum-empty", r"\sum_{}^{}"),
    ("sum-body-empty", r"\sum_{}^{} {}"),
    ("prod", r"\prod_{k=1}^{n} k"),
    ("prod-empty", r"\prod_{}^{}"),
    ("coprod", r"\coprod_{i} A_i"),
    ("coprod-empty", r"\coprod_{}^{}"),
    ("bigcup", r"\bigcup_{i=1}^{n} A_i"),
    ("bigcup-empty", r"\bigcup_{}^{}"),
    ("bigcap", r"\bigcap_{i=1}^{n} A_i"),
    ("bigcap-empty", r"\bigcap_{}^{}"),
    ("bigoplus", r"\bigoplus_{i} V_i"),
    ("bigoplus-empty", r"\bigoplus_{}^{}"),
    ("lim", r"\lim_{x \to \infty} \frac{1}{x}"),
    ("lim-empty", r"\lim_{}"),
    ("int-frac", r"\int_{a}^{b} \frac{1}{x}\,dx"),
    ("sum-frac", r"\sum_{n=1}^{\infty} \frac{1}{n^2}"),
    ("eval-bar", r"\left.  \right|_{}"),
    ("eval-bar-full", r"\left. x^2 \right|_{0}^{1}"),
    // ── Page 3: delimiters ──
    ("paren", r"\left( x \right)"),
    ("paren-empty", r"\left(  \right)"),
    ("bracket", r"\left[ x \right]"),
    ("bracket-empty", r"\left[  \right]"),
    ("brace", r"\left\{ x \right\}"),
    ("brace-empty", r"\left\{  \right\}"),
    ("abs", r"\left| x \right|"),
    ("abs-empty", r"\left|  \right|"),
    ("norm", r"\left\| x \right\|"),
    ("norm-empty", r"\left\|  \right\|"),
    ("angle", r"\left\langle x \right\rangle"),
    ("angle-empty", r"\left\langle  \right\rangle"),
    ("bra", r"\left\langle \psi \right|"),
    ("bra-empty", r"\left\langle  \right|"),
    ("floor", r"\left\lfloor x \right\rfloor"),
    ("floor-empty", r"\left\lfloor  \right\rfloor"),
    ("ceil", r"\left\lceil x \right\rceil"),
    ("ceil-empty", r"\left\lceil  \right\rceil"),
    ("lbrace-only", r"\left\{ x \right."),
    ("lbrace-only-empty", r"\left\{  \right."),
    ("rbrace-only", r"\left. x \right\}"),
    ("rbrace-only-empty", r"\left.  \right\}"),
    ("paren-frac", r"\left( \frac{a}{b} \right)"),
    ("paren-frac-empty", r"\left( \frac{}{} \right)"),
    ("bracket-tall", r"\left[ \frac{\frac{a}{b}}{c} \right]"),
    ("abs-frac", r"\left| \frac{x}{y} \right|"),
    ("nested-delim", r"\left( \left[ x \right] \right)"),
    ("paren-sum", r"\left( \sum_{i=1}^{n} x_i \right)^2"),
    ("brace-frac", r"\left\{ \frac{1}{2} \right\}"),
    ("angle-frac", r"\left\langle \frac{a}{b} \right\rangle"),
    // ── Page 4: functions, accents ──
    ("sin", r"\sin\left( x \right)"),
    ("sin-empty", r"\sin\left(  \right)"),
    ("cos-empty", r"\cos\left(  \right)"),
    ("tan-empty", r"\tan\left(  \right)"),
    ("cot-empty", r"\cot\left(  \right)"),
    ("arcsin-empty", r"\arcsin\left(  \right)"),
    ("arccos-empty", r"\arccos\left(  \right)"),
    ("arctan-empty", r"\arctan\left(  \right)"),
    ("sinh-empty", r"\sinh\left(  \right)"),
    ("ln-empty", r"\ln\left(  \right)"),
    ("log-empty", r"\log_{}\left(  \right)"),
    ("log2", r"\log_{2}\left( x \right)"),
    ("exp-empty", r"\exp\left(  \right)"),
    ("det-empty", r"\det\left(  \right)"),
    ("max-empty", r"\max\left(  \right)"),
    ("vec", r"\vec{v}"),
    ("vec-empty", r"\vec{}"),
    ("vec-wide", r"\vec{AB}"),
    ("hat", r"\hat{x}"),
    ("hat-empty", r"\hat{}"),
    ("widehat", r"\widehat{ABC}"),
    ("widehat-empty", r"\widehat{}"),
    ("bar", r"\bar{x}"),
    ("bar-empty", r"\bar{}"),
    ("tilde", r"\tilde{x}"),
    ("tilde-empty", r"\tilde{}"),
    ("dot", r"\dot{x}"),
    ("ddot", r"\ddot{x}"),
    ("dot-empty", r"\dot{}"),
    ("ddot-empty", r"\ddot{}"),
    // ── Page 5: enclosures, stacks, arcs, text ──
    ("overline", r"\overline{AB}"),
    ("overline-empty", r"\overline{}"),
    ("underline", r"\underline{AB}"),
    ("underline-empty", r"\underline{}"),
    ("overarc", r"\overarc{AB}"),
    ("overarc-empty", r"\overarc{}"),
    ("boxed", r"\boxed{x=1}"),
    ("boxed-empty", r"\boxed{}"),
    ("cancel", r"\cancel{x}"),
    ("cancel-empty", r"\cancel{}"),
    ("overbrace", r"\overbrace{a+b}^{n}"),
    ("overbrace-empty", r"\overbrace{}^{}"),
    ("underbrace", r"\underbrace{a+b}_{n}"),
    ("underbrace-empty", r"\underbrace{}_{}"),
    ("overset", r"\overset{def}{=}"),
    ("overset-empty", r"\overset{}{}"),
    ("underset", r"\underset{x}{\max}"),
    ("underset-empty", r"\underset{}{}"),
    ("text", r"\text{nếu } x > 0"),
    ("text-empty", r"\text{}"),
    ("mathbb", r"\mathbb{R}"),
    ("mathbb-empty", r"\mathbb{}"),
    ("mathbf", r"\mathbf{v}"),
    ("mathbf-empty", r"\mathbf{}"),
    ("mathrm", r"\mathrm{d}x"),
    ("mathrm-empty", r"\mathrm{}"),
    ("color", r"\textcolor{red}{x+1}"),
    ("xrightarrow", r"\xrightarrow[t]{xt}"),
    ("xleftarrow", r"\xleftarrow{a}"),
    ("xrightarrow-empty", r"\xrightarrow{}"),
    // ── Page 6: matrices, cases, arrays, chemistry ──
    ("pmatrix", r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"),
    ("bmatrix", r"\begin{bmatrix} 1 & 0 \\ 0 & 1 \end{bmatrix}"),
    ("Bmatrix", r"\begin{Bmatrix} a & b \\ c & d \end{Bmatrix}"),
    ("vmatrix", r"\begin{vmatrix} a & b \\ c & d \end{vmatrix}"),
    ("Vmatrix", r"\begin{Vmatrix} a & b \\ c & d \end{Vmatrix}"),
    ("matrix", r"\begin{matrix} a & b \\ c & d \end{matrix}"),
    ("pmatrix-empty", r"\begin{pmatrix}  &  \\  &  \end{pmatrix}"),
    ("bmatrix-3", r"\begin{bmatrix} 1 & 2 & 3 \\ 4 & 5 & 6 \\ 7 & 8 & 9 \end{bmatrix}"),
    ("matrix-dots", r"\begin{pmatrix} a_{11} & \cdots & a_{1n} \\ \vdots & \ddots & \vdots \\ a_{m1} & \cdots & a_{mn} \end{pmatrix}"),
    ("matrix-frac", r"\begin{bmatrix} \frac{1}{2} & 0 \\ 0 & \frac{1}{2} \end{bmatrix}"),
    ("cases", r"\begin{cases} x+y=1 \\ x-y=0 \end{cases}"),
    ("cases-empty", r"\begin{cases}  \\  \end{cases}"),
    ("cases-2col", r"\begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}"),
    ("cases-2col-empty", r"\begin{cases}  &  \\  &  \end{cases}"),
    ("aligned", r"\begin{aligned} x &= 1 \\ y &= 2 \end{aligned}"),
    ("aligned-empty", r"\begin{aligned}  &=  \\  &=  \end{aligned}"),
    ("array", r"\begin{array}{lcr} a & b & c \\ 10 & 20 & 30 \end{array}"),
    ("det-matrix", r"\det\left( \begin{matrix} a & b \\ c & d \end{matrix} \right)"),
    ("ce-water", r"\ce{2H2 + O2 -> 2H2O}"),
    ("ce-eq", r"\ce{N2 + 3H2 <=> 2NH3}"),
    ("ce-ion", r"\ce{SO4^2-}"),
    ("ce-cond", r"\ce{CaCO3 ->[t^o] CaO + CO2}"),
    ("ce-gas", r"\ce{Zn + 2HCl -> ZnCl2 + H2 ^}"),
    ("ce-ppt", r"\ce{AgNO3 + NaCl -> AgCl v + NaNO3}"),
    ("ops", r"a \pm b \mp c \times d \div e \cdot f"),
    ("rels", r"a \ne b \approx c \le d \ge e"),
    ("geo", r"\angle ABC \perp \parallel \triangle \measuredangle"),
    ("calc-sym", r"\nabla f \partial x \Delta y \infty"),
    ("arrows", r"x \to 0 \nearrow \Rightarrow \Leftrightarrow"),
    ("dots", r"1, 2, \cdots, n \quad \ldots"),
];

// Sample contents cycled through empty template slots: plain, scripted, and tall (fraction)
// values so every template is exercised with realistic content, not just one letter.
const FILL_SAMPLES: &[&str] = &[
    "x",
    "2",
    r"\frac{a}{b}",
    "n",
    "x^{2}",
    "i=1",
    "a+b",
    r"\sqrt{3}",
    "k",
    "y_{1}",
];

/// Fills every empty slot (`{}`, `[]`, and blank runs between delimiters/columns) of a template.
#[allow(dead_code)]
pub fn fill_template(src: &str) -> String {
    let mut out = String::with_capacity(src.len() * 2);
    let mut slot = 0usize;
    let mut next = || {
        let s = FILL_SAMPLES[slot % FILL_SAMPLES.len()];
        slot += 1;
        s
    };
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let pair = (chars[i], chars.get(i + 1).copied());
        match pair {
            ('{', Some('}')) => {
                out.push('{');
                out.push_str(next());
                out.push('}');
                i += 2;
            }
            ('[', Some(']')) => {
                out.push('[');
                out.push_str(next());
                out.push(']');
                i += 2;
            }
            (' ', Some(' ')) => {
                out.push(' ');
                out.push_str(next());
                out.push(' ');
                while i < chars.len() && chars[i] == ' ' {
                    i += 1;
                }
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Every `*-empty` template case, with its slots filled in.
#[allow(dead_code)]
pub fn filled_cases() -> Vec<(String, String)> {
    CASES
        .iter()
        .filter(|(label, _)| label.ends_with("-empty"))
        .map(|(label, src)| (label.replace("-empty", "-filled"), fill_template(src)))
        .collect()
}
