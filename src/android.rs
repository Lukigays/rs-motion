#![allow(non_snake_case)]

//! Android shell for rsmotion.
//!
//! The heavy lifting (parsing + rendering) lives in the same crate as the CLI.
//! This module exposes a minimal JNI surface so an Android `Activity` can:
//!
//! ```kotlin
//! external fun renderProject(xml: String, tMs: Int, outPath: String): Boolean
//! external fun renderProjectGif(xml: String, delayMs: Int, scale: Float, outPath: String): Int
//! external fun engineVersion(): String
//!
//! companion object {
//!     init { System.loadLibrary("rsmotion") }
//! }
//! ```
//!
//! Rendering writes straight to a file path the app passes in, which avoids
//! shipping a Bitmap bridge for the first milestone.

use jni::objects::{JString, JValue};
use jni::sys::{jboolean, jfloat, jint, JNI_TRUE};
use jni::JNIEnv;

use crate::{gifenc, project};

fn jstring_to_rust(env: &mut JNIEnv, s: &JString) -> Option<String> {
    env.get_string(s).ok().map(|s| s.into())
}

/// Render a single frame of `xml` at `t_ms` to a PNG at `out_path`.
#[no_mangle]
pub extern "system" fn Java_ai_rustanything_rsmotion_NativeBridge_renderProject(
    mut env: JNIEnv,
    _class: jni::objects::JClass,
    xml: JString,
    t_ms: jint,
    out_path: JString,
) -> jboolean {
    let Some(xml) = jstring_to_rust(&mut env, &xml) else {
        return 0;
    };
    let Some(out_path) = jstring_to_rust(&mut env, &out_path) else {
        return 0;
    };
    let result = project::load_str(&xml)
        .and_then(|scene| gifenc::render_png(&scene, t_ms as i64, std::path::Path::new(&out_path)));
    match result {
        Ok(()) => JNI_TRUE as jboolean,
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", e);
            0
        }
    }
}

/// Render the whole animation as a GIF. Returns the frame count, or -1 on error.
#[no_mangle]
pub extern "system" fn Java_ai_rustanything_rsmotion_NativeBridge_renderProjectGif(
    mut env: JNIEnv,
    _class: jni::objects::JClass,
    xml: JString,
    delay_ms: jint,
    scale: jfloat,
    out_path: JString,
) -> jint {
    let Some(xml) = jstring_to_rust(&mut env, &xml) else {
        return -1;
    };
    let Some(out_path) = jstring_to_rust(&mut env, &out_path) else {
        return -1;
    };
    let result = project::load_str(&xml).and_then(|scene| {
        let opts = gifenc::GifOptions {
            delay_ms: delay_ms.max(10) as u32,
            max_frames: 600,
            scale,
        };
        let mut buf = Vec::new();
        let n = gifenc::render_gif(&scene, &opts, &mut buf)?;
        std::fs::write(&out_path, &buf).map_err(|e| format!("{out_path}: {e}"))?;
        Ok(n)
    });
    match result {
        Ok(n) => n as jint,
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", e);
            -1
        }
    }
}

/// Engine version string for About screens and logs.
#[no_mangle]
pub extern "system" fn Java_ai_rustanything_rsmotion_NativeBridge_engineVersion(
    mut env: JNIEnv,
    _class: jni::objects::JClass,
) -> jni::sys::jstring {
    let v = format!("rsmotion {}", env!("CARGO_PKG_VERSION"));
    match env.new_string(v) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

// Silence unused-import warnings when the `android` feature compiles on host
// for `cargo check` (jni is only pulled in with the feature).
#[allow(dead_code)]
fn _touch(_: JValue) {}
