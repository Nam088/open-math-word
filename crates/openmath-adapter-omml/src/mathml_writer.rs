use std::io::Cursor;

use openmath_app::AppError;
use openmath_domain::{
    ColumnAlign, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition,
};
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
        MathNode::Identifier(id) => {
            write_text_tag(w, "mi", if id == "\\mathbb{}" { "" } else { id })
        }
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
        // MathML has no connector between atoms: the anchors vanish and the bracket is dropped.
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => Ok(()),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => {
            let mut el = BytesStart::new("mfrac");
            el.push_attribute(("bevelled", "true"));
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
            let l = left.as_str();
            if !l.is_empty() {
                write_text_tag(w, "mo", l)?;
            }
            write_node(w, body)?;
            let r = right.as_str();
            if !r.is_empty() {
                write_text_tag(w, "mo", r)?;
            }
            Ok(())
        }),
        MathNode::Accent { symbol, base } => write_accent(w, symbol, base),
        MathNode::Enclosure { kind, body, label } => {
            write_enclosure(w, *kind, body, label.as_deref())
        }
        MathNode::Stacked {
            base,
            annotation,
            position,
        } => write_stacked(w, base, annotation, *position),
        MathNode::AlignedArray { alignments, rows } => write_aligned_array(w, alignments, rows),
        MathNode::Colored { color, body } => write_colored(w, color, body),
        MathNode::LabeledArrow {
            arrow,
            above,
            below,
        } => write_labeled_arrow(w, arrow, above, below.as_deref()),
    }
}

fn write_colored(
    w: &mut Writer<Cursor<Vec<u8>>>,
    color: &str,
    body: &MathNode,
) -> Result<(), AppError> {
    let trimmed = color.trim();
    let css_color = if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        format!("#{trimmed}")
    } else {
        trimmed.to_string()
    };
    let mut el = BytesStart::new("mstyle");
    if !css_color.is_empty() {
        el.push_attribute(("mathcolor", css_color.as_str()));
    }
    write_start(w, el)?;
    write_node(w, body)?;
    write_end(w, "mstyle")
}

fn write_labeled_arrow(
    w: &mut Writer<Cursor<Vec<u8>>>,
    arrow: &str,
    above: &MathNode,
    below: Option<&MathNode>,
) -> Result<(), AppError> {
    if let Some(low) = below {
        write_tag(w, "munderover", |w| {
            write_text_tag(w, "mo", arrow)?;
            write_node(w, low)?;
            write_node(w, above)
        })
    } else {
        write_tag(w, "mover", |w| {
            write_text_tag(w, "mo", arrow)?;
            write_node(w, above)
        })
    }
}

fn write_enclosure(
    w: &mut Writer<Cursor<Vec<u8>>>,
    kind: EnclosureKind,
    body: &MathNode,
    label: Option<&MathNode>,
) -> Result<(), AppError> {
    match kind {
        EnclosureKind::Boxed | EnclosureKind::Cancel => {
            let mut el = BytesStart::new("menclose");
            let notation = match kind {
                EnclosureKind::Cancel => "updiagonalstrike",
                EnclosureKind::Boxed | EnclosureKind::Overbrace | EnclosureKind::Underbrace => {
                    "box"
                }
            };
            el.push_attribute(("notation", notation));
            write_start(w, el)?;
            write_node(w, body)?;
            write_end(w, "menclose")
        }
        EnclosureKind::Overbrace | EnclosureKind::Underbrace => {
            let (tag, brace) = if kind == EnclosureKind::Overbrace {
                ("mover", "⏞")
            } else {
                ("munder", "⏟")
            };
            if let Some(lbl) = label {
                write_tag(w, tag, |w| {
                    write_tag(w, tag, |w| {
                        write_node(w, body)?;
                        write_text_tag(w, "mo", brace)
                    })?;
                    write_node(w, lbl)
                })
            } else {
                write_tag(w, tag, |w| {
                    write_node(w, body)?;
                    write_text_tag(w, "mo", brace)
                })
            }
        }
    }
}

fn write_stacked(
    w: &mut Writer<Cursor<Vec<u8>>>,
    base: &MathNode,
    annotation: &MathNode,
    position: StackPosition,
) -> Result<(), AppError> {
    let tag = match position {
        StackPosition::Over => "mover",
        StackPosition::Under => "munder",
    };
    write_tag(w, tag, |w| {
        write_node(w, base)?;
        write_node(w, annotation)
    })
}

fn write_aligned_array(
    w: &mut Writer<Cursor<Vec<u8>>>,
    alignments: &[ColumnAlign],
    rows: &[Vec<MathNode>],
) -> Result<(), AppError> {
    let mut tbl = BytesStart::new("mtable");
    if !alignments.is_empty() {
        let spec = alignments
            .iter()
            .map(|a| match a {
                ColumnAlign::Left => "left",
                ColumnAlign::Center => "center",
                ColumnAlign::Right => "right",
            })
            .collect::<Vec<_>>()
            .join(" ");
        tbl.push_attribute(("columnalign", spec.as_str()));
    }
    write_start(w, tbl)?;
    for row in rows {
        write_tag(w, "mtr", |w| {
            for cell in row {
                write_tag(w, "mtd", |w| write_node(w, cell))?;
            }
            Ok(())
        })?;
    }
    write_end(w, "mtable")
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
        "\u{20D6}" => "←",
        "\u{0302}" => "^",
        "\u{0303}" => "~",
        "\u{0305}" => "‾",
        "\u{0304}" => "¯",
        "\u{0307}" => "˙",
        "\u{0308}" => "¨",
        "⌒" => "⌒",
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
        ChemToken::LabeledArrow { arrow, above, below } => {
            let tag = if below.is_some() { "munderover" } else { "mover" };
            write_tag(w, tag, |w| {
                write_text_tag(w, "mo", arrow)?;
                if let Some(low) = below {
                    write_text_tag(w, "mtext", low)?;
                }
                write_text_tag(w, "mtext", above)
            })
        }
        ChemToken::Fraction {
            numerator,
            denominator,
        } => write_tag(w, "mfrac", |w| {
            write_chem_script_arg(w, numerator)?;
            write_chem_script_arg(w, denominator)
        }),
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

    #[test]
    fn renders_new_nary_operators_and_empty_slots() -> Result<(), AppError> {
        for (latex, glyph) in [
            ("\\iiint_{}^{}", "∭"),
            ("\\oiint_{}^{}", "∯"),
            ("\\bigoplus_{}^{}", "⨁"),
        ] {
            let mml = render(latex)?;
            assert!(mml.contains("<msubsup>"));
            assert!(mml.contains(glyph));
        }

        let bb = render("\\mathbb{}")?;
        assert!(bb.contains("<mi></mi>"));
        assert!(!bb.contains("\\mathbb"));

        let nth = render("\\sqrt[]{}")?;
        assert!(nth.contains("<mroot><mrow></mrow><mrow></mrow></mroot>"));
        Ok(())
    }

    #[test]
    fn renders_colored_labeled_arrows_and_geometry_constructs() -> Result<(), AppError> {
        let colored = render("\\textcolor{red}{x + 1}")?;
        assert!(colored.contains("<mstyle mathcolor=\"red\">"));

        let arrow_both = render("\\xrightarrow[t^\\circ]{\\text{xt}}")?;
        assert!(arrow_both.contains("<munderover><mo>→</mo>"));
        assert!(arrow_both.contains("<mtext>xt</mtext>"));

        let arrow_above = render("\\xRightarrow{\\text{def}}")?;
        assert!(arrow_above.contains("<mover><mo>⇒</mo>"));

        let arc = render("\\overarc{AB}")?;
        assert!(arc.contains("<mover>"));
        assert!(arc.contains("<mo>⌒</mo></mover>"));

        let sfrac = render("\\sfrac{a}{b}")?;
        assert!(sfrac.contains("<mfrac bevelled=\"true\">"));

        let binom = render("\\binom{n}{k}")?;
        assert!(binom.contains("linethickness=\"0\""));

        let geom = render("\\triangle ABC \\angle D \\perp E \\parallel F")?;
        assert!(geom.contains("<mo>△</mo>"));
        assert!(geom.contains("<mo>∠</mo>"));
        assert!(geom.contains("<mo>⊥</mo>"));
        assert!(geom.contains("<mo>∥</mo>"));
        Ok(())
    }
}
