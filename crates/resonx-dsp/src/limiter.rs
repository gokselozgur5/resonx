//! Zero-allocation soft-clipping saturator and master bus ceiling limiter.

/// Zero-allocation hyperbolic tangent saturator and ceiling limiter stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftLimiter {
    drive: f32,
    ceiling: f32,
    mix: f32,
}

impl SoftLimiter {
    /// Creates a limiter with unity drive, full-scale ceiling, and full wet mix.
    pub fn new() -> Self {
        Self {
            drive: 1.0,
            ceiling: 1.0,
            mix: 1.0,
        }
    }

    /// Returns the input saturation drive multiplier.
    pub fn drive(&self) -> f32 {
        self.drive
    }

    /// Returns the output headroom ceiling in `0.01..=1.0`.
    pub fn ceiling(&self) -> f32 {
        self.ceiling
    }

    /// Returns the dry/wet mix ratio in `0.0..=1.0`.
    pub fn mix(&self) -> f32 {
        self.mix
    }
}

impl Default for SoftLimiter {
    fn default() -> Self {
        Self::new()
    }
}
