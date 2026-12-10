use std::io::Cursor;

use openmath_app::{AppError, OmmlCodecPort};
use openmath_domain::{
    ColumnAlign, EnclosureKind, ExportOptions, InsertMode, LatexSource, MathNode, MatrixKind,
    NaryOperator, OmmlPayload, StackPosition, TextStyle,
};
use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};

use crate::chemistry::{ChemToken, parse_chemistry};
use crate::latex_writer::ast_to_latex;
use crate::mathml_writer::ast_to_mathml;
use crate::parser::parse_latex_ast;
use crate::reverse_codec::omml_or_mathml_to_latex;
use crate::svg_exporter::{ast_to_svg, svg_to_pdf_bytes, svg_to_png_bytes};
use crate::vni::normalize_vni_in_latex;

const OMML_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";
const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const PKG_NS: &str = "http://schemas.microsoft.com/office/2006/xmlPackage";

/// Pure Rust OMML + `WordOpenXML` codec backed by `quick-xml`.
#[derive(Debug, Default)]
pub struct QuickXmlOmmlCodec;

impl QuickXmlOmmlCodec {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl OmmlCodecPort for QuickXmlOmmlCodec {
    fn latex_to_omml(
        &self,
        src: &LatexSource,
        mode: InsertMode,
        font_size_pt: f64,
    ) -> Result<OmmlPayload, AppError> {
        let ast = parse_latex_ast(src.as_str())?;
        let omath_fragment = serialize_omath_fragment(&ast, mode, font_size_pt)?;
        let word_open_xml = wrap_word_open_xml(&omath_fragment, mode);
        let mathml = ast_to_mathml(&ast)?;
        Ok(OmmlPayload {
            omath_fragment,
            word_open_xml,
            mathml,
        })
    }

    fn latex_to_mathml(&self, src: &LatexSource) -> Result<String, AppError> {
        let ast = parse_latex_ast(src.as_str())?;
        ast_to_mathml(&ast)
    }

    fn omml_or_mathml_to_latex(&self, markup: &str) -> Result<LatexSource, AppError> {
        let raw_latex = omml_or_mathml_to_latex(markup)?;
        Ok(LatexSource::parse(&raw_latex)?)
    }

    fn ast_to_latex(&self, node: &MathNode) -> Result<LatexSource, AppError> {
        let raw = ast_to_latex(node);
        Ok(LatexSource::parse(&raw)?)
    }

    fn latex_to_svg(&self, src: &LatexSource, opts: &ExportOptions) -> Result<String, AppError> {
        let ast = parse_latex_ast(src.as_str())?;
        Ok(ast_to_svg(&ast, opts))
    }

    fn latex_to_png(&self, src: &LatexSource, opts: &ExportOptions) -> Result<Vec<u8>, AppError> {
        let svg = self.latex_to_svg(src, opts)?;
        svg_to_png_bytes(&svg, opts.dpi)
    }

    fn latex_to_pdf(&self, src: &LatexSource, opts: &ExportOptions) -> Result<Vec<u8>, AppError> {
        let svg = self.latex_to_svg(src, opts)?;
        svg_to_pdf_bytes(&svg, opts.dpi)
    }

    fn svg_to_png(&self, svg: &str, scale: f32) -> Result<Vec<u8>, AppError> {
        let safe_scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let dpi = (safe_scale * 96.0).round().clamp(72.0, 600.0) as u32;
        svg_to_png_bytes(svg, dpi)
    }

    fn normalize_vni_latex(&self, raw_latex: &str) -> String {
        normalize_vni_in_latex(raw_latex)
    }
}

pub(crate) fn serialize_omath_fragment(
    node: &MathNode,
    mode: InsertMode,
    font_size_pt: f64,
) -> Result<String, AppError> {
    let mut writer = Writer::new(Cursor::new(Vec::new()));
    let half_points = to_half_points(font_size_pt);

    if mode == InsertMode::Display {
        let mut para = BytesStart::new("m:oMathPara");
        para.push_attribute(("xmlns:m", OMML_NS));
        para.push_attribute(("xmlns:w", WORD_NS));
        write_start(&mut writer, para)?;

        write_empty_with_attr(&mut writer, "m:oMathParaPr", "m:jc", "center")?;
        write_omath_element(&mut writer, node, half_points, false)?;

        write_end(&mut writer, "m:oMathPara")?;
    } else {
        write_omath_element(&mut writer, node, half_points, true)?;
    }

    let bytes = writer.into_inner().into_inner();
    String::from_utf8(bytes).map_err(|e| AppError::ConversionFailed(e.to_string()))
}

fn wrap_word_open_xml(omath_fragment: &str, mode: InsertMode) -> String {
    let para_props = match mode {
        InsertMode::Display => "<w:pPr><w:jc w:val=\"center\"/></w:pPr>",
        InsertMode::Inline => "",
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
         <pkg:package xmlns:pkg=\"{PKG_NS}\">\
           <pkg:part pkg:name=\"/_rels/.rels\" pkg:contentType=\"application/vnd.openxmlformats-package.relationships+xml\">\
             <pkg:xmlData>\
               <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
               </Relationships>\
             </pkg:xmlData>\
           </pkg:part>\
           <pkg:part pkg:name=\"/word/document.xml\" pkg:contentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\">\
             <pkg:xmlData>\
               <w:document xmlns:w=\"{WORD_NS}\" xmlns:m=\"{OMML_NS}\">\
                 <w:body>\
                   <w:p>{para_props}{omath_fragment}</w:p>\
                 </w:body>\
               </w:document>\
             </pkg:xmlData>\
           </pkg:part>\
         </pkg:package>"
    )
}

#[derive(Clone, Copy)]
struct RunStyle<'a> {
    half_pts: u32,
    color_hex: Option<&'a str>,
}

fn write_omath_element(
    w: &mut Writer<Cursor<Vec<u8>>>,
    node: &MathNode,
    half_pts: u32,
    include_ns: bool,
) -> Result<(), AppError> {
    let mut start = BytesStart::new("m:oMath");
    if include_ns {
        start.push_attribute(("xmlns:m", OMML_NS));
        start.push_attribute(("xmlns:w", WORD_NS));
    }
    write_start(w, start)?;
    let style = RunStyle {
        half_pts,
        color_hex: None,
    };
    write_node(w, node, style)?;
    write_end(w, "m:oMath")
}

fn write_node(
    w: &mut Writer<Cursor<Vec<u8>>>,
    node: &MathNode,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    match node {
        MathNode::Row(items) => {
            for item in items {
                write_node(w, item, style)?;
            }
            Ok(())
        }
        MathNode::Identifier(text) => {
            if text == "\\mathbb{}" {
                Ok(())
            } else {
                write_math_run(w, text, style, false)
            }
        }
        MathNode::Number(num) | MathNode::Operator(num) => write_math_run(w, num, style, true),
        MathNode::Text { content, style: ts } => write_plain_text_run(w, content, *ts, style),
        MathNode::Chemistry(expr) => write_chemistry(w, expr, style),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => write_tag(w, "m:f", |w| {
            if !show_bar {
                write_empty_with_attr(w, "m:fPr", "m:type", "noBar")?;
            }
            write_tag(w, "m:num", |w| write_node(w, numerator, style))?;
            write_tag(w, "m:den", |w| write_node(w, denominator, style))
        }),
        // OMML has no connector between atoms: Word gets the equation without the brackets.
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => Ok(()),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => write_tag(w, "m:f", |w| {
            write_empty_with_attr(w, "m:fPr", "m:type", "skw")?;
            write_tag(w, "m:num", |w| write_node(w, numerator, style))?;
            write_tag(w, "m:den", |w| write_node(w, denominator, style))
        }),
        MathNode::Radical { index, radicand } => write_tag(w, "m:rad", |w| {
            if index.is_none() {
                write_empty_with_attr(w, "m:radPr", "m:degHide", "1")?;
            }
            write_tag(w, "m:deg", |w| {
                if let Some(deg) = index {
                    write_node(w, deg, style)?;
                }
                Ok(())
            })?;
            write_tag(w, "m:e", |w| write_node(w, radicand, style))
        }),
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => write_script(w, base, subscript.as_deref(), superscript.as_deref(), style),
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => write_nary(
            w,
            *operator,
            lower.as_deref(),
            upper.as_deref(),
            body,
            style,
        ),
        MathNode::Matrix { kind, rows } => write_matrix(w, *kind, rows, style),
        MathNode::Delimiter { left, right, body } => write_tag(w, "m:d", |w| {
            write_tag(w, "m:dPr", |w| {
                write_val_tag(w, "m:begChr", left.as_str())?;
                write_val_tag(w, "m:endChr", right.as_str())
            })?;
            write_tag(w, "m:e", |w| write_node(w, body, style))
        }),
        MathNode::Accent { symbol, base } => write_accent(w, symbol, base, style),
        MathNode::Enclosure { kind, body, label } => {
            write_enclosure(w, *kind, body, label.as_deref(), style)
        }
        MathNode::Stacked {
            base,
            annotation,
            position,
        } => write_stacked(w, base, annotation, *position, style),
        MathNode::AlignedArray { alignments, rows } => {
            write_aligned_array(w, alignments, rows, style)
        }
        MathNode::Colored { color, body } => {
            let resolved = resolve_color_hex(color);
            let next_style = RunStyle {
                half_pts: style.half_pts,
                color_hex: resolved.as_deref().or(style.color_hex),
            };
            write_node(w, body, next_style)
        }
        MathNode::LabeledArrow {
            arrow,
            above,
            below,
        } => write_labeled_arrow(w, arrow, above, below.as_deref(), style),
    }
}

fn is_empty_node(node: &MathNode) -> bool {
    match node {
        MathNode::Row(items) => items.iter().all(is_empty_node),
        _ => false,
    }
}

fn write_labeled_arrow(
    w: &mut Writer<Cursor<Vec<u8>>>,
    arrow: &str,
    above: &MathNode,
    below: Option<&MathNode>,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    let arrow_run = |w: &mut Writer<Cursor<Vec<u8>>>| write_math_run(w, arrow, style, true);
    match below {
        Some(low) if is_empty_node(above) => write_tag(w, "m:limLow", |w| {
            write_tag(w, "m:e", arrow_run)?;
            write_tag(w, "m:lim", |w| write_node(w, low, style))
        }),
        Some(low) => write_tag(w, "m:limUpp", |w| {
            write_tag(w, "m:e", |w| {
                write_tag(w, "m:limLow", |w| {
                    write_tag(w, "m:e", arrow_run)?;
                    write_tag(w, "m:lim", |w| write_node(w, low, style))
                })
            })?;
            write_tag(w, "m:lim", |w| write_node(w, above, style))
        }),
        None => write_tag(w, "m:limUpp", |w| {
            write_tag(w, "m:e", arrow_run)?;
            write_tag(w, "m:lim", |w| write_node(w, above, style))
        }),
    }
}

pub(crate) fn resolve_color_hex(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "red" => return Some("C50F1F".to_string()),
        "blue" => return Some("0F6CBD".to_string()),
        "green" => return Some("107C10".to_string()),
        "orange" => return Some("CA5010".to_string()),
        "purple" => return Some("7653A8".to_string()),
        "black" => return Some("242424".to_string()),
        "gray" | "grey" => return Some("6B7280".to_string()),
        "teal" => return Some("0D9488".to_string()),
        "cyan" => return Some("0891B2".to_string()),
        "magenta" => return Some("C026D3".to_string()),
        "brown" => return Some("92400E".to_string()),
        "yellow" => return Some("CA8A04".to_string()),
        "white" => return Some("FFFFFF".to_string()),
        _ => {}
    }
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(hex.to_ascii_uppercase());
    }
    if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        let mut expanded = String::with_capacity(6);
        for ch in hex.chars() {
            let up = ch.to_ascii_uppercase();
            expanded.push(up);
            expanded.push(up);
        }
        return Some(expanded);
    }
    None
}

fn write_enclosure(
    w: &mut Writer<Cursor<Vec<u8>>>,
    kind: EnclosureKind,
    body: &MathNode,
    label: Option<&MathNode>,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    match kind {
        EnclosureKind::Boxed => write_tag(w, "m:borderBox", |w| {
            write_tag(w, "m:e", |w| write_node(w, body, style))
        }),
        EnclosureKind::Cancel => write_tag(w, "m:borderBox", |w| {
            write_tag(w, "m:borderBoxPr", |w| {
                write_val_tag(w, "m:hideTop", "1")?;
                write_val_tag(w, "m:hideBot", "1")?;
                write_val_tag(w, "m:hideLeft", "1")?;
                write_val_tag(w, "m:hideRight", "1")?;
                write_val_tag(w, "m:strikeBLTR", "1")
            })?;
            write_tag(w, "m:e", |w| write_node(w, body, style))
        }),
        EnclosureKind::Overbrace | EnclosureKind::Underbrace => {
            let (chr, pos, lim_tag) = if kind == EnclosureKind::Overbrace {
                ("⏞", "top", "m:limUpp")
            } else {
                ("⏟", "bot", "m:limLow")
            };
            let write_grouped = |w: &mut Writer<Cursor<Vec<u8>>>| {
                write_tag(w, "m:groupChr", |w| {
                    write_tag(w, "m:groupChrPr", |w| {
                        write_val_tag(w, "m:chr", chr)?;
                        write_val_tag(w, "m:pos", pos)
                    })?;
                    write_tag(w, "m:e", |w| write_node(w, body, style))
                })
            };
            if let Some(lbl) = label {
                write_tag(w, lim_tag, |w| {
                    write_tag(w, "m:e", write_grouped)?;
                    write_tag(w, "m:lim", |w| write_node(w, lbl, style))
                })
            } else {
                write_grouped(w)
            }
        }
    }
}

fn write_stacked(
    w: &mut Writer<Cursor<Vec<u8>>>,
    base: &MathNode,
    annotation: &MathNode,
    position: StackPosition,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    let tag = match position {
        StackPosition::Over => "m:limUpp",
        StackPosition::Under => "m:limLow",
    };
    write_tag(w, tag, |w| {
        write_tag(w, "m:e", |w| write_node(w, base, style))?;
        write_tag(w, "m:lim", |w| write_node(w, annotation, style))
    })
}

fn write_aligned_array(
    w: &mut Writer<Cursor<Vec<u8>>>,
    alignments: &[ColumnAlign],
    rows: &[Vec<MathNode>],
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    write_tag(w, "m:m", |w| {
        if !alignments.is_empty() {
            write_tag(w, "m:mPr", |w| {
                write_tag(w, "m:mcs", |w| {
                    for align in alignments {
                        let jc = match align {
                            ColumnAlign::Left => "left",
                            ColumnAlign::Center => "center",
                            ColumnAlign::Right => "right",
                        };
                        write_tag(w, "m:mc", |w| {
                            write_tag(w, "m:mcPr", |w| {
                                write_val_tag(w, "m:count", "1")?;
                                write_val_tag(w, "m:mcJc", jc)
                            })
                        })?;
                    }
                    Ok(())
                })
            })?;
        }
        for row in rows {
            write_tag(w, "m:mr", |w| {
                for cell in row {
                    write_tag(w, "m:e", |w| write_node(w, cell, style))?;
                }
                Ok(())
            })?;
        }
        Ok(())
    })
}

fn write_accent(
    w: &mut Writer<Cursor<Vec<u8>>>,
    symbol: &str,
    base: &MathNode,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    match symbol {
        "\u{0332}" => write_tag(w, "m:bar", |w| {
            write_empty_with_attr(w, "m:barPr", "m:pos", "bot")?;
            write_tag(w, "m:e", |w| write_node(w, base, style))
        }),
        "\u{0305}" => write_tag(w, "m:bar", |w| {
            write_empty_with_attr(w, "m:barPr", "m:pos", "top")?;
            write_tag(w, "m:e", |w| write_node(w, base, style))
        }),
        _ => write_tag(w, "m:acc", |w| {
            write_tag(w, "m:accPr", |w| write_val_tag(w, "m:chr", symbol))?;
            write_tag(w, "m:e", |w| write_node(w, base, style))
        }),
    }
}

fn write_chemistry(
    w: &mut Writer<Cursor<Vec<u8>>>,
    expr: &str,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    let tokens = parse_chemistry(expr);
    write_chem_tokens(w, &tokens, style)
}

fn write_chem_tokens(
    w: &mut Writer<Cursor<Vec<u8>>>,
    tokens: &[ChemToken],
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    for token in tokens {
        write_chem_token(w, token, style)?;
    }
    Ok(())
}

fn write_chem_token(
    w: &mut Writer<Cursor<Vec<u8>>>,
    token: &ChemToken,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    match token {
        ChemToken::Number(s) | ChemToken::Text(s) => {
            if !s.is_empty() {
                write_plain_text_run(w, s, TextStyle::Normal, style)?;
            }
            Ok(())
        }
        ChemToken::Space => write_plain_text_run(w, " ", TextStyle::Normal, style),
        ChemToken::Operator(op) => write_math_run(w, op, style, true),
        ChemToken::Fraction {
            numerator,
            denominator,
        } => write_tag(w, "m:f", |w| {
            write_tag(w, "m:num", |w| {
                write_plain_text_run(w, numerator, TextStyle::Normal, style)
            })?;
            write_tag(w, "m:den", |w| {
                write_plain_text_run(w, denominator, TextStyle::Normal, style)
            })
        }),
        ChemToken::Group { open, close, inner } => {
            let mut open_buf = [0u8; 4];
            let mut close_buf = [0u8; 4];
            write_math_run(w, open.encode_utf8(&mut open_buf), style, true)?;
            write_chem_tokens(w, inner, style)?;
            write_math_run(w, close.encode_utf8(&mut close_buf), style, true)
        }
        ChemToken::Script {
            base,
            subscript,
            superscript,
        } => match (subscript.as_deref(), superscript.as_deref()) {
            (Some(sub), Some(sup)) => write_tag(w, "m:sSubSup", |w| {
                write_tag(w, "m:e", |w| write_chem_token(w, base, style))?;
                write_tag(w, "m:sub", |w| {
                    write_plain_text_run(w, sub, TextStyle::Normal, style)
                })?;
                write_tag(w, "m:sup", |w| {
                    write_plain_text_run(w, sup, TextStyle::Normal, style)
                })
            }),
            (Some(sub), None) => write_tag(w, "m:sSub", |w| {
                write_tag(w, "m:e", |w| write_chem_token(w, base, style))?;
                write_tag(w, "m:sub", |w| {
                    write_plain_text_run(w, sub, TextStyle::Normal, style)
                })
            }),
            (None, Some(sup)) => write_tag(w, "m:sSup", |w| {
                write_tag(w, "m:e", |w| write_chem_token(w, base, style))?;
                write_tag(w, "m:sup", |w| {
                    write_plain_text_run(w, sup, TextStyle::Normal, style)
                })
            }),
            (None, None) => write_chem_token(w, base, style),
        },
    }
}

fn is_limit_operator(base: &MathNode) -> bool {
    matches!(
        base,
        MathNode::Text { content, .. }
            if matches!(
                content.as_str(),
                "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "argmax" | "argmin"
            )
    )
}

fn write_script(
    w: &mut Writer<Cursor<Vec<u8>>>,
    base: &MathNode,
    sub: Option<&MathNode>,
    sup: Option<&MathNode>,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    if is_limit_operator(base) {
        return match (sub, sup) {
            (Some(s), Some(p)) => write_tag(w, "m:limUpp", |w| {
                write_tag(w, "m:e", |w| {
                    write_tag(w, "m:limLow", |w| {
                        write_tag(w, "m:e", |w| write_node(w, base, style))?;
                        write_tag(w, "m:lim", |w| write_node(w, s, style))
                    })
                })?;
                write_tag(w, "m:lim", |w| write_node(w, p, style))
            }),
            (Some(s), None) => write_tag(w, "m:limLow", |w| {
                write_tag(w, "m:e", |w| write_node(w, base, style))?;
                write_tag(w, "m:lim", |w| write_node(w, s, style))
            }),
            (None, Some(p)) => write_tag(w, "m:limUpp", |w| {
                write_tag(w, "m:e", |w| write_node(w, base, style))?;
                write_tag(w, "m:lim", |w| write_node(w, p, style))
            }),
            (None, None) => write_node(w, base, style),
        };
    }

    match (sub, sup) {
        (Some(s), Some(p)) => write_tag(w, "m:sSubSup", |w| {
            write_tag(w, "m:e", |w| write_node(w, base, style))?;
            write_tag(w, "m:sub", |w| write_node(w, s, style))?;
            write_tag(w, "m:sup", |w| write_node(w, p, style))
        }),
        (Some(s), None) => write_tag(w, "m:sSub", |w| {
            write_tag(w, "m:e", |w| write_node(w, base, style))?;
            write_tag(w, "m:sub", |w| write_node(w, s, style))
        }),
        (None, Some(p)) => write_tag(w, "m:sSup", |w| {
            write_tag(w, "m:e", |w| write_node(w, base, style))?;
            write_tag(w, "m:sup", |w| write_node(w, p, style))
        }),
        (None, None) => write_node(w, base, style),
    }
}

fn write_nary(
    w: &mut Writer<Cursor<Vec<u8>>>,
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    let ch = match operator {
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
    write_tag(w, "m:nary", |w| {
        write_tag(w, "m:naryPr", |w| {
            write_val_tag(w, "m:chr", ch)?;
            if lower.is_none() {
                write_val_tag(w, "m:subHide", "1")?;
            }
            if upper.is_none() {
                write_val_tag(w, "m:supHide", "1")?;
            }
            Ok(())
        })?;
        write_tag(w, "m:sub", |w| {
            if let Some(l) = lower {
                write_node(w, l, style)?;
            }
            Ok(())
        })?;
        write_tag(w, "m:sup", |w| {
            if let Some(u) = upper {
                write_node(w, u, style)?;
            }
            Ok(())
        })?;
        write_tag(w, "m:e", |w| write_node(w, body, style))
    })
}

fn write_matrix(
    w: &mut Writer<Cursor<Vec<u8>>>,
    kind: MatrixKind,
    rows: &[Vec<MathNode>],
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    let (beg, end) = match kind {
        MatrixKind::Plain => ("", ""),
        MatrixKind::Parentheses => ("(", ")"),
        MatrixKind::Brackets => ("[", "]"),
        MatrixKind::Braces => ("{", "}"),
        MatrixKind::VerticalBars => ("|", "|"),
        MatrixKind::DoubleVerticalBars => ("‖", "‖"),
        MatrixKind::Cases => ("{", ""),
    };

    let inner = |w: &mut Writer<Cursor<Vec<u8>>>| {
        write_tag(w, "m:m", |w| {
            for row in rows {
                write_tag(w, "m:mr", |w| {
                    for cell in row {
                        write_tag(w, "m:e", |w| write_node(w, cell, style))?;
                    }
                    Ok(())
                })?;
            }
            Ok(())
        })
    };

    if beg.is_empty() && end.is_empty() {
        inner(w)
    } else {
        write_tag(w, "m:d", |w| {
            write_tag(w, "m:dPr", |w| {
                write_val_tag(w, "m:begChr", beg)?;
                write_val_tag(w, "m:endChr", end)
            })?;
            write_tag(w, "m:e", inner)
        })
    }
}

fn write_math_run(
    w: &mut Writer<Cursor<Vec<u8>>>,
    text: &str,
    style: RunStyle<'_>,
    normal_style: bool,
) -> Result<(), AppError> {
    write_tag(w, "m:r", |w| {
        if normal_style {
            write_empty_with_attr(w, "m:rPr", "m:sty", "p")?;
        }
        write_word_run_props(w, style, false)?;
        write_text_tag(w, "m:t", text)
    })
}

fn write_plain_text_run(
    w: &mut Writer<Cursor<Vec<u8>>>,
    text: &str,
    text_style: TextStyle,
    style: RunStyle<'_>,
) -> Result<(), AppError> {
    let is_bold = matches!(text_style, TextStyle::Bold | TextStyle::BoldItalic);
    write_tag(w, "m:r", |w| {
        write_tag(w, "m:rPr", |w| {
            write_val_tag(w, "m:nor", "1")?;
            write_val_tag(w, "m:sty", "p")
        })?;
        write_word_run_props(w, style, is_bold)?;
        write_text_tag(w, "m:t", text)
    })
}

fn write_word_run_props(
    w: &mut Writer<Cursor<Vec<u8>>>,
    style: RunStyle<'_>,
    bold: bool,
) -> Result<(), AppError> {
    let sz = style.half_pts.to_string();
    write_tag(w, "w:rPr", |w| {
        let mut rfonts = BytesStart::new("w:rFonts");
        rfonts.push_attribute(("w:ascii", "Cambria Math"));
        rfonts.push_attribute(("w:hAnsi", "Cambria Math"));
        w.write_event(Event::Empty(rfonts))
            .map_err(|e| xml_err(&e))?;
        if bold {
            w.write_event(Event::Empty(BytesStart::new("w:b")))
                .map_err(|e| xml_err(&e))?;
        }
        if let Some(hex) = style.color_hex {
            let mut color_el = BytesStart::new("w:color");
            color_el.push_attribute(("w:val", hex));
            w.write_event(Event::Empty(color_el))
                .map_err(|e| xml_err(&e))?;
        }
        let mut sz_el = BytesStart::new("w:sz");
        sz_el.push_attribute(("w:val", sz.as_str()));
        w.write_event(Event::Empty(sz_el)).map_err(|e| xml_err(&e))
    })
}

fn to_half_points(font_size_pt: f64) -> u32 {
    let clamped = if font_size_pt.is_finite() {
        font_size_pt.clamp(4.0, 200.0)
    } else {
        12.0
    };
    let doubled = (clamped * 2.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        doubled as u32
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
    let mut start = BytesStart::new(name);
    if text.starts_with(' ') || text.ends_with(' ') {
        start.push_attribute(("xml:space", "preserve"));
    }
    write_start(w, start)?;
    w.write_event(Event::Text(BytesText::new(text)))
        .map_err(|e| xml_err(&e))?;
    write_end(w, name)
}

fn write_val_tag(w: &mut Writer<Cursor<Vec<u8>>>, name: &str, val: &str) -> Result<(), AppError> {
    let mut el = BytesStart::new(name);
    el.push_attribute(("m:val", val));
    w.write_event(Event::Empty(el)).map_err(|e| xml_err(&e))
}

fn write_empty_with_attr(
    w: &mut Writer<Cursor<Vec<u8>>>,
    outer: &str,
    inner_tag: &str,
    val: &str,
) -> Result<(), AppError> {
    write_tag(w, outer, |w| write_val_tag(w, inner_tag, val))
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

    fn convert(latex: &str, mode: InsertMode) -> Result<OmmlPayload, AppError> {
        let src = LatexSource::parse(latex)?;
        QuickXmlOmmlCodec::new().latex_to_omml(&src, mode, 13.0)
    }

    #[test]
    fn converts_nested_fraction_and_radical() -> Result<(), AppError> {
        let res = convert("\\frac{\\sqrt[3]{x^2 + 1}}{a_{n} - b}", InsertMode::Inline)?;
        assert!(res.omath_fragment.contains("<m:f>"));
        assert!(res.omath_fragment.contains("<m:rad>"));
        assert!(res.omath_fragment.contains("<m:sSup>"));
        assert!(res.omath_fragment.contains("<m:sSub>"));
        assert!(res.omath_fragment.contains("w:val=\"26\""));
        Ok(())
    }

    #[test]
    fn converts_display_integral_with_limits() -> Result<(), AppError> {
        let res = convert("\\int_{0}^{\\infty} e^{-x^2} dx", InsertMode::Display)?;
        assert!(res.omath_fragment.contains("<m:oMathPara"));
        assert!(res.omath_fragment.contains("<m:nary>"));
        assert!(res.omath_fragment.contains("∫"));
        assert!(res.omath_fragment.contains("∞"));
        assert!(!res.omath_fragment.contains("<m:e></m:e>"));
        Ok(())
    }

    #[test]
    fn converts_vietnamese_text_and_cases() -> Result<(), AppError> {
        let res = convert(
            "f(x) = \\begin{cases} x^2 & \\text{nếu } x \\ge 0 \\\\ -x & \\text{nếu } x < 0 \\end{cases}",
            InsertMode::Display,
        )?;
        assert!(res.omath_fragment.contains("<m:m>"));
        assert!(res.omath_fragment.contains("nếu "));
        assert!(res.omath_fragment.contains("m:nor"));
        Ok(())
    }

    #[test]
    fn converts_matrix_delimiters_and_chemistry() -> Result<(), AppError> {
        let mat = convert(
            "\\begin{pmatrix} \\alpha & \\beta \\\\ 0 & 1 \\end{pmatrix}",
            InsertMode::Inline,
        )?;
        assert!(mat.omath_fragment.contains("<m:d>"));
        assert!(mat.omath_fragment.contains("α"));
        assert!(mat.omath_fragment.contains("β"));

        let chem = convert("\\ce{2H2 + O2 -> 2H2O}", InsertMode::Inline)?;
        assert!(chem.omath_fragment.contains("<m:sSub>"));
        assert!(chem.omath_fragment.contains("<m:t>H</m:t>"));
        assert!(chem.omath_fragment.contains("<m:t>→</m:t>"));
        assert!(chem.omath_fragment.contains("m:nor"));
        Ok(())
    }

    #[test]
    fn converts_ionic_and_equilibrium_chemistry() -> Result<(), AppError> {
        let ionic = convert("\\ce{Fe^{2+} + 2OH- -> Fe(OH)2}", InsertMode::Inline)?;
        assert!(ionic.omath_fragment.contains("<m:sSup>"));
        assert!(ionic.omath_fragment.contains("<m:t>Fe</m:t>"));
        assert!(ionic.omath_fragment.contains("<m:t>2+</m:t>"));
        assert!(ionic.omath_fragment.contains("<m:sSub>"));
        assert!(ionic.omath_fragment.contains("<m:t>→</m:t>"));

        let eq = convert("\\ce{A <=> B}", InsertMode::Inline)?;
        assert!(eq.omath_fragment.contains("<m:t>⇌</m:t>"));

        let gas_and_precip = convert("\\ce{CaCO3 -> CaO + CO2 ^}", InsertMode::Inline)?;
        assert!(gas_and_precip.omath_fragment.contains("<m:t>↑</m:t>"));
        let precip = convert("\\ce{Ag+ + Cl- -> AgCl v}", InsertMode::Inline)?;
        assert!(precip.omath_fragment.contains("<m:t>↓</m:t>"));
        Ok(())
    }

    #[test]
    fn converts_limit_underline_and_aligned() -> Result<(), AppError> {
        let lim = convert(
            "\\lim_{x \\to 0} \\frac{\\sin x}{x} = 1",
            InsertMode::Display,
        )?;
        assert!(lim.omath_fragment.contains("<m:limLow>"));
        assert!(lim.omath_fragment.contains("<m:t>lim</m:t>"));
        assert!(lim.omath_fragment.contains("<m:t>→</m:t>"));

        let under = convert("\\underline{x + y}", InsertMode::Inline)?;
        assert!(under.omath_fragment.contains("<m:bar>"));
        assert!(under.omath_fragment.contains("m:val=\"bot\""));

        let aligned = convert(
            "\\begin{aligned} x + y &= 1 \\\\ x - y &= 0 \\end{aligned}",
            InsertMode::Display,
        )?;
        assert!(aligned.omath_fragment.contains("<m:m>"));
        Ok(())
    }

    #[test]
    fn converts_new_nary_operators_and_empty_slot_templates() -> Result<(), AppError> {
        for (latex, glyph) in [
            ("\\iiint_{}^{}", "∭"),
            ("\\oiint_{}^{}", "∯"),
            ("\\bigoplus_{}^{}", "⨁"),
        ] {
            let res = convert(latex, InsertMode::Display)?;
            assert!(res.omath_fragment.contains("<m:nary>"));
            assert!(res.omath_fragment.contains(glyph));
            assert!(!res.omath_fragment.contains("m:subHide"));
            assert!(!res.omath_fragment.contains("m:supHide"));
        }

        let bb = convert("\\mathbb{}", InsertMode::Inline)?;
        assert!(!bb.omath_fragment.contains("\\mathbb"));

        let nth = convert("\\sqrt[]{}", InsertMode::Inline)?;
        assert!(nth.omath_fragment.contains("<m:rad>"));
        assert!(!nth.omath_fragment.contains("m:degHide"));
        Ok(())
    }

    #[test]
    fn converts_colored_labeled_arrows_and_geometry_to_omml() -> Result<(), AppError> {
        let colored = convert("\\textcolor{red}{x + 1}", InsertMode::Inline)?;
        assert!(
            colored
                .omath_fragment
                .contains("<w:color w:val=\"C50F1F\"/>")
        );

        let hex_colored = convert("\\color{#0f6cbd}{a}", InsertMode::Inline)?;
        assert!(
            hex_colored
                .omath_fragment
                .contains("<w:color w:val=\"0F6CBD\"/>")
        );

        let arrow = convert("\\xrightarrow[t^\\circ]{\\text{xt}}", InsertMode::Display)?;
        assert!(arrow.omath_fragment.contains("<m:limUpp>"));
        assert!(arrow.omath_fragment.contains("<m:limLow>"));
        assert!(arrow.omath_fragment.contains("<m:t>→</m:t>"));
        assert!(arrow.omath_fragment.contains("<m:t>xt</m:t>"));

        let arc = convert("\\overarc{AB}", InsertMode::Inline)?;
        assert!(arc.omath_fragment.contains("<m:acc>"));
        assert!(arc.omath_fragment.contains("m:val=\"⌒\""));

        let sfrac = convert("\\sfrac{a}{b}", InsertMode::Inline)?;
        assert!(sfrac.omath_fragment.contains("m:val=\"skw\""));

        let binom = convert("\\binom{n}{k}", InsertMode::Inline)?;
        assert!(binom.omath_fragment.contains("m:val=\"noBar\""));

        let geom = convert(
            "\\triangle ABC, \\angle A, AB \\perp CD, AB \\parallel EF",
            InsertMode::Inline,
        )?;
        assert!(geom.omath_fragment.contains("△"));
        assert!(geom.omath_fragment.contains("∠"));
        assert!(geom.omath_fragment.contains("⊥"));
        assert!(geom.omath_fragment.contains("∥"));
        Ok(())
    }

    #[test]
    fn rasterizes_svg_to_hidpi_png_bytes() -> Result<(), AppError> {
        let codec = QuickXmlOmmlCodec::new();
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect width="40" height="20" fill="#ffffff"/><line x1="0" y1="10" x2="40" y2="10" stroke="#111827"/></svg>"##;
        let png_1x = codec.svg_to_png(svg, 1.0)?;
        let png_3x = codec.svg_to_png(svg, 3.0)?;
        assert!(png_1x.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(png_3x.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(png_3x.len() > png_1x.len());
        Ok(())
    }
}
