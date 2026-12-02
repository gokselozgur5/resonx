//! Zero-allocation no_std Mid/Side stereo width and balance processor.

use crate::math::clamp_f32;

const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const DEFAULT_WIDTH: f32 = 1.0;
const MIN_BALANCE: f32 = -1.0;
const MAX_BALANCE: f32 = 1.0;
const DEFAULT_BALANCE: f32 = 0.0;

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
    if sample.is_finite() && sample != 0.0 {
        sample
    } else {
        0.0
    }
}

#[inline]
fn balance_gains(balance: f32) -> (f32, f32) {
    (
        clamp_f32(1.0 - balance, 0.0, 1.0),
        clamp_f32(1.0 + balance, 0.0, 1.0),
    )
}

/// Zero-allocation Mid/Side stereo width and output balance processor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoWidth {
    width: f32,
    balance: f32,
}

impl StereoWidth {
    /// Creates a unity stereo width processor (`width = 1.0`, `balance = 0.0`).
    pub fn new() -> Self {
        Self::with_params(DEFAULT_WIDTH, DEFAULT_BALANCE)
    }

    /// Creates a stereo width processor with clamped `width` (`0.0..=2.0`) and `balance` (`-1.0..=1.0`).
    pub fn with_params(width: f32, balance: f32) -> Self {
        Self {
            width: sanitize_param(width, MIN_WIDTH, MAX_WIDTH, DEFAULT_WIDTH),
            balance: sanitize_param(balance, MIN_BALANCE, MAX_BALANCE, DEFAULT_BALANCE),
        }
    }

    /// Returns the Mid/Side stereo width multiplier in `0.0..=2.0`.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Returns the stereo output balance in `-1.0..=1.0` (`-1.0` left, `1.0` right).
    pub fn balance(&self) -> f32 {
        self.balance
    }

    /// Sets stereo width clamped to `0.0..=2.0`, defaulting to `1.0` on `NaN`.
    pub fn set_width(&mut self, width: f32) {
        self.width = sanitize_param(width, MIN_WIDTH, MAX_WIDTH, DEFAULT_WIDTH);
    }

    /// Sets stereo balance clamped to `-1.0..=1.0`, defaulting to `0.0` on `NaN`.
    pub fn set_balance(&mut self, balance: f32) {
        self.balance = sanitize_param(balance, MIN_BALANCE, MAX_BALANCE, DEFAULT_BALANCE);
    }

    /// Processes a single stereo frame using Mid/Side encoding and output balance.
    #[inline]
    pub fn process_frame(&self, left: f32, right: f32) -> (f32, f32) {
        let half_l = 0.5 * sanitize_sample(left);
        let half_r = 0.5 * sanitize_sample(right);
        let mid = half_l + half_r;
        let side = (half_l - half_r) * self.width;
        let (gain_l, gain_r) = balance_gains(self.balance);
        (
            sanitize_sample((mid + side) * gain_l),
            sanitize_sample((mid - side) * gain_r),
        )
    }

    /// Processes stereo audio buffers in place without allocating.
    pub fn process_block(&self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
    }
}

impl Default for StereoWidth {
    fn default() -> Self {
        Self::new()
    }
}
