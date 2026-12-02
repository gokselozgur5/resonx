//! Deterministic zero-allocation polyphonic DSP engine.
#![cfg_attr(not(feature = "std"), no_std)]

pub mod auto_pan;
pub mod bitcrusher;
pub mod chorus;
pub mod compressor;
pub mod dc_blocker;
pub mod delay;
pub mod envelope;
pub mod envelope_follower;
pub mod filter;
pub mod flanger;
pub mod fx;
pub mod gate;
pub mod limiter;
pub mod math;
pub mod osc;
pub mod phaser;
pub mod reverb;
pub mod ring_mod;
pub mod sample_and_hold;
pub mod slew_limiter;
pub mod stereo_width;
pub mod synth;
pub mod tilt_eq;
pub mod tremolo;
pub mod wavefolder;

pub use auto_pan::AutoPan;
pub use bitcrusher::BitCrusher;
pub use chorus::StereoChorus;
pub use compressor::Compressor;
pub use dc_blocker::DcBlocker;
pub use delay::StereoDelay;
pub use envelope_follower::EnvelopeFollower;
pub use flanger::StereoFlanger;
pub use gate::NoiseGate;
pub use limiter::SoftLimiter;
pub use phaser::Phaser;
pub use reverb::StereoReverb;
pub use ring_mod::RingModulator;
pub use sample_and_hold::SampleAndHold;
pub use slew_limiter::SlewLimiter;
pub use stereo_width::StereoWidth;
pub use tilt_eq::TiltEq;
pub use tremolo::StereoTremolo;
pub use wavefolder::Wavefolder;
