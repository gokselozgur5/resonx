//! Zero-allocation no_std damped feedback comb filter.

use crate::math::clamp_f32;

const MIN_DELAY_SAMPLES: f32 = 1.0;
const MIN_FEEDBACK: f32 = -0.995;
const MAX_FEEDBACK: f32 = 0.995;
const DEFAULT_FEEDBACK: f32 = 0.7;
const MIN_DAMPING: f32 = 0.0;
const MAX_DAMPING: f32 = 1.0;
const DEFAULT_DAMPING: f32 = 0.2;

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
fn default_delay<const N: usize>() -> f32 {
    clamp_f32((N / 2) as f32, MIN_DELAY_SAMPLES, max_delay::<N>())
}

/// Fixed-capacity zero-allocation damped feedback comb filter.
#[derive(Debug, Clone, PartialEq)]
pub struct CombFilter<const N: usize> {
    buffer: [f32; N],
    write_idx: usize,
    delay_samples: f32,
    feedback: f32,
    damping: f32,
    filter_store: f32,
}

impl<const N: usize> CombFilter<N> {
    /// Creates a damped comb filter with half-capacity delay, `0.7` feedback, and `0.2` damping.
    pub fn new() -> Self {
        Self {
            buffer: [0.0; N],
            write_idx: 0,
            delay_samples: default_delay::<N>(),
            feedback: DEFAULT_FEEDBACK,
            damping: DEFAULT_DAMPING,
            filter_store: 0.0,
        }
    }

    /// Returns the delay length in samples (`1.0..=(N - 1).max(1)`).
    pub fn delay_samples(&self) -> f32 {
        self.delay_samples
    }

    /// Returns the feedback gain in `-0.995..=0.995`.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the high-frequency damping factor in `0.0..=1.0`.
    pub fn damping(&self) -> f32 {
        self.damping
    }

    /// Sets fractional delay length clamped to `1.0..=(N - 1).max(1)`, defaulting on `NaN`.
    pub fn set_delay_samples(&mut self, delay_samples: f32) {
        self.delay_samples = sanitize_param(
            delay_samples,
            MIN_DELAY_SAMPLES,
            max_delay::<N>(),
            default_delay::<N>(),
        );
    }

    /// Sets feedback gain clamped to `-0.995..=0.995`, defaulting on `NaN`.
    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = sanitize_param(feedback, MIN_FEEDBACK, MAX_FEEDBACK, DEFAULT_FEEDBACK);
    }

    /// Sets high-frequency damping factor clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_damping(&mut self, damping: f32) {
        self.damping = sanitize_param(damping, MIN_DAMPING, MAX_DAMPING, DEFAULT_DAMPING);
    }

    /// Clears the delay buffer and damping filter state without altering parameters.
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.filter_store = 0.0;
    }
}

impl<const N: usize> Default for CombFilter<N> {
    fn default() -> Self {
        Self::new()
    }
}
