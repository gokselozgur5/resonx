//! Zero-allocation no_std ring modulator with sine carrier oscillator.

use crate::math::{clamp_f32, fast_sin, FloatExt, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_CARRIER_HZ: f32 = 440.0;
const MIN_CARRIER_HZ: f32 = 0.1;
const MAX_CARRIER_HZ: f32 = 20_000.0;
const DEFAULT_MIX: f32 = 1.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && sample != 0.0 {
        sample
    } else {
        0.0
    }
}

/// Zero-allocation ring modulator multiplying input with an internal sine carrier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModulator {
    sample_rate_hz: f32,
    carrier_hz: f32,
    mix: f32,
    phase: f32,
    phase_inc: f32,
}

impl RingModulator {
    /// Creates a ring modulator with defaults (`440.0` Hz carrier, `1.0` mix) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            carrier_hz: DEFAULT_CARRIER_HZ,
            mix: DEFAULT_MIX,
            phase: 0.0,
            phase_inc: DEFAULT_CARRIER_HZ / sr,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the carrier oscillator frequency in Hertz (`0.1..=20000.0`).
    pub fn carrier_hz(&self) -> f32 {
        self.carrier_hz
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.phase_inc = self.carrier_hz / self.sample_rate_hz;
    }

    /// Sets carrier oscillator frequency in Hertz clamped to `0.1..=20000.0`, defaulting on `NaN`.
    pub fn set_carrier_hz(&mut self, carrier_hz: f32) {
        self.carrier_hz = sanitize_param(
            carrier_hz,
            MIN_CARRIER_HZ,
            MAX_CARRIER_HZ,
            DEFAULT_CARRIER_HZ,
        );
        self.phase_inc = self.carrier_hz / self.sample_rate_hz;
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting to `1.0` on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Resets carrier oscillator phase without altering configured parameters.
    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Processes a single mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let carrier = fast_sin(self.phase * TAU);
        self.phase += self.phase_inc;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor_approx();
        }
        let gain = (1.0 - self.mix) + carrier * self.mix;
        let out = x * gain;
        if out == 0.0 {
            0.0
        } else {
            out
        }
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for RingModulator {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::RingModulator;
    use crate::math::{abs_f32, fast_cos, fast_sin, TAU};

    fn tone_power(samples: &[f32], freq_hz: f32, sample_rate_hz: f32) -> f32 {
        let step = TAU * freq_hz / sample_rate_hz;
        let (mut re, mut im) = (0.0_f32, 0.0_f32);
        for (n, &s) in samples.iter().enumerate() {
            let angle = step * (n as f32);
            re += s * fast_cos(angle);
            im -= s * fast_sin(angle);
        }
        let scale = 2.0 / (samples.len() as f32);
        let (r, i) = (re * scale, im * scale);
        r * r + i * i
    }

    #[test]
    fn test_ring_modulator_parameter_clamping_and_non_finite() {
        let mut r = RingModulator::new(f32::NAN);
        assert_eq!(r, RingModulator::default());
        assert_eq!(
            (r.sample_rate_hz(), r.carrier_hz(), r.mix()),
            (44_100.0, 440.0, 1.0)
        );

        for (sr, exp_sr, car, exp_car, mix, exp_mix) in [
            (0.0, 1.0, 0.01, 0.1, -0.5, 0.0),
            (
                f32::NEG_INFINITY,
                1.0,
                f32::NEG_INFINITY,
                0.1,
                f32::NEG_INFINITY,
                0.0,
            ),
            (500_000.0, 384_000.0, 30_000.0, 20_000.0, 2.0, 1.0),
            (
                f32::INFINITY,
                384_000.0,
                f32::INFINITY,
                20_000.0,
                f32::INFINITY,
                1.0,
            ),
            (f32::NAN, 44_100.0, f32::NAN, 440.0, f32::NAN, 1.0),
            (48_000.0, 48_000.0, 880.0, 880.0, 0.35, 0.35),
        ] {
            assert_eq!(RingModulator::new(sr).sample_rate_hz(), exp_sr);
            r.set_sample_rate_hz(sr);
            r.set_carrier_hz(car);
            r.set_mix(mix);
            assert_eq!(
                (r.sample_rate_hz(), r.carrier_hz(), r.mix()),
                (exp_sr, exp_car, exp_mix)
            );
        }
    }

    #[test]
    fn test_ring_modulator_carrier_sideband_modulation() {
        let mut dc_mod = RingModulator::new(8.0);
        dc_mod.set_carrier_hz(2.0);
        let carrier = [
            dc_mod.process_sample(1.0),
            dc_mod.process_sample(1.0),
            dc_mod.process_sample(1.0),
            dc_mod.process_sample(1.0),
        ];
        for (got, exp) in carrier.into_iter().zip([0.0, 1.0, 0.0, -1.0]) {
            assert!(abs_f32(got - exp) < 1e-4, "expected {exp}, got {got}");
        }

        let mut ring = RingModulator::new(8_000.0);
        ring.set_carrier_hz(1_000.0);
        let mut buf = [0.0_f32; 800];
        for (n, s) in buf.iter_mut().enumerate() {
            *s = fast_sin(TAU * 250.0 * (n as f32) / 8_000.0);
        }
        ring.process_block(&mut buf);

        assert!(tone_power(&buf, 250.0, 8_000.0) < 1e-4);
        assert!(tone_power(&buf, 1_000.0, 8_000.0) < 1e-4);
        assert!(abs_f32(tone_power(&buf, 750.0, 8_000.0) - 0.25) < 1e-3);
        assert!(abs_f32(tone_power(&buf, 1_250.0, 8_000.0) - 0.25) < 1e-3);
    }

    #[test]
    fn test_ring_modulator_dry_wet_mix_and_reset() {
        let mut dry = RingModulator::new(8.0);
        dry.set_carrier_hz(2.0);
        dry.set_mix(0.0);
        for x in [0.4, -0.75, 0.2, 0.9] {
            assert_eq!(dry.process_sample(x), x);
        }

        let mut blend = RingModulator::new(8.0);
        blend.set_carrier_hz(2.0);
        blend.set_mix(0.5);
        assert_eq!(blend.process_sample(0.8), 0.4);
        assert!(abs_f32(blend.process_sample(0.8) - 0.8) < 1e-4);
        assert!(abs_f32(blend.process_sample(0.8) - 0.4) < 1e-4);
        assert!(abs_f32(blend.process_sample(0.8)) < 1e-4);

        blend.reset();
        assert_eq!(
            (blend.sample_rate_hz(), blend.carrier_hz(), blend.mix()),
            (8.0, 2.0, 0.5)
        );
        let mut fresh = RingModulator::new(8.0);
        fresh.set_carrier_hz(2.0);
        fresh.set_mix(0.5);
        assert_eq!(blend, fresh);
        assert_eq!(blend.process_sample(0.8), fresh.process_sample(0.8));
    }

    #[test]
    fn test_ring_modulator_zero_input_silence_and_block_parity() {
        let mut s = RingModulator::new(1_000.0);
        s.set_carrier_hz(250.0);
        s.set_mix(0.75);
        for _ in 0..16 {
            assert_eq!(s.process_sample(0.0).to_bits(), 0.0_f32.to_bits());
            assert_eq!(s.process_sample(-0.0).to_bits(), 0.0_f32.to_bits());
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
            assert!(s.process_sample(bad).is_finite());
        }

        s.reset();
        let mut b = s;
        let mut block = [0.0, 0.45, -0.8, f32::NAN, f32::INFINITY, f32::MAX, -0.25];
        let mut expected = block;
        for sample in &mut expected {
            *sample = s.process_sample(*sample);
        }
        b.process_block(&mut block);

        assert_eq!(block, expected);
        assert_eq!(b, s);
    }

    #[test]
    fn zero_mix_bypasses_ring_modulation() {
        let mut rm = RingModulator::new(48_000.0);
        rm.set_carrier_hz(440.0);
        rm.set_mix(0.0);
        for x in [0.0, 0.25, -0.5, 0.8] {
            let y = rm.process_sample(x);
            assert!((y - x).abs() < 1e-6);
        }
    }

    #[test]
    fn non_finite_input_is_sanitized_to_zero() {
        let mut rm = RingModulator::new(48_000.0);
        assert_eq!(rm.process_sample(f32::NAN), 0.0);
        assert_eq!(rm.process_sample(f32::INFINITY), 0.0);
        assert_eq!(rm.process_sample(f32::NEG_INFINITY), 0.0);
        assert!(rm.process_sample(0.5).is_finite());
    }

    #[test]
    fn reset_restores_deterministic_carrier_phase() {
        let mut rm = RingModulator::new(48_000.0);
        rm.set_carrier_hz(440.0);
        let first: Vec<f32> = (0..16).map(|_| rm.process_sample(0.5)).collect();
        rm.reset();
        let second: Vec<f32> = (0..16).map(|_| rm.process_sample(0.5)).collect();
        assert_eq!(first, second);
    }
}
