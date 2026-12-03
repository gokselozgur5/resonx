//! Zero-allocation no_std deterministic xorshift64* white noise generator.

use crate::math::clamp_f32;

const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_GAIN: f32 = 1.0;
const MIN_GAIN: f32 = 0.0;
const MAX_GAIN: f32 = 2.0;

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

/// Zero-allocation deterministic xorshift64* white noise generator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WhiteNoise {
    seed: u64,
    rng_state: u64,
    gain: f32,
}

impl WhiteNoise {
    /// Creates a white noise generator with `seed` (falling back to default on `0`) and unity gain.
    pub fn new(seed: u64) -> Self {
        let seed = sanitize_seed(seed);
        Self {
            seed,
            rng_state: seed,
            gain: DEFAULT_GAIN,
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

    /// Resets RNG state without altering parameters.
    pub fn reset(&mut self) {
        self.rng_state = self.seed;
    }

    /// Generates the next bipolar white noise sample scaled cleanly into `[-1.0, 1.0]`.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let white = xorshift64star_bipolar(&mut self.rng_state);
        let out = clamp_f32(white * self.gain, -1.0, 1.0);
        if out == 0.0 {
            0.0
        } else {
            out
        }
    }

    /// Fills `block` with consecutive white noise samples without allocating.
    pub fn fill_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.next_sample();
        }
    }
}

impl Default for WhiteNoise {
    fn default() -> Self {
        Self::new(DEFAULT_SEED)
    }
}

#[cfg(test)]
mod tests {
    use super::{WhiteNoise as WN, DEFAULT_SEED};
    use crate::math::{abs_f32, fast_cos, fast_sin, TAU};

    #[test]
    fn test_white_noise_zero_seed_fallback_and_gain_clamping() {
        let mut wn = WN::new(0);
        assert_eq!(wn, WN::default());
        assert_eq!(wn.seed(), DEFAULT_SEED);
        assert_eq!(wn.gain(), 1.0);
        assert_eq!(WN::new(42).seed(), 42);

        wn.set_seed(99);
        assert_eq!(wn.seed(), 99);
        wn.set_seed(0);
        assert_eq!(wn.seed(), DEFAULT_SEED);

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
            wn.set_gain(v);
            assert_eq!(wn.gain().to_bits(), exp.to_bits());
        }
    }

    #[test]
    fn test_white_noise_seed_determinism_and_bipolar_range() {
        let (seed_a, seed_b) = (0x1234_5678_9ABC_DEF0, 0x0FED_CBA9_8765_4321);
        let (mut a, mut b, mut c) = (WN::new(seed_a), WN::new(seed_a), WN::new(seed_b));
        let (mut half, mut max_boost, mut muted) =
            (WN::new(seed_a), WN::new(seed_a), WN::new(seed_a));
        half.set_gain(0.5);
        max_boost.set_gain(2.0);
        muted.set_gain(0.0);

        let (mut seen_high, mut seen_low, mut seen_diff) = (false, false, false);
        for _ in 0..10_000 {
            let (va, vb, vc) = (a.next_sample(), b.next_sample(), c.next_sample());
            let (vh, vd) = (half.next_sample(), max_boost.next_sample());
            assert_eq!(va.to_bits(), vb.to_bits());
            assert!(va.is_finite() && (-1.0..=1.0).contains(&va));
            assert!(vc.is_finite() && (-1.0..=1.0).contains(&vc));
            assert!(vh.is_finite() && (-0.5..=0.5).contains(&vh));
            assert!(vd.is_finite() && (-1.0..=1.0).contains(&vd));
            assert_eq!(muted.next_sample().to_bits(), 0);
            seen_high |= va > 0.9;
            seen_low |= va < -0.9;
            seen_diff |= va != vc;
        }
        assert!(seen_high && seen_low && seen_diff);
    }

    #[test]
    fn test_white_noise_reset_and_block_parity() {
        let mut sample_wn = WN::new(0xCAFE_BABE);
        sample_wn.set_gain(0.75);
        let fresh = sample_wn;
        let mut block_wn = sample_wn;

        block_wn.fill_block(&mut []);
        assert_eq!(block_wn, fresh);

        let mut expected = [0.0; 256];
        for s in &mut expected {
            *s = sample_wn.next_sample();
        }
        let mut block = [0.0; 256];
        block_wn.fill_block(&mut block);
        assert!(block
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_wn, sample_wn);

        block_wn.reset();
        assert_eq!(block_wn, fresh);
        let mut replayed = [0.0; 256];
        block_wn.fill_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    fn band_energy(wn: &mut WN, bins: [usize; 3]) -> f32 {
        const N: usize = 512;
        const BLOCKS: usize = 16;
        let mut buf = [0.0_f32; N];
        let mut total = 0.0_f32;
        for _ in 0..BLOCKS {
            wn.fill_block(&mut buf);
            for k in bins {
                let w = TAU * (k as f32) / (N as f32);
                let (mut re, mut im) = (0.0_f32, 0.0_f32);
                for (i, &x) in buf.iter().enumerate() {
                    let phase = w * (i as f32);
                    re += x * fast_cos(phase);
                    im += x * fast_sin(phase);
                }
                total += re * re + im * im;
            }
        }
        total / ((BLOCKS * bins.len()) as f32)
    }

    #[test]
    fn test_white_noise_uniform_distribution_and_flat_spectrum() {
        const SAMPLES: usize = 16_384;
        let mut wn = WN::new(DEFAULT_SEED);
        let (mut sum, mut sum_sq, mut quarters) = (0.0_f32, 0.0_f32, [0usize; 4]);
        for _ in 0..SAMPLES {
            let x = wn.next_sample();
            sum += x;
            sum_sq += x * x;
            let idx = (((x + 1.0) * 2.0) as usize).min(3);
            quarters[idx] += 1;
        }
        let mean = sum / (SAMPLES as f32);
        let variance = sum_sq / (SAMPLES as f32) - mean * mean;
        assert!(abs_f32(mean) < 0.03 && (0.28..=0.38).contains(&variance));
        assert!(quarters.iter().all(|&q| q > 3_600));

        let (mut wl, mut wh) = (WN::new(DEFAULT_SEED), WN::new(DEFAULT_SEED));
        let ratio = band_energy(&mut wl, [2, 3, 4]) / band_energy(&mut wh, [32, 48, 64]);
        assert!((0.5..=2.0).contains(&ratio));
    }

    #[test]
    fn reset_restores_initial_seed_sequence() {
        let mut a = WN::new(12345);
        let first = a.next_sample();
        let _ = a.next_sample();
        a.reset();
        assert_eq!(a.next_sample(), first);
    }
}
