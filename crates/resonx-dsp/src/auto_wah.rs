//! Zero-allocation no_std envelope-controlled AutoWah filter.

use crate::envelope_follower::EnvelopeFollower;
use crate::math::{abs_f32, clamp_f32, fast_cos, fast_exp2, fast_log2, fast_sin, PI};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_MIN_FREQ_HZ: f32 = 300.0;
const MIN_SWEEP_LOW_HZ: f32 = 50.0;
const MAX_SWEEP_LOW_HZ: f32 = 4_000.0;
const DEFAULT_MAX_FREQ_HZ: f32 = 3_000.0;
const MIN_SWEEP_HIGH_HZ: f32 = 200.0;
const MAX_SWEEP_HIGH_HZ: f32 = 16_000.0;
const DEFAULT_Q: f32 = 3.5;
const MIN_Q: f32 = 0.5;
const MAX_Q: f32 = 20.0;
const DEFAULT_SENSITIVITY: f32 = 1.5;
const MIN_SENSITIVITY: f32 = 0.0;
const MAX_SENSITIVITY: f32 = 10.0;
const DEFAULT_MIX: f32 = 1.0;
const ENV_ATTACK_MS: f32 = 5.0;
const ENV_RELEASE_MS: f32 = 80.0;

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
fn compute_cutoff_hz(min_freq_hz: f32, max_freq_hz: f32, sensitivity: f32, level: f32) -> f32 {
    let (lo, hi) = (min_freq_hz.min(max_freq_hz), min_freq_hz.max(max_freq_hz));
    let mod_amt = clamp_f32(level * sensitivity, 0.0, 1.0);
    if lo == hi || mod_amt == 0.0 {
        return lo;
    }
    clamp_f32(lo * fast_exp2(mod_amt * fast_log2(hi / lo)), lo, hi)
}

#[inline]
fn svf_coeffs(cutoff_hz: f32, q: f32, sample_rate_hz: f32) -> (f32, f32, f32, f32) {
    let nyquist_cap = sample_rate_hz * 0.45;
    let eff_freq = clamp_f32(cutoff_hz, nyquist_cap.min(1.0), nyquist_cap);
    let angle = PI * eff_freq / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let g = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    let k = 1.0 / q;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    (a1, a2, g * a2, k)
}

/// Zero-allocation envelope-following resonant bandpass AutoWah filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoWah {
    sample_rate_hz: f32,
    min_freq_hz: f32,
    max_freq_hz: f32,
    q: f32,
    sensitivity: f32,
    mix: f32,
    cutoff_hz: f32,
    env: EnvelopeFollower,
    ic1eq: f32,
    ic2eq: f32,
}

impl AutoWah {
    /// Creates an AutoWah filter with default sweep, resonance, and mix at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let mut env = EnvelopeFollower::new(sr);
        env.set_attack_ms(ENV_ATTACK_MS);
        env.set_release_ms(ENV_RELEASE_MS);
        Self {
            sample_rate_hz: sr,
            min_freq_hz: DEFAULT_MIN_FREQ_HZ,
            max_freq_hz: DEFAULT_MAX_FREQ_HZ,
            q: DEFAULT_Q,
            sensitivity: DEFAULT_SENSITIVITY,
            mix: DEFAULT_MIX,
            cutoff_hz: DEFAULT_MIN_FREQ_HZ,
            env,
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the minimum sweep cutoff frequency in Hertz (`50.0..=4000.0`).
    pub fn min_freq_hz(&self) -> f32 {
        self.min_freq_hz
    }

    /// Returns the maximum sweep cutoff frequency in Hertz (`200.0..=16000.0`).
    pub fn max_freq_hz(&self) -> f32 {
        self.max_freq_hz
    }

    /// Returns the resonant bandpass quality factor (`0.5..=20.0`).
    pub fn q(&self) -> f32 {
        self.q
    }

    /// Returns the envelope sensitivity multiplier (`0.0..=10.0`).
    pub fn sensitivity(&self) -> f32 {
        self.sensitivity
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Returns the current envelope-modulated filter cutoff frequency in Hertz.
    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    /// Returns the current tracked envelope amplitude level.
    pub fn envelope(&self) -> f32 {
        self.env.level()
    }

    #[inline]
    fn update_cutoff(&mut self) {
        self.cutoff_hz = compute_cutoff_hz(
            self.min_freq_hz,
            self.max_freq_hz,
            self.sensitivity,
            self.env.level(),
        );
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.env.set_sample_rate_hz(self.sample_rate_hz);
    }

    /// Sets minimum sweep frequency clamped to `50.0..=4000.0` Hz, defaulting on `NaN`.
    pub fn set_min_freq_hz(&mut self, min_freq_hz: f32) {
        self.min_freq_hz = sanitize_param(
            min_freq_hz,
            MIN_SWEEP_LOW_HZ,
            MAX_SWEEP_LOW_HZ,
            DEFAULT_MIN_FREQ_HZ,
        );
        self.update_cutoff();
    }

    /// Sets maximum sweep frequency clamped to `200.0..=16000.0` Hz, defaulting on `NaN`.
    pub fn set_max_freq_hz(&mut self, max_freq_hz: f32) {
        self.max_freq_hz = sanitize_param(
            max_freq_hz,
            MIN_SWEEP_HIGH_HZ,
            MAX_SWEEP_HIGH_HZ,
            DEFAULT_MAX_FREQ_HZ,
        );
        self.update_cutoff();
    }

    /// Sets resonant quality factor clamped to `0.5..=20.0`, defaulting on `NaN`.
    pub fn set_q(&mut self, q: f32) {
        self.q = sanitize_param(q, MIN_Q, MAX_Q, DEFAULT_Q);
    }

    /// Sets envelope sensitivity clamped to `0.0..=10.0`, defaulting on `NaN`.
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        self.sensitivity = sanitize_param(
            sensitivity,
            MIN_SENSITIVITY,
            MAX_SENSITIVITY,
            DEFAULT_SENSITIVITY,
        );
        self.update_cutoff();
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Resets the envelope follower and filter integrator state without altering parameters.
    pub fn reset(&mut self) {
        self.env.reset();
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
        self.update_cutoff();
    }

    /// Processes a single mono audio sample through the AutoWah filter without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let level = self.env.process_sample(x);
        self.cutoff_hz =
            compute_cutoff_hz(self.min_freq_hz, self.max_freq_hz, self.sensitivity, level);
        let (a1, a2, a3, k) = svf_coeffs(self.cutoff_hz, self.q, self.sample_rate_hz);
        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = sanitize_sample(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_sample(2.0 * v2 - self.ic2eq);
        let wet = sanitize_sample(k * v1);
        if self.mix == 0.0 {
            x
        } else {
            sanitize_sample(x * (1.0 - self.mix) + wet * self.mix)
        }
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for AutoWah {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::AutoWah;
    use crate::math::{abs_f32, fast_sin, TAU};

    fn check_param(
        aw: &mut AutoWah,
        set: fn(&mut AutoWah, f32),
        get: fn(&AutoWah) -> f32,
        bounds: [f32; 4],
    ) {
        let [lo, hi, def, mid] = bounds;
        let zero_exp = if lo <= 0.0 { 0.0 } else { lo };
        for (v, exp) in [
            (lo - 10.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 10.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
            (-0.0, zero_exp),
            (mid, mid),
        ] {
            set(aw, v);
            assert_eq!(get(aw).to_bits(), exp.to_bits());
        }
    }

    #[test]
    fn test_auto_wah_defaults_and_freq_clamping() {
        let mut aw = AutoWah::new(f32::NAN);
        assert_eq!(aw, AutoWah::default());
        assert_eq!(
            (aw.sample_rate_hz(), aw.min_freq_hz(), aw.max_freq_hz()),
            (44_100.0, 300.0, 3_000.0)
        );
        assert_eq!((aw.q(), aw.sensitivity(), aw.mix()), (3.5, 1.5, 1.0));
        assert_eq!((aw.cutoff_hz(), aw.envelope()), (300.0, 0.0));
        assert_eq!(AutoWah::new(0.0).sample_rate_hz(), 1.0);
        assert_eq!(AutoWah::new(f32::INFINITY).sample_rate_hz(), 384_000.0);
        check_param(
            &mut aw,
            AutoWah::set_sample_rate_hz,
            AutoWah::sample_rate_hz,
            [1.0, 384_000.0, 44_100.0, 48_000.0],
        );
    }

    #[test]
    fn test_auto_wah_sweep_q_sensitivity_mix_clamping() {
        type ParamCase = (fn(&mut AutoWah, f32), fn(&AutoWah) -> f32, [f32; 4]);
        let mut aw = AutoWah::default();
        let cases: [ParamCase; 5] = [
            (
                AutoWah::set_min_freq_hz,
                AutoWah::min_freq_hz,
                [50.0, 4_000.0, 300.0, 450.0],
            ),
            (
                AutoWah::set_max_freq_hz,
                AutoWah::max_freq_hz,
                [200.0, 16_000.0, 3_000.0, 5_000.0],
            ),
            (AutoWah::set_q, AutoWah::q, [0.5, 20.0, 3.5, 6.0]),
            (
                AutoWah::set_sensitivity,
                AutoWah::sensitivity,
                [0.0, 10.0, 1.5, 2.5],
            ),
            (AutoWah::set_mix, AutoWah::mix, [0.0, 1.0, 1.0, 0.5]),
        ];
        for (set, get, bounds) in cases {
            check_param(&mut aw, set, get, bounds);
        }
        aw.set_min_freq_hz(2_000.0);
        assert_eq!(aw.cutoff_hz(), 2_000.0);
        aw.set_max_freq_hz(800.0);
        assert_eq!(aw.cutoff_hz(), 800.0);
    }

    fn tone_ratio(aw: &mut AutoWah, freq_hz: f32, amp: f32) -> f32 {
        let step = TAU * freq_hz / aw.sample_rate_hz();
        for n in 0..4_800 {
            let _ = aw.process_sample(amp * fast_sin(n as f32 * step));
        }
        let (mut in_e, mut out_e) = (0.0_f32, 0.0_f32);
        for n in 4_800..5_824 {
            let x = amp * fast_sin(n as f32 * step);
            let y = aw.process_sample(x);
            in_e += x * x;
            out_e += y * y;
        }
        out_e / in_e
    }

    #[test]
    fn test_auto_wah_envelope_driven_cutoff_sweep() {
        let mut aw = AutoWah::new(48_000.0);
        aw.set_min_freq_hz(300.0);
        aw.set_max_freq_hz(3_000.0);
        aw.set_q(4.0);
        aw.set_sensitivity(2.0);
        let quiet_hi = tone_ratio(&mut aw, 2_800.0, 0.05);
        let quiet_fc = aw.cutoff_hz();
        aw.reset();
        let loud_hi = tone_ratio(&mut aw, 2_800.0, 0.9);
        let loud_fc = aw.cutoff_hz();
        assert!(quiet_fc < 450.0 && loud_fc > 2_900.0);
        assert!(quiet_hi < 0.01 && loud_hi > 0.65 && loud_hi > quiet_hi * 100.0);
        for _ in 0..24_000 {
            let _ = aw.process_sample(0.0);
        }
        assert!(aw.cutoff_hz() < 305.0 && aw.envelope() < 0.01);
    }

    #[test]
    fn test_auto_wah_q_selectivity_sensitivity_and_mix() {
        let mut aw = AutoWah::new(48_000.0);
        aw.set_min_freq_hz(400.0);
        aw.set_max_freq_hz(4_000.0);
        aw.set_sensitivity(0.0);
        aw.set_q(0.8);
        let lo_q_center = tone_ratio(&mut aw, 400.0, 0.8);
        assert_eq!(aw.cutoff_hz(), 400.0);
        aw.reset();
        let lo_q_off = tone_ratio(&mut aw, 1_600.0, 0.8);

        aw.set_q(10.0);
        aw.reset();
        let hi_q_center = tone_ratio(&mut aw, 400.0, 0.8);
        aw.reset();
        let hi_q_off = tone_ratio(&mut aw, 1_600.0, 0.8);
        assert!(lo_q_center > 0.9 && hi_q_center > 0.9);
        assert!(hi_q_off < lo_q_off * 0.05 && hi_q_off < 0.01);

        let mut dry = aw;
        dry.set_mix(0.0);
        let mut half = aw;
        half.set_mix(0.5);
        for s in [0.4, -0.65, 0.2, -0.1] {
            let d = dry.process_sample(s);
            let w = aw.process_sample(s);
            let h = half.process_sample(s);
            assert_eq!(d.to_bits(), s.to_bits());
            assert!(abs_f32(h - 0.5 * (d + w)) < 1e-6);
        }
    }

    #[test]
    fn test_auto_wah_reset_block_parity_and_silence() {
        let mut aw = AutoWah::new(48_000.0);
        let fresh = aw;
        for bad in [0.0, -0.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(aw.process_sample(bad).to_bits(), 0);
        }
        assert_eq!(aw, fresh);
        assert!(aw.process_sample(f32::MAX).is_finite());
        assert!(aw.process_sample(-f32::MAX).is_finite());
        assert!(AutoWah::new(1.0).process_sample(0.5).is_finite());

        aw.reset();
        aw.set_min_freq_hz(2_500.0);
        aw.set_max_freq_hz(800.0);
        aw.set_q(5.0);
        aw.set_sensitivity(2.0);
        aw.set_mix(0.75);
        let configured = aw;
        let mut block_aw = aw;
        let mut block = [0.0, 0.5, -0.35, 0.8, f32::NAN, f32::INFINITY, -0.25];
        let mut expected = block;
        for s in &mut expected {
            *s = aw.process_sample(*s);
            assert!(s.is_finite());
        }
        let mut replayed = block;
        block_aw.process_block(&mut block);
        assert!(block
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(block_aw, aw);
        block_aw.reset();
        assert_eq!(block_aw, configured);
        block_aw.process_block(&mut []);
        assert_eq!(block_aw, configured);
        block_aw.process_block(&mut replayed);
        assert!(replayed
            .iter()
            .zip(expected)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
    }
}
