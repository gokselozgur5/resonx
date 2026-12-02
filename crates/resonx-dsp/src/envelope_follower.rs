//! Zero-allocation no_std peak envelope follower.

use crate::math::{clamp_f32, fast_exp2};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_ATTACK_MS: f32 = 5.0;
const DEFAULT_RELEASE_MS: f32 = 50.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let decay = -core::f32::consts::LOG2_E / ((time_ms * 0.001) * sample_rate_hz);
    clamp_f32(fast_exp2(decay), 0.0, 0.999_999_9)
}

/// Zero-allocation peak envelope follower with independent attack and release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFollower {
    sample_rate_hz: f32,
    attack_ms: f32,
    release_ms: f32,
    level: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl EnvelopeFollower {
    /// Creates an envelope follower with default timing at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            level: 0.0,
            attack_coeff: time_coeff(DEFAULT_ATTACK_MS, sr),
            release_coeff: time_coeff(DEFAULT_RELEASE_MS, sr),
        }
    }
}
