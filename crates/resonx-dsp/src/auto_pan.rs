//! Zero-allocation no_std constant-power stereo LFO auto-panner.

use crate::math::{clamp_f32, fast_cos, fast_sin, FloatExt, HALF_PI, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 1.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 20.0;
const DEFAULT_DEPTH: f32 = 1.0;
const DEFAULT_CENTER_PAN: f32 = 0.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ)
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
fn normalize_zero(sample: f32) -> f32 {
    if sample == 0.0 {
        0.0
    } else {
        sample
    }
}

/// Zero-allocation constant-power stereo auto-panner modulated by a sine LFO.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPan {
    sample_rate_hz: f32,
    rate_hz: f32,
    depth: f32,
    center_pan: f32,
    lfo_phase: f32,
    phase_inc: f32,
}

impl AutoPan {
    /// Creates an auto-panner (`1.0` Hz rate, `1.0` depth, `0.0` center) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            depth: DEFAULT_DEPTH,
            center_pan: DEFAULT_CENTER_PAN,
            lfo_phase: 0.0,
            phase_inc: DEFAULT_RATE_HZ / sr,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the LFO panning rate in Hertz (`0.05..=20.0`).
    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    /// Returns the LFO modulation depth in `0.0..=1.0`.
    pub fn depth(&self) -> f32 {
        self.depth
    }

    /// Returns the center pan position in `-1.0..=1.0` (`-1.0` left, `1.0` right).
    pub fn center_pan(&self) -> f32 {
        self.center_pan
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_sample_rate(sample_rate_hz);
        self.phase_inc = self.rate_hz / self.sample_rate_hz;
    }

    /// Sets LFO panning rate in Hertz clamped to `0.05..=20.0`, defaulting on `NaN`.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        self.rate_hz = sanitize_param(rate_hz, MIN_RATE_HZ, MAX_RATE_HZ, DEFAULT_RATE_HZ);
        self.phase_inc = self.rate_hz / self.sample_rate_hz;
    }

    /// Sets LFO modulation depth clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_depth(&mut self, depth: f32) {
        self.depth = sanitize_param(depth, 0.0, 1.0, DEFAULT_DEPTH);
    }

    /// Sets center pan position clamped to `-1.0..=1.0`, defaulting on `NaN`.
    pub fn set_center_pan(&mut self, center_pan: f32) {
        self.center_pan = sanitize_param(center_pan, -1.0, 1.0, DEFAULT_CENTER_PAN);
    }

    /// Resets LFO phase to zero without altering configured parameters.
    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
    }

    /// Processes a single stereo frame using constant-power panning without allocating.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let lfo = fast_sin(self.lfo_phase * TAU);
        let pan = clamp_f32(self.center_pan + self.depth * lfo, -1.0, 1.0);
        let theta = (pan + 1.0) * 0.5 * HALF_PI;
        let gain_l = clamp_f32(fast_cos(theta), 0.0, 1.0);
        let gain_r = clamp_f32(fast_sin(theta), 0.0, 1.0);
        self.lfo_phase += self.phase_inc;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= self.lfo_phase.floor_approx();
        }
        (normalize_zero(in_l * gain_l), normalize_zero(in_r * gain_r))
    }

    /// Processes stereo audio buffers in place without allocating.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
    }
}

impl Default for AutoPan {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::AutoPan;
    use crate::math::abs_f32;
    use core::f32::consts::FRAC_1_SQRT_2;

    #[test]
    fn test_auto_pan_rate_and_sample_rate_clamping() {
        let mut pan = AutoPan::new(f32::NAN);
        assert_eq!(pan, AutoPan::default());
        assert_eq!(
            (
                pan.sample_rate_hz(),
                pan.rate_hz(),
                pan.depth(),
                pan.center_pan()
            ),
            (44_100.0, 1.0, 1.0, 0.0)
        );
        for (v, exp) in [
            (0.0, 1.0),
            (f32::NEG_INFINITY, 1.0),
            (500_000.0, 384_000.0),
            (f32::INFINITY, 384_000.0),
            (f32::NAN, 44_100.0),
            (48_000.0, 48_000.0),
        ] {
            assert_eq!(AutoPan::new(v).sample_rate_hz(), exp);
            pan.set_sample_rate_hz(v);
            assert_eq!(pan.sample_rate_hz(), exp);
        }
        for (v, exp) in [
            (0.01, 0.05),
            (f32::NEG_INFINITY, 0.05),
            (40.0, 20.0),
            (f32::INFINITY, 20.0),
            (f32::NAN, 1.0),
            (3.5, 3.5),
        ] {
            pan.set_rate_hz(v);
            assert_eq!(pan.rate_hz(), exp);
        }
    }

    #[test]
    fn test_auto_pan_depth_and_center_pan_clamping() {
        let mut pan = AutoPan::default();
        for (v, exp) in [
            (-0.5, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (2.0, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NAN, 1.0),
            (0.4, 0.4),
        ] {
            pan.set_depth(v);
            assert_eq!(pan.depth(), exp);
        }
        for (v, exp) in [
            (-2.0, -1.0),
            (f32::NEG_INFINITY, -1.0),
            (2.0, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NAN, 0.0),
            (-0.25, -0.25),
        ] {
            pan.set_center_pan(v);
            assert_eq!(pan.center_pan(), exp);
        }
    }

    #[test]
    fn test_auto_pan_constant_power_center_left_right() {
        let mut pan = AutoPan::new(48_000.0);
        pan.set_depth(0.0);

        pan.set_center_pan(0.0);
        let (cl, cr) = pan.process_frame(0.8, 0.8);
        assert!(abs_f32(cl - 0.8 * FRAC_1_SQRT_2) < 1e-4);
        assert!(abs_f32(cr - 0.8 * FRAC_1_SQRT_2) < 1e-4);
        assert!(abs_f32(cl * cl + cr * cr - 0.64) < 1e-4);

        let (sl, sr) = pan.process_frame(0.6, -0.4);
        assert!(abs_f32(sl - 0.6 * FRAC_1_SQRT_2) < 1e-4);
        assert!(abs_f32(sr + 0.4 * FRAC_1_SQRT_2) < 1e-4);

        pan.set_center_pan(-1.0);
        let (ll, lr) = pan.process_frame(0.8, 0.8);
        assert!(abs_f32(ll - 0.8) < 1e-4 && lr == 0.0);

        pan.set_center_pan(1.0);
        let (rl, rr) = pan.process_frame(0.8, 0.8);
        assert!(rl == 0.0 && abs_f32(rr - 0.8) < 1e-4);

        for pos in [-0.5, 0.5] {
            pan.set_center_pan(pos);
            let (pl, pr) = pan.process_frame(0.8, 0.8);
            assert!(abs_f32(pl * pl + pr * pr - 0.64) < 1e-4);
        }
    }

    #[test]
    fn test_auto_pan_lfo_sweep_and_constant_power_envelope() {
        let mut pan = AutoPan::new(8.0);
        pan.set_rate_hz(2.0);
        let expected = [
            (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
            (0.0, 1.0),
            (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
            (1.0, 0.0),
            (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        ];
        for (exp_l, exp_r) in expected {
            let (l, r) = pan.process_frame(1.0, 1.0);
            assert!(abs_f32(l - exp_l) < 1e-4, "expected L={exp_l}, got {l}");
            assert!(abs_f32(r - exp_r) < 1e-4, "expected R={exp_r}, got {r}");
        }

        let mut fine = AutoPan::new(64.0);
        fine.set_rate_hz(2.0);
        fine.set_depth(0.75);
        fine.set_center_pan(0.1);
        let (mut max_l, mut max_r) = (0.0_f32, 0.0_f32);
        for _ in 0..64 {
            let (l, r) = fine.process_frame(1.0, 1.0);
            assert!(abs_f32(l * l + r * r - 1.0) < 1e-4);
            if l > max_l {
                max_l = l;
            }
            if r > max_r {
                max_r = r;
            }
        }
        assert!(max_r > max_l);
    }

    #[test]
    fn test_auto_pan_reset_silence_and_block_parity() {
        let mut p = AutoPan::new(16.0);
        p.set_rate_hz(4.0);
        p.set_depth(0.8);
        p.set_center_pan(-0.2);
        let mut fresh = p;
        for _ in 0..8 {
            let (l, r) = p.process_frame(0.0, -0.0);
            assert_eq!((l.to_bits(), r.to_bits()), (0_u32, 0_u32));
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
            let (l, r) = p.process_frame(bad, -bad);
            assert!(l.is_finite() && r.is_finite());
        }
        p.reset();
        assert_eq!(p, fresh);
        assert_eq!(p.process_frame(0.5, -0.25), fresh.process_frame(0.5, -0.25));

        p.reset();
        let mut b = p;
        let mut left = [0.0, 0.45, -0.8, f32::NAN, f32::INFINITY, 0.25];
        let mut right = [-0.0, -0.35, 0.6, f32::NEG_INFINITY, f32::MAX, -0.75];
        let (mut exp_l, mut exp_r) = (left, right);
        for (l, r) in exp_l.iter_mut().zip(exp_r.iter_mut()) {
            (*l, *r) = p.process_frame(*l, *r);
        }
        b.process_block(&mut left, &mut right);
        assert_eq!((left, right, b), (exp_l, exp_r, p));

        let mut short_r = [0.5];
        let mut tail_l = [0.5, 0.9];
        b.process_block(&mut tail_l, &mut short_r);
        assert_eq!(tail_l[1], 0.9);
    }

    #[test]
    fn center_pan_and_zero_depth_preserve_mono_balance() {
        let mut pan = AutoPan::new(48_000.0);
        pan.set_depth(0.0);
        pan.set_center_pan(0.0);
        let (l, r) = pan.process_frame(0.5, 0.5);
        assert!((l - r).abs() < 1e-6);
        assert!(l.is_finite() && r.is_finite());
    }
}
