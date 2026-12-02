//! Zero-allocation no_std damped feedback comb filter.

use crate::math::{abs_f32, clamp_f32};

const MIN_DELAY_SAMPLES: f32 = 1.0;
const MIN_FEEDBACK: f32 = -0.995;
const MAX_FEEDBACK: f32 = 0.995;
const DEFAULT_FEEDBACK: f32 = 0.7;
const MIN_DAMPING: f32 = 0.0;
const MAX_DAMPING: f32 = 1.0;
const DEFAULT_DAMPING: f32 = 0.2;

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
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && abs_f32(sample) >= 1e-30 {
        sample
    } else {
        0.0
    }
}

#[inline]
fn read_interpolated<const N: usize>(buf: &[f32; N], write_idx: usize, delay: f32) -> f32 {
    let off0 = (delay as usize).min(N - 1);
    let frac = clamp_f32(delay - (off0 as f32), 0.0, 1.0);
    let s0 = buf[(write_idx + N - off0) % N];
    let s1 = buf[(write_idx + N - (off0 + 1).min(N - 1)) % N];
    s0 + (s1 - s0) * frac
}

#[inline]
fn max_delay<const N: usize>() -> f32 {
    N.saturating_sub(1).max(1) as f32
}

#[inline]
fn default_delay<const N: usize>() -> f32 {
    clamp_f32((N / 2) as f32, MIN_DELAY_SAMPLES, max_delay::<N>())
}

/// Fixed-capacity zero-allocation damped feedback comb filter.
#[derive(Debug, Clone, PartialEq)]
pub struct CombFilter<const N: usize> {
    buffer: [f32; N],
    write_idx: usize,
    delay_samples: f32,
    feedback: f32,
    damping: f32,
    filter_store: f32,
}

impl<const N: usize> CombFilter<N> {
    /// Creates a damped comb filter with half-capacity delay, `0.7` feedback, and `0.2` damping.
    pub fn new() -> Self {
        Self {
            buffer: [0.0; N],
            write_idx: 0,
            delay_samples: default_delay::<N>(),
            feedback: DEFAULT_FEEDBACK,
            damping: DEFAULT_DAMPING,
            filter_store: 0.0,
        }
    }

    /// Returns the delay length in samples (`1.0..=(N - 1).max(1)`).
    pub fn delay_samples(&self) -> f32 {
        self.delay_samples
    }

    /// Returns the feedback gain in `-0.995..=0.995`.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the high-frequency damping factor in `0.0..=1.0`.
    pub fn damping(&self) -> f32 {
        self.damping
    }

    /// Sets fractional delay length clamped to `1.0..=(N - 1).max(1)`, defaulting on `NaN`.
    pub fn set_delay_samples(&mut self, delay_samples: f32) {
        self.delay_samples = sanitize_param(
            delay_samples,
            MIN_DELAY_SAMPLES,
            max_delay::<N>(),
            default_delay::<N>(),
        );
    }

    /// Sets feedback gain clamped to `-0.995..=0.995`, defaulting on `NaN`.
    pub fn set_feedback(&mut self, feedback: f32) {
        self.feedback = sanitize_param(feedback, MIN_FEEDBACK, MAX_FEEDBACK, DEFAULT_FEEDBACK);
    }

    /// Sets high-frequency damping factor clamped to `0.0..=1.0`, defaulting on `NaN`.
    pub fn set_damping(&mut self, damping: f32) {
        self.damping = sanitize_param(damping, MIN_DAMPING, MAX_DAMPING, DEFAULT_DAMPING);
    }

    /// Clears the delay buffer and damping filter state without altering parameters.
    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
        self.filter_store = 0.0;
    }

    /// Processes a single mono audio sample through the damped comb filter without allocating.
    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        if N == 0 {
            return 0.0;
        }
        let delayed = if N == 1 {
            self.buffer[0]
        } else {
            read_interpolated(&self.buffer, self.write_idx, self.delay_samples)
        };
        let keep = 1.0 - self.damping;
        self.filter_store = sanitize_sample(delayed * keep + self.filter_store * self.damping);
        self.buffer[self.write_idx] = sanitize_sample(x + self.filter_store * self.feedback);
        self.write_idx = (self.write_idx + 1) % N;
        delayed
    }

    /// Processes a mono audio buffer in place without allocating.
    pub fn process_block(&mut self, block: &mut [f32]) {
        for sample in block.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

impl<const N: usize> Default for CombFilter<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::CombFilter;
    use crate::math::{abs_f32, fast_sin, TAU};

    fn check_param(
        comb: &mut CombFilter<8>,
        set: fn(&mut CombFilter<8>, f32),
        get: fn(&CombFilter<8>) -> f32,
        [lo, hi, def, mid]: [f32; 4],
    ) {
        for (v, exp) in [
            (lo - 5.0, lo),
            (f32::NEG_INFINITY, lo),
            (hi + 5.0, hi),
            (f32::INFINITY, hi),
            (f32::NAN, def),
            (-0.0, if lo <= 0.0 { 0.0 } else { lo }),
            (mid, mid),
        ] {
            set(comb, v);
            assert_eq!(get(comb).to_bits(), exp.to_bits());
        }
    }

    #[test]
    fn test_comb_filter_parameter_clamping_and_non_finite() {
        let mut comb = CombFilter::<8>::default();
        assert_eq!(comb, CombFilter::<8>::new());
        assert_eq!(
            (comb.delay_samples(), comb.feedback(), comb.damping()),
            (4.0, 0.7, 0.2)
        );
        check_param(
            &mut comb,
            CombFilter::set_delay_samples,
            CombFilter::delay_samples,
            [1.0, 7.0, 4.0, 2.5],
        );
        check_param(
            &mut comb,
            CombFilter::set_feedback,
            CombFilter::feedback,
            [-0.995, 0.995, 0.7, -0.5],
        );
        check_param(
            &mut comb,
            CombFilter::set_damping,
            CombFilter::damping,
            [0.0, 1.0, 0.2, 0.65],
        );
    }

    #[test]
    fn test_comb_filter_boundary_capacities_and_impulse_decay() {
        let mut zero = CombFilter::<0>::default();
        zero.set_delay_samples(8.0);
        assert_eq!(zero.delay_samples(), 1.0);
        assert_eq!(zero.process_sample(0.8).to_bits(), 0);

        let mut one = CombFilter::<1>::default();
        one.set_delay_samples(8.0);
        one.set_damping(0.0);
        one.set_feedback(0.5);
        assert_eq!(one.delay_samples(), 1.0);
        assert_eq!(one.process_sample(1.0), 0.0);
        assert_eq!(one.process_sample(0.0), 1.0);
        assert_eq!(one.process_sample(0.0), 0.5);

        let mut frac = CombFilter::<8>::new();
        frac.set_delay_samples(1.25);
        frac.set_feedback(0.0);
        assert_eq!(frac.process_sample(1.0), 0.0);
        assert!(abs_f32(frac.process_sample(0.0) - 0.75) < 1e-6);
        assert!(abs_f32(frac.process_sample(0.0) - 0.25) < 1e-6);

        let mut decay = CombFilter::<8>::new();
        decay.set_delay_samples(4.0);
        decay.set_feedback(0.5);
        decay.set_damping(0.0);
        assert_eq!(decay.process_sample(1.0), 0.0);
        for n in 1..=16 {
            let y = decay.process_sample(0.0);
            let exp = match n {
                4 => 1.0,
                8 => 0.5,
                12 => 0.25,
                16 => 0.125,
                _ => 0.0,
            };
            assert!(abs_f32(y - exp) < 1e-6, "sample {n}: got {y}");
        }
    }

    fn measure_peak(feedback: f32, damping: f32, cycles_per_sample: f32) -> f32 {
        let mut comb = CombFilter::<8>::new();
        comb.set_delay_samples(4.0);
        comb.set_feedback(feedback);
        comb.set_damping(damping);
        let mut peak = 0.0_f32;
        for i in 0..160 {
            let y = comb.process_sample(fast_sin(i as f32 * TAU * cycles_per_sample));
            if i >= 120 {
                peak = peak.max(abs_f32(y));
            }
        }
        peak
    }

    #[test]
    fn test_comb_filter_damping_and_negative_feedback_polarity() {
        let undamped = measure_peak(0.85, 0.0, 0.25);
        let damped = measure_peak(0.85, 0.8, 0.25);
        assert!(undamped > 4.0 && damped < 1.3 && damped < undamped * 0.35);

        let mut neg = CombFilter::<8>::new();
        neg.set_delay_samples(4.0);
        neg.set_feedback(-0.5);
        neg.set_damping(0.0);
        assert_eq!(neg.process_sample(1.0), 0.0);
        for n in 1..=16 {
            let y = neg.process_sample(0.0);
            let exp = match n {
                4 => 1.0,
                8 => -0.5,
                12 => 0.25,
                16 => -0.125,
                _ => 0.0,
            };
            assert!(abs_f32(y - exp) < 1e-6, "sample {n}: got {y}");
        }

        assert!(measure_peak(-0.85, 0.0, 0.25) < 0.65);
        assert!(measure_peak(-0.85, 0.0, 0.125) > 4.0);
    }

    #[test]
    fn test_comb_filter_reset_block_parity_and_zero_input_silence() {
        let mut comb = CombFilter::<8>::new();
        comb.set_delay_samples(3.5);
        comb.set_feedback(0.8);
        comb.set_damping(0.35);
        for _ in 0..16 {
            assert_eq!(comb.process_sample(0.0).to_bits(), 0);
            assert_eq!(comb.process_sample(-0.0).to_bits(), 0);
        }
        let fresh = comb.clone();
        let mut block_comb = comb.clone();
        let mut block = [
            0.6,
            -0.4,
            0.25,
            f32::NAN,
            f32::INFINITY,
            f32::MAX,
            -f32::MAX,
            0.1,
        ];
        let mut expected = block;
        for s in &mut expected {
            *s = comb.process_sample(*s);
            assert!(s.is_finite());
        }
        block_comb.process_block(&mut block);
        for (a, b) in block.iter().zip(expected.iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        assert_eq!(block_comb, comb);

        comb.reset();
        assert_eq!(comb, fresh);
        for _ in 0..16 {
            assert_eq!(comb.process_sample(0.0).to_bits(), 0);
        }

        let mut zero_cap = CombFilter::<0>::new();
        let mut zero_buf = [0.5, f32::NAN];
        zero_cap.process_block(&mut zero_buf);
        assert_eq!(zero_buf, [0.0, 0.0]);
    }
}
