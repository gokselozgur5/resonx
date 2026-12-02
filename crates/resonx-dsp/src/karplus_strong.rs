//! Zero-allocation no_std Karplus-Strong plucked-string synthesizer voice.

use crate::math::clamp_f32;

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
fn max_delay<const N: usize>() -> f32 {
    N.saturating_sub(1).max(1) as f32
}

#[inline]
fn compute_delay<const N: usize>(sample_rate_hz: f32, freq_hz: f32) -> f32 {
    clamp_f32(sample_rate_hz / freq_hz, 1.0, max_delay::<N>())
}

/// Fixed-capacity zero-allocation Karplus-Strong plucked-string voice.
#[derive(Debug, Clone, PartialEq)]
pub struct KarplusStrong<const N: usize> {
    buffer: [f32; N],
    write_idx: usize,
    sample_rate_hz: f32,
    decay: f32,
    damping: f32,
    freq_hz: f32,
    delay_samples: f32,
    prev_delayed: f32,
    rng_state: u64,
    burst_remaining: usize,
    burst_velocity: f32,
}
