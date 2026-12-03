//! Zero-allocation no_std stereo flanger with feedback and quadrature LFO.

use crate::math::{clamp_f32, fast_cos, fast_sin, FloatExt, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 10.0;
const DEFAULT_RATE_HZ: f32 = 0.5;
const MIN_FEEDBACK: f32 = -0.95;
const MAX_FEEDBACK: f32 = 0.95;
const DEFAULT_FEEDBACK: f32 = 0.5;
const DEFAULT_MIX: f32 = 0.5;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn sanitize_sample(s: f32) -> f32 {
    if s.is_finite() && s != 0.0 {
        s
    } else {
        0.0
    }
}

#[inline]
fn read_interpolated<const N: usize>(buf: &[f32; N], write_idx: usize, d: f32) -> f32 {
    let off0 = (d as usize).min(N - 1);
    let frac = d - (off0 as f32);
    let s0 = buf[(write_idx + N - off0) % N];
    let s1 = buf[(write_idx + N - (off0 + 1).min(N - 1)) % N];
    s0 * (1.0 - frac) + s1 * frac
}

#[inline]
fn step_line<const N: usize>(buf: &mut [f32; N], idx: usize, x: f32, delay: f32, fb: f32) -> f32 {
    if N == 1 {
        buf[0] = x;
        return x;
    }
    let d = clamp_f32(delay, 0.0, (N - 1) as f32);
    let fb_tap = read_interpolated(buf, idx, if d < 1.0 { 1.0 } else { d });
    buf[idx] = sanitize_sample(x + fb_tap * fb);
    if d >= 1.0 {
        fb_tap
    } else {
        read_interpolated(buf, idx, d)
    }
}

/// Fixed-capacity zero-allocation stereo flanger with feedback resonance.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoFlanger<const N: usize> {
    left_buf: [f32; N],
    right_buf: [f32; N],
    write_idx: usize,
    lfo_phase: f32,
    sample_rate_hz: f32,
    rate_hz: f32,
    depth_samples: f32,
    base_delay_samples: f32,
    feedback: f32,
    mix: f32,
}

impl<const N: usize> StereoFlanger<N> {
    /// Creates a stereo flanger with defaults for the given sample rate.
    pub fn new(sample_rate_hz: f32) -> Self {
        let max_delay = N.saturating_sub(1) as f32;
        Self {
            left_buf: [0.0; N],
            right_buf: [0.0; N],
            write_idx: 0,
            lfo_phase: 0.0,
            sample_rate_hz: sanitize_param(
                sample_rate_hz,
                MIN_SAMPLE_RATE_HZ,
                MAX_SAMPLE_RATE_HZ,
                DEFAULT_SAMPLE_RATE_HZ,
            ),
            rate_hz: DEFAULT_RATE_HZ,
            depth_samples: max_delay * 0.25,
            base_delay_samples: max_delay * 0.5,
            feedback: DEFAULT_FEEDBACK,
            mix: DEFAULT_MIX,
        }
    }

    /// Returns the configured sample rate in Hertz.
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the LFO modulation rate in Hertz.
    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    /// Returns the peak modulation excursion in samples.
    pub fn depth_samples(&self) -> f32 {
        self.depth_samples
    }

    /// Returns the center delay length in samples.
    pub fn base_delay_samples(&self) -> f32 {
        self.base_delay_samples
    }

    /// Returns the feedback resonance gain in `-0.95..=0.95`.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
    }

    /// Sets LFO modulation rate clamped to `0.05..=10.0` Hz, defaulting on `NaN`.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        self.rate_hz = sanitize_param(rate_hz, MIN_RATE_HZ, MAX_RATE_HZ, DEFAULT_RATE_HZ);
    }

    /// Sets LFO depth in samples clamped to `0.0..=N-1`, defaulting on `NaN`.
    pub fn set_depth_samples(&mut self, depth_samples: f32) {
        let max = N.saturating_sub(1) as f32;
        self.depth_samples = sanitize_param(depth_samples, 0.0, max, max * 0.25);
    }

    /// Sets center delay in samples clamped to `0.0..=N-1`, defaulting on `NaN`.
    pub fn set_base_delay_samples(&mut self, base_delay_samples: f32) {
        let max = N.saturating_sub(1) as f32;
        self.base_delay_samples = sanitize_param(base_delay_samples, 0.0, max, max * 0.5);
    }

    /// Sets feedback gain clamped to `-0.95..=0.95`, defaulting on `NaN`.
    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = sanitize_param(feedback, MIN_FEEDBACK, MAX_FEEDBACK, DEFAULT_FEEDBACK);
    }

    /// Sets dry/wet mix clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Clears delay buffers and resets LFO phase without altering parameters.
    pub fn reset(&mut self) {
        self.left_buf.fill(0.0);
        self.right_buf.fill(0.0);
        self.write_idx = 0;
        self.lfo_phase = 0.0;
    }

    /// Processes one stereo frame with feedback resonance and quadrature LFO modulation.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let dry = 1.0 - self.mix;
        if N == 0 {
            return (in_l * dry, in_r * dry);
        }
        let angle = self.lfo_phase * TAU;
        let delay_l = self.base_delay_samples + self.depth_samples * fast_sin(angle);
        let delay_r = self.base_delay_samples + self.depth_samples * fast_cos(angle);
        let wet_l = step_line(
            &mut self.left_buf,
            self.write_idx,
            in_l,
            delay_l,
            self.feedback,
        );
        let wet_r = step_line(
            &mut self.right_buf,
            self.write_idx,
            in_r,
            delay_r,
            self.feedback,
        );
        self.write_idx = (self.write_idx + 1) % N;
        self.lfo_phase += self.rate_hz / self.sample_rate_hz;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= self.lfo_phase.floor_approx();
        }
        (in_l * dry + wet_l * self.mix, in_r * dry + wet_r * self.mix)
    }

    /// Processes stereo audio buffers in place without allocating.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
    }
}

impl<const N: usize> Default for StereoFlanger<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::abs_f32;

    #[test]
    fn test_stereo_flanger_rate_clamping_and_edge_capacities() {
        let mut f = StereoFlanger::<16>::new(f32::NAN);
        assert_eq!(f, StereoFlanger::<16>::default());
        assert_eq!(f.sample_rate_hz(), 44_100.0);

        for (v, exp) in [
            (0.0, 1.0),
            (f32::INFINITY, 384_000.0),
            (f32::NEG_INFINITY, 1.0),
            (f32::NAN, 44_100.0),
            (48_000.0, 48_000.0),
        ] {
            f.set_sample_rate_hz(v);
            assert_eq!(f.sample_rate_hz(), exp);
        }
        for (v, exp) in [
            (0.0, 0.05),
            (f32::NEG_INFINITY, 0.05),
            (50.0, 10.0),
            (f32::INFINITY, 10.0),
            (f32::NAN, 0.5),
            (2.5, 2.5),
        ] {
            f.set_rate_hz(v);
            assert_eq!(f.rate_hz(), exp);
        }

        let mut zero_cap = StereoFlanger::<0>::default();
        assert_eq!(zero_cap.process_frame(0.8, -0.4), (0.4, -0.2));
        let mut one_cap = StereoFlanger::<1>::default();
        assert_eq!(one_cap.process_frame(0.8, -0.4), (0.8, -0.4));
    }

    #[test]
    fn test_stereo_flanger_delay_feedback_and_mix_clamping() {
        let mut f = StereoFlanger::<16>::default();
        for (v, exp) in [(-1.0, 0.0), (100.0, 15.0), (f32::NAN, 3.75)] {
            f.set_depth_samples(v);
            assert_eq!(f.depth_samples(), exp);
        }
        for (v, exp) in [(-1.0, 0.0), (100.0, 15.0), (f32::NAN, 7.5)] {
            f.set_base_delay_samples(v);
            assert_eq!(f.base_delay_samples(), exp);
        }
        for (v, exp) in [
            (-1.5, -0.95),
            (f32::NEG_INFINITY, -0.95),
            (1.5, 0.95),
            (f32::INFINITY, 0.95),
            (f32::NAN, 0.5),
            (-0.7, -0.7),
        ] {
            f.set_feedback(v);
            assert_eq!(f.feedback(), exp);
        }
        for (v, exp) in [
            (-0.2, 0.0),
            (f32::INFINITY, 1.0),
            (f32::NAN, 0.5),
            (0.25, 0.25),
        ] {
            f.set_mix(v);
            assert_eq!(f.mix(), exp);
        }
    }

    #[test]
    fn test_stereo_flanger_fractional_delay_and_comb_notch_sweep() {
        let mut interp = StereoFlanger::<8>::new(1_000.0);
        interp.set_depth_samples(0.0);
        interp.set_base_delay_samples(1.25);
        interp.set_feedback(0.0);
        interp.set_mix(1.0);
        assert_eq!(interp.process_frame(1.0, 1.0), (0.0, 0.0));
        let (l1, r1) = interp.process_frame(0.0, 0.0);
        let (l2, r2) = interp.process_frame(0.0, 0.0);
        assert!(abs_f32(l1 - 0.75) < 1e-6 && abs_f32(r1 - 0.75) < 1e-6);
        assert!(abs_f32(l2 - 0.25) < 1e-6 && abs_f32(r2 - 0.25) < 1e-6);

        let mut sweep = StereoFlanger::<16>::new(1_000.0);
        sweep.set_rate_hz(5.0);
        sweep.set_base_delay_samples(3.0);
        sweep.set_depth_samples(1.5);
        sweep.set_feedback(0.0);
        sweep.set_mix(0.5);

        let (mut min_peak, mut max_peak, mut win_peak) = (f32::INFINITY, 0.0_f32, 0.0_f32);
        for i in 0..200 {
            let x = fast_sin(i as f32 * TAU * 0.25);
            let (l, _) = sweep.process_frame(x, x);
            if i >= 10 {
                win_peak = win_peak.max(abs_f32(l));
                if (i - 10) % 10 == 9 {
                    min_peak = min_peak.min(win_peak);
                    max_peak = max_peak.max(win_peak);
                    win_peak = 0.0;
                }
            }
        }
        assert!(
            min_peak < 0.25 && max_peak > 0.9,
            "notch={min_peak} peak={max_peak}"
        );
    }

    #[test]
    fn test_stereo_flanger_feedback_resonance() {
        for (fb, exp8) in [(0.5, 0.5), (-0.5, -0.5)] {
            let mut imp = StereoFlanger::<8>::new(1_000.0);
            imp.set_depth_samples(0.0);
            imp.set_base_delay_samples(4.0);
            imp.set_feedback(fb);
            imp.set_mix(1.0);
            assert_eq!(imp.process_frame(1.0, -1.0), (0.0, 0.0));
            let mut tap8 = (0.0, 0.0);
            for frame in 1..=8 {
                tap8 = imp.process_frame(0.0, 0.0);
                if frame == 4 {
                    assert!(abs_f32(tap8.0 - 1.0) < 1e-6 && abs_f32(tap8.1 + 1.0) < 1e-6);
                }
            }
            assert!(abs_f32(tap8.0 - exp8) < 1e-6 && abs_f32(tap8.1 + exp8) < 1e-6);
        }

        let measure_peak = |fb: f32, cycles_per_sample: f32| -> f32 {
            let mut fl = StereoFlanger::<8>::new(1_000.0);
            fl.set_depth_samples(0.0);
            fl.set_base_delay_samples(4.0);
            fl.set_feedback(fb);
            fl.set_mix(1.0);
            let mut peak = 0.0_f32;
            for i in 0..160 {
                let (l, _) = fl.process_frame(fast_sin(i as f32 * TAU * cycles_per_sample), 0.0);
                if i >= 120 {
                    peak = peak.max(abs_f32(l));
                }
            }
            peak
        };
        assert!(measure_peak(0.0, 0.25) <= 1.01);
        assert!(measure_peak(0.85, 0.25) > 4.0);
        assert!(measure_peak(-0.85, 0.25) < 0.65 && measure_peak(-0.85, 0.125) > 4.0);
    }

    #[test]
    fn test_stereo_flanger_stereo_lfo_spread_and_subsample_feedback() {
        let mut sub = StereoFlanger::<8>::new(1_000.0);
        sub.set_depth_samples(0.0);
        sub.set_base_delay_samples(0.5);
        sub.set_feedback(0.5);
        sub.set_mix(1.0);
        assert_eq!(sub.process_frame(1.0, 1.0), (0.5, 0.5));
        assert_eq!(sub.process_frame(0.0, 0.0), (0.75, 0.75));
        assert_eq!(sub.process_frame(0.0, 0.0), (0.375, 0.375));

        let mut wide = StereoFlanger::<64>::new(1_000.0);
        wide.set_rate_hz(5.0);
        wide.set_base_delay_samples(16.0);
        wide.set_depth_samples(8.0);
        wide.set_feedback(0.6);
        wide.set_mix(0.75);

        let mut max_diff = 0.0_f32;
        for i in 0..128 {
            let mono = fast_sin(i as f32 * 0.25);
            let (l, r) = wide.process_frame(mono, mono);
            assert!(l.is_finite() && r.is_finite());
            max_diff = max_diff.max(abs_f32(l - r));
        }
        assert!(max_diff > 0.05, "expected stereo spread, got {max_diff}");
    }

    #[test]
    fn test_stereo_flanger_zero_input_reset_and_block_parity() {
        let mut frame = StereoFlanger::<16>::new(1_000.0);
        frame.set_rate_hz(4.0);
        frame.set_base_delay_samples(6.0);
        frame.set_depth_samples(3.0);
        frame.set_feedback(0.6);
        frame.set_mix(0.75);

        for _ in 0..32 {
            let (l, r) = frame.process_frame(0.0, -0.0);
            assert_eq!(
                (l.to_bits(), r.to_bits()),
                (0.0_f32.to_bits(), 0.0_f32.to_bits())
            );
        }
        frame.reset();
        let mut block = frame.clone();

        let mut left = [1.0, f32::NAN, -0.5, 0.25, 0.0, f32::INFINITY];
        let mut right = [0.0, -0.5, 0.5, f32::NEG_INFINITY];
        let (mut exp_l, mut exp_r) = (left, right);
        for (l, r) in exp_l.iter_mut().zip(exp_r.iter_mut()) {
            (*l, *r) = frame.process_frame(*l, *r);
        }

        block.process_block(&mut left, &mut right);
        assert_eq!(&left[..4], &exp_l[..4]);
        assert_eq!(right, exp_r);
        assert!(left[..4].iter().chain(right.iter()).all(|s| s.is_finite()));
        assert_eq!((left[4], left[5]), (0.0, f32::INFINITY));

        block.reset();
        for _ in 0..16 {
            assert_eq!(block.process_frame(0.0, 0.0), (0.0, 0.0));
        }
        block.reset();
        let mut fresh = StereoFlanger::<16>::new(1_000.0);
        fresh.set_rate_hz(4.0);
        fresh.set_base_delay_samples(6.0);
        fresh.set_depth_samples(3.0);
        fresh.set_feedback(0.6);
        fresh.set_mix(0.75);
        assert_eq!(
            block.process_frame(0.6, -0.3),
            fresh.process_frame(0.6, -0.3)
        );
    }

    #[test]
    fn test_stereo_flanger_zero_mix_bypass() {
        let mut flanger = StereoFlanger::<64>::new(48_000.0);
        flanger.set_mix(0.0);
        for i in 0..16 {
            let l = (i as f32 * 0.1).sin();
            let r = (i as f32 * 0.1).cos();
            let (out_l, out_r) = flanger.process_frame(l, r);
            assert!((out_l - l).abs() < 1e-6);
            assert!((out_r - r).abs() < 1e-6);
        }
    }

    #[test]
    fn test_stereo_flanger_non_finite_input_safety() {
        let mut flanger = StereoFlanger::<64>::new(48_000.0);
        for (l, r) in [(f32::NAN, 0.25), (0.25, f32::INFINITY), (f32::NEG_INFINITY, f32::NAN)] {
            let (out_l, out_r) = flanger.process_frame(l, r);
            assert!(out_l.is_finite() && out_r.is_finite());
        }
        let (rec_l, rec_r) = flanger.process_frame(0.1, -0.1);
        assert!(rec_l.is_finite() && rec_r.is_finite());
    }
}
