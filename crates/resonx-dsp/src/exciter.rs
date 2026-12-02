//! Zero-allocation no_std high-frequency harmonic exciter for air and presence.

use crate::math::{clamp_f32, fast_cos, fast_sin, PI};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_CUTOFF_HZ: f32 = 3_500.0;
const MIN_CUTOFF_HZ: f32 = 1_000.0;
const MAX_CUTOFF_HZ: f32 = 12_000.0;
const DEFAULT_DRIVE: f32 = 2.5;
const MIN_DRIVE: f32 = 1.0;
const MAX_DRIVE: f32 = 8.0;
const DEFAULT_MIX: f32 = 0.3;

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
fn compute_hpf_coeffs(sample_rate_hz: f32, cutoff_hz: f32) -> (f32, f32) {
    let eff = clamp_f32(cutoff_hz, 0.1, sample_rate_hz * 0.49);
    let angle = PI * eff / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let w = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    let k = 1.0 / (1.0 + w);
    (k, (1.0 - w) * k)
}

/// Zero-allocation high-frequency harmonic exciter with asymmetric soft saturation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicExciter {
    sample_rate_hz: f32,
    cutoff_hz: f32,
    drive: f32,
    mix: f32,
    hp_k: f32,
    hp_p: f32,
    hp_z1: f32,
    prev_sat: f32,
    prev_dc: f32,
}
