//! Zero-allocation no_std LowShelf and HighShelf biquad EQ filter.

use crate::math::{abs_f32, clamp_f32, db_to_linear, fast_cos, fast_sin, TAU};

const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_FREQ_HZ: f32 = 1_000.0;
const DEFAULT_SLOPE: f32 = 1.0;
const DEFAULT_GAIN_DB: f32 = 0.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

/// Shelf filter response orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShelfMode {
    /// Boosts or cuts frequencies below the corner frequency.
    #[default]
    Low,
    /// Boosts or cuts frequencies above the corner frequency.
    High,
}

/// Zero-allocation Audio EQ Cookbook shelving biquad filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShelfFilter {
    mode: ShelfMode,
    sample_rate_hz: f32,
    freq_hz: f32,
    slope: f32,
    gain_db: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl ShelfFilter {
    /// Creates a flat low-shelf filter (`1000.0` Hz, slope `1.0`, `0.0` dB) at `sample_rate_hz`.
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_param(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DEFAULT_SAMPLE_RATE_HZ,
        );
        Self {
            mode: ShelfMode::Low,
            sample_rate_hz: sr,
            freq_hz: DEFAULT_FREQ_HZ,
            slope: DEFAULT_SLOPE,
            gain_db: DEFAULT_GAIN_DB,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Default for ShelfFilter {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}
