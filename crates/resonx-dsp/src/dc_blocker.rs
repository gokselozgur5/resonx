//! Zero-allocation no_std first-order DC offset blocker.

use crate::math::{abs_f32, clamp_f32};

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

    /// Resets the filter delay state without altering the configured pole.
    pub fn reset(&mut self) {
        self.prev_input = 0.0;
        self.prev_output = 0.0;
    }

    /// Processes a single mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = if input.is_finite() && input != 0.0 {
            input
        } else {
            0.0
        };
        let raw = x - self.prev_input + self.pole * self.prev_output;
        let y = if raw.is_finite() && abs_f32(raw) >= 1e-30 {
            raw
        } else {
            0.0
        };
        self.prev_input = x;
        self.prev_output = y;
        y
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for DcBlocker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::DcBlocker;
    use crate::math::{abs_f32, fast_sin, TAU};

    #[test]
    fn test_dc_blocker_pole_clamping_and_non_finite() {
        let mut blocker = DcBlocker::new();
        assert_eq!(blocker, DcBlocker::default());
        assert_eq!(blocker.pole(), 0.995);

        for (input, expected) in [
            (0.5, 0.90),
            (f32::NEG_INFINITY, 0.90),
            (1.0, 0.9995),
            (f32::INFINITY, 0.9995),
            (f32::NAN, 0.995),
            (0.97, 0.97),
        ] {
            assert_eq!(DcBlocker::with_pole(input).pole(), expected);
            blocker.set_pole(input);
            assert_eq!(blocker.pole(), expected);
        }
    }

    #[test]
    fn test_dc_blocker_zero_input_and_non_finite_sample_safety() {
        let mut blocker = DcBlocker::new();
        for _ in 0..8 {
            assert_eq!(blocker.process_sample(0.0).to_bits(), 0.0_f32.to_bits());
            assert_eq!(blocker.process_sample(-0.0).to_bits(), 0.0_f32.to_bits());
        }

        assert_eq!(blocker.process_sample(0.4), 0.4);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(blocker.process_sample(bad).is_finite());
        }
        assert!(blocker.process_sample(0.25).is_finite());
        assert!(blocker.process_sample(f32::MAX).is_finite());
        assert_eq!(blocker.process_sample(-f32::MAX), 0.0);
        assert!(blocker.process_sample(0.1).is_finite());
    }

    #[test]
    fn test_dc_blocker_rejects_dc_offset() {
        let mut blocker = DcBlocker::new();
        let mut last = blocker.process_sample(0.75);
        assert_eq!(last, 0.75);
        for _ in 1..4096 {
            last = blocker.process_sample(0.75);
        }
        assert!(abs_f32(last) < 1e-6);

        let mut fast = DcBlocker::with_pole(0.90);
        let mut fast_last = 0.0;
        for _ in 0..256 {
            fast_last = fast.process_sample(-0.75);
        }
        assert!(abs_f32(fast_last) < 1e-6);
    }

    #[test]
    fn test_dc_blocker_passes_ac_signal() {
        let mut blocker = DcBlocker::new();
        let phase_inc = TAU * 1000.0 / 44_100.0;
        for i in 0..2500 {
            let sample = 0.3 + 0.5 * fast_sin(i as f32 * phase_inc);
            let _ = blocker.process_sample(sample);
        }

        let mut sum = 0.0;
        let mut peak = 0.0;
        for i in 2500..2941 {
            let out = blocker.process_sample(0.3 + 0.5 * fast_sin(i as f32 * phase_inc));
            sum += out;
            let mag = abs_f32(out);
            if mag > peak {
                peak = mag;
            }
        }
        assert!(abs_f32(sum / 441.0) < 1e-2);
        assert!(peak > 0.49 && peak < 0.51);
    }

    #[test]
    fn test_dc_blocker_reset_and_block_parity() {
        let mut sample_blocker = DcBlocker::with_pole(0.96);
        let fresh = sample_blocker;
        let mut block_blocker = sample_blocker;

        let mut block = [0.0, 0.5, 0.5, -0.25, f32::NAN, f32::INFINITY, 0.1];
        let mut expected = block;
        for sample in &mut expected {
            *sample = sample_blocker.process_sample(*sample);
        }
        block_blocker.process_block(&mut block);

        assert_eq!(block, expected);
        assert_eq!(block_blocker, sample_blocker);

        block_blocker.reset();
        assert_eq!(block_blocker, fresh);
        assert_eq!(block_blocker.pole(), 0.96);
        assert_eq!(block_blocker.process_sample(0.4), 0.4);
    }

    #[test]
    fn non_finite_input_is_sanitized_to_zero() {
        let mut blocker = super::DcBlocker::new();
        assert_eq!(blocker.process_sample(f32::NAN), 0.0);
        assert_eq!(blocker.process_sample(f32::INFINITY), 0.0);
    }

    #[test]
    fn non_finite_pole_is_clamped_safely() {
        let mut blocker = super::DcBlocker::with_pole(f32::NAN);
        assert!(blocker.pole().is_finite());
        blocker.set_pole(f32::INFINITY);
        assert!(blocker.pole().is_finite());
        assert!(blocker.process_sample(0.5).is_finite());
    }
}
