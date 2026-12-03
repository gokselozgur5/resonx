//! Zero-allocation no_std peaking parametric EQ biquad band.

use crate::math::{abs_f32, clamp_f32, db_to_linear, fast_cos, fast_sin, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_FREQ_HZ: f32 = 1_000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 20_000.0;
const DEFAULT_Q: f32 = 1.0;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 20.0;
const DEFAULT_GAIN_DB: f32 = 0.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;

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

/// Zero-allocation peaking parametric EQ biquad band (Audio EQ Cookbook).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParametricBand {
    sample_rate_hz: f32,
    freq_hz: f32,
    q: f32,
    gain_db: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

#[inline]
fn compute_coeffs(
    sample_rate_hz: f32,
    freq_hz: f32,
    q: f32,
    gain_db: f32,
) -> (f32, f32, f32, f32, f32) {
    if gain_db == 0.0 {
        return (1.0, 0.0, 0.0, 0.0, 0.0);
    }
    let eff_freq = clamp_f32(freq_hz, 0.1, sample_rate_hz * 0.49);
    let omega = TAU * eff_freq / sample_rate_hz;
    let cos_w = fast_cos(omega);
    let sin_w = fast_sin(omega).max(0.0);
    let alpha = sin_w / (2.0 * q);
    let amp = db_to_linear(gain_db * 0.5);
    let inv_a0 = 1.0 / (1.0 + alpha / amp);
    let b1_a1 = (-2.0 * cos_w) * inv_a0;
    (
        (1.0 + alpha * amp) * inv_a0,
        b1_a1,
        (1.0 - alpha * amp) * inv_a0,
        b1_a1,
        (1.0 - alpha / amp) * inv_a0,
    )
}

impl ParametricBand {
    /// Creates a flat peaking EQ band (`1000.0` Hz, `Q = 1.0`, `0.0` dB) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            freq_hz: DEFAULT_FREQ_HZ,
            q: DEFAULT_Q,
            gain_db: DEFAULT_GAIN_DB,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the center frequency in Hertz (`20.0..=20000.0`).
    pub fn freq_hz(&self) -> f32 {
        self.freq_hz
    }

    /// Returns the bandwidth quality factor (`0.1..=20.0`).
    pub fn q(&self) -> f32 {
        self.q
    }

    /// Returns the peaking boost or cut gain in decibels (`-24.0..=24.0`).
    pub fn gain_db(&self) -> f32 {
        self.gain_db
    }

    #[inline]
    fn update_coeffs(&mut self) {
        (self.b0, self.b1, self.b2, self.a1, self.a2) =
            compute_coeffs(self.sample_rate_hz, self.freq_hz, self.q, self.gain_db);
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

    /// Sets center frequency clamped to `20.0..=20000.0` Hz, defaulting on `NaN`.
    pub fn set_freq_hz(&mut self, freq_hz: f32) {
        self.freq_hz = sanitize_param(freq_hz, MIN_FREQ_HZ, MAX_FREQ_HZ, DEFAULT_FREQ_HZ);
        self.update_coeffs();
    }

    /// Sets bandwidth quality factor clamped to `0.1..=20.0`, defaulting on `NaN`.
    pub fn set_q(&mut self, q: f32) {
        self.q = sanitize_param(q, MIN_Q, MAX_Q, DEFAULT_Q);
        self.update_coeffs();
    }

    /// Sets peaking boost or cut gain clamped to `-24.0..=24.0` dB, defaulting on `NaN`.
    pub fn set_gain_db(&mut self, gain_db: f32) {
        self.gain_db = sanitize_param(gain_db, MIN_GAIN_DB, MAX_GAIN_DB, DEFAULT_GAIN_DB);
        self.update_coeffs();
    }

    /// Resets the internal biquad delay state without altering parameters.
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Processes a single mono audio sample through the peaking EQ without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        if self.gain_db == 0.0 {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return x;
        }
        let y = sanitize_sample(self.b0 * x + self.z1);
        self.z1 = sanitize_sample(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample(self.b2 * x - self.a2 * y);
        y
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for ParametricBand {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::ParametricBand as PB;
    use crate::math::{abs_f32, fast_sin, TAU};

    fn tone_energy(eq: &mut PB, freq_hz: f32) -> f32 {
        eq.reset();
        let step = TAU * freq_hz / eq.sample_rate_hz();
        for n in 0..2048 {
            let _ = eq.process_sample(fast_sin(n as f32 * step));
        }
        let mut acc = 0.0_f32;
        for n in 2048..3072 {
            let y = eq.process_sample(fast_sin(n as f32 * step));
            acc += y * y;
        }
        acc / 1024.0
    }

    type Case = (fn(&mut PB, f32), fn(&PB) -> f32, [f32; 4]);

    #[test]
    fn test_parametric_band_parameter_clamping_and_non_finite() {
        let mut eq = PB::new(f32::NAN);
        assert_eq!(eq, PB::default());
        assert_eq!(
            (eq.sample_rate_hz(), eq.freq_hz(), eq.q(), eq.gain_db()),
            (44_100.0, 1_000.0, 1.0, 0.0)
        );
        assert_eq!(PB::new(0.0).sample_rate_hz(), 1.0);
        assert_eq!(PB::new(f32::INFINITY).sample_rate_hz(), 384_000.0);
        let cases: [Case; 4] = [
            (
                PB::set_sample_rate_hz,
                PB::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (
                PB::set_freq_hz,
                PB::freq_hz,
                [20.0, 20_000.0, 1_000.0, 2_500.0],
            ),
            (PB::set_q, PB::q, [0.1, 20.0, 1.0, 4.5]),
            (PB::set_gain_db, PB::gain_db, [-24.0, 24.0, 0.0, 6.0]),
        ];
        for (set, get, [lo, hi, def, mid]) in cases {
            let z = if lo <= 0.0 { 0.0 } else { lo };
            for (v, exp) in [
                (lo - 10.0, lo),
                (f32::NEG_INFINITY, lo),
                (hi + 10.0, hi),
                (f32::INFINITY, hi),
                (f32::NAN, def),
                (-0.0, z),
                (mid, mid),
            ] {
                set(&mut eq, v);
                assert_eq!(get(&eq).to_bits(), exp.to_bits());
            }
        }
    }

    #[test]
    fn test_parametric_band_flat_passthrough_and_peaking_boost_cut() {
        let mut eq = PB::new(48_000.0);
        for s in [0.37, -0.82, 0.125, -0.05] {
            assert_eq!(eq.process_sample(s).to_bits(), s.to_bits());
        }

        eq.set_freq_hz(1_000.0);
        eq.set_q(1.0);
        eq.set_gain_db(6.0);
        assert!(abs_f32(tone_energy(&mut eq, 1_000.0) - 1.99) < 0.08);
        assert!(abs_f32(tone_energy(&mut eq, 50.0) - 0.5) < 0.02);
        assert!(abs_f32(tone_energy(&mut eq, 16_000.0) - 0.5) < 0.02);

        eq.set_gain_db(-6.0);
        assert!(abs_f32(tone_energy(&mut eq, 1_000.0) - 0.126) < 0.02);
        assert!(abs_f32(tone_energy(&mut eq, 50.0) - 0.5) < 0.02);
        assert!(abs_f32(tone_energy(&mut eq, 16_000.0) - 0.5) < 0.02);

        eq.set_freq_hz(3_000.0);
        eq.set_gain_db(12.0);
        assert!(tone_energy(&mut eq, 3_000.0) > 6.5 && tone_energy(&mut eq, 1_000.0) < 1.0);
    }

    #[test]
    fn test_parametric_band_q_bandwidth_selectivity() {
        let mut eq = PB::new(48_000.0);
        eq.set_freq_hz(1_000.0);
        eq.set_gain_db(12.0);

        eq.set_q(0.5);
        let (w_c, w_lo, w_hi) = (
            tone_energy(&mut eq, 1_000.0),
            tone_energy(&mut eq, 700.0),
            tone_energy(&mut eq, 1_500.0),
        );
        eq.set_q(10.0);
        let (n_c, n_lo, n_hi) = (
            tone_energy(&mut eq, 1_000.0),
            tone_energy(&mut eq, 700.0),
            tone_energy(&mut eq, 1_500.0),
        );
        assert!(w_c > 7.0 && n_c > 7.0);
        assert!(n_lo < w_lo * 0.4 && n_hi < w_hi * 0.4 && n_hi < 1.0);

        eq.set_gain_db(-12.0);
        eq.set_q(0.5);
        let cut_wide = tone_energy(&mut eq, 1_500.0);
        eq.set_q(10.0);
        let cut_narrow = tone_energy(&mut eq, 1_500.0);
        assert!(cut_wide < cut_narrow * 0.5 && cut_narrow > 0.35);
    }

    #[test]
    fn test_parametric_band_reset_block_parity_and_zero_input_silence() {
        let mut eq = PB::new(48_000.0);
        eq.set_freq_hz(2_000.0);
        eq.set_q(2.0);
        eq.set_gain_db(12.0);
        let fresh = eq;
        for z in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(eq.process_sample(z).to_bits(), 0);
        }
        assert_eq!(eq, fresh);

        let mut block_eq = eq;
        let mut block = [0.5, -0.3, 0.8, f32::NAN, f32::INFINITY, -f32::MAX, 0.25];
        let mut expected = block;
        for s in &mut expected {
            *s = eq.process_sample(*s);
            assert!(s.is_finite());
        }
        block_eq.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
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
        eq.set_gain_db(0.0);
        assert_eq!(eq.process_sample(0.42).to_bits(), 0.42_f32.to_bits());
    }

    #[test]
    fn non_finite_input_produces_finite_output() {
        let mut eq = super::ParametricBand::new(48_000.0);
        assert!(eq.process_sample(f32::NAN).is_finite());
        assert!(eq.process_sample(f32::INFINITY).is_finite());
    }
}
