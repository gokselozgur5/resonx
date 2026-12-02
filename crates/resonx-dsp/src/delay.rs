//! Zero-allocation stereo feedback delay with ping-pong cross-feed and damping.

const DEFAULT_FEEDBACK: f32 = 0.4;
const DEFAULT_MIX: f32 = 0.5;

/// Fixed-capacity zero-allocation stereo delay line with ping-pong and damping.
#[allow(dead_code)]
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

    /// Clears delay buffers and damping state without altering parameters.
    pub fn reset(&mut self) {
        self.left_buf.fill(0.0);
        self.right_buf.fill(0.0);
        self.write_idx = 0;
        self.lp_left = 0.0;
        self.lp_right = 0.0;
    }
}

impl<const N: usize> Default for StereoDelay<N> {
    fn default() -> Self {
        Self::new()
    }
}
