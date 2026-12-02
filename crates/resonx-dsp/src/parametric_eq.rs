//! Zero-allocation no_std peaking parametric EQ biquad band.

use crate::math::{abs_f32, clamp_f32, db_to_linear, fast_cos, fast_sin, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_FREQ_HZ: f32 = 1_000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 20_000.0;
const DEFAULT_Q: f32 = 1.0;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 20.0;
const DEFAULT_GAIN_DB: f32 = 0.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

/// Zero-allocation peaking parametric EQ biquad band (Audio EQ Cookbook).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParametricBand {
    sample_rate_hz: f32,
    freq_hz: f32,
    q: f32,
    gain_db: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl ParametricBand {
    /// Creates a flat peaking EQ band (`1000.0` Hz, `Q = 1.0`, `0.0` dB) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            freq_hz: DEFAULT_FREQ_HZ,
            q: DEFAULT_Q,
            gain_db: DEFAULT_GAIN_DB,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Default for ParametricBand {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
