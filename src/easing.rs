//! Easing functions, mirroring the easing families observed in Alight Motion's
//! `app.motion.easing` package (Linear, Step, CubicBezier, Bounce, Elastic,
//! Cyclic, Random, Reversed).

/// Evaluate a normalized easing curve at `t` (0..=1 input, may overshoot output).
pub fn ease(name: &str, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match name {
        "linear" => t,
        "in_quad" => t * t,
        "out_quad" => 1.0 - (1.0 - t) * (1.0 - t),
        "in_out_quad" => {
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
            }
        }
        "in_cubic" => t * t * t,
        "out_cubic" => 1.0 - (1.0 - t).powi(3),
        "in_out_cubic" => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        "in_out_sine" => -(std::f32::consts::PI * t).cos() / 2.0 + 0.5,
        "smoothstep" => t * t * (3.0 - 2.0 * t),
        "in_bounce" => 1.0 - out_bounce(1.0 - t),
        "out_bounce" => out_bounce(t),
        "in_out_bounce" => {
            if t < 0.5 {
                (1.0 - out_bounce(1.0 - 2.0 * t)) / 2.0
            } else {
                (1.0 + out_bounce(2.0 * t - 1.0)) / 2.0
            }
        }
        "out_elastic" => {
            if t <= 0.0 {
                0.0
            } else if t >= 1.0 {
                1.0
            } else {
                let c4 = (2.0 * std::f32::consts::PI) / 3.0;
                (2.0f32).powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
            }
        }
        "cyclic" => t - (2.0 * std::f32::consts::PI * t).sin() / (2.0 * std::f32::consts::PI),
        // Alight's RandomEasing: deterministic pseudo-noise seeded per call site;
        // we use a fixed smooth hash so renders stay reproducible.
        "random" => {
            let x = t * 12.9898f32;
            (x.sin() * 43758.546).fract().abs().min(1.0)
        }
        "reversed" => 1.0 - t,
        // Unknown name: behave like linear rather than failing the render.
        _ => t,
    }
}

fn out_bounce(t: f32) -> f32 {
    const N1: f32 = 7.5625;
    const D1: f32 = 2.75;
    if t < 1.0 / D1 {
        N1 * t * t
    } else if t < 2.0 / D1 {
        let t = t - 1.5 / D1;
        N1 * t * t + 0.75
    } else if t < 2.5 / D1 {
        let t = t - 2.25 / D1;
        N1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / D1;
        N1 * t * t + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::ease;

    #[test]
    fn endpoints_stay_fixed() {
        for n in [
            "linear",
            "in_quad",
            "out_bounce",
            "out_elastic",
            "random",
            "cyclic",
        ] {
            assert!((ease(n, 0.0) - 0.0).abs() < 1e-3, "{n} at 0");
        }
        for n in [
            "linear",
            "in_quad",
            "out_quad",
            "out_bounce",
            "out_elastic",
            "smoothstep",
        ] {
            assert!((ease(n, 1.0) - 1.0).abs() < 1e-3, "{n} at 1");
        }
    }

    #[test]
    fn monotone_where_expected() {
        let mut prev = -1.0;
        for i in 0..=100 {
            let v = ease("in_out_cubic", i as f32 / 100.0);
            assert!(v >= prev - 1e-6);
            prev = v;
        }
    }
}
