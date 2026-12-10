//! Visual regression gallery for the 2D math renderer.
//!
//! Usage: `cargo run -p openmath-ui-gpui --example render_gallery -- <page>`

include!("../../openmath-adapter-omml/examples/common/gallery_cases.rs");

fn main() {
    // Usage: `render_gallery <page>` or `render_gallery filled <page>` (templates filled in).
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let filled = args.first().is_some_and(|a| a == "filled");
    if filled {
        args.remove(0);
    }
    // `OPENMATH_GALLERY_CASES="label=latex;;label2=latex2"` renders ad hoc cases (bug repros).
    let custom: Option<Vec<(String, String)>> =
        std::env::var("OPENMATH_GALLERY_CASES").ok().map(|v| {
            v.split(";;")
                .filter_map(|c| c.split_once('='))
                .map(|(l, s)| (l.trim().to_string(), s.trim().to_string()))
                .collect()
        });
    let all: Vec<(String, String)> = if let Some(custom) = custom {
        custom
    } else if filled {
        filled_cases()
    } else {
        CASES
            .iter()
            .map(|(l, s)| ((*l).to_string(), (*s).to_string()))
            .collect()
    };
    let page: usize = args
        .first()
        .and_then(|a| a.parse().ok())
        .unwrap_or(1)
        .max(1);
    let total_pages = all.len().div_ceil(PER_PAGE);
    let page = page.min(total_pages);
    // Batch mode pages by itself, so it gets every case.
    let batch = std::env::var("OPENMATH_GALLERY_ROWS").is_ok();
    let cases = all
        .into_iter()
        .skip(if batch { 0 } else { (page - 1) * PER_PAGE })
        .take(if batch { usize::MAX } else { PER_PAGE })
        .collect();
    let kind = if filled {
        "filled templates"
    } else {
        "2D render gallery"
    };
    // `OPENMATH_GALLERY_COLUMNS=1` gives each case a full row (long single-line repros).
    let columns = std::env::var("OPENMATH_GALLERY_COLUMNS")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(5);
    openmath_ui_gpui::run_render_gallery(
        format!("{kind}, page {page}/{total_pages}"),
        cases,
        columns,
    );
}
