//! Zero-allocation no_std 4th-order Linkwitz-Riley (LR4) 2-band crossover.

use crate::math::{abs_f32, clamp_f32, fast_cos, fast_sin, PI};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_CUTOFF_HZ: f32 = 1_000.0;
const MIN_CUTOFF_HZ: f32 = 40.0;
const MAX_CUTOFF_HZ: f32 = 16_000.0;
const BUTTERWORTH_K: f32 = core::f32::consts::SQRT_2;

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

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct SvfStage {
    ic1eq: f32,
    ic2eq: f32,
}

impl SvfStage {
    #[inline]
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn step(&mut self, input: f32, a1: f32, a2: f32, a3: f32) -> (f32, f32) {
        let v3 = sanitize_sample(input - self.ic2eq);
        let v1 = sanitize_sample(a1 * self.ic1eq + a2 * v3);
        let v2 = sanitize_sample(self.ic2eq + a2 * self.ic1eq + a3 * v3);
        self.ic1eq = sanitize_sample(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_sample(2.0 * v2 - self.ic2eq);
        (v2, sanitize_sample(input - BUTTERWORTH_K * v1 - v2))
    }
}

/// Zero-allocation 4th-order Linkwitz-Riley (LR4) 2-band phase-coherent crossover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossover2Band {
    sample_rate_hz: f32,
    cutoff_hz: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    stage_in: SvfStage,
    stage_lp: SvfStage,
    stage_hp: SvfStage,
}

#[inline]
fn compute_svf_coeffs(sample_rate_hz: f32, cutoff_hz: f32) -> (f32, f32, f32) {
    let eff = clamp_f32(cutoff_hz, 0.1, sample_rate_hz * 0.49);
    let angle = PI * eff / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let g = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    let a1 = 1.0 / (1.0 + g * (g + BUTTERWORTH_K));
    let a2 = g * a1;
    (a1, a2, g * a2)
}

impl Crossover2Band {
    /// Creates an LR4 2-band crossover (`1000.0` Hz cutoff) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let (a1, a2, a3) = compute_svf_coeffs(sr, DEFAULT_CUTOFF_HZ);
        Self {
            sample_rate_hz: sr,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            a1,
            a2,
            a3,
            stage_in: SvfStage::default(),
            stage_lp: SvfStage::default(),
            stage_hp: SvfStage::default(),
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the crossover frequency in Hertz (`40.0..=16000.0`).
    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    /// Resets all internal filter integrator states without altering parameters.
    pub fn reset(&mut self) {
        self.stage_in.reset();
        self.stage_lp.reset();
        self.stage_hp.reset();
    }

    #[inline]
    fn update_coeffs(&mut self) {
        (self.a1, self.a2, self.a3) = compute_svf_coeffs(self.sample_rate_hz, self.cutoff_hz);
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

    /// Sets crossover frequency clamped to `40.0..=16000.0` Hz, defaulting on `NaN`.
    pub fn set_cutoff_hz(&mut self, cutoff_hz: f32) {
        self.cutoff_hz = sanitize_param(cutoff_hz, MIN_CUTOFF_HZ, MAX_CUTOFF_HZ, DEFAULT_CUTOFF_HZ);
        self.update_coeffs();
    }

    /// Splits a mono sample into phase-coherent `(low, high)` bands without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> (f32, f32) {
        let x = sanitize_sample(input);
        let (lp1, hp1) = self.stage_in.step(x, self.a1, self.a2, self.a3);
        let (low, _) = self.stage_lp.step(lp1, self.a1, self.a2, self.a3);
        let (_, high) = self.stage_hp.step(hp1, self.a1, self.a2, self.a3);
        (low, high)
    }

    /// Processes `input` into `low_out` and `high_out` slices up to their shortest length.
    pub fn process_block(&mut self, input: &[f32], low_out: &mut [f32], high_out: &mut [f32]) {
        for ((&x, low), high) in input
            .iter()
            .zip(low_out.iter_mut())
            .zip(high_out.iter_mut())
        {
            (*low, *high) = self.process_sample(x);
        }
    }
}

impl Default for Crossover2Band {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::Crossover2Band as C2B;
    use crate::math::{abs_f32, fast_sin, TAU};

    type Spec = (fn(&mut C2B, f32), fn(&C2B) -> f32, [f32; 4]);

    #[test]
    fn test_crossover_parameter_clamping_and_non_finite() {
        let mut xo = C2B::default();
        assert_eq!(xo, C2B::new(44_100.0));
        assert_eq!((xo.sample_rate_hz(), xo.cutoff_hz()), (44_100.0, 1_000.0));
        for (sr, exp) in [
            (f32::NAN, 44_100.0),
            (0.0, 1.0),
            (-5.0, 1.0),
            (5e5, 384_000.0),
            (f32::INFINITY, 384_000.0),
        ] {
            assert_eq!(C2B::new(sr).sample_rate_hz(), exp);
        }
        let specs: [Spec; 2] = [
            (
                C2B::set_sample_rate_hz,
                C2B::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (
                C2B::set_cutoff_hz,
                C2B::cutoff_hz,
                [40.0, 16_000.0, 1_000.0, 2_500.0],
            ),
        ];
        for (set, get, [lo, hi, def, mid]) in specs {
            for (v, exp) in [
                (lo - 10.0, lo),
                (f32::NEG_INFINITY, lo),
                (hi + 10.0, hi),
                (f32::INFINITY, hi),
                (f32::NAN, def),
                (-0.0, lo),
                (mid, mid),
            ] {
                set(&mut xo, v);
                assert_eq!(get(&xo).to_bits(), exp.to_bits());
            }
        }
    }

    fn measure_bands(cutoff_hz: f32, freq_hz: f32, sample_rate_hz: f32) -> (f32, f32, f32, f32) {
        let mut xo = C2B::new(sample_rate_hz);
        xo.set_cutoff_hz(cutoff_hz);
        let step = TAU * freq_hz / sample_rate_hz;
        let (mut in_e, mut lo_e, mut hi_e, mut sum_e) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
        for n in 0..4_096 {
            let x = 0.8 * fast_sin(n as f32 * step);
            let (lo, hi) = xo.process_sample(x);
            if n >= 2_048 {
                let s = lo + hi;
                in_e += x * x;
                lo_e += lo * lo;
                hi_e += hi * hi;
                sum_e += s * s;
            }
        }
        (in_e, lo_e, hi_e, sum_e)
    }

    #[test]
    fn test_crossover_band_separation_and_cutoff_shift() {
        let (in_lo, lo_pass, lo_rej, _) = measure_bands(1_000.0, 125.0, 48_000.0);
        assert!(lo_pass > in_lo * 0.99 && lo_rej < in_lo * 1e-4);

        let (in_hi, hi_rej, hi_pass, _) = measure_bands(1_000.0, 8_000.0, 48_000.0);
        assert!(hi_pass > in_hi * 0.99 && hi_rej < in_hi * 1e-4);

        let (in_fc, fc_lo, fc_hi, _) = measure_bands(1_000.0, 1_000.0, 48_000.0);
        assert!(abs_f32(fc_lo / in_fc - 0.25) < 0.01 && abs_f32(fc_hi / in_fc - 0.25) < 0.01);

        let (_, lo_250, hi_250, _) = measure_bands(250.0, 1_000.0, 48_000.0);
        let (_, lo_4k, hi_4k, _) = measure_bands(4_000.0, 1_000.0, 48_000.0);
        assert!(hi_250 > lo_250 * 100.0 && lo_4k > hi_4k * 100.0);
    }

    #[test]
    fn test_crossover_flat_sum_magnitude_reconstruction() {
        for (cutoff, sr) in [(1_000.0, 48_000.0), (2_400.0, 48_000.0), (500.0, 96_000.0)] {
            for freq in [187.5, 375.0, 750.0, 1_500.0, 3_000.0, 6_000.0, 12_000.0] {
                let (in_e, _, _, sum_e) = measure_bands(cutoff, freq, sr);
                assert!(abs_f32(sum_e / in_e - 1.0) < 1e-3);
            }
        }
        let mut xo = C2B::new(48_000.0);
        xo.set_cutoff_hz(1_200.0);
        let mut impulse_energy = 0.0_f32;
        for n in 0..4_096 {
            let (lo, hi) = xo.process_sample(if n == 0 { 1.0 } else { 0.0 });
            let s = lo + hi;
            impulse_energy += s * s;
        }
        assert!(abs_f32(impulse_energy - 1.0) < 1e-3);
    }

    #[test]
    fn test_crossover_zero_input_silence_and_finite_safety() {
        let mut z = C2B::default();
        for bad in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let (lo, hi) = z.process_sample(bad);
            assert_eq!((lo.to_bits(), hi.to_bits()), (0, 0));
        }
        assert_eq!(z, C2B::default());
        for extreme in [f32::MAX, -f32::MAX, 0.1] {
            let (lo, hi) = z.process_sample(extreme);
            assert!(lo.is_finite() && hi.is_finite());
        }
    }

    fn assert_bits_eq(a: &[f32], b: &[f32]) {
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()));
    }

    #[test]
    fn test_crossover_reset_block_parity_and_length_clamping() {
        let mut sample_xo = C2B::new(48_000.0);
        sample_xo.set_cutoff_hz(1_500.0);
        let fresh = sample_xo;
        let mut block_xo = sample_xo;

        let input = [0.0, 0.7, -0.5, 0.35, f32::NAN, f32::INFINITY, -0.25, 0.8];
        let (mut exp_lo, mut exp_hi) = ([0.0_f32; 8], [0.0_f32; 8]);
        for (i, &x) in input.iter().enumerate() {
            (exp_lo[i], exp_hi[i]) = sample_xo.process_sample(x);
        }
        let (mut got_lo, mut got_hi) = ([0.0_f32; 8], [0.0_f32; 8]);
        block_xo.process_block(&input, &mut got_lo, &mut got_hi);
        assert_bits_eq(&got_lo, &exp_lo);
        assert_bits_eq(&got_hi, &exp_hi);
        assert_eq!(block_xo, sample_xo);

        block_xo.reset();
        assert_eq!(block_xo, fresh);
        block_xo.process_block(&[], &mut got_lo, &mut got_hi);
        assert_eq!(block_xo, fresh);

        let (mut short_lo, mut short_hi) = ([0.0_f32; 3], [0.0_f32; 5]);
        block_xo.process_block(&input, &mut short_lo, &mut short_hi);
        assert_bits_eq(&short_lo, &exp_lo[..3]);
        assert_bits_eq(&short_hi[..3], &exp_hi[..3]);
        assert!(short_hi[3..].iter().all(|&s| s.to_bits() == 0));

        block_xo.reset();
        block_xo.process_block(&input, &mut got_lo, &mut got_hi);
        assert_bits_eq(&got_lo, &exp_lo);
        assert_bits_eq(&got_hi, &exp_hi);
    }
}
