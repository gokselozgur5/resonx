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
}
