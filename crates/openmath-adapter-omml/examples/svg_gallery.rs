//! Visual regression gallery for the SVG / PNG export renderer.
//!
//! Usage: `cargo run -p openmath-adapter-omml --example svg_gallery -- <out_dir> [filled] [font family]`
//! Writes one PNG per page (same cases as the GPUI `render_gallery` example).

use openmath_adapter_omml::{ast_to_svg, parse_latex_ast, svg_to_png_bytes};
use openmath_domain::ExportOptions;

mod common;
use common::gallery_cases::{CASES, PER_PAGE, filled_cases};

const COLS: usize = 5;
const CELL_W: f32 = 288.0;
const CELL_H: f32 = 150.0;
const LABEL_H: f32 = 18.0;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Strips the outer `<svg ...>` wrapper and returns `(width, height, inner_markup)`.
fn unwrap_svg(svg: &str) -> Option<(f32, f32, String)> {
    let attr = |name: &str| -> Option<f32> {
        let key = format!("{name}=\"");
        let start = svg.find(&key)? + key.len();
        let end = start + svg[start..].find('"')?;
        svg[start..end].parse().ok()
    };
    let body_start = svg.find('>')? + 1;
    let body_end = svg.rfind("</svg>")?;
    Some((attr("width")?, attr("height")?, svg[body_start..body_end].to_string()))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out_dir = args.next().unwrap_or_else(|| "target/svg-gallery".to_string());
    let mut opts = ExportOptions::default();
    let mut filled = false;
    for arg in args {
        if arg == "filled" {
            filled = true;
        } else {
            opts.font_family = arg;
        }
    }
    let all: Vec<(String, String)> = if filled {
        filled_cases()
    } else {
        CASES
            .iter()
            .map(|(l, s)| ((*l).to_string(), (*s).to_string()))
            .collect()
    };
    let prefix = if filled { "svg-filled" } else { "svg" };
    std::fs::create_dir_all(&out_dir)?;

    for (page_idx, page) in all.chunks(PER_PAGE).enumerate() {
        let rows = page.len().div_ceil(COLS);
        #[allow(clippy::cast_precision_loss)]
        let (w, h) = (CELL_W * COLS as f32, CELL_H * rows as f32);
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\
             <rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>"
        );
        for (i, (label, src)) in page.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let (x, y) = ((i % COLS) as f32 * CELL_W, (i / COLS) as f32 * CELL_H);
            out.push_str(&format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"{CELL_W}\" height=\"{CELL_H}\" fill=\"none\" stroke=\"#d4d4d8\"/>\
                 <text x=\"{}\" y=\"{}\" font-family=\"Menlo, monospace\" font-size=\"9\" fill=\"#71717a\">{} {}</text>",
                x + 4.0,
                y + 12.0,
                escape(label),
                escape(&clip_label(src, label))
            ));
            let cell = match parse_latex_ast(src) {
                Ok(ast) => unwrap_svg(&ast_to_svg(&ast, &opts)),
                Err(_) => None,
            };
            let Some((sw, sh, inner)) = cell else {
                out.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"12\" fill=\"#dc2626\">PARSE/RENDER ERROR</text>",
                    x + 8.0,
                    y + 60.0
                ));
                continue;
            };
            let avail_h = CELL_H - LABEL_H - 4.0;
            let scale = (CELL_W - 8.0) / sw;
            let scale = scale.min(avail_h / sh).min(1.0);
            let ox = x + (CELL_W - sw * scale) / 2.0;
            let oy = y + LABEL_H + (avail_h - sh * scale) / 2.0;
            out.push_str(&format!(
                "<g transform=\"translate({ox:.2},{oy:.2}) scale({scale:.3})\">{inner}</g>"
            ));
        }
        out.push_str("</svg>");
        let png = svg_to_png_bytes(&out, 192)?;
        let path = format!("{out_dir}/{prefix}-page{}.png", page_idx + 1);
        std::fs::write(&path, png)?;
        println!("saved {path}");
    }
    Ok(())
}

/// Keeps the cell caption inside its cell (about 0.55em per monospace char at 9px).
fn clip_label(src: &str, label: &str) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let max_chars = (CELL_W / 5.4) as usize;
    let budget = max_chars.saturating_sub(label.chars().count() + 1);
    if src.chars().count() <= budget {
        return src.to_string();
    }
    let mut out: String = src.chars().take(budget.saturating_sub(1)).collect();
    out.push('…');
    out
}
