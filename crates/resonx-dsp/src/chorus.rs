//! Zero-allocation no_std stereo chorus with quadrature LFO modulation.

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 0.8;
const DEFAULT_MIX: f32 = 0.5;

/// Fixed-capacity zero-allocation stereo chorus with quadrature LFO modulation.
#[allow(dead_code)]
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
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.max(1.0)
        } else {
            DEFAULT_SAMPLE_RATE_HZ
        };
        Self {
            left_buf: [0.0; N],
            right_buf: [0.0; N],
            write_idx: 0,
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            depth_samples: N.saturating_sub(1) as f32 * 0.25,
            base_delay_samples: N.saturating_sub(1) as f32 * 0.5,
            mix: DEFAULT_MIX,
            lfo_phase: 0.0,
        }
    }
}

impl<const N: usize> Default for StereoChorus<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
