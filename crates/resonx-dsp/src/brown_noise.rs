//! Zero-allocation no_std leaky-integrator brown noise (-6 dB/octave) generator.

const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_GAIN: f32 = 1.0;
const MIN_GAIN: f32 = 0.0;
const MAX_GAIN: f32 = 2.0;

/// Zero-allocation deterministic leaky-integrator brown noise generator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrownNoise {
    seed: u64,
    rng_state: u64,
    gain: f32,
    state: f32,
}
