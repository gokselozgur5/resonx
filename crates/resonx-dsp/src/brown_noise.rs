//! Zero-allocation no_std leaky-integrator brown noise (-6 dB/octave) generator.

use crate::math::clamp_f32;

const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_GAIN: f32 = 1.0;
const MIN_GAIN: f32 = 0.0;
const MAX_GAIN: f32 = 2.0;
const LEAK_INPUT_WEIGHT: f32 = 0.02;
const LEAK_DIVISOR: f32 = 1.02;
const BROWN_SCALE: f32 = 3.5;

#[inline]
fn sanitize_seed(seed: u64) -> u64 {
    if seed == 0 {
        DEFAULT_SEED
    } else {
        seed
    }
}

#[inline]
fn sanitize_gain(gain: f32) -> f32 {
    let clamped = clamp_f32(
        if gain.is_nan() { DEFAULT_GAIN } else { gain },
        MIN_GAIN,
        MAX_GAIN,
    );
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

#[inline]
fn xorshift64star_bipolar(state: &mut u64) -> f32 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    let mixed = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
    let unit = ((mixed >> 40) as f32) * (1.0 / 8_388_608.0);
    clamp_f32(unit - 1.0, -1.0, 1.0)
}

/// Zero-allocation deterministic leaky-integrator brown noise generator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrownNoise {
    seed: u64,
    rng_state: u64,
    gain: f32,
    state: f32,
}

impl BrownNoise {
    /// Creates a brown noise generator with `seed` (falling back to default on `0`) and unity gain.
    pub fn new(seed: u64) -> Self {
        let seed = sanitize_seed(seed);
        Self {
            seed,
            rng_state: seed,
            gain: DEFAULT_GAIN,
            state: 0.0,
        }
    }

    /// Returns the active non-zero PRNG seed.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Returns the output gain multiplier (`0.0..=2.0`).
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Sets the PRNG seed (falling back to default on `0`) and aligns internal RNG state.
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = sanitize_seed(seed);
        self.rng_state = self.seed;
    }

    /// Sets the output gain clamped to `0.0..=2.0`, defaulting to `1.0` on `NaN`.
    pub fn set_gain(&mut self, gain: f32) {
        self.gain = sanitize_gain(gain);
    }

    /// Resets RNG state and leaky integrator state without altering parameters.
    pub fn reset(&mut self) {
        self.rng_state = self.seed;
        self.state = 0.0;
    }

    /// Generates the next -6 dB/octave brown noise sample scaled cleanly into `[-1.0, 1.0]`.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let white = xorshift64star_bipolar(&mut self.rng_state);
        self.state = (self.state + LEAK_INPUT_WEIGHT * white) / LEAK_DIVISOR;
        let out = clamp_f32(self.state * BROWN_SCALE * self.gain, -1.0, 1.0);
        if out == 0.0 {
            0.0
        } else {
            out
        }
    }

    /// Fills `block` with consecutive brown noise samples without allocating.
    pub fn fill_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.next_sample();
        }
    }
}

impl Default for BrownNoise {
    fn default() -> Self {
        Self::new(DEFAULT_SEED)
    }
}
