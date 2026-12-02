//! Zero-allocation no_std bitcrusher with bit-depth and sample-rate reduction.

use crate::math::{clamp_f32, fast_exp2};

const MIN_BITS: f32 = 1.0;
const MAX_BITS: f32 = 16.0;
const DEFAULT_BITS: f32 = 8.0;
const MIN_DOWNSAMPLE: u32 = 1;
const MAX_DOWNSAMPLE: u32 = 64;

#[inline]
fn sanitize_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

/// Zero-allocation lo-fi bitcrusher with bit quantization and sample-and-hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BitCrusher {
    bits: f32,
    downsample: u32,
    mix: f32,
    quant_scale: f32,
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
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting to `1.0` on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_f32(mix, 0.0, 1.0, 1.0);
    }
}

impl Default for BitCrusher {
    fn default() -> Self {
        Self::new()
    }
}
