//! Font database shared by SVG layout (glyph advance widths) and PNG rasterization, so the
//! widths the layout computes are the widths the rasterizer actually draws.
//!
//! STIX Two (SIL Open Font License, see `openmath-ui-gpui/assets/fonts/OFL.txt`) is bundled so
//! math symbols measure and render the same on every machine, even without system math fonts.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use resvg::usvg::fontdb::{Database, Family, ID, Query, Stretch, Style, Weight};

const BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../../openmath-ui-gpui/assets/fonts/STIXTwoMath-Regular.otf"),
    include_bytes!("../../openmath-ui-gpui/assets/fonts/STIXTwoText-Regular.otf"),
    include_bytes!("../../openmath-ui-gpui/assets/fonts/STIXTwoText-Italic.otf"),
    include_bytes!("../../openmath-ui-gpui/assets/fonts/STIXTwoText-Bold.otf"),
];

/// Family tried for any glyph the requested font lacks (`∑`, `∮`, `⟹`...).
const MATH_FAMILY: &str = "STIX Two Math";

/// System fonts plus the bundled STIX faces, loaded once per process.
pub fn database() -> Arc<Database> {
    static DB: OnceLock<Arc<Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = Database::new();
        // Bundled faces go first: usvg falls back to the first face in the database that has a
        // missing glyph, so this makes that fallback STIX Two Math, the face `advance_em` measures.
        for data in BUNDLED_FONTS {
            db.load_font_data(data.to_vec());
        }
        db.load_system_fonts();
        Arc::new(db)
    })
    .clone()
}

#[derive(Default)]
struct MetricsCache {
    faces: HashMap<(String, bool, bool), Option<ID>>,
    advances: HashMap<(ID, char), Option<f32>>,
}

/// Advance width of `ch` in em for the CSS family list `font`, or `None` when neither that
/// font nor the math fallback has the glyph.
pub fn advance_em(font: &str, italic: bool, bold: bool, ch: char) -> Option<f32> {
    static CACHE: OnceLock<Mutex<MetricsCache>> = OnceLock::new();
    let db = database();
    let mut cache = CACHE
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    let primary = *cache
        .faces
        .entry((font.to_string(), italic, bold))
        .or_insert_with(|| resolve_face(&db, font, italic, bold));
    let math = *cache
        .faces
        .entry((MATH_FAMILY.to_string(), false, false))
        .or_insert_with(|| resolve_face(&db, MATH_FAMILY, false, false));

    for id in [primary, math].into_iter().flatten() {
        let advance = *cache
            .advances
            .entry((id, ch))
            .or_insert_with(|| glyph_advance_em(&db, id, ch));
        if advance.is_some() {
            return advance;
        }
    }
    None
}

/// Picks the face the way `usvg` resolves a `font-family` list: first family present wins.
fn resolve_face(db: &Database, font: &str, italic: bool, bold: bool) -> Option<ID> {
    let names: Vec<String> = font
        .split(',')
        .map(|f| f.trim().trim_matches(|c| c == '\'' || c == '"').to_string())
        .filter(|f| !f.is_empty())
        .collect();
    let families: Vec<Family<'_>> = names
        .iter()
        .map(|name| match name.as_str() {
            "serif" => Family::Serif,
            "sans-serif" => Family::SansSerif,
            "monospace" => Family::Monospace,
            "cursive" => Family::Cursive,
            "fantasy" => Family::Fantasy,
            other => Family::Name(other),
        })
        .collect();
    db.query(&Query {
        families: &families,
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        stretch: Stretch::Normal,
        style: if italic { Style::Italic } else { Style::Normal },
    })
}

fn glyph_advance_em(db: &Database, id: ID, ch: char) -> Option<f32> {
    db.with_face_data(id, |data, index| {
        let face = ttf_parser::Face::parse(data, index).ok()?;
        let glyph = face.glyph_index(ch)?;
        let advance = face.glyph_hor_advance(glyph)?;
        Some(f32::from(advance) / f32::from(face.units_per_em()))
    })
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::advance_em;

    #[test]
    fn bundled_stix_measures_real_glyph_widths() {
        let font = "'STIX Two Text', serif";
        let (Some(m), Some(i)) = (
            advance_em(font, false, false, 'm'),
            advance_em(font, false, false, 'i'),
        ) else {
            panic!("bundled STIX Two Text should cover ASCII letters");
        };
        // Real proportional metrics, not a flat per-char estimate.
        assert!(m > i * 2.0, "m={m} i={i}");
        // Math-only glyphs fall back to STIX Two Math.
        assert!(advance_em(font, false, false, '∮').is_some());
    }
}
