//! Post-processing effects applied per element: Gaussian-like blur and
//! vignette. Both run on the CPU against a scratch pixmap.

use tiny_skia::{Pixmap, PremultipliedColorU8};

/// Separable box blur (3 passes ≈ Gaussian). `radius` in pixels, 0 = no-op.
pub fn blur(pixmap: &mut Pixmap, radius: f32) {
    let r = radius.round() as usize;
    if r == 0 {
        return;
    }
    let w = pixmap.width() as usize;
    let h = pixmap.height() as usize;
    let mut buf: Vec<PremultipliedColorU8> = pixmap.pixels().to_vec();
    let mut tmp = buf.clone();
    // horizontal
    box_pass(&buf, &mut tmp, w, h, r, true);
    // vertical
    box_pass(&tmp, &mut buf, w, h, r, false);
    // second smoothing round for a gaussian-like falloff
    box_pass(&buf, &mut tmp, w, h, r / 2 + 1, true);
    box_pass(&tmp, &mut buf, w, h, r / 2 + 1, false);
    for (i, px) in buf.iter().enumerate() {
        pixmap.pixels_mut()[i] = *px;
    }
}

fn box_pass(
    src: &[PremultipliedColorU8],
    dst: &mut [PremultipliedColorU8],
    w: usize,
    h: usize,
    r: usize,
    horizontal: bool,
) {
    let (line_len, line_count) = if horizontal { (w, h) } else { (h, w) };
    for line in 0..line_count {
        // sliding window sums
        let get = |i: usize| -> (u32, u32, u32, u32) {
            let idx = if horizontal {
                line * w + i
            } else {
                i * w + line
            };
            let p = src[idx];
            (
                p.red() as u32,
                p.green() as u32,
                p.blue() as u32,
                p.alpha() as u32,
            )
        };
        let clamp = |i: isize| -> usize { i.clamp(0, line_len as isize - 1) as usize };
        let mut sum = (0u32, 0u32, 0u32, 0u32);
        for k in -(r as isize)..=(r as isize) {
            let (rr, gg, bb, aa) = get(clamp(k));
            sum.0 += rr;
            sum.1 += gg;
            sum.2 += bb;
            sum.3 += aa;
        }
        let div = (2 * r + 1) as u32;
        for i in 0..line_len {
            let idx = if horizontal {
                line * w + i
            } else {
                i * w + line
            };
            dst[idx] = PremultipliedColorU8::from_rgba(
                (sum.0 / div) as u8,
                (sum.1 / div) as u8,
                (sum.2 / div) as u8,
                (sum.3 / div) as u8,
            )
            .unwrap_or(PremultipliedColorU8::TRANSPARENT);
            let (rr, gg, bb, aa) = get(clamp(i as isize - r as isize));
            sum.0 -= rr;
            sum.1 -= gg;
            sum.2 -= bb;
            sum.3 -= aa;
            let (rr, gg, bb, aa) = get(clamp(i as isize + r as isize + 1));
            sum.0 += rr;
            sum.1 += gg;
            sum.2 += bb;
            sum.3 += aa;
        }
    }
}

/// Darken edges radially. `strength` 0..=1, `radius_fraction` where falloff starts.
pub fn vignette(pixmap: &mut Pixmap, strength: f32, radius_fraction: f32) {
    let s = strength.clamp(0.0, 1.0);
    if s <= 0.0 {
        return;
    }
    let w = pixmap.width() as f32;
    let h = pixmap.height() as f32;
    let cx = w / 2.0;
    let cy = h / 2.0;
    let max_d = (cx * cx + cy * cy).sqrt();
    let start = radius_fraction.clamp(0.0, 1.0);
    let w = pixmap.width() as usize;
    for y in 0..pixmap.height() {
        for x in 0..pixmap.width() {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d = (dx * dx + dy * dy).sqrt() / max_d;
            let t = ((d - start) / (1.0 - start).max(1e-3)).clamp(0.0, 1.0);
            let f = 1.0 - s * t * t;
            let idx = y as usize * w + x as usize;
            let px = pixmap.pixels()[idx];
            let a = px.alpha();
            if a == 0 {
                continue;
            }
            // pixels are premultiplied; scale all channels equally
            let scale = |v: u8| ((v as f32) * f) as u8;
            if let Some(np) = PremultipliedColorU8::from_rgba(
                scale(px.red()),
                scale(px.green()),
                scale(px.blue()),
                a,
            ) {
                pixmap.pixels_mut()[idx] = np;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{Color, Paint, PathBuilder, Pixmap, Rect, Transform};

    fn colored_square() -> Pixmap {
        let mut p = Pixmap::new(64, 64).unwrap();
        p.fill(Color::from_rgba8(0, 0, 0, 255));
        let mut pb = PathBuilder::new();
        pb.push_rect(Rect::from_ltrb(24.0, 24.0, 40.0, 40.0).unwrap());
        let path = pb.finish().unwrap();
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(255, 0, 0, 255));
        p.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            Transform::identity(),
            None,
        );
        p
    }

    #[test]
    fn blur_softens_edges() {
        let mut p = colored_square();
        let edge_before = p.pixel(23, 32).unwrap().red();
        blur(&mut p, 3.0);
        let edge_after = p.pixel(23, 32).unwrap().red();
        assert!(edge_before < 50, "solid edge before: {edge_before}");
        assert!(
            edge_after > 15,
            "edge should bleed after blur: {edge_after}"
        );
    }

    #[test]
    fn vignette_darkens_corners_not_center() {
        let mut p = Pixmap::new(64, 64).unwrap();
        p.fill(Color::from_rgba8(255, 255, 255, 255));
        vignette(&mut p, 0.8, 0.3);
        let center = p.pixel(32, 32).unwrap().red();
        let corner = p.pixel(1, 1).unwrap().red();
        assert_eq!(center, 255);
        assert!(corner < 120, "corner should darken: {corner}");
    }

    #[test]
    fn zero_strength_is_noop() {
        let mut p = colored_square();
        let before: Vec<u8> = p.pixels().iter().map(|x| x.red()).collect();
        vignette(&mut p, 0.0, 0.5);
        blur(&mut p, 0.0);
        let after: Vec<u8> = p.pixels().iter().map(|x| x.red()).collect();
        assert_eq!(before, after);
    }
}
