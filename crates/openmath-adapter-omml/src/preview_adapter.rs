use std::time::Instant;

use openmath_app::{AppError, OmmlCodecPort, PreviewRendererPort};
use openmath_domain::{
    DelimiterKind, InsertMode, LatexSource, MathNode, MatrixKind, NaryOperator, RenderedPreview,
};

use crate::omml_writer::QuickXmlOmmlCodec;
use crate::parser::parse_latex_ast;

/// Fast in-process preview generator producing Unicode math + `MathML` + OMML.
#[derive(Debug, Default)]
pub struct StructuredPreviewRenderer {
    codec: QuickXmlOmmlCodec,
}

impl StructuredPreviewRenderer {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            codec: QuickXmlOmmlCodec::new(),
        }
    }
}

impl PreviewRendererPort for StructuredPreviewRenderer {
    fn render_preview(&self, src: &LatexSource) -> Result<RenderedPreview, AppError> {
        let start = Instant::now();
        let ast = parse_latex_ast(src.as_str())?;
        let unicode_math = format_unicode(&ast);
        let mathml = self.codec.latex_to_mathml(src)?;
        let omml = self.codec.latex_to_omml(src, InsertMode::Inline, 12.0)?;
        let elapsed_micros = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);

        Ok(RenderedPreview {
            unicode_math,
            mathml,
            omath_fragment: omml.omath_fragment,
            elapsed_micros,
        })
    }
}

fn format_unicode(node: &MathNode) -> String {
    match node {
        MathNode::Row(items) => items.iter().map(format_unicode).collect::<Vec<_>>().join(" "),
        MathNode::Identifier(s) | MathNode::Number(s) | MathNode::Operator(s) => s.clone(),
        MathNode::Text { content, .. } | MathNode::Chemistry(content) => content.clone(),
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
        MathNode::Radical { index, radicand } => {
            let r = format_unicode(radicand);
            match index {
                Some(idx) => format!("{}√({r})", to_superscript(&format_unicode(idx))),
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
                out.push_str(&to_subscript(&format_unicode(sub)));
            }
            if let Some(sup) = superscript {
                out.push_str(&to_superscript(&format_unicode(sup)));
            }
            out
        }
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => {
            let sym = match operator {
                NaryOperator::Integral => "∫",
                NaryOperator::DoubleIntegral => "∬",
                NaryOperator::ContourIntegral => "∮",
                NaryOperator::Sum => "∑",
                NaryOperator::Product => "∏",
                NaryOperator::Coproduct => "∐",
                NaryOperator::Union => "⋃",
                NaryOperator::Intersection => "⋂",
            };
            let mut out = sym.to_string();
            if let Some(l) = lower {
                out.push_str(&to_subscript(&format_unicode(l)));
            }
            if let Some(u) = upper {
                out.push_str(&to_superscript(&format_unicode(u)));
            }
            let b = format_unicode(body);
            if !b.is_empty() {
                out.push(' ');
                out.push_str(&b);
            }
            out
        }
        MathNode::Matrix { kind, rows } => {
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
        MathNode::Delimiter { left, right, body } => {
            format!(
                "{}{}{}",
                delim_ch(*left),
                format_unicode(body),
                delim_ch(*right)
            )
        }
        MathNode::Accent { symbol, base } => format!("{}{}", format_unicode(base), symbol),
    }
}

const fn delim_ch(kind: DelimiterKind) -> &'static str {
    match kind {
        DelimiterKind::ParenOpen => "(",
        DelimiterKind::ParenClose => ")",
        DelimiterKind::BracketOpen => "[",
        DelimiterKind::BracketClose => "]",
        DelimiterKind::BraceOpen => "{",
        DelimiterKind::BraceClose => "}",
        DelimiterKind::Pipe => "|",
        DelimiterKind::DoublePipe => "‖",
        DelimiterKind::AngleOpen => "⟨",
        DelimiterKind::AngleClose => "⟩",
        DelimiterKind::Empty => "",
    }
}

fn to_superscript(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            '+' => '⁺',
            '-' => '⁻',
            'n' => 'ⁿ',
            'i' => 'ⁱ',
            _ => c,
        })
        .collect()
}

fn to_subscript(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0' => '₀',
            '1' => '₁',
            '2' => '₂',
            '3' => '₃',
            '4' => '₄',
            '5' => '₅',
            '6' => '₆',
            '7' => '₇',
            '8' => '₈',
            '9' => '₉',
            '+' => '₊',
            '-' => '₋',
            'i' => 'ᵢ',
            'n' => 'ₙ',
            'x' => 'ₓ',
            _ => c,
        })
        .collect()
}
