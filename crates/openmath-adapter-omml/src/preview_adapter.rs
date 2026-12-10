use std::time::Instant;

use openmath_app::{AppError, PreviewRendererPort};
use openmath_domain::{
    EnclosureKind, InsertMode, LatexSource, MathNode, MatrixKind, NaryOperator, RenderedPreview,
    StackPosition,
};

use crate::chemistry::format_chemistry_unicode;
use crate::mathml_writer::ast_to_mathml;
use crate::omml_writer::serialize_omath_fragment;
use crate::parser::parse_latex_ast;

/// Fast in-process preview generator producing Unicode math + `MathML` + OMML
/// from a single AST parse pass.
#[derive(Debug, Default)]
pub struct StructuredPreviewRenderer;

impl StructuredPreviewRenderer {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl PreviewRendererPort for StructuredPreviewRenderer {
    fn render_preview(&self, src: &LatexSource) -> Result<RenderedPreview, AppError> {
        let start = Instant::now();
        let ast = parse_latex_ast(src.as_str())?;
        let unicode_math = format_unicode(&ast);
        let mathml = ast_to_mathml(&ast)?;
        let omath_fragment = serialize_omath_fragment(&ast, InsertMode::Inline, 12.0)?;
        let elapsed_micros = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);

        Ok(RenderedPreview {
            unicode_math,
            mathml,
            omath_fragment,
            elapsed_micros,
            ast: Some(ast),
        })
    }
}

fn format_unicode(node: &MathNode) -> String {
    match node {
        MathNode::Row(items) => format_row(items),
        MathNode::Identifier(s) => {
            if s == "\\mathbb{}" {
                String::new()
            } else {
                s.clone()
            }
        }
        MathNode::Number(s) | MathNode::Operator(s) => s.clone(),
        MathNode::Text { content, .. } => content.clone(),
        MathNode::Chemistry(expr) => format_chemistry_unicode(expr),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => {
            let n = format_unicode(numerator);
            let d = format_unicode(denominator);
            if *show_bar {
                format!("({n}) / ({d})")
            } else {
                format!("C({n}, {d})")
            }
        }
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => String::new(),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => {
            let n = format_unicode(numerator);
            let d = format_unicode(denominator);
            format!("{n}/{d}")
        }
        MathNode::Radical { index, radicand } => {
            let r = format_unicode(radicand);
            match index {
                Some(idx) => format!("{}√({r})", format_superscript_text(&format_unicode(idx))),
                None => format!("√({r})"),
            }
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => {
            let mut out = format_unicode(base);
            if let Some(sub) = subscript {
                out.push_str(&format_subscript_text(&format_unicode(sub)));
            }
            if let Some(sup) = superscript {
                out.push_str(&format_superscript_text(&format_unicode(sup)));
            }
            out
        }
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => format_nary_unicode(*operator, lower.as_deref(), upper.as_deref(), body),
        MathNode::Matrix { kind, rows } => format_matrix_unicode(*kind, rows),
        MathNode::Delimiter { left, right, body } => {
            format!(
                "{}{}{}",
                left.as_str(),
                format_unicode(body),
                right.as_str()
            )
        }
        MathNode::Accent { symbol, base } => format_accent_unicode(symbol, base),
        MathNode::Enclosure { kind, body, label } => {
            let inner = format_unicode(body);
            let lbl_suffix = label
                .as_deref()
                .map_or_default(|l| format!(" ({})", format_unicode(l)));
            match kind {
                EnclosureKind::Boxed => format!("[{inner}]"),
                EnclosureKind::Cancel => format!("/{inner}/"),
                EnclosureKind::Overbrace | EnclosureKind::Underbrace => {
                    format!("{inner}{lbl_suffix}")
                }
            }
        }
        MathNode::Stacked {
            base,
            annotation,
            position,
        } => {
            let b = format_unicode(base);
            let a = format_unicode(annotation);
            match position {
                StackPosition::Over => format!("{b}^({a})"),
                StackPosition::Under => format!("{b}_({a})"),
            }
        }
        MathNode::AlignedArray { rows, .. } => rows
            .iter()
            .map(|r| r.iter().map(format_unicode).collect::<Vec<_>>().join("  "))
            .collect::<Vec<_>>()
            .join(" ; "),
        MathNode::Colored { body, .. } => format_unicode(body),
        MathNode::LabeledArrow {
            arrow,
            above,
            below,
        } => {
            let a = format_unicode(above);
            let b = below.as_deref().map(format_unicode).unwrap_or_default();
            match (a.is_empty(), b.is_empty()) {
                (true, true) => arrow.clone(),
                (false, true) => format!("{arrow}^({a})"),
                (true, false) => format!("{arrow}_({b})"),
                (false, false) => format!("{arrow}^({a})_({b})"),
            }
        }
    }
}

fn format_nary_unicode(
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
) -> String {
    let sym = match operator {
        NaryOperator::Integral => "∫",
        NaryOperator::DoubleIntegral => "∬",
        NaryOperator::TripleIntegral => "∭",
        NaryOperator::ContourIntegral => "∮",
        NaryOperator::SurfaceIntegral => "∯",
        NaryOperator::Sum => "∑",
        NaryOperator::Product => "∏",
        NaryOperator::Coproduct => "∐",
        NaryOperator::Union => "⋃",
        NaryOperator::Intersection => "⋂",
        NaryOperator::DirectSum => "⨁",
    };
    let mut out = sym.to_string();
    if let Some(l) = lower {
        out.push_str(&format_subscript_text(&format_unicode(l)));
    }
    if let Some(u) = upper {
        out.push_str(&format_superscript_text(&format_unicode(u)));
    }
    let b = format_unicode(body);
    if !b.is_empty() {
        out.push(' ');
        out.push_str(&b);
    }
    out
}

fn format_matrix_unicode(kind: MatrixKind, rows: &[Vec<MathNode>]) -> String {
    let (open, close) = match kind {
        MatrixKind::Plain => ("", ""),
        MatrixKind::Parentheses => ("(", ")"),
        MatrixKind::Brackets => ("[", "]"),
        MatrixKind::Braces => ("{", "}"),
        MatrixKind::VerticalBars => ("|", "|"),
        MatrixKind::DoubleVerticalBars => ("‖", "‖"),
        MatrixKind::Cases => ("{ ", ""),
    };
    let formatted_rows = rows
        .iter()
        .map(|r| r.iter().map(format_unicode).collect::<Vec<_>>().join(", "))
        .collect::<Vec<_>>()
        .join(" ; ");
    format!("{open}{formatted_rows}{close}")
}

fn format_accent_unicode(symbol: &str, base: &MathNode) -> String {
    let text = format_unicode(base);
    if symbol == "⌒" {
        return format!("⌒{text}");
    }
    if matches!(symbol, "\u{0332}" | "\u{0305}") {
        let mut out = String::with_capacity(text.len() * 2);
        for ch in text.chars() {
            out.push(ch);
            if !ch.is_whitespace() {
                out.push_str(symbol);
            }
        }
        out
    } else {
        format!("{text}{symbol}")
    }
}

fn format_row(items: &[MathNode]) -> String {
    let mut out = String::new();
    for (idx, item) in items.iter().enumerate() {
        let piece = format_unicode(item);
        if piece.is_empty() {
            continue;
        }
        if idx > 0 && needs_space_between(&items[idx - 1], item, &out) {
            out.push(' ');
        }
        out.push_str(&piece);
    }
    out
}

fn needs_space_between(prev: &MathNode, next: &MathNode, current_out: &str) -> bool {
    if current_out.is_empty() || current_out.ends_with(char::is_whitespace) {
        return false;
    }

    if is_opening_punct(prev) || is_closing_or_post_punct(next) {
        return false;
    }

    if is_spaced_operator(prev)
        || is_spaced_operator(next)
        || matches!(prev, MathNode::LabeledArrow { .. })
        || matches!(next, MathNode::LabeledArrow { .. })
    {
        return true;
    }

    if matches!(prev, MathNode::Operator(op) if matches!(op.as_str(), "," | ";")) {
        return true;
    }

    if matches!(
        prev,
        MathNode::Text { .. } | MathNode::Nary { .. } | MathNode::Fraction { .. }
    ) || matches!(
        next,
        MathNode::Text { .. } | MathNode::Nary { .. } | MathNode::Fraction { .. }
    ) {
        return true;
    }

    if let MathNode::Script { base, .. } = prev
        && matches!(base.as_ref(), MathNode::Text { .. })
    {
        return true;
    }

    false
}

fn is_opening_punct(node: &MathNode) -> bool {
    matches!(node, MathNode::Operator(op) if matches!(op.as_str(), "(" | "[" | "{"))
}

fn is_closing_or_post_punct(node: &MathNode) -> bool {
    matches!(
        node,
        MathNode::Operator(op) if matches!(op.as_str(), ")" | "]" | "}" | "," | ";" | ":" | "!" | "°")
    )
}

fn is_spaced_operator(node: &MathNode) -> bool {
    matches!(
        node,
        MathNode::Operator(op)
            if matches!(
                op.as_str(),
                "+" | "-"
                    | "="
                    | "<"
                    | ">"
                    | "×"
                    | "·"
                    | "÷"
                    | "±"
                    | "∓"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∼"
                    | "≅"
                    | "∝"
                    | "→"
                    | "←"
                    | "↔"
                    | "⇒"
                    | "⇐"
                    | "⇔"
                    | "⟺"
                    | "⟹"
                    | "⟸"
                    | "↦"
                    | "∈"
                    | "∉"
                    | "⊂"
                    | "⊆"
                    | "⊃"
                    | "⊇"
                    | "∪"
                    | "∩"
                    | "∖"
                    | "∴"
                    | "∵"
            )
    )
}

/// Converts text into Unicode superscript characters when every character has a
/// superscript glyph, falling back to `^x` or `^(...)` otherwise.
#[must_use]
pub(crate) fn format_superscript_text(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut mapped = String::with_capacity(trimmed.len() * 2);
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if let Some(sup) = map_superscript_char(ch) {
            mapped.push(sup);
        } else {
            return if trimmed.chars().count() == 1 {
                format!("^{trimmed}")
            } else {
                format!("^({trimmed})")
            };
        }
    }
    mapped
}

/// Converts text into Unicode subscript characters when every character has a
/// subscript glyph, falling back to `_x` or `_(...)` otherwise.
#[must_use]
pub(crate) fn format_subscript_text(s: &str) -> String {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut mapped = String::with_capacity(trimmed.len() * 2);
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if let Some(sub) = map_subscript_char(ch) {
            mapped.push(sub);
        } else {
            return if trimmed.chars().count() == 1 {
                format!("_{trimmed}")
            } else {
                format!("_({trimmed})")
            };
        }
    }
    mapped
}

const fn map_superscript_char(c: char) -> Option<char> {
    match c {
        '0' | '⁰' => Some('⁰'),
        '1' | '¹' => Some('¹'),
        '2' | '²' => Some('²'),
        '3' | '³' => Some('³'),
        '4' | '⁴' => Some('⁴'),
        '5' | '⁵' => Some('⁵'),
        '6' | '⁶' => Some('⁶'),
        '7' | '⁷' => Some('⁷'),
        '8' | '⁸' => Some('⁸'),
        '9' | '⁹' => Some('⁹'),
        '+' | '⁺' => Some('⁺'),
        '-' | '⁻' => Some('⁻'),
        '=' | '⁼' => Some('⁼'),
        '(' | '⁽' => Some('⁽'),
        ')' | '⁾' => Some('⁾'),
        'a' | 'ᵃ' => Some('ᵃ'),
        'b' | 'ᵇ' => Some('ᵇ'),
        'c' | 'ᶜ' => Some('ᶜ'),
        'd' | 'ᵈ' => Some('ᵈ'),
        'e' | 'ᵉ' => Some('ᵉ'),
        'f' | 'ᶠ' => Some('ᶠ'),
        'g' | 'ᵍ' => Some('ᵍ'),
        'h' | 'ʰ' => Some('ʰ'),
        'i' | 'ⁱ' => Some('ⁱ'),
        'j' | 'ʲ' => Some('ʲ'),
        'k' | 'ᵏ' => Some('ᵏ'),
        'l' | 'ˡ' => Some('ˡ'),
        'm' | 'ᵐ' => Some('ᵐ'),
        'n' | 'ⁿ' => Some('ⁿ'),
        'o' | 'ᵒ' => Some('ᵒ'),
        'p' | 'ᵖ' => Some('ᵖ'),
        'r' | 'ʳ' => Some('ʳ'),
        's' | 'ˢ' => Some('ˢ'),
        't' | 'ᵗ' => Some('ᵗ'),
        'u' | 'ᵘ' => Some('ᵘ'),
        'v' | 'ᵛ' => Some('ᵛ'),
        'w' | 'ʷ' => Some('ʷ'),
        'x' | 'ˣ' => Some('ˣ'),
        'y' | 'ʸ' => Some('ʸ'),
        'z' | 'ᶻ' => Some('ᶻ'),
        'A' | 'ᴬ' => Some('ᴬ'),
        'B' | 'ᴮ' => Some('ᴮ'),
        'D' | 'ᴰ' => Some('ᴰ'),
        'E' | 'ᴱ' => Some('ᴱ'),
        'G' | 'ᴳ' => Some('ᴳ'),
        'H' | 'ᴴ' => Some('ᴴ'),
        'I' | 'ᴵ' => Some('ᴵ'),
        'J' | 'ᴶ' => Some('ᴶ'),
        'K' | 'ᴷ' => Some('ᴷ'),
        'L' | 'ᴸ' => Some('ᴸ'),
        'M' | 'ᴹ' => Some('ᴹ'),
        'N' | 'ᴺ' => Some('ᴺ'),
        'O' | 'ᴼ' => Some('ᴼ'),
        'P' | 'ᴾ' => Some('ᴾ'),
        'R' | 'ᴿ' => Some('ᴿ'),
        'T' | 'ᵀ' => Some('ᵀ'),
        'U' | 'ᵁ' => Some('ᵁ'),
        'V' | 'ⱽ' => Some('ⱽ'),
        'W' | 'ᵂ' => Some('ᵂ'),
        'α' | 'ᵅ' => Some('ᵅ'),
        'β' | 'ᵝ' => Some('ᵝ'),
        'γ' | 'ᵞ' => Some('ᵞ'),
        'δ' | 'ᵟ' => Some('ᵟ'),
        'ε' | 'ᵋ' => Some('ᵋ'),
        'θ' | 'ᶿ' => Some('ᶿ'),
        'φ' | 'ᵠ' => Some('ᵠ'),
        'χ' | 'ᵡ' => Some('ᵡ'),
        _ => None,
    }
}

const fn map_subscript_char(c: char) -> Option<char> {
    match c {
        '0' | '₀' => Some('₀'),
        '1' | '₁' => Some('₁'),
        '2' | '₂' => Some('₂'),
        '3' | '₃' => Some('₃'),
        '4' | '₄' => Some('₄'),
        '5' | '₅' => Some('₅'),
        '6' | '₆' => Some('₆'),
        '7' | '₇' => Some('₇'),
        '8' | '₈' => Some('₈'),
        '9' | '₉' => Some('₉'),
        '+' | '₊' => Some('₊'),
        '-' | '₋' => Some('₋'),
        '=' | '₌' => Some('₌'),
        '(' | '₍' => Some('₍'),
        ')' | '₎' => Some('₎'),
        'a' | 'ₐ' => Some('ₐ'),
        'e' | 'ₑ' => Some('ₑ'),
        'h' | 'ₕ' => Some('ₕ'),
        'i' | 'ᵢ' => Some('ᵢ'),
        'j' | 'ⱼ' => Some('ⱼ'),
        'k' | 'ₖ' => Some('ₖ'),
        'l' | 'ₗ' => Some('ₗ'),
        'm' | 'ₘ' => Some('ₘ'),
        'n' | 'ₙ' => Some('ₙ'),
        'o' | 'ₒ' => Some('ₒ'),
        'p' | 'ₚ' => Some('ₚ'),
        'r' | 'ᵣ' => Some('ᵣ'),
        's' | 'ₛ' => Some('ₛ'),
        't' | 'ₜ' => Some('ₜ'),
        'u' | 'ᵤ' => Some('ᵤ'),
        'v' | 'ᵥ' => Some('ᵥ'),
        'x' | 'ₓ' => Some('ₓ'),
        'β' | 'ᵦ' => Some('ᵦ'),
        'γ' | 'ᵧ' => Some('ᵧ'),
        'ρ' | 'ᵨ' => Some('ᵨ'),
        'φ' | 'ᵩ' => Some('ᵩ'),
        'χ' | 'ᵪ' => Some('ᵪ'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(latex: &str) -> Result<RenderedPreview, AppError> {
        let src = LatexSource::parse(latex)?;
        StructuredPreviewRenderer::new().render_preview(&src)
    }

    #[test]
    fn renders_single_pass_preview_with_scripts_and_fallback() -> Result<(), AppError> {
        let p = preview("\\int_{0}^{\\infty} e^{-x^2} dx")?;
        assert_eq!(p.unicode_math, "∫₀^∞ e⁻ˣ²dx");
        assert!(p.mathml.contains("<math"));
        assert!(p.omath_fragment.contains("<m:nary>"));

        let lim = preview("\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1")?;
        assert_eq!(lim.unicode_math, "lim_(x → 0) (sin x) / (x) = 1");
        assert!(lim.mathml.contains("<munder><mo>lim</mo>"));
        assert!(lim.omath_fragment.contains("<m:limLow>"));
        Ok(())
    }

    #[test]
    fn renders_chemistry_preview_nicely() -> Result<(), AppError> {
        let p = preview("\\ce{2H2 + O2 -> 2H2O}")?;
        assert_eq!(p.unicode_math, "2H₂ + O₂ → 2H₂O");
        assert!(p.omath_fragment.contains("<m:sSub>"));
        assert!(p.mathml.contains("<msub>"));

        let ionic = preview("\\ce{Fe^{2+} + 2OH- -> Fe(OH)2}")?;
        assert_eq!(ionic.unicode_math, "Fe²⁺ + 2OH⁻ → Fe(OH)₂");

        let eq = preview("\\ce{A <=> B}")?;
        assert_eq!(eq.unicode_math, "A ⇌ B");
        Ok(())
    }

    #[test]
    fn renders_rich_superscripts_subscripts_and_blackboard_bold() -> Result<(), AppError> {
        let p = preview("a_{k+1} + x^{n-1} \\in \\mathbb{R}")?;
        assert_eq!(p.unicode_math, "aₖ₊₁ + xⁿ⁻¹ ∈ ℝ");
        Ok(())
    }

    #[test]
    fn renders_new_nary_operators_and_empty_mathbb_cleanly() -> Result<(), AppError> {
        assert_eq!(preview("\\iiint_{V}")?.unicode_math, "∭_V");
        assert_eq!(preview("\\oiint_{S}")?.unicode_math, "∯_S");
        assert_eq!(preview("\\bigoplus_{i=1}^{n} V_i")?.unicode_math, "⨁ᵢ₌₁ⁿ Vᵢ");
        assert_eq!(preview("\\mathbb{}")?.unicode_math, "");
        Ok(())
    }
}
