//! Zero-allocation no_std dynamic range compressor.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_THRESHOLD_DB: f32 = -18.0;
const DEFAULT_RATIO: f32 = 4.0;
const DEFAULT_ATTACK_MS: f32 = 10.0;
const DEFAULT_RELEASE_MS: f32 = 100.0;
const DEFAULT_MAKEUP_DB: f32 = 0.0;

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
            threshold_db: DEFAULT_THRESHOLD_DB,
            ratio: DEFAULT_RATIO,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            makeup_db: DEFAULT_MAKEUP_DB,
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

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
    }

    /// Sets threshold clamped to `-60.0..=0.0` dB, defaulting on `NaN`.
    pub fn set_threshold_db(&mut self, threshold_db: f32) {
        self.threshold_db = sanitize_param(threshold_db, -60.0, 0.0, DEFAULT_THRESHOLD_DB);
    }

    /// Sets compression ratio clamped to `1.0..=20.0`, defaulting on `NaN`.
    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = sanitize_param(ratio, 1.0, 20.0, DEFAULT_RATIO);
    }

    /// Sets attack time clamped to `0.1..=200.0` ms, defaulting on `NaN`.
    pub fn set_attack_ms(&mut self, attack_ms: f32) {
        self.attack_ms = sanitize_param(attack_ms, 0.1, 200.0, DEFAULT_ATTACK_MS);
    }

    /// Sets release time clamped to `5.0..=2000.0` ms, defaulting on `NaN`.
    pub fn set_release_ms(&mut self, release_ms: f32) {
        self.release_ms = sanitize_param(release_ms, 5.0, 2000.0, DEFAULT_RELEASE_MS);
    }

    /// Sets makeup gain clamped to `-12.0..=24.0` dB, defaulting on `NaN`.
    pub fn set_makeup_db(&mut self, makeup_db: f32) {
        self.makeup_db = sanitize_param(makeup_db, -12.0, 24.0, DEFAULT_MAKEUP_DB);
    }
}

impl Default for Compressor {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
