//! Zero-allocation no_std peak envelope follower.

use crate::math::{abs_f32, clamp_f32, fast_exp2};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_ATTACK_MS: f32 = 5.0;
const DEFAULT_RELEASE_MS: f32 = 50.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let decay = -core::f32::consts::LOG2_E / ((time_ms * 0.001) * sample_rate_hz);
    clamp_f32(fast_exp2(decay), 0.0, 0.999_999_9)
}

/// Zero-allocation peak envelope follower with independent attack and release.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFollower {
    sample_rate_hz: f32,
    attack_ms: f32,
    release_ms: f32,
    level: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl EnvelopeFollower {
    /// Creates an envelope follower with default timing at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            level: 0.0,
            attack_coeff: time_coeff(DEFAULT_ATTACK_MS, sr),
            release_coeff: time_coeff(DEFAULT_RELEASE_MS, sr),
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the attack time constant in milliseconds (`0.05..=500.0`).
    pub fn attack_ms(&self) -> f32 {
        self.attack_ms
    }

    /// Returns the release time constant in milliseconds (`1.0..=2000.0`).
    pub fn release_ms(&self) -> f32 {
        self.release_ms
    }

    /// Returns the current tracked envelope amplitude level.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        self.attack_coeff = time_coeff(self.attack_ms, self.sample_rate_hz);
        self.release_coeff = time_coeff(self.release_ms, self.sample_rate_hz);
    }

    /// Sets attack time clamped to `0.05..=500.0` ms, defaulting on `NaN`.
    pub fn set_attack_ms(&mut self, attack_ms: f32) {
        self.attack_ms = sanitize_param(attack_ms, 0.05, 500.0, DEFAULT_ATTACK_MS);
        self.attack_coeff = time_coeff(self.attack_ms, self.sample_rate_hz);
    }

    /// Sets release time clamped to `1.0..=2000.0` ms, defaulting on `NaN`.
    pub fn set_release_ms(&mut self, release_ms: f32) {
        self.release_ms = sanitize_param(release_ms, 1.0, 2000.0, DEFAULT_RELEASE_MS);
        self.release_coeff = time_coeff(self.release_ms, self.sample_rate_hz);
    }

    /// Resets the tracked envelope level to zero without altering parameters.
    pub fn reset(&mut self) {
        self.level = 0.0;
    }

    /// Processes a single mono audio sample and returns the tracked envelope level.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let rect = if input.is_finite() {
            abs_f32(input)
        } else {
            0.0
        };
        let coeff = if rect > self.level {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = coeff * self.level + (1.0 - coeff) * rect;
        self.level = if !next.is_finite() {
            rect
        } else if rect == 0.0 && next < 1e-6 {
            0.0
        } else {
            next
        };
        self.level
    }

    /// Processes a mono audio buffer in place with envelope levels without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for EnvelopeFollower {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::EnvelopeFollower as E;
    use crate::math::abs_f32;

    fn check(e: &mut E, set: fn(&mut E, f32), get: fn(&E) -> f32, lo: f32, hi: f32, def: f32) {
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
        ] {
            set(e, v);
            assert_eq!(get(e), exp);
        }
    }

    #[test]
    fn test_envelope_follower_parameter_clamping_and_non_finite() {
        let mut e = E::new(f32::NAN);
        assert_eq!(e.sample_rate_hz(), 44_100.0);
        assert_eq!(e, E::default());
        assert_eq!(e.level(), 0.0);
        assert_eq!(E::new(0.0).sample_rate_hz(), 1.0);
        assert_eq!(E::new(500_000.0).sample_rate_hz(), 384_000.0);
        check(
            &mut e,
            E::set_sample_rate_hz,
            E::sample_rate_hz,
            1.0,
            384_000.0,
            44_100.0,
        );
        check(&mut e, E::set_attack_ms, E::attack_ms, 0.05, 500.0, 5.0);
        check(&mut e, E::set_release_ms, E::release_ms, 1.0, 2000.0, 50.0);
    }

    #[test]
    fn test_envelope_follower_attack_rise_and_rectification() {
        let mut neg = E::new(1_000.0);
        neg.set_attack_ms(5.0);
        let mut pos = neg;
        let mut prev = 0.0;
        for _ in 0..5 {
            let out = neg.process_sample(-0.8);
            assert_eq!(out, neg.level());
            assert_eq!(out, pos.process_sample(0.8));
            assert!(out > prev && out <= 0.8);
            prev = out;
        }
        assert!(abs_f32(neg.level() - 0.8 * 0.632_120_55) < 0.02);

        let mut fast = E::new(1_000.0);
        fast.set_attack_ms(1.0);
        let mut slow = fast;
        slow.set_attack_ms(50.0);
        for _ in 0..5 {
            fast.process_sample(0.5);
            slow.process_sample(0.5);
        }
        assert!(fast.level() > slow.level() && slow.level() > 0.0);
    }

    #[test]
    fn test_envelope_follower_release_decay_and_rate_update() {
        let mut env = E::new(1_000.0);
        env.set_attack_ms(0.05);
        env.set_release_ms(20.0);
        for _ in 0..20 {
            env.process_sample(1.0);
        }
        let peak = env.level();
        let mut prev = peak;
        for _ in 0..20 {
            let out = env.process_sample(0.0);
            assert!(out < prev && out > 0.0);
            prev = out;
        }
        assert!(abs_f32(env.level() - peak * 0.367_879_45) < 0.02);

        let mut fast = E::new(1_000.0);
        fast.set_attack_ms(0.05);
        fast.set_release_ms(5.0);
        for _ in 0..20 {
            fast.process_sample(1.0);
        }
        let mut slow = fast;
        slow.set_release_ms(200.0);
        let mut hi_sr = fast;
        hi_sr.set_sample_rate_hz(4_000.0);
        for _ in 0..10 {
            fast.process_sample(0.0);
            slow.process_sample(0.0);
            hi_sr.process_sample(0.0);
        }
        assert!(fast.level() < slow.level() && slow.level() < 1.0);
        assert!(hi_sr.level() > fast.level());
    }

    #[test]
    fn test_envelope_follower_zero_input_silence_and_finite_safety() {
        let mut env = E::new(1_000.0);
        env.set_attack_ms(0.05);
        env.set_release_ms(5.0);
        for s in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let out = env.process_sample(s);
            assert_eq!(out.to_bits(), 0);
            assert_eq!(env.level().to_bits(), 0);
        }
        assert!(env.process_sample(f32::MAX).is_finite());
        for _ in 0..2000 {
            let _ = env.process_sample(0.0);
        }
        assert_eq!(env.level(), 0.0);
    }

    #[test]
    fn test_envelope_follower_reset_and_block_parity() {
        let mut sample_env = E::new(48_000.0);
        sample_env.set_attack_ms(2.0);
        sample_env.set_release_ms(40.0);
        let fresh = sample_env;
        let mut block_env = sample_env;

        let mut block = [0.0, 0.5, -0.5, 0.1, f32::NAN, f32::INFINITY, -0.2];
        let mut expected = block;
        for s in &mut expected {
            *s = sample_env.process_sample(*s);
        }
        block_env.process_block(&mut block);
        assert_eq!(block, expected);
        assert_eq!(block_env.level(), sample_env.level());

        block_env.reset();
        assert_eq!(block_env, fresh);
        assert_eq!(block_env.level(), 0.0);
    }

    #[test]
    fn test_envelope_follower_zero_input_decays_to_near_silence() {
        let mut env = super::EnvelopeFollower::new(44100.0);
        env.set_attack_ms(0.1);
        env.set_release_ms(5.0);
        for _ in 0..500 {
            env.process_sample(1.0);
        }
        assert!(env.level() > 0.9);
        for _ in 0..5000 {
            env.process_sample(0.0);
        }
        assert!(env.level() < 1e-4);
    }
}
