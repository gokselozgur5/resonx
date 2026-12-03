//! Zero-allocation no_std dynamic range compressor.

use crate::math::{abs_f32, clamp_f32, db_to_linear, fast_exp2, linear_to_db};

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

#[inline]
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    clamp_f32(
        fast_exp2(-core::f32::consts::LOG2_E / samples),
        0.0,
        0.999_999_9,
    )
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
    attack_coeff: f32,
    release_coeff: f32,
}

impl Compressor {
    /// Creates a compressor with bus defaults at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            threshold_db: DEFAULT_THRESHOLD_DB,
            ratio: DEFAULT_RATIO,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            makeup_db: DEFAULT_MAKEUP_DB,
            gain_reduction_db: 0.0,
            attack_coeff: time_coeff(DEFAULT_ATTACK_MS, sr),
            release_coeff: time_coeff(DEFAULT_RELEASE_MS, sr),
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
        self.attack_coeff = time_coeff(self.attack_ms, self.sample_rate_hz);
        self.release_coeff = time_coeff(self.release_ms, self.sample_rate_hz);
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
        self.attack_coeff = time_coeff(self.attack_ms, self.sample_rate_hz);
    }

    /// Sets release time clamped to `5.0..=2000.0` ms, defaulting on `NaN`.
    pub fn set_release_ms(&mut self, release_ms: f32) {
        self.release_ms = sanitize_param(release_ms, 5.0, 2000.0, DEFAULT_RELEASE_MS);
        self.release_coeff = time_coeff(self.release_ms, self.sample_rate_hz);
    }

    /// Sets makeup gain clamped to `-12.0..=24.0` dB, defaulting on `NaN`.
    pub fn set_makeup_db(&mut self, makeup_db: f32) {
        self.makeup_db = sanitize_param(makeup_db, -12.0, 24.0, DEFAULT_MAKEUP_DB);
    }

    /// Clears the envelope detector and gain reduction state without altering parameters.
    pub fn reset(&mut self) {
        self.gain_reduction_db = 0.0;
    }

    /// Processes a single mono audio sample through the compressor without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = if input.is_finite() { input } else { 0.0 };
        let level_db = linear_to_db(abs_f32(x));
        let target_gr_db = if level_db > self.threshold_db && self.ratio > 1.0 {
            (level_db - self.threshold_db) * (1.0 - 1.0 / self.ratio)
        } else {
            0.0
        };
        let coeff = if target_gr_db > self.gain_reduction_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain_reduction_db = coeff * self.gain_reduction_db + (1.0 - coeff) * target_gr_db;
        if self.gain_reduction_db < 1e-6 && target_gr_db == 0.0 {
            self.gain_reduction_db = 0.0;
        }
        if x == 0.0 {
            return 0.0;
        }
        x * db_to_linear(self.makeup_db - self.gain_reduction_db)
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for Compressor {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::Compressor as C;

    fn check(c: &mut C, set: fn(&mut C, f32), get: fn(&C) -> f32, lo: f32, hi: f32, def: f32) {
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
        ] {
            set(c, v);
            assert_eq!(get(c), exp);
        }
    }

    #[test]
    fn test_compressor_parameter_clamping_and_non_finite() {
        let mut c = C::new(f32::NAN);
        assert_eq!(c.sample_rate_hz(), 44_100.0);
        assert_eq!(c, C::default());
        check(
            &mut c,
            C::set_sample_rate_hz,
            C::sample_rate_hz,
            1.0,
            384_000.0,
            44_100.0,
        );
        check(
            &mut c,
            C::set_threshold_db,
            C::threshold_db,
            -60.0,
            0.0,
            -18.0,
        );
        check(&mut c, C::set_ratio, C::ratio, 1.0, 20.0, 4.0);
        check(&mut c, C::set_attack_ms, C::attack_ms, 0.1, 200.0, 10.0);
        check(&mut c, C::set_release_ms, C::release_ms, 5.0, 2000.0, 100.0);
        check(&mut c, C::set_makeup_db, C::makeup_db, -12.0, 24.0, 0.0);
    }

    #[test]
    fn test_compressor_zero_input_and_unity_below_threshold() {
        let mut comp = C::new(44_100.0);
        comp.set_threshold_db(-12.0);
        comp.set_ratio(6.0);
        comp.set_makeup_db(6.0);
        for s in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(comp.process_sample(s), 0.0);
            assert_eq!(comp.gain_reduction_db(), 0.0);
        }
        comp.set_makeup_db(0.0);
        for s in [0.1, -0.1, 0.2, -0.2] {
            assert_eq!(comp.process_sample(s), s);
            assert_eq!(comp.gain_reduction_db(), 0.0);
        }
    }

    #[test]
    fn test_compressor_gain_reduction_and_makeup_above_threshold() {
        let mut comp = C::new(44_100.0);
        comp.set_threshold_db(-20.0);
        comp.set_ratio(4.0);
        comp.set_attack_ms(0.1);
        let mut out = 0.0;
        for _ in 0..256 {
            out = comp.process_sample(0.5);
        }
        assert!((comp.gain_reduction_db() - 10.485).abs() < 0.1);
        assert!((out - 0.1495).abs() < 0.01);

        let mut boosted = C::new(44_100.0);
        boosted.set_threshold_db(-20.0);
        boosted.set_ratio(4.0);
        boosted.set_attack_ms(0.1);
        boosted.set_makeup_db(6.0);
        let mut boosted_out = 0.0;
        for _ in 0..256 {
            boosted_out = boosted.process_sample(0.5);
        }
        assert!((boosted_out - out * 1.995).abs() < 0.02);
    }

    #[test]
    fn test_compressor_attack_and_release_envelope() {
        let mut fast_atk = C::new(1_000.0);
        fast_atk.set_threshold_db(-20.0);
        fast_atk.set_attack_ms(1.0);
        let mut slow_atk = fast_atk;
        slow_atk.set_attack_ms(50.0);
        for _ in 0..5 {
            fast_atk.process_sample(0.5);
            slow_atk.process_sample(0.5);
        }
        assert!(fast_atk.gain_reduction_db() > slow_atk.gain_reduction_db());
        assert!(slow_atk.gain_reduction_db() > 0.0);

        let mut fast_rel = C::new(1_000.0);
        fast_rel.set_threshold_db(-20.0);
        fast_rel.set_attack_ms(0.1);
        fast_rel.set_release_ms(5.0);
        let mut slow_rel = fast_rel;
        slow_rel.set_release_ms(200.0);
        for _ in 0..50 {
            fast_rel.process_sample(0.5);
            slow_rel.process_sample(0.5);
        }
        let peak_gr = fast_rel.gain_reduction_db();
        for _ in 0..10 {
            fast_rel.process_sample(0.0);
            slow_rel.process_sample(0.0);
        }
        assert!(fast_rel.gain_reduction_db() < slow_rel.gain_reduction_db());
        assert!(slow_rel.gain_reduction_db() < peak_gr);
    }

    #[test]
    fn test_compressor_reset_and_block_parity() {
        let mut sample_comp = C::new(48_000.0);
        sample_comp.set_threshold_db(-18.0);
        sample_comp.set_ratio(6.0);
        sample_comp.set_makeup_db(3.0);
        let fresh = sample_comp;
        let mut block_comp = sample_comp;

        let mut block = [0.0, 0.5, -0.5, 0.1, f32::NAN, f32::INFINITY];
        let mut expected = block;
        for s in &mut expected {
            *s = sample_comp.process_sample(*s);
        }
        block_comp.process_block(&mut block);
        assert_eq!(block, expected);
        assert_eq!(
            block_comp.gain_reduction_db(),
            sample_comp.gain_reduction_db()
        );

        block_comp.reset();
        assert_eq!(block_comp, fresh);
    }

    #[test]
    fn non_finite_input_is_sanitized_to_zero() {
        let mut comp = super::Compressor::new(48_000.0);
        assert_eq!(comp.process_sample(f32::NAN), 0.0);
        assert_eq!(comp.process_sample(f32::INFINITY), 0.0);
        assert_eq!(comp.process_sample(f32::NEG_INFINITY), 0.0);
    }
}
