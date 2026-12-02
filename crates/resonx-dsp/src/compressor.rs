//! Zero-allocation no_std dynamic range compressor.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

/// Zero-allocation feedforward dynamic range compressor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Compressor {
    sample_rate_hz: f32,
    threshold_db: f32,
    ratio: f32,
    attack_ms: f32,
    release_ms: f32,
    makeup_db: f32,
    gain_reduction_db: f32,
}

impl Compressor {
    /// Creates a compressor with bus defaults at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz: sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ),
            threshold_db: -18.0,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            makeup_db: 0.0,
            gain_reduction_db: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz.
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the compression threshold in decibels (`-60.0..=0.0`).
    pub fn threshold_db(&self) -> f32 {
        self.threshold_db
    }

    /// Returns the compression ratio (`1.0..=20.0`).
    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// Returns the attack time constant in milliseconds (`0.1..=200.0`).
    pub fn attack_ms(&self) -> f32 {
        self.attack_ms
    }

    /// Returns the release time constant in milliseconds (`5.0..=2000.0`).
    pub fn release_ms(&self) -> f32 {
        self.release_ms
    }

    /// Returns the output makeup gain in decibels (`-12.0..=24.0`).
    pub fn makeup_db(&self) -> f32 {
        self.makeup_db
    }

    /// Returns the current gain reduction amount in decibels (non-negative).
    pub fn gain_reduction_db(&self) -> f32 {
        self.gain_reduction_db
    }
}

impl Default for Compressor {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
