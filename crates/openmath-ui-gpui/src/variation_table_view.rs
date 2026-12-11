use std::f64::consts::PI;
use std::fmt::Write as _;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    PathBuilder, Pixels, Point, Role, StatefulInteractiveElement as _, Styled as _, Window, canvas,
    div, point, px,
};

use crate::design::{Design, MATH_FONT};
use crate::i18n::{Locale, Messages, current_locale, fmt, tr, tr_for};
use crate::workspace_view::{EquationWorkspace, StatusLevel};

/// Variation table display mode (v2.0 / v2.1 Section C.4, Artboard 24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum VariationTableMode {
    #[default]
    Variation,
    Sign,
}

impl VariationTableMode {
    pub(crate) fn label(self, m: &'static Messages) -> &'static str {
        match self {
            Self::Variation => m.table.mode_variation.as_str(),
            Self::Sign => m.table.mode_sign.as_str(),
        }
    }
}

/// Shared state for Bảng biến thiên / Bảng xét dấu.
#[derive(Debug, Clone)]
pub(crate) struct VariationTableState {
    pub(crate) mode: VariationTableMode,
    pub(crate) expr: String,
    pub(crate) auto_compute: bool,
    pub(crate) show_extrema: bool,
}

impl Default for VariationTableState {
    fn default() -> Self {
        Self {
            mode: VariationTableMode::Variation,
            expr: "x^3 + 3x^2".to_owned(),
            auto_compute: true,
            show_extrema: true,
        }
    }
}

const PRESETS: [(&str, &str); 4] = [
    ("x³+3x²", "x^3 + 3x^2"),
    ("x³−3x", "x^3 - 3x"),
    ("x⁴−2x²", "x^4 - 2x^2"),
    ("(2x−1)/(x−1)", "(2x - 1)/(x - 1)"),
];

const EPS: f64 = 1e-9;
const ROOT_TOL: f64 = 1e-6;
const HEADER_COL_W: f32 = 88.0;
const ROW_X_H: f32 = 40.0;
const ROW_DERIV_H: f32 = 40.0;
const ROW_FUNC_H: f32 = 112.0;

// ---------------------------------------------------------------------------
// Symbolic & numerical variation analyzer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    Positive,
    Negative,
    Zero,
    Unknown,
}

impl Sign {
    const fn display(self) -> &'static str {
        match self {
            Self::Positive => "+",
            Self::Negative => "−",
            Self::Zero => "0",
            Self::Unknown => "…",
        }
    }

    const fn latex(self) -> &'static str {
        match self {
            Self::Positive => "+",
            Self::Negative => "-",
            Self::Zero => "0",
            Self::Unknown => r"\cdots",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerticalPos {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExtremumKind {
    LocalMax,
    LocalMin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FormattedVal {
    display: String,
    latex: String,
}

impl FormattedVal {
    fn neg_inf() -> Self {
        Self {
            display: "−∞".to_owned(),
            latex: r"-\infty".to_owned(),
        }
    }

    fn pos_inf() -> Self {
        Self {
            display: "+∞".to_owned(),
            latex: r"+\infty".to_owned(),
        }
    }

    fn number(value: f64) -> Self {
        Self {
            display: format_num_display(value),
            latex: format_num_latex(value),
        }
    }

    fn custom(display: impl Into<String>, latex: impl Into<String>) -> Self {
        Self {
            display: display.into(),
            latex: latex.into(),
        }
    }
}

#[derive(Debug, Clone)]
enum BoundaryCol {
    LeftEnd {
        x_display: String,
        x_latex: String,
        val: FormattedVal,
        pos: VerticalPos,
    },
    RightEnd {
        x_display: String,
        x_latex: String,
        val: FormattedVal,
        pos: VerticalPos,
    },
    Critical {
        x_display: String,
        x_latex: String,
        y_display: String,
        y_latex: String,
        pos: VerticalPos,
        extremum: Option<ExtremumKind>,
    },
    Pole {
        x_display: String,
        x_latex: String,
        left_val: FormattedVal,
        left_pos: VerticalPos,
        right_val: FormattedVal,
        right_pos: VerticalPos,
    },
}

impl BoundaryCol {
    fn x_display(&self) -> &str {
        match self {
            Self::LeftEnd { x_display, .. }
            | Self::RightEnd { x_display, .. }
            | Self::Critical { x_display, .. }
            | Self::Pole { x_display, .. } => x_display,
        }
    }

    fn x_latex(&self) -> &str {
        match self {
            Self::LeftEnd { x_latex, .. }
            | Self::RightEnd { x_latex, .. }
            | Self::Critical { x_latex, .. }
            | Self::Pole { x_latex, .. } => x_latex,
        }
    }

    const fn outgoing_pos(&self) -> VerticalPos {
        match self {
            Self::LeftEnd { pos, .. } | Self::RightEnd { pos, .. } | Self::Critical { pos, .. } => {
                *pos
            }
            Self::Pole { right_pos, .. } => *right_pos,
        }
    }

    const fn incoming_pos(&self) -> VerticalPos {
        match self {
            Self::LeftEnd { pos, .. } | Self::RightEnd { pos, .. } | Self::Critical { pos, .. } => {
                *pos
            }
            Self::Pole { left_pos, .. } => *left_pos,
        }
    }

    const fn is_pole(&self) -> bool {
        matches!(self, Self::Pole { .. })
    }

    const fn is_critical(&self) -> bool {
        matches!(self, Self::Critical { .. })
    }
}

#[derive(Debug, Clone)]
struct IntervalCol {
    left_display: String,
    right_display: String,
    sign: Sign,
}

#[derive(Debug, Clone)]
struct VariationAnalysis {
    derivative_display: String,
    roots_display: String,
    domain_display: String,
    boundaries: Vec<BoundaryCol>,
    intervals: Vec<IntervalCol>,
}

impl VariationAnalysis {
    fn caption(
        &self,
        mode: VariationTableMode,
        show_extrema: bool,
        m: &'static Messages,
    ) -> String {
        let conj = m.table.conjunction_and.as_str();
        let mut inc_intervals = Vec::new();
        let mut dec_intervals = Vec::new();
        for interval in &self.intervals {
            let label = format!("({}; {})", interval.left_display, interval.right_display);
            match interval.sign {
                Sign::Positive => inc_intervals.push(label),
                Sign::Negative => dec_intervals.push(label),
                Sign::Zero | Sign::Unknown => {}
            }
        }

        if mode == VariationTableMode::Sign {
            let mut parts = Vec::new();
            if !inc_intervals.is_empty() {
                let list = join_list(&inc_intervals, conj);
                parts.push(fmt(&m.table.caption_sign_pos_fmt, &[("intervals", &list)]));
            }
            if !dec_intervals.is_empty() {
                let list = join_list(&dec_intervals, conj);
                parts.push(fmt(&m.table.caption_sign_neg_fmt, &[("intervals", &list)]));
            }
            return if parts.is_empty() {
                m.table.caption_sign_zero.clone()
            } else {
                format!("{}.", parts.join(", "))
            };
        }

        let mono_sentence = match (inc_intervals.is_empty(), dec_intervals.is_empty()) {
            (false, false) => {
                let inc = join_list(&inc_intervals, conj);
                let dec = join_list(&dec_intervals, conj);
                fmt(
                    &m.table.caption_inc_dec_fmt,
                    &[("inc", &inc), ("dec", &dec)],
                )
            }
            (false, true) => {
                let list = join_list(&inc_intervals, conj);
                fmt(&m.table.caption_increasing_fmt, &[("intervals", &list)])
            }
            (true, false) => {
                let list = join_list(&dec_intervals, conj);
                fmt(&m.table.caption_decreasing_fmt, &[("intervals", &list)])
            }
            (true, true) => m.table.caption_constant.clone(),
        };

        let mut extrema_clauses = Vec::new();
        for boundary in &self.boundaries {
            if let BoundaryCol::Critical {
                x_display,
                y_display,
                extremum: Some(kind),
                ..
            } = boundary
            {
                let prefix = match kind {
                    ExtremumKind::LocalMax => m.table.local_max.as_str(),
                    ExtremumKind::LocalMin => m.table.local_min.as_str(),
                };
                if show_extrema {
                    extrema_clauses.push(fmt(
                        &m.table.caption_extrema_fmt,
                        &[("kind", prefix), ("x", x_display), ("y", y_display)],
                    ));
                } else {
                    extrema_clauses.push(fmt(
                        &m.table.caption_extrema_at_x_fmt,
                        &[("kind", prefix), ("x", x_display)],
                    ));
                }
            }
        }

        if extrema_clauses.is_empty() {
            format!("{mono_sentence} {}", m.table.caption_no_extrema)
        } else {
            let joined = extrema_clauses.join(", ");
            let capitalized = capitalize_first(&joined);
            format!("{mono_sentence} {capitalized}.")
        }
    }

    fn to_latex(
        &self,
        mode: VariationTableMode,
        show_extrema: bool,
        raw_expr: &str,
        m: &'static Messages,
    ) -> String {
        let total_cols = self.boundaries.len() + self.intervals.len();
        let col_spec = "c".repeat(total_cols);

        let mut x_cells = Vec::with_capacity(total_cols + 1);
        x_cells.push("x".to_owned());
        let mut deriv_cells = Vec::with_capacity(total_cols + 1);
        deriv_cells.push("f'(x)".to_owned());
        let mut func_cells = Vec::with_capacity(total_cols + 1);
        func_cells.push("f(x)".to_owned());

        for (idx, boundary) in self.boundaries.iter().enumerate() {
            x_cells.push(boundary.x_latex().to_owned());
            match boundary {
                BoundaryCol::LeftEnd { val, .. } | BoundaryCol::RightEnd { val, .. } => {
                    deriv_cells.push(String::new());
                    func_cells.push(val.latex.clone());
                }
                BoundaryCol::Critical { y_latex, .. } => {
                    deriv_cells.push("0".to_owned());
                    if show_extrema {
                        func_cells.push(y_latex.clone());
                    } else {
                        func_cells.push(r"\cdot".to_owned());
                    }
                }
                BoundaryCol::Pole {
                    left_val,
                    right_val,
                    ..
                } => {
                    deriv_cells.push(r"\|".to_owned());
                    func_cells.push(format!(r"{} \| {}", left_val.latex, right_val.latex));
                }
            }

            if let Some(interval) = self.intervals.get(idx) {
                x_cells.push(String::new());
                deriv_cells.push(interval.sign.latex().to_owned());
                let arrow = match interval.sign {
                    Sign::Positive => r"\nearrow",
                    Sign::Negative => r"\searrow",
                    Sign::Zero => r"\rightarrow",
                    Sign::Unknown => r"\cdots",
                };
                func_cells.push(arrow.to_owned());
            }
        }

        let clean_expr = raw_expr.trim();
        let comment = m.table.latex_comment.as_str();
        let row_x = x_cells.join(" & ");
        let row_d = deriv_cells.join(" & ");
        match mode {
            VariationTableMode::Variation => {
                let row_f = func_cells.join(" & ");
                format!(
                    r"\begin{{array}}{{c|{col_spec}}} {row_x} \\ \hline {row_d} \\ \hline {row_f} \end{{array}} % {comment}: f(x) = {clean_expr}"
                )
            }
            VariationTableMode::Sign => {
                format!(
                    r"\begin{{array}}{{c|{col_spec}}} {row_x} \\ \hline {row_d} \end{{array}} % {comment}: f(x) = {clean_expr}"
                )
            }
        }
    }
}

fn join_list(items: &[String], conj: &str) -> String {
    match items {
        [] => String::new(),
        [single] => single.clone(),
        [first, second] => format!("{first} {conj} {second}"),
        [head @ .., last] => format!("{} {conj} {last}", head.join(", ")),
    }
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(text.len());
    for upper in first.to_uppercase() {
        out.push(upper);
    }
    out.push_str(chars.as_str());
    out
}

// ---------------------------------------------------------------------------
// Polynomial & Rational Function Algebra
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Poly {
    /// `coeffs[k]` is the coefficient of `x^k`. Trailing near-zero entries are trimmed.
    coeffs: Vec<f64>,
}

impl Poly {
    fn from_coeffs(mut coeffs: Vec<f64>) -> Self {
        while coeffs.last().is_some_and(|c| c.abs() <= EPS) {
            coeffs.pop();
        }
        Self { coeffs }
    }

    fn zero() -> Self {
        Self { coeffs: Vec::new() }
    }

    fn constant(value: f64) -> Self {
        if value.abs() <= EPS {
            Self::zero()
        } else {
            Self {
                coeffs: vec![value],
            }
        }
    }

    fn var_x() -> Self {
        Self {
            coeffs: vec![0.0, 1.0],
        }
    }

    fn is_zero(&self) -> bool {
        self.coeffs.is_empty()
    }

    fn degree(&self) -> usize {
        self.coeffs.len().saturating_sub(1)
    }

    fn coeff(&self, deg: usize) -> f64 {
        self.coeffs.get(deg).copied().unwrap_or(0.0)
    }

    fn leading_coeff(&self) -> f64 {
        self.coeffs.last().copied().unwrap_or(0.0)
    }

    fn eval(&self, x: f64) -> f64 {
        let mut acc = 0.0;
        for &c in self.coeffs.iter().rev() {
            acc = acc * x + c;
        }
        acc
    }

    fn add(&self, other: &Self) -> Self {
        let len = self.coeffs.len().max(other.coeffs.len());
        let mut out = vec![0.0; len];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = self.coeff(i) + other.coeff(i);
        }
        Self::from_coeffs(out)
    }

    fn sub(&self, other: &Self) -> Self {
        let len = self.coeffs.len().max(other.coeffs.len());
        let mut out = vec![0.0; len];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = self.coeff(i) - other.coeff(i);
        }
        Self::from_coeffs(out)
    }

    fn neg(&self) -> Self {
        Self::from_coeffs(self.coeffs.iter().map(|c| -c).collect())
    }

    fn scale(&self, factor: f64) -> Self {
        Self::from_coeffs(self.coeffs.iter().map(|c| c * factor).collect())
    }

    fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut out = vec![0.0; self.coeffs.len() + other.coeffs.len() - 1];
        for (i, &a) in self.coeffs.iter().enumerate() {
            for (j, &b) in other.coeffs.iter().enumerate() {
                out[i + j] += a * b;
            }
        }
        Self::from_coeffs(out)
    }

    fn pow(&self, exp: u32) -> Self {
        let mut result = Self::constant(1.0);
        let mut base = self.clone();
        let mut n = exp;
        while n > 0 {
            if n & 1 == 1 {
                result = result.mul(&base);
            }
            n >>= 1;
            if n > 0 {
                base = base.mul(&base);
            }
        }
        result
    }

    #[allow(clippy::cast_precision_loss)]
    fn derivative(&self) -> Self {
        if self.coeffs.len() <= 1 {
            return Self::zero();
        }
        let mut out = Vec::with_capacity(self.coeffs.len() - 1);
        for (i, &c) in self.coeffs.iter().enumerate().skip(1) {
            out.push(c * (i as f64));
        }
        Self::from_coeffs(out)
    }

    fn real_roots(&self) -> Vec<f64> {
        if self.is_zero() || self.degree() == 0 {
            return Vec::new();
        }
        let mut roots = match self.degree() {
            1 => vec![-self.coeff(0) / self.coeff(1)],
            2 => {
                let a = self.coeff(2);
                let b = self.coeff(1);
                let c = self.coeff(0);
                let disc = b * b - 4.0 * a * c;
                if disc < -1e-8 {
                    Vec::new()
                } else if disc.abs() <= 1e-8 {
                    vec![-b / (2.0 * a)]
                } else {
                    let s = disc.sqrt();
                    vec![(-b - s) / (2.0 * a), (-b + s) / (2.0 * a)]
                }
            }
            _ => self.real_roots_general(),
        };
        dedup_and_snap_roots(&mut roots);
        roots
    }

    fn real_roots_general(&self) -> Vec<f64> {
        let deriv = self.derivative();
        let crit = deriv.real_roots();

        let lead = self.leading_coeff().abs().max(EPS);
        let max_ratio = self
            .coeffs
            .iter()
            .take(self.degree())
            .map(|c| c.abs() / lead)
            .fold(0.0_f64, f64::max);
        let bound = (1.0 + max_ratio).max(10.0);

        let mut brackets = Vec::with_capacity(crit.len() + 2);
        brackets.push(-bound);
        for &r in &crit {
            if r > -bound && r < bound {
                brackets.push(r);
            }
        }
        brackets.push(bound);

        let mut roots = Vec::new();
        for &pt in &brackets {
            if self.eval(pt).abs() < 1e-7 {
                roots.push(polish_root(self, &deriv, pt));
            }
        }

        for pair in brackets.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let fa = self.eval(a);
            let fb = self.eval(b);
            if fa.abs() < 1e-8 || fb.abs() < 1e-8 {
                continue;
            }
            if (fa < 0.0 && fb > 0.0) || (fa > 0.0 && fb < 0.0) {
                let mut lo = a;
                let mut hi = b;
                let mut flo = fa;
                for _ in 0..80 {
                    let mid = f64::midpoint(lo, hi);
                    let fmid = self.eval(mid);
                    if fmid.abs() < 1e-13 {
                        lo = mid;
                        hi = mid;
                        break;
                    }
                    if (flo < 0.0 && fmid < 0.0) || (flo > 0.0 && fmid > 0.0) {
                        lo = mid;
                        flo = fmid;
                    } else {
                        hi = mid;
                    }
                }
                let raw = f64::midpoint(lo, hi);
                roots.push(polish_root(self, &deriv, raw));
            }
        }

        roots
    }

    fn format_display(&self) -> String {
        if self.is_zero() {
            return "0".to_owned();
        }
        let mut out = String::new();
        let mut first = true;
        for deg in (0..self.coeffs.len()).rev() {
            let c = self.coeff(deg);
            if c.abs() <= EPS {
                continue;
            }
            let neg = c < 0.0;
            let abs_c = c.abs();
            if first {
                if neg {
                    out.push('−');
                }
                first = false;
            } else if neg {
                out.push_str(" − ");
            } else {
                out.push_str(" + ");
            }
            let show_coeff = deg == 0 || (abs_c - 1.0).abs() > 1e-6;
            if show_coeff {
                out.push_str(&format_positive_num_display(abs_c));
            }
            match deg {
                0 => {}
                1 => out.push('x'),
                2 => out.push_str("x²"),
                3 => out.push_str("x³"),
                4 => out.push_str("x⁴"),
                5 => out.push_str("x⁵"),
                6 => out.push_str("x⁶"),
                n => {
                    let _ = write!(out, "x^{n}");
                }
            }
        }
        out
    }

    fn term_count(&self) -> usize {
        self.coeffs.iter().filter(|c| c.abs() > EPS).count()
    }
}

fn polish_root(poly: &Poly, deriv: &Poly, initial: f64) -> f64 {
    let mut x = initial;
    for _ in 0..8 {
        let fx = poly.eval(x);
        let dfx = deriv.eval(x);
        if dfx.abs() < 1e-12 {
            break;
        }
        let next = x - fx / dfx;
        if (next - x).abs() < 1e-13 {
            x = next;
            break;
        }
        x = next;
    }
    x
}

fn dedup_and_snap_roots(roots: &mut Vec<f64>) {
    for r in roots.iter_mut() {
        let rounded = r.round();
        if (*r - rounded).abs() < 1e-7 {
            *r = if rounded == 0.0 { 0.0 } else { rounded };
        }
    }
    roots.sort_by(f64::total_cmp);
    let mut deduped: Vec<f64> = Vec::with_capacity(roots.len());
    for &r in roots.iter() {
        if !r.is_finite() {
            continue;
        }
        if deduped
            .last()
            .is_none_or(|prev| (r - prev).abs() > ROOT_TOL)
        {
            deduped.push(r);
        }
    }
    *roots = deduped;
}

#[derive(Debug, Clone)]
struct RationalFunc {
    num: Poly,
    den: Poly,
}

impl RationalFunc {
    fn from_poly(num: Poly) -> Self {
        Self {
            num,
            den: Poly::constant(1.0),
        }
    }

    fn normalize(mut self, m: &'static Messages) -> Result<Self, String> {
        if self.den.is_zero() {
            return Err(m.table.err_zero_den.clone());
        }
        if self.num.is_zero() {
            return Ok(Self::from_poly(Poly::zero()));
        }
        if self.den.degree() == 0 {
            let c = self.den.coeff(0);
            self.num = self.num.scale(1.0 / c);
            self.den = Poly::constant(1.0);
        } else if self.den.leading_coeff() < 0.0 {
            self.num = self.num.neg();
            self.den = self.den.neg();
        }
        Ok(self)
    }

    fn add(&self, other: &Self, m: &'static Messages) -> Result<Self, String> {
        let num = self.num.mul(&other.den).add(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        Self { num, den }.normalize(m)
    }

    fn sub(&self, other: &Self, m: &'static Messages) -> Result<Self, String> {
        let num = self.num.mul(&other.den).sub(&other.num.mul(&self.den));
        let den = self.den.mul(&other.den);
        Self { num, den }.normalize(m)
    }

    fn mul(&self, other: &Self, m: &'static Messages) -> Result<Self, String> {
        let num = self.num.mul(&other.num);
        let den = self.den.mul(&other.den);
        Self { num, den }.normalize(m)
    }

    fn div(&self, other: &Self, m: &'static Messages) -> Result<Self, String> {
        if other.num.is_zero() {
            return Err(m.table.err_div_zero.clone());
        }
        let num = self.num.mul(&other.den);
        let den = self.den.mul(&other.num);
        Self { num, den }.normalize(m)
    }

    fn neg(&self) -> Self {
        Self {
            num: self.num.neg(),
            den: self.den.clone(),
        }
    }

    fn pow_int(&self, exp: i32, m: &'static Messages) -> Result<Self, String> {
        if exp.abs() > 6 {
            return Err(m.table.err_exp_range.clone());
        }
        if exp == 0 {
            return Ok(Self::from_poly(Poly::constant(1.0)));
        }
        let mag = exp.unsigned_abs();
        if exp > 0 {
            Self {
                num: self.num.pow(mag),
                den: self.den.pow(mag),
            }
            .normalize(m)
        } else {
            if self.num.is_zero() {
                return Err(m.table.err_neg_pow_zero.clone());
            }
            Self {
                num: self.den.pow(mag),
                den: self.num.pow(mag),
            }
            .normalize(m)
        }
    }

    fn eval(&self, x: f64) -> f64 {
        self.num.eval(x) / self.den.eval(x)
    }
}

// ---------------------------------------------------------------------------
// Expression Preprocessor & Recursive-Descent Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    VarX,
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
}

fn strip_function_prefix(input: &str) -> &str {
    let trimmed = input.trim();
    if let Some(eq_idx) = trimmed.find('=') {
        let lhs = trimmed[..eq_idx].trim();
        let compact: String = lhs.chars().filter(|c| !c.is_whitespace()).collect();
        let lower = compact.to_lowercase();
        if matches!(
            lower.as_str(),
            "y" | "f(x)" | "g(x)" | "h(x)" | "k(x)" | "p(x)" | "q(x)" | "f" | "g"
        ) {
            return trimmed[eq_idx + 1..].trim();
        }
    }
    trimmed
}

fn expand_latex_frac(input: &str) -> String {
    let mut s = input.to_owned();
    for cmd in [r"\dfrac", r"\tfrac", r"\frac"] {
        while let Some(idx) = s.find(cmd) {
            let after_cmd = &s[idx + cmd.len()..];
            let Some((num, rest1)) = extract_braced_group(after_cmd) else {
                break;
            };
            let Some((den, rest2)) = extract_braced_group(rest1) else {
                break;
            };
            let mut next = String::with_capacity(s.len() + 8);
            next.push_str(&s[..idx]);
            next.push_str("((");
            next.push_str(num);
            next.push_str(")/(");
            next.push_str(den);
            next.push_str("))");
            next.push_str(rest2);
            s = next;
        }
    }
    s
}

fn extract_braced_group(s: &str) -> Option<(&str, &str)> {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.first().copied() != Some(b'{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((&trimmed[1..idx], &trimmed[idx + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn preprocess_expr(raw: &str) -> String {
    let body = strip_function_prefix(raw);
    let mut s = expand_latex_frac(body);
    s = s
        .replace(r"\left(", "(")
        .replace(r"\right)", ")")
        .replace(r"\left[", "(")
        .replace(r"\right]", ")")
        .replace(r"\cdot", "*")
        .replace(r"\times", "*")
        .replace(['−', '–', '—'], "-")
        .replace(['·', '×'], "*")
        .replace(['{', '['], "(")
        .replace(['}', ']'], ")");

    // Convert Unicode superscript runs (e.g. x³ -> x^3, x⁻² -> x^-2)
    let mut expanded = String::with_capacity(s.len() + 8);
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if let Some(sup) = decode_superscript(chars[i]) {
            expanded.push('^');
            expanded.push('(');
            expanded.push(sup);
            i += 1;
            while i < chars.len() {
                if let Some(more) = decode_superscript(chars[i]) {
                    expanded.push(more);
                    i += 1;
                } else {
                    break;
                }
            }
            expanded.push(')');
        } else if chars[i] == ','
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
        {
            expanded.push('.');
            i += 1;
        } else {
            expanded.push(chars[i]);
            i += 1;
        }
    }
    expanded
}

const fn decode_superscript(ch: char) -> Option<char> {
    match ch {
        '⁰' => Some('0'),
        '¹' => Some('1'),
        '²' => Some('2'),
        '³' => Some('3'),
        '⁴' => Some('4'),
        '⁵' => Some('5'),
        '⁶' => Some('6'),
        '⁷' => Some('7'),
        '⁸' => Some('8'),
        '⁹' => Some('9'),
        '⁻' => Some('-'),
        _ => None,
    }
}

fn tokenize(input: &str, m: &'static Messages) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if ch.is_ascii_digit() || ch == '.' {
            let start = i;
            let mut has_dot = ch == '.';
            i += 1;
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == '.' && !has_dot {
                    has_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num: f64 = input[start..i].parse().map_err(|_| {
                fmt(
                    &m.graph.err_invalid_number_fmt,
                    &[
                        ("token", &input[start..i]),
                        ("pos", &(start + 1).to_string()),
                    ],
                )
            })?;
            tokens.push(Token::Number(num));
            continue;
        }
        match ch {
            'x' | 'X' => tokens.push(Token::VarX),
            '+' => tokens.push(Token::Plus),
            '-' => tokens.push(Token::Minus),
            '*' => tokens.push(Token::Star),
            '/' => tokens.push(Token::Slash),
            '^' => tokens.push(Token::Caret),
            '(' => tokens.push(Token::LParen),
            ')' => tokens.push(Token::RParen),
            other => {
                let token = other.to_string();
                let pos_str = (i + 1).to_string();
                return Err(fmt(
                    &m.graph.err_invalid_char_fmt,
                    &[("token", &token), ("pos", &pos_str)],
                ));
            }
        }
        i += 1;
    }
    Ok(tokens)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    m: &'static Messages,
}

impl<'a> Parser<'a> {
    const fn new(tokens: &'a [Token], m: &'static Messages) -> Self {
        Self { tokens, pos: 0, m }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&Token> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self) -> Result<RationalFunc, String> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.next();
                    let right = self.parse_term()?;
                    left = left.add(&right, self.m)?;
                }
                Token::Minus => {
                    self.next();
                    let right = self.parse_term()?;
                    left = left.sub(&right, self.m)?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<RationalFunc, String> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Star => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = left.mul(&right, self.m)?;
                }
                Token::Slash => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = left.div(&right, self.m)?;
                }
                Token::VarX | Token::LParen | Token::Number(_) => {
                    let right = self.parse_power()?;
                    left = left.mul(&right, self.m)?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<RationalFunc, String> {
        match self.peek() {
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.next();
                Ok(self.parse_unary()?.neg())
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<RationalFunc, String> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.next();
            let exp = self.parse_int_exponent()?;
            base.pow_int(exp, self.m)
        } else {
            Ok(base)
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn parse_int_exponent(&mut self) -> Result<i32, String> {
        if matches!(self.peek(), Some(Token::LParen)) {
            self.next();
            let val = self.parse_signed_int()?;
            if !matches!(self.next(), Some(Token::RParen)) {
                return Err(fmt(
                    &self.m.graph.err_missing_paren_fmt,
                    &[("pos", &(self.pos + 1).to_string())],
                ));
            }
            return Ok(val);
        }
        self.parse_signed_int()
    }

    #[allow(clippy::cast_possible_truncation)]
    fn parse_signed_int(&mut self) -> Result<i32, String> {
        let sign = match self.peek() {
            Some(Token::Minus) => {
                self.next();
                -1
            }
            Some(Token::Plus) => {
                self.next();
                1
            }
            _ => 1,
        };
        match self.next() {
            Some(Token::Number(n)) if (*n - n.round()).abs() < 1e-9 => {
                Ok(sign * (n.round() as i32))
            }
            _ => Err(self.m.table.err_exp_range.clone()),
        }
    }

    fn parse_primary(&mut self) -> Result<RationalFunc, String> {
        match self.next() {
            Some(Token::Number(n)) => Ok(RationalFunc::from_poly(Poly::constant(*n))),
            Some(Token::VarX) => Ok(RationalFunc::from_poly(Poly::var_x())),
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err(fmt(
                        &self.m.graph.err_missing_paren_fmt,
                        &[("pos", &(self.pos + 1).to_string())],
                    ));
                }
                Ok(inner)
            }
            _ => Err(self.m.table.err_incomplete.clone()),
        }
    }
}

fn parse_rational(raw: &str, m: &'static Messages) -> Result<RationalFunc, String> {
    let pre = preprocess_expr(raw);
    if pre.trim().is_empty() {
        return Err(m.table.expr_placeholder.clone());
    }
    let tokens = tokenize(&pre, m)?;
    if tokens.is_empty() {
        return Err(m.table.expr_placeholder.clone());
    }
    let mut parser = Parser::new(&tokens, m);
    let func = parser.parse_expr()?;
    if parser.pos < tokens.len() {
        return Err(fmt(
            &m.graph.err_syntax_fmt,
            &[("pos", &(parser.pos + 1).to_string())],
        ));
    }
    func.normalize(m)
}

// ---------------------------------------------------------------------------
// Analysis Engine (Rational + Common Elementary Graph Functions)
// ---------------------------------------------------------------------------

fn analyze_expression_for(raw: &str, locale: Locale) -> Result<VariationAnalysis, String> {
    let m = tr_for(locale);
    let trimmed = strip_function_prefix(raw);
    if let Some(special) = analyze_common_elementary(trimmed, m) {
        return Ok(special);
    }

    let func = parse_rational(raw, m)?;
    Ok(analyze_rational(&func, m))
}

#[cfg(test)]
fn analyze_expression(raw: &str) -> Result<VariationAnalysis, String> {
    analyze_expression_for(raw, Locale::Vi)
}

#[allow(clippy::too_many_lines)]
fn analyze_common_elementary(expr: &str, m: &'static Messages) -> Option<VariationAnalysis> {
    let compact: String = expr
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
        .replace(r"\sin", "sin")
        .replace(r"\cos", "cos")
        .replace(r"\ln", "ln")
        .replace(r"\sqrt", "sqrt")
        .replace('{', "(")
        .replace('}', ")");

    match compact.as_str() {
        "sin(x)" | "sinx" => Some(VariationAnalysis {
            derivative_display: "f′(x) = cos x".to_owned(),
            roots_display: fmt(
                &m.table.roots_on_interval_fmt,
                &[("roots", "x = −π/2, x = π/2")],
            ),
            domain_display: m.table.domain_periodic.clone(),
            boundaries: vec![
                BoundaryCol::LeftEnd {
                    x_display: "−π".to_owned(),
                    x_latex: r"-\pi".to_owned(),
                    val: FormattedVal::number(0.0),
                    pos: VerticalPos::Top,
                },
                BoundaryCol::Critical {
                    x_display: "−π/2".to_owned(),
                    x_latex: r"-\frac{\pi}{2}".to_owned(),
                    y_display: "−1".to_owned(),
                    y_latex: "-1".to_owned(),
                    pos: VerticalPos::Bottom,
                    extremum: Some(ExtremumKind::LocalMin),
                },
                BoundaryCol::Critical {
                    x_display: "π/2".to_owned(),
                    x_latex: r"\frac{\pi}{2}".to_owned(),
                    y_display: "1".to_owned(),
                    y_latex: "1".to_owned(),
                    pos: VerticalPos::Top,
                    extremum: Some(ExtremumKind::LocalMax),
                },
                BoundaryCol::RightEnd {
                    x_display: "π".to_owned(),
                    x_latex: r"\pi".to_owned(),
                    val: FormattedVal::number(0.0),
                    pos: VerticalPos::Bottom,
                },
            ],
            intervals: vec![
                IntervalCol {
                    left_display: "−π".to_owned(),
                    right_display: "−π/2".to_owned(),
                    sign: Sign::Negative,
                },
                IntervalCol {
                    left_display: "−π/2".to_owned(),
                    right_display: "π/2".to_owned(),
                    sign: Sign::Positive,
                },
                IntervalCol {
                    left_display: "π/2".to_owned(),
                    right_display: "π".to_owned(),
                    sign: Sign::Negative,
                },
            ],
        }),
        "cos(x)" | "cosx" => Some(VariationAnalysis {
            derivative_display: "f′(x) = −sin x".to_owned(),
            roots_display: fmt(&m.table.roots_on_interval_fmt, &[("roots", "x = 0")]),
            domain_display: m.table.domain_periodic.clone(),
            boundaries: vec![
                BoundaryCol::LeftEnd {
                    x_display: "−π".to_owned(),
                    x_latex: r"-\pi".to_owned(),
                    val: FormattedVal::number(-1.0),
                    pos: VerticalPos::Bottom,
                },
                BoundaryCol::Critical {
                    x_display: "0".to_owned(),
                    x_latex: "0".to_owned(),
                    y_display: "1".to_owned(),
                    y_latex: "1".to_owned(),
                    pos: VerticalPos::Top,
                    extremum: Some(ExtremumKind::LocalMax),
                },
                BoundaryCol::RightEnd {
                    x_display: "π".to_owned(),
                    x_latex: r"\pi".to_owned(),
                    val: FormattedVal::number(-1.0),
                    pos: VerticalPos::Bottom,
                },
            ],
            intervals: vec![
                IntervalCol {
                    left_display: "−π".to_owned(),
                    right_display: "0".to_owned(),
                    sign: Sign::Positive,
                },
                IntervalCol {
                    left_display: "0".to_owned(),
                    right_display: "π".to_owned(),
                    sign: Sign::Negative,
                },
            ],
        }),
        "ln(x)" | "lnx" => Some(VariationAnalysis {
            derivative_display: "f′(x) = 1 / x".to_owned(),
            roots_display: m.table.roots_none.clone(),
            domain_display: fmt(&m.table.label_domain_fmt, &[("domain", "(0; +∞)")]),
            boundaries: vec![
                BoundaryCol::LeftEnd {
                    x_display: "0".to_owned(),
                    x_latex: "0".to_owned(),
                    val: FormattedVal::neg_inf(),
                    pos: VerticalPos::Bottom,
                },
                BoundaryCol::RightEnd {
                    x_display: "+∞".to_owned(),
                    x_latex: r"+\infty".to_owned(),
                    val: FormattedVal::pos_inf(),
                    pos: VerticalPos::Top,
                },
            ],
            intervals: vec![IntervalCol {
                left_display: "0".to_owned(),
                right_display: "+∞".to_owned(),
                sign: Sign::Positive,
            }],
        }),
        "e^x" | "e^(x)" | "exp(x)" => Some(VariationAnalysis {
            derivative_display: "f′(x) = eˣ".to_owned(),
            roots_display: m.table.roots_none.clone(),
            domain_display: m.table.domain_all_real.clone(),
            boundaries: vec![
                BoundaryCol::LeftEnd {
                    x_display: "−∞".to_owned(),
                    x_latex: r"-\infty".to_owned(),
                    val: FormattedVal::number(0.0),
                    pos: VerticalPos::Bottom,
                },
                BoundaryCol::RightEnd {
                    x_display: "+∞".to_owned(),
                    x_latex: r"+\infty".to_owned(),
                    val: FormattedVal::pos_inf(),
                    pos: VerticalPos::Top,
                },
            ],
            intervals: vec![IntervalCol {
                left_display: "−∞".to_owned(),
                right_display: "+∞".to_owned(),
                sign: Sign::Positive,
            }],
        }),
        "sqrt(x)" => Some(VariationAnalysis {
            derivative_display: "f′(x) = 1 / (2√x)".to_owned(),
            roots_display: m.table.roots_none.clone(),
            domain_display: fmt(&m.table.label_domain_fmt, &[("domain", "[0; +∞)")]),
            boundaries: vec![
                BoundaryCol::LeftEnd {
                    x_display: "0".to_owned(),
                    x_latex: "0".to_owned(),
                    val: FormattedVal::number(0.0),
                    pos: VerticalPos::Bottom,
                },
                BoundaryCol::RightEnd {
                    x_display: "+∞".to_owned(),
                    x_latex: r"+\infty".to_owned(),
                    val: FormattedVal::pos_inf(),
                    pos: VerticalPos::Top,
                },
            ],
            intervals: vec![IntervalCol {
                left_display: "0".to_owned(),
                right_display: "+∞".to_owned(),
                sign: Sign::Positive,
            }],
        }),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
enum EventKind {
    Critical,
    Pole,
}

#[allow(clippy::too_many_lines)]
fn analyze_rational(func: &RationalFunc, m: &'static Messages) -> VariationAnalysis {
    let poles = func.den.real_roots();
    let domain_display = if poles.is_empty() {
        m.table.domain_all_real.clone()
    } else {
        let list: Vec<String> = poles.iter().map(|&p| format_num_display(p)).collect();
        let dom = format!("ℝ \\ {{{}}}", list.join("; "));
        fmt(&m.table.label_domain_fmt, &[("domain", &dom)])
    };

    // f'(x) = (P'Q - PQ') / Q^2
    let p_prime = func.num.derivative();
    let q_prime = func.den.derivative();
    let deriv_num = p_prime.mul(&func.den).sub(&func.num.mul(&q_prime));

    let derivative_display = format_derivative_display(&deriv_num, &func.den);

    // Filter out roots of deriv_num that coincide with poles of Q
    let raw_roots = deriv_num.real_roots();
    let roots: Vec<f64> = raw_roots
        .into_iter()
        .filter(|&r| poles.iter().all(|&p| (r - p).abs() > 1e-5))
        .collect();

    let roots_display = if deriv_num.is_zero() {
        m.table.roots_all.clone()
    } else if roots.is_empty() {
        m.table.roots_none.clone()
    } else {
        let list: Vec<String> = roots
            .iter()
            .map(|&r| format!("x = {}", format_num_display(r)))
            .collect();
        let joined = list.join(", ");
        fmt(&m.table.label_roots_fmt, &[("roots", &joined)])
    };

    // Merge critical points and poles in ascending order
    let mut events: Vec<(f64, EventKind)> = Vec::with_capacity(roots.len() + poles.len());
    for &r in &roots {
        events.push((r, EventKind::Critical));
    }
    for &p in &poles {
        events.push((p, EventKind::Pole));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));

    // Sample sign on each open interval
    let interval_count = events.len() + 1;
    let mut intervals = Vec::with_capacity(interval_count);
    for idx in 0..interval_count {
        let left_opt = if idx == 0 {
            None
        } else {
            Some(events[idx - 1].0)
        };
        let right_opt = events.get(idx).map(|e| e.0);

        let sample_x = match (left_opt, right_opt) {
            (None, None) => 0.0,
            (None, Some(b)) => b - 1.0,
            (Some(a), None) => a + 1.0,
            (Some(a), Some(b)) => f64::midpoint(a, b),
        };
        let d_val = deriv_num.eval(sample_x);
        let sign = if deriv_num.is_zero() || d_val.abs() <= 1e-12 {
            Sign::Zero
        } else if d_val > 0.0 {
            Sign::Positive
        } else {
            Sign::Negative
        };

        let left_display = left_opt.map_or_else(|| "−∞".to_owned(), format_num_display);
        let right_display = right_opt.map_or_else(|| "+∞".to_owned(), format_num_display);
        intervals.push(IntervalCol {
            left_display,
            right_display,
            sign,
        });
    }

    // Build boundary columns with limits, extrema, and vertical positions
    let mut boundaries = Vec::with_capacity(events.len() + 2);

    let first_sign = intervals.first().map_or(Sign::Zero, |i| i.sign);
    let left_pos = match first_sign {
        Sign::Positive => VerticalPos::Bottom,
        Sign::Negative => VerticalPos::Top,
        Sign::Zero | Sign::Unknown => VerticalPos::Middle,
    };
    boundaries.push(BoundaryCol::LeftEnd {
        x_display: "−∞".to_owned(),
        x_latex: r"-\infty".to_owned(),
        val: limit_at_infinity(func, false),
        pos: left_pos,
    });

    for (ev_idx, &(x_val, kind)) in events.iter().enumerate() {
        let left_sign = intervals.get(ev_idx).map_or(Sign::Zero, |i| i.sign);
        let right_sign = intervals.get(ev_idx + 1).map_or(Sign::Zero, |i| i.sign);
        let x_display = format_num_display(x_val);
        let x_latex = format_num_latex(x_val);

        match kind {
            EventKind::Critical => {
                let y_val = func.eval(x_val);
                let (pos, extremum) = match (left_sign, right_sign) {
                    (Sign::Positive, Sign::Negative) => {
                        (VerticalPos::Top, Some(ExtremumKind::LocalMax))
                    }
                    (Sign::Negative, Sign::Positive) => {
                        (VerticalPos::Bottom, Some(ExtremumKind::LocalMin))
                    }
                    _ => (VerticalPos::Middle, None),
                };
                boundaries.push(BoundaryCol::Critical {
                    x_display,
                    x_latex,
                    y_display: format_num_display(y_val),
                    y_latex: format_num_latex(y_val),
                    pos,
                    extremum,
                });
            }
            EventKind::Pole => {
                let delta = compute_probe_delta(&events, ev_idx);
                let left_val = one_sided_limit_at_pole(func, x_val, -delta);
                let right_val = one_sided_limit_at_pole(func, x_val, delta);
                let left_pos = match left_sign {
                    Sign::Positive => VerticalPos::Top,
                    Sign::Negative => VerticalPos::Bottom,
                    Sign::Zero | Sign::Unknown => VerticalPos::Middle,
                };
                let right_pos = match right_sign {
                    Sign::Positive => VerticalPos::Bottom,
                    Sign::Negative => VerticalPos::Top,
                    Sign::Zero | Sign::Unknown => VerticalPos::Middle,
                };
                boundaries.push(BoundaryCol::Pole {
                    x_display,
                    x_latex,
                    left_val,
                    left_pos,
                    right_val,
                    right_pos,
                });
            }
        }
    }

    let last_sign = intervals.last().map_or(Sign::Zero, |i| i.sign);
    let right_pos = match last_sign {
        Sign::Positive => VerticalPos::Top,
        Sign::Negative => VerticalPos::Bottom,
        Sign::Zero | Sign::Unknown => VerticalPos::Middle,
    };
    boundaries.push(BoundaryCol::RightEnd {
        x_display: "+∞".to_owned(),
        x_latex: r"+\infty".to_owned(),
        val: limit_at_infinity(func, true),
        pos: right_pos,
    });

    VariationAnalysis {
        derivative_display,
        roots_display,
        domain_display,
        boundaries,
        intervals,
    }
}

fn format_derivative_display(deriv_num: &Poly, den: &Poly) -> String {
    if deriv_num.is_zero() {
        return "f′(x) = 0".to_owned();
    }
    let num_str = deriv_num.format_display();
    if den.degree() == 0 {
        return format!("f′(x) = {num_str}");
    }
    let den_str = den.format_display();
    if deriv_num.term_count() > 1 {
        format!("f′(x) = ({num_str}) / ({den_str})²")
    } else {
        format!("f′(x) = {num_str} / ({den_str})²")
    }
}

fn limit_at_infinity(func: &RationalFunc, positive_inf: bool) -> FormattedVal {
    if func.num.is_zero() {
        return FormattedVal::number(0.0);
    }
    let dp = func.num.degree();
    let dq = func.den.degree();
    match dp.cmp(&dq) {
        std::cmp::Ordering::Less => FormattedVal::number(0.0),
        std::cmp::Ordering::Equal => {
            FormattedVal::number(func.num.leading_coeff() / func.den.leading_coeff())
        }
        std::cmp::Ordering::Greater => {
            let ratio = func.num.leading_coeff() / func.den.leading_coeff();
            let parity_neg = !positive_inf && ((dp - dq) % 2 == 1);
            let is_pos = if parity_neg { ratio < 0.0 } else { ratio > 0.0 };
            if is_pos {
                FormattedVal::pos_inf()
            } else {
                FormattedVal::neg_inf()
            }
        }
    }
}

fn compute_probe_delta(events: &[(f64, EventKind)], idx: usize) -> f64 {
    let x = events[idx].0;
    let mut min_dist = 1.0_f64;
    if idx > 0 {
        min_dist = min_dist.min((x - events[idx - 1].0).abs());
    }
    if idx + 1 < events.len() {
        min_dist = min_dist.min((events[idx + 1].0 - x).abs());
    }
    (min_dist * 0.01).clamp(1e-6, 1e-4)
}

fn one_sided_limit_at_pole(func: &RationalFunc, pole: f64, signed_delta: f64) -> FormattedVal {
    let probe = pole + signed_delta;
    let val = func.eval(probe);
    if !val.is_finite() || func.num.eval(pole).abs() > 1e-6 {
        if val >= 0.0 {
            FormattedVal::pos_inf()
        } else {
            FormattedVal::neg_inf()
        }
    } else {
        FormattedVal::number(val)
    }
}

// ---------------------------------------------------------------------------
// Clean Vietnamese & LaTeX Number Formatting
// ---------------------------------------------------------------------------

fn find_small_fraction(abs_val: f64) -> Option<(u64, u64)> {
    const DENOMS: [u64; 6] = [2, 3, 4, 5, 6, 8];
    for denom in DENOMS {
        #[allow(clippy::cast_precision_loss)]
        let scaled = abs_val * (denom as f64);
        let numer_f = scaled.round();
        if (1.0..=99.0).contains(&numer_f) && (scaled - numer_f).abs() < 1e-6 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let numer = numer_f as u64;
            if gcd(numer, denom) == 1 {
                return Some((numer, denom));
            }
        }
    }
    None
}

const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn format_positive_num_display(abs_val: f64) -> String {
    if abs_val < 1e-7 {
        return "0".to_owned();
    }
    let rounded = abs_val.round();
    if (abs_val - rounded).abs() < 1e-6 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let int_val = rounded as u64;
        return int_val.to_string();
    }
    if (abs_val - PI).abs() < 1e-5 {
        return "π".to_owned();
    }
    if let Some((n, d)) = find_small_fraction(abs_val) {
        return format!("{n}/{d}");
    }
    let raw = format!("{abs_val:.2}");
    let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
    trimmed.replace('.', ",")
}

fn format_num_display(value: f64) -> String {
    if value.abs() < 1e-7 {
        return "0".to_owned();
    }
    let mag = format_positive_num_display(value.abs());
    if value < 0.0 {
        format!("−{mag}")
    } else {
        mag
    }
}

fn format_num_latex(value: f64) -> String {
    if value.abs() < 1e-7 {
        return "0".to_owned();
    }
    let abs_val = value.abs();
    let sign = if value < 0.0 { "-" } else { "" };
    let rounded = abs_val.round();
    if (abs_val - rounded).abs() < 1e-6 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let int_val = rounded as u64;
        return format!("{sign}{int_val}");
    }
    if let Some((n, d)) = find_small_fraction(abs_val) {
        return format!(r"{sign}\frac{{{n}}}{{{d}}}");
    }
    let raw = format!("{abs_val:.2}");
    let trimmed = raw.trim_end_matches('0').trim_end_matches('.');
    format!("{sign}{trimmed}")
}

/// Serializes the current variation or sign table into LaTeX array markup for Word insertion
/// using [`Locale::Vi`].
#[allow(dead_code)]
pub(crate) fn variation_table_to_latex(state: &VariationTableState) -> String {
    variation_table_to_latex_for(state, Locale::Vi)
}

/// Serializes the current variation or sign table into LaTeX array markup localized for `locale`.
pub(crate) fn variation_table_to_latex_for(state: &VariationTableState, locale: Locale) -> String {
    let m = tr_for(locale);
    analyze_expression_for(&state.expr, locale).map_or_else(
        |_| {
            let clean = state.expr.trim();
            format!(r"f(x) = {clean} % {}", m.table.mode_variation)
        },
        |analysis| analysis.to_latex(state.mode, state.show_extrema, &state.expr, m),
    )
}

/// Returns the `(width, height)` viewBox dimensions of the exported variation/sign table SVG.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub(crate) fn variation_table_svg_dimensions(
    state: &VariationTableState,
    locale: Locale,
) -> (f64, f64) {
    const PAD: f64 = 16.0;
    let total_cols = if state.auto_compute {
        analyze_expression_for(&state.expr, locale)
            .map_or(3, |a| a.boundaries.len() + a.intervals.len())
    } else {
        3
    };
    let table_w = (f64::from(HEADER_COL_W) + (total_cols as f64) * 60.0).max(540.0);
    let table_h = f64::from(match state.mode {
        VariationTableMode::Variation => ROW_X_H + ROW_DERIV_H + ROW_FUNC_H,
        VariationTableMode::Sign => ROW_X_H + ROW_DERIV_H,
    });
    (table_w + PAD * 2.0, table_h + PAD * 2.0)
}

/// Generates a standalone opaque SVG document representing the current variation/sign table.
#[must_use]
#[allow(clippy::large_types_passed_by_value, dead_code)]
pub(crate) fn export_variation_table_svg_for(
    state: &VariationTableState,
    design: Design,
    locale: Locale,
) -> String {
    export_variation_table_svg_with_options_for(state, design, locale, false)
}

/// Generates a standalone SVG document representing the current variation/sign table with optional
/// transparent background.
#[must_use]
#[allow(
    clippy::large_types_passed_by_value,
    clippy::too_many_lines,
    clippy::cast_precision_loss
)]
pub(crate) fn export_variation_table_svg_with_options_for(
    state: &VariationTableState,
    design: Design,
    locale: Locale,
    transparent_bg: bool,
) -> String {
    const PAD: f64 = 16.0;
    let m = tr_for(locale);
    let analysis = if state.auto_compute {
        analyze_expression_for(&state.expr, locale)
            .unwrap_or_else(|_| manual_placeholder_analysis())
    } else {
        manual_placeholder_analysis()
    };

    let spec = build_vector_spec(&analysis, state.mode, &design);
    let total_cols = spec.total_cols.max(1);
    let table_w = (f64::from(HEADER_COL_W) + (total_cols as f64) * 60.0).max(540.0);
    let row_x_h = f64::from(ROW_X_H);
    let row_deriv_h = f64::from(ROW_DERIV_H);
    let row_func_h = f64::from(ROW_FUNC_H);
    let table_h = match state.mode {
        VariationTableMode::Variation => row_x_h + row_deriv_h + row_func_h,
        VariationTableMode::Sign => row_x_h + row_deriv_h,
    };
    let svg_w = table_w + PAD * 2.0;
    let svg_h = table_h + PAD * 2.0;

    let header_w = f64::from(HEADER_COL_W);
    let cx0 = PAD + header_w;
    let cw = (table_w - header_w).max(1.0);
    let col_w = cw / (total_cols as f64);
    let y0 = PAD;
    let y_row1 = y0 + row_x_h;
    let y_row2 = y_row1 + row_deriv_h;
    let y_bottom = y0 + table_h;

    let paper_hex = svg_rgba_hex(design.paper);
    let text_hex = svg_rgba_hex(design.text);
    let muted_hex = svg_rgba_hex(design.text3);
    let arrow_hex = svg_rgba_hex(design.accent_text);

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {svg_w:.0} {svg_h:.0}" width="{svg_w:.0}" height="{svg_h:.0}" font-family="STIX Two Text, Cambria Math, serif">"#
    );
    if !transparent_bg {
        let _ = writeln!(
            svg,
            r#"  <rect x="0" y="0" width="{svg_w:.0}" height="{svg_h:.0}" fill="{paper_hex}" />"#
        );
    }

    // Outer frame and grid dividers.
    let _ = writeln!(
        svg,
        r#"  <g stroke="{text_hex}" stroke-width="1.2" fill="none">"#
    );
    let _ = writeln!(
        svg,
        r#"    <rect x="{PAD:.1}" y="{PAD:.1}" width="{table_w:.1}" height="{table_h:.1}" />"#
    );
    let _ = writeln!(
        svg,
        r#"    <line x1="{cx0:.1}" y1="{y0:.1}" x2="{cx0:.1}" y2="{y_bottom:.1}" />"#
    );
    let _ = writeln!(
        svg,
        r#"    <line x1="{PAD:.1}" y1="{y_row1:.1}" x2="{:.1}" y2="{y_row1:.1}" />"#,
        PAD + table_w
    );
    if state.mode == VariationTableMode::Variation {
        let _ = writeln!(
            svg,
            r#"    <line x1="{PAD:.1}" y1="{y_row2:.1}" x2="{:.1}" y2="{y_row2:.1}" />"#,
            PAD + table_w
        );
    }
    for &col in &spec.pole_cols {
        let ex = cx0 + col_w * (col as f64 + 0.5);
        let _ = writeln!(
            svg,
            r#"    <line x1="{:.1}" y1="{y_row1:.1}" x2="{:.1}" y2="{y_bottom:.1}" />"#,
            ex - 2.0,
            ex - 2.0
        );
        let _ = writeln!(
            svg,
            r#"    <line x1="{:.1}" y1="{y_row1:.1}" x2="{:.1}" y2="{y_bottom:.1}" />"#,
            ex + 2.0,
            ex + 2.0
        );
    }
    let _ = writeln!(svg, "  </g>");

    if !spec.critical_cols.is_empty() {
        let _ = writeln!(
            svg,
            r#"  <g stroke="{text_hex}" stroke-width="1" stroke-dasharray="3 3">"#
        );
        for &col in &spec.critical_cols {
            let ex = cx0 + col_w * (col as f64 + 0.5);
            let _ = writeln!(
                svg,
                r#"    <line x1="{ex:.1}" y1="{:.1}" x2="{ex:.1}" y2="{:.1}" />"#,
                y_row1 + 1.0,
                y_row1 + 9.0
            );
            let _ = writeln!(
                svg,
                r#"    <line x1="{ex:.1}" y1="{:.1}" x2="{ex:.1}" y2="{:.1}" />"#,
                y_row2 - 9.0,
                y_row2 - 1.0
            );
        }
        let _ = writeln!(svg, "  </g>");
    }

    // Header labels.
    let hx = PAD + header_w * 0.5;
    let _ = writeln!(
        svg,
        r#"  <g fill="{text_hex}" font-size="16" font-style="italic" text-anchor="middle">"#
    );
    let _ = writeln!(
        svg,
        r#"    <text x="{hx:.1}" y="{:.1}">x</text>"#,
        y0 + row_x_h * 0.5 + 5.5
    );
    let _ = writeln!(
        svg,
        r#"    <text x="{hx:.1}" y="{:.1}">f′(x)</text>"#,
        y_row1 + row_deriv_h * 0.5 + 5.5
    );
    if state.mode == VariationTableMode::Variation {
        let _ = writeln!(
            svg,
            r#"    <text x="{hx:.1}" y="{:.1}">f(x)</text>"#,
            y_row2 + row_func_h * 0.5 + 5.5
        );
    }
    let _ = writeln!(svg, "  </g>");

    // Row values.
    let _ = writeln!(
        svg,
        r#"  <g fill="{text_hex}" font-size="16" text-anchor="middle">"#
    );
    for (idx, boundary) in analysis.boundaries.iter().enumerate() {
        let b_col = idx * 2;
        let bx = cx0 + col_w * (b_col as f64 + 0.5);
        let x_txt = escape_svg_xml(boundary.x_display());
        let _ = writeln!(
            svg,
            r#"    <text x="{bx:.1}" y="{:.1}">{x_txt}</text>"#,
            y0 + row_x_h * 0.5 + 5.5
        );
        if boundary.is_critical() {
            let _ = writeln!(
                svg,
                r#"    <text x="{bx:.1}" y="{:.1}">0</text>"#,
                y_row1 + row_deriv_h * 0.5 + 5.5
            );
        }
        if state.mode == VariationTableMode::Variation {
            match boundary {
                BoundaryCol::LeftEnd { val, pos, .. } | BoundaryCol::RightEnd { val, pos, .. } => {
                    let y_pos = svg_vertical_pos_y(*pos, y_row2) + 5.5;
                    let txt = escape_svg_xml(&val.display);
                    let _ = writeln!(svg, r#"    <text x="{bx:.1}" y="{y_pos:.1}">{txt}</text>"#);
                }
                BoundaryCol::Critical { y_display, pos, .. } => {
                    let y_pos = svg_vertical_pos_y(*pos, y_row2) + 5.5;
                    if state.show_extrema {
                        let txt = escape_svg_xml(y_display);
                        let _ =
                            writeln!(svg, r#"    <text x="{bx:.1}" y="{y_pos:.1}">{txt}</text>"#);
                    } else {
                        let _ = writeln!(
                            svg,
                            r#"    <text x="{bx:.1}" y="{y_pos:.1}" fill="{muted_hex}">•</text>"#
                        );
                    }
                }
                BoundaryCol::Pole {
                    left_val,
                    left_pos,
                    right_val,
                    right_pos,
                    ..
                } => {
                    let ly = svg_vertical_pos_y(*left_pos, y_row2) + 5.5;
                    let ry = svg_vertical_pos_y(*right_pos, y_row2) + 5.5;
                    let ltxt = escape_svg_xml(&left_val.display);
                    let rtxt = escape_svg_xml(&right_val.display);
                    let _ = writeln!(
                        svg,
                        r#"    <text x="{:.1}" y="{ly:.1}" font-size="14" text-anchor="end">{ltxt}</text>"#,
                        bx - 6.0
                    );
                    let _ = writeln!(
                        svg,
                        r#"    <text x="{:.1}" y="{ry:.1}" font-size="14" text-anchor="start">{rtxt}</text>"#,
                        bx + 6.0
                    );
                }
            }
        }
        if let Some(interval) = analysis.intervals.get(idx) {
            let ix = cx0 + col_w * ((b_col + 1) as f64 + 0.5);
            let s_txt = escape_svg_xml(interval.sign.display());
            let _ = writeln!(
                svg,
                r#"    <text x="{ix:.1}" y="{:.1}">{s_txt}</text>"#,
                y_row1 + row_deriv_h * 0.5 + 5.5
            );
        }
    }
    let _ = writeln!(svg, "  </g>");

    // Monotonic variation arrows.
    if state.mode == VariationTableMode::Variation && !spec.arrows.is_empty() {
        let _ = writeln!(
            svg,
            r#"  <g stroke="{arrow_hex}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none">"#
        );
        for arrow in &spec.arrows {
            let left_center = cx0 + col_w * (arrow.left_col as f64 + 0.5);
            let right_center = cx0 + col_w * (arrow.right_col as f64 + 0.5);
            let left_pad = if arrow.left_is_pole {
                (col_w * 0.46).min(38.0)
            } else {
                (col_w * 0.30).min(20.0)
            };
            let right_pad = if arrow.right_is_pole {
                (col_w * 0.46).min(38.0)
            } else {
                (col_w * 0.30).min(20.0)
            };
            let x1 = left_center + left_pad;
            let x2 = (right_center - right_pad).max(x1 + 10.0);
            let y1 = svg_vertical_pos_y(arrow.start_pos, y_row2);
            let y2 = svg_vertical_pos_y(arrow.end_pos, y_row2);
            let _ = writeln!(
                svg,
                r#"    <line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" />"#
            );

            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = dx.hypot(dy);
            if len > 1.0 {
                let ux = dx / len;
                let uy = dy / len;
                let head = 8.5_f64;
                let cos_a = 0.900_f64;
                let sin_a = 0.435_f64;
                let w1x = x2 - head * (ux * cos_a - uy * sin_a);
                let w1y = y2 - head * (ux * sin_a + uy * cos_a);
                let w2x = x2 - head * (ux * cos_a + uy * sin_a);
                let w2y = y2 - head * (-ux * sin_a + uy * cos_a);
                let _ = writeln!(
                    svg,
                    r#"    <polyline points="{w1x:.1},{w1y:.1} {x2:.1},{y2:.1} {w2x:.1},{w2y:.1}" />"#
                );
            }
        }
        let _ = writeln!(svg, "  </g>");
    }

    let title = escape_svg_xml(match state.mode {
        VariationTableMode::Variation => m.table.mode_variation.as_str(),
        VariationTableMode::Sign => m.table.mode_sign.as_str(),
    });
    let _ = writeln!(svg, "  <title>{title}</title>");
    let _ = write!(svg, "</svg>");
    svg
}

const fn svg_vertical_pos_y(pos: VerticalPos, row_top: f64) -> f64 {
    match pos {
        VerticalPos::Top => row_top + 24.0,
        VerticalPos::Middle => row_top + 56.0,
        VerticalPos::Bottom => row_top + 88.0,
    }
}

fn escape_svg_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn svg_rgba_hex(color: gpui_kit::Rgba) -> String {
    let r = (color.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (color.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (color.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

fn manual_placeholder_analysis() -> VariationAnalysis {
    VariationAnalysis {
        derivative_display: String::new(),
        roots_display: String::new(),
        domain_display: String::new(),
        boundaries: vec![
            BoundaryCol::LeftEnd {
                x_display: "−∞".to_owned(),
                x_latex: r"-\infty".to_owned(),
                val: FormattedVal::custom("…", r"\cdots"),
                pos: VerticalPos::Middle,
            },
            BoundaryCol::RightEnd {
                x_display: "+∞".to_owned(),
                x_latex: r"+\infty".to_owned(),
                val: FormattedVal::custom("…", r"\cdots"),
                pos: VerticalPos::Middle,
            },
        ],
        intervals: vec![IntervalCol {
            left_display: "−∞".to_owned(),
            right_display: "+∞".to_owned(),
            sign: Sign::Unknown,
        }],
    }
}

// ---------------------------------------------------------------------------
// GPUI View Rendering (Artboard 24)
// ---------------------------------------------------------------------------

/// Renders the Variation Table / Sign Table view inside the preview card body (Artboard 24).
pub(crate) fn render_variation_table_view(
    workspace: &mut EquationWorkspace,
    _window: &mut Window,
    cx: &mut Context<EquationWorkspace>,
) -> AnyElement {
    let design = Design::get(cx);
    let locale = current_locale(cx);
    let m = tr(cx);
    let state = workspace.variation_table_state.clone();
    let analysis_result = if state.auto_compute {
        Some(analyze_expression_for(&state.expr, locale))
    } else {
        None
    };

    let left_panel =
        render_config_panel(workspace, &state, analysis_result.as_ref(), m, &design, cx);
    let right_panel = render_preview_panel(&state, analysis_result.as_ref(), m, &design);

    h_flex()
        .flex_1()
        .size_full()
        .min_h_0()
        .min_w_0()
        .items_stretch()
        .gap(px(12.0))
        .p(px(12.0))
        .bg(design.canvas)
        .child(left_panel)
        .child(right_panel)
        .into_any_element()
}

fn render_config_panel(
    workspace: &EquationWorkspace,
    state: &VariationTableState,
    analysis_result: Option<&Result<VariationAnalysis, String>>,
    m: &'static Messages,
    design: &Design,
    cx: &Context<EquationWorkspace>,
) -> AnyElement {
    let mode_switch = render_mode_switch(state.mode, m, design, cx);
    let expr_input = render_expr_input(workspace, m, design);
    let preset_row = render_preset_chips(&state.expr, m, design, cx);
    let summary_card = render_summary_card(state.auto_compute, analysis_result, m, design);

    let auto_checkbox = render_checkbox(
        "table-opt-auto",
        m.table.chk_auto_compute.as_str(),
        state.auto_compute,
        design,
        cx.listener(|this, _, _, cx| {
            this.variation_table_state.auto_compute = !this.variation_table_state.auto_compute;
            cx.notify();
        }),
    );

    let extrema_checkbox = render_checkbox(
        "table-opt-extrema",
        m.table.chk_show_extrema.as_str(),
        state.show_extrema,
        design,
        cx.listener(|this, _, _, cx| {
            this.variation_table_state.show_extrema = !this.variation_table_state.show_extrema;
            cx.notify();
        }),
    );

    let import_btn = render_import_from_graph_button(m, design, cx);

    let mut panel = v_flex()
        .w(px(252.0))
        .min_w(px(220.0))
        .flex_shrink_0()
        .h_full()
        .min_h_0()
        .overflow_hidden()
        .bg(design.surface)
        .border_1()
        .border_color(design.stroke)
        .rounded(px(12.0))
        .p(px(8.0))
        .gap(px(8.0))
        .child(mode_switch)
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .min_w_0()
                .gap(px(8.0))
                .overflow_y_scrollbar()
                .id("table-config-scroll")
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(design.text2)
                        .child(m.table.label_function.as_str()),
                )
                .child(expr_input)
                .child(preset_row)
                .child(summary_card)
                .child(
                    v_flex()
                        .flex_shrink_0()
                        .gap(px(4.0))
                        .child(auto_checkbox)
                        .child(extrema_checkbox),
                ),
        )
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .pt(px(8.0))
                .border_t_1()
                .border_color(design.stroke)
                .child(import_btn),
        );

    if !design.is_dark {
        panel = panel.shadow(vec![design.drop_shadow(1.0, 2.0)]);
    }

    panel.into_any_element()
}

fn render_import_from_graph_button(
    m: &'static Messages,
    design: &Design,
    cx: &Context<EquationWorkspace>,
) -> AnyElement {
    let hover_bg = design.hover;
    let hover_border = design.hover_border();
    let subtle_bg = design.subtle;
    h_flex()
        .id("table-import-from-graph")
        .role(Role::Button)
        .aria_label(m.table.btn_from_graph.as_str())
        .flex_shrink_0()
        .mt_auto()
        .h(px(32.0))
        .w_full()
        .min_w_0()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(design.stroke2)
        .bg(design.surface)
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(design.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).border_color(hover_border))
        .active(move |s| s.bg(subtle_bg))
        .child(
            Icon::new(IconName::ChartSpline)
                .with_size(px(16.0))
                .text_color(design.text2),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(m.table.btn_from_graph.as_str()),
        )
        .on_click(cx.listener(|this, _, window, cx| {
            let curve_expr = this
                .graph_state
                .curves
                .get(this.graph_state.selected_idx)
                .or_else(|| this.graph_state.curves.first())
                .map(|curve| curve.expr.clone());
            if let Some(expr) = curve_expr
                && !expr.trim().is_empty()
            {
                let m = tr(cx);
                this.variation_table_state.expr.clone_from(&expr);
                this.table_expr_input.update(cx, |input, cx| {
                    input.set_value(expr.clone(), window, cx);
                });
                this.set_status(
                    StatusLevel::Ready,
                    fmt(&m.table.status_imported_fmt, &[("expr", &expr)]),
                    cx,
                );
            }
        }))
        .into_any_element()
}

fn render_mode_switch(
    active: VariationTableMode,
    m: &'static Messages,
    design: &Design,
    cx: &Context<EquationWorkspace>,
) -> AnyElement {
    let mut track = h_flex()
        .flex_shrink_0()
        .w_full()
        .p(px(2.0))
        .rounded(px(8.0))
        .bg(design.seg);
    if design.is_hc {
        track = track.border_1().border_color(design.stroke);
    }

    let hover_bg = design.hover;
    let text_color = design.text;
    for (id, mode) in [
        ("table-mode-variation", VariationTableMode::Variation),
        ("table-mode-sign", VariationTableMode::Sign),
    ] {
        let selected = active == mode;
        let label = mode.label(m);
        let mut item = h_flex()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .flex_1()
            .h(px(28.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .items_center()
            .justify_center()
            .text_size(px(12.0))
            .cursor_pointer()
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.variation_table_state.mode != mode {
                    this.variation_table_state.mode = mode;
                    cx.notify();
                }
            }));

        if selected {
            item = item
                .bg(design.surface)
                .font_weight(FontWeight::MEDIUM)
                .text_color(if design.is_hc {
                    design.accent_text
                } else {
                    design.text
                });
            if design.is_hc {
                item = item.border_1().border_color(design.accent_line);
            } else if !design.is_dark {
                item = item.shadow(vec![design.drop_shadow(1.0, 2.0)]);
            }
        } else {
            item = item
                .text_color(design.text2)
                .hover(move |s| s.bg(hover_bg).text_color(text_color));
        }

        track = track.child(item.child(label));
    }

    track.into_any_element()
}

fn render_expr_input(
    workspace: &EquationWorkspace,
    m: &'static Messages,
    design: &Design,
) -> AnyElement {
    let has_equals = workspace.variation_table_state.expr.contains('=');
    let mut input = Input::new(&workspace.table_expr_input)
        .aria_label(m.table.expr_aria.as_str())
        .size_full()
        .px(px(8.0))
        .py_0()
        .rounded(px(8.0))
        .border_color(design.stroke2)
        .bg(design.surface)
        .font_family(MATH_FONT)
        .text_size(px(14.0));

    if !has_equals {
        input = input.prefix(
            div()
                .font_family(MATH_FONT)
                .italic()
                .text_size(px(14.0))
                .text_color(design.text2)
                .pr(px(4.0))
                .child("f(x) ="),
        );
    }

    div()
        .flex_shrink_0()
        .h(px(36.0))
        .w_full()
        .child(input)
        .into_any_element()
}

fn render_preset_chips(
    current_expr: &str,
    m: &'static Messages,
    design: &Design,
    cx: &Context<EquationWorkspace>,
) -> AnyElement {
    let normalized_current: String = strip_function_prefix(current_expr)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    let hover_bg = design.hover;
    let hover_border = design.hover_border();
    let text_color = design.text;

    let mut row = h_flex().flex_shrink_0().flex_wrap().gap(px(4.0));
    for (idx, (label, expr)) in PRESETS.iter().enumerate() {
        let normalized_preset: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
        let active = normalized_current == normalized_preset;
        let target_expr = (*expr).to_owned();

        let mut chip = h_flex()
            .id(("table-preset", idx))
            .role(Role::Button)
            .aria_label(fmt(&m.table.preset_aria_fmt, &[("label", label)]))
            .h(px(24.0))
            .px(px(8.0))
            .rounded(px(6.0))
            .border_1()
            .items_center()
            .justify_center()
            .font_family(MATH_FONT)
            .text_size(px(12.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.variation_table_state.expr.clone_from(&target_expr);
                this.table_expr_input.update(cx, |input, cx| {
                    input.set_value(target_expr.clone(), window, cx);
                });
                cx.notify();
            }));

        if active {
            chip = chip
                .bg(design.subtle)
                .border_color(if design.is_hc {
                    design.accent_line
                } else {
                    design.stroke2
                })
                .text_color(if design.is_hc {
                    design.accent_text
                } else {
                    design.text
                })
                .font_weight(FontWeight::MEDIUM);
        } else {
            chip = chip
                .bg(design.subtle)
                .border_color(design.stroke)
                .text_color(design.text2)
                .hover(move |s| {
                    s.bg(hover_bg)
                        .border_color(hover_border)
                        .text_color(text_color)
                });
        }

        row = row.child(chip.child(*label));
    }

    row.into_any_element()
}

fn render_summary_card(
    auto_compute: bool,
    analysis_result: Option<&Result<VariationAnalysis, String>>,
    m: &'static Messages,
    design: &Design,
) -> AnyElement {
    let mut card = v_flex()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .gap(px(4.0))
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .bg(design.subtle)
        .text_size(px(12.0))
        .line_height(px(16.0))
        .text_color(design.text2);

    if design.is_hc {
        card = card.border_1().border_color(design.stroke);
    }

    if !auto_compute {
        return card
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(design.text)
                    .child(m.table.auto_off_title.as_str()),
            )
            .child(m.table.auto_off_desc.as_str())
            .into_any_element();
    }

    match analysis_result {
        Some(Ok(analysis)) => card
            .child(
                div()
                    .font_family(MATH_FONT)
                    .italic()
                    .text_size(px(14.0))
                    .text_color(design.text)
                    .child(analysis.derivative_display.clone()),
            )
            .child(analysis.roots_display.clone())
            .child(analysis.domain_display.clone())
            .into_any_element(),
        Some(Err(err)) => card
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(design.danger)
                    .child(fmt(&m.table.parse_err_prefix_fmt, &[("err", err)])),
            )
            .child(m.table.supported_hint.as_str())
            .into_any_element(),
        None => card.into_any_element(),
    }
}

fn render_checkbox(
    id: &'static str,
    label: &'static str,
    checked: bool,
    design: &Design,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> AnyElement {
    let mut indicator = h_flex()
        .w(px(16.0))
        .h(px(16.0))
        .flex_shrink_0()
        .rounded(px(4.0))
        .items_center()
        .justify_center();

    if checked {
        indicator = indicator.bg(design.accent).child(
            Icon::new(IconName::Check)
                .with_size(px(14.0))
                .text_color(design.on_accent),
        );
    } else {
        indicator = indicator
            .bg(design.surface)
            .border_1()
            .border_color(design.text3);
    }

    let hover_bg = design.hover;
    h_flex()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .min_h(px(28.0))
        .items_center()
        .gap(px(8.0))
        .px(px(4.0))
        .rounded(px(6.0))
        .text_size(px(13.0))
        .text_color(design.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click)
        .child(indicator)
        .child(div().flex_1().min_w_0().child(label))
        .into_any_element()
}

fn render_preview_panel(
    state: &VariationTableState,
    analysis_result: Option<&Result<VariationAnalysis, String>>,
    m: &'static Messages,
    design: &Design,
) -> AnyElement {
    let inner_content = if !state.auto_compute {
        v_flex()
            .flex_shrink_0()
            .mx_auto()
            .my_auto()
            .items_center()
            .gap(px(12.0))
            .child(render_manual_placeholder_table(state.mode, design))
            .child(
                div()
                    .w_full()
                    .max_w(px(620.0))
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(design.text2)
                    .child(m.table.auto_off_canvas_desc.as_str()),
            )
            .into_any_element()
    } else {
        match analysis_result {
            Some(Ok(analysis)) => {
                let caption = analysis.caption(state.mode, state.show_extrema, m);
                v_flex()
                    .flex_shrink_0()
                    .mx_auto()
                    .my_auto()
                    .items_center()
                    .gap(px(12.0))
                    .child(render_variation_table_graphic(
                        analysis,
                        state.mode,
                        state.show_extrema,
                        design,
                    ))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(620.0))
                            .text_size(px(13.0))
                            .line_height(px(20.0))
                            .text_color(design.text2)
                            .child(caption),
                    )
                    .into_any_element()
            }
            Some(Err(err)) => v_flex()
                .flex_shrink_0()
                .mx_auto()
                .my_auto()
                .items_center()
                .gap(px(8.0))
                .max_w(px(440.0))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(px(14.0))
                        .text_color(design.danger)
                        .child(m.table.canvas_err_title.as_str()),
                )
                .child(
                    div()
                        .text_center()
                        .text_size(px(13.0))
                        .line_height(px(20.0))
                        .text_color(design.text2)
                        .child(fmt(&m.table.canvas_err_examples_fmt, &[("err", err)])),
                )
                .into_any_element(),
            None => div().into_any_element(),
        }
    };

    let mut panel = v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .h_full()
        .overflow_hidden()
        .bg(design.paper)
        .border_1()
        .border_color(design.stroke)
        .rounded(px(12.0));

    if !design.is_dark {
        panel = panel.shadow(vec![design.drop_shadow(1.0, 2.0)]);
    }

    panel
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .w_full()
                .overflow_scrollbar()
                .id("table-preview-scroll")
                .child(
                    v_flex()
                        .flex_shrink_0()
                        .min_w_full()
                        .min_h_full()
                        .px(px(24.0))
                        .py(px(20.0))
                        .child(inner_content),
                ),
        )
        .into_any_element()
}

fn render_manual_placeholder_table(mode: VariationTableMode, design: &Design) -> AnyElement {
    let placeholder = manual_placeholder_analysis();
    render_variation_table_graphic(&placeholder, mode, false, design)
}

#[derive(Clone)]
struct TableVectorSpec {
    mode: VariationTableMode,
    total_cols: usize,
    critical_cols: Vec<usize>,
    pole_cols: Vec<usize>,
    arrows: Vec<ArrowSpec>,
    text_color: gpui_kit::Rgba,
    arrow_color: gpui_kit::Rgba,
}

#[derive(Clone, Copy)]
struct ArrowSpec {
    left_col: usize,
    right_col: usize,
    left_is_pole: bool,
    right_is_pole: bool,
    start_pos: VerticalPos,
    end_pos: VerticalPos,
}

fn build_vector_spec(
    analysis: &VariationAnalysis,
    mode: VariationTableMode,
    design: &Design,
) -> TableVectorSpec {
    let total_cols = analysis.boundaries.len() + analysis.intervals.len();
    let mut critical_cols = Vec::new();
    let mut pole_cols = Vec::new();

    for (bi, boundary) in analysis.boundaries.iter().enumerate() {
        let col = bi * 2;
        if boundary.is_critical() {
            critical_cols.push(col);
        } else if boundary.is_pole() {
            pole_cols.push(col);
        }
    }

    let mut arrows = Vec::new();
    if mode == VariationTableMode::Variation {
        for (idx, interval) in analysis.intervals.iter().enumerate() {
            let Some(left_b) = analysis.boundaries.get(idx) else {
                continue;
            };
            let Some(right_b) = analysis.boundaries.get(idx + 1) else {
                continue;
            };
            if interval.sign == Sign::Unknown {
                continue;
            }
            arrows.push(ArrowSpec {
                left_col: idx * 2,
                right_col: (idx + 1) * 2,
                left_is_pole: left_b.is_pole(),
                right_is_pole: right_b.is_pole(),
                start_pos: left_b.outgoing_pos(),
                end_pos: right_b.incoming_pos(),
            });
        }
    }

    TableVectorSpec {
        mode,
        total_cols,
        critical_cols,
        pole_cols,
        arrows,
        text_color: design.text,
        arrow_color: design.accent_text,
    }
}

fn render_variation_table_graphic(
    analysis: &VariationAnalysis,
    mode: VariationTableMode,
    show_extrema: bool,
    design: &Design,
) -> AnyElement {
    let table_h = match mode {
        VariationTableMode::Variation => ROW_X_H + ROW_DERIV_H + ROW_FUNC_H,
        VariationTableMode::Sign => ROW_X_H + ROW_DERIV_H,
    };

    let spec = build_vector_spec(analysis, mode, design);
    let total_cols = spec.total_cols;

    let bg_canvas = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            paint_table_vectors(bounds, &spec, window);
        },
    )
    .absolute()
    .inset_0();

    let row_x = render_row_x(analysis, design);
    let row_deriv = render_row_derivative(analysis, design);

    let mut rows = v_flex().size_full().child(row_x).child(row_deriv);

    if mode == VariationTableMode::Variation {
        rows = rows.child(render_row_function(analysis, show_extrema, design));
    }

    #[allow(clippy::cast_precision_loss)]
    let table_w = (HEADER_COL_W + (total_cols as f32) * 60.0).max(540.0);

    div()
        .relative()
        .flex_shrink_0()
        .w(px(table_w))
        .h(px(table_h))
        .child(bg_canvas)
        .child(rows)
        .into_any_element()
}

#[allow(clippy::cast_precision_loss)]
fn paint_table_vectors(
    bounds: gpui_kit::Bounds<Pixels>,
    spec: &TableVectorSpec,
    window: &mut Window,
) {
    let x0 = bounds.origin.x.as_f32();
    let y0 = bounds.origin.y.as_f32();
    let w = bounds.size.width.as_f32();
    let h = bounds.size.height.as_f32();
    if w <= 2.0 || h <= 2.0 {
        return;
    }

    let header_w = HEADER_COL_W.min(w * 0.25);
    let cx0 = x0 + header_w;
    let cw = (w - header_w).max(1.0);
    let cols_f = spec.total_cols.max(1) as f32;
    let col_w = cw / cols_f;

    // 1. Outer frame & grid dividers (1.2px)
    let mut frame = PathBuilder::stroke(px(1.2));
    // Outer rectangle
    let pad = 0.6;
    let rx0 = x0 + pad;
    let ry0 = y0 + pad;
    let rx1 = x0 + w - pad;
    let ry1 = y0 + h - pad;
    frame.move_to(pt(rx0, ry0));
    frame.line_to(pt(rx1, ry0));
    frame.line_to(pt(rx1, ry1));
    frame.line_to(pt(rx0, ry1));
    frame.line_to(pt(rx0, ry0));

    // Header column vertical line
    frame.move_to(pt(cx0, ry0));
    frame.line_to(pt(cx0, ry1));

    // Horizontal divider between x and f'(x)
    let y_row1 = y0 + ROW_X_H;
    frame.move_to(pt(rx0, y_row1));
    frame.line_to(pt(rx1, y_row1));

    // Horizontal divider between f'(x) and f(x)
    let y_row2 = y0 + ROW_X_H + ROW_DERIV_H;
    if spec.mode == VariationTableMode::Variation {
        frame.move_to(pt(rx0, y_row2));
        frame.line_to(pt(rx1, y_row2));
    }

    // Double solid vertical bars `||` at undefined poles
    for &col in &spec.pole_cols {
        let ex = cx0 + col_w * (col as f32 + 0.5);
        frame.move_to(pt(ex - 2.0, y_row1));
        frame.line_to(pt(ex - 2.0, ry1));
        frame.move_to(pt(ex + 2.0, y_row1));
        frame.line_to(pt(ex + 2.0, ry1));
    }

    if let Ok(path) = frame.build() {
        window.paint_path(path, spec.text_color);
    }

    // 2. Dashed vertical dividers at critical points in f'(x) row
    if !spec.critical_cols.is_empty() {
        let mut dashed = PathBuilder::stroke(px(1.0)).dash_array(&[px(3.0), px(3.0)]);
        for &col in &spec.critical_cols {
            let ex = cx0 + col_w * (col as f32 + 0.5);
            // Leave a clean gap around the centered `0`
            dashed.move_to(pt(ex, y_row1 + 1.0));
            dashed.line_to(pt(ex, y_row1 + 9.0));
            dashed.move_to(pt(ex, y_row2 - 9.0));
            dashed.line_to(pt(ex, y_row2 - 1.0));
        }
        if let Ok(path) = dashed.build() {
            window.paint_path(path, spec.text_color);
        }
    }

    // 3. Monotonic variation arrows with V arrowheads in f(x) row
    if spec.mode == VariationTableMode::Variation && !spec.arrows.is_empty() {
        let mut arrow_path = PathBuilder::stroke(px(1.6));
        for arrow in &spec.arrows {
            let left_center = cx0 + col_w * (arrow.left_col as f32 + 0.5);
            let right_center = cx0 + col_w * (arrow.right_col as f32 + 0.5);

            let left_pad = if arrow.left_is_pole {
                (col_w * 0.46).min(38.0)
            } else {
                (col_w * 0.30).min(20.0)
            };
            let right_pad = if arrow.right_is_pole {
                (col_w * 0.46).min(38.0)
            } else {
                (col_w * 0.30).min(20.0)
            };

            let x1 = left_center + left_pad;
            let x2 = (right_center - right_pad).max(x1 + 10.0);
            let y1 = vertical_pos_y(arrow.start_pos, y_row2);
            let y2 = vertical_pos_y(arrow.end_pos, y_row2);

            arrow_path.move_to(pt(x1, y1));
            arrow_path.line_to(pt(x2, y2));

            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = dx.hypot(dy);
            if len > 1.0 {
                let ux = dx / len;
                let uy = dy / len;
                let head = 8.5_f32;
                let cos_a = 0.900_f32; // ~25.8 deg
                let sin_a = 0.435_f32;
                let w1x = x2 - head * (ux * cos_a - uy * sin_a);
                let w1y = y2 - head * (ux * sin_a + uy * cos_a);
                let w2x = x2 - head * (ux * cos_a + uy * sin_a);
                let w2y = y2 - head * (-ux * sin_a + uy * cos_a);

                arrow_path.move_to(pt(w1x, w1y));
                arrow_path.line_to(pt(x2, y2));
                arrow_path.line_to(pt(w2x, w2y));
            }
        }
        if let Ok(path) = arrow_path.build() {
            window.paint_path(path, spec.arrow_color);
        }
    }
}

fn pt(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

const fn vertical_pos_y(pos: VerticalPos, row_top: f32) -> f32 {
    match pos {
        VerticalPos::Top => row_top + 24.0,
        VerticalPos::Middle => row_top + 56.0,
        VerticalPos::Bottom => row_top + 88.0,
    }
}

fn header_cell(label: &'static str, height: f32, design: &Design) -> AnyElement {
    h_flex()
        .w(px(HEADER_COL_W))
        .h(px(height))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .font_family(MATH_FONT)
        .italic()
        .text_size(px(16.0))
        .text_color(design.text)
        .child(label)
        .into_any_element()
}

fn render_row_x(analysis: &VariationAnalysis, design: &Design) -> AnyElement {
    let mut cols = h_flex().flex_1().h_full().items_center();
    for (idx, boundary) in analysis.boundaries.iter().enumerate() {
        cols = cols.child(
            h_flex()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .font_family(MATH_FONT)
                .text_size(px(16.0))
                .text_color(design.text)
                .child(boundary.x_display().to_owned()),
        );
        if idx < analysis.intervals.len() {
            cols = cols.child(div().flex_1().h_full());
        }
    }

    h_flex()
        .w_full()
        .h(px(ROW_X_H))
        .items_center()
        .child(header_cell("x", ROW_X_H, design))
        .child(cols)
        .into_any_element()
}

fn render_row_derivative(analysis: &VariationAnalysis, design: &Design) -> AnyElement {
    let mut cols = h_flex().flex_1().h_full().items_center();
    for (idx, boundary) in analysis.boundaries.iter().enumerate() {
        let boundary_cell = match boundary {
            BoundaryCol::Critical { .. } => h_flex()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .font_family(MATH_FONT)
                .text_size(px(16.0))
                .text_color(design.text)
                .child("0")
                .into_any_element(),
            BoundaryCol::LeftEnd { .. }
            | BoundaryCol::RightEnd { .. }
            | BoundaryCol::Pole { .. } => div().flex_1().h_full().into_any_element(),
        };
        cols = cols.child(boundary_cell);

        if let Some(interval) = analysis.intervals.get(idx) {
            cols = cols.child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .justify_center()
                    .font_family(MATH_FONT)
                    .text_size(px(16.0))
                    .text_color(design.text)
                    .child(interval.sign.display()),
            );
        }
    }

    h_flex()
        .w_full()
        .h(px(ROW_DERIV_H))
        .items_center()
        .child(header_cell("f′(x)", ROW_DERIV_H, design))
        .child(cols)
        .into_any_element()
}

fn render_row_function(
    analysis: &VariationAnalysis,
    show_extrema: bool,
    design: &Design,
) -> AnyElement {
    let mut cols = h_flex().flex_1().h_full();
    for (idx, boundary) in analysis.boundaries.iter().enumerate() {
        let cell = match boundary {
            BoundaryCol::LeftEnd { val, pos, .. } | BoundaryCol::RightEnd { val, pos, .. } => {
                positioned_value_cell(&val.display, *pos, design.text)
            }
            BoundaryCol::Critical { y_display, pos, .. } => {
                if show_extrema {
                    positioned_value_cell(y_display, *pos, design.text)
                } else {
                    positioned_value_cell("•", *pos, design.text3)
                }
            }
            BoundaryCol::Pole {
                left_val,
                left_pos,
                right_val,
                right_pos,
                ..
            } => h_flex()
                .flex_1()
                .h_full()
                .gap(px(8.0))
                .child(positioned_side_limit(
                    &left_val.display,
                    *left_pos,
                    true,
                    design,
                ))
                .child(positioned_side_limit(
                    &right_val.display,
                    *right_pos,
                    false,
                    design,
                ))
                .into_any_element(),
        };
        cols = cols.child(cell);

        if idx < analysis.intervals.len() {
            cols = cols.child(div().flex_1().h_full());
        }
    }

    h_flex()
        .w_full()
        .h(px(ROW_FUNC_H))
        .items_center()
        .child(header_cell("f(x)", ROW_FUNC_H, design))
        .child(cols)
        .into_any_element()
}

fn positioned_value_cell(text: &str, pos: VerticalPos, color: gpui_kit::Rgba) -> AnyElement {
    let base = v_flex().flex_1().h_full().items_center();
    let aligned = match pos {
        VerticalPos::Top => base.justify_start().pt(px(12.0)),
        VerticalPos::Middle => base.justify_center(),
        VerticalPos::Bottom => base.justify_end().pb(px(12.0)),
    };
    aligned
        .child(
            div()
                .font_family(MATH_FONT)
                .text_size(px(16.0))
                .line_height(px(20.0))
                .text_color(color)
                .child(text.to_owned()),
        )
        .into_any_element()
}

fn positioned_side_limit(
    text: &str,
    pos: VerticalPos,
    align_right: bool,
    design: &Design,
) -> AnyElement {
    let base = v_flex().flex_1().h_full();
    let horiz = if align_right {
        base.items_end()
    } else {
        base.items_start()
    };
    let aligned = match pos {
        VerticalPos::Top => horiz.justify_start().pt(px(12.0)),
        VerticalPos::Middle => horiz.justify_center(),
        VerticalPos::Bottom => horiz.justify_end().pb(px(12.0)),
    };
    aligned
        .child(
            div()
                .font_family(MATH_FONT)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(design.text)
                .child(text.to_owned()),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use crate::i18n::{Locale, tr_for};

    use super::{
        BoundaryCol, ExtremumKind, Sign, VariationTableMode, VariationTableState,
        analyze_expression, analyze_expression_for, variation_table_to_latex,
    };

    #[test]
    fn analyzes_cubic_polynomial_x3_plus_3x2() {
        let analysis = match analyze_expression("f(x) = x³ + 3x²") {
            Ok(a) => a,
            Err(err) => panic!("expected valid analysis, got error: {err}"),
        };

        assert_eq!(analysis.derivative_display, "f′(x) = 3x² + 6x");
        assert_eq!(analysis.roots_display, "Nghiệm: x = −2, x = 0");
        assert_eq!(analysis.domain_display, "Tập xác định: ℝ");

        let signs: Vec<Sign> = analysis.intervals.iter().map(|i| i.sign).collect();
        assert_eq!(signs, vec![Sign::Positive, Sign::Negative, Sign::Positive]);

        assert_eq!(analysis.boundaries.len(), 4);
        match &analysis.boundaries[1] {
            BoundaryCol::Critical {
                x_display,
                y_display,
                extremum,
                ..
            } => {
                assert_eq!(x_display, "−2");
                assert_eq!(y_display, "4");
                assert_eq!(*extremum, Some(ExtremumKind::LocalMax));
            }
            other => panic!("expected critical max at -2, got {other:?}"),
        }
        match &analysis.boundaries[2] {
            BoundaryCol::Critical {
                x_display,
                y_display,
                extremum,
                ..
            } => {
                assert_eq!(x_display, "0");
                assert_eq!(y_display, "0");
                assert_eq!(*extremum, Some(ExtremumKind::LocalMin));
            }
            other => panic!("expected critical min at 0, got {other:?}"),
        }

        let caption = analysis.caption(VariationTableMode::Variation, true, tr_for(Locale::Vi));
        assert_eq!(
            caption,
            "Đồng biến trên (−∞; −2) và (0; +∞), nghịch biến trên (−2; 0). Cực đại f(−2) = 4, cực tiểu f(0) = 0."
        );

        let en_analysis = match analyze_expression_for("f(x) = x³ + 3x²", Locale::En) {
            Ok(a) => a,
            Err(err) => panic!("expected valid English analysis, got error: {err}"),
        };
        assert_eq!(en_analysis.roots_display, "Roots: x = −2, x = 0");
        assert_eq!(en_analysis.domain_display, "Domain: ℝ");
        assert_eq!(
            en_analysis.caption(VariationTableMode::Variation, true, tr_for(Locale::En)),
            "Increasing on (−∞; −2) and (0; +∞), decreasing on (−2; 0). Local max f(−2) = 4, local min f(0) = 0."
        );
    }

    #[test]
    fn analyzes_quartic_polynomial_x4_minus_2x2() {
        let analysis = match analyze_expression("x^4 - 2x^2") {
            Ok(a) => a,
            Err(err) => panic!("expected valid analysis, got error: {err}"),
        };

        assert_eq!(analysis.derivative_display, "f′(x) = 4x³ − 4x");
        assert_eq!(analysis.roots_display, "Nghiệm: x = −1, x = 0, x = 1");

        let signs: Vec<Sign> = analysis.intervals.iter().map(|i| i.sign).collect();
        assert_eq!(
            signs,
            vec![
                Sign::Negative,
                Sign::Positive,
                Sign::Negative,
                Sign::Positive,
            ]
        );
        assert_eq!(analysis.boundaries.len(), 5);
        match &analysis.boundaries[1] {
            BoundaryCol::Critical {
                x_display,
                y_display,
                extremum,
                ..
            } => {
                assert_eq!(x_display, "−1");
                assert_eq!(y_display, "−1");
                assert_eq!(*extremum, Some(ExtremumKind::LocalMin));
            }
            other => panic!("expected local min at -1, got {other:?}"),
        }
        match &analysis.boundaries[2] {
            BoundaryCol::Critical {
                x_display,
                y_display,
                extremum,
                ..
            } => {
                assert_eq!(x_display, "0");
                assert_eq!(y_display, "0");
                assert_eq!(*extremum, Some(ExtremumKind::LocalMax));
            }
            other => panic!("expected local max at 0, got {other:?}"),
        }
    }

    #[test]
    fn analyzes_rational_function_with_vertical_asymptote_pole() {
        let analysis = match analyze_expression(r"\frac{2x - 1}{x - 1}") {
            Ok(a) => a,
            Err(err) => panic!("expected valid rational analysis, got error: {err}"),
        };

        assert_eq!(analysis.derivative_display, "f′(x) = −1 / (x − 1)²");
        assert_eq!(analysis.roots_display, "Nghiệm: vô nghiệm");
        assert_eq!(analysis.domain_display, "Tập xác định: ℝ \\ {1}");

        let signs: Vec<Sign> = analysis.intervals.iter().map(|i| i.sign).collect();
        assert_eq!(signs, vec![Sign::Negative, Sign::Negative]);

        assert_eq!(analysis.boundaries.len(), 3);
        match &analysis.boundaries[1] {
            BoundaryCol::Pole {
                x_display,
                left_val,
                right_val,
                ..
            } => {
                assert_eq!(x_display, "1");
                assert_eq!(left_val.display, "−∞");
                assert_eq!(right_val.display, "+∞");
            }
            other => panic!("expected vertical asymptote pole at 1, got {other:?}"),
        }
    }

    #[test]
    fn generates_latex_for_variation_and_sign_modes() {
        let variation_state = VariationTableState {
            mode: VariationTableMode::Variation,
            expr: "x^3 + 3x^2".to_owned(),
            auto_compute: true,
            show_extrema: true,
        };
        let latex = variation_table_to_latex(&variation_state);
        assert!(latex.contains(r"\begin{array}{c|ccccccc}"));
        assert!(latex.contains(r"x & -\infty &  & -2 &  & 0 &  & +\infty"));
        assert!(latex.contains(r"\nearrow"));
        assert!(latex.contains(r"\searrow"));
        assert!(latex.contains('4'));

        let rational_state = VariationTableState {
            mode: VariationTableMode::Variation,
            expr: "(2x - 1)/(x - 1)".to_owned(),
            auto_compute: true,
            show_extrema: true,
        };
        let rational_latex = variation_table_to_latex(&rational_state);
        assert!(rational_latex.contains(r"\|"));
        assert!(rational_latex.contains(r"-\infty \| +\infty"));

        let sign_state = VariationTableState {
            mode: VariationTableMode::Sign,
            expr: "x^3 + 3x^2".to_owned(),
            auto_compute: true,
            show_extrema: true,
        };
        let sign_latex = variation_table_to_latex(&sign_state);
        assert!(sign_latex.contains(r"f'(x)"));
        assert!(!sign_latex.contains(r"\nearrow"));
    }

    #[test]
    fn analyzes_quadratic_over_linear_rational_and_latex_braces() {
        let analysis = match analyze_expression(r"\frac{x^{2} + 3}{x - 1}") {
            Ok(a) => a,
            Err(err) => panic!("expected valid rational analysis, got error: {err}"),
        };

        assert_eq!(
            analysis.derivative_display,
            "f′(x) = (x² − 2x − 3) / (x − 1)²"
        );
        assert_eq!(analysis.roots_display, "Nghiệm: x = −1, x = 3");
        assert_eq!(analysis.domain_display, "Tập xác định: ℝ \\ {1}");

        let signs: Vec<Sign> = analysis.intervals.iter().map(|i| i.sign).collect();
        assert_eq!(
            signs,
            vec![
                Sign::Positive,
                Sign::Negative,
                Sign::Negative,
                Sign::Positive,
            ]
        );
        assert!(matches!(analysis.boundaries[2], BoundaryCol::Pole { .. }));

        let bell = match analyze_expression("1/(1 + x^2)") {
            Ok(a) => a,
            Err(err) => panic!("expected valid bell rational analysis, got error: {err}"),
        };
        assert_eq!(bell.domain_display, "Tập xác định: ℝ");
        assert_eq!(bell.roots_display, "Nghiệm: x = 0");
        assert_eq!(
            bell.intervals.iter().map(|i| i.sign).collect::<Vec<_>>(),
            vec![Sign::Positive, Sign::Negative]
        );
    }

    #[test]
    fn exports_variation_and_sign_table_svg_and_png() {
        use super::{export_variation_table_svg_for, export_variation_table_svg_with_options_for};
        use crate::design::{Design, ThemeMode};

        let light = Design::for_mode(ThemeMode::Light);
        let variation_state = VariationTableState {
            mode: VariationTableMode::Variation,
            expr: "x^3 + 3x^2".to_owned(),
            auto_compute: true,
            show_extrema: true,
        };
        let svg = export_variation_table_svg_for(&variation_state, light, Locale::En);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("f′(x)"));
        assert!(svg.contains("f(x)"));
        assert!(svg.contains("<polyline points="));
        assert!(svg.contains("<rect x=\"0\" y=\"0\""));
        assert!(svg.ends_with("</svg>"));

        let transparent_svg =
            export_variation_table_svg_with_options_for(&variation_state, light, Locale::Vi, true);
        assert!(!transparent_svg.contains("<rect x=\"0\" y=\"0\""));
        let Ok(png) = openmath_adapter_omml::svg_to_png_bytes(&transparent_svg, 300) else {
            panic!("variation table SVG should rasterize to PNG");
        };
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

        let rational_state = VariationTableState {
            mode: VariationTableMode::Sign,
            expr: "(2x - 1)/(x - 1)".to_owned(),
            auto_compute: true,
            show_extrema: true,
        };
        let sign_svg = export_variation_table_svg_for(&rational_state, light, Locale::En);
        assert!(sign_svg.contains("Sign table"));
        assert!(!sign_svg.contains("<polyline points="));
    }
}
