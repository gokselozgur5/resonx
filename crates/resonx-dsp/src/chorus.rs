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

    /// Clears delay buffers and resets LFO phase without altering parameters.
    pub fn reset(&mut self) {
        self.left_buf.fill(0.0);
        self.right_buf.fill(0.0);
        self.write_idx = 0;
        self.lfo_phase = 0.0;
    }
}

impl<const N: usize> Default for StereoChorus<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
