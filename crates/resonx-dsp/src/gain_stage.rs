//! Zero-allocation no_std mono gain stage with dB trim, polarity inversion, and mute.

use crate::math::{clamp_f32, db_to_linear};

const DEFAULT_GAIN_DB: f32 = 0.0;
const MIN_GAIN_DB: f32 = -60.0;
const MAX_GAIN_DB: f32 = 24.0;

#[inline]
fn sanitize_gain_db(gain_db: f32) -> f32 {
    let raw = if gain_db.is_nan() {
        DEFAULT_GAIN_DB
    } else {
        gain_db
    };
    let clamped = clamp_f32(raw, MIN_GAIN_DB, MAX_GAIN_DB);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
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
fn compute_gain_linear(gain_db: f32) -> f32 {
    if gain_db == 0.0 {
        1.0
    } else {
        db_to_linear(gain_db)
    }
}

#[inline]
fn compute_effective_gain(gain_linear: f32, invert_phase: bool, mute: bool) -> f32 {
    if mute {
        0.0
    } else if invert_phase {
        -gain_linear
    } else {
        gain_linear
    }
}

/// Zero-allocation gain stage with dB trim, polarity inversion, and mute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainStage {
    gain_db: f32,
    gain_linear: f32,
    invert_phase: bool,
    mute: bool,
    effective_gain: f32,
}
