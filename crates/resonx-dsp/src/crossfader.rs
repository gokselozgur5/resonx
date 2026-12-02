//! Zero-allocation no_std A/B audio crossfader with linear and equal-power curves.

use crate::math::{clamp_f32, fast_cos, fast_sin, HALF_PI};

const DEFAULT_POSITION: f32 = 0.5;
const MIN_POSITION: f32 = 0.0;
const MAX_POSITION: f32 = 1.0;

#[inline]
fn sanitize_position(position: f32) -> f32 {
    let raw = if position.is_nan() {
        DEFAULT_POSITION
    } else {
        position
    };
    let clamped = clamp_f32(raw, MIN_POSITION, MAX_POSITION);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

#[inline]
fn compute_gains(curve: CrossfadeCurve, position: f32) -> (f32, f32) {
    if position <= 0.0 {
        return (1.0, 0.0);
    }
    if position >= 1.0 {
        return (0.0, 1.0);
    }
    match curve {
        CrossfadeCurve::Linear => (1.0 - position, position),
        CrossfadeCurve::EqualPower => {
            let theta = position * HALF_PI;
            (
                clamp_f32(fast_cos(theta), 0.0, 1.0),
                clamp_f32(fast_sin(theta), 0.0, 1.0),
            )
        }
    }
}

/// Gain response curve used when crossfading between inputs A and B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurve {
    /// Linear amplitude blend (`gain_a = 1 - pos`, `gain_b = pos`).
    Linear,
    /// Constant-power cosine/sine blend (`gain_a = cos(pos * pi/2)`, `gain_b = sin(pos * pi/2)`).
    #[default]
    EqualPower,
}

/// Zero-allocation A/B signal crossfader with cached linear or equal-power gains.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossfader {
    curve: CrossfadeCurve,
    position: f32,
    gain_a: f32,
    gain_b: f32,
}
