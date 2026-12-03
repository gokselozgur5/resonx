//! Zero-allocation no_std noise gate processor.

use crate::math::{abs_f32, clamp_f32, fast_exp2, linear_to_db};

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

    /// Resets the envelope gain, hold timer, and open state without altering parameters.
    pub fn reset(&mut self) {
        self.gain = 0.0;
        self.hold_remaining = 0;
        self.open = false;
    }

    /// Processes a single mono audio sample through the noise gate without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = if input.is_finite() { input } else { 0.0 };
        self.open = if linear_to_db(abs_f32(x)) >= self.threshold_db {
            self.hold_remaining = self.hold_samples;
            true
        } else if self.hold_remaining > 0 {
            self.hold_remaining -= 1;
            true
        } else {
            false
        };
        let target = if self.open { 1.0 } else { 0.0 };
        let coeff = if target > self.gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain = coeff * self.gain + (1.0 - coeff) * target;
        if target == 0.0 && self.gain < 1e-6 {
            self.gain = 0.0;
        } else if target == 1.0 && 1.0 - self.gain < 1e-6 {
            self.gain = 1.0;
        }
        if x == 0.0 || self.gain == 0.0 {
            0.0
        } else {
            x * self.gain
        }
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for NoiseGate {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::NoiseGate as G;

    fn check(g: &mut G, set: fn(&mut G, f32), get: fn(&G) -> f32, lo: f32, hi: f32, def: f32) {
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
        ] {
            set(g, v);
            assert_eq!(get(g), exp);
        }
    }

    #[test]
    fn test_noise_gate_parameter_clamping_and_non_finite() {
        let mut g = G::new(f32::NAN);
        assert_eq!(g.sample_rate_hz(), 44_100.0);
        assert_eq!(g, G::default());
        check(
            &mut g,
            G::set_sample_rate_hz,
            G::sample_rate_hz,
            1.0,
            384_000.0,
            44_100.0,
        );
        check(
            &mut g,
            G::set_threshold_db,
            G::threshold_db,
            -80.0,
            0.0,
            -40.0,
        );
        check(&mut g, G::set_attack_ms, G::attack_ms, 0.1, 100.0, 1.0);
        check(&mut g, G::set_hold_ms, G::hold_ms, 0.0, 1000.0, 50.0);
        check(&mut g, G::set_release_ms, G::release_ms, 5.0, 2000.0, 100.0);
    }

    #[test]
    fn test_noise_gate_silence_gating_and_passthrough() {
        let mut gate = G::new(44_100.0);
        gate.set_threshold_db(-20.0);
        gate.set_attack_ms(0.1);

        for s in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(gate.process_sample(s), 0.0);
            assert!(!gate.is_open());
            assert_eq!(gate.gain(), 0.0);
        }

        for s in [0.05, -0.05, 0.01, -0.01] {
            assert_eq!(gate.process_sample(s), 0.0);
            assert!(!gate.is_open());
            assert_eq!(gate.gain(), 0.0);
        }

        for _ in 0..256 {
            let _ = gate.process_sample(0.5);
        }
        assert!(gate.is_open());
        assert_eq!(gate.gain(), 1.0);
        assert_eq!(gate.process_sample(0.5), 0.5);
        assert_eq!(gate.process_sample(-0.5), -0.5);
    }

    #[test]
    fn test_noise_gate_hold_timer_and_release_transition() {
        let mut gate = G::new(1_000.0);
        gate.set_threshold_db(-20.0);
        gate.set_attack_ms(0.1);
        gate.set_hold_ms(5.0);
        gate.set_release_ms(20.0);

        for _ in 0..20 {
            let _ = gate.process_sample(0.5);
        }
        assert!(gate.is_open());
        assert_eq!(gate.gain(), 1.0);

        for _ in 0..5 {
            assert_eq!(gate.process_sample(0.02), 0.02);
            assert!(gate.is_open());
            assert_eq!(gate.gain(), 1.0);
        }

        let release_out = gate.process_sample(0.02);
        assert!(!gate.is_open());
        assert!(gate.gain() < 1.0 && release_out < 0.02);

        for _ in 0..500 {
            let _ = gate.process_sample(0.0);
        }
        assert_eq!(gate.gain(), 0.0);
    }

    #[test]
    fn test_noise_gate_attack_and_release_envelope() {
        let mut fast_atk = G::new(1_000.0);
        fast_atk.set_threshold_db(-20.0);
        fast_atk.set_attack_ms(1.0);
        let mut slow_atk = fast_atk;
        slow_atk.set_attack_ms(50.0);
        for _ in 0..5 {
            fast_atk.process_sample(0.5);
            slow_atk.process_sample(0.5);
        }
        assert!(fast_atk.gain() > slow_atk.gain() && slow_atk.gain() > 0.0);

        let mut fast_rel = G::new(1_000.0);
        fast_rel.set_threshold_db(-20.0);
        fast_rel.set_attack_ms(0.1);
        fast_rel.set_hold_ms(0.0);
        fast_rel.set_release_ms(5.0);
        let mut slow_rel = fast_rel;
        slow_rel.set_release_ms(200.0);
        for _ in 0..20 {
            fast_rel.process_sample(0.5);
            slow_rel.process_sample(0.5);
        }
        for _ in 0..10 {
            fast_rel.process_sample(0.0);
            slow_rel.process_sample(0.0);
        }
        assert!(fast_rel.gain() < slow_rel.gain() && slow_rel.gain() < 1.0);
    }

    #[test]
    fn test_noise_gate_reset_and_block_parity() {
        let mut sample_gate = G::new(48_000.0);
        sample_gate.set_threshold_db(-24.0);
        sample_gate.set_attack_ms(0.5);
        sample_gate.set_hold_ms(10.0);
        sample_gate.set_release_ms(40.0);
        let fresh = sample_gate;
        let mut block_gate = sample_gate;

        let mut block = [0.0, 0.5, -0.5, 0.01, f32::NAN, f32::INFINITY];
        let mut expected = block;
        for s in &mut expected {
            *s = sample_gate.process_sample(*s);
        }
        block_gate.process_block(&mut block);
        assert_eq!(block, expected);
        assert_eq!(block_gate.gain(), sample_gate.gain());
        assert_eq!(block_gate.is_open(), sample_gate.is_open());

        block_gate.reset();
        assert_eq!(block_gate, fresh);
        assert!(!block_gate.is_open());
        assert_eq!(block_gate.gain(), 0.0);
    }

    #[test]
    fn non_finite_input_keeps_gate_closed() {
        let mut gate = super::NoiseGate::new(48_000.0);
        assert_eq!(gate.process_sample(f32::NAN), 0.0);
        assert!(!gate.is_open());
        assert_eq!(gate.process_sample(f32::INFINITY), 0.0);
    }

    #[test]
    fn zero_input_remains_silent_and_closed() {
        let mut gate = super::NoiseGate::new(48_000.0);
        for _ in 0..64 {
            assert_eq!(gate.process_sample(0.0), 0.0);
        }
        assert!(!gate.is_open());
        assert_eq!(gate.gain(), 0.0);
    }

    #[test]
    fn opens_above_threshold_and_closes_on_silence() {
        let mut gate = super::NoiseGate::new(48_000.0);
        gate.set_threshold_db(-20.0);
        for _ in 0..200 {
            gate.process_sample(0.5);
        }
        assert!(gate.is_open());
        assert!(gate.gain() > 0.5);
        for _ in 0..20_000 {
            gate.process_sample(0.0);
        }
        assert!(!gate.is_open());
    }
}
