//! Zero-allocation no_std Paul Kellet 7-stage pink noise generator.

use crate::math::clamp_f32;

const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
const DEFAULT_GAIN: f32 = 1.0;
const MIN_GAIN: f32 = 0.0;
const MAX_GAIN: f32 = 2.0;
const PINK_SCALE: f32 = 0.11;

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

impl PinkNoise {
    /// Creates a pink noise generator with `seed` (falling back to default on `0`) and unity gain.
    pub fn new(seed: u64) -> Self {
        let seed = sanitize_seed(seed);
        Self {
            seed,
            rng_state: seed,
            gain: DEFAULT_GAIN,
            b0: 0.0,
            b1: 0.0,
            b2: 0.0,
            b3: 0.0,
            b4: 0.0,
            b5: 0.0,
            b6: 0.0,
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

    /// Resets RNG state and filter stage registers (`b0..b6`) without altering parameters.
    pub fn reset(&mut self) {
        self.rng_state = self.seed;
        self.b0 = 0.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.b3 = 0.0;
        self.b4 = 0.0;
        self.b5 = 0.0;
        self.b6 = 0.0;
    }

    /// Generates the next -3 dB/octave pink noise sample scaled cleanly into `[-1.0, 1.0]`.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let white = xorshift64star_bipolar(&mut self.rng_state);
        self.b0 = 0.99886 * self.b0 + white * 0.0555179;
        self.b1 = 0.99332 * self.b1 + white * 0.0750759;
        self.b2 = 0.96900 * self.b2 + white * 0.153852;
        self.b3 = 0.86650 * self.b3 + white * 0.3104856;
        self.b4 = 0.55000 * self.b4 + white * 0.5329522;
        self.b5 = -0.7616 * self.b5 - white * 0.0168980;
        let pink =
            self.b0 + self.b1 + self.b2 + self.b3 + self.b4 + self.b5 + self.b6 + white * 0.5362;
        self.b6 = white * 0.115926;
        let out = clamp_f32(pink * PINK_SCALE * self.gain, -1.0, 1.0);
        if out == 0.0 {
            0.0
        } else {
            out
        }
    }

    /// Fills `block` with consecutive pink noise samples without allocating.
    pub fn fill_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.next_sample();
        }
    }
}

impl Default for PinkNoise {
    fn default() -> Self {
        Self::new(DEFAULT_SEED)
    }
}

#[cfg(test)]
mod tests {
    use super::{xorshift64star_bipolar, PinkNoise as PN, DEFAULT_SEED};
    use crate::math::{fast_cos, fast_sin, TAU};

    #[test]
    fn test_pink_noise_zero_seed_fallback_and_gain_clamping() {
        let mut pn = PN::new(0);
        assert_eq!(pn, PN::default());
        assert_eq!(pn.seed(), DEFAULT_SEED);
        assert_eq!(pn.gain(), 1.0);
        assert_eq!(PN::new(42).seed(), 42);

        pn.set_seed(99);
        assert_eq!(pn.seed(), 99);
        pn.set_seed(0);
        assert_eq!(pn.seed(), DEFAULT_SEED);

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
            pn.set_gain(v);
            assert_eq!(pn.gain().to_bits(), exp.to_bits());
        }
    }

    #[test]
    fn test_pink_noise_seed_determinism_and_bounded_output() {
        let mut a = PN::new(0x1234_5678_9ABC_DEF0);
        let mut b = PN::new(0x1234_5678_9ABC_DEF0);
        let mut c = PN::new(0x0FED_CBA9_8765_4321);
        let mut max_boost = PN::new(0x1234_5678_9ABC_DEF0);
        max_boost.set_gain(2.0);
        let mut muted = PN::new(0x1234_5678_9ABC_DEF0);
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
    fn test_pink_noise_reset_and_block_parity() {
        let mut sample_pn = PN::new(0xCAFE_BABE);
        sample_pn.set_gain(1.35);
        let fresh = sample_pn;
        let mut block_pn = sample_pn;

        let mut expected = [0.0; 256];
        for s in &mut expected {
            *s = sample_pn.next_sample();
        }
        let mut block = [0.0; 256];
        block_pn.fill_block(&mut block);
        assert!(block
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_pn, sample_pn);

        block_pn.reset();
        assert_eq!(block_pn, fresh);
        let mut replayed = [0.0; 256];
        block_pn.fill_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    fn band_energy(src: &mut dyn FnMut() -> f32, bins: [usize; 3]) -> f32 {
        const N: usize = 512;
        const BLOCKS: usize = 16;
        let mut buf = [0.0_f32; N];
        let mut total = 0.0_f32;
        for _ in 0..BLOCKS {
            for s in &mut buf {
                *s = src();
            }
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
    fn test_pink_noise_spectral_tilt_low_over_high_vs_white() {
        let (mut pn_l, mut pn_h) = (PN::new(DEFAULT_SEED), PN::new(DEFAULT_SEED));
        let (mut wl, mut wh) = (DEFAULT_SEED, DEFAULT_SEED);
        let (low_bins, high_bins) = ([2, 3, 4], [32, 48, 64]);
        let pink_low = band_energy(&mut || pn_l.next_sample(), low_bins);
        let pink_high = band_energy(&mut || pn_h.next_sample(), high_bins);
        let white_low = band_energy(&mut || xorshift64star_bipolar(&mut wl), low_bins);
        let white_high = band_energy(&mut || xorshift64star_bipolar(&mut wh), high_bins);
        let (pink_ratio, white_ratio) = (pink_low / pink_high, white_low / white_high);
        assert!(pink_low > pink_high * 8.0 && pink_ratio > white_ratio * 4.0);
    }

    #[test]
    fn output_stays_finite_and_bounded() {
        let mut pn = super::PinkNoise::new(77);
        for _ in 0..256 {
            let s = pn.next_sample();
            assert!(s.is_finite() && (-1.5..=1.5).contains(&s));
        }
    }
}
