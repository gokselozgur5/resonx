//! Zero-allocation no_std stereo chorus with quadrature LFO modulation.

use crate::math::{clamp_f32, fast_cos, fast_sin, FloatExt, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 10.0;
const DEFAULT_RATE_HZ: f32 = 0.8;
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

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

#[inline]
fn read_interpolated(buf: &[f32], write_idx: usize, delay: f32) -> f32 {
    let n = buf.len();
    let d = clamp_f32(delay, 0.0, (n - 1) as f32);
    let off0 = (d as usize).min(n - 1);
    let frac = d - (off0 as f32);
    let s0 = buf[(write_idx + n - off0) % n];
    let s1 = buf[(write_idx + n - (off0 + 1).min(n - 1)) % n];
    s0 + (s1 - s0) * frac
}

/// Fixed-capacity zero-allocation stereo chorus with quadrature LFO modulation.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoChorus<const N: usize> {
    left_buf: [f32; N],
    right_buf: [f32; N],
    write_idx: usize,
    sample_rate_hz: f32,
    rate_hz: f32,
    depth_samples: f32,
    base_delay_samples: f32,
    mix: f32,
    lfo_phase: f32,
}

impl<const N: usize> StereoChorus<N> {
    /// Creates a stereo chorus with quadrature LFO defaults for the given sample rate.
    pub fn new(sample_rate_hz: f32) -> Self {
        let mut chorus = Self {
            left_buf: [0.0; N],
            right_buf: [0.0; N],
            write_idx: 0,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            rate_hz: DEFAULT_RATE_HZ,
            depth_samples: N.saturating_sub(1) as f32 * 0.25,
            base_delay_samples: N.saturating_sub(1) as f32 * 0.5,
            mix: DEFAULT_MIX,
            lfo_phase: 0.0,
        };
        chorus.set_sample_rate_hz(sample_rate_hz);
        chorus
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

    /// Processes one stereo frame with quadrature LFO modulation and linear interpolation.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let dry = 1.0 - self.mix;
        if N == 0 {
            return (in_l * dry, in_r * dry);
        }
        self.left_buf[self.write_idx] = in_l;
        self.right_buf[self.write_idx] = in_r;

        let angle = self.lfo_phase * TAU;
        let delay_l = self.base_delay_samples + self.depth_samples * fast_sin(angle);
        let delay_r = self.base_delay_samples + self.depth_samples * fast_cos(angle);
        let wet_l = read_interpolated(&self.left_buf, self.write_idx, delay_l);
        let wet_r = read_interpolated(&self.right_buf, self.write_idx, delay_r);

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

impl<const N: usize> Default for StereoChorus<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stereo_chorus_parameter_clamping_and_non_finite() {
        let mut chorus = StereoChorus::<16>::new(f32::NAN);
        assert_eq!(chorus.sample_rate_hz(), 44_100.0);

        chorus.set_sample_rate_hz(0.0);
        assert_eq!(chorus.sample_rate_hz(), 1.0);
        chorus.set_sample_rate_hz(f32::INFINITY);
        assert_eq!(chorus.sample_rate_hz(), 384_000.0);
        chorus.set_sample_rate_hz(f32::NEG_INFINITY);
        assert_eq!(chorus.sample_rate_hz(), 1.0);
        chorus.set_sample_rate_hz(f32::NAN);
        assert_eq!(chorus.sample_rate_hz(), 44_100.0);

        chorus.set_rate_hz(0.0);
        assert_eq!(chorus.rate_hz(), 0.05);
        chorus.set_rate_hz(50.0);
        assert_eq!(chorus.rate_hz(), 10.0);
        chorus.set_rate_hz(f32::NAN);
        assert_eq!(chorus.rate_hz(), 0.8);

        chorus.set_depth_samples(-1.0);
        assert_eq!(chorus.depth_samples(), 0.0);
        chorus.set_depth_samples(100.0);
        assert_eq!(chorus.depth_samples(), 15.0);
        chorus.set_base_delay_samples(-1.0);
        assert_eq!(chorus.base_delay_samples(), 0.0);
        chorus.set_base_delay_samples(100.0);
        assert_eq!(chorus.base_delay_samples(), 15.0);

        chorus.set_mix(f32::INFINITY);
        assert_eq!(chorus.mix(), 1.0);
        chorus.set_mix(-0.2);
        assert_eq!(chorus.mix(), 0.0);
        chorus.set_mix(f32::NAN);
        assert_eq!(chorus.mix(), 0.5);

        let mut zero_cap = StereoChorus::<0>::default();
        assert_eq!(zero_cap.process_frame(0.8, -0.4), (0.4, -0.2));
        let mut one_cap = StereoChorus::<1>::default();
        assert_eq!(one_cap.process_frame(0.8, -0.4), (0.8, -0.4));
    }

    #[test]
    fn test_stereo_chorus_fractional_delay_and_stereo_divergence() {
        let mut interp = StereoChorus::<8>::new(1_000.0);
        interp.set_depth_samples(0.0);
        interp.set_base_delay_samples(1.25);
        interp.set_mix(1.0);
        assert_eq!(interp.process_frame(1.0, 1.0), (0.0, 0.0));
        let (l1, r1) = interp.process_frame(0.0, 0.0);
        let (l2, r2) = interp.process_frame(0.0, 0.0);
        assert!((l1 - 0.75).abs() < 1e-6 && (r1 - 0.75).abs() < 1e-6);
        assert!((l2 - 0.25).abs() < 1e-6 && (r2 - 0.25).abs() < 1e-6);

        let mut wide = StereoChorus::<64>::new(1_000.0);
        wide.set_rate_hz(5.0);
        wide.set_base_delay_samples(16.0);
        wide.set_depth_samples(8.0);
        wide.set_mix(1.0);

        let mut max_diff = 0.0_f32;
        for i in 0..128 {
            let mono = fast_sin(i as f32 * 0.25);
            let (l, r) = wide.process_frame(mono, mono);
            assert!(l.is_finite() && r.is_finite());
            max_diff = max_diff.max((l - r).abs());
        }
        assert!(
            max_diff > 0.05,
            "expected stereo divergence, got {max_diff}"
        );
    }

    #[test]
    fn test_stereo_chorus_zero_input_reset_and_block_parity() {
        let mut frame_chorus = StereoChorus::<16>::new(1_000.0);
        frame_chorus.set_rate_hz(4.0);
        frame_chorus.set_base_delay_samples(6.0);
        frame_chorus.set_depth_samples(3.0);
        frame_chorus.set_mix(0.75);

        for _ in 0..32 {
            assert_eq!(frame_chorus.process_frame(0.0, -0.0), (0.0, 0.0));
        }
        frame_chorus.reset();
        let mut block_chorus = frame_chorus.clone();

        let mut left = [1.0, f32::NAN, -0.5, 0.25, 0.0, f32::INFINITY];
        let mut right = [0.0, -0.5, 0.5, f32::NEG_INFINITY];
        let mut expected_l = left;
        let mut expected_r = right;
        for (l, r) in expected_l.iter_mut().zip(expected_r.iter_mut()) {
            (*l, *r) = frame_chorus.process_frame(*l, *r);
        }

        block_chorus.process_block(&mut left, &mut right);
        assert_eq!(&left[..4], &expected_l[..4]);
        assert_eq!(right, expected_r);
        assert!(left[..4].iter().chain(right.iter()).all(|s| s.is_finite()));
        assert_eq!(left[4], 0.0);
        assert_eq!(left[5], f32::INFINITY);

        block_chorus.reset();
        for _ in 0..16 {
            assert_eq!(block_chorus.process_frame(0.0, 0.0), (0.0, 0.0));
        }
        block_chorus.reset();
        let mut fresh = StereoChorus::<16>::new(1_000.0);
        fresh.set_rate_hz(4.0);
        fresh.set_base_delay_samples(6.0);
        fresh.set_depth_samples(3.0);
        fresh.set_mix(0.75);
        assert_eq!(
            block_chorus.process_frame(0.6, -0.3),
            fresh.process_frame(0.6, -0.3)
        );
    }

    #[test]
    fn zero_mix_bypasses_chorus_and_handles_non_finite() {
        let mut ch: StereoChorus<2048> = StereoChorus::new(48_000.0);
        ch.set_mix(0.0);
        let (l, r) = ch.process_frame(0.4, -0.6);
        assert!((l - 0.4).abs() < 1e-6);
        assert!((r + 0.6).abs() < 1e-6);
        let (nl, nr) = ch.process_frame(f32::NAN, f32::INFINITY);
        assert!(nl.is_finite() && nr.is_finite());
    }
}
