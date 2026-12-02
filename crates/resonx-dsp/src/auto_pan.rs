//! Zero-allocation no_std constant-power stereo LFO auto-panner.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 1.0;
const DEFAULT_DEPTH: f32 = 1.0;
const DEFAULT_CENTER_PAN: f32 = 0.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

/// Zero-allocation constant-power stereo auto-panner modulated by a sine LFO.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPan {
    sample_rate_hz: f32,
    rate_hz: f32,
    depth: f32,
    center_pan: f32,
    lfo_phase: f32,
    phase_inc: f32,
}

impl AutoPan {
    /// Creates an auto-panner (`1.0` Hz rate, `1.0` depth, `0.0` center) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            depth: DEFAULT_DEPTH,
            center_pan: DEFAULT_CENTER_PAN,
            lfo_phase: 0.0,
            phase_inc: DEFAULT_RATE_HZ / sr,
        }
    }
}

impl Default for AutoPan {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
