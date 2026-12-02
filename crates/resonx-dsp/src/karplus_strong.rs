//! Zero-allocation no_std Karplus-Strong plucked-string synthesizer voice.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_DECAY: f32 = 0.992;
const DEFAULT_DAMPING: f32 = 0.3;
const DEFAULT_FREQ_HZ: f32 = 440.0;
const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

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

impl<const N: usize> KarplusStrong<N> {
    /// Creates a Karplus-Strong voice with `0.992` decay and `0.3` damping.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            buffer: [0.0; N],
            write_idx: 0,
            sample_rate_hz: sr,
            decay: DEFAULT_DECAY,
            damping: DEFAULT_DAMPING,
            freq_hz: DEFAULT_FREQ_HZ,
            delay_samples: compute_delay::<N>(sr, DEFAULT_FREQ_HZ),
            prev_delayed: 0.0,
            rng_state: DEFAULT_SEED,
            burst_remaining: 0,
            burst_velocity: 0.0,
        }
    }
}

impl<const N: usize> Default for KarplusStrong<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
