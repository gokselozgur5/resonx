//! Zero-allocation no_std stereo Schroeder reverb network.

use crate::math::clamp_f32;

const MAX_COMB_LEN: usize = 1408;
const MAX_ALLPASS_LEN: usize = 600;
const ALLPASS_FEEDBACK: f32 = 0.5;
const STEREO_SPREAD: usize = 23;
const COMB_TUNINGS: [usize; 4] = [1116, 1188, 1277, 1356];
const ALLPASS_TUNINGS: [usize; 2] = [556, 441];
const MAX_ROOM_SIZE: f32 = 0.98;
const DEFAULT_ROOM_SIZE: f32 = 0.75;
const DEFAULT_DAMPING: f32 = 0.25;
const DEFAULT_MIX: f32 = 0.3;

#[inline]
fn sanitize_param(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_nan() {
        fallback
    } else if value.is_infinite() {
        if value.is_sign_positive() {
            max
        } else {
            min
        }
    } else {
        clamp_f32(value, min, max)
    }
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
struct DampedComb {
    buffer: [f32; MAX_COMB_LEN],
    len: usize,
    idx: usize,
    filter_store: f32,
}

impl DampedComb {
    fn new(len: usize) -> Self {
        Self {
            buffer: [0.0; MAX_COMB_LEN],
            len: len.clamp(1, MAX_COMB_LEN),
            idx: 0,
            filter_store: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.idx = 0;
        self.filter_store = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damping: f32) -> f32 {
        let output = self.buffer[self.idx];
        self.filter_store = output * (1.0 - damping) + self.filter_store * damping;
        self.buffer[self.idx] = sanitize_sample(input + self.filter_store * feedback);
        self.idx = (self.idx + 1) % self.len;
        output
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Allpass {
    buffer: [f32; MAX_ALLPASS_LEN],
    len: usize,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buffer: [0.0; MAX_ALLPASS_LEN],
            len: len.clamp(1, MAX_ALLPASS_LEN),
            idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.idx = 0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.idx];
        let feed = sanitize_sample(input + delayed * ALLPASS_FEEDBACK);
        self.buffer[self.idx] = feed;
        self.idx = (self.idx + 1) % self.len;
        delayed - feed * ALLPASS_FEEDBACK
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ReverbChannel {
    combs: [DampedComb; 4],
    allpasses: [Allpass; 2],
}

impl ReverbChannel {
    fn new(spread: usize) -> Self {
        Self {
            combs: COMB_TUNINGS.map(|len| DampedComb::new(len + spread)),
            allpasses: ALLPASS_TUNINGS.map(|len| Allpass::new(len + spread)),
        }
    }

    fn reset(&mut self) {
        for comb in &mut self.combs {
            comb.reset();
        }
        for allpass in &mut self.allpasses {
            allpass.reset();
        }
    }

    #[inline]
    fn process(&mut self, input: f32, room_size: f32, damping: f32) -> f32 {
        let mut sum = 0.0;
        for comb in &mut self.combs {
            sum += comb.process(input, room_size, damping);
        }
        let mut out = sum * 0.25;
        for allpass in &mut self.allpasses {
            out = allpass.process(out);
        }
        out
    }
}

/// Fixed-capacity zero-allocation stereo Schroeder/Freeverb reverb processor.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoReverb {
    left: ReverbChannel,
    right: ReverbChannel,
    room_size: f32,
    damping: f32,
    mix: f32,
}

impl StereoReverb {
    /// Creates a stereo reverb with balanced room size, damping, and wet mix defaults.
    pub fn new() -> Self {
        Self {
            left: ReverbChannel::new(0),
            right: ReverbChannel::new(STEREO_SPREAD),
            room_size: DEFAULT_ROOM_SIZE,
            damping: DEFAULT_DAMPING,
            mix: DEFAULT_MIX,
        }
    }

    /// Returns the feedback room size parameter in `0.0..=0.98`.
    pub fn room_size(&self) -> f32 {
        self.room_size
    }

    /// Returns the high-frequency damping factor in `0.0..=1.0`.
    pub fn damping(&self) -> f32 {
        self.damping
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }

    /// Sets room size clamped to `0.0..=0.98`, defaulting on `NaN`.
    pub fn set_room_size(&mut self, room_size: f32) {
        self.room_size = sanitize_param(room_size, 0.0, MAX_ROOM_SIZE, DEFAULT_ROOM_SIZE);
    }

    /// Sets damping factor clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_damping(&mut self, damping: f32) {
        self.damping = sanitize_param(damping, 0.0, 1.0, DEFAULT_DAMPING);
    }

    /// Sets dry/wet mix clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_mix(&mut self, mix: f32) {
        self.mix = sanitize_param(mix, 0.0, 1.0, DEFAULT_MIX);
    }

    /// Clears all internal comb and allpass buffers without altering parameters.
    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    /// Processes one stereo frame through the damped comb and allpass banks.
    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let wet_l = self.left.process(in_l, self.room_size, self.damping);
        let wet_r = self.right.process(in_r, self.room_size, self.damping);
        let dry = 1.0 - self.mix;
        (in_l * dry + wet_l * self.mix, in_r * dry + wet_r * self.mix)
    }

    /// Processes stereo audio buffers in place without allocating.
    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            (*l, *r) = self.process_frame(*l, *r);
        }
    }
}

impl Default for StereoReverb {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stereo_reverb_parameter_clamping_and_non_finite() {
        let mut reverb = StereoReverb::default();
        assert_eq!(reverb.room_size(), 0.75);
        assert_eq!(reverb.damping(), 0.25);
        assert_eq!(reverb.mix(), 0.3);

        reverb.set_room_size(-0.5);
        assert_eq!(reverb.room_size(), 0.0);
        reverb.set_room_size(1.5);
        assert_eq!(reverb.room_size(), 0.98);
        reverb.set_room_size(f32::INFINITY);
        assert_eq!(reverb.room_size(), 0.98);
        reverb.set_room_size(f32::NEG_INFINITY);
        assert_eq!(reverb.room_size(), 0.0);
        reverb.set_room_size(f32::NAN);
        assert_eq!(reverb.room_size(), 0.75);

        reverb.set_damping(-1.0);
        assert_eq!(reverb.damping(), 0.0);
        reverb.set_damping(f32::INFINITY);
        assert_eq!(reverb.damping(), 1.0);
        reverb.set_damping(f32::NAN);
        assert_eq!(reverb.damping(), 0.25);

        reverb.set_mix(-0.2);
        assert_eq!(reverb.mix(), 0.0);
        reverb.set_mix(f32::INFINITY);
        assert_eq!(reverb.mix(), 1.0);
        reverb.set_mix(f32::NAN);
        assert_eq!(reverb.mix(), 0.3);

        let (l, r) = reverb.process_frame(f32::NAN, f32::INFINITY);
        assert_eq!((l, r), (0.0, 0.0));
    }

    fn tail_energy(room_size: f32, damping: f32) -> f32 {
        let mut reverb = StereoReverb::new();
        reverb.set_room_size(room_size);
        reverb.set_damping(damping);
        reverb.set_mix(1.0);
        let _ = reverb.process_frame(1.0, 1.0);
        (1..=6000)
            .map(|frame| {
                let (l, r) = reverb.process_frame(0.0, 0.0);
                assert!(l.is_finite() && r.is_finite());
                if frame >= 2200 {
                    l * l + r * r
                } else {
                    0.0
                }
            })
            .sum()
    }

    #[test]
    fn test_stereo_reverb_impulse_tail_decay_and_damping() {
        let mut reverb = StereoReverb::new();
        reverb.set_room_size(0.8);
        reverb.set_damping(0.0);
        reverb.set_mix(1.0);
        assert_eq!(reverb.process_frame(1.0, 1.0), (0.0, 0.0));

        let (mut early, mut late) = (0.0_f32, 0.0_f32);
        for frame in 1..=8000 {
            let (l, r) = reverb.process_frame(0.0, 0.0);
            assert!(l.is_finite() && r.is_finite() && l.abs() < 2.0 && r.abs() < 2.0);
            let e = l * l + r * r;
            if (1100..2600).contains(&frame) {
                early += e;
            } else if frame >= 6000 {
                late += e;
            }
        }
        assert!(
            early > 0.05 && late > 0.0 && late < early * 0.5,
            "expected decay: early={early}, late={late}"
        );
        assert!(tail_energy(0.9, 0.2) > tail_energy(0.3, 0.2));
        let bright = tail_energy(0.85, 0.0);
        let dark = tail_energy(0.85, 0.8);
        assert!(dark < bright * 0.5, "bright={bright}, dark={dark}");
    }

    #[test]
    fn test_stereo_reverb_decorrelation_and_zero_silence() {
        let mut reverb = StereoReverb::new();
        reverb.set_room_size(0.9);
        reverb.set_mix(1.0);
        for _ in 0..2048 {
            assert_eq!(reverb.process_frame(0.0, -0.0), (0.0, 0.0));
        }

        let _ = reverb.process_frame(1.0, 1.0);
        let mut max_diff = 0.0_f32;
        for _ in 0..2048 {
            let (l, r) = reverb.process_frame(0.0, 0.0);
            max_diff = max_diff.max((l - r).abs());
        }
        assert!(max_diff > 0.05, "expected stereo decorrelation: {max_diff}");
    }

    #[test]
    fn test_stereo_reverb_reset_and_block_parity() {
        let mut frame_verb = StereoReverb::new();
        frame_verb.set_room_size(0.85);
        frame_verb.set_damping(0.3);
        frame_verb.set_mix(0.6);
        let mut block_verb = frame_verb.clone();

        let mut left = [1.0, f32::NAN, -0.5, 0.25, 0.0, f32::INFINITY];
        let mut right = [0.0, -0.5, 0.5, f32::NEG_INFINITY];
        let (mut exp_l, mut exp_r) = (left, right);
        for (l, r) in exp_l.iter_mut().zip(exp_r.iter_mut()) {
            (*l, *r) = frame_verb.process_frame(*l, *r);
        }
        block_verb.process_block(&mut left, &mut right);
        assert_eq!(&left[..4], &exp_l[..4]);
        assert_eq!(right, exp_r);
        assert_eq!((left[4], left[5]), (0.0, f32::INFINITY));

        for _ in 0..1500 {
            let _ = block_verb.process_frame(0.0, 0.0);
        }
        block_verb.reset();
        for _ in 0..2048 {
            assert_eq!(block_verb.process_frame(0.0, 0.0), (0.0, 0.0));
        }
    }

    #[test]
    fn test_stereo_reverb_zero_mix_bypass() {
        let mut verb = StereoReverb::new(48_000.0);
        verb.set_mix(0.0);
        for i in 0..32 {
            let l = (i as f32 * 0.1).sin();
            let r = (i as f32 * 0.1).cos();
            let (out_l, out_r) = verb.process_frame(l, r);
            assert!((out_l - l).abs() < 1e-6);
            assert!((out_r - r).abs() < 1e-6);
        }
    }

    #[test]
    fn test_stereo_reverb_non_finite_input_safety() {
        let mut verb = StereoReverb::new(48_000.0);
        for (l, r) in [(f32::NAN, 0.25), (0.25, f32::INFINITY), (f32::NEG_INFINITY, f32::NAN)] {
            let (out_l, out_r) = verb.process_frame(l, r);
            assert!(out_l.is_finite() && out_r.is_finite());
        }
        let (rec_l, rec_r) = verb.process_frame(0.1, -0.1);
        assert!(rec_l.is_finite() && rec_r.is_finite());
    }
}
