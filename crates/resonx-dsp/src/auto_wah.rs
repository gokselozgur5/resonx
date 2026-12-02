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
