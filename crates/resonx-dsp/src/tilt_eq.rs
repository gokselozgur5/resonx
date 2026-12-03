//! Zero-allocation no_std first-order shelving tilt equalizer.

use crate::math::{abs_f32, clamp_f32, db_to_linear, fast_cos, fast_sin, PI};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_TILT_DB: f32 = 0.0;
const MIN_TILT_DB: f32 = -12.0;
const MAX_TILT_DB: f32 = 12.0;
const DEFAULT_PIVOT_HZ: f32 = 1000.0;
const MIN_PIVOT_HZ: f32 = 200.0;
const MAX_PIVOT_HZ: f32 = 5000.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && abs_f32(sample) >= 1e-30 {
        sample
    } else {
        0.0
    }
}

#[inline]
fn compute_coeffs(sample_rate_hz: f32, pivot_hz: f32, tilt_db: f32) -> (f32, f32, f32) {
    if tilt_db == 0.0 {
        return (1.0, 0.0, 0.0);
    }
    let effective_pivot = clamp_f32(pivot_hz, 0.1, sample_rate_hz * 0.49);
    let angle = PI * effective_pivot / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let w = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    let g = db_to_linear(tilt_db);
    let gw = g * w;
    let inv_a0 = 1.0 / (1.0 + gw);
    ((g + w) * inv_a0, (w - g) * inv_a0, (gw - 1.0) * inv_a0)
}

/// First-order shelving tilt equalizer around a configurable pivot frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEq {
    sample_rate_hz: f32,
    tilt_db: f32,
    pivot_hz: f32,
    b0: f32,
    b1: f32,
    a1: f32,
    z1: f32,
}

impl TiltEq {
    /// Creates a flat tilt equalizer (`0.0` dB, `1000.0` Hz pivot) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            tilt_db: DEFAULT_TILT_DB,
            pivot_hz: DEFAULT_PIVOT_HZ,
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            z1: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the tilt shelf gain in decibels (`-12.0..=12.0`).
    pub fn tilt_db(&self) -> f32 {
        self.tilt_db
    }

    /// Returns the tilt pivot frequency in Hertz (`200.0..=5000.0`).
    pub fn pivot_hz(&self) -> f32 {
        self.pivot_hz
    }

    #[inline]
    fn update_coeffs(&mut self) {
        (self.b0, self.b1, self.a1) =
            compute_coeffs(self.sample_rate_hz, self.pivot_hz, self.tilt_db);
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.update_coeffs();
    }

    /// Sets tilt shelf gain clamped to `-12.0..=12.0` dB, defaulting on `NaN`.
    pub fn set_tilt_db(&mut self, tilt_db: f32) {
        self.tilt_db = sanitize_param(tilt_db, MIN_TILT_DB, MAX_TILT_DB, DEFAULT_TILT_DB);
        self.update_coeffs();
    }

    /// Sets tilt pivot frequency clamped to `200.0..=5000.0` Hz, defaulting on `NaN`.
    pub fn set_pivot_hz(&mut self, pivot_hz: f32) {
        self.pivot_hz = sanitize_param(pivot_hz, MIN_PIVOT_HZ, MAX_PIVOT_HZ, DEFAULT_PIVOT_HZ);
        self.update_coeffs();
    }

    /// Resets the internal filter delay state without altering parameters.
    pub fn reset(&mut self) {
        self.z1 = 0.0;
    }

    /// Processes a single mono audio sample through the tilt equalizer without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        if self.tilt_db == 0.0 {
            self.z1 = 0.0;
            return x;
        }
        let y = sanitize_sample(self.b0 * x + self.z1);
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y);
        y
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for TiltEq {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::TiltEq;
    use crate::math::{abs_f32, fast_sin, TAU};

    fn tone_energy(eq: &mut TiltEq, freq_hz: f32) -> f32 {
        eq.reset();
        let step = TAU * freq_hz / eq.sample_rate_hz();
        for n in 0..1024 {
            let _ = eq.process_sample(fast_sin(n as f32 * step));
        }
        let mut acc = 0.0_f32;
        for n in 1024..2048 {
            let y = eq.process_sample(fast_sin(n as f32 * step));
            acc += y * y;
        }
        acc / 1024.0
    }

    type ParamCase = (fn(&mut TiltEq, f32), fn(&TiltEq) -> f32, [f32; 4]);

    #[test]
    fn test_tilt_eq_parameter_clamping_and_non_finite() {
        let mut eq = TiltEq::new(f32::NAN);
        assert_eq!(eq, TiltEq::default());
        assert_eq!(
            (eq.sample_rate_hz(), eq.tilt_db(), eq.pivot_hz()),
            (44_100.0, 0.0, 1000.0)
        );
        assert_eq!(
            (
                TiltEq::new(0.0).sample_rate_hz(),
                TiltEq::new(f32::INFINITY).sample_rate_hz()
            ),
            (1.0, 384_000.0)
        );

        let cases: [ParamCase; 3] = [
            (
                TiltEq::set_sample_rate_hz,
                TiltEq::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (
                TiltEq::set_tilt_db,
                TiltEq::tilt_db,
                [-12.0, 12.0, 0.0, 6.0],
            ),
            (
                TiltEq::set_pivot_hz,
                TiltEq::pivot_hz,
                [200.0, 5000.0, 1000.0, 2500.0],
            ),
        ];
        for (set, get, [lo, hi, def, mid]) in cases {
            for (v, exp) in [
                (lo - 10.0, lo),
                (f32::NEG_INFINITY, lo),
                (hi + 10.0, hi),
                (f32::INFINITY, hi),
                (f32::NAN, def),
                (-0.0, if lo <= 0.0 { 0.0 } else { lo }),
                (mid, mid),
            ] {
                set(&mut eq, v);
                assert_eq!(get(&eq).to_bits(), exp.to_bits());
            }
        }
    }

    #[test]
    fn test_tilt_eq_flat_passthrough_and_spectral_tilt() {
        let mut eq = TiltEq::new(44_100.0);
        for s in [0.37, -0.82, 0.125, -0.05] {
            assert_eq!(eq.process_sample(s).to_bits(), s.to_bits());
        }

        eq.set_tilt_db(6.0);
        let (low_pos, piv_pos, high_pos) = (
            tone_energy(&mut eq, 100.0),
            tone_energy(&mut eq, 1000.0),
            tone_energy(&mut eq, 8000.0),
        );
        assert!(low_pos < 0.25 && abs_f32(piv_pos - 0.5) < 0.02 && high_pos > 1.5);

        eq.set_tilt_db(-6.0);
        let (low_neg, piv_neg, high_neg) = (
            tone_energy(&mut eq, 100.0),
            tone_energy(&mut eq, 1000.0),
            tone_energy(&mut eq, 8000.0),
        );
        assert!(low_neg > 1.5 && abs_f32(piv_neg - 0.5) < 0.02 && high_neg < 0.25);

        eq.set_tilt_db(6.0);
        eq.set_pivot_hz(250.0);
        let shifted_boost = tone_energy(&mut eq, 1000.0);
        eq.set_pivot_hz(4000.0);
        let shifted_cut = tone_energy(&mut eq, 1000.0);
        assert!(shifted_boost > 1.0 && shifted_cut < 0.25);
    }

    #[test]
    fn test_tilt_eq_reset_block_parity_and_zero_input_silence() {
        let mut eq = TiltEq::new(48_000.0);
        eq.set_tilt_db(9.0);
        eq.set_pivot_hz(1500.0);
        for _ in 0..8 {
            assert_eq!(eq.process_sample(0.0).to_bits(), 0);
            assert_eq!(eq.process_sample(-0.0).to_bits(), 0);
        }
        let fresh = eq;
        let mut block_eq = eq;
        let mut block = [0.5, -0.3, 0.8, f32::NAN, f32::INFINITY, -f32::MAX, 0.25];
        let mut expected = block;
        for s in &mut expected {
            *s = eq.process_sample(*s);
            assert!(s.is_finite());
        }
        block_eq.process_block(&mut block);
        for (a, b) in block.iter().zip(expected.iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        assert_eq!(block_eq, eq);

        eq.reset();
        assert_eq!(eq, fresh);
        let mut clean = fresh;
        for sample in [0.4, -0.2, 0.1] {
            assert_eq!(
                eq.process_sample(sample).to_bits(),
                clean.process_sample(sample).to_bits()
            );
        }
        eq.set_tilt_db(0.0);
        assert_eq!(eq.process_sample(0.42).to_bits(), 0.42_f32.to_bits());
    }

    #[test]
    fn non_finite_input_produces_finite_output() {
        let mut eq = super::TiltEq::new(48_000.0);
        assert!(eq.process_sample(f32::NAN).is_finite());
        assert!(eq.process_sample(f32::INFINITY).is_finite());
    }
}
