//! Zero-allocation no_std 4-stage allpass phaser modulator.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_RATE_HZ: f32 = 0.6;
const DEFAULT_MIN_FREQ_HZ: f32 = 300.0;
const DEFAULT_MAX_FREQ_HZ: f32 = 3000.0;
const DEFAULT_FEEDBACK: f32 = 0.4;
const DEFAULT_MIX: f32 = 0.5;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

/// Zero-allocation 4-stage first-order allpass phaser with LFO sweep and feedback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phaser {
    sample_rate_hz: f32,
    rate_hz: f32,
    min_freq_hz: f32,
    max_freq_hz: f32,
    feedback: f32,
    mix: f32,
}

impl Phaser {
    /// Creates a 4-stage phaser with default modulation and mix settings at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            min_freq_hz: DEFAULT_MIN_FREQ_HZ,
            max_freq_hz: DEFAULT_MAX_FREQ_HZ,
            feedback: DEFAULT_FEEDBACK,
            mix: DEFAULT_MIX,
        }
    }
}
