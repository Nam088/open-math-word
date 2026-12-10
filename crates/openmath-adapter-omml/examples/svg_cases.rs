//! Renders ad hoc LaTeX cases through the SVG / PNG export path, one full-width row each.
//!
//! Usage: `svg_cases <out_pattern> <rows_per_page> <latex>...` where `out_pattern` contains
//! `{n}` for the page number. Used by `scripts/render-latex.sh --svg` to compare the export
//! renderer (what lands in Word as SVG/PNG) with the editor's 2D renderer.

use openmath_adapter_omml::{ast_to_svg, parse_latex_ast, svg_to_png_bytes};
use openmath_domain::ExportOptions;

const PAGE_W: f32 = 1440.0;
const ROW_H: f32 = 118.0;
const LABEL_H: f32 = 16.0;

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
    let pattern = args.next().ok_or("missing output pattern")?;
    let rows: usize = args.next().and_then(|r| r.parse().ok()).unwrap_or(6).max(1);
    let cases: Vec<String> = args.collect();
    let opts = ExportOptions::default();

    for (page_idx, page) in cases.chunks(rows).enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let h = ROW_H * page.len() as f32;
        let mut out = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{PAGE_W}\" height=\"{h}\" viewBox=\"0 0 {PAGE_W} {h}\">\
             <rect width=\"{PAGE_W}\" height=\"{h}\" fill=\"#ffffff\"/>"
        );
        for (i, src) in page.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let y = i as f32 * ROW_H;
            let number = page_idx * rows + i + 1;
            out.push_str(&format!(
                "<rect x=\"0\" y=\"{y}\" width=\"{PAGE_W}\" height=\"{ROW_H}\" fill=\"none\" stroke=\"#d4d4d8\"/>\
                 <text x=\"4\" y=\"{}\" font-family=\"Menlo, monospace\" font-size=\"9\" fill=\"#71717a\">{number}  {}</text>",
                y + 11.0,
                escape(src)
            ));
            let cell = parse_latex_ast(src)
                .ok()
                .and_then(|ast| unwrap_svg(&ast_to_svg(&ast, &opts)));
            let Some((sw, sh, inner)) = cell else {
                out.push_str(&format!(
                    "<text x=\"20\" y=\"{}\" font-size=\"14\" fill=\"#dc2626\">PARSE/RENDER ERROR</text>",
                    y + 60.0
                ));
                continue;
            };
            let avail_h = ROW_H - LABEL_H - 6.0;
            let scale = ((PAGE_W - 20.0) / sw).min(avail_h / sh).min(1.6);
            let ox = (PAGE_W - sw * scale) / 2.0;
            let oy = y + LABEL_H + (avail_h - sh * scale) / 2.0;
            out.push_str(&format!(
                "<g transform=\"translate({ox:.2},{oy:.2}) scale({scale:.3})\">{inner}</g>"
            ));
        }
        out.push_str("</svg>");
        let path = pattern.replace("{n}", &(page_idx + 1).to_string());
        std::fs::write(&path, svg_to_png_bytes(&out, 144)?)?;
        println!("{path}");
    }
    Ok(())
}
