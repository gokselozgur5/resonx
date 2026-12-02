//! Zero-allocation no_std 4th-order Linkwitz-Riley (LR4) 2-band crossover.

use crate::math::{clamp_f32, fast_cos, fast_sin, PI};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_CUTOFF_HZ: f32 = 1_000.0;
const MIN_CUTOFF_HZ: f32 = 40.0;
const MAX_CUTOFF_HZ: f32 = 16_000.0;
const BUTTERWORTH_K: f32 = core::f32::consts::SQRT_2;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct SvfStage {
    ic1eq: f32,
    ic2eq: f32,
}

impl SvfStage {
    #[inline]
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }
}

/// Zero-allocation 4th-order Linkwitz-Riley (LR4) 2-band phase-coherent crossover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossover2Band {
    sample_rate_hz: f32,
    cutoff_hz: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    stage_in: SvfStage,
    stage_lp: SvfStage,
    stage_hp: SvfStage,
}

#[inline]
fn compute_svf_coeffs(sample_rate_hz: f32, cutoff_hz: f32) -> (f32, f32, f32) {
    let eff = clamp_f32(cutoff_hz, 0.1, sample_rate_hz * 0.49);
    let angle = PI * eff / sample_rate_hz;
    let cos_a = fast_cos(angle);
    let g = fast_sin(angle) / if cos_a > 1e-4 { cos_a } else { 1e-4 };
    let a1 = 1.0 / (1.0 + g * (g + BUTTERWORTH_K));
    let a2 = g * a1;
    (a1, a2, g * a2)
}

impl Crossover2Band {
    /// Creates an LR4 2-band crossover (`1000.0` Hz cutoff) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        let (a1, a2, a3) = compute_svf_coeffs(sr, DEFAULT_CUTOFF_HZ);
        Self {
            sample_rate_hz: sr,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            a1,
            a2,
            a3,
            stage_in: SvfStage::default(),
            stage_lp: SvfStage::default(),
            stage_hp: SvfStage::default(),
        }
    }

    /// Returns the configured sample rate in Hertz (`1.0..=384000.0`).
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    /// Returns the crossover frequency in Hertz (`40.0..=16000.0`).
    pub fn cutoff_hz(&self) -> f32 {
        self.cutoff_hz
    }

    /// Resets all internal filter integrator states without altering parameters.
    pub fn reset(&mut self) {
        self.stage_in.reset();
        self.stage_lp.reset();
        self.stage_hp.reset();
    }

    #[inline]
    fn update_coeffs(&mut self) {
        (self.a1, self.a2, self.a3) = compute_svf_coeffs(self.sample_rate_hz, self.cutoff_hz);
    }

    /// Sets sample rate in Hertz clamped to `1.0..=384000.0`, defaulting on `NaN`.
    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        self.update_coeffs();
    }

    /// Sets crossover frequency clamped to `40.0..=16000.0` Hz, defaulting on `NaN`.
    pub fn set_cutoff_hz(&mut self, cutoff_hz: f32) {
        self.cutoff_hz = sanitize_param(cutoff_hz, MIN_CUTOFF_HZ, MAX_CUTOFF_HZ, DEFAULT_CUTOFF_HZ);
        self.update_coeffs();
    }
}

impl Default for Crossover2Band {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
