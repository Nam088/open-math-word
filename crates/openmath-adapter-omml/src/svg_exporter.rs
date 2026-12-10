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

/// Renders a [`MathNode`] AST into a standalone, crisp `SVG` document.
#[must_use]
pub fn ast_to_svg(node: &MathNode, opts: &ExportOptions) -> String {
    let font = if opts.font_family.trim().is_empty() {
        "Georgia, Times New Roman, serif"
    } else {
        opts.font_family.as_str()
    };

    let layout = layout_node(node, BASE_FONT_PX, font);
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
        esc_font = escape_xml(font),
        body = layout.content,
    )
}

/// Rasterizes an `SVG` string into `PNG` bytes scaled to `opts_dpi` (clamped 72..600).
pub fn svg_to_png_bytes(svg: &str, dpi: u32) -> Result<Vec<u8>, AppError> {
    let clamped_dpi = dpi.clamp(72, 600);
    #[allow(clippy::cast_precision_loss)]
    let scale = (clamped_dpi as f32 / 96.0).clamp(1.0, 6.25);

    let mut usvg_opts = usvg::Options::default();
    usvg_opts.fontdb_mut().load_system_fonts();

    let tree = usvg::Tree::from_str(svg, &usvg_opts)
        .map_err(|e| AppError::ConversionFailed(format!("Không thể phân tích SVG: {e}")))?;

    let size = tree.size();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px_w = ((size.width() * scale).ceil() as u32).max(1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px_h = ((size.height() * scale).ceil() as u32).max(1);

    let mut pixmap = tiny_skia::Pixmap::new(px_w, px_h).ok_or_else(|| {
        AppError::ConversionFailed("Không thể cấp phát bộ nhớ ảnh PNG".to_string())
    })?;

    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    pixmap
        .encode_png()
        .map_err(|e| AppError::ConversionFailed(format!("Không thể mã hóa PNG: {e}")))
}

fn layout_node(node: &MathNode, size: f32, font: &str) -> SvgBox {
    match node {
        MathNode::Row(items) => layout_row(items, size, font),
        MathNode::Identifier(s) => {
            layout_text_box(if s == "\\mathbb{}" { "" } else { s }, size, true, false, font)
        }
        MathNode::Number(n) => layout_text_box(n, size, false, false, font),
        MathNode::Operator(op) => {
            let pad = if is_spaced_op(op) { size * 0.25 } else { 0.0 };
            let mut b = layout_text_box(op, size, false, false, font);
            if pad > 0.0 {
                b.content = format!(
                    "<g transform=\"translate({pad:.2},0)\">{}</g>",
                    b.content
                );
                b.width += pad * 2.0;
            }
            b
        }
        MathNode::Text { content, style } => layout_text_box(
            content,
            size * 0.94,
            matches!(style, TextStyle::Italic | TextStyle::BoldItalic),
            matches!(style, TextStyle::Bold | TextStyle::BoldItalic),
            font,
        ),
        MathNode::Chemistry(expr) => layout_text_box(expr, size * 0.95, false, false, font),
        MathNode::Fraction {
            numerator,
            denominator,
            show_bar,
        } => layout_fraction(numerator, denominator, *show_bar, size, font),
        MathNode::BevelledFraction {
            numerator,
            denominator,
        } => layout_bevelled_fraction(numerator, denominator, size, font),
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
        let child = layout_node(item, size, font);
        if idx > 0 {
            x += size * 0.06;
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

fn layout_text_box(text: &str, size: f32, italic: bool, bold: bool, _font: &str) -> SvgBox {
    let width = estimate_text_width(text, size).max(size * 0.25);
    let style_attr = if italic { " font-style=\"italic\"" } else { "" };
    let weight_attr = if bold { " font-weight=\"bold\"" } else { "" };
    let content = format!(
        "<text x=\"0\" y=\"0\" stroke=\"none\" font-size=\"{size:.2}\"{style_attr}{weight_attr}>{}</text>",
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

    if let Some(deg) = index {
        let idx_box = layout_node(deg, (size * 0.58).max(9.0), font);
        let deg_y = -inner.ascent * 0.55;
        let _ = write!(
            content,
            "<g transform=\"translate(0,{deg_y:.2})\">{}</g>",
            idx_box.content
        );
        prefix_w = idx_box.width + 2.0;
    }

    let hook_w = size * 0.55;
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
    let base_box = layout_node(base, size, font);
    let sub_size = (size * 0.68).max(9.0);
    let mut width = base_box.width;
    let mut ascent = base_box.ascent;
    let mut descent = base_box.descent;
    let mut content = base_box.content;

    let mut script_w = 0.0f32;
    if let Some(p) = sup {
        let sup_box = layout_node(p, sub_size, font);
        let sup_y = -base_box.ascent * 0.55;
        let _ = write!(
            content,
            "<g transform=\"translate({width:.2},{sup_y:.2})\">{}</g>",
            sup_box.content
        );
        script_w = script_w.max(sup_box.width);
        ascent = ascent.max(-sup_y + sup_box.ascent);
    }
    if let Some(s) = sub {
        let sub_box = layout_node(s, sub_size, font);
        let sub_y = base_box.descent + sub_box.ascent * 0.45;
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
    let op_box = layout_text_box(sym, size * 1.45, false, false, font);
    let sub_size = (size * 0.66).max(9.0);
    let mut total_w = op_box.width;
    let mut ascent = op_box.ascent;
    let mut descent = op_box.descent;
    let mut content = op_box.content;

    if let Some(u) = upper {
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
    if let Some(l) = lower {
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

fn layout_matrix(kind: MatrixKind, rows: &[Vec<MathNode>], size: f32, font: &str) -> SvgBox {
    let table = layout_grid(rows, &[], size, font);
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
    wrap_delims(l, r, &table, size, font)
}

fn layout_array(
    alignments: &[ColumnAlign],
    rows: &[Vec<MathNode>],
    size: f32,
    font: &str,
) -> SvgBox {
    layout_grid(rows, alignments, size, font)
}

fn layout_grid(
    rows: &[Vec<MathNode>],
    alignments: &[ColumnAlign],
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

    let col_gap = size * 0.55;
    let row_gap = size * 0.32;
    let total_row_h: Vec<f32> = laid
        .iter()
        .map(|r| r.iter().map(SvgBox::height).fold(cell_size, f32::max))
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let total_h: f32 =
        total_row_h.iter().sum::<f32>() + row_gap * (laid.len().saturating_sub(1) as f32);
    #[allow(clippy::cast_precision_loss)]
    let total_w: f32 =
        col_widths.iter().sum::<f32>() + col_gap * (cols.saturating_sub(1) as f32);

    let mut content = String::new();
    let mut y_cursor = -total_h / 2.0;
    for (r_idx, row) in laid.iter().enumerate() {
        let row_h = total_row_h[r_idx];
        let baseline = y_cursor + row_h * 0.65;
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
        ascent: total_h / 2.0 + size * 0.25,
        descent: total_h / 2.0 - size * 0.15,
        content,
    }
}

fn wrap_delims(
    left: DelimiterKind,
    right: DelimiterKind,
    inner: &SvgBox,
    size: f32,
    font: &str,
) -> SvgBox {
    let mut x = 0.0f32;
    let mut content = String::new();
    let mut ascent = inner.ascent;
    let mut descent = inner.descent;
    let scale = (inner.height() / size).clamp(1.0, 3.0);

    if left != DelimiterKind::Empty {
        let lb = layout_text_box(left.as_str(), size * scale, false, false, font);
        content.push_str(&lb.content);
        x += lb.width + 2.0;
        ascent = ascent.max(lb.ascent);
        descent = descent.max(lb.descent);
    }
    let _ = write!(
        content,
        "<g transform=\"translate({x:.2},0)\">{}</g>",
        inner.content
    );
    x += inner.width;
    if right != DelimiterKind::Empty {
        x += 2.0;
        let rb = layout_text_box(right.as_str(), size * scale, false, false, font);
        let _ = write!(
            content,
            "<g transform=\"translate({x:.2},0)\">{}</g>",
            rb.content
        );
        x += rb.width;
        ascent = ascent.max(rb.ascent);
        descent = descent.max(rb.descent);
    }

    SvgBox {
        width: x,
        ascent,
        descent,
        content,
    }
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
            let mut ascent = inner.ascent;
            let mut descent = inner.descent;
            let mut content = inner.content;
            if let Some(lbl) = label {
                let lb = layout_node(lbl, (size * 0.68).max(9.0), font);
                let lx = (inner.width - lb.width) / 2.0;
                if kind == EnclosureKind::Overbrace {
                    let ly = -inner.ascent - lb.descent - 6.0;
                    let _ = write!(
                        content,
                        "<g transform=\"translate({lx:.2},{ly:.2})\">{}</g>",
                        lb.content
                    );
                    ascent = -ly + lb.ascent;
                } else {
                    let ly = inner.descent + lb.ascent + 6.0;
                    let _ = write!(
                        content,
                        "<g transform=\"translate({lx:.2},{ly:.2})\">{}</g>",
                        lb.content
                    );
                    descent = ly + lb.descent;
                }
            }
            SvgBox {
                width: inner.width,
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

fn estimate_text_width(text: &str, size: f32) -> f32 {
    let mut w = 0.0f32;
    for ch in text.chars() {
        w += match ch {
            'i' | 'l' | '!' | '.' | ',' | ':' | ';' | '|' => size * 0.34,
            'm' | 'w' | 'M' | 'W' | '∑' | '∏' | '∬' | '∭' => size * 0.88,
            c if c.is_ascii_uppercase() => size * 0.66,
            _ => size * 0.56,
        };
    }
    w
}

fn is_spaced_op(op: &str) -> bool {
    matches!(
        op,
        "+" | "-" | "=" | "<" | ">" | "×" | "·" | "÷" | "±" | "≤" | "≥" | "≠" | "≈" | "→" | "⇒"
            | "⇔" | "∈"
    )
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
}
