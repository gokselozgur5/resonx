//! Zero-allocation no_std 4th-order Linkwitz-Riley (LR4) 2-band crossover.

use crate::math::clamp_f32;

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_CUTOFF_HZ: f32 = 1_000.0;
const MIN_CUTOFF_HZ: f32 = 40.0;
const MAX_CUTOFF_HZ: f32 = 16_000.0;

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
