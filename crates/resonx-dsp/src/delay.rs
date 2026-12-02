//! Zero-allocation stereo feedback delay with ping-pong cross-feed and damping.

use crate::math::clamp_f32;

const MAX_FEEDBACK: f32 = 0.98;
const DEFAULT_FEEDBACK: f32 = 0.4;
const DEFAULT_MIX: f32 = 0.5;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            max
        } else {
            min
        }
    } else {
        clamp_f32(value, min, max)
    }
}

/// Fixed-capacity zero-allocation stereo delay line with ping-pong and damping.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
pub struct StereoDelay<const N: usize> {
    left_buf: [f32; N],
    right_buf: [f32; N],
    write_idx: usize,
    delay_samples: usize,
    feedback: f32,
    cross_feed: f32,
    damping: f32,
    mix: f32,
    lp_left: f32,
    lp_right: f32,
}

impl<const N: usize> StereoDelay<N> {
    /// Creates a stereo delay initialized to half-capacity delay and clean feedback.
    pub fn new() -> Self {
        Self {
            left_buf: [0.0; N],
            right_buf: [0.0; N],
            write_idx: 0,
            delay_samples: if N == 0 { 0 } else { (N / 2).max(1) },
            feedback: DEFAULT_FEEDBACK,
            cross_feed: 0.0,
            damping: 0.0,
            mix: DEFAULT_MIX,
            lp_left: 0.0,
            lp_right: 0.0,
        }
    }

    /// Returns the active delay length in samples.
    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    /// Returns the feedback amount in `0.0..=0.98`.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the stereo ping-pong cross-feed amount in `0.0..=1.0`.
    pub fn cross_feed(&self) -> f32 {
        self.cross_feed
    }

    /// Returns the feedback low-pass damping factor in `0.0..=1.0`.
    pub fn damping(&self) -> f32 {
        self.damping
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets delay length in samples clamped to `1..=N` (or `0` when `N == 0`).
    pub fn set_delay_samples(&mut self, samples: usize) {
        self.delay_samples = if N == 0 { 0 } else { samples.clamp(1, N) };
    }

    /// Sets feedback amount clamped to `0.0..=0.98`, defaulting on `NaN`.
    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = sanitize_param(feedback, 0.0, MAX_FEEDBACK, DEFAULT_FEEDBACK);
    }

    /// Sets ping-pong cross-feed clamped to `0.0..=1.0`, defaulting to `0.0` on `NaN`.
    pub fn set_cross_feed(&mut self, cross_feed: f32) {
        self.cross_feed = sanitize_param(cross_feed, 0.0, 1.0, 0.0);
    }

    /// Sets feedback damping factor clamped to `0.0..=1.0`, defaulting to `0.0` on `NaN`.
    pub fn set_damping(&mut self, damping: f32) {
        self.damping = sanitize_param(damping, 0.0, 1.0, 0.0);
    }

    /// Sets dry/wet mix clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Clears delay buffers and damping state without altering parameters.
    pub fn reset(&mut self) {
        self.left_buf.fill(0.0);
        self.right_buf.fill(0.0);
        self.write_idx = 0;
        self.lp_left = 0.0;
        self.lp_right = 0.0;
    }
}

impl<const N: usize> Default for StereoDelay<N> {
    fn default() -> Self {
        Self::new()
    }
}
