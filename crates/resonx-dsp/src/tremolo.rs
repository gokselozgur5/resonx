//! Zero-allocation no_std stereo LFO amplitude tremolo effect.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 4.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 25.0;
const DEFAULT_DEPTH: f32 = 0.75;
const DEFAULT_STEREO_PHASE_DEG: f32 = 0.0;
const MAX_STEREO_PHASE_DEG: f32 = 360.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

/// Zero-allocation stereo amplitude tremolo modulated by a phase-offset sine LFO.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoTremolo {
    sample_rate_hz: f32,
    rate_hz: f32,
    depth: f32,
    stereo_phase_deg: f32,
    lfo_phase: f32,
    phase_inc: f32,
    stereo_phase_offset: f32,
}

impl StereoTremolo {
    /// Creates a tremolo (`4.0` Hz rate, `0.75` depth, `0.0` deg stereo phase) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            depth: DEFAULT_DEPTH,
            stereo_phase_deg: DEFAULT_STEREO_PHASE_DEG,
            lfo_phase: 0.0,
            phase_inc: DEFAULT_RATE_HZ / sr,
            stereo_phase_offset: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the LFO modulation rate in Hertz (`0.05..=25.0`).
    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    /// Returns the LFO modulation depth in `0.0..=1.0`.
    pub fn depth(&self) -> f32 {
        self.depth
    }

    /// Returns the right-channel LFO phase offset in degrees (`0.0..=360.0`).
    pub fn stereo_phase_deg(&self) -> f32 {
        self.stereo_phase_deg
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        self.phase_inc = self.rate_hz / self.sample_rate_hz;
    }

    /// Sets LFO modulation rate in Hertz clamped to `0.05..=25.0`, defaulting on `NaN`.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        self.rate_hz = sanitize_param(rate_hz, MIN_RATE_HZ, MAX_RATE_HZ, DEFAULT_RATE_HZ);
        self.phase_inc = self.rate_hz / self.sample_rate_hz;
    }

    /// Sets LFO modulation depth clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_depth(&mut self, depth: f32) {
        self.depth = sanitize_param(depth, 0.0, 1.0, DEFAULT_DEPTH);
    }

    /// Sets right-channel LFO phase offset clamped to `0.0..=360.0` deg, defaulting on `NaN`.
    pub fn set_stereo_phase_deg(&mut self, stereo_phase_deg: f32) {
        self.stereo_phase_deg = sanitize_param(
            stereo_phase_deg,
            0.0,
            MAX_STEREO_PHASE_DEG,
            DEFAULT_STEREO_PHASE_DEG,
        );
        self.stereo_phase_offset = self.stereo_phase_deg / MAX_STEREO_PHASE_DEG;
    }
}

impl Default for StereoTremolo {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
