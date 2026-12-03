//! Pure deterministic no_std DSP math primitives and approximations.

#[allow(clippy::approx_constant, clippy::excessive_precision)]
pub const PI: f32 = core::f32::consts::PI;
#[allow(clippy::approx_constant, clippy::excessive_precision)]
pub const TAU: f32 = core::f32::consts::TAU;
#[allow(clippy::approx_constant, clippy::excessive_precision)]
pub const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;

/// Clamps a 32-bit float between `min` and `max`.
#[inline]
pub fn clamp_f32(v: f32, min: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// Returns `v` when finite, or `fallback` for NaN and infinities.
#[inline]
pub fn sanitize_finite(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

/// Sanitizes non-finite inputs to `fallback` and clamps to `[min, max]`.
#[inline]
pub fn clamp_finite(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(sanitize_finite(v, fallback), min, max)
}

/// Absolute value of an f32 without standard library or libm.
#[inline]
pub fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}

/// High-precision polynomial approximation of sine for x in radians.
#[inline]
pub fn fast_sin(x: f32) -> f32 {
    let mut norm = x / TAU;
    norm -= (norm + 0.5).floor_approx();
    let mut y = norm * TAU;
    if y > HALF_PI {
        y = PI - y;
    } else if y < -HALF_PI {
        y = -PI - y;
    }
    let y2 = y * y;
    let p = y
        * (1.0 + y2 * (-0.16666657 + y2 * (0.008333015 + y2 * (-0.000198409 + y2 * 0.0000027526))));
    clamp_f32(p, -1.0, 1.0)
}

/// Fast approximation of cosine for x in radians.
#[inline]
pub fn fast_cos(x: f32) -> f32 {
    fast_sin(x + HALF_PI)
}

/// Fast hyperbolic tangent approximation using Padé approximation.
#[inline]
pub fn fast_tanh(x: f32) -> f32 {
    let x_clamped = clamp_f32(x, -5.0, 5.0);
    let x2 = x_clamped * x_clamped;
    let num = x_clamped * (135135.0 + x2 * (17325.0 + x2 * (378.0 + x2)));
    let den = 135135.0 + x2 * (62370.0 + x2 * (3150.0 + 28.0 * x2));
    clamp_f32(num / den, -1.0, 1.0)
}

/// Helper extension trait for no_std floating point approximation.
pub trait FloatExt {
    fn floor_approx(self) -> f32;
}

impl FloatExt for f32 {
    #[inline]
    fn floor_approx(self) -> f32 {
        let i = self as i32;
        if self < (i as f32) {
            (i - 1) as f32
        } else {
            i as f32
        }
    }
}

/// Converts MIDI note number (0..127) to frequency in Hertz (A4 = 69 -> 440 Hz).
#[inline]
pub fn midi_to_hz(midi: f32) -> f32 {
    let exponent = (midi - 69.0) / 12.0;
    440.0 * fast_exp2(exponent)
}

/// Converts decibels to linear amplitude multiplier.
#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    let exp2_arg = db * (core::f32::consts::LOG2_10 / 20.0);
    fast_exp2(exp2_arg)
}

/// Converts a positive linear amplitude to decibels (`-180.0` dB floor).
#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1e-9 {
        -180.0
    } else {
        fast_log2(linear) * (20.0 * core::f32::consts::LOG10_2)
    }
}

/// Fast base-2 logarithm approximation for positive normal floats.
#[inline]
pub fn fast_log2(x: f32) -> f32 {
    if !x.is_finite() || x < f32::MIN_POSITIVE {
        return -126.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xFF) as i32 - 127) as f32;
    let mant = f32::from_bits((bits & 0x007F_FFFF) | 0x3F80_0000);
    let u = (mant - 1.0) / (mant + 1.0);
    let u2 = u * u;
    let ln_mant = 2.0 * u * (1.0 + u2 * (1.0 / 3.0 + u2 * (0.2 + u2 / 7.0)));
    exp + ln_mant * core::f32::consts::LOG2_E
}

/// Fast base-2 exponentiation approximation for float values.
#[inline]
pub fn fast_exp2(x: f32) -> f32 {
    if x < -24.0 {
        return 0.0;
    }
    if x > 24.0 {
        return 16777216.0;
    }
    let ipart = x.floor_approx() as i32;
    let fpart = x - (ipart as f32);

    let poly =
        1.0 + fpart * (0.6930129 + fpart * (0.2415544 + fpart * (0.0517443 + fpart * 0.0136873)));
    let scale = if ipart >= 0 {
        (1i64 << ipart.min(30)) as f32
    } else {
        1.0 / ((1i64 << (-ipart).min(30)) as f32)
    };
    poly * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_f32() {
        assert_eq!(clamp_f32(5.0, 0.0, 2.0), 2.0);
        assert_eq!(clamp_f32(-1.0, 0.0, 2.0), 0.0);
        assert_eq!(clamp_f32(1.5, 0.0, 2.0), 1.5);
    }

    #[test]
    fn test_fast_sin_accuracy() {
        for i in 0..360 {
            let rad = (i as f32) * PI / 180.0;
            let approx = fast_sin(rad);
            #[cfg(feature = "std")]
            {
                let diff = abs_f32(rad.sin() - approx);
                assert!(diff < 1e-4, "sin({rad}) diff={diff} exceeds 1e-4");
            }
            assert!((-1.0..=1.0).contains(&approx));
        }
    }

    #[test]
    fn test_fast_tanh_saturation() {
        assert_eq!(fast_tanh(0.0), 0.0);
        assert!((fast_tanh(10.0) - 1.0).abs() < 1e-4);
        assert!((fast_tanh(-10.0) - (-1.0)).abs() < 1e-4);
    }

    #[test]
    fn test_midi_to_hz_a4() {
        let a4 = midi_to_hz(69.0);
        assert!((a4 - 440.0).abs() < 0.1, "A4 must be ~440Hz, got {a4}");
        let a5 = midi_to_hz(81.0);
        assert!((a5 - 880.0).abs() < 0.5, "A5 must be ~880Hz, got {a5}");
    }

    #[test]
    fn test_db_to_linear() {
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-3);
        assert!((db_to_linear(-6.0) - 0.50118).abs() < 1e-2);
    }

    #[test]
    fn test_fast_log2_and_linear_to_db() {
        assert_eq!(fast_log2(1.0), 0.0);
        assert_eq!(fast_log2(0.5), -1.0);
        assert!((fast_log2(1.5) - 0.5849625).abs() < 1e-5);
        assert_eq!(linear_to_db(1.0), 0.0);
        assert!((linear_to_db(0.5) - (-6.0206)).abs() < 1e-3);
        assert!((linear_to_db(0.1) - (-20.0)).abs() < 1e-3);
        assert_eq!(linear_to_db(0.0), -180.0);
        assert_eq!(linear_to_db(f32::NAN), -180.0);
    }

    #[test]
    fn test_abs_f32_and_floor_approx() {
        assert_eq!(abs_f32(3.25), 3.25);
        assert_eq!(abs_f32(-3.25), 3.25);
        assert_eq!(abs_f32(-0.0).to_bits(), 0.0_f32.to_bits());
        assert!(abs_f32(f32::NAN).is_nan());

        assert_eq!(2.9_f32.floor_approx(), 2.0);
        assert_eq!(2.0_f32.floor_approx(), 2.0);
        assert_eq!((-2.1_f32).floor_approx(), -3.0);
        assert_eq!((-2.0_f32).floor_approx(), -2.0);
    }

    #[test]
    fn test_fast_cos_accuracy() {
        for i in 0..360 {
            let rad = (i as f32) * PI / 180.0;
            let approx = fast_cos(rad);
            #[cfg(feature = "std")]
            {
                let diff = abs_f32(rad.cos() - approx);
                assert!(diff < 1e-4, "cos({rad}) diff={diff} exceeds 1e-4");
            }
            assert!((-1.0..=1.0).contains(&approx));
        }
    }

    #[test]
    fn test_fast_exp2_boundaries_and_accuracy() {
        assert_eq!(fast_exp2(-25.0), 0.0);
        assert!((fast_exp2(0.0) - 1.0).abs() < 1e-5);
        assert!((fast_exp2(1.0) - 2.0).abs() < 1e-4);
        assert!((fast_exp2(-1.0) - 0.5).abs() < 1e-4);
        assert!((fast_exp2(2.5) - 5.656854).abs() < 1e-2);
    }

    #[test]
    fn test_clamp_f32_and_fast_sin_bounds() {
        assert_eq!(clamp_f32(-5.0, 0.0, 1.0), 0.0);
        assert_eq!(clamp_f32(5.0, 0.0, 1.0), 1.0);
        assert_eq!(clamp_f32(0.5, 0.0, 1.0), 0.5);

        for i in -180..=180 {
            let rad = (i as f32) * PI / 180.0;
            let s = fast_sin(rad);
            assert!((-1.0..=1.0).contains(&s));
        }
    }

    #[test]
    fn test_fast_tanh_saturation_and_symmetry() {
        assert_eq!(fast_tanh(0.0), 0.0);
        assert_eq!(fast_tanh(10.0), 1.0);
        assert_eq!(fast_tanh(-10.0), -1.0);
        let pos = fast_tanh(0.75);
        let neg = fast_tanh(-0.75);
        assert!((pos + neg).abs() < 1e-6);
        assert!(pos > 0.0 && pos < 1.0);
    }

    #[test]
    fn test_fast_tanh_infinities_saturate_to_unit_bounds() {
        assert_eq!(fast_tanh(f32::INFINITY), 1.0);
        assert_eq!(fast_tanh(f32::NEG_INFINITY), -1.0);
    }

    #[test]
    fn test_sanitize_and_clamp_finite_helpers() {
        assert_eq!(sanitize_finite(0.5, 0.0), 0.5);
        assert_eq!(sanitize_finite(f32::NAN, 0.25), 0.25);
        assert_eq!(sanitize_finite(f32::INFINITY, -1.0), -1.0);
        assert_eq!(sanitize_finite(f32::NEG_INFINITY, 0.0), 0.0);

        assert_eq!(clamp_finite(2.0, 0.0, 1.0, 0.5), 1.0);
        assert_eq!(clamp_finite(-2.0, 0.0, 1.0, 0.5), 0.0);
        assert_eq!(clamp_finite(f32::NAN, 0.0, 1.0, 0.5), 0.5);
    }

    #[test]
    fn test_db_linear_edge_cases_and_floor() {
        assert_eq!(linear_to_db(0.0), -180.0);
        assert_eq!(linear_to_db(-1.0), -180.0);
        assert_eq!(linear_to_db(f32::NAN), -180.0);
        assert!((linear_to_db(1.0) - 0.0).abs() < 1e-4);
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-4);
    }
}
