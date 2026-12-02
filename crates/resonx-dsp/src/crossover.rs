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
}

impl Default for Crossover2Band {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
