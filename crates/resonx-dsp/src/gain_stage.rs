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

impl GainStage {
    /// Creates a unity-gain stage (`gain_db = 0.0`, `invert_phase = false`, `mute = false`).
    pub fn new() -> Self {
        Self::with_gain_db(DEFAULT_GAIN_DB)
    }

    /// Creates a gain stage with `gain_db` clamped to `-60.0..=24.0` (`NaN` -> `0.0`).
    pub fn with_gain_db(gain_db: f32) -> Self {
        let clamped = sanitize_gain_db(gain_db);
        let gain_linear = compute_gain_linear(clamped);
        Self {
            gain_db: clamped,
            gain_linear,
            invert_phase: false,
            mute: false,
            effective_gain: gain_linear,
        }
    }

    /// Returns the trim gain in decibels (`-60.0..=24.0`).
    pub fn gain_db(&self) -> f32 {
        self.gain_db
    }

    /// Returns the linear amplitude multiplier corresponding to `gain_db`.
    pub fn gain_linear(&self) -> f32 {
        self.gain_linear
    }

    /// Returns `true` when polarity inversion (`-1.0` multiplier) is active.
    pub fn is_phase_inverted(&self) -> bool {
        self.invert_phase
    }

    /// Returns `true` when output muting is active.
    pub fn is_muted(&self) -> bool {
        self.mute
    }

    /// Sets trim gain clamped to `-60.0..=24.0` (`NaN` -> `0.0`) and updates multipliers.
    pub fn set_gain_db(&mut self, gain_db: f32) {
        self.gain_db = sanitize_gain_db(gain_db);
        self.gain_linear = compute_gain_linear(self.gain_db);
        self.update_effective_gain();
    }

    /// Enables or disables polarity inversion (`-1.0` multiplier).
    pub fn set_invert_phase(&mut self, invert_phase: bool) {
        self.invert_phase = invert_phase;
        self.update_effective_gain();
    }

    /// Enables or disables output muting (`0.0` output).
    pub fn set_mute(&mut self, mute: bool) {
        self.mute = mute;
        self.update_effective_gain();
    }

    #[inline]
    fn update_effective_gain(&mut self) {
        self.effective_gain =
            compute_effective_gain(self.gain_linear, self.invert_phase, self.mute);
    }

    /// Processes a single mono sample with gain, polarity inversion, and mute (`NaN`/inf -> `0.0`).
    #[inline]
    pub fn process_sample(&self, input: f32) -> f32 {
        if self.mute || !input.is_finite() || input == 0.0 {
            return 0.0;
        }
        sanitize_sample(input * self.effective_gain)
    }

    /// Processes a mono sample buffer in place without allocating.
    pub fn process_block(&self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl Default for GainStage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::GainStage;
    use crate::math::abs_f32;

    #[test]
    fn test_gain_stage_defaults_clamping_and_setters() {
        let mut stage = GainStage::new();
        assert_eq!(stage, GainStage::default());
        assert_eq!(stage.gain_db(), 0.0);
        assert_eq!(stage.gain_linear(), 1.0);
        assert!(!stage.is_phase_inverted());
        assert!(!stage.is_muted());

        for (raw, expected) in [
            (-120.0_f32, -60.0_f32),
            (f32::NEG_INFINITY, -60.0),
            (-0.0, 0.0),
            (48.0, 24.0),
            (f32::INFINITY, 24.0),
            (f32::NAN, 0.0),
            (-6.0, -6.0),
            (12.5, 12.5),
        ] {
            let built = GainStage::with_gain_db(raw);
            assert_eq!(built.gain_db().to_bits(), expected.to_bits());
            stage.set_gain_db(raw);
            assert_eq!(stage.gain_db().to_bits(), expected.to_bits());
        }

        stage.set_invert_phase(true);
        assert!(stage.is_phase_inverted());
        stage.set_mute(true);
        assert!(stage.is_muted());
    }

    #[test]
    fn test_gain_stage_unity_and_db_scaling() {
        let unity = GainStage::new();
        for x in [-0.85_f32, -0.25, 0.0, 0.375, 0.9] {
            assert_eq!(unity.process_sample(x).to_bits(), x.to_bits());
        }

        let boost = GainStage::with_gain_db(6.0);
        assert!(abs_f32(boost.gain_linear() - 1.995_262_3) < 2e-3);
        assert_eq!(boost.process_sample(0.25), 0.25 * boost.gain_linear());

        let cut = GainStage::with_gain_db(-6.0);
        assert!(abs_f32(cut.gain_linear() - 0.501_187_2) < 2e-3);
        assert_eq!(cut.process_sample(-0.8), -0.8 * cut.gain_linear());

        let min_stage = GainStage::with_gain_db(-60.0);
        let max_stage = GainStage::with_gain_db(24.0);
        assert!(abs_f32(min_stage.gain_linear() - 0.001) < 1e-4);
        assert!(abs_f32(max_stage.gain_linear() - 15.848_932) < 2e-2);
    }

    #[test]
    fn test_gain_stage_phase_invert_mute_and_non_finite() {
        let mut stage = GainStage::new();
        stage.set_invert_phase(true);
        assert_eq!(stage.process_sample(0.6), -0.6);
        assert_eq!(stage.process_sample(-0.25), 0.25);
        assert_eq!(stage.process_sample(0.0).to_bits(), 0);

        stage.set_gain_db(6.0);
        assert_eq!(stage.process_sample(0.25), -0.25 * stage.gain_linear());

        stage.set_mute(true);
        assert_eq!(stage.process_sample(0.5).to_bits(), 0);
        assert_eq!(stage.process_sample(-0.9).to_bits(), 0);

        stage.set_mute(false);
        assert_eq!(stage.process_sample(0.25), -0.25 * stage.gain_linear());

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0] {
            assert_eq!(stage.process_sample(bad).to_bits(), 0);
        }
        assert_eq!(GainStage::with_gain_db(24.0).process_sample(f32::MAX), 0.0);
    }

    #[test]
    fn test_gain_stage_process_block_parity() {
        let input = [0.75, -0.4, f32::NAN, 0.0, f32::INFINITY, -0.0, 0.2];
        for (gain_db, invert, mute) in [
            (0.0, false, false),
            (6.0, true, false),
            (-6.0, false, true),
            (-12.0, true, false),
        ] {
            let mut stage = GainStage::with_gain_db(gain_db);
            stage.set_invert_phase(invert);
            stage.set_mute(mute);
            let mut block = input;
            stage.process_block(&mut block);
            for i in 0..input.len() {
                assert_eq!(block[i].to_bits(), stage.process_sample(input[i]).to_bits());
            }
            stage.process_block(&mut []);
        }
    }

    #[test]
    fn non_finite_input_and_mute_produce_zero() {
        let mut stage = GainStage::with_gain_db(6.0);
        assert_eq!(stage.process_sample(f32::NAN), 0.0);
        assert_eq!(stage.process_sample(f32::INFINITY), 0.0);
        stage.set_mute(true);
        assert_eq!(stage.process_sample(0.75), 0.0);
    }

    #[test]
    fn phase_inversion_flips_signal_polarity() {
        let mut stage = GainStage::with_gain_db(0.0);
        let normal = stage.process_sample(0.42);
        stage.set_invert_phase(true);
        let inverted = stage.process_sample(0.42);
        assert!((normal + inverted).abs() < 1e-6);
    }
}
