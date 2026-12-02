//! Zero-allocation no_std West-Coast wavefolder waveshaper.

use crate::math::{abs_f32, clamp_f32, FloatExt};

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

#[inline]
fn fold_triangle(u: f32) -> f32 {
    if !u.is_finite() || abs_f32(u) > 1_000_000.0 {
        return 0.0;
    }
    if abs_f32(u) <= 1.0 {
        return if u == 0.0 { 0.0 } else { u };
    }
    let shifted = (u + 1.0) * 0.25;
    let phase = shifted - shifted.floor_approx();
    let folded = 1.0 - 4.0 * abs_f32(phase - 0.5);
    clamp_f32(if folded == 0.0 { 0.0 } else { folded }, -1.0, 1.0)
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

    /// Processes a single mono audio sample through the wavefolder without allocating.
    #[inline]
    pub fn process_sample(&self, input: f32) -> f32 {
        if !input.is_finite() || input == 0.0 {
            return 0.0;
        }
        let asym = if input >= 0.0 {
            1.0 + self.symmetry
        } else {
            1.0 - self.symmetry
        };
        let wet = fold_triangle(input * self.drive * asym);
        let out = if self.mix >= 1.0 {
            wet
        } else {
            input * (1.0 - self.mix) + wet * self.mix
        };
        if out == 0.0 {
            0.0
        } else {
            out
        }
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for Wavefolder {
    fn default() -> Self {
        Self::new()
    }
}
