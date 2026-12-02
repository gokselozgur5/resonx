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

#[cfg(test)]
mod tests {
    use super::{BrownNoise as BN, DEFAULT_SEED};

    #[test]
    fn test_brown_noise_zero_seed_fallback_and_gain_clamping() {
        let mut bn = BN::new(0);
        assert_eq!(bn, BN::default());
        assert_eq!(bn.seed(), DEFAULT_SEED);
        assert_eq!(bn.gain(), 1.0);
        assert_eq!(BN::new(42).seed(), 42);

        bn.set_seed(99);
        assert_eq!(bn.seed(), 99);
        bn.set_seed(0);
        assert_eq!(bn.seed(), DEFAULT_SEED);

        for (v, exp) in [
            (-1.0_f32, 0.0_f32),
            (f32::NEG_INFINITY, 0.0),
            (-0.0, 0.0),
            (3.0, 2.0),
            (f32::INFINITY, 2.0),
            (f32::NAN, 1.0),
            (0.5, 0.5),
            (2.0, 2.0),
        ] {
            bn.set_gain(v);
            assert_eq!(bn.gain().to_bits(), exp.to_bits());
        }
    }

    #[test]
    fn test_brown_noise_seed_determinism_and_bounded_output() {
        let mut a = BN::new(0x1234_5678_9ABC_DEF0);
        let mut b = BN::new(0x1234_5678_9ABC_DEF0);
        let mut c = BN::new(0x0FED_CBA9_8765_4321);
        let mut max_boost = BN::new(0x1234_5678_9ABC_DEF0);
        max_boost.set_gain(2.0);
        let mut muted = BN::new(0x1234_5678_9ABC_DEF0);
        muted.set_gain(0.0);

        let (mut seen_pos, mut seen_neg, mut seen_diff) = (false, false, false);
        for _ in 0..10_000 {
            let va = a.next_sample();
            let vb = b.next_sample();
            let vc = c.next_sample();
            let vd = max_boost.next_sample();
            assert_eq!(va.to_bits(), vb.to_bits());
            assert!(va.is_finite() && (-1.0..=1.0).contains(&va));
            assert!(vc.is_finite() && (-1.0..=1.0).contains(&vc));
            assert!(vd.is_finite() && (-1.0..=1.0).contains(&vd));
            assert_eq!(muted.next_sample().to_bits(), 0);
            seen_pos |= va > 0.0;
            seen_neg |= va < 0.0;
            seen_diff |= va != vc;
        }
        assert!(seen_pos && seen_neg && seen_diff);
    }

    #[test]
    fn test_brown_noise_reset_and_block_parity() {
        let mut sample_bn = BN::new(0xCAFE_BABE);
        sample_bn.set_gain(1.35);
        let fresh = sample_bn;
        let mut block_bn = sample_bn;

        let mut expected = [0.0; 256];
        for s in &mut expected {
            *s = sample_bn.next_sample();
        }
        let mut block = [0.0; 256];
        block_bn.fill_block(&mut block);
        assert!(block
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_bn, sample_bn);

        block_bn.reset();
        assert_eq!(block_bn, fresh);
        let mut replayed = [0.0; 256];
        block_bn.fill_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }
}
