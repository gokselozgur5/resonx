//! Zero-allocation no_std West-Coast wavefolder waveshaper.

use crate::math::clamp_f32;

const MIN_DRIVE: f32 = 1.0;
const MAX_DRIVE: f32 = 10.0;
const DEFAULT_DRIVE: f32 = 2.0;
const MIN_SYMMETRY: f32 = -0.5;
const MAX_SYMMETRY: f32 = 0.5;
const DEFAULT_SYMMETRY: f32 = 0.0;
const DEFAULT_MIX: f32 = 1.0;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let clamped = clamp_f32(if value.is_nan() { fallback } else { value }, min, max);
    if clamped == 0.0 {
        0.0
    } else {
        clamped
    }
}

/// Zero-allocation West-Coast triangle wavefolder with drive, symmetry, and mix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wavefolder {
    drive: f32,
    symmetry: f32,
    mix: f32,
}

impl Wavefolder {
    /// Creates a wavefolder with defaults (`drive = 2.0`, `symmetry = 0.0`, `mix = 1.0`).
    pub fn new() -> Self {
        Self::with_params(DEFAULT_DRIVE, DEFAULT_SYMMETRY, DEFAULT_MIX)
    }

    /// Creates a wavefolder with finite-safe clamped `drive`, `symmetry`, and `mix`.
    pub fn with_params(drive: f32, symmetry: f32, mix: f32) -> Self {
        Self {
            drive: sanitize_param(drive, MIN_DRIVE, MAX_DRIVE, DEFAULT_DRIVE),
            symmetry: sanitize_param(symmetry, MIN_SYMMETRY, MAX_SYMMETRY, DEFAULT_SYMMETRY),
            mix: sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX),
        }
    }

    /// Returns the input drive multiplier in `1.0..=10.0`.
    pub fn drive(&self) -> f32 {
        self.drive
    }

    /// Returns the asymmetric fold bias in `-0.5..=0.5`.
    pub fn symmetry(&self) -> f32 {
        self.symmetry
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets input drive clamped to `1.0..=10.0`, defaulting to `2.0` on `NaN`.
    pub fn set_drive(&mut self, drive: f32) {
        self.drive = sanitize_param(drive, MIN_DRIVE, MAX_DRIVE, DEFAULT_DRIVE);
    }

    /// Sets asymmetric fold bias clamped to `-0.5..=0.5`, defaulting to `0.0` on `NaN`.
    pub fn set_symmetry(&mut self, symmetry: f32) {
        self.symmetry = sanitize_param(symmetry, MIN_SYMMETRY, MAX_SYMMETRY, DEFAULT_SYMMETRY);
    }

    /// Sets dry/wet mix ratio clamped to `0.0..=1.0`, defaulting to `1.0` on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }
}

impl Default for Wavefolder {
    fn default() -> Self {
        Self::new()
    }
}
