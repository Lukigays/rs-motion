//! Rendering with tiny-skia (CPU rasterizer; the same role played by
//! `libalight-nanovg` on the original: a vector canvas the scene is drawn to).

use crate::font;
use crate::scene::{
    element_opacity, element_transform, Affine, Color, Element, ElementType, Scene, PROP_OPACITY,
};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, SpreadMode, Transform};

/// Blend modes modeled after the app's `scene.BlendingMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    #[default]
    Normal,
    Add,
    Screen,
    Multiply,
    Overlay,
    Darken,
    Lighten,
}

impl BlendMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "add" => Self::Add,
            "screen" => Self::Screen,
            "multiply" => Self::Multiply,
            "overlay" => Self::Overlay,
            "darken" => Self::Darken,
            "lighten" => Self::Lighten,
            _ => Self::Normal,
        }
    }

    #[allow(dead_code)] // used by the android feature / future exporters
    pub fn name(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Add => "add",
            Self::Screen => "screen",
            Self::Multiply => "multiply",
            Self::Overlay => "overlay",
            Self::Darken => "darken",
            Self::Lighten => "lighten",
        }
    }

    fn to_skia(self) -> tiny_skia::BlendMode {
        use tiny_skia::BlendMode as B;
        match self {
            Self::Normal => B::SourceOver,
            Self::Add => B::Plus,
            Self::Screen => B::Screen,
            Self::Multiply => B::Multiply,
            Self::Overlay => B::Overlay,
            Self::Darken => B::Darken,
            Self::Lighten => B::Lighten,
        }
    }
}

/// A two-stop linear gradient in element-local coordinates (px), angle in degrees.
#[derive(Debug, Clone, Copy)]
pub struct Gradient {
    pub from: Color,
    pub to: Color,
    pub angle_deg: f32,
}

pub fn render_frame(scene: &Scene, t_ms: i64) -> Pixmap {
    let mut pixmap = Pixmap::new(scene.width, scene.height).expect("valid pixmap size");
    pixmap.fill(to_sk_color(scene.background));
    let origin = Affine::translate(scene.width as f32 / 2.0, scene.height as f32 / 2.0);
    draw_element(&mut pixmap, &scene.root, t_ms, &origin, 1.0);
    pixmap
}

fn draw_element(
    pixmap: &mut Pixmap,
    elem: &Element,
    t_ms: i64,
    parent: &Affine,
    parent_opacity: f32,
) {
    let opacity = parent_opacity * element_opacity(elem, t_ms);
    if opacity <= 0.001 {
        return;
    }
    let transform = element_transform(elem, t_ms, parent);

    if elem.element_type.draws() {
        match elem.element_type {
            ElementType::Rectangle => draw_rect(pixmap, elem, opacity, &transform, false),
            ElementType::Ellipse => draw_ellipse(pixmap, elem, opacity, &transform),
            ElementType::Text => draw_text(pixmap, elem, t_ms, opacity, &transform),
            ElementType::Media => draw_rect(pixmap, elem, opacity, &transform, true),
            ElementType::Group => {}
        }
    }
    for child in &elem.children {
        draw_element(pixmap, child, t_ms, &transform, opacity);
    }
}

fn to_sk_paint(color: Color, blend: BlendMode) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(to_sk_color(color));
    paint.anti_alias = true;
    paint.blend_mode = blend.to_skia();
    paint
}

/// Build the paint for a shape, honoring gradient fills.
fn shape_paint(elem: &Element, opacity: f32, blend: BlendMode, t: &Affine) -> Paint<'static> {
    let mut paint = to_sk_paint(elem.fill.with_alpha_scale(opacity), blend);
    if let Some(g) = elem.gradient {
        let w = elem.width.max(1.0);
        let h = elem.height.max(1.0);
        let rad = g.angle_deg.to_radians();
        let (dx, dy) = (rad.cos() * w * 0.5, rad.sin() * h * 0.5);
        if let Some(shader) = tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(-dx, -dy),
            tiny_skia::Point::from_xy(dx, dy),
            vec![
                tiny_skia::GradientStop::new(0.0, to_sk_color(g.from.with_alpha_scale(opacity))),
                tiny_skia::GradientStop::new(1.0, to_sk_color(g.to.with_alpha_scale(opacity))),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = shader;
        }
    }
    let _ = t;
    paint
}

fn rect_path(elem: &Element) -> Option<tiny_skia::Path> {
    let w = elem.width * 0.5;
    let h = elem.height * 0.5;
    let r = elem.corner_radius.min(w).min(h).max(0.0);
    let mut pb = PathBuilder::new();
    if r > 0.5 {
        let k = 0.5523 * r;
        pb.move_to(-w + r, -h);
        pb.line_to(w - r, -h);
        pb.cubic_to(w - r + k, -h, w, -h + r - k, w, -h + r);
        pb.line_to(w, h - r);
        pb.cubic_to(w, h - r + k, w - r + k, h, w - r, h);
        pb.line_to(-w + r, h);
        pb.cubic_to(-w + r - k, h, -w, h - r + k, -w, h - r);
        pb.line_to(-w, -h + r);
        pb.cubic_to(-w, -h + r - k, -w + r - k, -h, -w + r, -h);
        pb.close();
    } else {
        pb.push_rect(Rect::from_ltrb(-w, -h, w, h)?);
    }
    pb.finish()
}

fn draw_rect(pixmap: &mut Pixmap, elem: &Element, opacity: f32, t: &Affine, media_band: bool) {
    if let Some(path) = rect_path(elem) {
        pixmap.fill_path(
            &path,
            &shape_paint(elem, opacity, elem.blend, t),
            FillRule::Winding,
            t.to_tiny_skia(),
            None,
        );
        if media_band {
            let mut inner = elem.clone();
            inner.width = elem.width * 0.6;
            inner.height = elem.height * 0.15;
            inner.fill = Color(0, 0, 0, 90);
            inner.gradient = None;
            if let Some(p) = rect_path(&inner) {
                let mut paint =
                    to_sk_paint(inner.fill.with_alpha_scale(opacity), BlendMode::Normal);
                paint.blend_mode = tiny_skia::BlendMode::SourceOver;
                pixmap.fill_path(&p, &paint, FillRule::Winding, t.to_tiny_skia(), None);
            }
        }
    }
}

fn draw_ellipse(pixmap: &mut Pixmap, elem: &Element, opacity: f32, t: &Affine) {
    let rx = elem.width * 0.5;
    let ry = elem.height * 0.5;
    let mut pb = PathBuilder::new();
    pb.push_oval(Rect::from_ltrb(-rx, -ry, rx, ry).unwrap());
    if let Some(path) = pb.finish() {
        pixmap.fill_path(
            &path,
            &shape_paint(elem, opacity, elem.blend, t),
            FillRule::Winding,
            t.to_tiny_skia(),
            None,
        );
    }
}

/// Draw text as real glyph outlines (ttf-parser), laid out with a top-down
/// y axis. Multi-line via '\n'; letter spacing honored.
fn draw_text(pixmap: &mut Pixmap, elem: &Element, t_ms: i64, opacity: f32, t: &Affine) {
    let face = font::face();
    let size = elem.font_size.max(0.1);
    let upem = face.units_per_em() as f32;
    let scale = size / upem;
    let (ascent, descent) = font::vertical_metrics(&face, size);
    let line_height = (ascent + descent) * 1.2;
    let lines: Vec<&str> = elem.text.split('\n').collect();
    let total_h = line_height * (lines.len().saturating_sub(1)) as f32;
    // Center the text block on the anchor (Alight centers text by default).
    let mut pen_y = -total_h / 2.0 + ascent;

    let color = elem.text_color.with_alpha_scale(opacity);
    let paint = to_sk_paint(color, elem.blend);

    for line in lines {
        let width = font::text_width(&face, line, size)
            + elem.letter_spacing * line.chars().count().saturating_sub(1) as f32;
        let mut pen_x = -width / 2.0;
        for ch in line.chars() {
            let Some(gid) = face.glyph_index(ch) else {
                pen_x += elem.letter_spacing;
                continue;
            };
            let mut builder = GlyphOutline {
                pb: PathBuilder::new(),
                scale,
                pen_x,
                pen_y,
            };
            face.outline_glyph(gid, &mut builder);
            if let Some(path) = builder.pb.finish() {
                pixmap.fill_path(&path, &paint, FillRule::Winding, t.to_tiny_skia(), None);
            }
            pen_x += face.glyph_hor_advance(gid).unwrap_or(0) as f32 * scale + elem.letter_spacing;
        }
        pen_y += line_height;
    }
    let _ = (t_ms, PROP_OPACITY);
}

/// ttf-parser outline sink that applies scale + pen offset into a skia path.
struct GlyphOutline {
    pb: PathBuilder,
    scale: f32,
    pen_x: f32,
    pen_y: f32,
}

impl GlyphOutline {
    fn tx(&self, x: f32) -> f32 {
        self.pen_x + x * self.scale
    }
    fn ty(&self, y: f32) -> f32 {
        self.pen_y - y * self.scale // font y grows up, canvas y grows down
    }
}

impl ttf_parser::OutlineBuilder for GlyphOutline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.tx(x), self.ty(y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.tx(x), self.ty(y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb
            .quad_to(self.tx(x1), self.ty(y1), self.tx(x), self.ty(y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.tx(x1),
            self.ty(y1),
            self.tx(x2),
            self.ty(y2),
            self.tx(x),
            self.ty(y),
        );
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

pub fn to_sk_color(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.0, c.1, c.2, c.3)
}

/// Coverage of non-background pixels, 0..=1. Used by tests to assert motion.
#[cfg_attr(not(test), allow(dead_code))]
pub fn coverage(pixmap: &Pixmap, bg: Color) -> f32 {
    let mut count = 0usize;
    for px in pixmap.pixels() {
        if (px.red(), px.green(), px.blue(), px.alpha()) != (bg.0, bg.1, bg.2, bg.3) {
            count += 1;
        }
    }
    count as f32 / (pixmap.width() * pixmap.height()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::*;

    fn demo_scene() -> Scene {
        let mut s = Scene::new(320, 240, 1000, 30);
        let mut r = Element::new("r1", ElementType::Rectangle);
        r.width = 100.0;
        r.height = 100.0;
        r.fill = Color(255, 0, 0, 255);
        r.animators[0] = Animator {
            base_value: 0.0,
            keyframes: vec![
                Keyframe {
                    time_ms: 0,
                    value: -80.0,
                    easing: "linear".into(),
                },
                Keyframe {
                    time_ms: 1000,
                    value: 80.0,
                    easing: "linear".into(),
                },
            ],
        };
        s.root.children.push(r);
        s
    }

    #[test]
    fn frame_contains_shape() {
        let s = demo_scene();
        let p = render_frame(&s, 0);
        assert_eq!(p.width(), 320);
        assert!(coverage(&p, s.background) > 0.01);
    }

    #[test]
    fn animation_moves_pixels() {
        let s = demo_scene();
        let a = render_frame(&s, 100);
        let b = render_frame(&s, 900);
        let ab: Vec<_> = a
            .pixels()
            .iter()
            .map(|p| (p.red(), p.green(), p.blue()))
            .collect();
        let bb: Vec<_> = b
            .pixels()
            .iter()
            .map(|p| (p.red(), p.green(), p.blue()))
            .collect();
        assert_ne!(ab, bb, "frames at different keyframe times must differ");
    }

    #[test]
    fn opacity_zero_hides_shape() {
        let mut s = demo_scene();
        s.root.children[0].animators[5] = Animator::static_value(0.0);
        let p = render_frame(&s, 0);
        assert!(coverage(&p, s.background) < 1e-4);
    }

    #[test]
    fn text_renders_pixels() {
        let mut s = Scene::new(400, 200, 100, 30);
        let mut t = Element::new("t", ElementType::Text);
        t.text = "HELLO".into();
        t.font_size = 64.0;
        t.text_color = Color(255, 255, 255, 255);
        s.root.children.push(t);
        let p = render_frame(&s, 0);
        // Enough glyph coverage to prove outlines were rasterized.
        assert!(
            coverage(&p, s.background) > 0.02,
            "coverage {}",
            coverage(&p, s.background)
        );
    }

    #[test]
    fn gradient_changes_color_across_shape() {
        let mut s = Scene::new(200, 200, 100, 30);
        let mut r = Element::new("g", ElementType::Rectangle);
        r.width = 180.0;
        r.height = 40.0;
        r.gradient = Some(Gradient {
            from: Color(255, 0, 0, 255),
            to: Color(0, 0, 255, 255),
            angle_deg: 0.0,
        });
        s.root.children.push(r);
        let p = render_frame(&s, 0);
        let row = p.height() / 2;
        let left = p.pixel(20, row).unwrap();
        let right = p.pixel(180, row).unwrap();
        assert!(
            left.red() > 200 && left.blue() < 60,
            "left {:?}",
            (left.red(), left.blue())
        );
        assert!(
            right.blue() > 200 && right.red() < 60,
            "right {:?}",
            (right.red(), right.blue())
        );
    }

    #[test]
    fn blend_add_brightens() {
        let mut s = Scene::new(100, 100, 100, 30);
        s.background = Color(100, 100, 100, 255);
        let mut base = Element::new("b", ElementType::Rectangle);
        base.width = 100.0;
        base.height = 100.0;
        base.fill = Color(100, 100, 100, 255);
        let mut top = Element::new("t", ElementType::Rectangle);
        top.width = 100.0;
        top.height = 100.0;
        top.fill = Color(50, 0, 0, 255);
        top.blend = BlendMode::Add;
        s.root.children.extend([base, top]);
        let p = render_frame(&s, 0);
        let px = p.pixel(50, 50).unwrap();
        assert!(px.red() >= 150, "add blend got red {}", px.red());
    }
}
