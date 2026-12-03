//! Zero-allocation no_std West-Coast wavefolder waveshaper.

use crate::math::{abs_f32, clamp_f32, FloatExt};

const MIN_DRIVE: f32 = 1.0;
const MAX_DRIVE: f32 = 10.0;
const DEFAULT_DRIVE: f32 = 2.0;
const MIN_SYMMETRY: f32 = -0.5;
const MAX_SYMMETRY: f32 = 0.5;
const DEFAULT_SYMMETRY: f32 = 0.0;
const DEFAULT_MIX: f32 = 1.0;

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
fn fold_triangle(u: f32) -> f32 {
    if !u.is_finite() || abs_f32(u) > 1_000_000.0 {
        return 0.0;
    }
    if abs_f32(u) <= 1.0 {
        return if u == 0.0 { 0.0 } else { u };
    }
    let shifted = (u + 1.0) * 0.25;
    let phase = shifted - shifted.floor_approx();
    let folded = 1.0 - 4.0 * abs_f32(phase - 0.5);
    clamp_f32(if folded == 0.0 { 0.0 } else { folded }, -1.0, 1.0)
}

/// Zero-allocation West-Coast triangle wavefolder with drive, symmetry, and mix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wavefolder {
    drive: f32,
    symmetry: f32,
    mix: f32,
}

impl Wavefolder {
    /// Creates a wavefolder with defaults (`drive = 2.0`, `symmetry = 0.0`, `mix = 1.0`).
    pub fn new() -> Self {
        Self::with_params(DEFAULT_DRIVE, DEFAULT_SYMMETRY, DEFAULT_MIX)
    }

    /// Creates a wavefolder with finite-safe clamped `drive`, `symmetry`, and `mix`.
    pub fn with_params(drive: f32, symmetry: f32, mix: f32) -> Self {
        Self {
            drive: sanitize_param(drive, MIN_DRIVE, MAX_DRIVE, DEFAULT_DRIVE),
            symmetry: sanitize_param(symmetry, MIN_SYMMETRY, MAX_SYMMETRY, DEFAULT_SYMMETRY),
            mix: sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX),
        }
    }

    /// Returns the input drive multiplier in `1.0..=10.0`.
    pub fn drive(&self) -> f32 {
        self.drive
    }

    /// Returns the asymmetric fold bias in `-0.5..=0.5`.
    pub fn symmetry(&self) -> f32 {
        self.symmetry
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets input drive clamped to `1.0..=10.0`, defaulting to `2.0` on `NaN`.
    pub fn set_drive(&mut self, drive: f32) {
        self.drive = sanitize_param(drive, MIN_DRIVE, MAX_DRIVE, DEFAULT_DRIVE);
    }

    /// Sets asymmetric fold bias clamped to `-0.5..=0.5`, defaulting to `0.0` on `NaN`.
    pub fn set_symmetry(&mut self, symmetry: f32) {
        self.symmetry = sanitize_param(symmetry, MIN_SYMMETRY, MAX_SYMMETRY, DEFAULT_SYMMETRY);
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting to `1.0` on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Processes a single mono audio sample through the wavefolder without allocating.
    #[inline]
    pub fn process_sample(&self, input: f32) -> f32 {
        if !input.is_finite() || input == 0.0 {
            return 0.0;
        }
        let asym = if input >= 0.0 {
            1.0 + self.symmetry
        } else {
            1.0 - self.symmetry
        };
        let wet = fold_triangle(input * self.drive * asym);
        let out = if self.mix >= 1.0 {
            wet
        } else {
            input * (1.0 - self.mix) + wet * self.mix
        };
        if out == 0.0 {
            0.0
        } else {
            out
        }
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for Wavefolder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::Wavefolder;
    use crate::math::{abs_f32, fast_cos, fast_sin, TAU};

    #[test]
    fn test_wavefolder_parameter_clamping_and_non_finite() {
        let mut wf = Wavefolder::new();
        assert_eq!(wf, Wavefolder::default());
        assert_eq!((wf.drive(), wf.symmetry(), wf.mix()), (2.0, 0.0, 1.0));
        for (d, s, m, ed, es, em) in [
            (0.0_f32, -2.0, -0.5, 1.0_f32, -0.5_f32, 0.0_f32),
            (f32::NEG_INFINITY, f32::NEG_INFINITY, -0.0, 1.0, -0.5, 0.0),
            (f32::NAN, f32::NAN, f32::NAN, 2.0, 0.0, 1.0),
            (99.0, -0.0, 2.5, 10.0, 0.0, 1.0),
            (f32::INFINITY, f32::INFINITY, f32::INFINITY, 10.0, 0.5, 1.0),
            (4.5, 0.25, 0.6, 4.5, 0.25, 0.6),
        ] {
            let p = Wavefolder::with_params(d, s, m);
            assert_eq!(
                (
                    p.drive().to_bits(),
                    p.symmetry().to_bits(),
                    p.mix().to_bits()
                ),
                (ed.to_bits(), es.to_bits(), em.to_bits())
            );
            wf.set_drive(d);
            wf.set_symmetry(s);
            wf.set_mix(m);
            assert_eq!(
                (
                    wf.drive().to_bits(),
                    wf.symmetry().to_bits(),
                    wf.mix().to_bits()
                ),
                (ed.to_bits(), es.to_bits(), em.to_bits())
            );
        }
    }

    #[test]
    fn test_wavefolder_harmonic_folding_above_threshold() {
        let linear = Wavefolder::with_params(1.0, 0.0, 1.0);
        for x in [-0.8, -0.35, 0.45, 1.0] {
            assert!(abs_f32(linear.process_sample(x) - x) < 1e-6);
        }

        let folder = Wavefolder::with_params(2.0, 0.0, 1.0);
        assert!(abs_f32(folder.process_sample(0.5) - 1.0) < 1e-6);
        assert!(abs_f32(folder.process_sample(0.75) - 0.5) < 1e-6);
        assert!(abs_f32(folder.process_sample(1.0)) < 1e-6);
        assert!(abs_f32(Wavefolder::with_params(5.0, 0.0, 1.0).process_sample(0.6) + 1.0) < 1e-6);

        let hot = Wavefolder::with_params(3.0, 0.0, 1.0);
        let mut h3_clean = 0.0_f32;
        let mut h3_hot = 0.0_f32;
        for i in 0..64 {
            let phase = (i as f32) * TAU / 64.0;
            let sample = 0.8 * fast_sin(phase);
            let y = hot.process_sample(sample);
            assert!((-1.0..=1.0).contains(&y));
            let basis3 = fast_sin(3.0 * phase);
            h3_clean += linear.process_sample(sample) * basis3;
            h3_hot += y * basis3;
        }
        assert!(abs_f32(h3_clean) < 0.05);
        assert!(abs_f32(h3_hot) > 5.0);
    }

    #[test]
    fn test_wavefolder_symmetry_bias_and_even_harmonics() {
        let sym = Wavefolder::with_params(3.0, 0.0, 1.0);
        let pos = Wavefolder::with_params(3.0, 0.4, 1.0);
        let neg = Wavefolder::with_params(3.0, -0.4, 1.0);
        for x in [0.2, 0.4, 0.7, 0.9] {
            assert!(abs_f32(sym.process_sample(x) + sym.process_sample(-x)) < 1e-6);
            assert!(abs_f32(neg.process_sample(x) + pos.process_sample(-x)) < 1e-6);
        }
        assert!(abs_f32(pos.process_sample(0.4) + pos.process_sample(-0.4)) > 0.2);

        let mut h2_sym = 0.0_f32;
        let mut h2_asym = 0.0_f32;
        for i in 0..64 {
            let phase = (i as f32) * TAU / 64.0;
            let sample = 0.7 * fast_sin(phase);
            let y_asym = pos.process_sample(sample);
            assert!((-1.0..=1.0).contains(&y_asym));
            let basis2 = fast_cos(2.0 * phase);
            h2_sym += sym.process_sample(sample) * basis2;
            h2_asym += y_asym * basis2;
        }
        assert!(abs_f32(h2_sym) < 0.05);
        assert!(abs_f32(h2_asym) > 2.0);
    }

    #[test]
    fn test_wavefolder_dry_wet_mix() {
        let dry = Wavefolder::with_params(4.0, 0.25, 0.0);
        let wet = Wavefolder::with_params(4.0, 0.25, 1.0);
        let blend = Wavefolder::with_params(4.0, 0.25, 0.5);
        for x in [-0.65, -0.2, 0.3, 0.7] {
            let d = dry.process_sample(x);
            let w = wet.process_sample(x);
            assert!(abs_f32(d - x) < 1e-6);
            assert!((-1.0..=1.0).contains(&w));
            assert!(abs_f32(blend.process_sample(x) - 0.5 * (d + w)) < 1e-6);
        }
    }

    #[test]
    fn test_wavefolder_zero_input_silence_and_block_parity() {
        let wf = Wavefolder::with_params(8.0, 0.4, 1.0);
        assert_eq!(wf.process_sample(0.0).to_bits(), 0.0_f32.to_bits());
        assert_eq!(wf.process_sample(-0.0).to_bits(), 0.0_f32.to_bits());
        for bad in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            -f32::MAX,
        ] {
            let out = wf.process_sample(bad);
            assert!(out.is_finite() && (-1.0..=1.0).contains(&out));
        }

        let mix_wf = Wavefolder::with_params(3.5, -0.3, 0.75);
        let mut block = [0.0, -0.0, 0.35, -0.75, 1.2, f32::NAN, f32::INFINITY];
        let mut expected = block;
        for s in &mut expected {
            *s = mix_wf.process_sample(*s);
        }
        mix_wf.process_block(&mut block);
        assert_eq!(block, expected);
    }

    #[test]
    fn non_finite_input_produces_finite_output() {
        let wf = super::Wavefolder::new();
        assert!(wf.process_sample(f32::NAN).is_finite());
        assert!(wf.process_sample(f32::INFINITY).is_finite());
    }
}
