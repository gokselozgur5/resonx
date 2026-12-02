//! Zero-allocation no_std noise gate processor.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

/// Zero-allocation envelope-following noise gate with hold timer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseGate {
    sample_rate_hz: f32,
    threshold_db: f32,
    attack_ms: f32,
    hold_ms: f32,
    release_ms: f32,
    gain: f32,
    hold_remaining: u32,
    open: bool,
}

impl NoiseGate {
    /// Creates a noise gate with default dynamics settings at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz: sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ),
            threshold_db: -40.0,
            attack_ms: 1.0,
            hold_ms: 50.0,
            release_ms: 100.0,
            gain: 0.0,
            hold_remaining: 0,
            open: false,
        }
    }

    /// Returns the configured sample rate in Hertz.
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the gate threshold in decibels (`-80.0..=0.0`).
    pub fn threshold_db(&self) -> f32 {
        self.threshold_db
    }

    /// Returns the attack time constant in milliseconds (`0.1..=100.0`).
    pub fn attack_ms(&self) -> f32 {
        self.attack_ms
    }

    /// Returns the hold duration in milliseconds (`0.0..=1000.0`).
    pub fn hold_ms(&self) -> f32 {
        self.hold_ms
    }

    /// Returns the release time constant in milliseconds (`5.0..=2000.0`).
    pub fn release_ms(&self) -> f32 {
        self.release_ms
    }

    /// Returns the current linear envelope gain in `0.0..=1.0`.
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Returns whether the gate is open (signal above threshold or hold timer active).
    pub fn is_open(&self) -> bool {
        self.open
    }
}

impl Default for NoiseGate {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
