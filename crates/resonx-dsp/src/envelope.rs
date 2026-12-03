//! Click-free ADSR envelope generator and low-frequency modulation oscillator (LFO).

use crate::math::clamp_f32;

/// ADSR envelope generator state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Zero-allocation, click-free ADSR envelope generator.
#[derive(Debug, Clone)]
pub struct AdsrEnvelope {
    sample_rate: f32,
    stage: EnvelopeStage,
    current_level: f32,
    attack_sec: f32,
    decay_sec: f32,
    sustain_lvl: f32,
    release_sec: f32,
}

impl AdsrEnvelope {
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = if sample_rate.is_finite() {
            sample_rate.max(1.0)
        } else {
            44100.0
        };
        Self {
            sample_rate,
            stage: EnvelopeStage::Idle,
            current_level: 0.0,
            attack_sec: 0.01,
            decay_sec: 0.1,
            sustain_lvl: 0.7,
            release_sec: 0.2,
        }
    }

    pub fn set_attack(&mut self, sec: f32) {
        if sec.is_finite() {
            self.attack_sec = clamp_f32(sec, 0.001, 10.0);
        }
    }

    pub fn set_decay(&mut self, sec: f32) {
        if sec.is_finite() {
            self.decay_sec = clamp_f32(sec, 0.001, 10.0);
        }
    }

    pub fn set_sustain(&mut self, lvl: f32) {
        if lvl.is_finite() {
            self.sustain_lvl = clamp_f32(lvl, 0.0, 1.0);
        }
    }

    pub fn set_release(&mut self, sec: f32) {
        if sec.is_finite() {
            self.release_sec = clamp_f32(sec, 0.001, 10.0);
        }
    }

    pub fn gate_on(&mut self) {
        self.stage = EnvelopeStage::Attack;
    }

    pub fn gate_off(&mut self) {
        if self.stage != EnvelopeStage::Idle {
            self.stage = EnvelopeStage::Release;
        }
    }

    pub fn reset(&mut self) {
        self.stage = EnvelopeStage::Idle;
        self.current_level = 0.0;
    }

    pub fn stage(&self) -> EnvelopeStage {
        self.stage
    }

    pub fn is_active(&self) -> bool {
        self.stage != EnvelopeStage::Idle
    }

    pub fn next_sample(&mut self) -> f32 {
        match self.stage {
            EnvelopeStage::Idle => self.current_level = 0.0,
            EnvelopeStage::Attack => {
                let step = 1.0 / (self.attack_sec * self.sample_rate);
                self.current_level += step;
                if self.current_level >= 1.0 {
                    self.current_level = 1.0;
                    self.stage = EnvelopeStage::Decay;
                }
            }
            EnvelopeStage::Decay => {
                let step = 1.0 / (self.decay_sec * self.sample_rate);
                self.current_level -= step;
                if self.current_level <= self.sustain_lvl {
                    self.current_level = self.sustain_lvl;
                    self.stage = EnvelopeStage::Sustain;
                }
            }
            EnvelopeStage::Sustain => self.current_level = self.sustain_lvl,
            EnvelopeStage::Release => {
                let step = 1.0 / (self.release_sec * self.sample_rate);
                self.current_level -= step;
                if self.current_level <= 0.0 {
                    self.current_level = 0.0;
                    self.stage = EnvelopeStage::Idle;
                }
            }
        }
        self.current_level
    }
}

use crate::math::{fast_sin, TAU};

/// Low Frequency Oscillator (LFO) for parameter modulation.
#[derive(Debug, Clone)]
pub struct Lfo {
    sample_rate: f32,
    freq_hz: f32,
    phase: f32,
}

impl Lfo {
    pub fn new(sample_rate: f32) -> Self {
        let sample_rate = if sample_rate.is_finite() {
            sample_rate.max(1.0)
        } else {
            44100.0
        };
        Self {
            sample_rate,
            freq_hz: 1.0,
            phase: 0.0,
        }
    }

    pub fn set_frequency(&mut self, freq: f32) {
        self.freq_hz = clamp_f32(freq, 0.01, 50.0);
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn next_sample(&mut self) -> f32 {
        let val = fast_sin(self.phase * TAU);
        let dt = self.freq_hz / self.sample_rate;
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        val
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adsr_stages_and_return_to_zero() {
        let mut env = AdsrEnvelope::new(1000.0); // 1ms per sample
        env.set_attack(0.01); // 10 samples
        env.set_decay(0.01); // 10 samples
        env.set_sustain(0.5);
        env.set_release(0.01); // 10 samples

        assert_eq!(env.stage(), EnvelopeStage::Idle);
        assert_eq!(env.next_sample(), 0.0);

        env.gate_on();
        assert_eq!(env.stage(), EnvelopeStage::Attack);

        // Run through attack
        for _ in 0..10 {
            env.next_sample();
        }
        assert_eq!(env.stage(), EnvelopeStage::Decay);

        // Run through decay
        for _ in 0..10 {
            env.next_sample();
        }
        assert_eq!(env.stage(), EnvelopeStage::Sustain);
        assert!((env.next_sample() - 0.5).abs() < 1e-4);

        // Note off -> release
        env.gate_off();
        assert_eq!(env.stage(), EnvelopeStage::Release);
        for _ in 0..12 {
            env.next_sample();
        }
        assert_eq!(env.stage(), EnvelopeStage::Idle);
        assert_eq!(env.next_sample(), 0.0);
    }

    #[test]
    fn test_lfo_bounded() {
        let mut lfo = Lfo::new(44100.0);
        lfo.set_frequency(5.0);
        for _ in 0..1000 {
            let s = lfo.next_sample();
            assert!((-1.0..=1.0).contains(&s));
        }
    }

    #[test]
    fn test_adsr_clamping_and_idle_gate_off() {
        let mut env = AdsrEnvelope::new(0.0);
        assert_eq!(env.sample_rate, 1.0);
        assert!(!env.is_active());

        env.gate_off();
        assert_eq!(env.stage(), EnvelopeStage::Idle);

        env.set_attack(-5.0);
        env.set_decay(99.0);
        env.set_sustain(2.5);
        env.set_release(0.0);
        assert_eq!(env.attack_sec, 0.001);
        assert_eq!(env.decay_sec, 10.0);
        assert_eq!(env.sustain_lvl, 1.0);
        assert_eq!(env.release_sec, 0.001);
    }

    #[test]
    fn test_adsr_retrigger_during_release_is_click_free() {
        let mut env = AdsrEnvelope::new(1000.0);
        env.set_attack(0.002);
        env.set_decay(0.002);
        env.set_sustain(0.8);
        env.set_release(0.01);

        env.gate_on();
        for _ in 0..5 {
            env.next_sample();
        }
        assert_eq!(env.stage(), EnvelopeStage::Sustain);
        assert!(env.is_active());

        env.gate_off();
        let rel_lvl = env.next_sample();
        assert_eq!(env.stage(), EnvelopeStage::Release);
        assert!(rel_lvl > 0.0 && rel_lvl < 0.8);

        env.gate_on();
        assert_eq!(env.stage(), EnvelopeStage::Attack);
        let retriggered = env.next_sample();
        assert!(retriggered > rel_lvl);
    }

    #[test]
    fn test_lfo_clamping_and_period_accuracy() {
        let mut lfo = Lfo::new(-100.0);
        assert_eq!(lfo.sample_rate, 1.0);

        lfo.set_frequency(0.0);
        assert_eq!(lfo.freq_hz, 0.01);
        lfo.set_frequency(200.0);
        assert_eq!(lfo.freq_hz, 50.0);

        let mut cycle_lfo = Lfo::new(100.0);
        cycle_lfo.set_frequency(1.0);
        let s0 = cycle_lfo.next_sample();
        assert!(s0.abs() < 1e-4);

        for _ in 0..24 {
            cycle_lfo.next_sample();
        }
        let s_quarter = cycle_lfo.next_sample();
        assert!((s_quarter - 1.0).abs() < 0.02);

        for _ in 0..74 {
            cycle_lfo.next_sample();
        }
        let s_wrap = cycle_lfo.next_sample();
        assert!(s_wrap.abs() < 1e-4);
    }

    #[test]
    fn test_adsr_zero_sustain_and_rapid_gate_off() {
        let mut env = AdsrEnvelope::new(1000.0);
        env.set_attack(0.005);
        env.set_decay(0.005);
        env.set_sustain(0.0);
        env.set_release(0.005);

        env.gate_on();
        for _ in 0..3 {
            env.next_sample();
        }
        assert_eq!(env.stage(), EnvelopeStage::Attack);

        env.gate_off();
        assert_eq!(env.stage(), EnvelopeStage::Release);
        for _ in 0..10 {
            env.next_sample();
        }
        assert_eq!(env.stage(), EnvelopeStage::Idle);
        assert_eq!(env.next_sample(), 0.0);
    }

    #[test]
    fn test_lfo_frequency_change_keeps_bounded_output() {
        let mut lfo = Lfo::new(44100.0);
        lfo.set_frequency(2.0);
        for _ in 0..200 {
            let s = lfo.next_sample();
            assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
        }
        lfo.set_frequency(25.0);
        for _ in 0..200 {
            let s = lfo.next_sample();
            assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
        }
    }

    #[test]
    fn test_adsr_non_finite_parameter_clamping() {
        let mut env = AdsrEnvelope::new(f32::NAN);
        env.set_attack(f32::NAN);
        env.set_decay(f32::INFINITY);
        env.set_sustain(f32::NEG_INFINITY);
        env.set_release(f32::NAN);
        env.gate_on();
        for _ in 0..10 {
            let s = env.next_sample();
            assert!(s.is_finite() && (0.0..=1.0).contains(&s));
        }
    }

    #[test]
    fn test_adsr_early_note_off_enters_release() {
        let mut env = AdsrEnvelope::new(44100.0);
        env.set_attack(0.1);
        env.set_decay(0.1);
        env.set_sustain(0.5);
        env.set_release(0.01);
        env.gate_on();
        let mut peak = 0.0_f32;
        for _ in 0..20 {
            peak = env.next_sample();
        }
        assert!(peak > 0.0 && peak < 1.0);
        env.gate_off();
        assert_eq!(env.stage(), EnvelopeStage::Release);
        assert!(env.next_sample() <= peak);
    }

    #[test]
    fn test_lfo_non_finite_frequency_clamping() {
        let mut lfo = Lfo::new(f32::NAN);
        lfo.set_frequency(f32::INFINITY);
        for _ in 0..16 {
            let s = lfo.next_sample();
            assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
        }
    }

    #[test]
    fn test_adsr_sustain_clamping_bounds() {
        let mut env = AdsrEnvelope::new(48000.0);
        env.set_attack(0.0);
        env.set_decay(0.0);
        env.set_sustain(2.5);
        env.gate_on();
        let val = env.next_sample();
        assert!((0.0..=1.0).contains(&val));
    }

    #[test]
    fn test_adsr_zero_time_attack_and_release() {
        let mut env = AdsrEnvelope::new(48000.0);
        env.set_attack(0.0);
        env.set_release(0.0);
        env.gate_on();
        assert!(env.next_sample().is_finite());
        env.gate_off();
        for _ in 0..8 {
            assert!(env.next_sample().is_finite());
        }
    }

    #[test]
    fn test_adsr_reset_returns_to_idle() {
        let mut env = AdsrEnvelope::new(48000.0);
        env.gate_on();
        let _ = env.next_sample();
        env.reset();
        assert_eq!(env.stage(), EnvelopeStage::Idle);
        assert_eq!(env.next_sample(), 0.0);
    }

    #[test]
    fn test_lfo_reset_restores_initial_phase() {
        let mut lfo = Lfo::new(48000.0);
        lfo.set_frequency(5.0);
        let first: Vec<f32> = (0..16).map(|_| lfo.next_sample()).collect();
        lfo.reset();
        let second: Vec<f32> = (0..16).map(|_| lfo.next_sample()).collect();
        assert_eq!(first, second);
    }
}
