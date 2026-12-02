//! Zero-allocation no_std analog-style sub-octave frequency divider.

use crate::math::{abs_f32, clamp_f32, fast_exp2, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SUB1_LEVEL: f32 = 0.5;
const DEFAULT_SUB2_LEVEL: f32 = 0.25;
const DEFAULT_DRY_LEVEL: f32 = 1.0;
const ENV_ATTACK_MS: f32 = 2.0;
const ENV_RELEASE_MS: f32 = 40.0;
const SMOOTH_CUTOFF_HZ: f32 = 1_000.0;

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
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let decay = -core::f32::consts::LOG2_E / ((time_ms * 0.001) * sample_rate_hz);
    clamp_f32(fast_exp2(decay), 0.0, 0.999_999_9)
}

#[inline]
fn smooth_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let decay = -core::f32::consts::LOG2_E * TAU * cutoff_hz / sample_rate_hz;
    clamp_f32(fast_exp2(decay), 0.0, 0.999_999_9)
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
fn one_pole(state: f32, target: f32, coeff: f32) -> f32 {
    let next = coeff * state + (1.0 - coeff) * target;
    if !next.is_finite() {
        target
    } else if target == 0.0 && abs_f32(next) < 1e-6 {
        0.0
    } else {
        next
    }
}

/// Zero-allocation analog-style `-1`/`-2` octave flip-flop frequency divider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubOctave {
    sample_rate_hz: f32,
    sub1_level: f32,
    sub2_level: f32,
    dry_level: f32,
    prev_input: f32,
    sub1_high: bool,
    sub2_high: bool,
    env: f32,
    sub1_lp: f32,
    sub2_lp: f32,
    attack_coeff: f32,
    release_coeff: f32,
    smooth_coeff: f32,
}

impl SubOctave {
    /// Creates a sub-octave divider with defaults (`0.5` sub1, `0.25` sub2, `1.0` dry).
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            sub1_level: DEFAULT_SUB1_LEVEL,
            sub2_level: DEFAULT_SUB2_LEVEL,
            dry_level: DEFAULT_DRY_LEVEL,
            prev_input: 0.0,
            sub1_high: false,
            sub2_high: false,
            env: 0.0,
            sub1_lp: 0.0,
            sub2_lp: 0.0,
            attack_coeff: time_coeff(ENV_ATTACK_MS, sr),
            release_coeff: time_coeff(ENV_RELEASE_MS, sr),
            smooth_coeff: smooth_coeff(SMOOTH_CUTOFF_HZ, sr),
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the `-1` octave sub-oscillator mix level in `0.0..=1.0`.
    pub fn sub1_level(&self) -> f32 {
        self.sub1_level
    }

    /// Returns the `-2` octave sub-oscillator mix level in `0.0..=1.0`.
    pub fn sub2_level(&self) -> f32 {
        self.sub2_level
    }

    /// Returns the dry input mix level in `0.0..=1.0`.
    pub fn dry_level(&self) -> f32 {
        self.dry_level
    }

    /// Resets divider flip-flops, envelope, and smoothing filter state.
    pub fn reset(&mut self) {
        self.prev_input = 0.0;
        self.sub1_high = false;
        self.sub2_high = false;
        self.env = 0.0;
        self.sub1_lp = 0.0;
        self.sub2_lp = 0.0;
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.attack_coeff = time_coeff(ENV_ATTACK_MS, self.sample_rate_hz);
        self.release_coeff = time_coeff(ENV_RELEASE_MS, self.sample_rate_hz);
        self.smooth_coeff = smooth_coeff(SMOOTH_CUTOFF_HZ, self.sample_rate_hz);
    }

    /// Sets `-1` octave mix level clamped to `0.0..=1.0`, defaulting to `0.5` on `NaN`.
    pub fn set_sub1_level(&mut self, sub1_level: f32) {
        self.sub1_level = sanitize_param(sub1_level, 0.0, 1.0, DEFAULT_SUB1_LEVEL);
    }

    /// Sets `-2` octave mix level clamped to `0.0..=1.0`, defaulting to `0.25` on `NaN`.
    pub fn set_sub2_level(&mut self, sub2_level: f32) {
        self.sub2_level = sanitize_param(sub2_level, 0.0, 1.0, DEFAULT_SUB2_LEVEL);
    }

    /// Sets dry mix level clamped to `0.0..=1.0`, defaulting to `1.0` on `NaN`.
    pub fn set_dry_level(&mut self, dry_level: f32) {
        self.dry_level = sanitize_param(dry_level, 0.0, 1.0, DEFAULT_DRY_LEVEL);
    }

    /// Processes a single mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        if self.prev_input <= 0.0 && x > 0.0 {
            self.sub1_high = !self.sub1_high;
            if self.sub1_high {
                self.sub2_high = !self.sub2_high;
            }
        }
        self.prev_input = x;

        let rect = abs_f32(x);
        let env_coeff = if rect > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = one_pole(self.env, rect, env_coeff);

        let sub1_target = if self.sub1_high { self.env } else { -self.env };
        let sub2_target = if self.sub2_high { self.env } else { -self.env };
        self.sub1_lp = one_pole(self.sub1_lp, sub1_target, self.smooth_coeff);
        self.sub2_lp = one_pole(self.sub2_lp, sub2_target, self.smooth_coeff);

        let mixed =
            x * self.dry_level + self.sub1_lp * self.sub1_level + self.sub2_lp * self.sub2_level;
        sanitize_sample(mixed)
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for SubOctave {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::SubOctave as SO;
    use crate::math::{abs_f32, fast_cos, fast_sin, TAU};

    type Spec = (fn(&mut SO, f32), fn(&SO) -> f32, [f32; 4]);

    #[test]
    fn test_sub_octave_parameter_clamping_and_non_finite() {
        let mut s = SO::default();
        assert_eq!(s, SO::new(44_100.0));
        assert_eq!(s.sample_rate_hz(), 44_100.0);
        assert_eq!(
            (s.sub1_level(), s.sub2_level(), s.dry_level()),
            (0.5, 0.25, 1.0)
        );
        for (sr, exp) in [(f32::NAN, 44_100.0), (0.0, 1.0), (5e5, 384_000.0)] {
            assert_eq!(SO::new(sr).sample_rate_hz(), exp);
        }
        let specs: [Spec; 4] = [
            (
                SO::set_sample_rate_hz,
                SO::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (SO::set_sub1_level, SO::sub1_level, [0.0, 1.0, 0.5, 0.7]),
            (SO::set_sub2_level, SO::sub2_level, [0.0, 1.0, 0.25, 0.4]),
            (SO::set_dry_level, SO::dry_level, [0.0, 1.0, 1.0, 0.35]),
        ];
        for (set, get, [lo, hi, def, mid]) in specs {
            for (v, exp) in [
                (lo - 10.0, lo),
                (f32::NEG_INFINITY, lo),
                (hi + 10.0, hi),
                (f32::INFINITY, hi),
                (f32::NAN, def),
                (-0.0, if lo <= 0.0 { 0.0 } else { lo }),
                (mid, mid),
            ] {
                set(&mut s, v);
                assert_eq!(get(&s).to_bits(), exp.to_bits());
            }
        }
    }

    fn tone_mag_sq(buf: &[f32], freq_hz: f32, sr: f32) -> f32 {
        let (mut re, mut im) = (0.0_f32, 0.0_f32);
        for (i, &x) in buf.iter().enumerate() {
            let w = TAU * freq_hz * (i as f32) / sr;
            re += x * fast_cos(w);
            im += x * fast_sin(w);
        }
        re * re + im * im
    }

    fn rising_crossings(buf: &[f32]) -> usize {
        buf.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }

    #[test]
    fn test_sub_octave_frequency_division_and_envelope() {
        let render = |sub1: f32, sub2: f32, amp: f32| {
            let mut so = SO::new(44_100.0);
            so.set_dry_level(0.0);
            so.set_sub1_level(sub1);
            so.set_sub2_level(sub2);
            let mut out = [0.0_f32; 2200];
            for (i, sample) in out.iter_mut().enumerate() {
                *sample = so.process_sample(amp * fast_sin(TAU * 441.0 * (i as f32) / 44_100.0));
            }
            out
        };
        let sub1 = render(1.0, 0.0, 1.0);
        let sub2 = render(0.0, 1.0, 1.0);
        let quarter = render(1.0, 0.0, 0.25);
        let (s1, s2) = (&sub1[1000..], &sub2[1000..]);
        assert_eq!((rising_crossings(s1), rising_crossings(s2)), (6, 3));
        assert!(tone_mag_sq(s1, 220.5, 44_100.0) > tone_mag_sq(s1, 441.0, 44_100.0) * 64.0);
        assert!(tone_mag_sq(s1, 220.5, 44_100.0) > tone_mag_sq(s1, 110.25, 44_100.0) * 64.0);
        assert!(tone_mag_sq(s2, 110.25, 44_100.0) > tone_mag_sq(s2, 220.5, 44_100.0) * 64.0);
        assert!(tone_mag_sq(s2, 110.25, 44_100.0) > tone_mag_sq(s2, 441.0, 44_100.0) * 64.0);
        for (a, b) in sub1[1000..].iter().zip(quarter[1000..].iter()) {
            assert!(abs_f32(b - 0.25 * a) < 1e-5);
        }
    }

    #[test]
    fn test_sub_octave_dry_sub_mixing_and_silence() {
        let mut dry = SO::new(44_100.0);
        dry.set_sub1_level(0.0);
        dry.set_sub2_level(0.0);
        let mut s1 = SO::new(44_100.0);
        s1.set_dry_level(0.0);
        s1.set_sub1_level(1.0);
        s1.set_sub2_level(0.0);
        let mut s2 = SO::new(44_100.0);
        s2.set_dry_level(0.0);
        s2.set_sub1_level(0.0);
        s2.set_sub2_level(1.0);
        let mut mix = SO::new(44_100.0);
        mix.set_dry_level(0.8);
        mix.set_sub1_level(0.5);
        mix.set_sub2_level(0.25);
        let mut muted = SO::new(44_100.0);
        muted.set_dry_level(0.0);
        muted.set_sub1_level(0.0);
        muted.set_sub2_level(0.0);
        for i in 0..512 {
            let x = 0.7 * fast_sin(TAU * 441.0 * (i as f32) / 44_100.0);
            let (yd, y1, y2, ym) = (
                dry.process_sample(x),
                s1.process_sample(x),
                s2.process_sample(x),
                mix.process_sample(x),
            );
            assert!(abs_f32(yd - x) < 1e-6);
            assert!(abs_f32(ym - (0.8 * yd + 0.5 * y1 + 0.25 * y2)) < 1e-5);
            assert_eq!(muted.process_sample(x).to_bits(), 0);
        }

        let mut z = SO::default();
        for bad in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(z.process_sample(bad).to_bits(), 0);
        }
        assert_eq!(z, SO::default());
        assert!(z.process_sample(f32::MAX).is_finite());
        assert!(z.process_sample(-f32::MAX).is_finite());
    }

    #[test]
    fn test_sub_octave_reset_and_block_parity() {
        let mut sample_so = SO::new(48_000.0);
        sample_so.set_sub1_level(0.6);
        sample_so.set_sub2_level(0.35);
        sample_so.set_dry_level(0.75);
        let fresh = sample_so;
        let mut block_so = sample_so;

        let mut block = [0.0_f32; 256];
        for (i, s) in block.iter_mut().enumerate() {
            *s = 0.65 * fast_sin(TAU * 320.0 * (i as f32) / 48_000.0);
        }
        block[100] = f32::NAN;
        block[101] = f32::INFINITY;
        let mut expected = block;
        for s in &mut expected {
            *s = sample_so.process_sample(*s);
        }
        let mut replayed = block;
        block_so.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_so, sample_so);

        block_so.reset();
        assert_eq!(block_so, fresh);
        block_so.process_block(&mut []);
        assert_eq!(block_so, fresh);
        block_so.process_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }
}
