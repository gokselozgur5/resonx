//! Virtual analog zero-delay feedback (ZDF) and state-variable filters.

use crate::math::{clamp_f32, fast_tanh, PI};

/// 4-pole Zero-Delay Feedback (ZDF) Moog Ladder Filter.
///
/// Features 24dB/octave low-pass response with non-linear saturation drive
/// and bounded resonance feedback up to self-oscillation.
#[derive(Debug, Clone)]
pub struct MoogLadderFilter {
    sample_rate: f32,
    cutoff_hz: f32,
    resonance: f32,
    drive: f32,
    s: [f32; 4],
}

impl MoogLadderFilter {
    /// Creates a new Moog ladder filter at specified sample rate.
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() { sample_rate.max(1.0) } else { 44100.0 };
        Self {
            sample_rate: sr,
            cutoff_hz: 1000.0,
            resonance: 0.1,
            drive: 1.0,
            s: [0.0; 4],
        }
    }

    /// Sets cutoff frequency in Hertz clamped between 10 Hz and Nyquist.
    pub fn set_cutoff(&mut self, cutoff: f32) {
        let safe_cutoff = if cutoff.is_finite() { cutoff } else { 1000.0 };
        self.cutoff_hz = clamp_f32(safe_cutoff, 10.0, self.sample_rate * 0.49);
    }

    /// Sets filter resonance in range `0.0..0.98`.
    pub fn set_resonance(&mut self, res: f32) {
        self.resonance = clamp_f32(res, 0.0, 0.98);
    }

    /// Sets drive amount (`1.0` = normal clean, `> 1.0` = warm saturation).
    pub fn set_drive(&mut self, drive: f32) {
        let safe_drive = if drive.is_finite() { drive } else { 1.0 };
        self.drive = clamp_f32(safe_drive, 0.1, 10.0);
    }

    /// Resets internal filter state.
    pub fn reset(&mut self) {
        self.s = [0.0; 4];
    }

    /// Processes one audio sample through the 4-pole ladder filter.
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let input = if input.is_finite() { input } else { 0.0 };
        let driven_input = fast_tanh(input * self.drive);
        let g = fast_tanh(PI * self.cutoff_hz / self.sample_rate);
        let k = 4.0 * self.resonance;

        // Feedback estimation with linear solver
        let g1 = g / (1.0 + g);
        let g1_4 = g1 * g1 * g1 * g1;
        let s_sum = self.s[0] * (g1 * g1 * g1) + self.s[1] * (g1 * g1) + self.s[2] * g1 + self.s[3];
        let u = (driven_input - k * s_sum) / (1.0 + k * g1_4);

        let mut current_in = u;
        for stage in &mut self.s {
            let v = (current_in - *stage) * g / (1.0 + g);
            let y = v + *stage;
            *stage = y + v;
            current_in = y;
        }

        clamp_f32(current_in, -2.0, 2.0)
    }
}

/// Multi-mode State Variable Filter (SVF) outputs.
#[derive(Debug, Clone, Copy, Default)]
pub struct SvfOutput {
    pub lowpass: f32,
    pub bandpass: f32,
    pub highpass: f32,
    pub notch: f32,
}

/// Zero-delay feedback State Variable Filter (SVF).
#[derive(Debug, Clone)]
pub struct StateVariableFilter {
    sample_rate: f32,
    cutoff_hz: f32,
    resonance: f32,
    ic1eq: f32,
    ic2eq: f32,
}

impl StateVariableFilter {
    /// Creates a new SVF at specified sample rate.
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() { sample_rate.max(1.0) } else { 44100.0 };
        Self {
            sample_rate: sr,
            cutoff_hz: 1000.0,
            resonance: 0.5,
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    /// Sets cutoff frequency in Hertz.
    pub fn set_cutoff(&mut self, cutoff: f32) {
        let safe_cutoff = if cutoff.is_finite() { cutoff } else { 1000.0 };
        self.cutoff_hz = clamp_f32(safe_cutoff, 10.0, self.sample_rate * 0.49);
    }

    /// Sets Q/resonance factor (0.0 = critically damped, 1.0 = sharp peak).
    pub fn set_resonance(&mut self, res: f32) {
        self.resonance = clamp_f32(res, 0.0, 0.99);
    }

    /// Resets internal integrator state.
    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    /// Processes an input sample and computes LP, BP, HP, and Notch outputs.
    pub fn process_sample(&mut self, input: f32) -> SvfOutput {
        let input = if input.is_finite() { input } else { 0.0 };
        let g = fast_tanh(PI * self.cutoff_hz / self.sample_rate);
        let k = 2.0 * (1.0 - self.resonance);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;

        SvfOutput {
            lowpass: v2,
            bandpass: v1,
            highpass: input - k * v1 - v2,
            notch: input - k * v1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_moog_attenuation_and_finite() {
        let mut filter = MoogLadderFilter::new(44100.0);
        filter.set_cutoff(500.0);
        filter.set_resonance(0.8);
        filter.set_drive(1.2);

        // Process a low frequency sine wave (100 Hz)
        let mut low_energy = 0.0_f32;
        for i in 0..1000 {
            let t = (i as f32) / 44100.0;
            let low_in = (t * 100.0 * 2.0 * PI).sin();
            let out_low = filter.process_sample(low_in);
            assert!(!out_low.is_nan() && out_low.is_finite());
            low_energy += out_low * out_low;
        }

        filter.reset();

        // Process a high frequency sine wave (5000 Hz)
        let mut high_energy = 0.0_f32;
        for i in 0..1000 {
            let t = (i as f32) / 44100.0;
            let high_in = (t * 5000.0 * 2.0 * PI).sin();
            let out_high = filter.process_sample(high_in);
            assert!(!out_high.is_nan() && out_high.is_finite());
            high_energy += out_high * out_high;
        }

        assert!(
            low_energy > high_energy * 2.0,
            "Low-pass filter must pass low frequencies ({low_energy}) significantly more than high ({high_energy})"
        );
    }

    #[test]
    fn test_svf_multi_outputs() {
        let mut svf = StateVariableFilter::new(44100.0);
        svf.set_cutoff(1000.0);
        svf.set_resonance(0.5);

        for _ in 0..100 {
            let out = svf.process_sample(0.5);
            assert!(!out.lowpass.is_nan());
            assert!(!out.bandpass.is_nan());
            assert!(!out.highpass.is_nan());
            assert!(!out.notch.is_nan());
        }
    }

    #[test]
    fn test_moog_clamping_reset_and_zero_input_silence() {
        let filter = MoogLadderFilter::new(0.0);
        assert_eq!(filter.sample_rate, 1.0);

        let mut f = MoogLadderFilter::new(44100.0);
        f.set_cutoff(-10.0);
        assert_eq!(f.cutoff_hz, 10.0);
        f.set_cutoff(100_000.0);
        assert_eq!(f.cutoff_hz, 44100.0 * 0.49);

        f.set_resonance(-1.0);
        assert_eq!(f.resonance, 0.0);
        f.set_resonance(2.0);
        assert_eq!(f.resonance, 0.98);

        f.set_drive(0.0);
        assert_eq!(f.drive, 0.1);
        f.set_drive(50.0);
        assert_eq!(f.drive, 10.0);

        for _ in 0..32 {
            assert_eq!(f.process_sample(0.0), 0.0);
        }

        let first = f.process_sample(1.0);
        f.process_sample(0.5);
        f.reset();
        assert_eq!(f.process_sample(1.0), first);
    }

    #[test]
    fn test_svf_clamping_reset_and_mode_separation() {
        let mut svf = StateVariableFilter::new(-48000.0);
        assert_eq!(svf.sample_rate, 1.0);

        svf = StateVariableFilter::new(44100.0);
        svf.set_cutoff(1.0);
        assert_eq!(svf.cutoff_hz, 10.0);
        svf.set_cutoff(90_000.0);
        assert_eq!(svf.cutoff_hz, 44100.0 * 0.49);
        svf.set_resonance(-0.5);
        assert_eq!(svf.resonance, 0.0);
        svf.set_resonance(1.5);
        assert_eq!(svf.resonance, 0.99);

        svf.set_cutoff(1000.0);
        svf.set_resonance(0.5);
        let first = svf.process_sample(1.0);
        svf.process_sample(0.25);
        svf.reset();
        assert_eq!(svf.process_sample(1.0).lowpass, first.lowpass);

        svf.reset();
        let mut lp_low = 0.0_f32;
        let mut hp_low = 0.0_f32;
        for i in 0..1000 {
            let x = ((i as f32 / 44100.0) * 150.0 * 2.0 * PI).sin();
            let out = svf.process_sample(x);
            lp_low += out.lowpass * out.lowpass;
            hp_low += out.highpass * out.highpass;
        }
        assert!(lp_low > hp_low * 4.0);
    }

    #[test]
    fn test_filters_non_finite_parameter_clamping() {
        let mut moog = MoogLadderFilter::new(f32::NAN);
        assert!(moog.sample_rate.is_finite());
        moog.set_cutoff(f32::INFINITY);
        moog.set_resonance(f32::NEG_INFINITY);
        moog.set_drive(f32::NAN);
        assert!(moog.process_sample(0.25).is_finite());

        let mut svf = StateVariableFilter::new(f32::INFINITY);
        svf.set_cutoff(f32::NAN);
        svf.set_resonance(f32::INFINITY);
        let out = svf.process_sample(0.25);
        assert!(out.lowpass.is_finite() && out.bandpass.is_finite() && out.highpass.is_finite());
    }

    #[test]
    fn test_moog_ladder_non_finite_input_safety() {
        let mut moog = MoogLadderFilter::new(44100.0);
        assert!(moog.process_sample(f32::NAN).is_finite());
        assert!(moog.process_sample(f32::INFINITY).is_finite());
        assert!(moog.process_sample(f32::NEG_INFINITY).is_finite());
        assert!(moog.process_sample(0.5).is_finite());
    }

    #[test]
    fn test_state_variable_filter_non_finite_input_safety() {
        let mut svf = StateVariableFilter::new(44100.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let out = svf.process_sample(bad);
            assert!(out.lowpass.is_finite() && out.bandpass.is_finite() && out.highpass.is_finite());
        }
        let recovery = svf.process_sample(0.25);
        assert!(recovery.lowpass.is_finite());
    }

    #[test]
    fn test_svf_reset_clears_state() {
        let mut svf = StateVariableFilter::new(48000.0);
        for _ in 0..16 {
            let _ = svf.process_sample(0.75);
        }
        svf.reset();
        let out = svf.process_sample(0.0);
        assert_eq!(out.lowpass, 0.0);
        assert_eq!(out.bandpass, 0.0);
        assert_eq!(out.highpass, 0.0);
    }

    #[test]
    fn test_svf_cutoff_and_resonance_clamping() {
        let mut svf = StateVariableFilter::new(48000.0);
        svf.set_cutoff(f32::NAN);
        svf.set_resonance(f32::INFINITY);
        let out = svf.process_sample(0.5);
        assert!(out.lowpass.is_finite() && out.bandpass.is_finite() && out.highpass.is_finite());
    }

    #[test]
    fn test_moog_ladder_reset_clears_state() {
        let mut moog = MoogLadderFilter::new(48000.0);
        for _ in 0..16 {
            let _ = moog.process_sample(0.75);
        }
        moog.reset();
        assert_eq!(moog.process_sample(0.0), 0.0);
    }

    #[test]
    fn test_moog_ladder_cutoff_and_resonance_clamping() {
        let mut moog = MoogLadderFilter::new(48000.0);
        moog.set_cutoff(-50.0);
        moog.set_resonance(10.0);
        assert!(moog.process_sample(0.5).is_finite());
    }
}
