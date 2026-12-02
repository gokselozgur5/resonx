//! Zero-allocation no_std A/B audio crossfader with linear and equal-power curves.

use crate::math::{clamp_f32, fast_cos, fast_sin, HALF_PI};

const DEFAULT_POSITION: f32 = 0.5;
const MIN_POSITION: f32 = 0.0;
const MAX_POSITION: f32 = 1.0;

#[inline]
fn sanitize_position(position: f32) -> f32 {
    let raw = if position.is_nan() {
        DEFAULT_POSITION
    } else {
        position
    };
    let clamped = clamp_f32(raw, MIN_POSITION, MAX_POSITION);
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
fn compute_gains(curve: CrossfadeCurve, position: f32) -> (f32, f32) {
    if position <= 0.0 {
        return (1.0, 0.0);
    }
    if position >= 1.0 {
        return (0.0, 1.0);
    }
    match curve {
        CrossfadeCurve::Linear => (1.0 - position, position),
        CrossfadeCurve::EqualPower => {
            let theta = position * HALF_PI;
            (
                clamp_f32(fast_cos(theta), 0.0, 1.0),
                clamp_f32(fast_sin(theta), 0.0, 1.0),
            )
        }
    }
}

/// Gain response curve used when crossfading between inputs A and B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurve {
    /// Linear amplitude blend (`gain_a = 1 - pos`, `gain_b = pos`).
    Linear,
    /// Constant-power cosine/sine blend (`gain_a = cos(pos * pi/2)`, `gain_b = sin(pos * pi/2)`).
    #[default]
    EqualPower,
}

/// Zero-allocation A/B signal crossfader with cached linear or equal-power gains.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossfader {
    curve: CrossfadeCurve,
    position: f32,
    gain_a: f32,
    gain_b: f32,
}

impl Crossfader {
    /// Creates a centered equal-power crossfader (`EqualPower`, `position = 0.5`).
    pub fn new() -> Self {
        Self::with_curve(CrossfadeCurve::default(), DEFAULT_POSITION)
    }

    /// Creates a crossfader with `curve` and `position` clamped to `0.0..=1.0` (`NaN` -> `0.5`).
    pub fn with_curve(curve: CrossfadeCurve, position: f32) -> Self {
        let pos = sanitize_position(position);
        let (gain_a, gain_b) = compute_gains(curve, pos);
        Self {
            curve,
            position: pos,
            gain_a,
            gain_b,
        }
    }

    /// Returns the active crossfade gain curve.
    pub fn curve(&self) -> CrossfadeCurve {
        self.curve
    }

    /// Returns the crossfade position in `0.0..=1.0` (`0.0` pure A, `1.0` pure B).
    pub fn position(&self) -> f32 {
        self.position
    }

    /// Sets the crossfade gain curve and updates cached channel gains.
    pub fn set_curve(&mut self, curve: CrossfadeCurve) {
        self.curve = curve;
        self.update_gains();
    }

    /// Sets crossfade position clamped to `0.0..=1.0`, defaulting to `0.5` on `NaN`.
    pub fn set_position(&mut self, position: f32) {
        self.position = sanitize_position(position);
        self.update_gains();
    }

    #[inline]
    fn update_gains(&mut self) {
        (self.gain_a, self.gain_b) = compute_gains(self.curve, self.position);
    }

    /// Crossfades a single pair of A/B samples without allocating (`NaN`/inf inputs become `0.0`).
    #[inline]
    pub fn process_sample(&self, a: f32, b: f32) -> f32 {
        let in_a = sanitize_sample(a);
        let in_b = sanitize_sample(b);
        sanitize_sample(in_a * self.gain_a + in_b * self.gain_b)
    }

    /// Processes A/B input slices into `out` without allocating, up to the shortest slice length.
    pub fn process_block(&self, a: &[f32], b: &[f32], out: &mut [f32]) {
        for ((&sa, &sb), dst) in a.iter().zip(b.iter()).zip(out.iter_mut()) {
            *dst = self.process_sample(sa, sb);
        }
    }
}

impl Default for Crossfader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{CrossfadeCurve, Crossfader};
    use crate::math::abs_f32;
    use core::f32::consts::FRAC_1_SQRT_2;

    #[test]
    fn test_crossfader_defaults_clamping_and_setters() {
        let mut xf = Crossfader::new();
        assert_eq!(xf, Crossfader::default());
        assert_eq!(xf.curve(), CrossfadeCurve::default());
        assert_eq!(xf.curve(), CrossfadeCurve::EqualPower);
        assert_eq!(xf.position(), 0.5);

        for (raw, expected) in [
            (-1.0_f32, 0.0_f32),
            (f32::NEG_INFINITY, 0.0),
            (-0.0, 0.0),
            (2.5, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NAN, 0.5),
            (0.25, 0.25),
        ] {
            let built = Crossfader::with_curve(CrossfadeCurve::Linear, raw);
            assert_eq!(built.curve(), CrossfadeCurve::Linear);
            assert_eq!(built.position().to_bits(), expected.to_bits());
            xf.set_position(raw);
            assert_eq!(xf.position().to_bits(), expected.to_bits());
        }

        xf.set_curve(CrossfadeCurve::Linear);
        assert_eq!(xf.curve(), CrossfadeCurve::Linear);
        xf.set_curve(CrossfadeCurve::EqualPower);
        assert_eq!(xf.curve(), CrossfadeCurve::EqualPower);
    }

    #[test]
    fn test_crossfader_endpoints_and_linear_blend() {
        for curve in [CrossfadeCurve::Linear, CrossfadeCurve::EqualPower] {
            let pure_a = Crossfader::with_curve(curve, 0.0);
            let pure_b = Crossfader::with_curve(curve, 1.0);
            for (a, b) in [(0.75_f32, -0.4_f32), (-0.85, 0.2), (0.0, 0.9)] {
                assert_eq!(pure_a.process_sample(a, b), a);
                assert_eq!(pure_b.process_sample(a, b), b);
            }
        }

        let mut linear = Crossfader::with_curve(CrossfadeCurve::Linear, 0.5);
        assert_eq!(linear.process_sample(0.8, 0.2), 0.5);
        assert_eq!(linear.process_sample(-0.6, 0.6), 0.0);

        linear.set_position(0.25);
        assert_eq!(linear.process_sample(0.8, -0.4), 0.5);

        linear.set_curve(CrossfadeCurve::EqualPower);
        linear.set_position(0.5);
        assert!(linear.process_sample(1.0, 1.0) > 1.0);
    }

    #[test]
    fn test_crossfader_equal_power_and_non_finite_inputs() {
        let mid = Crossfader::with_curve(CrossfadeCurve::EqualPower, 0.5);
        let gain_a = mid.process_sample(1.0, 0.0);
        let gain_b = mid.process_sample(0.0, 1.0);
        assert!(abs_f32(gain_a - FRAC_1_SQRT_2) < 1e-4);
        assert!(abs_f32(gain_b - FRAC_1_SQRT_2) < 1e-4);
        assert!(abs_f32(gain_a * gain_a + gain_b * gain_b - 1.0) < 1e-4);

        for i in 0..=20 {
            let xf = Crossfader::with_curve(CrossfadeCurve::EqualPower, (i as f32) / 20.0);
            let ga = xf.process_sample(1.0, 0.0);
            let gb = xf.process_sample(0.0, 1.0);
            assert!(abs_f32(ga * ga + gb * gb - 1.0) < 2e-4);
        }

        assert_eq!(mid.process_sample(f32::NAN, 0.5), 0.5 * gain_b);
        assert_eq!(mid.process_sample(0.5, f32::INFINITY), 0.5 * gain_a);
        assert_eq!(mid.process_sample(f32::NEG_INFINITY, f32::NAN), 0.0);
        assert_eq!(mid.process_sample(-0.0, -0.0).to_bits(), 0.0_f32.to_bits());
        assert_eq!(mid.process_sample(f32::MAX, f32::MAX), 0.0);
    }

    #[test]
    fn test_crossfader_process_block_parity_and_mismatched_lengths() {
        let a = [0.8, -0.5, f32::NAN, 0.25, 0.9];
        let b = [-0.2, 0.75, 0.4, f32::INFINITY, -0.3];
        for (curve, pos) in [
            (CrossfadeCurve::Linear, 0.35),
            (CrossfadeCurve::EqualPower, 0.65),
        ] {
            let xf = Crossfader::with_curve(curve, pos);
            let mut out = [0.0_f32; 5];
            xf.process_block(&a, &b, &mut out);
            for i in 0..a.len() {
                assert_eq!(out[i].to_bits(), xf.process_sample(a[i], b[i]).to_bits());
            }
        }

        let xf = Crossfader::with_curve(CrossfadeCurve::Linear, 0.5);
        let mut short_out = [9.0_f32; 4];
        xf.process_block(&a[..2], &b[..3], &mut short_out);
        assert_eq!(short_out[0], xf.process_sample(a[0], b[0]));
        assert_eq!(short_out[1], xf.process_sample(a[1], b[1]));
        assert_eq!((short_out[2], short_out[3]), (9.0, 9.0));
        xf.process_block(&[], &b, &mut short_out);
    }
}
