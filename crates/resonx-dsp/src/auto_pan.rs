//! Zero-allocation no_std constant-power stereo LFO auto-panner.

use crate::math::clamp_f32;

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
}

impl Default for AutoPan {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
