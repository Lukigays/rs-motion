//! rsmotion — a small, safe Rust re-implementation of the *core* motion-graphics
//! workflow of Alight Motion: scene graph, keyframed animators with easing,
//! and frame rendering. See docs/PORT-NOTES.md for scope and provenance.

#[cfg(feature = "android")]
mod android;
mod easing;
mod effects;
mod font;
mod gifenc;
mod json;
mod path;
mod project;
mod render;
mod scene;
mod xml;

use scene::{Animator, Element, ElementType, Keyframe, Scene, ALL_PROPS};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
rsmotion — Rust motion-graphics engine (Alight Motion core subset)

USAGE:
  rsmotion render <project> [--time <ms>] <out.png>
  rsmotion gif    <project> [--delay <ms>] [--max-frames <n>] [--scale <f>] <out.gif>
  rsmotion keyframe <project> <element-id> <property> <time_ms> <value> [--easing <name>] <out>
  rsmotion info     <project>
  rsmotion validate <project>
  rsmotion new      <out.(xml|json)>
  rsmotion props
  rsmotion easings

PROPERTIES: position_x position_y scale_x scale_y rotation opacity
EASINGS:   linear in_quad out_quad in_out_quad in_cubic out_cubic in_out_cubic
           in_out_sine smoothstep in_bounce out_bounce in_out_bounce out_elastic
           cyclic random reversed
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{USAGE}");
        return Ok(());
    };
    let rest = &args[1..];
    match cmd {
        "render" => cmd_render(rest.to_vec()),
        "gif" => cmd_gif(rest.to_vec()),
        "keyframe" => cmd_keyframe(rest.to_vec()),
        "info" => cmd_info(rest),
        "validate" => cmd_validate(rest),
        "new" => cmd_new(rest),
        "props" => {
            println!("{}", ALL_PROPS.join(" "));
            Ok(())
        }
        "easings" => {
            println!("linear in_quad out_quad in_out_quad in_cubic out_cubic in_out_cubic in_out_sine smoothstep in_bounce out_bounce in_out_bounce out_elastic cyclic random reversed");
            Ok(())
        }
        "--help" | "-h" | "help" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command '{other}'\n\n{USAGE}")),
    }
}

fn load(path: &str) -> Result<Scene, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    project::load_str(&text).map_err(|e| format!("{path}: {e}"))
}

fn take_flag(args: &mut Vec<String>, name: &str) -> Option<String> {
    if let Some(pos) = args.iter().position(|a| a == name) {
        if pos + 1 < args.len() {
            let v = args.remove(pos + 1);
            args.remove(pos);
            return Some(v);
        }
    }
    None
}

fn cmd_render(mut args: Vec<String>) -> Result<(), String> {
    let t = take_flag(&mut args, "--time")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    if args.len() != 2 {
        return Err("usage: rsmotion render <project> [--time <ms>] <out.png>".into());
    }
    let scene = load(&args[0])?;
    gifenc::render_png(&scene, t, Path::new(&args[1]))?;
    println!(
        "wrote {} (t={t}ms, {}x{})",
        args[1], scene.width, scene.height
    );
    Ok(())
}

fn cmd_gif(mut args: Vec<String>) -> Result<(), String> {
    let delay = take_flag(&mut args, "--delay")
        .and_then(|v| v.parse().ok())
        .unwrap_or(40u32);
    let max_frames = take_flag(&mut args, "--max-frames")
        .and_then(|v| v.parse().ok())
        .unwrap_or(300u32);
    let scale = take_flag(&mut args, "--scale")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0f32);
    if args.len() != 2 {
        return Err("usage: rsmotion gif <project> [--delay <ms>] [--max-frames <n>] [--scale <f>] <out.gif>".into());
    }
    let scene = load(&args[0])?;
    let mut out = Vec::new();
    let n = gifenc::render_gif(
        &scene,
        &gifenc::GifOptions {
            delay_ms: delay,
            max_frames,
            scale,
        },
        &mut out,
    )?;
    std::fs::write(&args[1], &out).map_err(|e| format!("{}: {e}", args[1]))?;
    println!(
        "wrote {} ({n} frames, {:.1} KiB)",
        args[1],
        out.len() as f64 / 1024.0
    );
    Ok(())
}

fn cmd_keyframe(mut args: Vec<String>) -> Result<(), String> {
    let easing = take_flag(&mut args, "--easing").unwrap_or_else(|| "linear".into());
    if args.len() != 6 {
        return Err(
            "usage: rsmotion keyframe <project> <element-id> <property> <time_ms> <value> [--easing <name>] <out>"
                .into(),
        );
    }
    let mut scene = load(&args[0])?;
    let element_id = &args[1];
    let prop = &args[2];
    let time_ms: i64 = args[3].parse().map_err(|_| "time_ms must be an integer")?;
    let value: f32 = args[4].parse().map_err(|_| "value must be a number")?;
    let out = &args[5];

    if !ALL_PROPS.contains(&prop.as_str()) {
        return Err(format!("unknown property '{prop}'; see `rsmotion props`"));
    }
    let elem = scene
        .element_mut(element_id)
        .ok_or_else(|| format!("element '{element_id}' not found"))?;
    let anim: &mut Animator = elem.animator_mut(prop).unwrap();
    if let Some(existing) = anim.keyframes.iter_mut().find(|k| k.time_ms == time_ms) {
        existing.value = value;
        existing.easing = easing;
    } else {
        anim.keyframes.push(Keyframe {
            time_ms,
            value,
            easing,
        });
        anim.keyframes.sort_by_key(|k| k.time_ms);
    }
    write_back(&scene, out)?;
    println!("updated {element_id}.{prop} @ {time_ms}ms = {value} -> {out}");
    Ok(())
}

/// Serialize the scene back to XML (canonical dialect).
fn write_back(scene: &Scene, out: &str) -> Result<(), String> {
    let mut s = String::new();
    s.push_str(&format!(
        "<scene width=\"{}\" height=\"{}\" duration=\"{}\" fps=\"{}\" background=\"#{:02x}{:02x}{:02x}\">\n",
        scene.width, scene.height, scene.duration_ms, scene.fps,
        scene.background.0, scene.background.1, scene.background.2
    ));
    for e in &scene.root.children {
        write_element(&mut s, e, 1);
    }
    s.push_str("</scene>\n");
    std::fs::write(out, s).map_err(|e| format!("{out}: {e}"))?;
    Ok(())
}

fn write_element(s: &mut String, e: &Element, depth: usize) {
    let pad = "  ".repeat(depth);
    let ty = match e.element_type {
        ElementType::Group => "group",
        ElementType::Rectangle => "rect",
        ElementType::Ellipse => "ellipse",
        ElementType::Text => "text",
        ElementType::Media => "media",
        ElementType::Path => "path",
        ElementType::SceneRef => "scene",
        ElementType::Camera => "camera",
    };
    s.push_str(&format!(
        "{pad}<element id=\"{}\" type=\"{ty}\" width=\"{}\" height=\"{}\" fill=\"#{:02x}{:02x}{:02x}{:02x}\"",
        e.id, e.width, e.height, e.fill.0, e.fill.1, e.fill.2, e.fill.3
    ));
    if e.corner_radius > 0.0 {
        s.push_str(&format!(" cornerRadius=\"{}\"", e.corner_radius));
    }
    if !e.text.is_empty() {
        s.push_str(&format!(" text=\"{}\"", e.text.replace('"', "&quot;")));
    }
    let animated: Vec<(&str, &Animator)> = ALL_PROPS
        .iter()
        .filter_map(|p| e.animator(p).filter(|a| a.is_animated()).map(|a| (*p, a)))
        .collect();
    if animated.is_empty() {
        s.push_str("/>\n");
        return;
    }
    s.push_str(">\n");
    for (prop, anim) in animated {
        s.push_str(&format!("{pad}  <animator property=\"{prop}\">\n"));
        for k in &anim.keyframes {
            s.push_str(&format!(
                "{pad}    <keyframe time=\"{}\" value=\"{}\" easing=\"{}\"/>\n",
                k.time_ms, k.value, k.easing
            ));
        }
        s.push_str(&format!("{pad}  </animator>\n"));
    }
    s.push_str(&format!("{pad}</element>\n"));
}

fn cmd_info(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        return Err("usage: rsmotion info <project>".into());
    }
    let scene = load(&args[0])?;
    println!(
        "scene {}x{} @ {}ms ({} fps), background #{:02x}{:02x}{:02x}",
        scene.width,
        scene.height,
        scene.duration_ms,
        scene.fps,
        scene.background.0,
        scene.background.1,
        scene.background.2
    );
    let mut stack: Vec<(usize, &Element)> =
        scene.root.children.iter().map(|e| (0usize, e)).collect();
    while let Some((depth, e)) = stack.pop() {
        let animated: Vec<&str> = ALL_PROPS
            .iter()
            .copied()
            .filter(|p| e.animator(p).is_some_and(|a| a.is_animated()))
            .collect();
        println!(
            "{:indent$}- {} ({:?}) animated: [{}]",
            "",
            e.id,
            e.element_type,
            animated.join(", "),
            indent = depth * 2 + 2
        );
        for c in &e.children {
            stack.push((depth + 1, c));
        }
    }
    Ok(())
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        return Err("usage: rsmotion validate <project>".into());
    }
    let scene = load(&args[0])?;
    let mut errors = Vec::new();
    if scene.duration_ms <= 0 {
        errors.push("duration must be positive".to_string());
    }
    fn walk(e: &Element, errors: &mut Vec<String>) {
        for prop in ALL_PROPS {
            if let Some(a) = e.animator(prop) {
                let mut prev = i64::MIN;
                for k in &a.keyframes {
                    if k.time_ms < prev {
                        errors.push(format!("{}:{} keyframes out of order", e.id, prop));
                    }
                    prev = k.time_ms;
                    if !k.value.is_finite() {
                        errors.push(format!("{}:{} non-finite value", e.id, prop));
                    }
                }
            }
        }
        e.children.iter().for_each(|c| walk(c, errors));
    }
    walk(&scene.root, &mut errors);
    if errors.is_empty() {
        println!(
            "ok: {}x{} {}ms, {} top-level elements",
            scene.width,
            scene.height,
            scene.duration_ms,
            scene.root.children.len()
        );
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn cmd_new(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        return Err("usage: rsmotion new <out.(xml|json)>".into());
    }
    let out = PathBuf::from(&args[0]);
    let is_json = out.extension().and_then(|e| e.to_str()) == Some("json");
    let content = if is_json { DEMO_JSON } else { DEMO_XML };
    std::fs::write(&out, content).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("wrote demo project {}", out.display());
    Ok(())
}

const DEMO_XML: &str = r##"<scene width="1080" height="1080" duration="2000" fps="30" background="#0d1117">
  <element id="card" type="rect" width="420" height="420" cornerRadius="48" fill="#d97757">
    <animator property="position_x" easing="out_cubic">
      <keyframe time="0" value="-540"/>
      <keyframe time="1200" value="0"/>
    </animator>
    <animator property="rotation" easing="out_bounce">
      <keyframe time="0" value="-45"/>
      <keyframe time="1400" value="0"/>
    </animator>
    <animator property="scale_x" easing="out_elastic">
      <keyframe time="300" value="0.2"/>
      <keyframe time="1800" value="1"/>
    </animator>
    <animator property="scale_y" easing="out_elastic">
      <keyframe time="300" value="0.2"/>
      <keyframe time="1800" value="1"/>
    </animator>
  </element>
  <element id="dot" type="ellipse" width="120" height="120" fill="#4da3ff" y="-220">
    <animator property="position_x" easing="in_out_sine">
      <keyframe time="0" value="-300"/>
      <keyframe time="1000" value="300"/>
      <keyframe time="2000" value="-300"/>
    </animator>
    <animator property="opacity">
      <keyframe time="0" value="0.3"/>
      <keyframe time="1000" value="1"/>
    </animator>
  </element>
  <element id="title" type="text" text="RS MOTION" fontSize="96" textColor="#f0f6fc" y="320" fill="#f0f6fc">
    <animator property="opacity" easing="smoothstep">
      <keyframe time="400" value="0"/>
      <keyframe time="1500" value="1"/>
    </animator>
  </element>
</scene>
"##;

const DEMO_JSON: &str = r##"{
  "scene": {"width": 1080, "height": 1080, "duration": 2000, "fps": 30, "background": "#0d1117"},
  "elements": [
    {"id": "card", "type": "rect", "width": 420, "height": 420, "cornerRadius": 48, "fill": "#d97757",
     "position_x": [{"time": 0, "value": -540}, {"time": 1200, "value": 0, "easing": "out_cubic"}],
     "rotation":   [{"time": 0, "value": -45},  {"time": 1400, "value": 0, "easing": "out_bounce"}]},
    {"id": "dot", "type": "ellipse", "width": 120, "height": 120, "fill": "#4da3ff", "position_y": -220,
     "position_x": [{"time": 0, "value": -300}, {"time": 1000, "value": 300}, {"time": 2000, "value": -300, "easing": "in_out_sine"}]},
    {"id": "title", "type": "text", "text": "RS MOTION", "fontSize": 96, "textColor": "#f0f6fc", "position_y": 320,
     "opacity": [{"time": 400, "value": 0}, {"time": 1500, "value": 1, "easing": "smoothstep"}]}
  ]
}
"##;
