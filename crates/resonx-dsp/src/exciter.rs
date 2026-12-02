//! Zero-allocation no_std high-frequency harmonic exciter for air and presence.

use crate::math::{abs_f32, clamp_f32, fast_cos, fast_sin, fast_tanh, PI};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_CUTOFF_HZ: f32 = 3_500.0;
const MIN_CUTOFF_HZ: f32 = 1_000.0;
const MAX_CUTOFF_HZ: f32 = 12_000.0;
const DEFAULT_DRIVE: f32 = 2.5;
const MIN_DRIVE: f32 = 1.0;
const MAX_DRIVE: f32 = 8.0;
const DEFAULT_MIX: f32 = 0.3;
const SAT_BIAS: f32 = 0.25;
const DC_POLE: f32 = 0.995;

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && abs_f32(sample) >= 1e-30 {
        sample
    } else {
        0.0
    }
}

#[inline]
fn asymmetric_saturate(hp: f32, drive: f32) -> f32 {
    let driven = hp * drive;
    if !driven.is_finite() {
        return if driven.is_sign_negative() { -1.0 } else { 1.0 };
    }
    fast_tanh(driven + SAT_BIAS) - fast_tanh(SAT_BIAS)
}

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
fn compute_hpf_coeffs(sample_rate_hz: f32, cutoff_hz: f32) -> (f32, f32) {
    let eff = clamp_f32(cutoff_hz, 0.1, sample_rate_hz * 0.49);
    let angle = PI * eff / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let w = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    let k = 1.0 / (1.0 + w);
    (k, (1.0 - w) * k)
}

/// Zero-allocation high-frequency harmonic exciter with asymmetric soft saturation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicExciter {
    sample_rate_hz: f32,
    cutoff_hz: f32,
    drive: f32,
    mix: f32,
    hp_k: f32,
    hp_p: f32,
    hp_z1: f32,
    prev_sat: f32,
    prev_dc: f32,
}

impl HarmonicExciter {
    /// Creates a harmonic exciter with defaults (`3500.0` Hz cutoff, `2.5` drive, `0.3` mix).
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let (hp_k, hp_p) = compute_hpf_coeffs(sr, DEFAULT_CUTOFF_HZ);
        Self {
            sample_rate_hz: sr,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            drive: DEFAULT_DRIVE,
            mix: DEFAULT_MIX,
            hp_k,
            hp_p,
            hp_z1: 0.0,
            prev_sat: 0.0,
            prev_dc: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the high-pass cutoff frequency in Hertz (`1000.0..=12000.0`).
    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    /// Returns the saturation drive multiplier in `1.0..=8.0`.
    pub fn drive(&self) -> f32 {
        self.drive
    }

    /// Returns the additive harmonic blend amount in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Resets the internal filter and saturation blocker state without altering parameters.
    pub fn reset(&mut self) {
        self.hp_z1 = 0.0;
        self.prev_sat = 0.0;
        self.prev_dc = 0.0;
    }

    #[inline]
    fn update_coeffs(&mut self) {
        (self.hp_k, self.hp_p) = compute_hpf_coeffs(self.sample_rate_hz, self.cutoff_hz);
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

    /// Sets high-pass cutoff frequency clamped to `1000.0..=12000.0` Hz, defaulting on `NaN`.
    pub fn set_cutoff_hz(&mut self, cutoff_hz: f32) {
        self.cutoff_hz = sanitize_param(cutoff_hz, MIN_CUTOFF_HZ, MAX_CUTOFF_HZ, DEFAULT_CUTOFF_HZ);
        self.update_coeffs();
    }

    /// Sets saturation drive clamped to `1.0..=8.0`, defaulting to `2.5` on `NaN`.
    pub fn set_drive(&mut self, drive: f32) {
        self.drive = sanitize_param(drive, MIN_DRIVE, MAX_DRIVE, DEFAULT_DRIVE);
    }

    /// Sets additive harmonic blend clamped to `0.0..=1.0`, defaulting to `0.3` on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Processes a single mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let hp = sanitize_sample(self.hp_k * x + self.hp_z1);
        self.hp_z1 = sanitize_sample(-self.hp_k * x + self.hp_p * hp);

        let raw_sat = asymmetric_saturate(hp, self.drive);
        let ac_sat = sanitize_sample(raw_sat - self.prev_sat + DC_POLE * self.prev_dc);
        self.prev_sat = sanitize_sample(raw_sat);
        self.prev_dc = ac_sat;

        let out = if self.mix == 0.0 {
            x
        } else {
            x + self.mix * ac_sat
        };
        sanitize_sample(out)
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for HarmonicExciter {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::HarmonicExciter as HE;
    use crate::math::{abs_f32, fast_cos, fast_sin, TAU};

    type Spec = (fn(&mut HE, f32), fn(&HE) -> f32, [f32; 4]);

    #[test]
    fn test_harmonic_exciter_parameter_clamping_and_non_finite() {
        let mut ex = HE::default();
        assert_eq!(ex, HE::new(44_100.0));
        assert_eq!(
            (ex.sample_rate_hz(), ex.cutoff_hz(), ex.drive(), ex.mix()),
            (44_100.0, 3_500.0, 2.5, 0.3)
        );
        for (sr, exp) in [(f32::NAN, 44_100.0), (0.0, 1.0), (5e5, 384_000.0)] {
            assert_eq!(HE::new(sr).sample_rate_hz(), exp);
        }
        let specs: [Spec; 4] = [
            (
                HE::set_sample_rate_hz,
                HE::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (
                HE::set_cutoff_hz,
                HE::cutoff_hz,
                [1_000.0, 12_000.0, 3_500.0, 6_400.0],
            ),
            (HE::set_drive, HE::drive, [1.0, 8.0, 2.5, 5.25]),
            (HE::set_mix, HE::mix, [0.0, 1.0, 0.3, 0.65]),
        ];
        for (set, get, [lo, hi, def, mid]) in specs {
            for (v, exp) in [
                (lo - 10.0, lo),
                (f32::NEG_INFINITY, lo),
                (hi + 10.0, hi),
                (f32::INFINITY, hi),
                (f32::NAN, def),
                (-0.0, if lo <= 0.0 { 0.0 } else { lo }),
                (mid, mid),
            ] {
                set(&mut ex, v);
                assert_eq!(get(&ex).to_bits(), exp.to_bits());
            }
        }
    }

    fn tone_mag_sq(buf: &[f32], freq_hz: f32, sr: f32) -> f32 {
        let (mut re, mut im) = (0.0_f32, 0.0_f32);
        for (i, &x) in buf.iter().enumerate() {
            let w = TAU * freq_hz * (i as f32) / sr;
            re += x * fast_cos(w);
            im += x * fast_sin(w);
        }
        re * re + im * im
    }

    fn render_tone(cutoff: f32, drive: f32, mix: f32, freq_hz: f32) -> [f32; 1200] {
        let mut ex = HE::new(48_000.0);
        ex.set_cutoff_hz(cutoff);
        ex.set_drive(drive);
        ex.set_mix(mix);
        let step = TAU * freq_hz / 48_000.0;
        for i in 0..1200 {
            let _ = ex.process_sample(0.6 * fast_sin(i as f32 * step));
        }
        let mut out = [0.0_f32; 1200];
        for (i, s) in out.iter_mut().enumerate() {
            *s = ex.process_sample(0.6 * fast_sin((i + 1200) as f32 * step));
        }
        out
    }

    #[test]
    fn test_harmonic_exciter_high_frequency_harmonic_generation() {
        let dry = render_tone(2_500.0, 7.0, 0.0, 4_000.0);
        let lo = render_tone(2_500.0, 1.2, 0.5, 4_000.0);
        let hi = render_tone(2_500.0, 7.0, 0.5, 4_000.0);
        assert!(abs_f32(dry[0] - 0.6 * fast_sin(TAU * 4_000.0 * 1200.0 / 48_000.0)) < 1e-6);
        let (dry_h2, lo_h2, lo_h3) = (
            tone_mag_sq(&dry, 8_000.0, 48_000.0),
            tone_mag_sq(&lo, 8_000.0, 48_000.0),
            tone_mag_sq(&lo, 12_000.0, 48_000.0),
        );
        let (hi_h2, hi_h3) = (
            tone_mag_sq(&hi, 8_000.0, 48_000.0),
            tone_mag_sq(&hi, 12_000.0, 48_000.0),
        );
        assert!(dry_h2 < 1e-2 && lo_h2 > 10.0 && hi_h2 > lo_h2 * 2.0);
        assert!(hi_h3 > 100.0 && hi_h3 > lo_h3 * 10.0);
        assert!(tone_mag_sq(&hi, 0.0, 48_000.0) < 1.0);
    }

    #[test]
    fn test_harmonic_exciter_low_frequency_attenuation_and_bypass() {
        let low_dry = render_tone(5_000.0, 5.0, 0.0, 80.0);
        let low = render_tone(5_000.0, 5.0, 0.5, 80.0);
        let high = render_tone(5_000.0, 5.0, 0.5, 5_000.0);
        let max_err = low
            .iter()
            .zip(low_dry.iter())
            .map(|(&a, &b)| abs_f32(a - b))
            .fold(0.0_f32, f32::max);
        assert!(max_err < 0.05);
        assert!(
            tone_mag_sq(&low, 160.0, 48_000.0) * 100.0 < tone_mag_sq(&high, 10_000.0, 48_000.0)
        );
        assert!(
            tone_mag_sq(&low, 240.0, 48_000.0) * 100.0 < tone_mag_sq(&high, 15_000.0, 48_000.0)
        );

        let open = render_tone(1_000.0, 2.5, 0.5, 1_600.0);
        let attenuated = render_tone(12_000.0, 2.5, 0.5, 1_600.0);
        assert!(
            tone_mag_sq(&open, 3_200.0, 48_000.0)
                > tone_mag_sq(&attenuated, 3_200.0, 48_000.0) * 100.0
        );
    }

    #[test]
    fn test_harmonic_exciter_reset_block_parity_and_silence() {
        let mut z = HE::default();
        for bad in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(z.process_sample(bad).to_bits(), 0);
        }
        assert_eq!(z, HE::default());
        assert!(z.process_sample(f32::MAX).is_finite());
        assert!(z.process_sample(-f32::MAX).is_finite());

        let mut sample_ex = HE::new(48_000.0);
        sample_ex.set_cutoff_hz(4_000.0);
        sample_ex.set_drive(3.5);
        sample_ex.set_mix(0.45);
        let fresh = sample_ex;
        let mut block_ex = sample_ex;

        let mut block = [0.0_f32; 256];
        for (i, s) in block.iter_mut().enumerate() {
            *s = 0.65 * fast_sin(TAU * 5_500.0 * (i as f32) / 48_000.0);
        }
        block[100] = f32::NAN;
        block[101] = f32::INFINITY;
        let mut expected = block;
        for s in &mut expected {
            *s = sample_ex.process_sample(*s);
        }
        let mut replayed = block;
        block_ex.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_ex, sample_ex);

        block_ex.reset();
        assert_eq!(block_ex, fresh);
        block_ex.process_block(&mut []);
        assert_eq!(block_ex, fresh);
        block_ex.process_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }
}
