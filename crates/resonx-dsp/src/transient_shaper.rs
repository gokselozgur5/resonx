//! Zero-allocation no_std dual-envelope transient shaper.

use crate::envelope_follower::EnvelopeFollower;
use crate::math::{abs_f32, clamp_f32, db_to_linear};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const FAST_ATTACK_MS: f32 = 0.5;
const FAST_RELEASE_MS: f32 = 10.0;
const SLOW_ATTACK_MS: f32 = 12.0;
const SLOW_RELEASE_MS: f32 = 200.0;
const MAX_GAIN_DB: f32 = 15.0;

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

/// Zero-allocation dual-envelope transient shaper with attack and sustain controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaper {
    sample_rate_hz: f32,
    attack: f32,
    sustain: f32,
    fast_env: EnvelopeFollower,
    slow_env: EnvelopeFollower,
}

#[inline]
fn make_follower(sample_rate_hz: f32, attack_ms: f32, release_ms: f32) -> EnvelopeFollower {
    let mut env = EnvelopeFollower::new(sample_rate_hz);
    env.set_attack_ms(attack_ms);
    env.set_release_ms(release_ms);
    env
}

impl TransientShaper {
    /// Creates a transient shaper with neutral `(0.0, 0.0)` shaping at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            attack: 0.0,
            sustain: 0.0,
            fast_env: make_follower(sr, FAST_ATTACK_MS, FAST_RELEASE_MS),
            slow_env: make_follower(sr, SLOW_ATTACK_MS, SLOW_RELEASE_MS),
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the attack shaping amount in `-1.0..=1.0`.
    pub fn attack(&self) -> f32 {
        self.attack
    }

    /// Returns the sustain shaping amount in `-1.0..=1.0`.
    pub fn sustain(&self) -> f32 {
        self.sustain
    }

    /// Resets both fast and slow envelope states without altering parameters.
    pub fn reset(&mut self) {
        self.fast_env.reset();
        self.slow_env.reset();
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.fast_env.set_sample_rate_hz(self.sample_rate_hz);
        self.slow_env.set_sample_rate_hz(self.sample_rate_hz);
    }

    /// Sets attack shaping amount clamped to `-1.0..=1.0`, defaulting to `0.0` on `NaN`.
    pub fn set_attack(&mut self, attack: f32) {
        self.attack = sanitize_param(attack, -1.0, 1.0, 0.0);
    }

    /// Sets sustain shaping amount clamped to `-1.0..=1.0`, defaulting to `0.0` on `NaN`.
    pub fn set_sustain(&mut self, sustain: f32) {
        self.sustain = sanitize_param(sustain, -1.0, 1.0, 0.0);
    }

    /// Processes a single mono audio sample without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let fast = self.fast_env.process_sample(x);
        let slow = self.slow_env.process_sample(fast);
        if x == 0.0 || (self.attack == 0.0 && self.sustain == 0.0) {
            return x;
        }
        let half_sum = 0.5 * fast + 0.5 * slow + 1e-6;
        let norm_diff = clamp_f32((0.5 * (fast - slow)) / half_sum, -1.0, 1.0);
        let mod_amount = if norm_diff >= 0.0 {
            self.attack * norm_diff
        } else {
            self.sustain * (-norm_diff)
        };
        let out = if mod_amount == 0.0 {
            x
        } else {
            x * db_to_linear(mod_amount * MAX_GAIN_DB)
        };
        clamp_f32(out, -f32::MAX, f32::MAX)
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for TransientShaper {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::TransientShaper as TS;
    use crate::math::{abs_f32, fast_sin, TAU};

    type Spec = (fn(&mut TS, f32), fn(&TS) -> f32, [f32; 4]);

    #[test]
    fn test_transient_shaper_parameter_clamping_and_non_finite() {
        let mut ts = TS::default();
        assert_eq!(ts, TS::new(44_100.0));
        assert_eq!(
            (ts.sample_rate_hz(), ts.attack(), ts.sustain()),
            (44_100.0, 0.0, 0.0)
        );
        for (sr, exp) in [(f32::NAN, 44_100.0), (0.0, 1.0), (5e5, 384_000.0)] {
            assert_eq!(TS::new(sr).sample_rate_hz(), exp);
        }
        let specs: [Spec; 3] = [
            (
                TS::set_sample_rate_hz,
                TS::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (TS::set_attack, TS::attack, [-1.0, 1.0, 0.0, 0.65]),
            (TS::set_sustain, TS::sustain, [-1.0, 1.0, 0.0, -0.45]),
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
                set(&mut ts, v);
                assert_eq!(get(&ts).to_bits(), exp.to_bits());
            }
        }
    }

    fn render_burst(attack: f32, sustain: f32) -> [f32; 2_880] {
        let mut ts = TS::new(48_000.0);
        ts.set_attack(attack);
        ts.set_sustain(sustain);
        let mut out = [0.0_f32; 2_880];
        for (i, sample) in out.iter_mut().enumerate() {
            let amp = if i < 480 { 0.5 } else { 0.12 };
            let x = amp * fast_sin(TAU * 220.0 * (i as f32) / 48_000.0);
            *sample = ts.process_sample(x);
        }
        out
    }

    fn energy(slice: &[f32]) -> f32 {
        slice.iter().map(|&s| s * s).sum()
    }

    #[test]
    fn test_transient_shaper_unity_passthrough() {
        let dry = render_burst(0.0, 0.0);
        for (i, &got) in dry.iter().enumerate() {
            let amp = if i < 480 { 0.5 } else { 0.12 };
            let expected = amp * fast_sin(TAU * 220.0 * (i as f32) / 48_000.0);
            assert_eq!(got.to_bits(), expected.to_bits());
        }
        assert!(energy(&dry[..480]) > 10.0);
    }

    #[test]
    fn test_transient_shaper_attack_boost_and_cut() {
        let dry = render_burst(0.0, 0.0);
        let boost = render_burst(1.0, 0.0);
        let cut = render_burst(-1.0, 0.0);

        let dry_onset = energy(&dry[..240]);
        assert!(energy(&boost[..240]) > dry_onset * 4.0);
        assert!(energy(&cut[..240]) < dry_onset * 0.25);
        assert_eq!(boost[1_920..], dry[1_920..]);
        assert_eq!(cut[1_920..], dry[1_920..]);

        let (mut ts_b, mut ts_c) = (TS::new(48_000.0), TS::new(48_000.0));
        ts_b.set_attack(1.0);
        ts_c.set_attack(-1.0);
        for i in 0..4_800 {
            let x = 0.5 * fast_sin(TAU * 440.0 * (i as f32) / 48_000.0);
            let (b, c) = (ts_b.process_sample(x), ts_c.process_sample(x));
            if i >= 2_400 {
                assert!(abs_f32(b - x) < 0.02);
                assert!(abs_f32(c - x) < 0.02);
            }
        }
    }

    #[test]
    fn test_transient_shaper_sustain_shaping() {
        let dry = render_burst(0.0, 0.0);
        let boost = render_burst(0.0, 1.0);
        let cut = render_burst(0.0, -1.0);
        let punchy = render_burst(0.8, -0.8);

        assert_eq!(boost[..240], dry[..240]);
        assert_eq!(cut[..240], dry[..240]);

        let (dry_onset, dry_tail) = (energy(&dry[..240]), energy(&dry[1_920..]));
        assert!(energy(&boost[1_920..]) > dry_tail * 2.0);
        assert!(energy(&cut[1_920..]) < dry_tail * 0.5);
        assert!(energy(&punchy[..240]) > dry_onset * 2.5);
        assert!(energy(&punchy[1_920..]) < dry_tail * 0.6);
    }

    #[test]
    fn test_transient_shaper_reset_block_parity_and_silence() {
        let mut z = TS::default();
        for bad in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(z.process_sample(bad).to_bits(), 0);
        }
        assert_eq!(z, TS::default());
        z.set_attack(1.0);
        z.set_sustain(1.0);
        assert!(z.process_sample(f32::MAX).is_finite());
        assert!(z.process_sample(-f32::MAX).is_finite());

        let mut sample_ts = TS::new(48_000.0);
        sample_ts.set_attack(0.75);
        sample_ts.set_sustain(-0.5);
        let fresh = sample_ts;
        let mut block_ts = sample_ts;
        let mut hi_sr = sample_ts;
        hi_sr.set_sample_rate_hz(96_000.0);

        let mut block = [0.0, 0.5, -0.5, 0.4, 0.1, f32::NAN, f32::INFINITY, -0.1];
        let mut expected = block;
        for s in &mut expected {
            *s = sample_ts.process_sample(*s);
        }
        assert_ne!(hi_sr.process_sample(0.5), expected[1]);
        let mut replayed = block;
        block_ts.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_ts, sample_ts);

        block_ts.reset();
        assert_eq!(block_ts, fresh);
        block_ts.process_block(&mut []);
        assert_eq!(block_ts, fresh);
        block_ts.process_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected.iter())
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    #[test]
    fn non_finite_input_produces_finite_output() {
        let mut ts = super::TransientShaper::new(48_000.0);
        assert!(ts.process_sample(f32::NAN).is_finite());
        assert!(ts.process_sample(f32::INFINITY).is_finite());
    }
}
