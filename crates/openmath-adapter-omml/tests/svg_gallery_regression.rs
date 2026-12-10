//! Runs every case of the visual gallery (`examples/common/gallery_cases.rs`, the same list the
//! GPUI `render_gallery` example uses) through the SVG exporter, empty and filled, and checks
//! the invariants a broken layout tends to violate. Pixel layout is still reviewed by eye with
//! the `svg_gallery` example; this keeps CI from silently regressing the whole catalogue.

use openmath_adapter_omml::{ast_to_svg, parse_latex_ast, svg_to_png_bytes};
use openmath_domain::ExportOptions;

#[allow(dead_code)]
mod gallery_cases {
    include!("../examples/common/gallery_cases.rs");
}

fn all_cases() -> Vec<(String, String)> {
    gallery_cases::CASES
        .iter()
        .map(|(l, s)| ((*l).to_string(), (*s).to_string()))
        .chain(gallery_cases::filled_cases())
        .collect()
}

/// Bundled font, so the result does not depend on the machine's installed fonts.
fn stix_opts() -> ExportOptions {
    ExportOptions {
        font_family: "STIX Two Text".to_string(),
        ..ExportOptions::default()
    }
}

/// Root `width`/`height` of the exported SVG, or `NaN` when missing (fails the size check).
fn svg_size(svg: &str) -> (f32, f32) {
    let attr = |name: &str| -> f32 {
        let key = format!("{name}=\"");
        svg.find(&key)
            .map(|i| &svg[i + key.len()..])
            .and_then(|rest| rest.split_once('"'))
            .and_then(|(value, _)| value.parse().ok())
            .unwrap_or(f32::NAN)
    };
    (attr("width"), attr("height"))
}

#[test]
fn every_gallery_case_exports_a_sane_svg() {
    let opts = stix_opts();
    let mut failures = Vec::new();
    for (label, src) in all_cases() {
        let ast = match parse_latex_ast(&src) {
            Ok(ast) => ast,
            Err(e) => {
                failures.push(format!("{label}: parse error {e:?}"));
                continue;
            }
        };
        let svg = ast_to_svg(&ast, &opts);
        if svg.contains("NaN") || svg.contains("inf") {
            failures.push(format!("{label}: non-finite coordinate"));
        }
        // Text runs must hold typeset glyphs, never leaked LaTeX source (`\frac`, `\ce{...}`).
        let leaked = svg
            .split("<text")
            .skip(1)
            .filter_map(|t| t.split_once('>').map(|(_, rest)| rest))
            .filter_map(|rest| rest.split_once("</text>").map(|(txt, _)| txt))
            .find(|txt| txt.contains('\\'));
        if let Some(txt) = leaked {
            failures.push(format!("{label}: raw source in output: {txt}"));
        }
        let (w, h) = svg_size(&svg);
        if !(w > 0.0 && h > 0.0 && w < 4000.0 && h < 2000.0) {
            failures.push(format!("{label}: implausible size {w}x{h}"));
        }
    }
    assert!(failures.is_empty(), "{} failing cases:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn every_gallery_case_rasterizes() {
    let opts = stix_opts();
    for (label, src) in all_cases() {
        let ast = parse_latex_ast(&src).unwrap_or_else(|e| panic!("{label}: {e:?}"));
        let png = svg_to_png_bytes(&ast_to_svg(&ast, &opts), 96)
            .unwrap_or_else(|e| panic!("{label}: rasterize failed: {e:?}"));
        assert!(png.starts_with(b"\x89PNG"), "{label}: not a PNG");
    }
}

#[test]
fn filling_a_template_only_grows_it() {
    // A filled template must be at least as wide as the empty one: a regression where a slot's
    // content is dropped or overlaps its neighbour shows up as a filled case shrinking.
    let opts = stix_opts();
    for (label, src) in gallery_cases::CASES.iter().filter(|(l, _)| l.ends_with("-empty")) {
        let (Ok(empty), Ok(filled)) = (
            parse_latex_ast(src),
            parse_latex_ast(&gallery_cases::fill_template(src)),
        ) else {
            panic!("{label}: empty or filled template failed to parse");
        };
        let (we, _) = svg_size(&ast_to_svg(&empty, &opts));
        let (wf, _) = svg_size(&ast_to_svg(&filled, &opts));
        assert!(wf + 0.5 >= we, "{label}: filled width {wf} < empty width {we}");
    }
}
