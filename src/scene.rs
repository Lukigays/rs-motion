//! Scene model: elements, animators (keyframes), timing.
#![allow(dead_code)] // some helpers are only used by tests or the android feature
//!
//! Modeled after the vocabulary recovered from Alight Motion's DEX files:
//! element types `text | shape | image | video | audio | group | camera |
//! null_object | precomp | drawing`, blend modes, and per-property keyframe
//! animators with easing.

use crate::easing;

pub const PROP_POS_X: &str = "position_x";
pub const PROP_POS_Y: &str = "position_y";
pub const PROP_SCALE_X: &str = "scale_x";
pub const PROP_SCALE_Y: &str = "scale_y";
pub const PROP_ROTATION: &str = "rotation";
pub const PROP_OPACITY: &str = "opacity";
pub const PROP_ZOOM: &str = "zoom";

pub const ALL_PROPS: [&str; 7] = [
    PROP_POS_X,
    PROP_POS_Y,
    PROP_SCALE_X,
    PROP_SCALE_Y,
    PROP_ROTATION,
    PROP_OPACITY,
    PROP_ZOOM,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementType {
    Group,
    Rectangle,
    Ellipse,
    Text,
    /// Placeholder for media; renders as a tinted rect with a label.
    Media,
    /// Free-form shape from SVG-style path data (`d="..."`).
    Path,
    /// Reference to another scene (`scene="src"`), rendered in place (precomp).
    SceneRef,
    /// Camera: moves/zooms the world; not drawn itself.
    Camera,
}

impl ElementType {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "group" => Ok(Self::Group),
            "rect" | "rectangle" | "shape" => Ok(Self::Rectangle),
            "ellipse" | "circle" => Ok(Self::Ellipse),
            "text" => Ok(Self::Text),
            "image" | "video" | "audio" | "media" => Ok(Self::Media),
            "path" | "shape_path" => Ok(Self::Path),
            "camera" => Ok(Self::Camera),
            "scene" | "precomp" | "scene_ref" => Ok(Self::SceneRef),
            other => Err(format!("unknown element type '{other}'")),
        }
    }

    /// Whether the element paints; groups only parent their children.
    pub fn draws(&self) -> bool {
        !matches!(self, Self::Group | Self::Camera)
    }
}

#[derive(Debug, Clone)]
pub struct Keyframe {
    pub time_ms: i64,
    pub value: f32,
    pub easing: String,
}

/// A keyframed scalar animator. Empty keyframes = static (base_value applies).
#[derive(Debug, Clone)]
pub struct Animator {
    pub base_value: f32,
    pub keyframes: Vec<Keyframe>,
}

impl Animator {
    pub fn static_value(v: f32) -> Self {
        Self {
            base_value: v,
            keyframes: Vec::new(),
        }
    }

    /// Value at `t_ms`: static base if no keyframes, else eased interpolation.
    pub fn value_at(&self, t_ms: i64) -> f32 {
        if self.keyframes.is_empty() {
            return self.base_value;
        }
        let kfs = &self.keyframes;
        if t_ms <= kfs[0].time_ms {
            return kfs[0].value;
        }
        if t_ms >= kfs[kfs.len() - 1].time_ms {
            return kfs[kfs.len() - 1].value;
        }
        for w in kfs.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            if t_ms >= a.time_ms && t_ms <= b.time_ms {
                let span = (b.time_ms - a.time_ms).max(1) as f32;
                let t = (t_ms - a.time_ms) as f32 / span;
                let e = easing::ease(&b.easing, t);
                return a.value + (b.value - a.value) * e;
            }
        }
        kfs[kfs.len() - 1].value
    }

    pub fn is_animated(&self) -> bool {
        !self.keyframes.is_empty()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        let hex = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        match s.len() {
            6 => Some(Self(hex(0)?, hex(2)?, hex(4)?, 255)),
            8 => Some(Self(hex(0)?, hex(2)?, hex(4)?, hex(6)?)),
            _ => None,
        }
    }

    pub fn with_alpha_scale(self, opacity: f32) -> Self {
        Self(
            self.0,
            self.1,
            self.2,
            (self.3 as f32 * opacity.clamp(0.0, 1.0)) as u8,
        )
    }
}

impl Default for Color {
    fn default() -> Self {
        Self(255, 255, 255, 255)
    }
}

#[derive(Debug, Clone)]
pub struct Element {
    pub id: String,
    pub element_type: ElementType,
    /// Center position relative to the parent's center, px.
    pub animators: [Animator; 7],
    /// Static fill color.
    pub fill: Color,
    /// Corner radius for rectangles, px.
    pub corner_radius: f32,
    /// Size of drawn primitives, px.
    pub width: f32,
    pub height: f32,
    /// Text payload for Text elements.
    pub text: String,
    pub font_size: f32,
    pub text_color: Color,
    /// Extra spacing between glyphs, px.
    pub letter_spacing: f32,
    /// Optional two-stop linear gradient overriding `fill` for shapes.
    pub gradient: Option<crate::render::Gradient>,
    /// Blend mode applied when painting this element.
    pub blend: crate::render::BlendMode,
    /// SVG path data for `ElementType::Path` (parsed lazily at render time).
    pub path_data: Option<String>,
    /// Post-effect: blur radius in px (0 = off).
    pub blur_radius: f32,
    /// Post-effect: vignette strength 0..1 (0 = off) and falloff start fraction.
    pub vignette_strength: f32,
    pub vignette_radius: f32,
    /// Cross-scene reference name for `ElementType::SceneRef`.
    pub scene_ref: Option<String>,
    /// Camera binding: name of the camera element that moves this layer.
    pub parent_link: Option<String>,
    /// Children render on top, inheriting the parent transform.
    pub children: Vec<Element>,
}

impl Element {
    pub fn new(id: impl Into<String>, element_type: ElementType) -> Self {
        Self {
            id: id.into(),
            element_type,
            animators: [
                Animator::static_value(0.0), // x
                Animator::static_value(0.0), // y
                Animator::static_value(1.0), // scale x
                Animator::static_value(1.0), // scale y
                Animator::static_value(0.0), // rotation
                Animator::static_value(1.0), // opacity
                Animator::static_value(1.0), // zoom (camera)
            ],
            fill: Color(255, 255, 255, 255),
            corner_radius: 0.0,
            width: 200.0,
            height: 200.0,
            text: String::new(),
            font_size: 64.0,
            text_color: Color(255, 255, 255, 255),
            letter_spacing: 0.0,
            gradient: None,
            blend: crate::render::BlendMode::Normal,
            path_data: None,
            blur_radius: 0.0,
            vignette_strength: 0.0,
            vignette_radius: 0.5,
            scene_ref: None,
            parent_link: None,
            children: Vec::new(),
        }
    }

    pub fn animator(&self, prop: &str) -> Option<&Animator> {
        let idx = ALL_PROPS.iter().position(|p| *p == prop)?;
        Some(&self.animators[idx])
    }

    pub fn animator_mut(&mut self, prop: &str) -> Option<&mut Animator> {
        let idx = ALL_PROPS.iter().position(|p| *p == prop)?;
        Some(&mut self.animators[idx])
    }

    /// Depth-first search for an element by id.
    pub fn find<'a>(&'a self, id: &str) -> Option<&'a Element> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    pub fn find_mut<'a>(&'a mut self, id: &str) -> Option<&'a mut Element> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(id))
    }
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub width: u32,
    pub height: u32,
    pub duration_ms: i64,
    pub fps: u32,
    pub background: Color,
    pub root: Element,
    /// Named sub-scenes usable by `ElementType::SceneRef` elements.
    pub library: std::collections::BTreeMap<String, Scene>,
}

impl Scene {
    pub fn new(width: u32, height: u32, duration_ms: i64, fps: u32) -> Self {
        Self {
            width,
            height,
            duration_ms,
            fps,
            background: Color(0, 0, 0, 255),
            root: Element::new("root", ElementType::Group),
            library: std::collections::BTreeMap::new(),
        }
    }

    pub fn element(&self, id: &str) -> Option<&Element> {
        self.root.find(id)
    }

    pub fn element_mut(&mut self, id: &str) -> Option<&mut Element> {
        self.root.find_mut(id)
    }
}

/// 2D affine transform: [a c e; b d f].
#[derive(Debug, Clone, Copy)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    pub fn translate(x: f32, y: f32) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::identity()
        }
    }

    pub fn scale(sx: f32, sy: f32) -> Self {
        Self {
            a: sx,
            d: sy,
            ..Self::identity()
        }
    }

    pub fn rotate(rad: f32) -> Self {
        let (s, c) = rad.sin_cos();
        Self {
            a: c,
            b: s,
            c: -s,
            d: c,
            e: 0.0,
            f: 0.0,
        }
    }

    /// self then other: point is transformed by `self` first, `other` second.
    /// For row-major [a c e; b d f] matrices this is the product `other * self`.
    pub fn then(&self, other: &Affine) -> Affine {
        Affine {
            a: other.a * self.a + other.c * self.b,
            b: other.b * self.a + other.d * self.b,
            c: other.a * self.c + other.c * self.d,
            d: other.b * self.c + other.d * self.d,
            e: other.a * self.e + other.c * self.f + other.e,
            f: other.b * self.e + other.d * self.f + other.f,
        }
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    pub fn to_tiny_skia(self) -> tiny_skia::Transform {
        tiny_skia::Transform::from_row(self.a, self.b, self.c, self.d, self.e, self.f)
    }
}

/// World offset contributed by a camera element at `t_ms` (negative of its
/// animated position, so moving the camera right scrolls the world left).
pub fn camera_offset(camera: &Element, t_ms: i64, scene_center: (f32, f32)) -> (f32, f32) {
    let x = camera
        .animator(PROP_POS_X)
        .map(|a| a.value_at(t_ms))
        .unwrap_or(0.0);
    let y = camera
        .animator(PROP_POS_Y)
        .map(|a| a.value_at(t_ms))
        .unwrap_or(0.0);
    let zoom = camera
        .animator("zoom")
        .map(|a| a.value_at(t_ms))
        .unwrap_or(1.0);
    let rot = camera
        .animator(PROP_ROTATION)
        .map(|a| a.value_at(t_ms))
        .unwrap_or(0.0);
    let _ = rot;
    (
        -x * zoom + scene_center.0 * (1.0 - zoom),
        -y * zoom + scene_center.1 * (1.0 - zoom),
    )
}

/// Transform of one element at time `t_ms`, in scene coordinates.
pub fn element_transform(elem: &Element, t_ms: i64, parent: &Affine) -> Affine {
    let v = |prop: &str, fallback: f32| {
        elem.animator(prop)
            .map(|a| a.value_at(t_ms))
            .unwrap_or(fallback)
    };
    let x = v(PROP_POS_X, 0.0);
    let y = v(PROP_POS_Y, 0.0);
    let sx = v(PROP_SCALE_X, 1.0);
    let sy = v(PROP_SCALE_Y, 1.0);
    let rot = v(PROP_ROTATION, 0.0);
    let local = Affine::translate(x, y)
        .then(&Affine::rotate(rot.to_radians()))
        .then(&Affine::scale(sx, sy));
    local.then(parent)
}

pub fn element_opacity(elem: &Element, t_ms: i64) -> f32 {
    elem.animator(PROP_OPACITY)
        .map(|a| a.value_at(t_ms))
        .unwrap_or(1.0)
        .clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_animator_returns_base() {
        let a = Animator::static_value(42.0);
        assert_eq!(a.value_at(0), 42.0);
        assert_eq!(a.value_at(9999), 42.0);
    }

    #[test]
    fn keyframes_interpolate_and_clamp() {
        let a = Animator {
            base_value: 0.0,
            keyframes: vec![
                Keyframe {
                    time_ms: 0,
                    value: 0.0,
                    easing: "linear".into(),
                },
                Keyframe {
                    time_ms: 1000,
                    value: 100.0,
                    easing: "linear".into(),
                },
            ],
        };
        assert_eq!(a.value_at(-5), 0.0);
        assert!((a.value_at(500) - 50.0).abs() < 1e-3);
        assert_eq!(a.value_at(5000), 100.0);
    }

    #[test]
    fn easing_affects_midpoint() {
        let mut a = Animator {
            base_value: 0.0,
            keyframes: vec![
                Keyframe {
                    time_ms: 0,
                    value: 0.0,
                    easing: "linear".into(),
                },
                Keyframe {
                    time_ms: 1000,
                    value: 100.0,
                    easing: "linear".into(),
                },
            ],
        };
        let linear_mid = a.value_at(500);
        // the easing of the segment's END keyframe shapes that segment
        a.keyframes[1].easing = "in_quad".into();
        let eased_mid = a.value_at(500);
        assert!(
            eased_mid < linear_mid,
            "eased {eased_mid} vs linear {linear_mid}"
        );
    }

    #[test]
    fn color_parsing() {
        assert_eq!(Color::parse("#ff0000").unwrap().0, 255);
        assert_eq!(Color::parse("00ff0080").unwrap().3, 128);
        assert!(Color::parse("xyz").is_none());
    }

    #[test]
    fn affine_composition() {
        // A point is first moved by `self`, then by `other`.
        // translate(10,0) THEN rotate90: (1,0) -> (11,0) -> rotated -> (0,11)
        let t = Affine::translate(10.0, 0.0).then(&Affine::rotate(std::f32::consts::FRAC_PI_2));
        let (x, y) = t.apply(1.0, 0.0);
        assert!((x).abs() < 1e-4 && (y - 11.0).abs() < 1e-4, "got ({x},{y})");

        // rotate90 THEN translate(10,0): (1,0) -> (0,1) -> (10,1)
        let u = Affine::rotate(std::f32::consts::FRAC_PI_2).then(&Affine::translate(10.0, 0.0));
        let (x2, y2) = u.apply(1.0, 0.0);
        assert!(
            (x2 - 10.0).abs() < 1e-4 && (y2 - 1.0).abs() < 1e-4,
            "got ({x2},{y2})"
        );
    }
}
