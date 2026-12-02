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
}
