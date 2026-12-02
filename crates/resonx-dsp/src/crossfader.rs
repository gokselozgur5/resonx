//! Zero-allocation no_std A/B audio crossfader with linear and equal-power curves.

const DEFAULT_POSITION: f32 = 0.5;
const MIN_POSITION: f32 = 0.0;
const MAX_POSITION: f32 = 1.0;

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
