//! Display-size large operators (∫ ∑ ∏ …) drawn from STIX Two Math's OpenType MATH variants.
//!
//! Scaling the text glyph `∫` up 2.3× also thickened its stroke 2.3×, so integrals looked
//! oversized and bold next to the canvas text. Word and TeX instead switch to the font's taller
//! display variant, which keeps the normal stroke weight; this module does the same by reading
//! the variant outline and painting it as a vector path.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use gpui_kit::{AnyElement, Hsla, IntoElement as _, PathBuilder, Styled as _, canvas, point, px};

/// One outline command in font design units (y grows upward).
#[derive(Clone, Copy)]
enum Cmd {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Default)]
struct Collector(Vec<Cmd>);

impl ttf_parser::OutlineBuilder for Collector {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(Cmd::Move(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(Cmd::Line(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.push(Cmd::Quad(x1, y1, x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.push(Cmd::Cubic(x1, y1, x2, y2, x, y));
    }
    fn close(&mut self) {
        self.0.push(Cmd::Close);
    }
}

/// Outline and metrics of a display-size operator variant, in font design units.
#[derive(Clone)]
pub(crate) struct DisplayGlyph {
    commands: std::sync::Arc<Vec<Cmd>>,
    upem: f32,
    /// Left edge of the ink; the slanted integral's foot reaches left of the origin.
    x_min: f32,
    y_min: f32,
    y_max: f32,
    advance: f32,
    italic: f32,
}

impl DisplayGlyph {
    /// Painted height in pixels for a formula set at `font_px`.
    pub(crate) fn height_px(&self, font_px: f32) -> f32 {
        (self.y_max - self.y_min) * font_px / self.upem
    }

    /// Box width in pixels: from the leftmost ink to the advance (the slanted top may still
    /// overhang the advance on the right, which the italic correction accounts for).
    pub(crate) fn advance_px(&self, font_px: f32) -> f32 {
        (self.advance - self.x_min.min(0.0)) * font_px / self.upem
    }

    /// Italic correction in pixels: how far the top limit sits right of the bottom one.
    pub(crate) fn italic_px(&self, font_px: f32) -> f32 {
        self.italic * font_px / self.upem
    }
}

fn face() -> Option<&'static ttf_parser::Face<'static>> {
    static FACE: OnceLock<Option<ttf_parser::Face<'static>>> = OnceLock::new();
    FACE.get_or_init(|| ttf_parser::Face::parse(crate::assets::STIX_TWO_MATH_REGULAR, 0).ok())
        .as_ref()
}

fn load(ch: char) -> Option<DisplayGlyph> {
    let face = face()?;
    let math = face.tables().math?;
    let base = face.glyph_index(ch)?;
    let min_height = f32::from(math.constants?.display_operator_min_height());
    let construction = math.variants?.vertical_constructions.get(base)?;
    let variants: Vec<ttf_parser::math::GlyphVariant> = construction.variants.into_iter().collect();
    let variant = variants
        .iter()
        .find(|v| f32::from(v.advance_measurement) >= min_height)
        .or_else(|| variants.last())?;
    let glyph = variant.variant_glyph;
    let bbox = face.glyph_bounding_box(glyph)?;
    let mut collector = Collector::default();
    face.outline_glyph(glyph, &mut collector)?;
    let italic = math
        .glyph_info
        .and_then(|info| info.italic_corrections)
        .and_then(|table| table.get(glyph))
        .map_or(0.0, |value| f32::from(value.value));
    Some(DisplayGlyph {
        commands: std::sync::Arc::new(collector.0),
        upem: f32::from(face.units_per_em()),
        x_min: f32::from(bbox.x_min),
        y_min: f32::from(bbox.y_min),
        y_max: f32::from(bbox.y_max),
        advance: f32::from(face.glyph_hor_advance(glyph).unwrap_or(0)),
        italic,
    })
}

/// Display variant of `ch`, or `None` when the font has no growable variant for it.
pub(crate) fn display_glyph(ch: char) -> Option<DisplayGlyph> {
    static CACHE: OnceLock<Mutex<HashMap<char, Option<DisplayGlyph>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().ok()?;
    map.entry(ch).or_insert_with(|| load(ch)).clone()
}

/// Paints `glyph` at `font_px` in `color`; the element is the advance wide and ink tall.
pub(crate) fn render_display_glyph(glyph: &DisplayGlyph, font_px: f32, color: Hsla) -> AnyElement {
    let scale = font_px / glyph.upem;
    let width = glyph.advance_px(font_px);
    let height = glyph.height_px(font_px);
    let commands = glyph.commands.clone();
    let y_max = glyph.y_max;
    let left = glyph.x_min.min(0.0);
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let map = |x: f32, y: f32| {
                point(
                    bounds.origin.x + px((x - left) * scale),
                    bounds.origin.y + px((y_max - y) * scale),
                )
            };
            let mut builder = PathBuilder::fill();
            for cmd in commands.iter() {
                match *cmd {
                    Cmd::Move(x, y) => builder.move_to(map(x, y)),
                    Cmd::Line(x, y) => builder.line_to(map(x, y)),
                    Cmd::Quad(x1, y1, x, y) => builder.curve_to(map(x, y), map(x1, y1)),
                    Cmd::Cubic(x1, y1, x2, y2, x, y) => {
                        builder.cubic_bezier_to(map(x, y), map(x1, y1), map(x2, y2));
                    }
                    Cmd::Close => builder.close(),
                }
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(width))
    .h(px(height))
    .flex_shrink_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::display_glyph;

    #[test]
    fn integral_and_sum_have_display_variants_taller_than_text_size() {
        for ch in ['∫', '∑', '∏', '∮'] {
            let Some(glyph) = display_glyph(ch) else {
                panic!("no display variant for {ch}");
            };
            // A display operator is well over one em tall at a 10px font.
            assert!(glyph.height_px(10.0) > 12.0, "{ch} too short");
        }
    }
}
