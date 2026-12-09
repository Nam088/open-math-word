use std::io::Cursor;

use openmath_app::AppError;
use openmath_domain::{DelimiterKind, MathNode, MatrixKind, NaryOperator};
use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};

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
        MathNode::Text { content, .. } | MathNode::Chemistry(content) => {
            write_text_tag(w, "mtext", content)
        }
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
        } => match (subscript.as_deref(), superscript.as_deref()) {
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
        },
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
        MathNode::Accent { symbol, base } => write_tag(w, "mover", |w| {
            write_node(w, base)?;
            write_text_tag(w, "mo", symbol)
        }),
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
