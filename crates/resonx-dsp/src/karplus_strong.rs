//! Zero-allocation no_std Karplus-Strong plucked-string synthesizer voice.

use crate::math::{abs_f32, clamp_f32};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_DECAY: f32 = 0.992;
const MIN_DECAY: f32 = 0.90;
const MAX_DECAY: f32 = 0.999;
const DEFAULT_DAMPING: f32 = 0.3;
const MIN_DAMPING: f32 = 0.0;
const MAX_DAMPING: f32 = 1.0;
const DEFAULT_FREQ_HZ: f32 = 440.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 5_000.0;
const DEFAULT_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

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
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && abs_f32(sample) >= 1e-30 {
        sample
    } else {
        0.0
    }
}

#[inline]
fn read_interpolated<const N: usize>(buf: &[f32; N], write_idx: usize, delay: f32) -> f32 {
    let off0 = (delay as usize).min(N - 1);
    let frac = clamp_f32(delay - (off0 as f32), 0.0, 1.0);
    let s0 = buf[(write_idx + N - off0) % N];
    let s1 = buf[(write_idx + N - (off0 + 1).min(N - 1)) % N];
    s0 + (s1 - s0) * frac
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

#[inline]
fn max_delay<const N: usize>() -> f32 {
    N.saturating_sub(1).max(1) as f32
}

#[inline]
fn compute_delay<const N: usize>(sample_rate_hz: f32, freq_hz: f32) -> f32 {
    clamp_f32(sample_rate_hz / freq_hz, 1.0, max_delay::<N>())
}

/// Fixed-capacity zero-allocation Karplus-Strong plucked-string voice.
#[derive(Debug, Clone, PartialEq)]
pub struct KarplusStrong<const N: usize> {
    buffer: [f32; N],
    write_idx: usize,
    sample_rate_hz: f32,
    decay: f32,
    damping: f32,
    freq_hz: f32,
    delay_samples: f32,
    prev_delayed: f32,
    rng_state: u64,
    burst_remaining: usize,
    burst_velocity: f32,
}

impl<const N: usize> KarplusStrong<N> {
    /// Creates a Karplus-Strong voice with `0.992` decay and `0.3` damping.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            buffer: [0.0; N],
            write_idx: 0,
            sample_rate_hz: sr,
            decay: DEFAULT_DECAY,
            damping: DEFAULT_DAMPING,
            freq_hz: DEFAULT_FREQ_HZ,
            delay_samples: compute_delay::<N>(sr, DEFAULT_FREQ_HZ),
            prev_delayed: 0.0,
            rng_state: DEFAULT_SEED,
            burst_remaining: 0,
            burst_velocity: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the loop decay factor in `0.90..=0.999`.
    pub fn decay(&self) -> f32 {
        self.decay
    }

    /// Returns the low-pass damping factor in `0.0..=1.0`.
    pub fn damping(&self) -> f32 {
        self.damping
    }

    /// Returns the active trigger frequency in Hertz (`20.0..=5000.0`).
    pub fn freq_hz(&self) -> f32 {
        self.freq_hz
    }

    /// Returns the active delay line length in samples (`1.0..=(N - 1).max(1)`).
    pub fn delay_samples(&self) -> f32 {
        self.delay_samples
    }

    /// Clears delay, damping, and excitation state without altering parameters.
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.freq_hz = DEFAULT_FREQ_HZ;
        self.delay_samples = compute_delay::<N>(self.sample_rate_hz, DEFAULT_FREQ_HZ);
        self.prev_delayed = 0.0;
        self.rng_state = DEFAULT_SEED;
        self.burst_remaining = 0;
        self.burst_velocity = 0.0;
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.delay_samples = compute_delay::<N>(self.sample_rate_hz, self.freq_hz);
    }

    /// Sets loop decay factor clamped to `0.90..=0.999`, defaulting on `NaN`.
    pub fn set_decay(&mut self, decay: f32) {
        self.decay = sanitize_param(decay, MIN_DECAY, MAX_DECAY, DEFAULT_DECAY);
    }

    /// Sets low-pass damping factor clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_damping(&mut self, damping: f32) {
        self.damping = sanitize_param(damping, MIN_DAMPING, MAX_DAMPING, DEFAULT_DAMPING);
    }

    /// Plucks the string at `freq_hz` (`20.0..=5000.0`) with `velocity` (`0.0..=1.0`).
    pub fn trigger(&mut self, freq_hz: f32, velocity: f32) {
        let freq = sanitize_param(freq_hz, MIN_FREQ_HZ, MAX_FREQ_HZ, DEFAULT_FREQ_HZ);
        let vel = sanitize_param(velocity, 0.0, 1.0, 0.0);
        self.freq_hz = freq;
        self.delay_samples = compute_delay::<N>(self.sample_rate_hz, freq);
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.prev_delayed = 0.0;
        self.burst_velocity = vel;
        self.burst_remaining = if N == 0 || vel == 0.0 {
            0
        } else {
            (self.delay_samples as usize).clamp(1, N)
        };
    }

    /// Synthesizes one mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self) -> f32 {
        if N == 0 {
            return 0.0;
        }
        let delayed = if N == 1 {
            self.buffer[0]
        } else {
            read_interpolated(&self.buffer, self.write_idx, self.delay_samples)
        };
        let half_damp = 0.5 * self.damping;
        let filtered = delayed * (1.0 - half_damp) + self.prev_delayed * half_damp;
        self.prev_delayed = delayed;
        let excitation = if self.burst_remaining > 0 {
            self.burst_remaining -= 1;
            xorshift64star_bipolar(&mut self.rng_state) * self.burst_velocity
        } else {
            0.0
        };
        let next = sanitize_sample(excitation + filtered * self.decay);
        self.buffer[self.write_idx] = next;
        self.write_idx = (self.write_idx + 1) % N;
        next
    }

    /// Synthesizes a mono audio block in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample();
        }
    }
}

impl<const N: usize> Default for KarplusStrong<N> {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::KarplusStrong as KS;
    use crate::math::abs_f32;

    fn check(ks: &mut KS<64>, set: fn(&mut KS<64>, f32), get: fn(&KS<64>) -> f32, r: [f32; 4]) {
        let [lo, hi, def, mid] = r;
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
            (-0.0, if lo <= 0.0 { 0.0 } else { lo }),
            (mid, mid),
        ] {
            set(ks, v);
            assert_eq!(get(ks).to_bits(), exp.to_bits());
        }
    }

    #[test]
    fn test_karplus_strong_parameter_clamping_and_non_finite() {
        let mut ks = KS::<64>::default();
        assert_eq!(ks, KS::<64>::new(44_100.0));
        assert_eq!(
            (ks.sample_rate_hz(), ks.decay(), ks.damping()),
            (44_100.0, 0.992, 0.3)
        );
        for (sr, exp) in [(f32::NAN, 44_100.0), (0.0, 1.0), (5e5, 384_000.0)] {
            assert_eq!(KS::<64>::new(sr).sample_rate_hz(), exp);
        }
        check(
            &mut ks,
            KS::set_sample_rate_hz,
            KS::sample_rate_hz,
            [1.0, 384_000.0, 44_100.0, 48_000.0],
        );
        check(
            &mut ks,
            KS::set_decay,
            KS::decay,
            [0.90, 0.999, 0.992, 0.96],
        );
        check(&mut ks, KS::set_damping, KS::damping, [0.0, 1.0, 0.3, 0.65]);
    }

    #[test]
    fn test_karplus_strong_silence_boundaries_and_trigger_clamping() {
        let mut ks = KS::<256>::default();
        for _ in 0..32 {
            assert_eq!(ks.process_sample().to_bits(), 0);
        }
        let mut silent = [1.0; 16];
        ks.process_block(&mut silent);
        assert!(silent.iter().all(|s| s.to_bits() == 0));

        for (freq, exp) in [
            (5.0, 20.0),
            (f32::NEG_INFINITY, 20.0),
            (12_000.0, 5_000.0),
            (f32::INFINITY, 5_000.0),
            (f32::NAN, 440.0),
        ] {
            let mut tuned = KS::<4096>::new(44_100.0);
            tuned.trigger(freq, 0.5);
            assert_eq!(tuned.freq_hz(), exp);
            assert!(abs_f32(tuned.delay_samples() - 44_100.0 / exp) < 1e-4);
        }

        let mut zero = KS::<0>::default();
        zero.trigger(440.0, 1.0);
        assert_eq!(zero.process_sample().to_bits(), 0);
        let mut one = KS::<1>::default();
        one.trigger(440.0, 1.0);
        assert!(one.process_sample().is_finite() && one.process_sample().is_finite());
    }

    fn mean_sq(samples: &[f32]) -> f32 {
        samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32
    }

    #[test]
    fn test_karplus_strong_velocity_amplitude_scaling() {
        for bad_vel in [0.0, -0.5, f32::NEG_INFINITY, f32::NAN] {
            let mut silent = KS::<1024>::new(44_100.0);
            silent.trigger(440.0, bad_vel);
            let mut out = [0.0; 256];
            silent.process_block(&mut out);
            assert!(out.iter().all(|s| s.to_bits() == 0));
        }
        let mut full = KS::<1024>::new(44_100.0);
        let mut half = KS::<1024>::new(44_100.0);
        let mut quarter = KS::<1024>::new(44_100.0);
        let mut clamped = KS::<1024>::new(44_100.0);
        full.trigger(440.0, 1.0);
        half.trigger(440.0, 0.5);
        quarter.trigger(440.0, 0.25);
        clamped.trigger(440.0, f32::INFINITY);
        let (mut f_buf, mut h_buf, mut q_buf, mut c_buf) =
            ([0.0; 512], [0.0; 512], [0.0; 512], [0.0; 512]);
        full.process_block(&mut f_buf);
        half.process_block(&mut h_buf);
        quarter.process_block(&mut q_buf);
        clamped.process_block(&mut c_buf);
        assert!(mean_sq(&f_buf) > 0.01);
        for i in 0..512 {
            assert_eq!(c_buf[i].to_bits(), f_buf[i].to_bits());
            assert!(abs_f32(h_buf[i] - 0.5 * f_buf[i]) < 1e-6);
            assert!(abs_f32(q_buf[i] - 0.25 * f_buf[i]) < 1e-6);
        }
    }

    fn norm_autocorr(buf: &[f32], lag: usize) -> f32 {
        let len = buf.len() - lag;
        let (mut num, mut e1, mut e2) = (0.0_f32, 0.0_f32, 0.0_f32);
        for i in 0..len {
            num += buf[i] * buf[i + lag];
            e1 += buf[i] * buf[i];
            e2 += buf[i + lag] * buf[i + lag];
        }
        if num <= 0.0 {
            0.0
        } else {
            (num * num) / (e1 * e2 + 1e-12)
        }
    }

    #[test]
    fn test_karplus_strong_pitch_delay_period() {
        let mut undamped = KS::<1024>::new(44_100.0);
        undamped.set_damping(0.0);
        undamped.trigger(441.0, 1.0);
        let mut exact = [0.0; 400];
        undamped.process_block(&mut exact);
        for i in 0..300 {
            assert!(abs_f32(exact[i + 100] - exact[i] * 0.992) < 1e-6);
        }

        for (freq, period, bad_lags) in [(441.0, 100, [95, 105]), (220.5, 200, [100, 205])] {
            let mut ks = KS::<1024>::new(44_100.0);
            ks.trigger(freq, 1.0);
            let mut buf = [0.0; 1200];
            ks.process_block(&mut buf);
            let peak = norm_autocorr(&buf[300..], period);
            assert!(peak > 0.95, "freq {freq}: peak corr {peak}");
            for bad in bad_lags {
                assert!(peak > norm_autocorr(&buf[300..], bad) + 0.2);
            }
        }
    }

    #[test]
    fn test_karplus_strong_decay_tail_and_damping_attenuation() {
        let render = |decay: f32, damping: f32| {
            let mut ks = KS::<1024>::new(44_100.0);
            ks.set_decay(decay);
            ks.set_damping(damping);
            ks.trigger(441.0, 1.0);
            let mut out = [0.0; 4400];
            ks.process_block(&mut out);
            assert!(out
                .iter()
                .all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
            out
        };
        let long_tail = render(0.999, 0.0);
        let short_tail = render(0.90, 0.0);
        assert!(mean_sq(&long_tail[..200]) > mean_sq(&long_tail[2000..2200]));
        assert!(mean_sq(&long_tail[2000..2200]) > mean_sq(&long_tail[4000..4200]));
        assert!(mean_sq(&short_tail[..200]) > mean_sq(&short_tail[2000..2200]));
        assert!(mean_sq(&long_tail[4000..]) > mean_sq(&short_tail[4000..]) * 100.0);

        let bright = render(0.992, 0.0);
        let damped = render(0.992, 1.0);
        assert!(mean_sq(&damped[1800..2400]) < mean_sq(&bright[1800..2400]) * 0.5);
    }

    #[test]
    fn test_karplus_strong_reset_and_block_parity() {
        let mut ks = KS::<1024>::new(48_000.0);
        ks.set_decay(0.985);
        ks.set_damping(0.4);
        let fresh = ks.clone();

        ks.trigger(330.0, 0.85);
        let mut block_ks = ks.clone();
        let mut expected = [0.0; 256];
        for s in &mut expected {
            *s = ks.process_sample();
        }
        let mut block = [0.0; 256];
        block_ks.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_ks, ks);

        ks.reset();
        assert_eq!(ks, fresh);
        for _ in 0..32 {
            assert_eq!(ks.process_sample().to_bits(), 0);
        }
        ks.trigger(330.0, 0.85);
        let mut replayed = [0.0; 256];
        ks.process_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));

        let mut zero_buf = [0.5, f32::NAN];
        KS::<0>::default().process_block(&mut zero_buf);
        assert!(zero_buf.iter().all(|s| s.to_bits() == 0));
    }

    #[test]
    fn pluck_decays_to_silence_over_time() {
        let mut ks = KS::<256>::new(48_000.0);
        ks.trigger(220.0, 1.0);
        let mut peak_late = 0.0_f32;
        for i in 0..4000 {
            let s = ks.process_sample();
            if i > 3500 {
                peak_late = peak_late.max(s.abs());
            }
        }
        assert!(peak_late < 0.5);
    }
}
