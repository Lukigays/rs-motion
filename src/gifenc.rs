//! GIF sequence writer (the stand-in for the original's video encoder).

use crate::render::render_frame;
use crate::render::to_sk_color;
use crate::scene::{Color, Scene};

pub struct GifOptions {
    pub delay_ms: u32,
    pub max_frames: u32,
    /// Output scale factor (1.0 = original size). Box-filtered downscale.
    pub scale: f32,
}

impl Default for GifOptions {
    fn default() -> Self {
        Self {
            delay_ms: 40,
            max_frames: 300,
            scale: 1.0,
        }
    }
}

/// Downscale a pixmap by an integer factor using a box filter.
fn downscale(pixmap: &tiny_skia::Pixmap, scale: f32) -> (u32, u32, Vec<u8>) {
    let w = ((pixmap.width() as f32 * scale).round() as u32).max(1);
    let h = ((pixmap.height() as f32 * scale).round() as u32).max(1);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    let fx = pixmap.width() as f32 / w as f32;
    let fy = pixmap.height() as f32 / h as f32;
    for y in 0..h {
        for x in 0..w {
            let (x0, x1) = (
                (x as f32 * fx) as u32,
                (((x + 1) as f32 * fx) as u32)
                    .max((x as f32 * fx) as u32 + 1)
                    .min(pixmap.width()),
            );
            let (y0, y1) = (
                (y as f32 * fy) as u32,
                (((y + 1) as f32 * fy) as u32)
                    .max((y as f32 * fy) as u32 + 1)
                    .min(pixmap.height()),
            );
            let (mut r, mut g, mut b, mut a, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    if let Some(px) = pixmap.pixel(xx, yy) {
                        r += px.red() as u32;
                        g += px.green() as u32;
                        b += px.blue() as u32;
                        a += px.alpha() as u32;
                        n += 1;
                    }
                }
            }
            let n = n.max(1);
            out.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8, (a / n) as u8]);
        }
    }
    (w, h, out)
}

/// Render `scene` frame-by-frame and encode a looping GIF into `out`.
/// Returns the number of frames written.
pub fn render_gif(scene: &Scene, opts: &GifOptions, out: &mut Vec<u8>) -> Result<u32, String> {
    let step = opts.delay_ms.max(10) as i64;
    let total = ((scene.duration_ms + step - 1) / step).clamp(1, opts.max_frames as i64) as u32;

    let scale = opts.scale.clamp(0.05, 4.0);
    let (out_w, out_h) = (
        ((scene.width as f32 * scale).round() as u16).max(1),
        ((scene.height as f32 * scale).round() as u16).max(1),
    );
    let mut encoder = gif::Encoder::new(out, out_w, out_h, &[]).map_err(|e| e.to_string())?;
    encoder
        .set_repeat(gif::Repeat::Infinite)
        .map_err(|e| e.to_string())?;

    for i in 0..total {
        let t = i as i64 * step;
        let pixmap = render_frame(scene, t);
        let (mut rgba, fw, fh) = if (scale - 1.0).abs() < 1e-3 {
            let mut rgba = Vec::with_capacity((scene.width * scene.height * 4) as usize);
            for px in pixmap.pixels() {
                rgba.extend_from_slice(&[px.red(), px.green(), px.blue(), px.alpha()]);
            }
            (rgba, scene.width as u16, scene.height as u16)
        } else {
            let (w, h, rgba) = downscale(&pixmap, scale);
            (rgba, w as u16, h as u16)
        };
        let mut frame = gif::Frame::from_rgba_speed(fw, fh, &mut rgba, 8);
        frame.delay = (opts.delay_ms / 10).max(2) as u16;
        encoder.write_frame(&frame).map_err(|e| e.to_string())?;
    }
    Ok(total)
}

/// Render frame at `t_ms` to a PNG file.
pub fn render_png(scene: &Scene, t_ms: i64, path: &std::path::Path) -> Result<(), String> {
    let pixmap = render_frame(scene, t_ms);
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let w = std::io::BufWriter::new(file);
    let mut enc = png::Encoder::new(w, scene.width, scene.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    // tiny-skia stores premultiplied RGBA; PNG expects straight alpha.
    let mut rgba = Vec::with_capacity((scene.width * scene.height * 4) as usize);
    for px in pixmap.pixels() {
        let a = px.alpha();
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            rgba.extend_from_slice(&[px.red(), px.green(), px.blue(), 255]);
        } else {
            let f = 255.0 / a as f32;
            rgba.extend_from_slice(&[
                (px.red() as f32 * f).min(255.0) as u8,
                (px.green() as f32 * f).min(255.0) as u8,
                (px.blue() as f32 * f).min(255.0) as u8,
                a,
            ]);
        }
    }
    writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    let _ = to_sk_color(Color(0, 0, 0, 0));
    Ok(())
}
