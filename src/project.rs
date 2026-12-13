//! Project file loading. Accepts two dialects:
//!
//! 1. Alight-Motion-style XML (`<scene><element type="..."><animator property="..."><keyframe/></animator></element></scene>`)
//! 2. Our simplified JSON, see `docs/format.md`.

use crate::scene::{Animator, Color, Element, ElementType, Keyframe, Scene, ALL_PROPS};
use crate::xml::{self, XmlNode};

pub fn load_str(text: &str) -> Result<Scene, String> {
    let t = text.trim_start();
    if t.starts_with('{') {
        load_json(text)
    } else if t.starts_with('<') {
        load_xml(text)
    } else {
        Err("unrecognized project: expected JSON object or XML root element".into())
    }
}

/// Load an Alight-Motion-style XML scene.
pub fn load_xml(text: &str) -> Result<Scene, String> {
    let root = xml::parse(text)?;
    if root.name != "scene" {
        return Err(format!("expected <scene> root, found <{}>", root.name));
    }
    let mut scene = Scene::new(
        root.i64_attr("width").unwrap_or(1080).max(1) as u32,
        root.i64_attr("height").unwrap_or(1920).max(1) as u32,
        root.i64_attr("duration")
            .or_else(|| root.i64_attr("durationMs"))
            .unwrap_or(3000)
            .max(1),
        root.i64_attr("fps").unwrap_or(30).clamp(1, 120) as u32,
    );
    if let Some(bg) = root.attr("background").and_then(Color::parse) {
        scene.background = bg;
    }
    let mut idx = 0usize;
    for child in root.children_named("element") {
        idx += 1;
        scene.root.children.push(parse_element(child, &mut idx)?);
    }
    // Library sub-scenes: <scene id="name" ...> children (precomp sources)
    for sub in root.children_named("scene") {
        let name = sub
            .attr("id")
            .or_else(|| sub.attr("name"))
            .unwrap_or("sub")
            .to_string();
        let mut sub_scene = Scene::new(
            sub.i64_attr("width").unwrap_or(scene.width as i64).max(1) as u32,
            sub.i64_attr("height").unwrap_or(scene.height as i64).max(1) as u32,
            sub.i64_attr("duration").unwrap_or(scene.duration_ms).max(1),
            sub.i64_attr("fps")
                .unwrap_or(scene.fps as i64)
                .clamp(1, 120) as u32,
        );
        if let Some(bg) = sub.attr("background").and_then(Color::parse) {
            sub_scene.background = bg;
        }
        for child in sub.children_named("element") {
            idx += 1;
            sub_scene
                .root
                .children
                .push(parse_element(child, &mut idx)?);
        }
        scene.library.insert(name, sub_scene);
    }
    Ok(scene)
}

fn parse_element(node: &XmlNode, idx: &mut usize) -> Result<Element, String> {
    let etype = ElementType::parse(node.attr("type").unwrap_or("group"))?;
    let id = node.attr("id").map(str::to_string).unwrap_or_else(|| {
        *idx += 1;
        format!("el{idx}")
    });
    let mut elem = Element::new(id, etype);
    if let Some(w) = node.f32_attr("width") {
        elem.width = w;
    }
    if let Some(h) = node.f32_attr("height") {
        elem.height = h;
    }
    if let Some(r) = node
        .f32_attr("cornerRadius")
        .or_else(|| node.f32_attr("radius"))
    {
        elem.corner_radius = r;
    }
    if let Some(c) = node.attr("fill").and_then(Color::parse) {
        elem.fill = c;
    }
    if let Some(t) = node.attr("text") {
        elem.text = t.to_string();
    } else if let Some(t) = node.attr("value") {
        elem.text = t.to_string();
    }
    if let Some(fs) = node.f32_attr("fontSize") {
        elem.font_size = fs;
    }
    if let Some(c) = node.attr("textColor").and_then(Color::parse) {
        elem.text_color = c;
    }
    if let Some(ls) = node.f32_attr("letterSpacing") {
        elem.letter_spacing = ls;
    }
    if let Some(b) = node.attr("blend") {
        elem.blend = crate::render::BlendMode::parse(b);
    }
    if let Some(d) = node.attr("d").or_else(|| node.attr("path")) {
        elem.path_data = Some(d.to_string());
    }
    if let Some(v) = node.f32_attr("blur") {
        elem.blur_radius = v;
    }
    if let Some(v) = node.f32_attr("vignette") {
        elem.vignette_strength = v;
    }
    if let Some(v) = node.f32_attr("vignetteRadius") {
        elem.vignette_radius = v;
    }
    if let Some(s) = node.attr("scene") {
        elem.scene_ref = Some(s.to_string());
    }
    if let Some(s) = node.attr("parent") {
        elem.parent_link = Some(s.to_string());
    }
    if let (Some(from), Some(to)) = (
        node.attr("gradientFrom").and_then(Color::parse),
        node.attr("gradientTo").and_then(Color::parse),
    ) {
        elem.gradient = Some(crate::render::Gradient {
            from,
            to,
            angle_deg: node.f32_attr("gradientAngle").unwrap_or(0.0),
        });
    }

    // Property attributes on the element set static values: x, y, scale,
    // scaleX, scaleY, rotation, opacity.
    let static_map: [(&str, &[&str]); 7] = [
        ("position_x", &["x", "posX"]),
        ("position_y", &["y", "posY"]),
        ("scale_x", &["scaleX", "scale"]),
        ("scale_y", &["scaleY", "scale"]),
        ("rotation", &["rotation", "rotate"]),
        ("opacity", &["opacity"]),
        ("zoom", &["zoom"]),
    ];
    for (prop, aliases) in static_map {
        for alias in aliases {
            if let Some(v) = node.f32_attr(alias) {
                if let Some(a) = elem.animator_mut(prop) {
                    a.base_value = v;
                    break;
                }
            }
        }
    }

    for anim in node.children_named("animator") {
        let prop = anim
            .attr("property")
            .or_else(|| anim.attr("name"))
            .ok_or("animator without property")?
            .trim();
        if !ALL_PROPS.contains(&prop) {
            return Err(format!("unknown animator property '{prop}'"));
        }
        let default_ease = anim.attr("easing").unwrap_or("linear").to_string();
        let mut target = Animator {
            base_value: 0.0,
            keyframes: Vec::new(),
        };
        for kf in anim.children_named("keyframe") {
            let time_ms = kf
                .i64_attr("time")
                .or_else(|| kf.i64_attr("t"))
                .ok_or("keyframe without time")?;
            let value = kf.f32_attr("value").ok_or("keyframe without value")?;
            let easing = kf.attr("easing").unwrap_or(&default_ease).to_string();
            target.keyframes.push(Keyframe {
                time_ms,
                value,
                easing,
            });
        }
        target.keyframes.sort_by_key(|k| k.time_ms);
        // base value: reuse existing static value if present
        if let Some(existing) = elem.animator(prop) {
            target.base_value = existing.base_value;
        }
        *elem.animator_mut(prop).unwrap() = target;
    }

    for child in node.children_named("element") {
        elem.children.push(parse_element(child, idx)?);
    }

    // Group-style wrappers also accept <group> children
    for child in node.children_named("group") {
        let mut g = child.clone();
        if g.name == "group" {
            // normalize into element with type=group
            g.attrs.push(("type".into(), "group".into()));
        }
        elem.children.push(parse_element(&g, idx)?);
    }

    Ok(elem)
}

/// Load the simplified JSON project format (small hand-rolled parser so the
/// binary stays dependency-light; see docs/format.md).
pub fn load_json(text: &str) -> Result<Scene, String> {
    let v = crate::json::parse(text)?;
    let obj = v.as_object().ok_or("project root must be an object")?;
    let scene_obj = obj
        .get("scene")
        .and_then(|s| s.as_object())
        .ok_or("missing 'scene' object")?;
    let mut scene = Scene::new(
        scene_obj
            .get("width")
            .and_then(|v| v.as_i64())
            .unwrap_or(1080)
            .max(1) as u32,
        scene_obj
            .get("height")
            .and_then(|v| v.as_i64())
            .unwrap_or(1920)
            .max(1) as u32,
        scene_obj
            .get("duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(3000)
            .max(1),
        scene_obj
            .get("fps")
            .and_then(|v| v.as_i64())
            .unwrap_or(30)
            .clamp(1, 120) as u32,
    );
    if let Some(bg) = scene_obj
        .get("background")
        .and_then(|v| v.as_str())
        .and_then(Color::parse)
    {
        scene.background = bg;
    }
    let mut idx = 0usize;
    if let Some(elems) = obj.get("elements").and_then(|v| v.as_array()) {
        for e in elems {
            scene.root.children.push(parse_json_element(e, &mut idx)?);
        }
    }
    if let Some(scenes) = obj.get("scenes").and_then(|v| v.as_object()) {
        for (name, val) in scenes {
            let s_obj = val.as_object().ok_or("scenes entries must be objects")?;
            let mut sub = Scene::new(
                s_obj
                    .get("width")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(scene.width as i64)
                    .max(1) as u32,
                s_obj
                    .get("height")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(scene.height as i64)
                    .max(1) as u32,
                s_obj
                    .get("duration")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(scene.duration_ms)
                    .max(1),
                s_obj
                    .get("fps")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(scene.fps as i64)
                    .clamp(1, 120) as u32,
            );
            if let Some(bg) = s_obj
                .get("background")
                .and_then(|v| v.as_str())
                .and_then(Color::parse)
            {
                sub.background = bg;
            }
            if let Some(elems) = s_obj.get("elements").and_then(|v| v.as_array()) {
                for e in elems {
                    sub.root.children.push(parse_json_element(e, &mut idx)?);
                }
            }
            scene.library.insert(name.clone(), sub);
        }
    }
    Ok(scene)
}

fn parse_json_element(v: &crate::json::Json, idx: &mut usize) -> Result<Element, String> {
    let obj = v.as_object().ok_or("element must be an object")?;
    let etype = ElementType::parse(obj.get("type").and_then(|v| v.as_str()).unwrap_or("group"))?;
    let id = obj
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            *idx += 1;
            format!("el{idx}")
        });
    let mut elem = Element::new(id, etype);
    if let Some(w) = obj.get("width").and_then(|v| v.as_f32()) {
        elem.width = w;
    }
    if let Some(h) = obj.get("height").and_then(|v| v.as_f32()) {
        elem.height = h;
    }
    if let Some(r) = obj.get("cornerRadius").and_then(|v| v.as_f32()) {
        elem.corner_radius = r;
    }
    if let Some(c) = obj
        .get("fill")
        .and_then(|v| v.as_str())
        .and_then(Color::parse)
    {
        elem.fill = c;
    }
    if let Some(t) = obj.get("text").and_then(|v| v.as_str()) {
        elem.text = t.to_string();
    }
    if let Some(fs) = obj.get("fontSize").and_then(|v| v.as_f32()) {
        elem.font_size = fs;
    }
    if let Some(c) = obj
        .get("textColor")
        .and_then(|v| v.as_str())
        .and_then(Color::parse)
    {
        elem.text_color = c;
    }
    if let Some(ls) = obj.get("letterSpacing").and_then(|v| v.as_f32()) {
        elem.letter_spacing = ls;
    }
    if let Some(b) = obj.get("blend").and_then(|v| v.as_str()) {
        elem.blend = crate::render::BlendMode::parse(b);
    }
    if let Some(d) = obj.get("d").and_then(|v| v.as_str()) {
        elem.path_data = Some(d.to_string());
    }
    if let Some(v) = obj.get("blur").and_then(|v| v.as_f32()) {
        elem.blur_radius = v;
    }
    if let Some(v) = obj.get("vignette").and_then(|v| v.as_f32()) {
        elem.vignette_strength = v;
    }
    if let Some(s) = obj.get("scene").and_then(|v| v.as_str()) {
        elem.scene_ref = Some(s.to_string());
    }
    if let (Some(from), Some(to)) = (
        obj.get("gradientFrom")
            .and_then(|v| v.as_str())
            .and_then(Color::parse),
        obj.get("gradientTo")
            .and_then(|v| v.as_str())
            .and_then(Color::parse),
    ) {
        elem.gradient = Some(crate::render::Gradient {
            from,
            to,
            angle_deg: obj
                .get("gradientAngle")
                .and_then(|v| v.as_f32())
                .unwrap_or(0.0),
        });
    }
    for prop in ALL_PROPS {
        if let Some(val) = obj.get(prop) {
            apply_value_or_keys(elem.animator_mut(prop).unwrap(), val)?;
        }
    }
    if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
        for c in children {
            elem.children.push(parse_json_element(c, idx)?);
        }
    }
    Ok(elem)
}

fn apply_value_or_keys(anim: &mut Animator, v: &crate::json::Json) -> Result<(), String> {
    if let Some(f) = v.as_f32() {
        anim.base_value = f;
        anim.keyframes.clear();
        return Ok(());
    }
    let arr = v
        .as_array()
        .ok_or("property must be number or keyframe array")?;
    anim.keyframes.clear();
    for k in arr {
        let obj = k.as_object().ok_or("keyframe must be object")?;
        let time_ms = obj
            .get("time")
            .and_then(|x| x.as_i64())
            .ok_or("keyframe.time required")?;
        let value = obj
            .get("value")
            .and_then(|x| x.as_f32())
            .ok_or("keyframe.value required")?;
        let easing = obj
            .get("easing")
            .and_then(|x| x.as_str())
            .unwrap_or("linear")
            .to_string();
        anim.keyframes.push(Keyframe {
            time_ms,
            value,
            easing,
        });
    }
    anim.keyframes.sort_by_key(|k| k.time_ms);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_xml_scene() {
        let x = r##"<scene width="1080" height="1920" duration="2000" fps="30" background="#101010">
            <element id="box" type="rect" width="200" height="200" fill="#ff0000" cornerRadius="20">
              <animator property="position_x" easing="in_out_cubic">
                <keyframe time="0" value="0"/>
                <keyframe time="2000" value="300"/>
              </animator>
            </element>
          </scene>"##;
        let s = load_xml(x).unwrap();
        assert_eq!(s.width, 1080);
        let e = s.element("box").unwrap();
        assert!((e.animator("position_x").unwrap().value_at(1000) - 150.0).abs() < 20.0);
    }

    #[test]
    fn loads_json_scene() {
        let j = r##"{"scene":{"width":640,"height":360,"duration":1000,"fps":24},
          "elements":[
            {"id":"a","type":"ellipse","width":50,"height":50,"fill":"#00ff00",
             "position_x":[{"time":0,"value":0},{"time":1000,"value":100,"easing":"linear"}]}
          ]}"##;
        let s = load_json(j).unwrap();
        assert_eq!(s.width, 640);
        let e = s.element("a").unwrap();
        assert!((e.animator("position_x").unwrap().value_at(500) - 50.0).abs() < 1.0);
    }

    #[test]
    fn rejects_unknown_type() {
        assert!(load_xml(r##"<scene><element type="hologram"/></scene>"##).is_err());
    }

    #[test]
    fn json_and_xml_agree() {
        // The same logical scene expressed in both dialects renders identically.
        let xml = r##"<scene width="320" height="240" duration="100" fps="30">
            <element id="b" type="rect" width="40" height="40" fill="#ffffff" x="12" y="7"/></scene>"##;
        let json = r##"{"scene":{"width":320,"height":240,"duration":100,"fps":30},
            "elements":[{"id":"b","type":"rect","width":40,"height":40,"fill":"#ffffff","position_x":12,"position_y":7}]}"##;
        let sx = load_xml(xml).unwrap();
        let sj = load_json(json).unwrap();
        let ea = sx.element("b").unwrap();
        let eb = sj.element("b").unwrap();
        assert_eq!(ea.animators[0].base_value, eb.animators[0].base_value);
        assert_eq!(ea.width, eb.width);
    }
}
