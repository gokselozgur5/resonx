//! Zero-allocation no_std stereo LFO amplitude tremolo effect.

use crate::math::{clamp_f32, fast_sin, FloatExt, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const DEFAULT_RATE_HZ: f32 = 4.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 25.0;
const DEFAULT_DEPTH: f32 = 0.75;
const DEFAULT_STEREO_PHASE_DEG: f32 = 0.0;
const MAX_STEREO_PHASE_DEG: f32 = 360.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    clamp_f32(if value.is_nan() { fallback } else { value }, min, max)
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && sample != 0.0 {
        sample
    } else {
        0.0
    }
}

#[inline]
fn normalize_zero(sample: f32) -> f32 {
    if sample == 0.0 {
        0.0
    } else {
        sample
    }
}

#[inline]
fn tremolo_gain(phase: f32, depth: f32) -> f32 {
    let lfo = 0.5 * (1.0 + fast_sin(phase * TAU));
    clamp_f32(1.0 - depth * (1.0 - lfo), 0.0, 1.0)
}

/// Zero-allocation stereo amplitude tremolo modulated by a phase-offset sine LFO.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoTremolo {
    sample_rate_hz: f32,
    rate_hz: f32,
    depth: f32,
    stereo_phase_deg: f32,
    lfo_phase: f32,
    phase_inc: f32,
    stereo_phase_offset: f32,
}

impl StereoTremolo {
    /// Creates a tremolo (`4.0` Hz rate, `0.75` depth, `0.0` deg stereo phase) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        Self {
            sample_rate_hz: sr,
            rate_hz: DEFAULT_RATE_HZ,
            depth: DEFAULT_DEPTH,
            stereo_phase_deg: DEFAULT_STEREO_PHASE_DEG,
            lfo_phase: 0.0,
            phase_inc: DEFAULT_RATE_HZ / sr,
            stereo_phase_offset: 0.0,
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the LFO modulation rate in Hertz (`0.05..=25.0`).
    pub fn rate_hz(&self) -> f32 {
        self.rate_hz
    }

    /// Returns the LFO modulation depth in `0.0..=1.0`.
    pub fn depth(&self) -> f32 {
        self.depth
    }

    /// Returns the right-channel LFO phase offset in degrees (`0.0..=360.0`).
    pub fn stereo_phase_deg(&self) -> f32 {
        self.stereo_phase_deg
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz =
            sanitize_param(sample_rate_hz, 1.0, 384_000.0, DEFAULT_SAMPLE_RATE_HZ);
        self.phase_inc = self.rate_hz / self.sample_rate_hz;
    }

    /// Sets LFO modulation rate in Hertz clamped to `0.05..=25.0`, defaulting on `NaN`.
    pub fn set_rate_hz(&mut self, rate_hz: f32) {
        self.rate_hz = sanitize_param(rate_hz, MIN_RATE_HZ, MAX_RATE_HZ, DEFAULT_RATE_HZ);
        self.phase_inc = self.rate_hz / self.sample_rate_hz;
    }

    /// Sets LFO modulation depth clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_depth(&mut self, depth: f32) {
        self.depth = sanitize_param(depth, 0.0, 1.0, DEFAULT_DEPTH);
    }

    /// Sets right-channel LFO phase offset clamped to `0.0..=360.0` deg, defaulting on `NaN`.
    pub fn set_stereo_phase_deg(&mut self, stereo_phase_deg: f32) {
        self.stereo_phase_deg = sanitize_param(
            stereo_phase_deg,
            0.0,
            MAX_STEREO_PHASE_DEG,
            DEFAULT_STEREO_PHASE_DEG,
        );
        self.stereo_phase_offset = self.stereo_phase_deg / MAX_STEREO_PHASE_DEG;
    }

    /// Resets LFO phase to zero without altering configured parameters.
    pub fn reset(&mut self) {
        self.lfo_phase = 0.0;
    }

    /// Processes a single stereo frame using LFO amplitude modulation without allocating.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (in_l, in_r) = (sanitize_sample(left), sanitize_sample(right));
        let mut phase_r = self.lfo_phase + self.stereo_phase_offset;
        if phase_r >= 1.0 {
            phase_r -= phase_r.floor_approx();
        }
        let gain_l = tremolo_gain(self.lfo_phase, self.depth);
        let gain_r = tremolo_gain(phase_r, self.depth);
        self.lfo_phase += self.phase_inc;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= self.lfo_phase.floor_approx();
        }
        (normalize_zero(in_l * gain_l), normalize_zero(in_r * gain_r))
    }

    /// Processes stereo audio buffers in place without allocating.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
    }
}

impl Default for StereoTremolo {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

#[cfg(test)]
mod tests {
    use super::StereoTremolo;
    use crate::math::abs_f32;

    #[test]
    fn test_stereo_tremolo_sample_rate_and_rate_clamping() {
        let mut t = StereoTremolo::new(f32::NAN);
        assert_eq!(t, StereoTremolo::default());
        assert_eq!(
            (
                t.sample_rate_hz(),
                t.rate_hz(),
                t.depth(),
                t.stereo_phase_deg()
            ),
            (44_100.0, 4.0, 0.75, 0.0)
        );
        for (v, exp) in [
            (0.0, 1.0),
            (f32::NEG_INFINITY, 1.0),
            (500_000.0, 384_000.0),
            (f32::INFINITY, 384_000.0),
            (f32::NAN, 44_100.0),
            (48_000.0, 48_000.0),
        ] {
            assert_eq!(StereoTremolo::new(v).sample_rate_hz(), exp);
            t.set_sample_rate_hz(v);
            assert_eq!(t.sample_rate_hz(), exp);
        }
        for (v, exp) in [
            (0.01, 0.05),
            (f32::NEG_INFINITY, 0.05),
            (40.0, 25.0),
            (f32::INFINITY, 25.0),
            (f32::NAN, 4.0),
            (8.5, 8.5),
        ] {
            t.set_rate_hz(v);
            assert_eq!(t.rate_hz(), exp);
        }
    }

    #[test]
    fn test_stereo_tremolo_depth_and_phase_clamping() {
        let mut t = StereoTremolo::default();
        for (v, exp) in [
            (-0.5, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (2.0, 1.0),
            (f32::INFINITY, 1.0),
            (f32::NAN, 0.75),
            (0.4, 0.4),
        ] {
            t.set_depth(v);
            assert_eq!(t.depth(), exp);
        }
        for (v, exp) in [
            (-30.0, 0.0),
            (f32::NEG_INFINITY, 0.0),
            (540.0, 360.0),
            (f32::INFINITY, 360.0),
            (f32::NAN, 0.0),
            (135.0, 135.0),
        ] {
            t.set_stereo_phase_deg(v);
            assert_eq!(t.stereo_phase_deg(), exp);
        }
    }

    #[test]
    fn test_stereo_tremolo_depth_unity_and_envelope() {
        let mut unity = StereoTremolo::new(8.0);
        unity.set_rate_hz(2.0);
        unity.set_depth(0.0);
        unity.set_stereo_phase_deg(180.0);
        for _ in 0..8 {
            assert_eq!(unity.process_frame(0.65, -0.35), (0.65, -0.35));
        }

        let mut full = StereoTremolo::new(8.0);
        full.set_rate_hz(2.0);
        full.set_depth(1.0);
        for exp in [0.5, 1.0, 0.5, 0.0, 0.5] {
            let (l, r) = full.process_frame(1.0, -1.0);
            assert!(abs_f32(l - exp) < 1e-4, "expected L={exp}, got {l}");
            assert!(abs_f32(r + exp) < 1e-4, "expected R=-{exp}, got {r}");
        }

        let mut half = StereoTremolo::new(64.0);
        half.set_rate_hz(2.0);
        half.set_depth(0.5);
        let (mut min_g, mut max_g) = (2.0_f32, 0.0_f32);
        for _ in 0..32 {
            let (l, _) = half.process_frame(1.0, 1.0);
            assert!((0.5 - 1e-4..=1.0 + 1e-4).contains(&l));
            min_g = min_g.min(l);
            max_g = max_g.max(l);
        }
        assert!(min_g < 0.501 && max_g > 0.999);
    }

    #[test]
    fn test_stereo_tremolo_stereo_phase_offset() {
        let mut mono = StereoTremolo::new(8.0);
        mono.set_rate_hz(2.0);
        mono.set_depth(1.0);
        let mut wrap = mono;
        wrap.set_stereo_phase_deg(360.0);
        for _ in 0..8 {
            let (ml, mr) = mono.process_frame(1.0, 1.0);
            let (wl, wr) = wrap.process_frame(1.0, 1.0);
            assert_eq!(ml, mr);
            assert_eq!((wl, wr), (ml, mr));
        }

        let mut anti = StereoTremolo::new(8.0);
        anti.set_rate_hz(2.0);
        anti.set_depth(1.0);
        anti.set_stereo_phase_deg(180.0);
        for (el, er) in [(0.5, 0.5), (1.0, 0.0), (0.5, 0.5), (0.0, 1.0)] {
            let (l, r) = anti.process_frame(1.0, 1.0);
            assert!(abs_f32(l - el) < 1e-4 && abs_f32(r - er) < 1e-4);
        }

        let mut quad = StereoTremolo::new(8.0);
        quad.set_rate_hz(2.0);
        quad.set_depth(1.0);
        quad.set_stereo_phase_deg(90.0);
        for (el, er) in [(0.5, 1.0), (1.0, 0.5), (0.5, 0.0), (0.0, 0.5)] {
            let (l, r) = quad.process_frame(1.0, 1.0);
            assert!(abs_f32(l - el) < 1e-4 && abs_f32(r - er) < 1e-4);
        }
    }

    #[test]
    fn test_stereo_tremolo_reset_silence_and_block_parity() {
        let mut t = StereoTremolo::new(16.0);
        t.set_rate_hz(4.0);
        t.set_depth(1.0);
        t.set_stereo_phase_deg(90.0);
        let mut fresh = t;
        for _ in 0..8 {
            let (l, r) = t.process_frame(0.0, -0.0);
            assert_eq!((l.to_bits(), r.to_bits()), (0_u32, 0_u32));
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
            let (l, r) = t.process_frame(bad, -bad);
            assert!(l.is_finite() && r.is_finite());
        }
        t.reset();
        assert_eq!(t, fresh);
        assert_eq!(t.process_frame(0.5, -0.25), fresh.process_frame(0.5, -0.25));

        t.reset();
        let mut b = t;
        let mut left = [0.0, 0.45, -0.8, f32::NAN, f32::INFINITY, 0.25];
        let mut right = [-0.0, -0.35, 0.6, f32::NEG_INFINITY, f32::MAX, -0.75];
        let (mut exp_l, mut exp_r) = (left, right);
        for (l, r) in exp_l.iter_mut().zip(exp_r.iter_mut()) {
            (*l, *r) = t.process_frame(*l, *r);
        }
        b.process_block(&mut left, &mut right);
        assert_eq!((left, right, b), (exp_l, exp_r, t));

        let mut short_r = [0.5];
        let mut tail_l = [0.5, 0.9];
        b.process_block(&mut tail_l, &mut short_r);
        assert_eq!(tail_l[1], 0.9);
    }

    #[test]
    fn zero_depth_passes_signal_unattenuated() {
        let mut trem = StereoTremolo::new(48_000.0);
        trem.set_depth(0.0);
        trem.set_rate_hz(5.0);
        for _ in 0..16 {
            let (l, r) = trem.process_frame(0.75, -0.25);
            assert!((l - 0.75).abs() < 1e-6);
            assert!((r + 0.25).abs() < 1e-6);
        }
    }
}
