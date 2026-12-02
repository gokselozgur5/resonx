//! Zero-allocation no_std first-order shelving tilt equalizer.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_TILT_DB: f32 = 0.0;
const MIN_TILT_DB: f32 = -12.0;
const MAX_TILT_DB: f32 = 12.0;
const DEFAULT_PIVOT_HZ: f32 = 1000.0;
const MIN_PIVOT_HZ: f32 = 200.0;
const MAX_PIVOT_HZ: f32 = 5000.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

/// First-order shelving tilt equalizer around a configurable pivot frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEq {
    sample_rate_hz: f32,
    tilt_db: f32,
    pivot_hz: f32,
    b0: f32,
    b1: f32,
    a1: f32,
    z1: f32,
}

impl TiltEq {
    /// Creates a flat tilt equalizer (`0.0` dB, `1000.0` Hz pivot) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            tilt_db: DEFAULT_TILT_DB,
            pivot_hz: DEFAULT_PIVOT_HZ,
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            z1: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the tilt shelf gain in decibels (`-12.0..=12.0`).
    pub fn tilt_db(&self) -> f32 {
        self.tilt_db
    }

    /// Returns the tilt pivot frequency in Hertz (`200.0..=5000.0`).
    pub fn pivot_hz(&self) -> f32 {
        self.pivot_hz
    }
}

impl Default for TiltEq {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
