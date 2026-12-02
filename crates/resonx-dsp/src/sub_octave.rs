//! Zero-allocation no_std analog-style sub-octave frequency divider.

use crate::math::{clamp_f32, fast_exp2, TAU};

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
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let decay = -core::f32::consts::LOG2_E / ((time_ms * 0.001) * sample_rate_hz);
    clamp_f32(fast_exp2(decay), 0.0, 0.999_999_9)
}

#[inline]
fn smooth_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let decay = -core::f32::consts::LOG2_E * TAU * cutoff_hz / sample_rate_hz;
    clamp_f32(fast_exp2(decay), 0.0, 0.999_999_9)
}

/// Zero-allocation analog-style `-1`/`-2` octave flip-flop frequency divider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubOctave {
    sample_rate_hz: f32,
    sub1_level: f32,
    sub2_level: f32,
    dry_level: f32,
    prev_input: f32,
    sub1_high: bool,
    sub2_high: bool,
    env: f32,
    sub1_lp: f32,
    sub2_lp: f32,
    attack_coeff: f32,
    release_coeff: f32,
    smooth_coeff: f32,
}
