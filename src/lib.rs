//! rsmotion — motion-graphics engine core (library target).
//!
//! The CLI lives in `src/bin/rsmotion.rs`; the Android JNI bridge is exposed
//! with the `android` feature. All heavy logic is here so both consumers share
//! one implementation.

#[cfg(feature = "android")]
pub mod android;
pub mod easing;
pub mod effects;
pub mod font;
pub mod gifenc;
pub mod json;
pub mod path;
pub mod project;
pub mod render;
pub mod scene;
pub mod xml;
