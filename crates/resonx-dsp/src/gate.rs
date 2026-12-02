//! Zero-allocation no_std noise gate processor.

use crate::math::{clamp_f32, fast_exp2};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_THRESHOLD_DB: f32 = -40.0;
const DEFAULT_ATTACK_MS: f32 = 1.0;
const DEFAULT_HOLD_MS: f32 = 50.0;
const DEFAULT_RELEASE_MS: f32 = 100.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    clamp_f32(
        fast_exp2(-core::f32::consts::LOG2_E / samples),
        0.0,
        0.999_999_9,
    )
}

#[inline]
fn hold_samples_for(hold_ms: f32, sample_rate_hz: f32) -> u32 {
    ((hold_ms * 0.001) * sample_rate_hz + 0.5) as u32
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
    attack_coeff: f32,
    release_coeff: f32,
    hold_samples: u32,
}

impl NoiseGate {
    /// Creates a noise gate with default dynamics settings at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            threshold_db: DEFAULT_THRESHOLD_DB,
            attack_ms: DEFAULT_ATTACK_MS,
            hold_ms: DEFAULT_HOLD_MS,
            release_ms: DEFAULT_RELEASE_MS,
            gain: 0.0,
            hold_remaining: 0,
            open: false,
            attack_coeff: time_coeff(DEFAULT_ATTACK_MS, sr),
            release_coeff: time_coeff(DEFAULT_RELEASE_MS, sr),
            hold_samples: hold_samples_for(DEFAULT_HOLD_MS, sr),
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

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        self.attack_coeff = time_coeff(self.attack_ms, self.sample_rate_hz);
        self.release_coeff = time_coeff(self.release_ms, self.sample_rate_hz);
        self.hold_samples = hold_samples_for(self.hold_ms, self.sample_rate_hz);
        self.hold_remaining = self.hold_remaining.min(self.hold_samples);
    }

    /// Sets threshold clamped to `-80.0..=0.0` dB, defaulting on `NaN`.
    pub fn set_threshold_db(&mut self, threshold_db: f32) {
        self.threshold_db = sanitize_param(threshold_db, -80.0, 0.0, DEFAULT_THRESHOLD_DB);
    }

    /// Sets attack time clamped to `0.1..=100.0` ms, defaulting on `NaN`.
    pub fn set_attack_ms(&mut self, attack_ms: f32) {
        self.attack_ms = sanitize_param(attack_ms, 0.1, 100.0, DEFAULT_ATTACK_MS);
        self.attack_coeff = time_coeff(self.attack_ms, self.sample_rate_hz);
    }

    /// Sets hold duration clamped to `0.0..=1000.0` ms, defaulting on `NaN`.
    pub fn set_hold_ms(&mut self, hold_ms: f32) {
        self.hold_ms = sanitize_param(hold_ms, 0.0, 1000.0, DEFAULT_HOLD_MS);
        self.hold_samples = hold_samples_for(self.hold_ms, self.sample_rate_hz);
        self.hold_remaining = self.hold_remaining.min(self.hold_samples);
    }

    /// Sets release time clamped to `5.0..=2000.0` ms, defaulting on `NaN`.
    pub fn set_release_ms(&mut self, release_ms: f32) {
        self.release_ms = sanitize_param(release_ms, 5.0, 2000.0, DEFAULT_RELEASE_MS);
        self.release_coeff = time_coeff(self.release_ms, self.sample_rate_hz);
    }
}

impl Default for NoiseGate {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
