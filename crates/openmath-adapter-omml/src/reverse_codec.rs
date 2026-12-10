//! Reverse converter from Office `MathML` (`OMML` / `WordOpenXML`) and `MathML` Core
//! back into [`MathNode`] AST and canonical LaTeX source.

use std::collections::HashMap;

use openmath_app::AppError;
use openmath_domain::{
    DelimiterKind, EnclosureKind, MathNode, MatrixKind, NaryOperator, StackPosition, TextStyle,
};
use quick_xml::Reader;
use quick_xml::events::Event;

use crate::latex_writer::ast_to_latex;

#[derive(Debug, Clone)]
struct XmlElem {
    name: String,
    attrs: HashMap<String, String>,
    children: Vec<XmlElem>,
    text: String,
}

/// Converts an `OMML` fragment (`<m:oMath>` / `<m:oMathPara>` / `WordOpenXML`) or `MathML`
/// string back into LaTeX source.
pub fn omml_or_mathml_to_latex(xml: &str) -> Result<String, AppError> {
    let trimmed = xml.trim();
    if trimmed.is_empty() {
        return Err(AppError::ConversionFailed(
            "Nội dung OMML/MathML trống".to_string(),
        ));
    }

    let roots = parse_xml_forest(trimmed)?;
    if let Some(omath) = find_first_descendant(&roots, "oMath") {
        let ast = omml_elem_to_ast(omath);
        let latex = ast_to_latex(&ast);
        if latex.is_empty() {
            return Err(AppError::ConversionFailed(
                "Không thể trích xuất công thức từ OMML".to_string(),
            ));
        }
        return Ok(latex);
    }

    if let Some(math) = find_first_descendant(&roots, "math") {
        let ast = mathml_elem_to_ast(math);
        let latex = ast_to_latex(&ast);
        if latex.is_empty() {
            return Err(AppError::ConversionFailed(
                "Không thể trích xuất công thức từ MathML".to_string(),
            ));
        }
        return Ok(latex);
    }

    Err(AppError::ConversionFailed(
        "Không tìm thấy thẻ <m:oMath> hoặc <math> hợp lệ".to_string(),
    ))
}

fn parse_xml_forest(xml: &str) -> Result<Vec<XmlElem>, AppError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<XmlElem> = Vec::new();
    let mut roots: Vec<XmlElem> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(ev)) => {
                let name = local_name(&reader, ev.name().as_ref());
                let attrs = collect_attrs(&reader, &ev);
                stack.push(XmlElem {
                    name,
                    attrs,
                    children: Vec::new(),
                    text: String::new(),
                });
            }
            Ok(Event::Empty(ev)) => {
                let elem = XmlElem {
                    name: local_name(&reader, ev.name().as_ref()),
                    attrs: collect_attrs(&reader, &ev),
                    children: Vec::new(),
                    text: String::new(),
                };
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(elem);
                } else {
                    roots.push(elem);
                }
            }
            Ok(Event::Text(ev)) => {
                let decoded = ev
                    .unescape()
                    .map_err(|e| AppError::ConversionFailed(format!("Lỗi giải mã XML: {e}")))?;
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&decoded);
                }
            }
            Ok(Event::End(_)) => {
                if let Some(finished) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(finished);
                    } else {
                        roots.push(finished);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(AppError::ConversionFailed(format!(
                    "XML OMML/MathML không hợp lệ: {err}"
                )));
            }
            _ => {}
        }
    }

    Ok(roots)
}

fn local_name(reader: &Reader<&[u8]>, raw: &[u8]) -> String {
    let full = reader.decoder().decode(raw).unwrap_or_default();
    full.rsplit(':').next().unwrap_or(&full).to_string()
}

fn collect_attrs(
    reader: &Reader<&[u8]>,
    ev: &quick_xml::events::BytesStart<'_>,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for attr in ev.attributes().flatten() {
        let key = local_name(reader, attr.key.as_ref());
        if let Ok(val) = attr.unescape_value() {
            map.insert(key, val.into_owned());
        }
    }
    map
}

fn find_first_descendant<'a>(elems: &'a [XmlElem], target: &str) -> Option<&'a XmlElem> {
    for el in elems {
        if el.name == target {
            return Some(el);
        }
        if let Some(found) = find_first_descendant(&el.children, target) {
            return Some(found);
        }
    }
    None
}

fn child_by_name<'a>(el: &'a XmlElem, name: &str) -> Option<&'a XmlElem> {
    el.children.iter().find(|c| c.name == name)
}

fn attr_val<'a>(el: &'a XmlElem, child_name: &str, attr_name: &str) -> Option<&'a str> {
    child_by_name(el, child_name)
        .and_then(|c| c.attrs.get(attr_name))
        .map(String::as_str)
}

fn collapse(mut nodes: Vec<MathNode>) -> MathNode {
    if nodes.len() == 1 {
        nodes.remove(0)
    } else {
        MathNode::Row(nodes)
    }
}

fn omml_children_to_ast(el: &XmlElem) -> MathNode {
    let items: Vec<MathNode> = el
        .children
        .iter()
        .filter(|c| !c.name.ends_with("Pr"))
        .map(omml_elem_to_ast)
        .collect();
    collapse(coalesce_adjacent_colored(items))
}

fn coalesce_adjacent_colored(items: Vec<MathNode>) -> Vec<MathNode> {
    let mut out: Vec<MathNode> = Vec::with_capacity(items.len());
    for item in items {
        if let MathNode::Colored { color, body } = item {
            let same_as_prev = matches!(
                out.last(),
                Some(MathNode::Colored { color: prev_c, .. }) if prev_c == &color
            );
            if same_as_prev && let Some(MathNode::Colored { body: prev_body, .. }) = out.last_mut() {
                let prev = std::mem::replace(prev_body.as_mut(), MathNode::Row(Vec::new()));
                let mut combined = match prev {
                    MathNode::Row(v) => v,
                    other => vec![other],
                };
                match *body {
                    MathNode::Row(v) => combined.extend(v),
                    other => combined.push(other),
                }
                **prev_body = MathNode::Row(combined);
                continue;
            }
            out.push(MathNode::Colored { color, body });
        } else {
            out.push(item);
        }
    }
    out
}

fn omml_elem_to_ast(el: &XmlElem) -> MathNode {
    match el.name.as_str() {
        "oMath" | "e" | "num" | "den" | "deg" | "sub" | "sup" | "lim" | "box" => {
            omml_children_to_ast(el)
        }
        "r" => omml_run_to_ast(el),
        "f" => omml_frac_to_ast(el),
        "rad" => omml_rad_to_ast(el),
        "sSup" | "sSub" | "sSubSup" => omml_script_to_ast(el),
        "nary" => omml_nary_to_ast(el),
        "m" => omml_matrix_to_ast(el),
        "d" => omml_delim_to_ast(el),
        "acc" => omml_acc_to_ast(el),
        "bar" => omml_bar_to_ast(el),
        "limLow" | "limUpp" => omml_lim_to_ast(el),
        "borderBox" => omml_border_box_to_ast(el),
        "groupChr" => omml_group_chr_to_ast(el),
        _ => omml_children_to_ast(el),
    }
}

fn omml_run_to_ast(el: &XmlElem) -> MathNode {
    let text = child_by_name(el, "t").map_or_default(|t| t.text.clone());
    if text.is_empty() {
        return MathNode::Row(Vec::new());
    }
    let is_nor = el
        .children
        .iter()
        .any(|c| c.name == "rPr" && child_by_name(c, "nor").is_some());
    let color = el
        .children
        .iter()
        .filter(|c| c.name == "rPr")
        .find_map(|pr| attr_val(pr, "color", "val"))
        .map(hex_to_color_name);

    let node = if is_nor {
        MathNode::Text {
            content: text,
            style: TextStyle::Normal,
        }
    } else if text.chars().all(|c| c.is_ascii_digit() || c == '.') {
        MathNode::Number(text)
    } else if text.chars().count() == 1 && !text.chars().all(char::is_alphanumeric) {
        MathNode::Operator(text)
    } else {
        MathNode::Identifier(text)
    };

    if let Some(color_name) = color {
        MathNode::Colored {
            color: color_name,
            body: Box::new(node),
        }
    } else {
        node
    }
}

fn hex_to_color_name(hex: &str) -> String {
    let clean = hex.trim().trim_start_matches('#').to_ascii_uppercase();
    match clean.as_str() {
        "C50F1F" => "red".to_string(),
        "0F6CBD" => "blue".to_string(),
        "107C10" => "green".to_string(),
        "CA5010" => "orange".to_string(),
        "7653A8" => "purple".to_string(),
        "242424" => "black".to_string(),
        _ => format!("#{clean}"),
    }
}

fn omml_frac_to_ast(el: &XmlElem) -> MathNode {
    let frac_type = child_by_name(el, "fPr").and_then(|pr| attr_val(pr, "type", "val"));
    let numerator = child_by_name(el, "num").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    let denominator = child_by_name(el, "den").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    if frac_type == Some("skw") {
        return MathNode::BevelledFraction {
            numerator: Box::new(numerator),
            denominator: Box::new(denominator),
        };
    }
    let show_bar = frac_type != Some("noBar");
    MathNode::Fraction {
        numerator: Box::new(numerator),
        denominator: Box::new(denominator),
        show_bar,
    }
}

fn omml_rad_to_ast(el: &XmlElem) -> MathNode {
    let deg_hidden = child_by_name(el, "radPr")
        .and_then(|pr| attr_val(pr, "degHide", "val"))
        == Some("1");
    let index = if deg_hidden {
        None
    } else {
        child_by_name(el, "deg")
            .map(omml_elem_to_ast)
            .filter(|n| !matches!(n, MathNode::Row(items) if items.is_empty()))
            .map(Box::new)
    };
    let radicand = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    MathNode::Radical {
        index,
        radicand: Box::new(radicand),
    }
}

fn omml_script_to_ast(el: &XmlElem) -> MathNode {
    let base = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    let subscript = child_by_name(el, "sub").map(omml_elem_to_ast).map(Box::new);
    let superscript = child_by_name(el, "sup").map(omml_elem_to_ast).map(Box::new);
    MathNode::Script {
        base: Box::new(base),
        subscript,
        superscript,
    }
}

fn omml_nary_to_ast(el: &XmlElem) -> MathNode {
    let chr = child_by_name(el, "naryPr")
        .and_then(|pr| attr_val(pr, "chr", "val"))
        .unwrap_or("∫");
    let operator = match chr {
        "∬" => NaryOperator::DoubleIntegral,
        "∭" => NaryOperator::TripleIntegral,
        "∮" => NaryOperator::ContourIntegral,
        "∯" => NaryOperator::SurfaceIntegral,
        "∑" => NaryOperator::Sum,
        "∏" => NaryOperator::Product,
        "∐" => NaryOperator::Coproduct,
        "⋃" => NaryOperator::Union,
        "⋂" => NaryOperator::Intersection,
        "⨁" => NaryOperator::DirectSum,
        _ => NaryOperator::Integral,
    };
    let lower = child_by_name(el, "sub")
        .map(omml_elem_to_ast)
        .filter(|n| !matches!(n, MathNode::Row(v) if v.is_empty()))
        .map(Box::new);
    let upper = child_by_name(el, "sup")
        .map(omml_elem_to_ast)
        .filter(|n| !matches!(n, MathNode::Row(v) if v.is_empty()))
        .map(Box::new);
    let body = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    MathNode::Nary {
        operator,
        lower,
        upper,
        body: Box::new(body),
    }
}

fn omml_matrix_to_ast(el: &XmlElem) -> MathNode {
    let rows = el
        .children
        .iter()
        .filter(|c| c.name == "mr")
        .map(|mr| {
            mr.children
                .iter()
                .filter(|c| c.name == "e")
                .map(omml_elem_to_ast)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    MathNode::Matrix {
        kind: MatrixKind::Plain,
        rows,
    }
}

fn omml_delim_to_ast(el: &XmlElem) -> MathNode {
    let pr = child_by_name(el, "dPr");
    let beg = pr.and_then(|p| attr_val(p, "begChr", "val")).unwrap_or("(");
    let end = pr.and_then(|p| attr_val(p, "endChr", "val")).unwrap_or(")");

    let inner_children: Vec<MathNode> = el
        .children
        .iter()
        .filter(|c| c.name == "e")
        .map(omml_elem_to_ast)
        .collect();
    let body = collapse(inner_children);

    if let MathNode::Matrix { rows, .. } = body {
        let kind = match (beg, end) {
            ("(", ")") => MatrixKind::Parentheses,
            ("[", "]") => MatrixKind::Brackets,
            ("{", "}") => MatrixKind::Braces,
            ("|", "|") => MatrixKind::VerticalBars,
            ("‖", "‖") => MatrixKind::DoubleVerticalBars,
            ("{", "") => MatrixKind::Cases,
            _ => MatrixKind::Plain,
        };
        return MathNode::Matrix { kind, rows };
    }

    MathNode::Delimiter {
        left: parse_delim_str(beg, true),
        right: parse_delim_str(end, false),
        body: Box::new(body),
    }
}

fn omml_acc_to_ast(el: &XmlElem) -> MathNode {
    let chr = child_by_name(el, "accPr")
        .and_then(|pr| attr_val(pr, "chr", "val"))
        .unwrap_or("\u{20D7}");
    let base = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    MathNode::Accent {
        symbol: chr.to_string(),
        base: Box::new(base),
    }
}

fn omml_bar_to_ast(el: &XmlElem) -> MathNode {
    let pos = child_by_name(el, "barPr")
        .and_then(|pr| attr_val(pr, "pos", "val"))
        .unwrap_or("top");
    let base = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    MathNode::Accent {
        symbol: if pos == "bot" { "\u{0332}" } else { "\u{0305}" }.to_string(),
        base: Box::new(base),
    }
}

fn omml_lim_to_ast(el: &XmlElem) -> MathNode {
    let base = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    let lim = child_by_name(el, "lim").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    let is_lower = el.name == "limLow";

    if let MathNode::Enclosure {
        kind: kind @ (EnclosureKind::Overbrace | EnclosureKind::Underbrace),
        body,
        label: None,
    } = base
    {
        return MathNode::Enclosure {
            kind,
            body,
            label: Some(Box::new(lim)),
        };
    }

    if matches!(&base, MathNode::Text { content, .. } if matches!(content.as_str(), "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "argmax" | "argmin"))
    {
        let (subscript, superscript) = if is_lower {
            (Some(Box::new(lim)), None)
        } else {
            (None, Some(Box::new(lim)))
        };
        return MathNode::Script {
            base: Box::new(base),
            subscript,
            superscript,
        };
    }

    if !is_lower
        && matches!(
            &base,
            MathNode::LabeledArrow { above, below: Some(_), .. }
                if matches!(above.as_ref(), MathNode::Row(v) if v.is_empty())
        )
        && let MathNode::LabeledArrow { arrow, below, .. } = base
    {
        return MathNode::LabeledArrow {
            arrow,
            above: Box::new(lim),
            below,
        };
    }

    if let MathNode::Operator(ref arrow) = base
        && matches!(arrow.as_str(), "→" | "←" | "↔" | "⇒" | "⇐" | "⇔")
    {
        return if is_lower {
            MathNode::LabeledArrow {
                arrow: arrow.clone(),
                above: Box::new(MathNode::Row(Vec::new())),
                below: Some(Box::new(lim)),
            }
        } else {
            MathNode::LabeledArrow {
                arrow: arrow.clone(),
                above: Box::new(lim),
                below: None,
            }
        };
    }

    MathNode::Stacked {
        base: Box::new(base),
        annotation: Box::new(lim),
        position: if is_lower {
            StackPosition::Under
        } else {
            StackPosition::Over
        },
    }
}

fn omml_border_box_to_ast(el: &XmlElem) -> MathNode {
    let strike = child_by_name(el, "borderBoxPr")
        .and_then(|pr| attr_val(pr, "strikeBLTR", "val"))
        == Some("1");
    let body = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    MathNode::Enclosure {
        kind: if strike {
            EnclosureKind::Cancel
        } else {
            EnclosureKind::Boxed
        },
        body: Box::new(body),
        label: None,
    }
}

fn omml_group_chr_to_ast(el: &XmlElem) -> MathNode {
    let chr = child_by_name(el, "groupChrPr")
        .and_then(|pr| attr_val(pr, "chr", "val"))
        .unwrap_or("⏞");
    let body = child_by_name(el, "e").map_or_else(|| MathNode::Row(Vec::new()), omml_elem_to_ast);
    MathNode::Enclosure {
        kind: if chr == "⏟" {
            EnclosureKind::Underbrace
        } else {
            EnclosureKind::Overbrace
        },
        body: Box::new(body),
        label: None,
    }
}

fn mathml_elem_to_ast(el: &XmlElem) -> MathNode {
    match el.name.as_str() {
        "mi" => MathNode::Identifier(el.text.trim().to_string()),
        "mn" => MathNode::Number(el.text.trim().to_string()),
        "mo" => MathNode::Operator(el.text.trim().to_string()),
        "mtext" => MathNode::Text {
            content: el.text.clone(),
            style: TextStyle::Normal,
        },
        "mfrac" => {
            let bevelled = el.attrs.get("bevelled").map(String::as_str) == Some("true");
            let show_bar = el.attrs.get("linethickness").map(String::as_str) != Some("0");
            let num = el.children.first().map_or_else(|| MathNode::Row(Vec::new()), mathml_elem_to_ast);
            let den = el.children.get(1).map_or_else(|| MathNode::Row(Vec::new()), mathml_elem_to_ast);
            if bevelled {
                MathNode::BevelledFraction {
                    numerator: Box::new(num),
                    denominator: Box::new(den),
                }
            } else {
                MathNode::Fraction {
                    numerator: Box::new(num),
                    denominator: Box::new(den),
                    show_bar,
                }
            }
        }
        "mstyle" => {
            let body = collapse(el.children.iter().map(mathml_elem_to_ast).collect());
            if let Some(color) = el.attrs.get("mathcolor").filter(|c| !c.trim().is_empty()) {
                MathNode::Colored {
                    color: color.trim().to_string(),
                    body: Box::new(body),
                }
            } else {
                body
            }
        }
        "msqrt" => MathNode::Radical {
            index: None,
            radicand: Box::new(collapse(el.children.iter().map(mathml_elem_to_ast).collect())),
        },
        "mroot" => {
            let radicand = el.children.first().map_or_else(|| MathNode::Row(Vec::new()), mathml_elem_to_ast);
            let index = el.children.get(1).map(mathml_elem_to_ast).map(Box::new);
            MathNode::Radical {
                index,
                radicand: Box::new(radicand),
            }
        }
        "msup" | "msub" | "msubsup" => mathml_script_to_ast(el),
        "munder" | "mover" | "munderover" => mathml_under_over_to_ast(el),
        "mtable" => MathNode::Matrix {
            kind: MatrixKind::Plain,
            rows: el
                .children
                .iter()
                .filter(|c| c.name == "mtr")
                .map(|mtr| {
                    mtr.children
                        .iter()
                        .filter(|c| c.name == "mtd")
                        .map(|mtd| collapse(mtd.children.iter().map(mathml_elem_to_ast).collect()))
                        .collect()
                })
                .collect(),
        },
        "menclose" => {
            let kind = match el.attrs.get("notation").map(String::as_str) {
                Some("updiagonalstrike" | "downdiagonalstrike") => EnclosureKind::Cancel,
                _ => EnclosureKind::Boxed,
            };
            MathNode::Enclosure {
                kind,
                body: Box::new(collapse(el.children.iter().map(mathml_elem_to_ast).collect())),
                label: None,
            }
        }
        _ => collapse(el.children.iter().map(mathml_elem_to_ast).collect()),
    }
}

fn mathml_script_to_ast(el: &XmlElem) -> MathNode {
    let base = el.children.first().map_or_else(|| MathNode::Row(Vec::new()), mathml_elem_to_ast);
    match el.name.as_str() {
        "msub" => MathNode::Script {
            base: Box::new(base),
            subscript: el.children.get(1).map(mathml_elem_to_ast).map(Box::new),
            superscript: None,
        },
        "msup" => MathNode::Script {
            base: Box::new(base),
            subscript: None,
            superscript: el.children.get(1).map(mathml_elem_to_ast).map(Box::new),
        },
        _ => MathNode::Script {
            base: Box::new(base),
            subscript: el.children.get(1).map(mathml_elem_to_ast).map(Box::new),
            superscript: el.children.get(2).map(mathml_elem_to_ast).map(Box::new),
        },
    }
}

fn mathml_under_over_to_ast(el: &XmlElem) -> MathNode {
    let base = el.children.first().map_or_else(|| MathNode::Row(Vec::new()), mathml_elem_to_ast);
    let second = el.children.get(1).map_or_else(|| MathNode::Row(Vec::new()), mathml_elem_to_ast);
    if el.name == "mover" {
        if let MathNode::Operator(ref arrow) = base
            && matches!(arrow.as_str(), "→" | "←" | "↔" | "⇒" | "⇐" | "⇔")
        {
            return MathNode::LabeledArrow {
                arrow: arrow.clone(),
                above: Box::new(second),
                below: None,
            };
        }
        if let MathNode::Operator(ref op) = second
            && matches!(op.as_str(), "→" | "^" | "~" | "‾" | "¯" | "˙" | "¨" | "⌒")
        {
            let sym = match op.as_str() {
                "→" => "\u{20D7}",
                "^" => "\u{0302}",
                "~" => "\u{0303}",
                "‾" => "\u{0305}",
                "˙" => "\u{0307}",
                "¨" => "\u{0308}",
                "⌒" => "⌒",
                _ => "\u{0304}",
            };
            return MathNode::Accent {
                symbol: sym.to_string(),
                base: Box::new(base),
            };
        }
        return MathNode::Stacked {
            base: Box::new(base),
            annotation: Box::new(second),
            position: StackPosition::Over,
        };
    }

    if el.name == "munder" {
        return MathNode::Stacked {
            base: Box::new(base),
            annotation: Box::new(second),
            position: StackPosition::Under,
        };
    }

    let third = el.children.get(2).map(mathml_elem_to_ast).map(Box::new);
    if let MathNode::Operator(ref arrow) = base
        && matches!(arrow.as_str(), "→" | "←" | "↔" | "⇒" | "⇐" | "⇔")
    {
        return MathNode::LabeledArrow {
            arrow: arrow.clone(),
            above: third.unwrap_or_else(|| Box::new(MathNode::Row(Vec::new()))),
            below: Some(Box::new(second)),
        };
    }
    MathNode::Script {
        base: Box::new(base),
        subscript: Some(Box::new(second)),
        superscript: third,
    }
}

fn parse_delim_str(s: &str, open: bool) -> DelimiterKind {
    match s {
        "(" => DelimiterKind::ParenOpen,
        ")" => DelimiterKind::ParenClose,
        "[" => DelimiterKind::BracketOpen,
        "]" => DelimiterKind::BracketClose,
        "{" => DelimiterKind::BraceOpen,
        "}" => DelimiterKind::BraceClose,
        "|" => DelimiterKind::Pipe,
        "‖" => DelimiterKind::DoublePipe,
        "⟨" => DelimiterKind::AngleOpen,
        "⟩" => DelimiterKind::AngleClose,
        "⌊" => DelimiterKind::FloorOpen,
        "⌋" => DelimiterKind::FloorClose,
        "⌈" => DelimiterKind::CeilOpen,
        "⌉" => DelimiterKind::CeilClose,
        "" => DelimiterKind::Empty,
        _ => {
            if open {
                DelimiterKind::ParenOpen
            } else {
                DelimiterKind::ParenClose
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use openmath_app::OmmlCodecPort;
    use openmath_domain::{InsertMode, LatexSource};

    use crate::QuickXmlOmmlCodec;

    use super::*;

    #[test]
    fn round_trips_omml_and_word_open_xml_to_latex() -> Result<(), AppError> {
        let codec = QuickXmlOmmlCodec::new();
        let src = LatexSource::parse("\\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}")?;
        let payload = codec.latex_to_omml(&src, InsertMode::Display, 12.0)?;

        let from_frag = omml_or_mathml_to_latex(&payload.omath_fragment)?;
        assert!(from_frag.contains("\\frac"));
        assert!(from_frag.contains("\\sqrt"));
        assert!(from_frag.contains("\\pm"));

        let from_pkg = omml_or_mathml_to_latex(&payload.word_open_xml)?;
        assert_eq!(from_frag, from_pkg);
        Ok(())
    }

    #[test]
    fn converts_mathml_core_back_to_latex() -> Result<(), AppError> {
        let mathml = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mfrac><mi>x</mi><msqrt><mrow><msup><mi>y</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></mrow></msqrt></mfrac></math>"#;
        let latex = omml_or_mathml_to_latex(mathml)?;
        assert!(latex.contains("\\frac{x}{\\sqrt{y^{2} + 1}}") || latex.contains("\\frac{x}{\\sqrt{"));
        Ok(())
    }

    #[test]
    fn round_trips_colored_labeled_arrows_sfrac_and_overarc_through_omml_and_mathml()
    -> Result<(), AppError> {
        let codec = QuickXmlOmmlCodec::new();
        for (src, expected_snippet) in [
            ("\\textcolor{red}{x + 1}", "\\textcolor{red}{x + 1}"),
            ("\\xrightarrow[t]{\\text{xt}}", "\\xrightarrow[t]{\\text{xt}}"),
            ("\\overarc{AB}", "\\overarc{AB}"),
            ("\\sfrac{a}{b}", "\\sfrac{a}{b}"),
        ] {
            let parsed = LatexSource::parse(src)?;
            let payload = codec.latex_to_omml(&parsed, InsertMode::Inline, 12.0)?;
            let from_omml = omml_or_mathml_to_latex(&payload.omath_fragment)?;
            assert_eq!(from_omml, expected_snippet, "OMML reverse mismatch for {src}");
            let from_mathml = omml_or_mathml_to_latex(&payload.mathml)?;
            assert_eq!(from_mathml, expected_snippet, "MathML reverse mismatch for {src}");
        }
        Ok(())
    }
}
