//! Zero-allocation no_std Paul Kellet 7-stage pink noise generator.

const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_GAIN: f32 = 1.0;
const MIN_GAIN: f32 = 0.0;
const MAX_GAIN: f32 = 2.0;

/// Zero-allocation deterministic Paul Kellet 7-stage pink noise generator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinkNoise {
    seed: u64,
    rng_state: u64,
    gain: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    b3: f32,
    b4: f32,
    b5: f32,
    b6: f32,
}
