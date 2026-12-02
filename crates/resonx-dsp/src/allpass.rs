//! Zero-allocation no_std 2nd-order Audio EQ Cookbook allpass filter.

use crate::math::{abs_f32, clamp_f32, fast_cos, fast_sin, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_FREQ_HZ: f32 = 1_000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 20_000.0;
const DEFAULT_Q: f32 = 0.7071;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 20.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && abs_f32(sample) >= 1e-30 {
        sample
    } else {
        0.0
    }
}

/// Zero-allocation 2nd-order Audio EQ Cookbook allpass biquad filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadAllpass {
    sample_rate_hz: f32,
    freq_hz: f32,
    q: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

#[inline]
fn compute_coeffs(sample_rate_hz: f32, freq_hz: f32, q: f32) -> (f32, f32, f32, f32, f32) {
    let eff_freq = clamp_f32(freq_hz, 0.1, sample_rate_hz * 0.49);
    let omega = TAU * eff_freq / sample_rate_hz;
    let cos_w = fast_cos(omega);
    let sin_w = fast_sin(omega).max(0.0);
    let alpha = sin_w / (2.0 * q);
    let inv_a0 = 1.0 / (1.0 + alpha);
    let b0_a2 = (1.0 - alpha) * inv_a0;
    let b1_a1 = (-2.0 * cos_w) * inv_a0;
    (b0_a2, b1_a1, 1.0, b1_a1, b0_a2)
}
