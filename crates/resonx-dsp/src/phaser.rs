//! Zero-allocation no_std 4-stage allpass phaser modulator.

use crate::math::{
    abs_f32, clamp_f32, fast_cos, fast_exp2, fast_log2, fast_sin, FloatExt, PI, TAU,
};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 10.0;
const DEFAULT_RATE_HZ: f32 = 0.6;
const MIN_SWEEP_LOW_HZ: f32 = 100.0;
const MAX_SWEEP_LOW_HZ: f32 = 4000.0;
const DEFAULT_MIN_FREQ_HZ: f32 = 300.0;
const MIN_SWEEP_HIGH_HZ: f32 = 200.0;
const MAX_SWEEP_HIGH_HZ: f32 = 12_000.0;
const DEFAULT_MAX_FREQ_HZ: f32 = 3000.0;
const MIN_FEEDBACK: f32 = -0.9;
const MAX_FEEDBACK: f32 = 0.9;
const DEFAULT_FEEDBACK: f32 = 0.4;
const DEFAULT_MIX: f32 = 0.5;
const STAGES: usize = 4;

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
fn allpass_coeff(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let angle = PI * clamp_f32(freq_hz, 0.0, sample_rate_hz * 0.49) / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let tan_half = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    clamp_f32((tan_half - 1.0) / (tan_half + 1.0), -0.9999, 0.9999)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct AllpassStage {
    x1: f32,
    y1: f32,
}

impl AllpassStage {
    #[inline]
    fn process(&mut self, x: f32, a: f32) -> f32 {
        let y = sanitize_sample(a * x + self.x1 - a * self.y1);
        (self.x1, self.y1) = (x, y);
        y
    }
}

/// Zero-allocation 4-stage first-order allpass phaser with LFO sweep and feedback.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phaser {
    sample_rate_hz: f32,
    rate_hz: f32,
    min_freq_hz: f32,
    max_freq_hz: f32,
    feedback: f32,
    mix: f32,
    stages: [AllpassStage; STAGES],
    last_out: f32,
    lfo_phase: f32,
}

impl Phaser {
    /// Creates a 4-stage phaser with default modulation and mix settings at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            min_freq_hz: DEFAULT_MIN_FREQ_HZ,
            max_freq_hz: DEFAULT_MAX_FREQ_HZ,
            feedback: DEFAULT_FEEDBACK,
            mix: DEFAULT_MIX,
            stages: [AllpassStage::default(); STAGES],
            last_out: 0.0,
            lfo_phase: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the LFO modulation rate in Hertz (`0.05..=10.0`).
    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    /// Returns the minimum sweep frequency in Hertz (`100.0..=4000.0`).
    pub fn min_freq_hz(&self) -> f32 {
        self.min_freq_hz
    }

    /// Returns the maximum sweep frequency in Hertz (`200.0..=12000.0`).
    pub fn max_freq_hz(&self) -> f32 {
        self.max_freq_hz
    }

    /// Returns the allpass feedback gain in `-0.9..=0.9`.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
    }

    /// Sets LFO modulation rate clamped to `0.05..=10.0` Hz, defaulting on `NaN`.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        self.rate_hz = sanitize_param(rate_hz, MIN_RATE_HZ, MAX_RATE_HZ, DEFAULT_RATE_HZ);
    }

    /// Sets minimum sweep frequency clamped to `100.0..=4000.0` Hz, defaulting on `NaN`.
    pub fn set_min_freq_hz(&mut self, min_freq_hz: f32) {
        self.min_freq_hz = sanitize_param(
            min_freq_hz,
            MIN_SWEEP_LOW_HZ,
            MAX_SWEEP_LOW_HZ,
            DEFAULT_MIN_FREQ_HZ,
        );
    }

    /// Sets maximum sweep frequency clamped to `200.0..=12000.0` Hz, defaulting on `NaN`.
    pub fn set_max_freq_hz(&mut self, max_freq_hz: f32) {
        self.max_freq_hz = sanitize_param(
            max_freq_hz,
            MIN_SWEEP_HIGH_HZ,
            MAX_SWEEP_HIGH_HZ,
            DEFAULT_MAX_FREQ_HZ,
        );
    }

    /// Sets feedback gain clamped to `-0.9..=0.9`, defaulting on `NaN`.
    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = sanitize_param(feedback, MIN_FEEDBACK, MAX_FEEDBACK, DEFAULT_FEEDBACK);
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Clears allpass stage memory, feedback history, and LFO phase without altering parameters.
    pub fn reset(&mut self) {
        self.stages = [AllpassStage::default(); STAGES];
        self.last_out = 0.0;
        self.lfo_phase = 0.0;
    }

    #[inline]
    fn sweep_freq_hz(&self) -> f32 {
        let (lo, hi) = (
            self.min_freq_hz.min(self.max_freq_hz),
            self.min_freq_hz.max(self.max_freq_hz),
        );
        if lo == hi {
            return lo;
        }
        let lfo = 0.5 * (1.0 - fast_cos(self.lfo_phase * TAU));
        clamp_f32(lo * fast_exp2(lfo * fast_log2(hi / lo)), lo, hi)
    }

    /// Processes a single mono audio sample through the 4-stage allpass phaser without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        let coeff = allpass_coeff(self.sweep_freq_hz(), self.sample_rate_hz);
        let mut sig = sanitize_sample(x + self.last_out * self.feedback);
        for stage in &mut self.stages {
            sig = stage.process(sig, coeff);
        }
        self.last_out = sig;
        self.lfo_phase += self.rate_hz / self.sample_rate_hz;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= self.lfo_phase.floor_approx();
        }
        sanitize_sample(x * (1.0 - self.mix) + sig * self.mix)
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for Phaser {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::Phaser;
    use crate::math::{abs_f32, fast_sin, TAU};

    fn tone_energy(p: &mut Phaser, freq_hz: f32, warmup: usize, measure: usize) -> f32 {
        let step = TAU * freq_hz / p.sample_rate_hz();
        for n in 0..warmup {
            let _ = p.process_sample(fast_sin(n as f32 * step));
        }
        let mut acc = 0.0_f32;
        for n in warmup..(warmup + measure) {
            let y = p.process_sample(fast_sin(n as f32 * step));
            acc += y * y;
        }
        acc / (measure as f32)
    }

    type ParamCase = (fn(&mut Phaser, f32), fn(&Phaser) -> f32, [f32; 4]);

    #[test]
    fn test_phaser_parameter_clamping_and_non_finite() {
        let mut p = Phaser::new(f32::NAN);
        assert_eq!(p, Phaser::default());
        assert_eq!(
            (
                p.sample_rate_hz(),
                p.rate_hz(),
                p.min_freq_hz(),
                p.max_freq_hz(),
                p.feedback(),
                p.mix()
            ),
            (44_100.0, 0.6, 300.0, 3000.0, 0.4, 0.5)
        );
        assert_eq!(Phaser::new(-5.0).sample_rate_hz(), 1.0);
        assert_eq!(Phaser::new(f32::INFINITY).sample_rate_hz(), 384_000.0);
        let cases: [ParamCase; 6] = [
            (
                Phaser::set_sample_rate_hz,
                Phaser::sample_rate_hz,
                [1.0, 384_000.0, 44_100.0, 48_000.0],
            ),
            (Phaser::set_rate_hz, Phaser::rate_hz, [0.05, 10.0, 0.6, 2.5]),
            (
                Phaser::set_min_freq_hz,
                Phaser::min_freq_hz,
                [100.0, 4000.0, 300.0, 450.0],
            ),
            (
                Phaser::set_max_freq_hz,
                Phaser::max_freq_hz,
                [200.0, 12_000.0, 3000.0, 5000.0],
            ),
            (
                Phaser::set_feedback,
                Phaser::feedback,
                [-0.9, 0.9, 0.4, -0.5],
            ),
            (Phaser::set_mix, Phaser::mix, [0.0, 1.0, 0.5, 0.75]),
        ];
        for (set, get, [lo, hi, def, mid]) in cases {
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
                set(&mut p, v);
                assert_eq!(get(&p).to_bits(), exp.to_bits());
            }
        }
    }

    #[test]
    fn test_phaser_allpass_phase_and_notch_sweep() {
        let mut p = Phaser::new(44_100.0);
        p.set_min_freq_hz(1000.0);
        p.set_max_freq_hz(1000.0);
        p.set_feedback(0.0);
        p.set_mix(0.5);
        let notch_e = tone_energy(&mut p, 414.2, 2000, 1024);
        p.reset();
        let peak_e = tone_energy(&mut p, 1000.0, 2000, 1024);
        assert!(notch_e < 0.002 && peak_e > 0.45);

        p.set_min_freq_hz(300.0);
        p.set_max_freq_hz(3000.0);
        p.set_rate_hz(2.0);
        p.reset();
        let step = TAU * 600.0 / 44_100.0;
        let (mut min_e, mut max_e) = (f32::MAX, 0.0_f32);
        for blk in 0..86 {
            let mut acc = 0.0_f32;
            for k in 0..512 {
                let y = p.process_sample(fast_sin(((blk * 512 + k) as f32) * step));
                acc += y * y;
            }
            if blk >= 2 {
                let e = acc / 512.0;
                min_e = min_e.min(e);
                max_e = max_e.max(e);
            }
        }
        assert!(min_e < 0.03 && max_e > min_e * 10.0);
    }

    #[test]
    fn test_phaser_feedback_resonance() {
        let mut p = Phaser::new(44_100.0);
        p.set_min_freq_hz(1000.0);
        p.set_max_freq_hz(1000.0);
        p.set_mix(1.0);
        p.set_feedback(0.0);
        let flat_center = tone_energy(&mut p, 1000.0, 2000, 1024);
        p.reset();
        let flat_notch = tone_energy(&mut p, 414.2, 2000, 1024);
        assert!(abs_f32(flat_center - 0.5) < 0.02 && abs_f32(flat_notch - 0.5) < 0.02);

        p.set_feedback(0.85);
        p.reset();
        let pos_res = tone_energy(&mut p, 1000.0, 3000, 1024);
        p.set_feedback(-0.85);
        p.reset();
        let neg_res = tone_energy(&mut p, 414.2, 3000, 1024);
        assert!(pos_res.is_finite() && neg_res.is_finite());
        assert!(pos_res > flat_center * 15.0 && neg_res > flat_notch * 15.0);
    }

    #[test]
    fn test_phaser_reset_block_parity_and_zero_input_silence() {
        let mut p = Phaser::new(48_000.0);
        for _ in 0..8 {
            assert_eq!(p.process_sample(0.0).to_bits(), 0.0_f32.to_bits());
            assert_eq!(p.process_sample(-0.0).to_bits(), 0.0_f32.to_bits());
        }
        p.set_rate_hz(3.2);
        p.set_min_freq_hz(2500.0);
        p.set_max_freq_hz(800.0);
        p.set_feedback(0.65);
        p.set_mix(0.75);
        p.reset();
        let fresh = p;
        let mut block_p = p;

        let mut block = [
            0.5,
            -0.3,
            0.8,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.25,
        ];
        let mut expected = block;
        for s in &mut expected {
            *s = p.process_sample(*s);
            assert!(s.is_finite());
        }
        block_p.process_block(&mut block);
        for (a, b) in block.iter().zip(expected.iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        p.reset();
        assert_eq!(p, fresh);
        let mut clean = fresh;
        for sample in [0.4, -0.2, 0.1] {
            assert_eq!(
                p.process_sample(sample).to_bits(),
                clean.process_sample(sample).to_bits()
            );
        }
        p.set_mix(0.0);
        assert_eq!(p.process_sample(0.37).to_bits(), 0.37_f32.to_bits());
    }
}
