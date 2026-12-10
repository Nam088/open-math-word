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
use crate::svg_exporter::{ast_to_svg, svg_to_png_bytes};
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
    write_node(w, node, half_pts)?;
    write_end(w, "m:oMath")
}

fn write_node(
    w: &mut Writer<Cursor<Vec<u8>>>,
    node: &MathNode,
    half_pts: u32,
) -> Result<(), AppError> {
    match node {
        MathNode::Row(items) => {
            for item in items {
                write_node(w, item, half_pts)?;
            }
            Ok(())
        }
        MathNode::Identifier(text) => {
            if text == "\\mathbb{}" {
                Ok(())
            } else {
                write_math_run(w, text, half_pts, false)
            }
        }
        MathNode::Number(num) | MathNode::Operator(num) => write_math_run(w, num, half_pts, true),
        MathNode::Text { content, style } => write_plain_text_run(w, content, *style, half_pts),
        MathNode::Chemistry(expr) => write_chemistry(w, expr, half_pts),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => write_tag(w, "m:f", |w| {
            if !show_bar {
                write_empty_with_attr(w, "m:fPr", "m:type", "noBar")?;
            }
            write_tag(w, "m:num", |w| write_node(w, numerator, half_pts))?;
            write_tag(w, "m:den", |w| write_node(w, denominator, half_pts))
        }),
        MathNode::Radical { index, radicand } => write_tag(w, "m:rad", |w| {
            if index.is_none() {
                write_empty_with_attr(w, "m:radPr", "m:degHide", "1")?;
            }
            write_tag(w, "m:deg", |w| {
                if let Some(deg) = index {
                    write_node(w, deg, half_pts)?;
                }
                Ok(())
            })?;
            write_tag(w, "m:e", |w| write_node(w, radicand, half_pts))
        }),
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => write_script(
            w,
            base,
            subscript.as_deref(),
            superscript.as_deref(),
            half_pts,
        ),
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
            half_pts,
        ),
        MathNode::Matrix { kind, rows } => write_matrix(w, *kind, rows, half_pts),
        MathNode::Delimiter { left, right, body } => write_tag(w, "m:d", |w| {
            write_tag(w, "m:dPr", |w| {
                write_val_tag(w, "m:begChr", left.as_str())?;
                write_val_tag(w, "m:endChr", right.as_str())
            })?;
            write_tag(w, "m:e", |w| write_node(w, body, half_pts))
        }),
        MathNode::Accent { symbol, base } => write_accent(w, symbol, base, half_pts),
        MathNode::Enclosure { kind, body, label } => {
            write_enclosure(w, *kind, body, label.as_deref(), half_pts)
        }
        MathNode::Stacked {
            base,
            annotation,
            position,
        } => write_stacked(w, base, annotation, *position, half_pts),
        MathNode::AlignedArray { alignments, rows } => {
            write_aligned_array(w, alignments, rows, half_pts)
        }
    }
}

fn write_enclosure(
    w: &mut Writer<Cursor<Vec<u8>>>,
    kind: EnclosureKind,
    body: &MathNode,
    label: Option<&MathNode>,
    half_pts: u32,
) -> Result<(), AppError> {
    match kind {
        EnclosureKind::Boxed => write_tag(w, "m:borderBox", |w| {
            write_tag(w, "m:e", |w| write_node(w, body, half_pts))
        }),
        EnclosureKind::Cancel => write_tag(w, "m:borderBox", |w| {
            write_tag(w, "m:borderBoxPr", |w| {
                write_val_tag(w, "m:hideTop", "1")?;
                write_val_tag(w, "m:hideBot", "1")?;
                write_val_tag(w, "m:hideLeft", "1")?;
                write_val_tag(w, "m:hideRight", "1")?;
                write_val_tag(w, "m:strikeBLTR", "1")
            })?;
            write_tag(w, "m:e", |w| write_node(w, body, half_pts))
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
                    write_tag(w, "m:e", |w| write_node(w, body, half_pts))
                })
            };
            if let Some(lbl) = label {
                write_tag(w, lim_tag, |w| {
                    write_tag(w, "m:e", write_grouped)?;
                    write_tag(w, "m:lim", |w| write_node(w, lbl, half_pts))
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
    half_pts: u32,
) -> Result<(), AppError> {
    let tag = match position {
        StackPosition::Over => "m:limUpp",
        StackPosition::Under => "m:limLow",
    };
    write_tag(w, tag, |w| {
        write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
        write_tag(w, "m:lim", |w| write_node(w, annotation, half_pts))
    })
}

fn write_aligned_array(
    w: &mut Writer<Cursor<Vec<u8>>>,
    alignments: &[ColumnAlign],
    rows: &[Vec<MathNode>],
    half_pts: u32,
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
                    write_tag(w, "m:e", |w| write_node(w, cell, half_pts))?;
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
    half_pts: u32,
) -> Result<(), AppError> {
    match symbol {
        "\u{0332}" => write_tag(w, "m:bar", |w| {
            write_empty_with_attr(w, "m:barPr", "m:pos", "bot")?;
            write_tag(w, "m:e", |w| write_node(w, base, half_pts))
        }),
        "\u{0305}" => write_tag(w, "m:bar", |w| {
            write_empty_with_attr(w, "m:barPr", "m:pos", "top")?;
            write_tag(w, "m:e", |w| write_node(w, base, half_pts))
        }),
        _ => write_tag(w, "m:acc", |w| {
            write_tag(w, "m:accPr", |w| write_val_tag(w, "m:chr", symbol))?;
            write_tag(w, "m:e", |w| write_node(w, base, half_pts))
        }),
    }
}

fn write_chemistry(
    w: &mut Writer<Cursor<Vec<u8>>>,
    expr: &str,
    half_pts: u32,
) -> Result<(), AppError> {
    let tokens = parse_chemistry(expr);
    write_chem_tokens(w, &tokens, half_pts)
}

fn write_chem_tokens(
    w: &mut Writer<Cursor<Vec<u8>>>,
    tokens: &[ChemToken],
    half_pts: u32,
) -> Result<(), AppError> {
    for token in tokens {
        write_chem_token(w, token, half_pts)?;
    }
    Ok(())
}

fn write_chem_token(
    w: &mut Writer<Cursor<Vec<u8>>>,
    token: &ChemToken,
    half_pts: u32,
) -> Result<(), AppError> {
    match token {
        ChemToken::Number(s) | ChemToken::Text(s) => {
            if !s.is_empty() {
                write_plain_text_run(w, s, TextStyle::Normal, half_pts)?;
            }
            Ok(())
        }
        ChemToken::Space => write_plain_text_run(w, " ", TextStyle::Normal, half_pts),
        ChemToken::Operator(op) => write_math_run(w, op, half_pts, true),
        ChemToken::Group { open, close, inner } => {
            let mut open_buf = [0u8; 4];
            let mut close_buf = [0u8; 4];
            write_math_run(w, open.encode_utf8(&mut open_buf), half_pts, true)?;
            write_chem_tokens(w, inner, half_pts)?;
            write_math_run(w, close.encode_utf8(&mut close_buf), half_pts, true)
        }
        ChemToken::Script {
            base,
            subscript,
            superscript,
        } => match (subscript.as_deref(), superscript.as_deref()) {
            (Some(sub), Some(sup)) => write_tag(w, "m:sSubSup", |w| {
                write_tag(w, "m:e", |w| write_chem_token(w, base, half_pts))?;
                write_tag(w, "m:sub", |w| {
                    write_plain_text_run(w, sub, TextStyle::Normal, half_pts)
                })?;
                write_tag(w, "m:sup", |w| {
                    write_plain_text_run(w, sup, TextStyle::Normal, half_pts)
                })
            }),
            (Some(sub), None) => write_tag(w, "m:sSub", |w| {
                write_tag(w, "m:e", |w| write_chem_token(w, base, half_pts))?;
                write_tag(w, "m:sub", |w| {
                    write_plain_text_run(w, sub, TextStyle::Normal, half_pts)
                })
            }),
            (None, Some(sup)) => write_tag(w, "m:sSup", |w| {
                write_tag(w, "m:e", |w| write_chem_token(w, base, half_pts))?;
                write_tag(w, "m:sup", |w| {
                    write_plain_text_run(w, sup, TextStyle::Normal, half_pts)
                })
            }),
            (None, None) => write_chem_token(w, base, half_pts),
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
    half_pts: u32,
) -> Result<(), AppError> {
    if is_limit_operator(base) {
        return match (sub, sup) {
            (Some(s), Some(p)) => write_tag(w, "m:limUpp", |w| {
                write_tag(w, "m:e", |w| {
                    write_tag(w, "m:limLow", |w| {
                        write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
                        write_tag(w, "m:lim", |w| write_node(w, s, half_pts))
                    })
                })?;
                write_tag(w, "m:lim", |w| write_node(w, p, half_pts))
            }),
            (Some(s), None) => write_tag(w, "m:limLow", |w| {
                write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
                write_tag(w, "m:lim", |w| write_node(w, s, half_pts))
            }),
            (None, Some(p)) => write_tag(w, "m:limUpp", |w| {
                write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
                write_tag(w, "m:lim", |w| write_node(w, p, half_pts))
            }),
            (None, None) => write_node(w, base, half_pts),
        };
    }

    match (sub, sup) {
        (Some(s), Some(p)) => write_tag(w, "m:sSubSup", |w| {
            write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
            write_tag(w, "m:sub", |w| write_node(w, s, half_pts))?;
            write_tag(w, "m:sup", |w| write_node(w, p, half_pts))
        }),
        (Some(s), None) => write_tag(w, "m:sSub", |w| {
            write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
            write_tag(w, "m:sub", |w| write_node(w, s, half_pts))
        }),
        (None, Some(p)) => write_tag(w, "m:sSup", |w| {
            write_tag(w, "m:e", |w| write_node(w, base, half_pts))?;
            write_tag(w, "m:sup", |w| write_node(w, p, half_pts))
        }),
        (None, None) => write_node(w, base, half_pts),
    }
}

fn write_nary(
    w: &mut Writer<Cursor<Vec<u8>>>,
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
    half_pts: u32,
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
                write_node(w, l, half_pts)?;
            }
            Ok(())
        })?;
        write_tag(w, "m:sup", |w| {
            if let Some(u) = upper {
                write_node(w, u, half_pts)?;
            }
            Ok(())
        })?;
        write_tag(w, "m:e", |w| write_node(w, body, half_pts))
    })
}

fn write_matrix(
    w: &mut Writer<Cursor<Vec<u8>>>,
    kind: MatrixKind,
    rows: &[Vec<MathNode>],
    half_pts: u32,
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
                        write_tag(w, "m:e", |w| write_node(w, cell, half_pts))?;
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
    half_pts: u32,
    normal_style: bool,
) -> Result<(), AppError> {
    write_tag(w, "m:r", |w| {
        if normal_style {
            write_empty_with_attr(w, "m:rPr", "m:sty", "p")?;
        }
        write_word_run_props(w, half_pts, false)?;
        write_text_tag(w, "m:t", text)
    })
}

fn write_plain_text_run(
    w: &mut Writer<Cursor<Vec<u8>>>,
    text: &str,
    style: TextStyle,
    half_pts: u32,
) -> Result<(), AppError> {
    let is_bold = matches!(style, TextStyle::Bold | TextStyle::BoldItalic);
    write_tag(w, "m:r", |w| {
        write_tag(w, "m:rPr", |w| {
            write_val_tag(w, "m:nor", "1")?;
            write_val_tag(w, "m:sty", "p")
        })?;
        write_word_run_props(w, half_pts, is_bold)?;
        write_text_tag(w, "m:t", text)
    })
}

fn write_word_run_props(
    w: &mut Writer<Cursor<Vec<u8>>>,
    half_pts: u32,
    bold: bool,
) -> Result<(), AppError> {
    let sz = half_pts.to_string();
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
}
