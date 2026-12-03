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

#[cfg(test)]
mod tests {
    use super::StereoWidth;
    use crate::math::abs_f32;

    #[test]
    fn test_stereo_width_parameter_clamping_and_non_finite() {
        let mut sw = StereoWidth::new();
        assert_eq!(sw, StereoWidth::default());
        assert_eq!((sw.width(), sw.balance()), (1.0, 0.0));

        for (w, exp_w) in [
            (-0.5_f32, 0.0_f32),
            (f32::NEG_INFINITY, 0.0),
            (-0.0, 0.0),
            (3.0, 2.0),
            (f32::INFINITY, 2.0),
            (f32::NAN, 1.0),
            (1.4, 1.4),
        ] {
            let p = StereoWidth::with_params(w, 0.0);
            assert_eq!(p.width().to_bits(), exp_w.to_bits());
            sw.set_width(w);
            assert_eq!(sw.width().to_bits(), exp_w.to_bits());
        }

        for (b, exp_b) in [
            (-2.0_f32, -1.0_f32),
            (f32::NEG_INFINITY, -1.0),
            (-0.0, 0.0),
            (2.0, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NAN, 0.0),
            (-0.35, -0.35),
        ] {
            let p = StereoWidth::with_params(1.0, b);
            assert_eq!(p.balance().to_bits(), exp_b.to_bits());
            sw.set_balance(b);
            assert_eq!(sw.balance().to_bits(), exp_b.to_bits());
        }
    }

    #[test]
    fn test_stereo_width_mono_unity_and_widened_stereo() {
        let mono = StereoWidth::with_params(0.0, 0.0);
        assert_eq!(mono.process_frame(0.8, 0.2), (0.5, 0.5));
        assert_eq!(mono.process_frame(0.75, -0.75), (0.0, 0.0));
        assert_eq!(mono.process_frame(-0.4, -0.2), (-0.3, -0.3));

        let unity = StereoWidth::with_params(1.0, 0.0);
        for (in_l, in_r) in [(0.65, -0.35), (-0.8, 0.25), (0.0, 0.5), (-0.7, -0.7)] {
            let (out_l, out_r) = unity.process_frame(in_l, in_r);
            assert!(abs_f32(out_l - in_l) < 1e-6);
            assert!(abs_f32(out_r - in_r) < 1e-6);
        }

        let wide = StereoWidth::with_params(2.0, 0.0);
        assert_eq!(wide.process_frame(0.6, 0.6), (0.6, 0.6));
        assert_eq!(wide.process_frame(0.4, -0.4), (0.8, -0.8));
        let (wl, wr) = wide.process_frame(0.8, 0.2);
        assert!(abs_f32(wl - 1.1) < 1e-6 && abs_f32(wr + 0.1) < 1e-6);
        let (ll, lr) = wide.process_frame(0.8, 0.0);
        assert!(abs_f32(ll - 1.2) < 1e-6 && abs_f32(lr + 0.4) < 1e-6);

        let narrow = StereoWidth::with_params(0.5, 0.0);
        let (nl, nr) = narrow.process_frame(0.8, 0.0);
        assert!(abs_f32(nl - 0.6) < 1e-6 && abs_f32(nr - 0.2) < 1e-6);
    }

    #[test]
    fn test_stereo_width_balance_silence_and_block_parity() {
        assert_eq!(
            StereoWidth::with_params(1.0, -1.0).process_frame(0.75, 0.25),
            (0.75, 0.0)
        );
        assert_eq!(
            StereoWidth::with_params(1.0, 1.0).process_frame(0.75, 0.25),
            (0.0, 0.25)
        );
        let (hl, hr) = StereoWidth::with_params(1.0, -0.5).process_frame(0.8, 0.4);
        assert!(abs_f32(hl - 0.8) < 1e-6 && abs_f32(hr - 0.2) < 1e-6);
        let (rl, rr) = StereoWidth::with_params(1.0, 0.5).process_frame(0.8, 0.4);
        assert!(abs_f32(rl - 0.4) < 1e-6 && abs_f32(rr - 0.4) < 1e-6);
        assert_eq!(
            StereoWidth::with_params(0.0, -1.0).process_frame(0.8, 0.2),
            (0.5, 0.0)
        );

        let sw = StereoWidth::with_params(2.0, -0.5);
        let (sl, sr) = sw.process_frame(-0.0, -0.0);
        assert_eq!((sl.to_bits(), sr.to_bits()), (0_u32, 0_u32));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
            let (fl, fr) = sw.process_frame(bad, -bad);
            assert!(fl.is_finite() && fr.is_finite());
        }

        let mut left = [0.0, 0.45, -0.8, f32::NAN, f32::INFINITY, 0.25];
        let mut right = [-0.0, -0.35, 0.6, f32::NEG_INFINITY, f32::MAX, -0.75];
        let (mut exp_l, mut exp_r) = (left, right);
        for (l, r) in exp_l.iter_mut().zip(exp_r.iter_mut()) {
            (*l, *r) = sw.process_frame(*l, *r);
        }
        sw.process_block(&mut left, &mut right);
        assert_eq!((left, right), (exp_l, exp_r));

        let mut short_r = [0.5];
        let mut tail_l = [0.5, 0.9];
        sw.process_block(&mut tail_l, &mut short_r);
        assert_eq!(tail_l[1], 0.9);
    }

    #[test]
    fn zero_width_collapses_stereo_to_mono() {
        let mut sw = super::StereoWidth::new();
        sw.set_width(0.0);
        let (l, r) = sw.process_frame(0.8, -0.2);
        assert!((l - r).abs() < 1e-6);
    }
}
