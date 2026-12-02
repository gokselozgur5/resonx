//! Zero-allocation no_std stepped sample-and-hold modulator.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 4.0;
const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn sanitize_seed(seed: u64) -> u64 {
    if seed == 0 {
        DEFAULT_SEED
    } else {
        seed
    }
}

/// Zero-allocation deterministic stepped sample-and-hold modulator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleAndHold {
    sample_rate_hz: f32,
    rate_hz: f32,
    seed: u64,
    rng_state: u64,
    samples_until_step: f32,
    value: f32,
}

impl SampleAndHold {
    /// Creates a sample-and-hold modulator (`4.0` Hz default rate) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32, seed: u64) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        let seed = sanitize_seed(seed);
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            seed,
            rng_state: seed,
            samples_until_step: 0.0,
            value: 0.0,
        }
    }
}
