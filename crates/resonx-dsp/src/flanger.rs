//! Zero-allocation no_std stereo flanger with feedback and quadrature LFO.

use crate::math::clamp_f32;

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

/// Fixed-capacity zero-allocation stereo flanger with feedback resonance.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoFlanger<const N: usize> {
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
}

impl<const N: usize> Default for StereoFlanger<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
