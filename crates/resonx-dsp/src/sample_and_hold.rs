//! Zero-allocation no_std stepped sample-and-hold modulator.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 4.0;
const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn sanitize_seed(seed: u64) -> u64 {
    if seed == 0 {
        DEFAULT_SEED
    } else {
        seed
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

/// Zero-allocation deterministic stepped sample-and-hold modulator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleAndHold {
    sample_rate_hz: f32,
    rate_hz: f32,
    seed: u64,
    rng_state: u64,
    samples_until_step: f32,
    value: f32,
}

impl SampleAndHold {
    /// Creates a sample-and-hold modulator (`4.0` Hz default rate) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32, seed: u64) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        let seed = sanitize_seed(seed);
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            seed,
            rng_state: seed,
            samples_until_step: 0.0,
            value: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the stepped modulation rate in Hertz (`0.1..=100.0`).
    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    /// Returns the active non-zero PRNG seed.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Returns the currently held stepped output value in `[-1.0, 1.0]`.
    pub fn value(&self) -> f32 {
        self.value
    }

    #[inline]
    fn period_samples(&self) -> f32 {
        self.sample_rate_hz / self.rate_hz
    }

    #[inline]
    fn clamp_countdown(&mut self) {
        let period = self.period_samples();
        let max_remaining = if period > 1.0 { period - 1.0 } else { 0.0 };
        if self.samples_until_step > max_remaining {
            self.samples_until_step = max_remaining;
        }
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        self.clamp_countdown();
    }

    /// Sets stepped modulation rate in Hertz clamped to `0.1..=100.0`, defaulting on `NaN`.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        self.rate_hz = sanitize_param(rate_hz, 0.1, 100.0, DEFAULT_RATE_HZ);
        self.clamp_countdown();
    }

    /// Sets the PRNG seed (substituting default on `0`) and aligns internal RNG state.
    pub fn set_seed(&mut self, seed: u64) {
        self.seed = sanitize_seed(seed);
        self.rng_state = self.seed;
    }

    /// Resets RNG state, step countdown, and held value without altering parameters.
    pub fn reset(&mut self) {
        self.rng_state = self.seed;
        self.samples_until_step = 0.0;
        self.value = 0.0;
    }

    /// Advances the stepped clock by one sample and returns the held value in `[-1.0, 1.0]`.
    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.samples_until_step <= 0.0 {
            self.value = xorshift64star_bipolar(&mut self.rng_state);
            let period = self.period_samples();
            if period <= 1.0 {
                self.samples_until_step = 0.0;
                return self.value;
            }
            self.samples_until_step += period;
        }
        self.samples_until_step -= 1.0;
        self.value
    }

    /// Fills a modulation buffer with stepped sample-and-hold values without allocating.
    pub fn fill_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.next_sample();
        }
    }
}

impl Default for SampleAndHold {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ, DEFAULT_SEED)
    }
}

#[cfg(test)]
mod tests {
    use super::{SampleAndHold as SH, DEFAULT_SEED};

    fn check(
        sh: &mut SH,
        set: fn(&mut SH, f32),
        get: fn(&SH) -> f32,
        (lo, hi, def): (f32, f32, f32),
    ) {
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
        ] {
            set(sh, v);
            assert_eq!(get(sh), exp);
        }
    }

    #[test]
    fn test_sample_and_hold_parameter_clamping_and_seed_fallback() {
        let mut sh = SH::new(f32::NAN, 0);
        assert_eq!(sh, SH::default());
        assert_eq!(sh.sample_rate_hz(), 44_100.0);
        assert_eq!(sh.rate_hz(), 4.0);
        assert_eq!(sh.seed(), DEFAULT_SEED);
        assert_eq!(sh.value().to_bits(), 0);
        assert_eq!(SH::new(0.0, 7).sample_rate_hz(), 1.0);
        assert_eq!(SH::new(500_000.0, 7).sample_rate_hz(), 384_000.0);
        assert_eq!(SH::new(48_000.0, 7).seed(), 7);
        check(
            &mut sh,
            SH::set_sample_rate_hz,
            SH::sample_rate_hz,
            (1.0, 384_000.0, 44_100.0),
        );
        check(&mut sh, SH::set_rate_hz, SH::rate_hz, (0.1, 100.0, 4.0));
        sh.set_seed(99);
        assert_eq!(sh.seed(), 99);
        sh.set_seed(0);
        assert_eq!(sh.seed(), DEFAULT_SEED);
    }

    #[test]
    fn test_sample_and_hold_stepped_duration_and_rate_updates() {
        let mut sh = SH::new(1_000.0, 1_337);
        sh.set_rate_hz(100.0);
        let mut buf = [0.0; 30];
        sh.fill_block(&mut buf);
        for step in 0..3 {
            let chunk = &buf[step * 10..(step + 1) * 10];
            assert!(chunk.iter().all(|&x| x == chunk[0]));
        }
        assert_ne!(buf[0], buf[10]);
        assert_ne!(buf[10], buf[20]);

        let mut slow = SH::new(1_000.0, 42);
        slow.set_rate_hz(0.1);
        let initial = slow.next_sample();
        slow.set_rate_hz(100.0);
        assert!((0..10).any(|_| slow.next_sample() != initial));

        let mut sub = SH::new(1.0, 42);
        sub.set_rate_hz(100.0);
        assert_ne!(sub.next_sample(), sub.next_sample());
        sub.set_sample_rate_hz(1_000.0);
        let held = sub.next_sample();
        for _ in 0..9 {
            assert_eq!(sub.next_sample(), held);
        }
    }

    #[test]
    fn test_sample_and_hold_seed_determinism_and_bipolar_range() {
        let mut a = SH::new(1_000.0, 0x1234_5678_9ABC_DEF0);
        let mut b = SH::new(1_000.0, 0x1234_5678_9ABC_DEF0);
        let mut c = SH::new(1_000.0, 0x0FED_CBA9_8765_4321);
        a.set_rate_hz(100.0);
        b.set_rate_hz(100.0);
        c.set_rate_hz(100.0);

        let (mut seen_pos, mut seen_neg, mut seen_diff) = (false, false, false);
        for _ in 0..5_000 {
            let va = a.next_sample();
            let vb = b.next_sample();
            let vc = c.next_sample();
            assert_eq!(va, vb);
            assert!(va.is_finite() && (-1.0..=1.0).contains(&va));
            assert!(vc.is_finite() && (-1.0..=1.0).contains(&vc));
            seen_pos |= va > 0.0;
            seen_neg |= va < 0.0;
            seen_diff |= va != vc;
        }
        assert!(seen_pos && seen_neg && seen_diff);
    }

    #[test]
    fn test_sample_and_hold_reset_and_block_parity() {
        let mut sample_sh = SH::new(1_000.0, 0xCAFE_BABE);
        sample_sh.set_rate_hz(75.0);
        let fresh = sample_sh;
        let mut block_sh = sample_sh;

        let mut expected = [0.0; 128];
        for s in &mut expected {
            *s = sample_sh.next_sample();
        }
        let mut block = [0.0; 128];
        block_sh.fill_block(&mut block);
        assert_eq!(block, expected);
        assert_eq!(block_sh.value(), sample_sh.value());

        block_sh.reset();
        assert_eq!(block_sh, fresh);
        assert_eq!(block_sh.value().to_bits(), 0);
        let mut replayed = [0.0; 128];
        block_sh.fill_block(&mut replayed);
        assert_eq!(replayed, expected);
    }
}
