//! Standalone 2D mathematical SVG box-layout generator and `PNG` rasterizer (`resvg`).

use std::fmt::Write as _;

use openmath_app::AppError;
use openmath_domain::{
    ColumnAlign, DelimiterKind, EnclosureKind, ExportOptions, MathNode, MatrixKind, NaryOperator,
    StackPosition, TextStyle,
};
use resvg::tiny_skia;
use resvg::usvg;

use crate::omml_writer::resolve_color_hex;
use crate::svg_fonts;

const BASE_FONT_PX: f32 = 24.0;
const PADDING_PX: f32 = 16.0;

struct SvgBox {
    width: f32,
    ascent: f32,
    descent: f32,
    content: String,
}

impl SvgBox {
    fn height(&self) -> f32 {
        self.ascent + self.descent
    }
}

/// Bundled math font listed last so symbols missing from the text font resolve to STIX.
const MATH_FALLBACK: &str = "'STIX Two Math'";

/// Renders a [`MathNode`] AST into a standalone, crisp `SVG` document.
#[must_use]
pub fn ast_to_svg(node: &MathNode, opts: &ExportOptions) -> String {
    let trimmed_font = opts.font_family.trim();
    let font = if trimmed_font.is_empty() {
        format!("Georgia, 'Times New Roman', {MATH_FALLBACK}, serif")
    } else {
        format!("{trimmed_font}, Georgia, 'Times New Roman', {MATH_FALLBACK}, serif")
    };

    let layout = layout_node(node, BASE_FONT_PX, &font);
    let total_w = (layout.width + PADDING_PX * 2.0).max(32.0);
    let total_h = (layout.height() + PADDING_PX * 2.0).max(32.0);
    let baseline_y = PADDING_PX + layout.ascent;

    let bg_rect = if opts.transparent_bg {
        String::new()
    } else {
        format!(
            "<rect x=\"0\" y=\"0\" width=\"{total_w:.2}\" height=\"{total_h:.2}\" fill=\"#ffffff\"/>"
        )
    };

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total_w:.2}\" height=\"{total_h:.2}\" viewBox=\"0 0 {total_w:.2} {total_h:.2}\">\
         {bg_rect}\
         <g transform=\"translate({PADDING_PX:.2},{baseline_y:.2})\" fill=\"#111827\" stroke=\"#111827\" font-family=\"{esc_font}\">\
         {body}\
         </g>\
         </svg>",
        esc_font = escape_xml(&font),
        body = layout.content,
    )
}

fn rasterize_svg_pixmap(
    svg: &str,
    dpi: u32,
    min_scale: f32,
) -> Result<(tiny_skia::Pixmap, f32, f32), AppError> {
    let clamped_dpi = dpi.clamp(72, 600);
    #[allow(clippy::cast_precision_loss)]
    let scale = (clamped_dpi as f32 / 96.0).clamp(min_scale, 6.25);

    // Same font database the layout measured with, so the PNG matches the computed widths.
    let usvg_opts = usvg::Options {
        fontdb: svg_fonts::database(),
        ..usvg::Options::default()
    };

    let tree = usvg::Tree::from_str(svg, &usvg_opts)
        .map_err(|e| AppError::ConversionFailed(format!("Không thể phân tích SVG: {e}")))?;

    let size = tree.size();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px_w = ((size.width() * scale).ceil() as u32).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px_h = ((size.height() * scale).ceil() as u32).max(1);

    let mut pixmap = tiny_skia::Pixmap::new(px_w, px_h).ok_or_else(|| {
        AppError::ConversionFailed("Không thể cấp phát bộ nhớ ảnh".to_string())
    })?;

    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    Ok((pixmap, size.width(), size.height()))
}

/// Rasterizes an `SVG` string into `PNG` bytes scaled to `dpi` (clamped 72..600).
pub fn svg_to_png_bytes(svg: &str, dpi: u32) -> Result<Vec<u8>, AppError> {
    let (pixmap, _, _) = rasterize_svg_pixmap(svg, dpi, 1.0)?;
    pixmap
        .encode_png()
        .map_err(|e| AppError::ConversionFailed(format!("Không thể mã hóa PNG: {e}")))
}

/// Rasterizes an `SVG` string into a pure-Rust single-page `PDF 1.4` document at `dpi` (clamped 72..600).
pub fn svg_to_pdf_bytes(svg: &str, dpi: u32) -> Result<Vec<u8>, AppError> {
    let (pixmap, svg_w, svg_h) = rasterize_svg_pixmap(svg, dpi, 0.75)?;
    let px_w = pixmap.width();
    let px_h = pixmap.height();

    let rgba = pixmap.data();
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for chunk in rgba.as_chunks::<4>().0 {
        let a = chunk[3];
        let bg = 255_u8.saturating_sub(a);
        rgb.push(chunk[0].saturating_add(bg));
        rgb.push(chunk[1].saturating_add(bg));
        rgb.push(chunk[2].saturating_add(bg));
    }

    let width_pt = (f64::from(svg_w) * 72.0 / 96.0).max(1.0);
    let height_pt = (f64::from(svg_h) * 72.0 / 96.0).max(1.0);
    let content_stream = format!("q\n{width_pt:.4} 0 0 {height_pt:.4} 0 0 cm\n/Im0 Do\nQ\n");

    let mut pdf = Vec::with_capacity(rgb.len() + 1024);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets = [0usize; 5];

    offsets[0] = pdf.len();
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    offsets[1] = pdf.len();
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    offsets[2] = pdf.len();
    let page_obj = format!(
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width_pt:.4} {height_pt:.4}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
    );
    pdf.extend_from_slice(page_obj.as_bytes());

    offsets[3] = pdf.len();
    let img_header = format!(
        "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {px_w} /Height {px_h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length {} >>\nstream\n",
        rgb.len()
    );
    pdf.extend_from_slice(img_header.as_bytes());
    pdf.extend_from_slice(&rgb);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    offsets[4] = pdf.len();
    let contents_obj = format!(
        "5 0 obj\n<< /Length {} >>\nstream\n{content_stream}endstream\nendobj\n",
        content_stream.len()
    );
    pdf.extend_from_slice(contents_obj.as_bytes());

    let xref_offset = pdf.len();
    let mut xref = String::from("xref\n0 6\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(xref, "{offset:010} 00000 n ");
    }
    let _ = write!(
        xref,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"
    );
    pdf.extend_from_slice(xref.as_bytes());

    Ok(pdf)
}

fn layout_node(node: &MathNode, size: f32, font: &str) -> SvgBox {
    match node {
        MathNode::Row(items) => layout_row(items, size, font),
        MathNode::Identifier(s) => {
            if s == "\\mathbb{}" {
                return layout_text_box("", size, true, false, font);
            }
            // `f'` parses the apostrophe as an identifier: typeset a real, upright prime.
            if s.chars().all(|c| c == '\'') {
                let primes: String = s.chars().map(|_| '′').collect();
                return layout_text_box(&primes, size, false, false, font);
            }
            // MathType (Times New Roman) sets Greek letters upright: α, β, π, Δ.
            let italic = !(is_times_font(font) && s.chars().all(is_greek));
            layout_text_box(s, size, italic, false, font)
        }
        MathNode::Number(n) => layout_text_box(n, size, false, false, font),
        MathNode::Operator(op) => layout_operator(op, size, font, true),
        MathNode::Text { content, style } => layout_text_box(
            content,
            size * 0.94,
            matches!(style, TextStyle::Italic | TextStyle::BoldItalic),
            matches!(style, TextStyle::Bold | TextStyle::BoldItalic),
            font,
        ),
        MathNode::Chemistry(expr) => layout_chemistry(expr, size * 0.95, font),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => layout_fraction(numerator, denominator, *show_bar, size, font),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => layout_bevelled_fraction(numerator, denominator, size, font),
        // Brackets are drawn by the enclosing row, which knows where its anchors landed.
        MathNode::RedoxMark(_) | MathNode::RedoxLink { .. } => SvgBox {
            width: 0.0,
            ascent: 0.0,
            descent: 0.0,
            content: String::new(),
        },
        MathNode::Radical { index, radicand } => {
            layout_radical(index.as_deref(), radicand, size, font)
        }
        MathNode::Script {
            base,
            subscript,
            superscript,
        } => layout_script(
            base,
            subscript.as_deref(),
            superscript.as_deref(),
            size,
            font,
        ),
        MathNode::Nary {
            operator,
            lower,
            upper,
            body,
        } => layout_nary(*operator, lower.as_deref(), upper.as_deref(), body, size, font),
        MathNode::Matrix { kind, rows } => layout_matrix(*kind, rows, size, font),
        MathNode::Delimiter { left, right, body } => {
            let inner = layout_node(body, size, font);
            wrap_delims(*left, *right, &inner, size, font)
        }
        MathNode::Accent { symbol, base } => layout_accent(symbol, base, size, font),
        MathNode::Enclosure { kind, body, label } => {
            layout_enclosure(*kind, body, label.as_deref(), size, font)
        }
        MathNode::Stacked {
            base,
            annotation,
            position,
        } => layout_stacked(base, annotation, *position, size, font),
        MathNode::AlignedArray { alignments, rows } => {
            layout_array(alignments, rows, size, font)
        }
        MathNode::Colored { color, body } => {
            let mut inner = layout_node(body, size, font);
            if let Some(hex) = resolve_color_hex(color) {
                let css = format!("#{hex}");
                inner.content = format!(
                    "<g fill=\"{css}\" stroke=\"{css}\">{}</g>",
                    inner.content
                );
            }
            inner
        }
        MathNode::LabeledArrow {
            arrow,
            above,
            below,
        } => layout_labeled_arrow(arrow, above, below.as_deref(), size, font),
    }
}

fn layout_row(items: &[MathNode], size: f32, font: &str) -> SvgBox {
    if items.is_empty() {
        return SvgBox {
            width: size * 0.45,
            ascent: size * 0.72,
            descent: size * 0.2,
            content: String::new(),
        };
    }

    let mut x = 0.0f32;
    let mut ascent = size * 0.68;
    let mut descent = size * 0.22;
    let mut content = String::new();

    for (idx, item) in items.iter().enumerate() {
        let child = match item {
            MathNode::Operator(op) if is_unary_sign(items, idx) => {
                layout_operator(op, size, font, false)
            }
            _ => layout_node(item, size, font),
        };
        if idx > 0 && is_prime(item) && is_prime(&items[idx - 1]) {
            // `f''`: consecutive primes touch, like a double prime `″`.
            x -= size * 0.1;
        }
        if idx > 0 && !is_space_node(item) && !is_space_node(&items[idx - 1]) && !is_prime(item)
        {
            x += size * 0.06;
            if function_gap(&items[idx - 1], item) {
                x += size * 0.11;
            }
        }
        let _ = write!(
            content,
            "<g transform=\"translate({x:.2},0)\">{}</g>",
            child.content
        );
        x += child.width;
        ascent = ascent.max(child.ascent);
        descent = descent.max(child.descent);
    }

    SvgBox {
        width: x,
        ascent,
        descent,
        content,
    }
}

fn layout_text_box(text: &str, size: f32, italic: bool, bold: bool, font: &str) -> SvgBox {
    let width = estimate_text_width(text, size, font, italic, bold).max(size * 0.25);
    let style_attr = if italic { " font-style=\"italic\"" } else { "" };
    let weight_attr = if bold { " font-weight=\"bold\"" } else { "" };
    // SVG collapses edge and repeated spaces unless told not to, while the width above counts
    // them: `\text{ số hạng}` lost its leading space and ran into the `n` before it.
    let space_attr = if text.starts_with(' ') || text.ends_with(' ') || text.contains("  ") {
        " xml:space=\"preserve\""
    } else {
        ""
    };
    let content = format!(
        "<text x=\"0\" y=\"0\" stroke=\"none\" font-size=\"{size:.2}\"{style_attr}{weight_attr}{space_attr}>{}</text>",
        escape_xml(text)
    );
    SvgBox {
        width,
        ascent: size * 0.78,
        descent: size * 0.24,
        content,
    }
}

fn layout_fraction(
    numerator: &MathNode,
    denominator: &MathNode,
    show_bar: bool,
    size: f32,
    font: &str,
) -> SvgBox {
    let sub_size = (size * 0.84).max(10.0);
    let num_box = layout_node(numerator, sub_size, font);
    let den_box = layout_node(denominator, sub_size, font);
    let pad_x = size * 0.18;
    let bar_y = -size * 0.28;
    let gap = size * 0.14;
    let width = num_box.width.max(den_box.width) + pad_x * 2.0;

    let num_x = (width - num_box.width) / 2.0;
    let num_y = bar_y - gap - num_box.descent;
    let den_x = (width - den_box.width) / 2.0;
    let den_y = bar_y + gap + den_box.ascent;

    let mut content = String::new();
    let _ = write!(
        content,
        "<g transform=\"translate({num_x:.2},{num_y:.2})\">{}</g>",
        num_box.content
    );
    if show_bar {
        let _ = write!(
            content,
            "<line x1=\"0\" y1=\"{bar_y:.2}\" x2=\"{width:.2}\" y2=\"{bar_y:.2}\" stroke-width=\"1.4\"/>"
        );
    }
    let _ = write!(
        content,
        "<g transform=\"translate({den_x:.2},{den_y:.2})\">{}</g>",
        den_box.content
    );

    SvgBox {
        width,
        ascent: (num_box.ascent - num_y).max(size * 0.8),
        descent: (den_y + den_box.descent).max(size * 0.3),
        content,
    }
}

fn layout_bevelled_fraction(
    numerator: &MathNode,
    denominator: &MathNode,
    size: f32,
    font: &str,
) -> SvgBox {
    let sub_size = (size * 0.78).max(9.0);
    let num_box = layout_node(numerator, sub_size, font);
    let den_box = layout_node(denominator, sub_size, font);
    let slash_w = size * 0.42;
    let num_y = -size * 0.24;
    let den_y = size * 0.14;
    let slash_x1 = num_box.width + size * 0.04;
    let slash_x2 = slash_x1 + slash_w;
    let den_x = slash_x2 + size * 0.04;
    let width = den_x + den_box.width;
    let top_y = (num_y - num_box.ascent).min(-size * 0.78);
    let bot_y = (den_y + den_box.descent).max(size * 0.28);

    let mut content = String::new();
    let _ = write!(
        content,
        "<g transform=\"translate(0,{num_y:.2})\">{}</g>\
         <line x1=\"{slash_x1:.2}\" y1=\"{bot_y:.2}\" x2=\"{slash_x2:.2}\" y2=\"{top_y:.2}\" stroke-width=\"1.4\"/>\
         <g transform=\"translate({den_x:.2},{den_y:.2})\">{}</g>",
        num_box.content, den_box.content
    );

    SvgBox {
        width,
        ascent: -top_y,
        descent: bot_y,
        content,
    }
}

fn layout_labeled_arrow(
    arrow: &str,
    above: &MathNode,
    below: Option<&MathNode>,
    size: f32,
    font: &str,
) -> SvgBox {
    let label_size = (size * 0.66).max(9.0);
    let above_box = layout_node(above, label_size, font);
    let below_box = below.map(|b| layout_node(b, label_size, font));
    let label_w = above_box
        .width
        .max(below_box.as_ref().map_or(0.0, |b| b.width));
    let arrow_w = (label_w + size * 0.75).max(size * 1.5);
    let pad_x = size * 0.2;
    let total_w = arrow_w + pad_x * 2.0;
    let mid_y = -size * 0.28;
    let head = (size * 0.22).max(4.0);
    let x0 = pad_x;
    let x1 = pad_x + arrow_w;
    let is_double = matches!(arrow, "⇒" | "⇐" | "⇔");
    let has_left = matches!(arrow, "←" | "↔" | "⇐" | "⇔");
    let has_right = matches!(arrow, "→" | "↔" | "⇒" | "⇔") || (!has_left && !is_double);

    let mut content = String::new();
    if is_double {
        let off = 2.0;
        let sx0 = if has_left { x0 + head * 0.6 } else { x0 };
        let sx1 = if has_right { x1 - head * 0.6 } else { x1 };
        let _ = write!(
            content,
            "<line x1=\"{sx0:.2}\" y1=\"{:.2}\" x2=\"{sx1:.2}\" y2=\"{:.2}\" stroke-width=\"1.2\"/>\
             <line x1=\"{sx0:.2}\" y1=\"{:.2}\" x2=\"{sx1:.2}\" y2=\"{:.2}\" stroke-width=\"1.2\"/>",
            mid_y - off,
            mid_y - off,
            mid_y + off,
            mid_y + off
        );
    } else {
        let _ = write!(
            content,
            "<line x1=\"{x0:.2}\" y1=\"{mid_y:.2}\" x2=\"{x1:.2}\" y2=\"{mid_y:.2}\" stroke-width=\"1.4\"/>"
        );
    }
    if has_right {
        let _ = write!(
            content,
            "<path d=\"M {:.2} {:.2} L {x1:.2} {mid_y:.2} L {:.2} {:.2}\" fill=\"none\" stroke-width=\"1.4\"/>",
            x1 - head,
            mid_y - head * 0.65,
            x1 - head,
            mid_y + head * 0.65
        );
    }
    if has_left {
        let _ = write!(
            content,
            "<path d=\"M {:.2} {:.2} L {x0:.2} {mid_y:.2} L {:.2} {:.2}\" fill=\"none\" stroke-width=\"1.4\"/>",
            x0 + head,
            mid_y - head * 0.65,
            x0 + head,
            mid_y + head * 0.65
        );
    }

    let above_x = (total_w - above_box.width) / 2.0;
    let above_y = mid_y - head - above_box.descent - 2.0;
    let _ = write!(
        content,
        "<g transform=\"translate({above_x:.2},{above_y:.2})\">{}</g>",
        above_box.content
    );
    let ascent = (-above_y + above_box.ascent).max(size * 0.78);

    let mut descent = size * 0.24;
    if let Some(bb) = below_box {
        let below_x = (total_w - bb.width) / 2.0;
        let below_y = mid_y + head + bb.ascent + 2.0;
        let _ = write!(
            content,
            "<g transform=\"translate({below_x:.2},{below_y:.2})\">{}</g>",
            bb.content
        );
        descent = descent.max(below_y + bb.descent);
    }

    SvgBox {
        width: total_w,
        ascent,
        descent,
        content,
    }
}

fn layout_radical(
    index: Option<&MathNode>,
    radicand: &MathNode,
    size: f32,
    font: &str,
) -> SvgBox {
    let inner = layout_node(radicand, size * 0.94, font);
    let mut prefix_w = 0.0f32;
    let mut content = String::new();

    let hook_w = size * 0.55;
    if let Some(deg) = index {
        // The index sits in the crook of the radical, above its short left stroke, as in
        // MathType and TeX: its right edge reaches past the stroke's peak.
        let idx_box = layout_node(deg, (size * 0.58).max(9.0), font);
        let tuck = hook_w * 0.5;
        prefix_w = (idx_box.width - tuck).max(0.0);
        let deg_x = prefix_w + tuck - idx_box.width;
        let deg_y = -inner.ascent * 0.15 - size * 0.16;
        let _ = write!(
            content,
            "<g transform=\"translate({deg_x:.2},{deg_y:.2})\">{}</g>",
            idx_box.content
        );
    }

    let top_y = -(inner.ascent + size * 0.18);
    let bot_y = inner.descent * 0.6;
    let mid_y = -inner.ascent * 0.15;
    let inner_x = prefix_w + hook_w + 3.0;
    let end_x = inner_x + inner.width + 4.0;

    let _ = write!(
        content,
        "<path d=\"M {p0:.2} {mid:.2} L {p1:.2} {bot:.2} L {p2:.2} {top:.2} L {end:.2} {top:.2}\" fill=\"none\" stroke-width=\"1.5\"/>",
        p0 = prefix_w + hook_w * 0.15,
        p1 = prefix_w + hook_w * 0.45,
        p2 = prefix_w + hook_w,
        mid = mid_y,
        bot = bot_y,
        top = top_y,
        end = end_x,
    );
    let _ = write!(
        content,
        "<g transform=\"translate({inner_x:.2},0)\">{}</g>",
        inner.content
    );

    SvgBox {
        width: end_x,
        ascent: -top_y + 2.0,
        descent: inner.descent.max(bot_y),
        content,
    }
}

fn layout_script(
    base: &MathNode,
    sub: Option<&MathNode>,
    sup: Option<&MathNode>,
    size: f32,
    font: &str,
) -> SvgBox {
    if is_limit_operator(base) {
        return layout_limit_operator(base, sub, sup, size, font);
    }
    let base_box = layout_node(base, size, font);
    let sub_size = (size * 0.68).max(9.0);
    let mut width = base_box.width;
    let mut ascent = base_box.ascent;
    let mut descent = base_box.descent;
    let mut content = base_box.content;

    let mut script_w = 0.0f32;
    let sup_box = sup.map(|p| layout_node(p, sub_size, font));
    let sub_box = sub.map(|s| layout_node(s, sub_size, font));
    // Raise a tall superscript (a fraction) so its bottom stays clear of the baseline.
    let mut sup_y = sup_box.as_ref().map_or(0.0, |b| {
        (-base_box.ascent * 0.55).min(-(size * 0.22 + b.descent))
    });
    // TeX-like shift: about a quarter em below the baseline, lower only for tall bases.
    let mut sub_y = (base_box.descent - size * 0.24).max(0.0) + size * 0.24;
    if let (Some(pb), Some(sb)) = (&sup_box, &sub_box) {
        // Keep at least ~0.15em between the superscript and the subscript (TeX rule 18e).
        let gap = (sub_y - sb.ascent) - (sup_y + pb.descent);
        let need = size * 0.15 - gap;
        if need > 0.0 {
            sup_y -= need / 2.0;
            sub_y += need / 2.0;
        }
    }
    if let Some(sup_box) = sup_box {
        let _ = write!(
            content,
            "<g transform=\"translate({width:.2},{sup_y:.2})\">{}</g>",
            sup_box.content
        );
        script_w = script_w.max(sup_box.width);
        ascent = ascent.max(-sup_y + sup_box.ascent);
    }
    if let Some(sub_box) = sub_box {
        let _ = write!(
            content,
            "<g transform=\"translate({width:.2},{sub_y:.2})\">{}</g>",
            sub_box.content
        );
        script_w = script_w.max(sub_box.width);
        descent = descent.max(sub_y + sub_box.descent);
    }
    width += script_w;

    SvgBox {
        width,
        ascent,
        descent,
        content,
    }
}

fn layout_nary(
    operator: NaryOperator,
    lower: Option<&MathNode>,
    upper: Option<&MathNode>,
    body: &MathNode,
    size: f32,
    font: &str,
) -> SvgBox {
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
    let is_integral = matches!(
        operator,
        NaryOperator::Integral
            | NaryOperator::DoubleIntegral
            | NaryOperator::TripleIntegral
            | NaryOperator::ContourIntegral
            | NaryOperator::SurfaceIntegral
    );
    let op_box = if is_integral {
        layout_integral_glyph(sym, size)
    } else {
        layout_text_box(sym, size * 1.45, false, false, font)
    };
    let sub_size = (size * 0.66).max(9.0);
    let mut total_w = op_box.width;
    let mut ascent = op_box.ascent;
    let mut descent = op_box.descent;
    let mut content = op_box.content;

    if is_integral {
        // Integrals take their limits at the side (upper right, lower tucked under the slant).
        let mut side_w = 0.0f32;
        if let Some(u) = upper {
            let ub = layout_node(u, sub_size, font);
            // Clear of the sign's upper hook, which overhangs its advance width.
            let ux = op_box.width + size * 0.12;
            let uy = -op_box.ascent + ub.ascent * 0.7;
            let _ = write!(
                content,
                "<g transform=\"translate({ux:.2},{uy:.2})\">{}</g>",
                ub.content
            );
            ascent = ascent.max(-uy + ub.ascent);
            side_w = side_w.max(ux + ub.width);
        }
        if let Some(l) = lower {
            let lb = layout_node(l, sub_size, font);
            let lx = (op_box.width - size * 0.3).max(0.0);
            let ly = op_box.descent + lb.ascent * 0.45;
            let _ = write!(
                content,
                "<g transform=\"translate({lx:.2},{ly:.2})\">{}</g>",
                lb.content
            );
            descent = descent.max(ly + lb.descent);
            side_w = side_w.max(lx + lb.width);
        }
        total_w = total_w.max(side_w);
    } else if let Some(u) = upper {
        let ub = layout_node(u, sub_size, font);
        let ux = (op_box.width - ub.width).max(0.0) / 2.0;
        let uy = -(op_box.ascent + ub.descent + 2.0);
        let _ = write!(
            content,
            "<g transform=\"translate({ux:.2},{uy:.2})\">{}</g>",
            ub.content
        );
        ascent = ascent.max(-uy + ub.ascent);
        total_w = total_w.max(ub.width);
    }
    if let Some(l) = lower.filter(|_| !is_integral) {
        let lb = layout_node(l, sub_size, font);
        let lx = (op_box.width - lb.width).max(0.0) / 2.0;
        let ly = op_box.descent + lb.ascent + 2.0;
        let _ = write!(
            content,
            "<g transform=\"translate({lx:.2},{ly:.2})\">{}</g>",
            lb.content
        );
        descent = descent.max(ly + lb.descent);
        total_w = total_w.max(lb.width);
    }

    if !matches!(body, MathNode::Row(items) if items.is_empty()) {
        let bx = total_w + size * 0.2;
        let bb = layout_node(body, size, font);
        let _ = write!(
            content,
            "<g transform=\"translate({bx:.2},0)\">{}</g>",
            bb.content
        );
        total_w = bx + bb.width;
        ascent = ascent.max(bb.ascent);
        descent = descent.max(bb.descent);
    }

    SvgBox {
        width: total_w,
        ascent,
        descent,
        content,
    }
}

/// A display-size integral sign. Text fonts such as Times New Roman draw `∫` at letter height,
/// so it is always set in the bundled STIX Two Math and centred on the math axis.
fn layout_integral_glyph(sym: &str, size: f32) -> SvgBox {
    let glyph_size = size * 1.9;
    let width = estimate_text_width(sym, glyph_size, MATH_FALLBACK, false, false);
    // STIX Two Math's text integral spans roughly 0.78 em above to 0.28 em below its baseline.
    let half = glyph_size * 0.53;
    let baseline = math_axis(size) + half - glyph_size * 0.28;
    let content = format!(
        "<text x=\"0\" y=\"{baseline:.2}\" stroke=\"none\" font-family=\"{family}\" font-size=\"{glyph_size:.2}\">{sym}</text>",
        family = escape_xml(MATH_FALLBACK),
    );
    SvgBox {
        width,
        ascent: half - math_axis(size),
        descent: half + math_axis(size),
        content,
    }
}

/// `aligned`/`align` parse to a plain matrix; every column after the first starting with a
/// relation (`x &= 2`) marks a TeX alignment: right/left column pairs with no gap.
fn is_alignment_grid(rows: &[Vec<MathNode>]) -> bool {
    let starts_with_relation = |cell: &MathNode| {
        let first = match cell {
            MathNode::Row(items) => items.first(),
            other => Some(other),
        };
        matches!(first, Some(MathNode::Operator(op)) if matches!(
            op.as_str(),
            "=" | "<" | ">" | "≤" | "≥" | "≠" | "≈" | "≡" | "∼" | "≃" | "≅" | "∝" | "→" | "⇒" | "⇔" | "↔"
        ))
    };
    rows.iter().any(|r| r.len() > 1)
        && rows
            .iter()
            .all(|r| r.iter().skip(1).step_by(2).all(starts_with_relation))
}

fn layout_matrix(kind: MatrixKind, rows: &[Vec<MathNode>], size: f32, font: &str) -> SvgBox {
    let table = if kind == MatrixKind::Plain && is_alignment_grid(rows) {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        let aligns: Vec<ColumnAlign> = (0..cols)
            .map(|c| if c % 2 == 0 { ColumnAlign::Right } else { ColumnAlign::Left })
            .collect();
        layout_grid(rows, &aligns, 0.06, size, font)
    } else {
        layout_grid(rows, &[], 0.55, size, font)
    };
    let (l, r) = match kind {
        MatrixKind::Plain => (DelimiterKind::Empty, DelimiterKind::Empty),
        MatrixKind::Parentheses => (DelimiterKind::ParenOpen, DelimiterKind::ParenClose),
        MatrixKind::Brackets => (DelimiterKind::BracketOpen, DelimiterKind::BracketClose),
        MatrixKind::Braces => (DelimiterKind::BraceOpen, DelimiterKind::BraceClose),
        MatrixKind::VerticalBars => (DelimiterKind::Pipe, DelimiterKind::Pipe),
        MatrixKind::DoubleVerticalBars => {
            (DelimiterKind::DoublePipe, DelimiterKind::DoublePipe)
        }
        MatrixKind::Cases => (DelimiterKind::BraceOpen, DelimiterKind::Empty),
    };
    // Breathing room between the cells and the stretchy delimiters.
    let pad = if l == DelimiterKind::Empty { 0.0 } else { size * 0.22 };
    let padded = SvgBox {
        width: table.width + pad * 2.0,
        ascent: table.ascent,
        descent: table.descent,
        content: format!("<g transform=\"translate({pad:.2},0)\">{}</g>", table.content),
    };
    wrap_delims(l, r, &padded, size, font)
}

fn layout_array(
    alignments: &[ColumnAlign],
    rows: &[Vec<MathNode>],
    size: f32,
    font: &str,
) -> SvgBox {
    layout_grid(rows, alignments, 0.55, size, font)
}

fn layout_grid(
    rows: &[Vec<MathNode>],
    alignments: &[ColumnAlign],
    col_gap_em: f32,
    size: f32,
    font: &str,
) -> SvgBox {
    let cell_size = (size * 0.9).max(10.0);
    let laid: Vec<Vec<SvgBox>> = rows
        .iter()
        .map(|r| r.iter().map(|c| layout_node(c, cell_size, font)).collect())
        .collect();
    let cols = laid.iter().map(Vec::len).max().unwrap_or(0);
    let mut col_widths = vec![0.0f32; cols];
    for row in &laid {
        for (c, cell) in row.iter().enumerate() {
            col_widths[c] = col_widths[c].max(cell.width);
        }
    }

    let col_gap = size * col_gap_em;
    let row_gap = size * 0.32;
    // Each row gets its own ascent/descent so baselines line up and tall cells (fractions,
    // subscripts) never spill into the next row or outside the delimiters.
    let row_metrics: Vec<(f32, f32)> = laid
        .iter()
        .map(|r| {
            r.iter().fold((cell_size * 0.72, cell_size * 0.24), |(a, d), c| {
                (a.max(c.ascent), d.max(c.descent))
            })
        })
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let total_h: f32 = row_metrics.iter().map(|(a, d)| a + d).sum::<f32>()
        + row_gap * (laid.len().saturating_sub(1) as f32);
    #[allow(clippy::cast_precision_loss)]
    let total_w: f32 =
        col_widths.iter().sum::<f32>() + col_gap * (cols.saturating_sub(1) as f32);

    let mut content = String::new();
    let top = math_axis(size) - total_h / 2.0;
    let mut y_cursor = top;
    for (r_idx, row) in laid.iter().enumerate() {
        let (row_asc, row_desc) = row_metrics[r_idx];
        let row_h = row_asc + row_desc;
        let baseline = y_cursor + row_asc;
        let mut x_cursor = 0.0f32;
        for (c_idx, cell) in row.iter().enumerate() {
            let cw = col_widths[c_idx];
            let dx = match alignments.get(c_idx).copied().unwrap_or(ColumnAlign::Center) {
                ColumnAlign::Left => x_cursor,
                ColumnAlign::Center => x_cursor + (cw - cell.width) / 2.0,
                ColumnAlign::Right => x_cursor + (cw - cell.width),
            };
            let _ = write!(
                content,
                "<g transform=\"translate({dx:.2},{baseline:.2})\">{}</g>",
                cell.content
            );
            x_cursor += cw + col_gap;
        }
        y_cursor += row_h + row_gap;
    }

    SvgBox {
        width: total_w.max(size * 0.5),
        ascent: -top,
        descent: top + total_h,
        content,
    }
}

fn wrap_delims(
    left: DelimiterKind,
    right: DelimiterKind,
    inner: &SvgBox,
    size: f32,
    _font: &str,
) -> SvgBox {
    // Delimiters are drawn as paths that span the body exactly, instead of scaled glyphs
    // whose height and baseline never match a 3-row matrix or a nested fraction.
    let pad = size * 0.08;
    let top = (-inner.ascent - pad).min(-size * 0.78);
    let bottom = (inner.descent + pad).max(size * 0.24);
    let gap = size * 0.08;
    let mut x = 0.0f32;
    let mut content = String::new();

    if left != DelimiterKind::Empty {
        let (path, w) = delimiter_path(left, x, top, bottom, size);
        content.push_str(&path);
        x += w + gap;
    }
    let _ = write!(
        content,
        "<g transform=\"translate({x:.2},0)\">{}</g>",
        inner.content
    );
    x += inner.width;
    if right != DelimiterKind::Empty {
        x += gap;
        let (path, w) = delimiter_path(right, x, top, bottom, size);
        content.push_str(&path);
        x += w;
    }

    SvgBox {
        width: x,
        ascent: -top,
        descent: bottom,
        content,
    }
}

/// Returns `(svg_path, width)` for one stretchy delimiter spanning `top..bottom` at `x`.
fn delimiter_path(kind: DelimiterKind, x: f32, top: f32, bottom: f32, size: f32) -> (String, f32) {
    let h = bottom - top;
    let mid = f32::midpoint(top, bottom);
    let w = (size * 0.26 + h * 0.06).min(size * 0.55);
    let sw = (size * 0.06).clamp(1.2, 2.2);
    let (l, r) = (x + w * 0.15, x + w * 0.85);
    let d = match kind {
        DelimiterKind::ParenOpen => {
            format!("M {r:.2} {top:.2} Q {:.2} {mid:.2} {r:.2} {bottom:.2}", x - w * 0.35)
        }
        DelimiterKind::ParenClose => {
            format!("M {l:.2} {top:.2} Q {:.2} {mid:.2} {l:.2} {bottom:.2}", x + w * 1.35)
        }
        DelimiterKind::BracketOpen => format!(
            "M {r:.2} {top:.2} L {l:.2} {top:.2} L {l:.2} {bottom:.2} L {r:.2} {bottom:.2}"
        ),
        DelimiterKind::BracketClose => format!(
            "M {l:.2} {top:.2} L {r:.2} {top:.2} L {r:.2} {bottom:.2} L {l:.2} {bottom:.2}"
        ),
        DelimiterKind::BraceOpen | DelimiterKind::BraceClose => {
            let (tip, stem, end) = if kind == DelimiterKind::BraceOpen {
                (l, x + w * 0.5, r)
            } else {
                (r, x + w * 0.5, l)
            };
            let k = (h * 0.1).min(size * 0.3);
            format!(
                "M {end:.2} {top:.2} Q {stem:.2} {top:.2} {stem:.2} {:.2} L {stem:.2} {:.2} \
                 Q {stem:.2} {mid:.2} {tip:.2} {mid:.2} Q {stem:.2} {mid:.2} {stem:.2} {:.2} \
                 L {stem:.2} {:.2} Q {stem:.2} {bottom:.2} {end:.2} {bottom:.2}",
                top + k,
                mid - k,
                mid + k,
                bottom - k
            )
        }
        DelimiterKind::Pipe => {
            let c = x + w / 2.0;
            format!("M {c:.2} {top:.2} L {c:.2} {bottom:.2}")
        }
        DelimiterKind::DoublePipe => {
            let (c1, c2) = (x + w * 0.3, x + w * 0.7);
            format!("M {c1:.2} {top:.2} L {c1:.2} {bottom:.2} M {c2:.2} {top:.2} L {c2:.2} {bottom:.2}")
        }
        DelimiterKind::AngleOpen => {
            format!("M {r:.2} {top:.2} L {l:.2} {mid:.2} L {r:.2} {bottom:.2}")
        }
        DelimiterKind::AngleClose => {
            format!("M {l:.2} {top:.2} L {r:.2} {mid:.2} L {l:.2} {bottom:.2}")
        }
        DelimiterKind::FloorOpen => {
            format!("M {l:.2} {top:.2} L {l:.2} {bottom:.2} L {r:.2} {bottom:.2}")
        }
        DelimiterKind::FloorClose => {
            format!("M {r:.2} {top:.2} L {r:.2} {bottom:.2} L {l:.2} {bottom:.2}")
        }
        DelimiterKind::CeilOpen => {
            format!("M {r:.2} {top:.2} L {l:.2} {top:.2} L {l:.2} {bottom:.2}")
        }
        DelimiterKind::CeilClose => {
            format!("M {l:.2} {top:.2} L {r:.2} {top:.2} L {r:.2} {bottom:.2}")
        }
        DelimiterKind::Empty => return (String::new(), 0.0),
    };
    (
        format!("<path d=\"{d}\" fill=\"none\" stroke-width=\"{sw:.2}\" stroke-linejoin=\"round\"/>"),
        w,
    )
}

fn layout_accent(symbol: &str, base: &MathNode, size: f32, font: &str) -> SvgBox {
    let inner = layout_node(base, size, font);
    if symbol == "\u{0332}" {
        let y = inner.descent * 0.75;
        let content = format!(
            "{}<line x1=\"0\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke-width=\"1.4\"/>",
            inner.content, inner.width
        );
        return SvgBox {
            width: inner.width,
            ascent: inner.ascent,
            descent: (y + 3.0).max(inner.descent),
            content,
        };
    }
    if symbol == "\u{0305}" {
        let y = -inner.ascent - 2.0;
        let content = format!(
            "{}<line x1=\"0\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke-width=\"1.4\"/>",
            inner.content, inner.width
        );
        return SvgBox {
            width: inner.width,
            ascent: -y + 2.0,
            descent: inner.descent,
            content,
        };
    }
    if symbol == "⌒" {
        let y_base = -inner.ascent - 1.5;
        let y_peak = y_base - (size * 0.32).max(5.0);
        let mid_x = inner.width / 2.0;
        let content = format!(
            "{}<path d=\"M 0 {y_base:.2} Q {mid_x:.2} {y_peak:.2} {:.2} {y_base:.2}\" fill=\"none\" stroke-width=\"1.4\"/>",
            inner.content, inner.width
        );
        return SvgBox {
            width: inner.width,
            ascent: -y_peak + 2.0,
            descent: inner.descent,
            content,
        };
    }

    if symbol == "\u{0304}" {
        let y = -inner.ascent - size * 0.06;
        let inset = (inner.width * 0.1).min(size * 0.08);
        let content = format!(
            "{}<line x1=\"{inset:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke-width=\"1.3\"/>",
            inner.content,
            inner.width - inset
        );
        return SvgBox {
            width: inner.width,
            ascent: -y + 2.0,
            descent: inner.descent,
            content,
        };
    }
    if symbol == "\u{20D7}" || symbol == "\u{20D6}" {
        let width = inner.width.max(size * 0.5);
        let y = -inner.ascent - size * 0.14;
        let head = (size * 0.14).max(3.0);
        let (tip, back) = if symbol == "\u{20D7}" {
            (width, width - head)
        } else {
            (0.0, head)
        };
        let content = format!(
            "{}<path d=\"M 0 {y:.2} L {width:.2} {y:.2} M {back:.2} {:.2} L {tip:.2} {y:.2} L {back:.2} {:.2}\" fill=\"none\" stroke-width=\"1.3\"/>",
            inner.content,
            y - head * 0.7,
            y + head * 0.7
        );
        return SvgBox {
            width,
            ascent: -y + head + 2.0,
            descent: inner.descent,
            content,
        };
    }
    if symbol == "\u{0302}" {
        let width = inner.width.max(size * 0.4);
        let y_base = -inner.ascent - size * 0.04;
        let y_peak = y_base - (size * 0.22).max(4.0);
        let content = format!(
            "{}<path d=\"M 0 {y_base:.2} L {:.2} {y_peak:.2} L {width:.2} {y_base:.2}\" fill=\"none\" stroke-width=\"1.2\"/>",
            inner.content,
            width / 2.0
        );
        return SvgBox {
            width,
            ascent: -y_peak + 2.0,
            descent: inner.descent,
            content,
        };
    }

    let mark = match symbol {
        "\u{20D7}" => "→",
        "\u{20D6}" => "←",
        "\u{0302}" => "^",
        "\u{0303}" => "~",
        "\u{0307}" => "•",
        "\u{0308}" => "••",
        _ => "¯",
    };
    let mb = layout_text_box(mark, (size * 0.65).max(9.0), false, false, font);
    let mx = (inner.width - mb.width) / 2.0;
    let my = -inner.ascent - 1.0;
    let content = format!(
        "<g transform=\"translate({mx:.2},{my:.2})\">{}</g>{}",
        mb.content, inner.content
    );
    SvgBox {
        width: inner.width.max(mb.width),
        ascent: -my + mb.ascent,
        descent: inner.descent,
        content,
    }
}

fn layout_enclosure(
    kind: EnclosureKind,
    body: &MathNode,
    label: Option<&MathNode>,
    size: f32,
    font: &str,
) -> SvgBox {
    let inner = layout_node(body, size, font);
    match kind {
        EnclosureKind::Boxed => {
            let pad = 6.0;
            let w = inner.width + pad * 2.0;
            let y = -inner.ascent - pad;
            let h = inner.height() + pad * 2.0;
            let content = format!(
                "<rect x=\"0\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"none\" stroke-width=\"1.4\"/>\
                 <g transform=\"translate({pad:.2},0)\">{}</g>",
                inner.content
            );
            SvgBox {
                width: w,
                ascent: inner.ascent + pad,
                descent: inner.descent + pad,
                content,
            }
        }
        EnclosureKind::Cancel => {
            let y1 = inner.descent;
            let y2 = -inner.ascent;
            let content = format!(
                "{}<line x1=\"0\" y1=\"{y1:.2}\" x2=\"{:.2}\" y2=\"{y2:.2}\" stroke=\"#dc2626\" stroke-width=\"1.6\"/>",
                inner.content, inner.width
            );
            SvgBox {
                width: inner.width,
                ascent: inner.ascent,
                descent: inner.descent,
                content,
            }
        }
        EnclosureKind::Overbrace | EnclosureKind::Underbrace => {
            let over = kind == EnclosureKind::Overbrace;
            let bh = (size * 0.24).max(5.0);
            // `yb` touches the body, `yt` is the brace tip pointing at the label.
            let (yb, yt) = if over {
                let yb = -inner.ascent - 2.0;
                (yb, yb - bh)
            } else {
                let yb = inner.descent + 2.0;
                (yb, yb + bh)
            };
            let ym = f32::midpoint(yb, yt);
            let w = inner.width.max(size * 0.5);
            let xm = w / 2.0;
            let q = (bh * 0.8).min(w / 4.0);
            let mut ascent = if over { -yt } else { inner.ascent };
            let mut descent = if over { inner.descent } else { yt };
            let mut content = format!(
                "{}<path d=\"M 0 {yb:.2} Q 0 {ym:.2} {q:.2} {ym:.2} L {:.2} {ym:.2} Q {xm:.2} {ym:.2} {xm:.2} {yt:.2} \
                 Q {xm:.2} {ym:.2} {:.2} {ym:.2} L {:.2} {ym:.2} Q {w:.2} {ym:.2} {w:.2} {yb:.2}\" fill=\"none\" stroke-width=\"1.3\"/>",
                inner.content,
                xm - q,
                xm + q,
                w - q
            );
            if let Some(lbl) = label {
                let lb = layout_node(lbl, (size * 0.68).max(9.0), font);
                let lx = (w - lb.width) / 2.0;
                if over {
                    let ly = yt - lb.descent - 2.0;
                    let _ = write!(
                        content,
                        "<g transform=\"translate({lx:.2},{ly:.2})\">{}</g>",
                        lb.content
                    );
                    ascent = -ly + lb.ascent;
                } else {
                    let ly = yt + lb.ascent + 2.0;
                    let _ = write!(
                        content,
                        "<g transform=\"translate({lx:.2},{ly:.2})\">{}</g>",
                        lb.content
                    );
                    descent = ly + lb.descent;
                }
            }
            SvgBox {
                width: w,
                ascent,
                descent,
                content,
            }
        }
    }
}

fn layout_stacked(
    base: &MathNode,
    annotation: &MathNode,
    position: StackPosition,
    size: f32,
    font: &str,
) -> SvgBox {
    let bb = layout_node(base, size, font);
    let ab = layout_node(annotation, (size * 0.68).max(9.0), font);
    let width = bb.width.max(ab.width);
    let bx = (width - bb.width) / 2.0;
    let ax = (width - ab.width) / 2.0;
    let mut content = format!("<g transform=\"translate({bx:.2},0)\">{}</g>", bb.content);
    let (ascent, descent) = match position {
        StackPosition::Over => {
            let ay = -(bb.ascent + ab.descent + 2.0);
            let _ = write!(
                content,
                "<g transform=\"translate({ax:.2},{ay:.2})\">{}</g>",
                ab.content
            );
            (-ay + ab.ascent, bb.descent)
        }
        StackPosition::Under => {
            let ay = bb.descent + ab.ascent + 2.0;
            let _ = write!(
                content,
                "<g transform=\"translate({ax:.2},{ay:.2})\">{}</g>",
                ab.content
            );
            (bb.ascent, ay + ab.descent)
        }
    };
    SvgBox {
        width,
        ascent,
        descent,
        content,
    }
}

/// Advance width of `text`: real glyph advances from the font the rasterizer will pick,
/// falling back to the em table below for spacing characters and glyphs no font has.
fn estimate_text_width(text: &str, size: f32, font: &str, italic: bool, bold: bool) -> f32 {
    text.chars()
        .map(|ch| {
            let em = if is_tex_space(ch) {
                None
            } else {
                svg_fonts::advance_em(font, italic, bold, ch)
            };
            em.unwrap_or_else(|| char_em(ch)) * size
        })
        .sum()
}

/// Spacing characters keep their TeX widths: fonts disagree on (or lack) these advances.
const fn is_tex_space(ch: char) -> bool {
    matches!(
        ch,
        ' ' | '\u{00A0}' | '\u{200A}' | '\u{200B}' | '\u{2009}' | '\u{205F}' | '\u{2004}' | '\u{2002}' | '\u{2001}' | '\u{2003}'
    )
}

/// Approximate advance widths (em) for a serif math font such as Cambria / STIX / Georgia.
fn char_em(ch: char) -> f32 {
    match ch {
        ' ' | '\u{00A0}' => 0.25,
        // TeX spacing commands: `\,` `\:` `\;` `\quad`.
        '\u{200A}' => 0.08,
        '\u{200B}' => 0.0,
        '\u{2009}' => 0.17,
        '\u{205F}' => 0.22,
        '\u{2004}' => 0.28,
        '\u{2002}' => 0.5,
        '\u{2001}' | '\u{2003}' => 1.0,
        '\'' | '′' | '`' | '.' | ',' | ':' | ';' | '!' | '|' | 'i' | 'j' | 'l' => 0.28,
        '″' | '(' | ')' | '[' | ']' | '{' | '}' | 'f' | 't' | 'r' | 'I' | '/' => 0.36,
        'm' | 'w' => 0.78,
        'M' | 'W' => 0.9,
        'J' => 0.45,
        '0'..='9' => 0.52,
        '∫' | '∮' => 0.5,
        '∬' => 0.8,
        '∭' | '∯' => 1.05,
        '∑' | '∏' | '∐' => 0.95,
        '⋃' | '⋂' => 0.8,
        '⨁' | '⨂' => 1.05,
        '⋯' | '…' | '⋮' | '⋱' => 0.9,
        '+' | '−' | '-' | '=' | '<' | '>' | '±' | '∓' | '×' | '÷' | '≤' | '≥' | '≠' | '≈'
        | '≡' | '∼' | '≃' | '≅' | '∝' | '∈' | '∉' | '⊂' | '⊆' | '⊃' | '⊇' | '∪' | '∩' => 0.62,
        '→' | '←' | '↔' | '⇒' | '⇐' | '⇔' | '↗' | '↘' | '↖' | '↙' | '↦' | '⇌' => 0.9,
        '⟺' | '⟹' | '⟸' => 1.3,
        '·' | '°' => 0.3,
        c if c.is_ascii_uppercase() => 0.68,
        c if c.is_ascii_lowercase() => 0.5,
        c if c.is_alphabetic() => 0.55,
        _ => 0.6,
    }
}

/// Vertical position (relative to the baseline) of the math axis: fraction bars, `+`, `=`.
fn math_axis(size: f32) -> f32 {
    -size * 0.28
}

/// Lays out an operator; `spaced` adds binary/relation spacing (off for unary signs).
fn layout_operator(op: &str, size: f32, font: &str, spaced: bool) -> SvgBox {
    let glyph = match op {
        "-" => "−",
        "'" => "′",
        other => other,
    };
    if op == "\u{200B}" {
        // `\!`: a negative thin space.
        return SvgBox {
            width: -size * 0.17,
            ascent: 0.0,
            descent: 0.0,
            content: String::new(),
        };
    }
    if glyph == "△" {
        // The fallback face draws `△` taller than the capitals it prefixes; MathType sets it
        // at cap height: `△ABC`.
        return layout_text_box(glyph, size * 0.78, false, false, font);
    }
    let mut b = layout_text_box(glyph, size, false, false, font);
    if spaced && is_spaced_op(op) {
        // Script and limit sizes drop TeX's medium/thick spaces (`b^{n+1}`, `\sum_{i=1}`).
        // Fraction numerators and radicands (about 0.8 of the text size) keep full spacing:
        // `b² − 4ac` inside the quadratic formula's root.
        let pad = if op == "∖" {
            size * 0.1
        } else if size < BASE_FONT_PX * 0.72 {
            size * 0.08
        } else {
            size * 0.22
        };
        b.content = format!("<g transform=\"translate({pad:.2},0)\">{}</g>", b.content);
        b.width += pad * 2.0;
    } else if spaced && matches!(op, "," | ";") {
        b.width += size * 0.17;
    }
    b
}

/// True when the `+`/`-`/`±`/`∓` at `idx` is a sign (row start, or after another operator).
fn is_unary_sign(items: &[MathNode], idx: usize) -> bool {
    let MathNode::Operator(op) = &items[idx] else {
        return false;
    };
    if !matches!(op.as_str(), "+" | "-" | "−" | "±" | "∓") {
        return false;
    }
    match idx.checked_sub(1).map(|i| &items[i]) {
        None => true,
        Some(MathNode::Operator(prev)) => {
            !matches!(
                prev.as_str(),
                ")" | "]" | "}" | "|" | "!" | "'" | "′" | "°" | "⋯" | "…" | "⋮" | "⋱"
            )
        }
        Some(_) => false,
    }
}

fn is_space_node(node: &MathNode) -> bool {
    matches!(node, MathNode::Operator(op) | MathNode::Text { content: op, .. }
        if !op.is_empty() && op.chars().all(|c| c.is_whitespace() || c == '\u{200B}'))
}

/// Matches the editor's TeX rules (`math_render::needs_gap_between`): `\sin` is an operator
/// atom with a thin space before its argument and after an ordinary atom, but not before a
/// bracket.
fn is_function_atom(node: &MathNode) -> bool {
    match node {
        MathNode::Text {
            content,
            style: TextStyle::Normal,
        } => matches!(
            content.as_str(),
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
                | "sinh" | "cosh" | "tanh" | "ln" | "log" | "exp" | "lim" | "limsup" | "liminf"
                | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "argmax" | "argmin"
        ),
        MathNode::Script { base, .. } => is_function_atom(base),
        _ => false,
    }
}

fn function_gap(prev: &MathNode, next: &MathNode) -> bool {
    let is_op = |n: &MathNode| matches!(n, MathNode::Operator(_));
    if is_op(prev) || is_op(next) {
        return false;
    }
    if is_function_atom(prev) {
        return !matches!(next, MathNode::Delimiter { .. });
    }
    is_function_atom(next)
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

/// `\lim_{x \to 0}`, `\max_{i}`: limits are stacked under/over the operator name.
fn layout_limit_operator(
    base: &MathNode,
    sub: Option<&MathNode>,
    sup: Option<&MathNode>,
    size: f32,
    font: &str,
) -> SvgBox {
    let bb = layout_node(base, size, font);
    let lim_size = (size * 0.68).max(9.0);
    let sub_box = sub.map(|n| layout_node(n, lim_size, font));
    let sup_box = sup.map(|n| layout_node(n, lim_size, font));
    let width = bb
        .width
        .max(sub_box.as_ref().map_or(0.0, |b| b.width))
        .max(sup_box.as_ref().map_or(0.0, |b| b.width));
    let mut content = format!(
        "<g transform=\"translate({:.2},0)\">{}</g>",
        (width - bb.width) / 2.0,
        bb.content
    );
    let mut ascent = bb.ascent;
    let mut descent = bb.descent;
    if let Some(sb) = sub_box {
        let y = bb.descent + sb.ascent * 0.8;
        let _ = write!(
            content,
            "<g transform=\"translate({:.2},{y:.2})\">{}</g>",
            (width - sb.width) / 2.0,
            sb.content
        );
        descent = descent.max(y + sb.descent);
    }
    if let Some(pb) = sup_box {
        let y = -bb.ascent - pb.descent;
        let _ = write!(
            content,
            "<g transform=\"translate({:.2},{y:.2})\">{}</g>",
            (width - pb.width) / 2.0,
            pb.content
        );
        ascent = ascent.max(-y + pb.ascent);
    }
    SvgBox {
        width: width + size * 0.12,
        ascent,
        descent,
        content,
    }
}

/// Appends `b` to a horizontal run at baseline offset `dy`, growing the run's metrics.
fn push_run(run: &mut SvgBox, b: SvgBox, dy: f32) {
    let _ = write!(
        run.content,
        "<g transform=\"translate({:.2},{dy:.2})\">{}</g>",
        run.width, b.content
    );
    run.width += b.width;
    run.ascent = run.ascent.max(b.ascent - dy);
    run.descent = run.descent.max(b.descent + dy);
}

/// Minimal mhchem layout for `\ce{...}`: stoichiometric subscripts, charges, reaction
/// arrows with conditions, gas (`^`) / precipitate (`v`) marks.
/// A fixed arrow glyph (`⇌`, `↔`) with condition labels centered above and below it.
fn layout_glyph_with_labels(
    glyph: &str,
    above: &MathNode,
    below: Option<&MathNode>,
    size: f32,
    font: &str,
) -> SvgBox {
    let label_size = (size * 0.6).max(9.0);
    let arrow = layout_text_box(glyph, size, false, false, font);
    let top = layout_node(above, label_size, font);
    let bottom = below.map(|b| layout_node(b, label_size, font));
    let width = arrow
        .width
        .max(top.width)
        .max(bottom.as_ref().map_or(0.0, |b| b.width))
        + size * 0.2;
    let mut content = String::new();
    let _ = write!(
        content,
        "<g transform=\"translate({:.2},0)\">{}</g>",
        (width - arrow.width) / 2.0,
        arrow.content
    );
    let top_y = -arrow.ascent - top.descent - size * 0.02;
    let _ = write!(
        content,
        "<g transform=\"translate({:.2},{top_y:.2})\">{}</g>",
        (width - top.width) / 2.0,
        top.content
    );
    let mut ascent = arrow.ascent + top.height() + size * 0.02;
    let mut descent = arrow.descent;
    if let Some(bottom) = bottom {
        let y = arrow.descent + bottom.ascent + size * 0.02;
        let _ = write!(
            content,
            "<g transform=\"translate({:.2},{y:.2})\">{}</g>",
            (width - bottom.width) / 2.0,
            bottom.content
        );
        descent = y + bottom.descent;
    }
    ascent = ascent.max(size * 0.7);
    SvgBox {
        width,
        ascent,
        descent,
        content,
    }
}

fn layout_chemistry(expr: &str, size: f32, font: &str) -> SvgBox {
    let chars: Vec<char> = expr.chars().collect();
    let small = (size * 0.7).max(9.0);
    let sub_dy = size * 0.24;
    let sup_dy = -size * 0.4;
    let text = |t: &str, sz: f32| layout_text_box(t, sz, false, false, font);
    let minus = |t: String| t.replace('-', "−");
    let mut run = SvgBox {
        width: 0.0,
        ascent: size * 0.78,
        descent: size * 0.24,
        content: String::new(),
    };
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        let at_boundary = i == 0 || chars[i - 1].is_whitespace();
        let next_is_end = i + 1 >= chars.len() || chars[i + 1].is_whitespace();
        let rest: String = chars[i..].iter().collect();
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        // Reaction arrows, optionally with a `[condition]`.
        let arrow = [("<=>", "⇌"), ("<->", "↔"), ("->", "→"), ("<-", "←")]
            .into_iter()
            .find(|(pat, _)| rest.starts_with(pat));
        if let Some((pat, glyph)) = arrow {
            i += pat.chars().count();
            // `->[above][below]`: up to two condition brackets, on any arrow.
            let mut conds: Vec<String> = Vec::new();
            while conds.len() < 2
                && chars.get(i) == Some(&'[')
                && let Some(end) = chars[i + 1..].iter().position(|c| *c == ']')
            {
                let raw: String = chars[i + 1..i + 1 + end].iter().collect();
                conds.push(
                    raw.replace("\\text{", "")
                        .replace('}', "")
                        .replace("^\\circ", "°")
                        .replace("^{o}", "°")
                        .replace("^o", "°"),
                );
                i += end + 2;
            }
            let label = |c: &String| MathNode::Text {
                content: c.clone(),
                style: TextStyle::Normal,
            };
            let above = conds.first().map(label);
            let below = conds.get(1).map(label);
            let pad = text(" ", size);
            push_run(&mut run, pad, 0.0);
            let arrow_box = match (above, glyph) {
                (Some(a), "→" | "←") => layout_labeled_arrow(glyph, &a, below.as_ref(), size, font),
                (Some(a), _) => {
                    layout_glyph_with_labels(glyph, &a, below.as_ref(), size * 1.05, font)
                }
                (None, _) => text(glyph, size * 1.05),
            };
            push_run(&mut run, arrow_box, 0.0);
            push_run(&mut run, text(" ", size), 0.0);
            continue;
        }
        if ch == '^' && at_boundary {
            push_run(&mut run, text("↑", size), 0.0);
            i += 1;
            continue;
        }
        if ch == 'v' && at_boundary && next_is_end {
            push_run(&mut run, text("↓", size), 0.0);
            i += 1;
            continue;
        }
        if (ch == '^' || ch == '_')
            && chars.get(i + 1) == Some(&'{')
            && let Some(end) = chars[i + 2..].iter().position(|c| *c == '}')
        {
            let t: String = chars[i + 2..i + 2 + end].iter().collect();
            let dy = if ch == '^' { sup_dy } else { sub_dy };
            push_run(&mut run, text(&minus(t), small), dy);
            i += end + 3;
            continue;
        }
        if ch == '^' {
            let start = i + 1;
            let mut end = start;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end += 1;
            }
            if end < chars.len() && matches!(chars[end], '+' | '-') {
                end += 1;
            }
            if end > start {
                let t: String = chars[start..end].iter().collect();
                push_run(&mut run, text(&minus(t), small), sup_dy);
                i = end;
                continue;
            }
        }
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let after_species = prev.is_some_and(|p| p.is_ascii_alphabetic() || p == ')' || p == ']');
        if ch.is_ascii_digit() && after_species {
            let mut end = i;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end += 1;
            }
            let t: String = chars[i..end].iter().collect();
            push_run(&mut run, text(&t, small), sub_dy);
            i = end;
            continue;
        }
        if (ch == '+' || ch == '-') && prev.is_some_and(|p| p.is_ascii_alphanumeric() || p == ')') {
            push_run(&mut run, text(if ch == '-' { "−" } else { "+" }, small), sup_dy);
            i += 1;
            continue;
        }
        if ch == '+' {
            let pad = size * 0.22;
            let mut plus = text("+", size);
            plus.content = format!("<g transform=\"translate({pad:.2},0)\">{}</g>", plus.content);
            plus.width += pad * 2.0;
            push_run(&mut run, plus, 0.0);
            i += 1;
            continue;
        }
        push_run(&mut run, text(&ch.to_string(), size), 0.0);
        i += 1;
    }
    run
}

fn is_spaced_op(op: &str) -> bool {
    matches!(
        op,
        "+" | "-" | "−" | "=" | "<" | ">" | "×" | "·" | "÷" | "±" | "∓" | "≤" | "≥" | "≠" | "≈"
            | "≡" | "∼" | "≃" | "≅" | "∝" | "→" | "←" | "↔" | "⇒" | "⇐" | "⇔" | "⟺" | "⟹"
            | "⟸" | "↦" | "↗" | "↘" | "↖" | "↙" | "∈" | "∉" | "⊂" | "⊆" | "⊃" | "⊇" | "∪"
            | "∩" | "∣" | "∖" | "∽" | "∥" | "⊥" | ":"
    )
}

/// The export font is Times New Roman (the `MathType` look).
fn is_times_font(font: &str) -> bool {
    font.trim_start_matches(['\'', '"']).starts_with("Times New Roman")
}

fn is_greek(c: char) -> bool {
    ('\u{0391}'..='\u{03A9}').contains(&c)
        || ('\u{03B1}'..='\u{03C9}').contains(&c)
        || matches!(c, 'ϑ' | 'ϕ' | 'ϖ' | 'ϵ' | 'ϱ' | 'ς')
}

/// `f'`: the apostrophe the parser produces for a prime.
fn is_prime(node: &MathNode) -> bool {
    matches!(node, MathNode::Identifier(s) | MathNode::Operator(s)
        if !s.is_empty() && s.chars().all(|c| matches!(c, '\'' | '′')))
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use openmath_domain::DomainError;

    use crate::parser::parse_latex_ast;

    use super::*;

    fn svg_of(src: &str) -> Result<String, DomainError> {
        Ok(ast_to_svg(&parse_latex_ast(src)?, &ExportOptions::default()))
    }

    fn svg_times(src: &str) -> Result<String, DomainError> {
        let opts = ExportOptions {
            font_family: "Times New Roman".to_string(),
            ..ExportOptions::default()
        };
        Ok(ast_to_svg(&parse_latex_ast(src)?, &opts))
    }

    #[test]
    fn times_export_matches_mathtype_conventions() -> Result<(), DomainError> {
        // Greek upright in Times, italic in the default font.
        let greek = svg_times("\\alpha + \\Delta")?;
        assert!(!greek.contains(r#"font-style="italic">α"#), "{greek}");
        assert!(!greek.contains(r#"font-style="italic">Δ"#), "{greek}");
        assert!(svg_of("\\alpha")?.contains(r#"font-style="italic">α"#));
        // Integrals use the large STIX sign, never the letter-height text glyph.
        let int = svg_times("\\int_0^1 f(x)\\,dx")?;
        assert!(int.contains(r#"font-family="'STIX Two Math'" font-size="45.60">∫"#), "{int}");
        // `:` is spaced like `=`: the colon glyph is padded inside its box.
        let colon = svg_times("15 : 3")?;
        assert!(colon.contains(r#"<g transform="translate(5.28,0)"><text x="0" y="0" stroke="none" font-size="24.00">:</text>"#), "{colon}");
        // Chemistry arrow condition renders above the arrow, not as raw `\circ`.
        let ce = svg_times("\\ce{CaCO3 ->[t^\\circ] CaO}")?;
        assert!(ce.contains("t°") && !ce.contains("circ"), "{ce}");
        Ok(())
    }

    #[test]
    fn chemistry_is_typeset_not_dumped_as_source() -> Result<(), DomainError> {
        let svg = svg_of(r"\ce{2H2 + O2 -> 2H2O}")?;
        assert!(!svg.contains("-&gt;"), "raw mhchem arrow leaked: {svg}");
        assert!(svg.contains('→'));
        let ion = svg_of(r"\ce{SO4^2-}")?;
        assert!(!ion.contains('^'), "raw caret leaked: {ion}");
        assert!(ion.contains("2−"));
        Ok(())
    }

    #[test]
    fn minus_uses_real_minus_sign() -> Result<(), DomainError> {
        let svg = svg_of("-b - c")?;
        assert!(svg.contains('−'));
        assert!(!svg.contains(">-<"), "hyphen-minus leaked: {svg}");
        Ok(())
    }

    #[test]
    fn braces_and_delimiters_are_drawn_as_paths() -> Result<(), DomainError> {
        let brace = svg_of(r"\overbrace{a+b}^{n}")?;
        assert!(brace.contains("<path"), "overbrace not drawn: {brace}");
        let matrix = svg_of(r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \\ 5 & 6 \end{pmatrix}")?;
        assert!(matrix.contains("<path"), "stretchy parens missing: {matrix}");
        assert!(!matrix.contains(">(<"), "glyph paren still used: {matrix}");
        Ok(())
    }

    #[test]
    fn generates_valid_svg_and_png_bytes() -> Result<(), AppError> {
        let ast = parse_latex_ast("\\frac{-b \\pm \\sqrt{b^{2} - 4ac}}{2a}")
            .map_err(AppError::Domain)?;
        let opts = ExportOptions::default();
        let svg = ast_to_svg(&ast, &opts);
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("<line "));
        assert!(svg.contains("<path "));

        let png = svg_to_png_bytes(&svg, 150)?;
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        Ok(())
    }

    #[test]
    fn supports_transparent_background() -> Result<(), DomainError> {
        let ast = parse_latex_ast("\\boxed{x^2 + y^2 = r^2}")?;
        let svg = ast_to_svg(
            &ast,
            &ExportOptions {
                dpi: 300,
                transparent_bg: true,
                font_family: "Georgia".to_string(),
            },
        );
        assert!(!svg.contains("fill=\"#ffffff\""));
        assert!(svg.contains("<rect "));
        Ok(())
    }

    #[test]
    fn renders_colored_labeled_arrows_overarc_and_sfrac_in_svg() -> Result<(), DomainError> {
        let opts = ExportOptions::default();

        let colored_svg = ast_to_svg(&parse_latex_ast("\\textcolor{red}{x + 1}")?, &opts);
        assert!(colored_svg.contains("fill=\"#C50F1F\""));

        let arrow_svg = ast_to_svg(&parse_latex_ast("\\xrightarrow[t]{\\text{xt}}")?, &opts);
        assert!(arrow_svg.contains("<line "));
        assert!(arrow_svg.contains("<path "));
        assert!(arrow_svg.contains("xt"));

        let arc_svg = ast_to_svg(&parse_latex_ast("\\overarc{AB}")?, &opts);
        assert!(arc_svg.contains(" Q "));

        let sfrac_svg = ast_to_svg(&parse_latex_ast("\\sfrac{a}{b}")?, &opts);
        assert!(sfrac_svg.contains("<line "));
        Ok(())
    }

    #[test]
    fn emits_resilient_font_fallback_list() -> Result<(), DomainError> {
        let ast = parse_latex_ast("x + y")?;
        let svg = ast_to_svg(
            &ast,
            &ExportOptions {
                dpi: 300,
                transparent_bg: false,
                font_family: "STIX Two Math".to_string(),
            },
        );
        assert!(svg.contains("STIX Two Math, Georgia, 'Times New Roman', 'STIX Two Math', serif"));
        Ok(())
    }

    #[test]
    fn generates_valid_pdf_bytes_and_xref_offsets() -> Result<(), AppError> {
        let ast = parse_latex_ast("\\int_0^1 x^2\\,dx").map_err(AppError::Domain)?;
        let svg = ast_to_svg(&ast, &ExportOptions::default());
        let pdf = svg_to_pdf_bytes(&svg, 150)?;

        assert!(pdf.starts_with(b"%PDF-1.4"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Type /XObject /Subtype /Image"));
        assert!(text.contains("/ColorSpace /DeviceRGB /BitsPerComponent 8"));
        assert!(text.contains("xref"));
        assert!(text.contains("trailer"));
        assert!(text.contains("startxref"));
        assert!(text.ends_with("%%EOF\n"));

        for obj_num in 1..=5 {
            let needle = format!("{obj_num} 0 obj\n");
            let pos = pdf
                .windows(needle.len())
                .position(|w| w == needle.as_bytes())
                .ok_or_else(|| AppError::ConversionFailed("missing obj".to_string()))?;
            let expected_entry = format!("{pos:010} 00000 n ");
            assert!(
                text.contains(&expected_entry),
                "xref missing entry {expected_entry}"
            );
        }
        Ok(())
    }

    #[test]
    fn transparent_png_has_zero_alpha_background_pixels() -> Result<(), AppError> {
        let ast = parse_latex_ast("x = 1").map_err(AppError::Domain)?;
        let svg = ast_to_svg(
            &ast,
            &ExportOptions {
                dpi: 150,
                transparent_bg: true,
                font_family: "Georgia".to_string(),
            },
        );
        let png = svg_to_png_bytes(&svg, 150)?;
        let pixmap = tiny_skia::Pixmap::decode_png(&png)
            .map_err(|e| AppError::ConversionFailed(e.to_string()))?;
        let top_left = pixmap
            .pixel(0, 0)
            .ok_or_else(|| AppError::ConversionFailed("empty pixmap".to_string()))?;
        assert_eq!(top_left.alpha(), 0);
        Ok(())
    }
}
