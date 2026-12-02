//! Zero-allocation no_std 2nd-order Audio EQ Cookbook allpass filter.

use crate::math::{abs_f32, clamp_f32, fast_cos, fast_sin, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_FREQ_HZ: f32 = 1_000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 20_000.0;
#[allow(clippy::approx_constant)]
const DEFAULT_Q: f32 = 0.7071;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 20.0;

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

/// Zero-allocation 2nd-order Audio EQ Cookbook allpass biquad filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadAllpass {
    sample_rate_hz: f32,
    freq_hz: f32,
    q: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

#[inline]
fn compute_coeffs(sample_rate_hz: f32, freq_hz: f32, q: f32) -> (f32, f32, f32, f32, f32) {
    let eff_freq = clamp_f32(freq_hz, 0.1, sample_rate_hz * 0.49);
    let omega = TAU * eff_freq / sample_rate_hz;
    let cos_w = fast_cos(omega);
    let sin_w = fast_sin(omega).max(0.0);
    let alpha = sin_w / (2.0 * q);
    let inv_a0 = 1.0 / (1.0 + alpha);
    let b0_a2 = (1.0 - alpha) * inv_a0;
    let b1_a1 = (-2.0 * cos_w) * inv_a0;
    (b0_a2, b1_a1, 1.0, b1_a1, b0_a2)
}

impl BiquadAllpass {
    /// Creates an allpass filter (`1000.0` Hz, `Q = 0.7071`) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let (b0, b1, b2, a1, a2) = compute_coeffs(sr, DEFAULT_FREQ_HZ, DEFAULT_Q);
        Self {
            sample_rate_hz: sr,
            freq_hz: DEFAULT_FREQ_HZ,
            q: DEFAULT_Q,
            b0,
            b1,
            b2,
            a1,
            a2,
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

    /// Returns the quality factor (`0.1..=20.0`).
    pub fn q(&self) -> f32 {
        self.q
    }

    #[inline]
    fn update_coeffs(&mut self) {
        (self.b0, self.b1, self.b2, self.a1, self.a2) =
            compute_coeffs(self.sample_rate_hz, self.freq_hz, self.q);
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

    /// Sets quality factor clamped to `0.1..=20.0`, defaulting on `NaN`.
    pub fn set_q(&mut self, q: f32) {
        self.q = sanitize_param(q, MIN_Q, MAX_Q, DEFAULT_Q);
        self.update_coeffs();
    }

    /// Resets the internal biquad delay state without altering parameters.
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Processes a single mono audio sample through the allpass filter without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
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

impl Default for BiquadAllpass {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::BiquadAllpass as AP;
    use crate::math::{abs_f32, fast_sin, TAU};

    type Case = (fn(&mut AP, f32), fn(&AP) -> f32, [f32; 4]);

    fn probe_tone(ap: &mut AP, freq_hz: f32) -> (f32, f32, f32) {
        ap.reset();
        let step = TAU * freq_hz / ap.sample_rate_hz();
        for n in 0..8192 {
            let _ = ap.process_sample(fast_sin(n as f32 * step));
        }
        let (mut in_e, mut out_e, mut dot) = (0.0_f32, 0.0_f32, 0.0_f32);
        for n in 8192..12992 {
            let x = fast_sin(n as f32 * step);
            let y = ap.process_sample(x);
            in_e += x * x;
            out_e += y * y;
            dot += x * y;
        }
        (in_e / 4800.0, out_e / 4800.0, dot / 4800.0)
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn test_biquad_allpass_parameter_clamping_and_non_finite() {
        let mut ap = AP::new(f32::NAN);
        assert_eq!(ap, AP::default());
        assert_eq!(
            (ap.sample_rate_hz(), ap.freq_hz(), ap.q()),
            (44_100.0, 1_000.0, 0.7071)
        );
        assert_eq!(AP::new(0.0).sample_rate_hz(), 1.0);
        assert_eq!(AP::new(f32::INFINITY).sample_rate_hz(), 384_000.0);
        let cases: [Case; 3] = [
            (
                AP::set_sample_rate_hz,
                AP::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (
                AP::set_freq_hz,
                AP::freq_hz,
                [20.0, 20_000.0, 1_000.0, 2_500.0],
            ),
            (AP::set_q, AP::q, [0.1, 20.0, 0.7071, 4.5]),
        ];
        for (set, get, [lo, hi, def, mid]) in cases {
            for (v, exp) in [
                (lo - 10.0, lo),
                (f32::NEG_INFINITY, lo),
                (hi + 10.0, hi),
                (f32::INFINITY, hi),
                (f32::NAN, def),
                (-0.0, lo),
                (mid, mid),
            ] {
                set(&mut ap, v);
                assert_eq!(get(&ap).to_bits(), exp.to_bits());
            }
        }
    }

    #[test]
    fn test_biquad_allpass_unity_magnitude_across_frequencies() {
        let mut ap = AP::new(48_000.0);
        for _ in 0..4095 {
            let _ = ap.process_sample(1.0);
        }
        assert!(abs_f32(ap.process_sample(1.0) - 1.0) < 1e-4);

        for (center_hz, q, probe_freqs) in [
            (1_000.0, ap.q(), [50.0, 1_000.0, 12_000.0, 18_000.0]),
            (2_500.0, 8.0, [100.0, 2_500.0, 10_000.0, 15_000.0]),
            (500.0, 0.25, [40.0, 500.0, 4_000.0, 8_000.0]),
        ] {
            ap.set_freq_hz(center_hz);
            ap.set_q(q);
            for probe_hz in probe_freqs {
                let (in_e, out_e, _) = probe_tone(&mut ap, probe_hz);
                let ratio = out_e / in_e;
                assert!(
                    abs_f32(ratio - 1.0) < 1e-3,
                    "center={center_hz}, q={q}, probe={probe_hz}: ratio={ratio}"
                );
            }
        }
    }

    #[test]
    fn test_biquad_allpass_180_degree_phase_shift_at_center() {
        let mut ap = AP::new(48_000.0);
        for (sr, center_hz, q) in [
            (48_000.0, 1_000.0, ap.q()),
            (48_000.0, 2_500.0, 4.0),
            (44_100.0, 500.0, 1.5),
            (96_000.0, 6_000.0, 12.0),
        ] {
            ap.set_sample_rate_hz(sr);
            ap.set_freq_hz(center_hz);
            ap.set_q(q);
            let (in_e, out_e, dot) = probe_tone(&mut ap, center_hz);
            let corr = dot / in_e;
            let cancel_err = abs_f32((in_e + out_e + 2.0 * dot) / in_e);
            assert!(
                abs_f32(corr + 1.0) < 1e-3 && cancel_err < 2e-3,
                "sr={sr}, center={center_hz}, q={q}: corr={corr}, cancel_err={cancel_err}"
            );
        }

        ap.set_sample_rate_hz(48_000.0);
        ap.set_freq_hz(2_000.0);
        ap.set_q(2.0);
        let (low_in, _, low_dot) = probe_tone(&mut ap, 50.0);
        let (high_in, _, high_dot) = probe_tone(&mut ap, 18_000.0);
        assert!(low_dot / low_in > 0.95 && high_dot / high_in > 0.85);
    }

    #[test]
    fn test_biquad_allpass_reset_block_parity_and_zero_input_silence() {
        let mut ap = AP::new(48_000.0);
        ap.set_freq_hz(2_500.0);
        ap.set_q(3.0);
        let fresh = ap;
        for z in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(ap.process_sample(z).to_bits(), 0);
        }
        assert_eq!(ap, fresh);

        let mut block_ap = ap;
        let mut block = [0.5, -0.3, 0.8, f32::NAN, f32::INFINITY, -f32::MAX, 0.25];
        let mut expected = block;
        for s in &mut expected {
            *s = ap.process_sample(*s);
            assert!(s.is_finite());
        }
        block_ap.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_ap, ap);

        ap.reset();
        assert_eq!(ap, fresh);
        let mut clean = fresh;
        for sample in [0.4, -0.2, 0.1] {
            assert_eq!(
                ap.process_sample(sample).to_bits(),
                clean.process_sample(sample).to_bits()
            );
        }
    }
}
