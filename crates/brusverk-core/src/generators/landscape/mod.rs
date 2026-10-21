//! Landscapes and biomes for adventure games: a waterfall, a cave, a volcano (lava and an
//! eruption), a desert (sand and singing dunes), ice (lake ice, a glacier, icicles), a swamp,
//! a geyser and a rockslide.
//!
//! Every sound here was measured against CC0 field recordings (Freesound, kept in
//! `target/refs/landscape` with a `SOURCES.tsv`) before and while it was built; the details
//! are in each file's docs and in `tests/landscape.rs`. In short:
//!
//! * `waterfall`: not white noise. A small cascade close up is flat from ~600 Hz to 4 kHz
//!   (log-centroid 2-2.8 kHz), a huge falls peaks at 125-500 Hz and falls ~4 dB an octave
//!   (850 Hz), a far one loses the top (8 kHz 14 dB under 1 kHz). The 100 ms level surges
//!   3-6 dB below 150 Hz, 2-3 dB at 150-600 Hz, ~1 dB above; a small cascade's low band is
//!   peaky (separate plunges, kurtosis 3.4-7.8), a big one's Gaussian (2.8-3.1).
//! * `cave`: drips (the `drip` generator) near and far, pebbles (`strike`'s stone modes), the
//!   entrance's moan (`wind`, tuned low) and a room tone, all into [`Cavern`].
//! * `lake_ice`, `glacier`, `icicle`: dispersed cracks ("pews"), creaks and groans, the fizz of
//!   melting ice, calving, shattering icicles.
//! * `lava`, `eruption`: a lava lake's gas rush, bloops that rise in pitch as they burst,
//!   crust crackle, steam; Strombolian bursts.
//! * `desert`: sand hiss in gusts, sliding sand, a booming dune's hum.
//! * `swamp`: marsh gas bubbling through water and mud, squelches. Measured swamp ambiences
//!   have no low "humid drone" (their beds are insects and frogs: use `insects` and `frogs`);
//!   `air/drone` is there, faint, for taste.
//! * `geyser`, `rockslide`.
//!
//! **Reverb.** Models have no audio input and Brusverk has no send bus, so each sound carries
//! its own space. The engine's building blocks are [`crate::blocks::DelayLine`] (fractional,
//! allocated once) and [`crate::blocks::Reverb`] (four 30-44 ms combs and two all-passes, made
//! for the short tails of one-shots). [`Cavern`] builds a long, big one from the delay
//! lines: eight lines in a Householder feedback network with a low-pass in each (treble dies
//! first, as on rock), a slap echo off the far wall, lines stretched 1-4x by the cave's size
//! (37-440 ms) and an rt60 from 1.4 s (grotto) to 7-10 s (cathedral cavern). A Rust host can
//! run any buffer through a `Cavern`; a Godot game puts its other sounds on a bus with
//! `AudioEffectReverb` to match.
//!
//! All the ambiences are stereo (decorrelated beds, events placed left and right); width 0 is
//! centred. Every instance has its own random streams, so two waterfalls never phase.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::blocks::mix_seed;
use crate::dsp::ModalBank;
use crate::math::TAU;

mod cave;
mod desert;
mod geyser;
mod ice;
mod rockslide;
mod swamp;
mod volcano;
mod waterfall;

pub use cave::{Cave, CaveParams, Cavern, CAVERN_MAX_SCALE};
pub use desert::{Desert, DesertParams};
pub use geyser::{Geyser, GeyserParams};
pub use ice::{dispersion_hz, Glacier, GlacierParams, Icicle, IcicleParams, LakeIce, LakeIceParams};
pub use rockslide::{Rockslide, RockslideParams};
pub use swamp::{Swamp, SwampParams};
pub use volcano::{Eruption, EruptionParams, Lava, LavaParams};
pub use waterfall::{Waterfall, WaterfallParams};

static INSTANCES: AtomicU32 = AtomicU32::new(0);

/// A different seed for every generator instance, so two waterfalls or two swamps side by side
/// never play the same pattern.
pub(crate) fn instance_seed(base: u32) -> u32 {
    let id = INSTANCES.fetch_add(1, Ordering::Relaxed);
    mix_seed(base ^ id.wrapping_mul(0x9E37_79B9))
}

#[inline]
fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let u = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// A noise envelope: a soft attack into an exponential decay; retriggers add. No
/// transcendental functions per sample.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Burst {
    env: f32,
    target: f32,
    ka: f32,
    kd: f32,
}

impl Burst {
    pub(crate) fn hit(&mut self, amp: f32, attack: f32, t60: f32, sr: f32) {
        self.target += amp;
        self.ka = 1.0 - (-1.0 / (attack.max(2e-4) * sr)).exp();
        self.kd = (-6.91 / (t60.max(1e-3) * sr)).exp();
    }

    #[inline]
    pub(crate) fn tick(&mut self) -> f32 {
        self.env += (self.target - self.env) * self.ka;
        self.target *= self.kd;
        self.env
    }

    pub(crate) fn quiet(&mut self) {
        if self.env < 2e-6 && self.target < 2e-6 {
            self.env = 0.0;
            self.target = 0.0;
        }
    }
}

/// Most modes a [`Pieces`] piece rings.
pub(crate) const PIECE_MODES: usize = 6;

/// One mode of a struck piece: frequency ratio, ring time (60 dB, seconds) and level.
pub(crate) type PieceMode = (f32, f32, f32);

#[derive(Clone, Copy, Debug)]
struct Piece {
    bank: ModalBank,
    /// Samples until it is struck; the strike's size and its place (-1 left .. 1 right).
    wait: i32,
    amp: f32,
    pan: f32,
    /// Ringing level at the last block end (for stealing), and whether it sounds.
    energy: f32,
    on: bool,
}

/// The six strongest modes of the `strike` generator's stone (measured on cobblestones), as
/// piece modes: rocks, pebbles and lava bombs ring with these.
pub(crate) fn stone_modes() -> [PieceMode; 6] {
    let stone = &crate::generators::materials::MATERIALS[3];
    debug_assert_eq!(stone.name, "stone");
    let pick = [1, 3, 4, 5, 6, 7];
    pick.map(|k| {
        let m = stone.modes[k];
        (m.ratio, m.t60, crate::math::db_to_gain(m.db + 6.0))
    })
}

/// A pool of small struck objects (ice shards, pebbles, rocks): each a [`ModalBank`] of up to
/// [`PIECE_MODES`] modes, struck after its own delay. A full pool steals the quietest piece.
#[derive(Clone, Debug)]
pub(crate) struct Pieces<const N: usize> {
    p: [Piece; N],
}

impl<const N: usize> Pieces<N> {
    pub(crate) fn new() -> Self {
        let piece = Piece { bank: ModalBank::new(), wait: 0, amp: 0.0, pan: 0.0, energy: 0.0, on: false };
        Pieces { p: [piece; N] }
    }

    /// Strike a piece tuned to `hz` (ratio 1) with `modes`, after `delay` seconds. `ring`
    /// scales every ring time.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn(&mut self, delay: f32, hz: f32, modes: &[PieceMode], ring: f32, amp: f32, pan: f32, sr: f32) {
        let k = match self.p.iter().position(|p| !p.on) {
            Some(k) => k,
            None => (0..N).min_by(|&a, &b| self.p[a].energy.total_cmp(&self.p[b].energy)).unwrap_or(0),
        };
        let piece = &mut self.p[k];
        piece.bank.clear();
        piece.bank.set_len(modes.len().min(PIECE_MODES));
        for (m, &(ratio, t60, level)) in modes.iter().take(PIECE_MODES).enumerate() {
            piece.bank.tune(m, hz * ratio, t60 * ring, sr);
            let g = if piece.bank.is_tuned(m) { level } else { 0.0 };
            piece.bank.set_gain(m, g);
            piece.bank.set_live(m, g != 0.0);
        }
        piece.wait = (delay.max(0.0) * sr) as i32;
        piece.amp = amp;
        piece.pan = pan.clamp(-1.0, 1.0);
        piece.energy = amp;
        piece.on = true;
    }

    /// One sample as (mid, side).
    #[inline]
    pub(crate) fn tick(&mut self) -> (f32, f32) {
        let (mut m, mut s) = (0.0, 0.0);
        for p in self.p.iter_mut().filter(|p| p.on) {
            let x = if p.wait == 0 {
                p.wait = -1;
                p.amp
            } else {
                if p.wait > 0 {
                    p.wait -= 1;
                    continue;
                }
                0.0
            };
            let y = p.bank.tick(x);
            m += y;
            s += y * p.pan;
        }
        (m, s)
    }

    pub(crate) fn end_block(&mut self) {
        for p in self.p.iter_mut().filter(|p| p.on && p.wait < 0) {
            p.energy = p.bank.energy(1e-6);
            if p.energy == 0.0 {
                p.on = false;
            }
        }
    }

    pub(crate) fn active(&self) -> bool {
        self.p.iter().any(|p| p.on)
    }
}

/// A bubble of gas pushing up through something thick (mud, lava) and bursting: a cavity
/// resonance that rises in pitch as the dome thins and opens (measured on mud pots: about 150 Hz
/// up 1.5-4x in 60-150 ms for mud, slower and lower for thick lava), louder as it swells, then a
/// pop and a quick fall.
#[derive(Clone, Copy, Debug, Default)]
struct Bloop {
    on: bool,
    wait: i32,
    t: f32,
    len: f32,
    f0: f32,
    f1: f32,
    phase: f32,
    amp: f32,
    /// Decay per sample after the burst, and the brightness (FM index) of the cavity tone.
    fall: f32,
    index: f32,
    after: f32,
    pan: f32,
}

/// One bloop's shape.
#[derive(Clone, Copy, Debug)]
struct BloopShape {
    len: f32,
    f0: f32,
    rise: f32,
    amp: f32,
    /// 60 dB time after the burst (seconds).
    fall: f32,
    index: f32,
    pan: f32,
}

#[derive(Clone, Copy, Debug)]
struct Bloops<const N: usize> {
    v: [Bloop; N],
}

impl<const N: usize> Bloops<N> {
    fn new() -> Self {
        Bloops { v: [Bloop::default(); N] }
    }

    fn spawn(&mut self, delay: f32, s: &BloopShape, sr: f32) {
        let Some(k) = self.v.iter().position(|v| !v.on) else { return };
        self.v[k] = Bloop {
            on: true,
            wait: (delay.max(0.0) * sr) as i32,
            t: 0.0,
            len: s.len.max(0.01),
            f0: s.f0,
            f1: (s.f0 * s.rise).min(0.4 * sr),
            phase: 0.0,
            amp: s.amp,
            fall: (-6.91 / (s.fall.max(0.003) * sr)).exp(),
            index: s.index,
            after: 1.0,
            pan: s.pan,
        };
    }

    /// One sample as (mid, side, pop): `pop` is the size of any bubble that burst this sample.
    #[inline]
    fn tick(&mut self, dt: f32) -> (f32, f32, f32) {
        let (mut m, mut s, mut pop) = (0.0, 0.0, 0.0);
        for v in self.v.iter_mut().filter(|v| v.on) {
            if v.wait > 0 {
                v.wait -= 1;
                continue;
            }
            let u = (v.t / v.len).min(1.0);
            // The pitch rises late (the dome thins fastest just before it opens).
            let f = v.f0 * (v.f1 / v.f0).powf(u * u);
            v.phase += f * dt;
            if v.phase >= 1.0 {
                v.phase -= 1.0;
            }
            let env = if v.t < v.len {
                // Swelling: from nothing to full over the bubble's life.
                u * u * (3.0 - 2.0 * u) * v.amp
            } else {
                if v.after == 1.0 {
                    pop += v.amp;
                }
                v.after *= v.fall;
                if v.after < 1e-4 {
                    v.on = false;
                }
                v.after * v.amp
            };
            let ph = TAU * v.phase;
            let y = (ph + v.index * (2.0 * ph).sin()).sin() * env;
            v.t += dt;
            m += y;
            s += y * v.pan;
        }
        (m, s, pop)
    }
}

/// Mid/side to left/right for a block rendered as `left` = mid, `right` = side.
pub(crate) fn ms_to_lr(left: &mut [f32], right: &mut [f32]) {
    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
        let (m, s) = (*l, *r);
        *l = m + s;
        *r = m - s;
    }
}
