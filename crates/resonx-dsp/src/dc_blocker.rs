//! Zero-allocation no_std first-order DC offset blocker.

use crate::math::clamp_f32;

const MIN_POLE: f32 = 0.90;
const MAX_POLE: f32 = 0.9995;
const DEFAULT_POLE: f32 = 0.995;

#[inline]
fn sanitize_pole(pole: f32) -> f32 {
    let valid = if pole.is_nan() { DEFAULT_POLE } else { pole };
    clamp_f32(valid, MIN_POLE, MAX_POLE)
}

/// First-order recursive DC blocker (`y[n] = x[n] - x[n-1] + r * y[n-1]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlocker {
    pole: f32,
    prev_input: f32,
    prev_output: f32,
}

impl DcBlocker {
    /// Creates a DC blocker with the default pole (`0.995`).
    pub fn new() -> Self {
        Self::with_pole(DEFAULT_POLE)
    }

    /// Creates a DC blocker with `pole` clamped to `0.90..=0.9995`, defaulting on `NaN`.
    pub fn with_pole(pole: f32) -> Self {
        Self {
            pole: sanitize_pole(pole),
            prev_input: 0.0,
            prev_output: 0.0,
        }
    }

    /// Returns the recursive feedback pole `r` in `0.90..=0.9995`.
    pub fn pole(&self) -> f32 {
        self.pole
    }

    /// Sets the feedback pole clamped to `0.90..=0.9995`, defaulting on `NaN`.
    pub fn set_pole(&mut self, pole: f32) {
        self.pole = sanitize_pole(pole);
    }
}

impl Default for DcBlocker {
    fn default() -> Self {
        Self::new()
    }
}
