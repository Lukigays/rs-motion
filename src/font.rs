//! Embedded font for text elements. DejaVu Sans Bold, subset to printable
//! ASCII (19 KB). DejaVu is free software (Bitstream Vera license).

use ttf_parser::Face;

static FONT_DATA: &[u8] = include_bytes!("../assets/DejaVuSans-Bold-ASCII.ttf");

pub fn face() -> Face<'static> {
    Face::parse(FONT_DATA, 0).expect("embedded font is valid")
}

/// Advance width of `text` at `size_px`, in pixels.
pub fn text_width(face: &Face, text: &str, size_px: f32) -> f32 {
    let upem = face.units_per_em() as f32;
    let scale = size_px / upem;
    let mut w = 0.0;
    for c in text.chars() {
        let gid = face.glyph_index(c).unwrap_or_default();
        w += face.glyph_hor_advance(gid).unwrap_or(0) as f32 * scale;
    }
    w
}

/// Vertical metrics: (ascent, descent) at `size_px`, in pixels (positive down
/// for descent per convention used by the renderer).
pub fn vertical_metrics(face: &Face, size_px: f32) -> (f32, f32) {
    let upem = face.units_per_em() as f32;
    let scale = size_px / upem;
    (
        face.ascender() as f32 * scale,
        -(face.descender() as f32) * scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_loads_and_measures() {
        let f = face();
        assert!(f.units_per_em() > 0);
        assert!(text_width(&f, "RS MOTION", 96.0) > 100.0);
        let (asc, desc) = vertical_metrics(&f, 96.0);
        assert!(asc > 0.0 && desc >= 0.0);
    }
}
