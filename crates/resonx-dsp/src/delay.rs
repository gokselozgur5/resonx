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

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// Fixed-capacity zero-allocation stereo delay line with ping-pong and damping.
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

    /// Processes one stereo frame through the delay line, cross-feed, and damping.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        if N == 0 {
            let dry = 1.0 - self.mix;
            return (in_l * dry, in_r * dry);
        }

        let read_idx = if self.write_idx >= self.delay_samples {
            self.write_idx - self.delay_samples
        } else {
            N - (self.delay_samples - self.write_idx)
        };
        let delayed_l = self.left_buf[read_idx];
        let delayed_r = self.right_buf[read_idx];

        let keep = 1.0 - self.damping;
        self.lp_left = delayed_l * keep + self.lp_left * self.damping;
        self.lp_right = delayed_r * keep + self.lp_right * self.damping;

        let straight = 1.0 - self.cross_feed;
        let fb_l = (self.lp_left * straight + self.lp_right * self.cross_feed) * self.feedback;
        let fb_r = (self.lp_right * straight + self.lp_left * self.cross_feed) * self.feedback;

        self.left_buf[self.write_idx] = sanitize_sample(in_l + fb_l);
        self.right_buf[self.write_idx] = sanitize_sample(in_r + fb_r);
        self.write_idx = (self.write_idx + 1) % N;

        let dry = 1.0 - self.mix;
        (
            in_l * dry + delayed_l * self.mix,
            in_r * dry + delayed_r * self.mix,
        )
    }

    /// Processes stereo audio buffers in place without allocating.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
    }
}

impl<const N: usize> Default for StereoDelay<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stereo_delay_parameter_clamping_and_non_finite() {
        let mut delay = StereoDelay::<8>::default();
        delay.set_delay_samples(0);
        assert_eq!(delay.delay_samples(), 1);
        delay.set_delay_samples(64);
        assert_eq!(delay.delay_samples(), 8);

        delay.set_feedback(-0.5);
        assert_eq!(delay.feedback(), 0.0);
        delay.set_feedback(1.5);
        assert_eq!(delay.feedback(), 0.98);
        delay.set_feedback(f32::NAN);
        assert_eq!(delay.feedback(), 0.4);
        delay.set_feedback(f32::INFINITY);
        assert_eq!(delay.feedback(), 0.98);

        delay.set_cross_feed(-1.0);
        assert_eq!(delay.cross_feed(), 0.0);
        delay.set_cross_feed(2.0);
        assert_eq!(delay.cross_feed(), 1.0);
        delay.set_cross_feed(f32::NAN);
        assert_eq!(delay.cross_feed(), 0.0);

        delay.set_damping(2.0);
        assert_eq!(delay.damping(), 1.0);
        delay.set_damping(f32::NEG_INFINITY);
        assert_eq!(delay.damping(), 0.0);

        delay.set_mix(f32::INFINITY);
        assert_eq!(delay.mix(), 1.0);
        delay.set_mix(f32::NAN);
        assert_eq!(delay.mix(), 0.5);

        let mut zero_cap = StereoDelay::<0>::new();
        zero_cap.set_delay_samples(4);
        assert_eq!(zero_cap.delay_samples(), 0);
        assert_eq!(zero_cap.process_frame(0.8, -0.4), (0.4, -0.2));
    }

    #[test]
    fn test_stereo_delay_impulse_timing_and_feedback_decay() {
        let mut delay = StereoDelay::<4>::new();
        delay.set_delay_samples(4);
        delay.set_feedback(0.5);
        delay.set_cross_feed(0.0);
        delay.set_damping(0.0);
        delay.set_mix(1.0);

        assert_eq!(delay.process_frame(1.0, 0.0), (0.0, 0.0));
        for frame in 1..=12 {
            let (l, r) = delay.process_frame(0.0, 0.0);
            let expected_l = match frame {
                4 => 1.0,
                8 => 0.5,
                12 => 0.25,
                _ => 0.0,
            };
            assert!((l - expected_l).abs() < 1e-6, "frame {frame}: {l}");
            assert_eq!(r, 0.0);
        }
    }

    #[test]
    fn test_stereo_delay_damping_attenuates_repeats() {
        let mut delay = StereoDelay::<4>::new();
        delay.set_delay_samples(2);
        delay.set_feedback(0.8);
        delay.set_damping(0.5);
        delay.set_mix(1.0);

        assert_eq!(delay.process_frame(1.0, 0.0), (0.0, 0.0));
        assert_eq!(delay.process_frame(0.0, 0.0), (0.0, 0.0));
        assert!((delay.process_frame(0.0, 0.0).0 - 1.0).abs() < 1e-6);
        assert_eq!(delay.process_frame(0.0, 0.0), (0.0, 0.0));
        let second_echo = delay.process_frame(0.0, 0.0).0;
        assert!((second_echo - 0.4).abs() < 1e-6, "got {second_echo}");
    }

    #[test]
    fn test_stereo_delay_ping_pong_cross_channel_echo() {
        let mut delay = StereoDelay::<8>::new();
        delay.set_delay_samples(2);
        delay.set_feedback(0.5);
        delay.set_cross_feed(1.0);
        delay.set_mix(1.0);

        assert_eq!(delay.process_frame(1.0, 0.0), (0.0, 0.0));
        for frame in 1..=8 {
            let (l, r) = delay.process_frame(0.0, 0.0);
            let (exp_l, exp_r) = match frame {
                2 => (1.0, 0.0),
                4 => (0.0, 0.5),
                6 => (0.25, 0.0),
                8 => (0.0, 0.125),
                _ => (0.0, 0.0),
            };
            assert!((l - exp_l).abs() < 1e-6, "L frame {frame}: {l}");
            assert!((r - exp_r).abs() < 1e-6, "R frame {frame}: {r}");
        }
    }

    #[test]
    fn test_stereo_delay_zero_input_silence() {
        let mut delay = StereoDelay::<16>::new();
        delay.set_feedback(0.95);
        delay.set_cross_feed(0.75);
        delay.set_mix(0.6);

        for _ in 0..32 {
            assert_eq!(delay.process_frame(0.0, -0.0), (0.0, 0.0));
        }
    }

    #[test]
    fn test_stereo_delay_reset_and_block_parity() {
        let mut frame_delay = StereoDelay::<8>::new();
        frame_delay.set_delay_samples(2);
        frame_delay.set_feedback(0.6);
        frame_delay.set_cross_feed(0.5);
        frame_delay.set_mix(0.75);
        let mut block_delay = frame_delay.clone();

        let mut left = [1.0, 0.0, f32::NAN, -0.5, 0.0, f32::INFINITY];
        let mut right = [0.0, -0.5, 0.25, 0.0];
        let mut expected_l = left;
        let mut expected_r = right;
        for (l, r) in expected_l.iter_mut().zip(expected_r.iter_mut()) {
            (*l, *r) = frame_delay.process_frame(*l, *r);
        }

        block_delay.process_block(&mut left, &mut right);
        assert_eq!(&left[..4], &expected_l[..4]);
        assert_eq!(right, expected_r);
        assert!(left[..4].iter().chain(right.iter()).all(|s| s.is_finite()));
        assert_eq!(left[4], 0.0);
        assert_eq!(left[5], f32::INFINITY);

        block_delay.reset();
        for _ in 0..8 {
            assert_eq!(block_delay.process_frame(0.0, 0.0), (0.0, 0.0));
        }
    }

    #[test]
    fn test_stereo_delay_zero_mix_bypass() {
        let mut delay = StereoDelay::<64>::new();
        delay.set_mix(0.0);
        for i in 0..32 {
            let l = (i as f32 * 0.1).sin();
            let r = (i as f32 * 0.1).cos();
            let (out_l, out_r) = delay.process_frame(l, r);
            assert!((out_l - l).abs() < 1e-6);
            assert!((out_r - r).abs() < 1e-6);
        }
    }

    #[test]
    fn test_stereo_delay_non_finite_input_safety() {
        let mut delay = StereoDelay::<64>::new();
        for (l, r) in [(f32::NAN, 0.25), (0.25, f32::INFINITY), (f32::NEG_INFINITY, f32::NAN)] {
            let (out_l, out_r) = delay.process_frame(l, r);
            assert!(out_l.is_finite() && out_r.is_finite());
        }
        let (rec_l, rec_r) = delay.process_frame(0.1, -0.1);
        assert!(rec_l.is_finite() && rec_r.is_finite());
    }

    #[test]
    fn test_stereo_delay_reset_clears_buffers() {
        let mut delay = StereoDelay::<64>::new();
        delay.set_mix(1.0);
        for _ in 0..16 {
            let _ = delay.process_frame(0.8, -0.8);
        }
        delay.reset();
        let (out_l, out_r) = delay.process_frame(0.0, 0.0);
        assert_eq!(out_l, 0.0);
        assert_eq!(out_r, 0.0);
    }

    #[test]
    fn test_stereo_delay_feedback_and_mix_clamping() {
        let mut delay = StereoDelay::<64>::new();
        delay.set_feedback(f32::NAN);
        delay.set_mix(f32::INFINITY);
        let (out_l, out_r) = delay.process_frame(0.5, -0.5);
        assert!(out_l.is_finite() && out_r.is_finite());
    }

    #[test]
    fn test_stereo_delay_zero_input_silence_extended() {
        let mut delay = StereoDelay::<64>::new();
        for _ in 0..32 {
            let (out_l, out_r) = delay.process_frame(0.0, 0.0);
            assert_eq!(out_l, 0.0);
            assert_eq!(out_r, 0.0);
        }
    }

    #[test]
    fn test_delay_line_reset_clears_buffer() {
        let mut delay = StereoDelay::<32>::new();
        delay.set_feedback(0.5);
        for _ in 0..8 {
            let _ = delay.process_frame(0.9, 0.9);
        }
        delay.reset();
        assert_eq!(delay.process_frame(0.0, 0.0), (0.0, 0.0));
    }
}
