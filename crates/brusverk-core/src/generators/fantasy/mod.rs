//! Fantasy and RPG adventure sounds: blades and staffs, shields, the bow, armour and robes moving
//! with the character, spells by element, potions and the cauldron, books and scrolls, and the
//! furniture of a dungeon (a treasure chest, a torch, a lever, a portcullis, a crystal).
//!
//! Every sound is driven by 0..1 inputs a game already has (swing speed, force, charge, the
//! element of a spell, the material of a shield or of armour, distance) and varies on every
//! trigger. Real-world sounds are modal and noise models measured on CC0 recordings (Freesound,
//! kept in `target/refs/fantasy/*/SOURCES.tsv`); see each file's notes. Pure magic has no real
//! counterpart, so each element borrows the character of a real source: fire is a gas burner's
//! roar and crackle, ice is glass and ice cubes, lightning a spark gap, water bubbles and
//! splashes, earth rocks and rumble, arcane rubbed glass and wind chimes.
//!
//! Reused from the rest of Brusverk: `strike`'s measured wood, metal, glass and stone (through
//! [`Strike`] itself and as piece modes), the platformer's stick-slip [`Creak`], [`Thump`] and
//! [`Crunch`], the landscape's [`Pieces`], the jungle kit's [`Chime`], the [`Bubbles`] of the
//! water sounds and the `fire` generator (inside `torch`). Footsteps are `footstep`, dragons and
//! beasts `creature_roar` / `creature_growl`, dungeon drips `drip`, a bell tower `bell`'s "Large
//! bell": nothing here duplicates them.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::blocks::{mix_seed, Reverb};
use crate::dsp::Air;
use crate::filter::{FilterMode, Svf};
use crate::generators::materials::{StrikeParams, MATERIALS};
use crate::math::TAU;

mod alchemy;
mod armour;
mod blades;
mod bow;
mod magic;
mod spells;
mod world;

pub use alchemy::{Cauldron, CauldronParams, Page, PageParams, Potion, PotionParams};
pub use armour::{Armour, ArmourParams};
pub use blades::{BladeClang, BladeDraw, ClangParams, DrawParams, ShieldBlock, ShieldParams, StaffKnock, StaffParams, Swing, SwingParams};
pub use bow::{ArrowHit, ArrowParams, Bow, BowParams};
pub use magic::{Crystal, CrystalParams, MagicShield, MagicShieldParams, Portal, PortalParams, SpellCharge, SpellChargeParams};
pub use spells::{Enchant, Heal, MagicFxParams, SpellCast, SpellCastParams, Teleport};
pub use world::{Chest, ChestParams, Lever, LeverParams, Portcullis, PortcullisParams, Torch, TorchParams};

pub(crate) use crate::generators::landscape::{PieceMode, Pieces};
pub(crate) use crate::generators::platformer::{Creak, Crunch, Thump};

/// The six spell elements, in `element` input order (0, 0.2, 0.4 .. 1).
pub const ELEMENTS: [&str; 6] = ["fire", "ice", "lightning", "water", "earth", "arcane"];

static INSTANCES: AtomicU32 = AtomicU32::new(0);

/// A different seed for every instance, so two swordsmen never swing in step.
pub(crate) fn instance_seed(base: u32) -> u32 {
    let id = INSTANCES.fetch_add(1, Ordering::Relaxed);
    mix_seed(base ^ id.wrapping_mul(0x2C1B_3C6D))
}

#[inline]
pub(crate) fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let u = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// A host's pitch ratio made safe: non-finite or non-positive is 1, and it stays within two
/// octaves.
pub(crate) fn pitch_ratio(r: f32) -> f32 {
    if r.is_finite() && r > 0.0 {
        r.clamp(0.25, 4.0)
    } else {
        1.0
    }
}

/// Crossfade weights of a 0..1 selector over `N` kinds spaced evenly (kind k at k / (N - 1)):
/// the two nearest kinds share it, so a game can also sit between two materials.
pub(crate) fn blend<const N: usize>(x: f32) -> [f32; N] {
    let mut w = [0.0; N];
    let p = x.clamp(0.0, 1.0) * (N - 1) as f32;
    let i = (p.floor() as usize).min(N - 2);
    let f = p - i as f32;
    w[i] = 1.0 - f;
    w[i + 1] = f;
    w
}

/// The kind nearest to a 0..1 selector over `n` kinds.
pub(crate) fn nearest(x: f32, n: usize) -> usize {
    ((x.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize).min(n - 1)
}

/// Piece modes (ratio, ring time, level) of one of `strike`'s measured materials: the `pick`ed
/// modes, ring times scaled by `ring`.
pub(crate) fn material_modes(kind: usize, pick: [usize; 6], ring: f32) -> [PieceMode; 6] {
    let mat = &MATERIALS[kind];
    pick.map(|k| {
        let m = mat.modes[k.min(mat.modes.len() - 1)];
        (m.ratio, m.t60 * ring, crate::math::db_to_gain(m.db + 6.0))
    })
}

/// `strike`'s parameters for a material (0 wood, 1 metal, 2 glass, 3 stone).
pub(crate) fn strike_params(kind: f32, ring: f32, variation: f32) -> StrikeParams {
    StrikeParams { kind, ring, variation, ..Default::default() }
}

/// The output stage every fantasy sound ends in: a small stereo room and the air between source
/// and listener. Sounds render mid / side; the room's send grows with distance, as the direct
/// sound falls off and the room does not.
pub(crate) struct Stage {
    reverb: Reverb,
    air: [Air; 2],
    send: f32,
    rt60: f32,
    width: f32,
    /// Air's cutoff at distance 1 (Hz): 500 for sounds heard across a landscape; higher for
    /// small sounds whose "far" is a room away.
    pub far_hz: f32,
}

impl Stage {
    pub fn new(sr: f32) -> Self {
        Stage { reverb: Reverb::new(sr), air: [Air::default(); 2], send: 0.0, rt60: 1.0, width: 1.0, far_hz: 500.0 }
    }

    /// `room` is the reverb send close by, `rt60` its decay, `width` 0 (mono) .. 1.
    pub fn set(&mut self, distance: f32, room: f32, rt60: f32, width: f32, sr: f32) {
        let d = distance.clamp(0.0, 1.0);
        for a in self.air.iter_mut() {
            a.set(d, 18000.0, self.far_hz, 1.0 - 0.72 * d, sr);
        }
        self.send = room * (1.0 + 2.5 * d);
        self.rt60 = rt60 * (1.0 + 0.5 * d);
        self.width = width.clamp(0.0, 1.0) * (1.0 - 0.5 * d);
    }

    /// One sample of mid / side in, left / right out.
    #[inline]
    pub fn tick(&mut self, m: f32, s: f32) -> (f32, f32) {
        let (wm, ws) = if self.send > 0.0 { self.reverb.tick_stereo(m * self.send, self.rt60, 0.35) } else { (0.0, 0.0) };
        let mid = m + wm;
        let side = (s + ws * 0.8) * self.width;
        (self.air[0].tick(mid + side), self.air[1].tick(mid - side))
    }
}

/// Mono render of a stereo generator: the fold-down of its stereo output.
pub(crate) fn fold(left: &mut [f32], right: &[f32]) {
    for (l, r) in left.iter_mut().zip(right) {
        *l = 0.5 * (*l + *r);
    }
}

/// When a one-shot has rung out: its output has stayed under -80 dB for 0.25 s after `min`
/// seconds.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Life {
    pub on: bool,
    pub t: f32,
    quiet: f32,
}

impl Life {
    pub fn start(&mut self) {
        self.on = true;
        self.t = 0.0;
        self.quiet = 0.0;
    }

    pub fn end_block(&mut self, l: &[f32], r: &[f32], dt: f32, min: f32) {
        let peak = l.iter().chain(r).fold(0.0f32, |a, v| a.max(v.abs()));
        self.t += dt;
        if peak < 1e-4 && self.t > min {
            self.quiet += dt;
            if self.quiet > 0.25 {
                self.on = false;
            }
        } else {
            self.quiet = 0.0;
        }
    }
}

/// Air rushing past a moving edge or body: noise in a band whose centre follows the speed, and a
/// narrow whistle where vortices shed off a thin edge (a blade, an arrow's fletching).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Whoosh {
    band: [Svf; 2],
    whistle: Svf,
    /// Peak-gain corrections of the two band-passes (an Svf band-pass peaks at 1 / k).
    kb: f32,
    kw: f32,
}

impl Whoosh {
    /// Per block: band centre and width (`q` 0..1), whistle pitch and sharpness.
    pub fn set(&mut self, hz: f32, q: f32, whistle_hz: f32, whistle_q: f32, sr: f32) {
        let hz = hz.clamp(30.0, 0.42 * sr);
        self.band[0].set(FilterMode::BandPass, hz, q, sr);
        self.band[1].set(FilterMode::LowPass, (hz * 2.0).min(0.45 * sr), 0.1, sr);
        self.whistle.set(FilterMode::BandPass, whistle_hz.clamp(30.0, 0.42 * sr), whistle_q, sr);
        self.kb = bp_norm(q);
        self.kw = bp_norm(whistle_q);
    }

    #[inline]
    pub fn tick(&mut self, white: f32, level: f32, whistle: f32) -> f32 {
        let b = { let a = self.band[0].tick(white); self.band[1].tick(a) } * self.kb;
        let w = if whistle > 0.0 { self.whistle.tick(white) * whistle * self.kw } else { 0.0 };
        (b + w) * level
    }
}

/// The gain that brings an [`Svf`] band-pass of `resonance` to unit gain at its centre.
#[inline]
pub(crate) fn bp_norm(resonance: f32) -> f32 {
    2.0 - 1.98 * resonance.clamp(0.0, 1.0)
}

/// A sine oscillator with its own phase.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sine {
    pub phase: f32,
}

impl Sine {
    #[inline]
    pub fn tick(&mut self, hz: f32, sr: f32) -> f32 {
        self.phase += hz / sr;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        (TAU * self.phase).sin()
    }
}

/// A one-shot envelope: linear attack, hold, exponential decay (60 dB in `decay` seconds).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Env {
    t: f32,
    attack: f32,
    hold: f32,
    k: f32,
    level: f32,
    amp: f32,
    pub delay: f32,
}

impl Env {
    pub fn start(&mut self, delay: f32, amp: f32, attack: f32, hold: f32, decay: f32, sr: f32) {
        *self = Env { t: -delay, attack: attack.max(1e-4), hold, k: (-6.91 / (decay.max(1e-3) * sr)).exp(), level: 1.0, amp, delay };
    }

    /// Advance one sample of `dt` seconds.
    #[inline]
    pub fn tick(&mut self, dt: f32) -> f32 {
        if self.amp == 0.0 {
            return 0.0;
        }
        let t = self.t;
        self.t += dt;
        if t < 0.0 {
            return 0.0;
        }
        if t < self.attack {
            return self.amp * t / self.attack;
        }
        if t < self.attack + self.hold {
            return self.amp;
        }
        self.level *= self.k;
        if self.level < 1e-5 {
            self.amp = 0.0;
            return 0.0;
        }
        self.amp * self.level
    }
}
