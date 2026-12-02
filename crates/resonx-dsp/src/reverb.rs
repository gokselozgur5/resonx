//! Zero-allocation no_std stereo Schroeder reverb network.

const MAX_COMB_LEN: usize = 1408;
const MAX_ALLPASS_LEN: usize = 600;
const ALLPASS_FEEDBACK: f32 = 0.5;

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
