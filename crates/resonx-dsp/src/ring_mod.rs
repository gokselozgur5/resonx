//! Zero-allocation no_std ring modulator with sine carrier oscillator.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_CARRIER_HZ: f32 = 440.0;
const DEFAULT_MIX: f32 = 1.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

/// Zero-allocation ring modulator multiplying input with an internal sine carrier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModulator {
    sample_rate_hz: f32,
    carrier_hz: f32,
    mix: f32,
    phase: f32,
    phase_inc: f32,
}

impl RingModulator {
    /// Creates a ring modulator with defaults (`440.0` Hz carrier, `1.0` mix) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            carrier_hz: DEFAULT_CARRIER_HZ,
            mix: DEFAULT_MIX,
            phase: 0.0,
            phase_inc: DEFAULT_CARRIER_HZ / sr,
        }
    }
}

impl Default for RingModulator {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
