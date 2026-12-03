//! Zero-allocation soft-clipping saturator and master bus ceiling limiter.

use crate::math::{clamp_f32, fast_tanh};

const MIN_DRIVE: f32 = 0.1;
const MAX_DRIVE: f32 = 20.0;
const MIN_CEILING: f32 = 0.01;
const MAX_CEILING: f32 = 1.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            max
        } else {
            min
        }
    } else {
        clamp_f32(value, min, max)
    }
}

/// Zero-allocation hyperbolic tangent saturator and ceiling limiter stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftLimiter {
    drive: f32,
    ceiling: f32,
    mix: f32,
}

impl SoftLimiter {
    /// Creates a limiter with unity drive, full-scale ceiling, and full wet mix.
    pub fn new() -> Self {
        Self {
            drive: 1.0,
            ceiling: 1.0,
            mix: 1.0,
        }
    }

    /// Returns the input saturation drive multiplier.
    pub fn drive(&self) -> f32 {
        self.drive
    }

    /// Returns the output headroom ceiling in `0.01..=1.0`.
    pub fn ceiling(&self) -> f32 {
        self.ceiling
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets saturation drive clamped to `0.1..=20.0`, defaulting to `1.0` on NaN.
    pub fn set_drive(&mut self, drive: f32) {
        self.drive = sanitize_param(drive, MIN_DRIVE, MAX_DRIVE, 1.0);
    }

    /// Sets output ceiling clamped to `0.01..=1.0`, defaulting to `1.0` on NaN.
    pub fn set_ceiling(&mut self, ceiling: f32) {
        self.ceiling = sanitize_param(ceiling, MIN_CEILING, MAX_CEILING, 1.0);
    }

    /// Sets dry/wet mix clamped to `0.0..=1.0`, defaulting to `1.0` on NaN.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, 1.0);
    }

    /// Processes a single audio sample through the tanh saturator and ceiling clamp.
    #[inline]
    pub fn process_sample(&self, input: f32) -> f32 {
        if input.is_nan() {
            return 0.0;
        }
        if input.is_infinite() {
            return if input.is_sign_positive() {
                self.ceiling
            } else {
                -self.ceiling
            };
        }
        if input == 0.0 {
            return 0.0;
        }
        let driven = (input / self.ceiling) * self.drive;
        let wet = fast_tanh(driven) * self.ceiling;
        let mixed = if self.mix >= 1.0 {
            wet
        } else {
            input * (1.0 - self.mix) + wet * self.mix
        };
        clamp_f32(mixed, -self.ceiling, self.ceiling)
    }

    /// Processes an audio buffer in place without allocating.
    pub fn process_block(&self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for SoftLimiter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soft_limiter_parameter_clamping_and_non_finite() {
        let mut limiter = SoftLimiter::default();
        limiter.set_drive(0.0);
        assert_eq!(limiter.drive(), 0.1);
        limiter.set_drive(99.0);
        assert_eq!(limiter.drive(), 20.0);
        limiter.set_drive(f32::NAN);
        assert_eq!(limiter.drive(), 1.0);
        limiter.set_drive(f32::INFINITY);
        assert_eq!(limiter.drive(), 20.0);
        limiter.set_drive(f32::NEG_INFINITY);
        assert_eq!(limiter.drive(), 0.1);

        limiter.set_ceiling(-2.0);
        assert_eq!(limiter.ceiling(), 0.01);
        limiter.set_ceiling(2.5);
        assert_eq!(limiter.ceiling(), 1.0);
        limiter.set_ceiling(f32::NAN);
        assert_eq!(limiter.ceiling(), 1.0);

        limiter.set_mix(-0.5);
        assert_eq!(limiter.mix(), 0.0);
        limiter.set_mix(1.5);
        assert_eq!(limiter.mix(), 1.0);
        limiter.set_mix(f32::NAN);
        assert_eq!(limiter.mix(), 1.0);
    }

    #[test]
    fn test_soft_limiter_zero_input_silence() {
        let mut limiter = SoftLimiter::new();
        limiter.set_drive(12.0);
        limiter.set_ceiling(0.4);
        limiter.set_mix(1.0);

        assert_eq!(limiter.process_sample(0.0), 0.0);
        assert_eq!(limiter.process_sample(-0.0), 0.0);
    }

    #[test]
    fn test_soft_limiter_headroom_protection_and_non_finite_samples() {
        let mut limiter = SoftLimiter::new();
        limiter.set_drive(10.0);
        limiter.set_ceiling(0.5);

        for &sample in &[0.6, 5.0, 100.0, f32::MAX, f32::INFINITY] {
            let out = limiter.process_sample(sample);
            assert!(out.is_finite() && out > 0.0 && out <= 0.5);
        }
        for &sample in &[-0.6, -5.0, -100.0, f32::MIN, f32::NEG_INFINITY] {
            let out = limiter.process_sample(sample);
            assert!(out.is_finite() && (-0.5..0.0).contains(&out));
        }
        assert_eq!(limiter.process_sample(f32::NAN), 0.0);
    }

    #[test]
    fn test_soft_limiter_dry_wet_mix_and_drive() {
        let mut limiter = SoftLimiter::new();
        limiter.set_drive(4.0);
        limiter.set_ceiling(0.8);

        limiter.set_mix(0.0);
        let dry = limiter.process_sample(0.3);
        assert!((dry - 0.3).abs() < 1e-6);

        limiter.set_mix(1.0);
        let wet = limiter.process_sample(0.3);
        assert!(wet > dry && wet <= 0.8);

        limiter.set_mix(0.5);
        let blended = limiter.process_sample(0.3);
        let expected = 0.5 * dry + 0.5 * wet;
        assert!((blended - expected).abs() < 1e-6);
    }

    #[test]
    fn test_soft_limiter_process_block_matches_sample_processing() {
        let mut limiter = SoftLimiter::new();
        limiter.set_drive(3.0);
        limiter.set_ceiling(0.6);
        limiter.set_mix(0.75);

        let input = [0.0, 0.2, -0.2, 2.5, -2.5, f32::NAN];
        let mut block = input;
        limiter.process_block(&mut block);

        for (i, &sample) in input.iter().enumerate() {
            let expected = limiter.process_sample(sample);
            assert_eq!(block[i], expected);
            assert!(block[i].is_finite() && (-0.6..=0.6).contains(&block[i]));
        }
    }

    #[test]
    fn non_finite_input_is_sanitized_to_zero() {
        let lim = super::SoftLimiter::new();
        assert_eq!(lim.process_sample(f32::NAN), 0.0);
        let inf_out = lim.process_sample(f32::INFINITY);
        assert!(inf_out.is_finite() && (-1.0..=1.0).contains(&inf_out));
    }

    #[test]
    fn zero_input_and_neg_infinity_are_safe() {
        let lim = super::SoftLimiter::new();
        assert_eq!(lim.process_sample(0.0), 0.0);
        let neg_inf = lim.process_sample(f32::NEG_INFINITY);
        assert!(neg_inf.is_finite() && (-1.0..=1.0).contains(&neg_inf));
    }

    #[test]
    fn non_finite_ceiling_is_clamped() {
        let mut lim = super::SoftLimiter::new();
        lim.set_ceiling_db(f32::NAN);
        assert!(lim.process_sample(0.5).is_finite());
        lim.set_ceiling_db(f32::INFINITY);
        assert!(lim.process_sample(0.5).is_finite());
    }
}
