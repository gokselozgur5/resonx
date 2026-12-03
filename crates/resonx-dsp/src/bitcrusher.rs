//! Zero-allocation no_std bitcrusher with bit-depth and sample-rate reduction.

use crate::math::{abs_f32, clamp_f32, fast_exp2, FloatExt};

const MIN_BITS: f32 = 1.0;
const MAX_BITS: f32 = 16.0;
const DEFAULT_BITS: f32 = 8.0;
const MIN_DOWNSAMPLE: u32 = 1;
const MAX_DOWNSAMPLE: u32 = 64;

#[inline]
fn sanitize_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn quantize_sample(sample: f32, quant_scale: f32) -> f32 {
    let scaled = sample * quant_scale;
    if !scaled.is_finite() {
        return sample;
    }
    let rounded = if abs_f32(scaled) >= 8_388_608.0 {
        scaled
    } else if scaled >= 0.0 {
        (scaled + 0.5).floor_approx()
    } else {
        -((-scaled + 0.5).floor_approx())
    };
    rounded / quant_scale
}

/// Zero-allocation lo-fi bitcrusher with bit quantization and sample-and-hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitCrusher {
    bits: f32,
    downsample: u32,
    mix: f32,
    quant_scale: f32,
    held_sample: f32,
    hold_counter: u32,
}

impl BitCrusher {
    /// Creates a bitcrusher with defaults (`8.0` bits, `1x` downsample, `1.0` mix).
    pub fn new() -> Self {
        Self::with_params(DEFAULT_BITS, MIN_DOWNSAMPLE, 1.0)
    }

    /// Creates a bitcrusher with finite-safe clamped `bits`, `downsample`, and `mix`.
    pub fn with_params(bits: f32, downsample: u32, mix: f32) -> Self {
        let clamped_bits = sanitize_f32(bits, MIN_BITS, MAX_BITS, DEFAULT_BITS);
        Self {
            bits: clamped_bits,
            downsample: downsample.clamp(MIN_DOWNSAMPLE, MAX_DOWNSAMPLE),
            mix: sanitize_f32(mix, 0.0, 1.0, 1.0),
            quant_scale: fast_exp2(clamped_bits - 1.0),
            held_sample: 0.0,
            hold_counter: 0,
        }
    }

    /// Returns the bit resolution in `1.0..=16.0`.
    pub fn bits(&self) -> f32 {
        self.bits
    }

    /// Returns the sample-and-hold downsampling factor in `1..=64`.
    pub fn downsample(&self) -> u32 {
        self.downsample
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets bit resolution clamped to `1.0..=16.0`, defaulting to `8.0` on `NaN`.
    pub fn set_bits(&mut self, bits: f32) {
        self.bits = sanitize_f32(bits, MIN_BITS, MAX_BITS, DEFAULT_BITS);
        self.quant_scale = fast_exp2(self.bits - 1.0);
    }

    /// Sets sample-and-hold downsampling factor clamped to `1..=64`.
    pub fn set_downsample(&mut self, downsample: u32) {
        self.downsample = downsample.clamp(MIN_DOWNSAMPLE, MAX_DOWNSAMPLE);
        if self.hold_counter >= self.downsample {
            self.hold_counter = 0;
        }
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting to `1.0` on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_f32(mix, 0.0, 1.0, 1.0);
    }

    /// Resets the sample-and-hold state without altering configured parameters.
    pub fn reset(&mut self) {
        self.held_sample = 0.0;
        self.hold_counter = 0;
    }

    /// Processes a single mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = if input.is_finite() { input } else { 0.0 };
        if self.hold_counter == 0 {
            self.held_sample = x;
        }
        self.hold_counter = (self.hold_counter + 1) % self.downsample;
        let wet = quantize_sample(self.held_sample, self.quant_scale);
        let out = x * (1.0 - self.mix) + wet * self.mix;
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

impl Default for BitCrusher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::BitCrusher;
    use crate::math::abs_f32;

    #[test]
    fn test_bitcrusher_parameter_clamping_and_non_finite() {
        let mut c = BitCrusher::new();
        assert_eq!(c, BitCrusher::default());
        assert_eq!((c.bits(), c.downsample(), c.mix()), (8.0, 1, 1.0));
        for (b, d, m, eb, ed, em) in [
            (f32::NAN, 0, f32::NEG_INFINITY, 8.0, 1, 0.0),
            (-2.0, 1, -0.5, 1.0, 1, 0.0),
            (f32::INFINITY, 99, f32::INFINITY, 16.0, 64, 1.0),
            (4.5, 16, 0.25, 4.5, 16, 0.25),
        ] {
            let p = BitCrusher::with_params(b, d, m);
            assert_eq!((p.bits(), p.downsample(), p.mix()), (eb, ed, em));
            c.set_bits(b);
            c.set_downsample(d);
            c.set_mix(m);
            assert_eq!((c.bits(), c.downsample(), c.mix()), (eb, ed, em));
        }
    }

    #[test]
    fn test_bitcrusher_zero_input_silence_and_sample_safety() {
        let mut c = BitCrusher::with_params(1.0, 4, 0.5);
        for _ in 0..8 {
            assert_eq!(c.process_sample(0.0).to_bits(), 0.0_f32.to_bits());
            assert_eq!(c.process_sample(-0.0).to_bits(), 0.0_f32.to_bits());
        }
        let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX];
        for s in bad {
            assert!(c.process_sample(s).is_finite());
        }
    }

    #[test]
    fn test_bitcrusher_bit_depth_quantization_levels() {
        let mut bit1 = BitCrusher::with_params(1.0, 1, 1.0);
        for (x, exp) in [(0.4, 0.0), (0.6, 1.0), (-0.6, -1.0), (-0.5, -1.0)] {
            assert_eq!(bit1.process_sample(x), exp);
        }

        let mut bit2 = BitCrusher::with_params(2.0, 1, 1.0);
        for (x, exp) in [(0.3, 0.5), (-0.3, -0.5), (0.7, 0.5), (0.8, 1.0)] {
            assert_eq!(bit2.process_sample(x), exp);
        }

        let mut bit4 = BitCrusher::with_params(4.0, 1, 1.0);
        assert_eq!(bit4.process_sample(0.32), 0.375);
        assert_eq!(bit4.process_sample(-0.32), -0.375);

        let mut bit8 = BitCrusher::with_params(8.0, 1, 1.0);
        assert!(abs_f32(bit8.process_sample(0.37) - 0.37) <= 1.0 / 256.0 + 1e-6);
        let mut bit16 = BitCrusher::with_params(16.0, 1, 1.0);
        assert!(abs_f32(bit16.process_sample(0.37) - 0.37) <= 1.0 / 65536.0 + 1e-6);
    }

    #[test]
    fn test_bitcrusher_sample_and_hold_downsampling() {
        let mut c = BitCrusher::with_params(16.0, 4, 1.0);
        let inputs = [0.5, 0.9, -0.2, 0.1, -0.75, 0.3, 0.6, -0.8];
        let expected = [0.5, 0.5, 0.5, 0.5, -0.75, -0.75, -0.75, -0.75];
        for (x, exp) in inputs.into_iter().zip(expected) {
            assert_eq!(c.process_sample(x), exp);
        }

        assert_eq!(c.process_sample(0.25), 0.25);
        assert_eq!(c.process_sample(-0.5), 0.25);
        c.set_downsample(1);
        assert_eq!(c.process_sample(-0.5), -0.5);
    }

    #[test]
    fn test_bitcrusher_dry_wet_mix() {
        let mut dry = BitCrusher::with_params(1.0, 4, 0.0);
        for x in [0.3, -0.45, 0.2] {
            assert_eq!(dry.process_sample(x), x);
        }

        let mut blend = BitCrusher::with_params(1.0, 2, 0.5);
        assert_eq!(blend.process_sample(0.6), 0.8);
        assert_eq!(blend.process_sample(0.2), 0.6);

        let mut wet = BitCrusher::with_params(1.0, 2, 1.0);
        assert_eq!(wet.process_sample(0.6), 1.0);
        assert_eq!(wet.process_sample(0.2), 1.0);
    }

    #[test]
    fn test_bitcrusher_reset_and_block_parity() {
        let mut sample_c = BitCrusher::with_params(4.0, 3, 0.75);
        let fresh = sample_c;
        let mut block_c = sample_c;

        let mut block = [0.0, 0.35, -0.8, 0.15, f32::NAN, f32::INFINITY, 0.6];
        let mut expected = block;
        for s in &mut expected {
            *s = sample_c.process_sample(*s);
        }
        block_c.process_block(&mut block);

        assert_eq!(block, expected);
        assert_eq!(block_c, sample_c);

        block_c.reset();
        assert_eq!(block_c, fresh);
        assert_eq!(
            (block_c.bits(), block_c.downsample(), block_c.mix()),
            (4.0, 3, 0.75)
        );
    }

    #[test]
    fn zero_mix_bypasses_bitcrusher() {
        let mut bc = super::BitCrusher::new();
        bc.set_mix(0.0);
        assert!((bc.process_sample(0.37) - 0.37).abs() < 1e-6);
        assert!(bc.process_sample(f32::NAN).is_finite());
    }
}
