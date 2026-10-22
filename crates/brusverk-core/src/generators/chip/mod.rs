//! C64 sound-chip generators, played on Brusverk's own SID core ([`crate::sid`]):
//!
//! * `chip_sfx`: classic 8-bit game effects (jump, coin, power-up, explosion, game over…),
//!   each a small script that rewrites the chip's registers 50 times a second, the way C64 game
//!   code did it from its frame interrupt: frequency slides, fast arpeggios, pulse-width sweeps,
//!   waveform switches, gate timing, filter sweeps.
//! * `sid`: the chip itself, register by register, for games that want to play it directly
//!   (music drivers, sound effects of their own, live sweeps tied to game state).

mod sfx;
mod sid;

pub use sfx::{ChipSfx, ChipSfxParams, Filt, Sfx, Track, SFX, SFX_NAMES};
pub use sid::{SidChip, SidParams, WAVE_NAMES};

pub const MODEL_NAMES: [&str; 2] = crate::sid::ChipModel::NAMES;
