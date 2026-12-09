use std::io::Cursor;

use openmath_app::AppError;
use openmath_domain::{DelimiterKind, MathNode, MatrixKind, NaryOperator};
use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};

use crate::chemistry::{ChemToken, parse_chemistry};

const MATHML_NS: &str = "http://www.w3.org/1998/Math/MathML";

/// Serializes a `MathNode` AST into `MathML` Core markup.
pub fn ast_to_mathml(node: &MathNode) -> Result<String, AppError> {
    let mut w = Writer::new(Cursor::new(Vec::new()));
    let mut root = BytesStart::new("math");
    root.push_attribute(("xmlns", MATHML_NS));
    write_start(&mut w, root)?;
    write_node(&mut w, node)?;
    write_end(&mut w, "math")?;
    let bytes = w.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| AppError::ConversionFailed(e.to_string()))
}

fn write_node(w: &mut Writer<Cursor<Vec<u8>>>, node: &MathNode) -> Result<(), AppError> {
    match node {
        MathNode::Row(items) => write_tag(w, "mrow", |w| {
            for item in items {
                write_node(w, item)?;
            }
            Ok(())
        }),
        MathNode::Identifier(id) => write_text_tag(w, "mi", id),
        MathNode::Number(n) => write_text_tag(w, "mn", n),
        MathNode::Operator(op) => write_text_tag(w, "mo", op),
        MathNode::Text { content, .. } => write_text_tag(w, "mtext", content),
        MathNode::Chemistry(expr) => write_chemistry(w, expr),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => {
            let mut el = BytesStart::new("mfrac");
            if !show_bar {
                el.push_attribute(("linethickness", "0"));
            }
            write_start(w, el)?;
            write_node(w, numerator)?;
            write_node(w, denominator)?;
            write_end(w, "mfrac")
        }
        MathNode::Radical { index, radicand } => {
            if let Some(deg) = index {
                write_tag(w, "mroot", |w| {
                    write_node(w, radicand)?;
                    write_node(w, deg)
                })
            } else {
                write_tag(w, "msqrt", |w| write_node(w, radicand))
            }
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => write_script(w, base, subscript.as_deref(), superscript.as_deref()),
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => write_nary(w, *operator, lower.as_deref(), upper.as_deref(), body),
        MathNode::Matrix { kind, rows } => write_matrix(w, *kind, rows),
        MathNode::Delimiter { left, right, body } => write_tag(w, "mrow", |w| {
            let l = delim_str(*left);
            if !l.is_empty() {
                write_text_tag(w, "mo", l)?;
            }
            write_node(w, body)?;
            let r = delim_str(*right);
            if !r.is_empty() {
                write_text_tag(w, "mo", r)?;
            }
            Ok(())
        }),
        MathNode::Accent { symbol, base } => write_accent(w, symbol, base),
    }
}

fn write_accent(
    w: &mut Writer<Cursor<Vec<u8>>>,
    symbol: &str,
    base: &MathNode,
) -> Result<(), AppError> {
    if symbol == "\u{0332}" {
        return write_tag(w, "munder", |w| {
            write_node(w, base)?;
            write_text_tag(w, "mo", "_")
        });
    }
    let glyph = match symbol {
        "\u{20D7}" => "→",
        "\u{0302}" => "^",
        "\u{0303}" => "~",
        "\u{0305}" => "‾",
        "\u{0304}" => "¯",
        "\u{0307}" => "˙",
        "\u{0308}" => "¨",
        other => other,
    };
    write_tag(w, "mover", |w| {
        write_node(w, base)?;
        write_text_tag(w, "mo", glyph)
    })
}

fn limit_operator_name(base: &MathNode) -> Option<&str> {
    match base {
        MathNode::Text { content, .. }
            if matches!(
                content.as_str(),
                "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "argmax" | "argmin"
            ) =>
        {
            Some(content.as_str())
        }
        _ => None,
    }
}

fn write_script(
    w: &mut Writer<Cursor<Vec<u8>>>,
    base: &MathNode,
    sub: Option<&MathNode>,
    sup: Option<&MathNode>,
) -> Result<(), AppError> {
    if let Some(op_name) = limit_operator_name(base) {
        return match (sub, sup) {
            (Some(s), Some(p)) => write_tag(w, "munderover", |w| {
                write_text_tag(w, "mo", op_name)?;
                write_node(w, s)?;
                write_node(w, p)
            }),
            (Some(s), None) => write_tag(w, "munder", |w| {
                write_text_tag(w, "mo", op_name)?;
                write_node(w, s)
            }),
            (None, Some(p)) => write_tag(w, "mover", |w| {
                write_text_tag(w, "mo", op_name)?;
                write_node(w, p)
            }),
            (None, None) => write_text_tag(w, "mo", op_name),
        };
    }

    match (sub, sup) {
        (Some(s), Some(p)) => write_tag(w, "msubsup", |w| {
            write_node(w, base)?;
            write_node(w, s)?;
            write_node(w, p)
        }),
        (Some(s), None) => write_tag(w, "msub", |w| {
            write_node(w, base)?;
            write_node(w, s)
        }),
        (None, Some(p)) => write_tag(w, "msup", |w| {
            write_node(w, base)?;
            write_node(w, p)
        }),
        (None, None) => write_node(w, base),
    }
}

fn write_chemistry(w: &mut Writer<Cursor<Vec<u8>>>, expr: &str) -> Result<(), AppError> {
    let tokens = parse_chemistry(expr);
    write_tag(w, "mrow", |w| write_chem_tokens(w, &tokens))
}

fn write_chem_tokens(w: &mut Writer<Cursor<Vec<u8>>>, tokens: &[ChemToken]) -> Result<(), AppError> {
    for token in tokens {
        write_chem_token(w, token)?;
    }
    Ok(())
}

fn write_chem_token(w: &mut Writer<Cursor<Vec<u8>>>, token: &ChemToken) -> Result<(), AppError> {
    match token {
        ChemToken::Number(s) => write_text_tag(w, "mn", s),
        ChemToken::Text(s) => {
            if s.is_empty() {
                write_empty_tag(w, "mrow")
            } else {
                write_text_tag(w, "mtext", s)
            }
        }
        ChemToken::Space => {
            let mut el = BytesStart::new("mspace");
            el.push_attribute(("width", "0.25em"));
            w.write_event(Event::Empty(el)).map_err(|e| xml_err(&e))
        }
        ChemToken::Operator(op) => write_text_tag(w, "mo", op),
        ChemToken::Group { open, close, inner } => write_tag(w, "mrow", |w| {
            let mut open_buf = [0u8; 4];
            let mut close_buf = [0u8; 4];
            write_text_tag(w, "mo", open.encode_utf8(&mut open_buf))?;
            write_chem_tokens(w, inner)?;
            write_text_tag(w, "mo", close.encode_utf8(&mut close_buf))
        }),
        ChemToken::Script {
            base,
            subscript,
            superscript,
        } => match (subscript.as_deref(), superscript.as_deref()) {
            (Some(sub), Some(sup)) => write_tag(w, "msubsup", |w| {
                write_chem_token(w, base)?;
                write_chem_script_arg(w, sub)?;
                write_chem_script_arg(w, sup)
            }),
            (Some(sub), None) => write_tag(w, "msub", |w| {
                write_chem_token(w, base)?;
                write_chem_script_arg(w, sub)
            }),
            (None, Some(sup)) => write_tag(w, "msup", |w| {
                write_chem_token(w, base)?;
                write_chem_script_arg(w, sup)
            }),
            (None, None) => write_chem_token(w, base),
        },
    }
}

fn write_chem_script_arg(w: &mut Writer<Cursor<Vec<u8>>>, text: &str) -> Result<(), AppError> {
    if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) {
        write_text_tag(w, "mn", text)
    } else {
        write_text_tag(w, "mtext", text)
    }
}

fn write_nary(
    w: &mut Writer<Cursor<Vec<u8>>>,
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
) -> Result<(), AppError> {
    write_tag(w, "mrow", |w| {
        let op_text = match operator {
            NaryOperator::Integral => "∫",
            NaryOperator::DoubleIntegral => "∬",
            NaryOperator::ContourIntegral => "∮",
            NaryOperator::Sum => "∑",
            NaryOperator::Product => "∏",
            NaryOperator::Coproduct => "∐",
            NaryOperator::Union => "⋃",
            NaryOperator::Intersection => "⋂",
        };
        let scripted = MathNode::Script {
            base: Box::new(MathNode::Operator(op_text.to_string())),
            subscript: lower.cloned().map(Box::new),
            superscript: upper.cloned().map(Box::new),
        };
        write_node(w, &scripted)?;
        write_node(w, body)
    })
}

fn write_matrix(
    w: &mut Writer<Cursor<Vec<u8>>>,
    kind: MatrixKind,
    rows: &[Vec<MathNode>],
) -> Result<(), AppError> {
    write_tag(w, "mrow", |w| {
        let (open, close) = matrix_delims(kind);
        if !open.is_empty() {
            write_text_tag(w, "mo", open)?;
        }
        write_tag(w, "mtable", |w| {
            for row in rows {
                write_tag(w, "mtr", |w| {
                    for cell in row {
                        write_tag(w, "mtd", |w| write_node(w, cell))?;
                    }
                    Ok(())
                })?;
            }
            Ok(())
        })?;
        if !close.is_empty() {
            write_text_tag(w, "mo", close)?;
        }
        Ok(())
    })
}

const fn matrix_delims(kind: MatrixKind) -> (&'static str, &'static str) {
    match kind {
        MatrixKind::Plain => ("", ""),
        MatrixKind::Parentheses => ("(", ")"),
        MatrixKind::Brackets => ("[", "]"),
        MatrixKind::Braces => ("{", "}"),
        MatrixKind::VerticalBars => ("|", "|"),
        MatrixKind::DoubleVerticalBars => ("‖", "‖"),
        MatrixKind::Cases => ("{", ""),
    }
}

const fn delim_str(kind: DelimiterKind) -> &'static str {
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

fn write_tag<F>(w: &mut Writer<Cursor<Vec<u8>>>, name: &str, inner: F) -> Result<(), AppError>
where
    F: FnOnce(&mut Writer<Cursor<Vec<u8>>>) -> Result<(), AppError>,
{
    write_start(w, BytesStart::new(name))?;
    inner(w)?;
    write_end(w, name)
}

fn write_empty_tag(w: &mut Writer<Cursor<Vec<u8>>>, name: &str) -> Result<(), AppError> {
    w.write_event(Event::Empty(BytesStart::new(name)))
        .map_err(|e| xml_err(&e))
}

fn write_text_tag(w: &mut Writer<Cursor<Vec<u8>>>, name: &str, text: &str) -> Result<(), AppError> {
    write_start(w, BytesStart::new(name))?;
    w.write_event(Event::Text(BytesText::new(text)))
        .map_err(|e| xml_err(&e))?;
    write_end(w, name)
}

fn write_start(w: &mut Writer<Cursor<Vec<u8>>>, el: BytesStart<'_>) -> Result<(), AppError> {
    w.write_event(Event::Start(el)).map_err(|e| xml_err(&e))
}

fn write_end(w: &mut Writer<Cursor<Vec<u8>>>, name: &str) -> Result<(), AppError> {
    w.write_event(Event::End(BytesEnd::new(name)))
        .map_err(|e| xml_err(&e))
}

fn xml_err(err: &std::io::Error) -> AppError {
    AppError::ConversionFailed(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_latex_ast;

    fn render(latex: &str) -> Result<String, AppError> {
        let ast = parse_latex_ast(latex)?;
        ast_to_mathml(&ast)
    }

    #[test]
    fn renders_chemistry_subscripts_superscripts_and_arrows() -> Result<(), AppError> {
        let water = render("\\ce{2H2 + O2 -> 2H2O}")?;
        assert!(water.contains("<msub><mtext>H</mtext><mn>2</mn></msub>"));
        assert!(water.contains("<mo>→</mo>"));

        let ionic = render("\\ce{Fe^{2+} + 2OH- -> Fe(OH)2}")?;
        assert!(ionic.contains("<msup><mtext>Fe</mtext><mtext>2+</mtext></msup>"));
        assert!(ionic.contains("<msup><mtext>H</mtext><mtext>-</mtext></msup>"));
        assert!(ionic.contains("<msub><mrow><mo>(</mo><mtext>O</mtext><mtext>H</mtext><mo>)</mo></mrow><mn>2</mn></msub>"));

        let eq = render("\\ce{A <=> B}")?;
        assert!(eq.contains("<mo>⇌</mo>"));

        let gas = render("\\ce{CaCO3 -> CaO + CO2 ^}")?;
        assert!(gas.contains("<mo>↑</mo>"));

        let precip = render("\\ce{Ag+ + Cl- -> AgCl v}")?;
        assert!(precip.contains("<mo>↓</mo>"));
        Ok(())
    }

    #[test]
    fn renders_limit_with_munder_and_underline() -> Result<(), AppError> {
        let lim = render("\\lim_{x \\to 0} f(x)")?;
        assert!(lim.contains("<munder><mo>lim</mo>"));
        assert!(lim.contains("<mo>→</mo>"));

        let under = render("\\underline{a + b}")?;
        assert!(under.contains("<munder>"));
        assert!(under.contains("<mo>_</mo></munder>"));
        Ok(())
    }
}
