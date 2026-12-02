//! Zero-allocation no_std stereo flanger with feedback and quadrature LFO.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 0.5;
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
            sample_rate_hz: sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ),
            rate_hz: DEFAULT_RATE_HZ,
            depth_samples: max_delay * 0.25,
            base_delay_samples: max_delay * 0.5,
            feedback: DEFAULT_FEEDBACK,
            mix: DEFAULT_MIX,
        }
    }
}

impl<const N: usize> Default for StereoFlanger<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
