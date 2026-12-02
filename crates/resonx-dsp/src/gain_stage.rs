//! Zero-allocation no_std mono gain stage with dB trim, polarity inversion, and mute.

const DEFAULT_GAIN_DB: f32 = 0.0;
const MIN_GAIN_DB: f32 = -60.0;
const MAX_GAIN_DB: f32 = 24.0;

/// Zero-allocation gain stage with dB trim, polarity inversion, and mute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainStage {
    gain_db: f32,
    gain_linear: f32,
    invert_phase: bool,
    mute: bool,
    effective_gain: f32,
}
