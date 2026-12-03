//! Zero-allocation no_std asymmetric slew rate limiter.

use crate::math::{abs_f32, clamp_f32};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_TIME_MS: f32 = 10.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        return 0.0;
    }
    clamped
}

#[inline]
fn step_for(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 {
        return f32::INFINITY;
    }
    1000.0 / (time_ms * sample_rate_hz)
}

/// Zero-allocation asymmetric slew rate limiter for portamento and smoothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlewLimiter {
    sample_rate_hz: f32,
    rise_time_ms: f32,
    fall_time_ms: f32,
    value: f32,
    rise_step: f32,
    fall_step: f32,
}

impl SlewLimiter {
    /// Creates a slew limiter with `10.0` ms rise and fall times at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        let step = step_for(DEFAULT_TIME_MS, sr);
        Self {
            sample_rate_hz: sr,
            rise_time_ms: DEFAULT_TIME_MS,
            fall_time_ms: DEFAULT_TIME_MS,
            value: 0.0,
            rise_step: step,
            fall_step: step,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the rising slew time constant in milliseconds (`0.0..=5000.0`).
    pub fn rise_time_ms(&self) -> f32 {
        self.rise_time_ms
    }

    /// Returns the falling slew time constant in milliseconds (`0.0..=5000.0`).
    pub fn fall_time_ms(&self) -> f32 {
        self.fall_time_ms
    }

    /// Returns the current slew-limited output value.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        self.rise_step = step_for(self.rise_time_ms, self.sample_rate_hz);
        self.fall_step = step_for(self.fall_time_ms, self.sample_rate_hz);
    }

    /// Sets rising slew time clamped to `0.0..=5000.0` ms, defaulting on `NaN`.
    pub fn set_rise_time_ms(&mut self, rise_time_ms: f32) {
        self.rise_time_ms = sanitize_param(rise_time_ms, 0.0, 5000.0, DEFAULT_TIME_MS);
        self.rise_step = step_for(self.rise_time_ms, self.sample_rate_hz);
    }

    /// Sets falling slew time clamped to `0.0..=5000.0` ms, defaulting on `NaN`.
    pub fn set_fall_time_ms(&mut self, fall_time_ms: f32) {
        self.fall_time_ms = sanitize_param(fall_time_ms, 0.0, 5000.0, DEFAULT_TIME_MS);
        self.fall_step = step_for(self.fall_time_ms, self.sample_rate_hz);
    }

    /// Resets the slew-limited output value to zero without altering parameters.
    pub fn reset(&mut self) {
        self.value = 0.0;
    }

    /// Processes a single input sample and returns the slew-limited value.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let target = if input.is_finite() && input != 0.0 {
            input
        } else {
            0.0
        };
        let rising = target > self.value;
        let step = if rising {
            self.rise_step
        } else {
            self.fall_step
        };
        let dist = abs_f32(target - self.value);
        self.value = if step.is_infinite() || dist <= step {
            target
        } else if rising {
            self.value + step
        } else {
            self.value - step
        };
        self.value
    }

    /// Processes a mono signal buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for SlewLimiter {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::SlewLimiter as S;
    use crate::math::abs_f32;

    fn check(s: &mut S, set: fn(&mut S, f32), get: fn(&S) -> f32, (lo, hi, def): (f32, f32, f32)) {
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
        ] {
            set(s, v);
            assert_eq!(get(s), exp);
        }
    }

    #[test]
    fn test_slew_limiter_parameter_clamping_and_non_finite() {
        let mut s = S::new(f32::NAN);
        assert_eq!(s.sample_rate_hz(), 44_100.0);
        assert_eq!(s, S::default());
        assert_eq!(s.value().to_bits(), 0);
        assert_eq!(S::new(0.0).sample_rate_hz(), 1.0);
        assert_eq!(S::new(500_000.0).sample_rate_hz(), 384_000.0);
        check(
            &mut s,
            S::set_sample_rate_hz,
            S::sample_rate_hz,
            (1.0, 384_000.0, 44_100.0),
        );
        check(
            &mut s,
            S::set_rise_time_ms,
            S::rise_time_ms,
            (0.0, 5000.0, 10.0),
        );
        check(
            &mut s,
            S::set_fall_time_ms,
            S::fall_time_ms,
            (0.0, 5000.0, 10.0),
        );
        s.set_rise_time_ms(-0.0);
        s.set_fall_time_ms(-0.0);
        assert_eq!(s.rise_time_ms().to_bits(), 0);
        assert_eq!(s.fall_time_ms().to_bits(), 0);
    }

    #[test]
    fn test_slew_limiter_symmetric_and_asymmetric_rates() {
        let mut sym = S::new(1_000.0);
        for i in 1..=5 {
            let out = sym.process_sample(1.0);
            assert!(abs_f32(out - (i as f32) * 0.1) < 1e-5);
        }
        for _ in 0..5 {
            sym.process_sample(1.0);
        }
        assert_eq!(sym.value(), 1.0);
        for _ in 0..5 {
            sym.process_sample(0.0);
        }
        assert!(abs_f32(sym.value() - 0.5) < 1e-5);

        let mut asym = S::new(1_000.0);
        asym.set_rise_time_ms(5.0);
        asym.set_fall_time_ms(20.0);
        for _ in 0..5 {
            asym.process_sample(1.0);
        }
        assert_eq!(asym.value(), 1.0);
        for _ in 0..5 {
            asym.process_sample(-0.5);
        }
        assert!(abs_f32(asym.value() - 0.75) < 1e-5);

        let mut hi_sr = S::new(2_000.0);
        for _ in 0..10 {
            hi_sr.process_sample(1.0);
        }
        assert!(abs_f32(hi_sr.value() - 0.5) < 1e-5);
        hi_sr.set_sample_rate_hz(1_000.0);
        assert!(abs_f32(hi_sr.process_sample(1.0) - 0.6) < 1e-5);
    }

    #[test]
    fn test_slew_limiter_instant_passthrough() {
        let mut s = S::new(1_000.0);
        s.set_rise_time_ms(0.0);
        assert_eq!(s.process_sample(0.75), 0.75);
        assert!(abs_f32(s.process_sample(-0.25) - 0.65) < 1e-5);

        s.set_rise_time_ms(10.0);
        s.set_fall_time_ms(0.0);
        assert_eq!(s.process_sample(-0.5), -0.5);
        assert!(abs_f32(s.process_sample(0.5) - (-0.4)) < 1e-5);

        s.set_rise_time_ms(0.0);
        for v in [0.9, -0.8, 0.3, 0.0] {
            assert_eq!(s.process_sample(v), v);
        }
        assert_eq!(s.process_sample(-0.0).to_bits(), 0);
    }

    #[test]
    fn test_slew_limiter_zero_input_silence_and_finite_safety() {
        let mut s = S::new(1_000.0);
        for v in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(s.process_sample(v).to_bits(), 0);
            assert_eq!(s.value().to_bits(), 0);
        }
        assert!(s.process_sample(f32::MAX).is_finite());
        assert!(s.process_sample(-f32::MAX).is_finite());
        s.reset();
        for _ in 0..5 {
            s.process_sample(1.0);
        }
        for _ in 0..6 {
            s.process_sample(0.0);
        }
        assert_eq!(s.value().to_bits(), 0);
    }

    #[test]
    fn test_slew_limiter_reset_and_block_parity() {
        let mut sample_slew = S::new(48_000.0);
        sample_slew.set_rise_time_ms(2.0);
        sample_slew.set_fall_time_ms(40.0);
        let fresh = sample_slew;
        let mut block_slew = sample_slew;

        let mut block = [0.0, 0.5, -0.5, 0.1, f32::NAN, f32::INFINITY, -0.2];
        let mut expected = block;
        for s in &mut expected {
            *s = sample_slew.process_sample(*s);
        }
        block_slew.process_block(&mut block);
        assert_eq!(block, expected);
        assert_eq!(block_slew.value(), sample_slew.value());

        block_slew.reset();
        assert_eq!(block_slew, fresh);
        assert_eq!(block_slew.value(), 0.0);
    }

    #[test]
    fn non_finite_input_preserves_finite_state() {
        let mut slew = super::SlewLimiter::new(48_000.0);
        assert!(slew.process_sample(f32::NAN).is_finite());
        assert!(slew.process_sample(f32::INFINITY).is_finite());
    }
}
