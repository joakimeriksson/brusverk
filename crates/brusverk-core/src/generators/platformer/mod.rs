//! Platformer movement and temple traps, for a Pitfall-like jungle platformer: a vine to swing
//! on, the explorer's voice, a rope bridge, a rolling boulder, and the traps of a jungle temple
//! (a grinding stone door, a pressure plate, a dart trap, springing spikes, the temple caving in),
//! plus bushes, quicksand, a bouncy mushroom and climbing.
//!
//! Measured on CC0 recordings (Freesound, kept in `target/refs/platformer` with a `SOURCES.tsv`):
//!
//! * **Rope creak** (a creaky playground swing, Valerie-Vivegnis 862995; hemp rope, 6polnic
//!   231438): not a tone and not noise but a train of stick-slip *clicks*, 15-40 a second, in
//!   bursts of ~0.35 s, two per swing cycle (once each way through the bottom). Each click rings
//!   a body whose modes sit on a ladder ~330 Hz apart between 1 and 3 kHz (log-centroid 1.2 kHz,
//!   nothing under 400 Hz); hemp adds sparse broadband fibre crackle. [`Creak`] is that: a
//!   stress that builds with the sliding speed and slips at a ragged threshold (a bigger hold
//!   gives a bigger click and a longer gap, as in friction), into a [`ModalBank`] ladder.
//! * **Rolling stone** (craigsmith 438687, a large rock rolling down a hill; a bowling ball,
//!   driftworks 128969): a low rumble with thumps once per flat face, the thump rate following
//!   the speed; see `boulder.rs`.
//! * **Heavy stone dragged** (PostProdDog 578491, CheatinSloth 738784): low, slow judder of
//!   stick-slip (a few to ~25 slips a second) under grit; see `temple.rs`.
//!
//! Everything reuses Brusverk's blocks: [`ModalBank`], the landscape's `Pieces` (stone and wood
//! modes from `strike`), [`crate::generators::voice::Throat`] for the voice, [`Air`] for distance.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::blocks::{hz_coef, mix_seed, OnePole};
use crate::dsp::{Air, ModalBank, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::noise::Noise;

mod boulder;
mod bridge;
mod extras;
mod temple;
mod traps;
mod vine;
mod voice;

pub use boulder::{Boulder, BoulderParams};
pub use bridge::{RopeBridge, RopeBridgeParams};
pub use extras::{Bush, BushParams, Climb, ClimbParams, Mushroom, MushroomParams, Quicksand, QuicksandParams};
pub use temple::{StoneDoor, StoneDoorParams};
pub use traps::{Collapse, CollapseParams, DartTrap, DartTrapParams, PressurePlate, PressurePlateParams, Spikes, SpikesParams, SPIKE_MATERIALS};
pub use vine::{Vine, VineParams};
pub use voice::{ExplorerVoice, ExplorerVoiceParams, EXPLORER_CALLS};

static INSTANCES: AtomicU32 = AtomicU32::new(0);

/// A different seed for every instance, so two vines side by side never creak in step.
pub(crate) fn instance_seed(base: u32) -> u32 {
    let id = INSTANCES.fetch_add(1, Ordering::Relaxed);
    mix_seed(base ^ id.wrapping_mul(0x85EB_CA6B))
}

#[inline]
pub(crate) fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let u = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Distance for the one-shots (as the material events): duller and quieter.
pub(crate) fn far(air: &mut Air, distance: f32, sr: f32) {
    air.set(distance, 18000.0, 500.0, 1.0 - 0.75 * distance, sr);
}

/// The modes of `strike`'s wood (measured on a plank dropped on the ground), as landscape
/// piece modes: (ratio, ring time, level). Planks, darts in wood, wooden spikes.
pub(crate) fn wood_modes() -> [(f32, f32, f32); 6] {
    let wood = &crate::generators::materials::MATERIALS[0];
    debug_assert_eq!(wood.name, "wood");
    let pick = [1, 3, 4, 5, 6, 7];
    pick.map(|k| {
        let m = wood.modes[k];
        (m.ratio, m.t60, crate::math::db_to_gain(m.db + 6.0))
    })
}

/// The modes of `strike`'s metal (a hollow tube), shortened: a spike's snap and rattle.
pub(crate) fn metal_modes() -> [(f32, f32, f32); 6] {
    let metal = &crate::generators::materials::MATERIALS[1];
    debug_assert_eq!(metal.name, "metal");
    let pick = [1, 2, 4, 5, 8, 9];
    pick.map(|k| {
        let m = metal.modes[k];
        (m.ratio, m.t60 * 0.12, crate::math::db_to_gain(m.db + 3.0))
    })
}

// ---------------------------------------------------------------------------------------------
// Stick-slip creak
// ---------------------------------------------------------------------------------------------

/// Modes of a creaking body: a ladder of near-harmonics (measured ~330 Hz apart on a swing's
/// rope, strongest between the 3rd and 6th), each short.
const LADDER: [(f32, f32); 8] = [(1.0, 0.0), (2.03, 0.12), (2.98, 0.9), (4.05, 1.0), (5.02, 0.9), (6.1, 0.7), (7.2, 0.45), (8.4, 0.3)];

/// Stick-slip friction: a stress that builds with the sliding speed and lets go at a ragged
/// threshold. Each slip is a click whose size is the stress released, so a long hold gives a
/// big click after a long gap. The clicks ring a [`ModalBank`] (the rope, the branch, the stone).
#[derive(Clone, Debug)]
pub(crate) struct Creak {
    rng: Rng,
    stress: f32,
    thresh: f32,
    bank: ModalBank,
    /// Body tuning (Hz of the ladder's first rung, ring time) the bank was last set to.
    tuned: (f32, f32),
    /// The click itself (the raw slip, high-passed): fibre and grit.
    click: f32,
    click_k: f32,
    click_hp: OnePole,
    click_hp2: OnePole,
    noise: Noise,
    /// Slips this block (for tests and for the rattle of a door).
    pub slips: u32,
}

impl Creak {
    pub fn new(seed: u32) -> Self {
        Creak {
            rng: Rng::new(mix_seed(seed ^ 0xC3EA)),
            stress: 0.0,
            thresh: 1.0,
            bank: ModalBank::new(),
            tuned: (0.0, 0.0),
            click: 0.0,
            click_k: 0.0,
            click_hp: OnePole::default(),
            click_hp2: OnePole::default(),
            noise: Noise::new(mix_seed(seed ^ 0xC3EB)),
            slips: 0,
        }
    }

    /// Tune the body: the ladder from `hz`, each rung ringing `ring` seconds (60 dB).
    pub fn tune(&mut self, hz: f32, ring: f32, sr: f32) {
        if (hz, ring) == self.tuned {
            return;
        }
        self.tuned = (hz, ring);
        self.bank.set_len(LADDER.len());
        for (k, &(ratio, level)) in LADDER.iter().enumerate() {
            // Higher rungs ring shorter, as in wood.
            self.bank.tune(k, hz * ratio * (1.0 + 0.004 * k as f32), ring / (1.0 + 0.15 * k as f32), sr);
            let g = if self.bank.is_tuned(k) { level } else { 0.0 };
            self.bank.set_gain(k, g);
            self.bank.set_live(k, g != 0.0);
        }
        self.click_k = (-1.0 / (0.0004 * sr)).exp();
    }

    /// One sample. `rate`: slips a second at this sliding speed and grip; `amp`: click size;
    /// `ragged` 0..1: how uneven the threshold is; `fibre`: level of the raw click (crackle).
    #[inline]
    pub fn tick(&mut self, rate: f32, amp: f32, ragged: f32, fibre: f32, sr: f32) -> f32 {
        let mut x = 0.0;
        if amp > 0.0 && rate > 0.0 {
            self.stress += rate / sr;
            if self.stress >= self.thresh {
                // The size of the slip is the stress it lets go of.
                let size = self.thresh.min(1.8) * (0.75 + 0.25 * self.rng.next_f32());
                x = amp * size;
                // Wake the body's modes (energy() retires them once they have died away).
                for k in 0..self.bank.len() {
                    self.bank.set_live(k, self.bank.gain(k) != 0.0);
                }
                self.click += x * if self.rng.next_u32() & 1 == 0 { 1.0 } else { -1.0 };
                self.stress = 0.08 * self.rng.next_f32();
                // The next hold: mostly regular, sometimes a long catch (a big click).
                let r = self.rng.next_f32();
                self.thresh = 1.0 + ragged * (0.6 * self.rng.next_bipolar() + if r < 0.12 { 1.2 * r / 0.12 } else { 0.0 });
                self.thresh = self.thresh.max(0.3);
                self.slips += 1;
            }
        } else {
            self.stress *= 0.999;
        }
        self.click *= self.click_k;
        let raw = self.click_hp.hp(self.click * (1.0 + 0.5 * self.noise.white()), 0.1);
        let raw = self.click_hp2.hp(raw, 0.1);
        self.bank.tick(x) + raw * fibre
    }

    pub fn end_block(&mut self) {
        self.bank.energy(1e-7);
        if self.click.abs() < 1e-9 {
            self.click = 0.0;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Leaf rustle
// ---------------------------------------------------------------------------------------------

/// Leaves and fronds rubbing: noise under a crinkle envelope of many tiny power-law contacts
/// (the high crackle, 3-6 kHz) over a softer swish (0.8-2 kHz) that follows the same activity.
#[derive(Clone, Debug)]
pub(crate) struct Rustle {
    dust: PowerDust,
    noise: Noise,
    crinkle: f32,
    crinkle_k: f32,
    swish: OnePole,
    hi: Svf,
    lo: Svf,
    hp: OnePole,
    hp_coef: f32,
    swish_coef: f32,
}

impl Rustle {
    pub fn new(seed: u32, sr: f32) -> Self {
        let mut r = Rustle {
            dust: PowerDust::new(seed ^ 0x1EAF),
            noise: Noise::new(mix_seed(seed ^ 0x1EB0)),
            crinkle: 0.0,
            crinkle_k: (-1.0 / (0.004 * sr)).exp(),
            swish: OnePole::default(),
            hi: Svf::default(),
            lo: Svf::default(),
            hp: OnePole::default(),
            hp_coef: hz_coef(1500.0, sr),
            swish_coef: hz_coef(12.0, sr),
        };
        r.tune(1.0, sr);
        r
    }

    /// `bright` 1 = small dry leaves; < 1 big soft fronds (lower).
    pub fn tune(&mut self, bright: f32, sr: f32) {
        self.hi.set(FilterMode::BandPass, (4200.0 * bright).min(0.4 * sr), 0.15, sr);
        self.lo.set(FilterMode::BandPass, (1300.0 * bright).min(0.4 * sr), 0.1, sr);
    }

    /// One sample: `rate` contacts a second, `level` the loudness.
    #[inline]
    pub fn tick(&mut self, rate: f32, level: f32, sr: f32) -> f32 {
        let a = self.dust.tick((rate / sr).min(0.5), 2.2);
        self.crinkle = self.crinkle * self.crinkle_k + a;
        let act = self.swish.lp(self.crinkle, self.swish_coef);
        let w = self.noise.white();
        let crackle = self.hp.hp(self.hi.tick(w) * self.crinkle, self.hp_coef) * 2.2;
        let swish = self.lo.tick(w) * act.min(4.0) * 2.0;
        (crackle + swish) * level
    }
}

// ---------------------------------------------------------------------------------------------
// Low thump
// ---------------------------------------------------------------------------------------------

/// A body thump: a sine whose pitch drops (the ground or a big mass giving under a blow), with a
/// 2 ms swell so it starts clean. Retriggers add.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Thump {
    phase: f32,
    hz: f32,
    to: f32,
    glide: f32,
    env: f32,
    target: f32,
    ka: f32,
    kd: f32,
}

impl Thump {
    pub fn hit(&mut self, amp: f32, hz: f32, to: f32, t60: f32, sr: f32) {
        if self.target + self.env < 1e-4 {
            self.phase = 0.0;
        }
        self.target += amp;
        self.hz = hz;
        self.to = to;
        self.glide = (-1.0 / (0.06 * sr)).exp();
        self.ka = 1.0 - (-1.0 / (0.002 * sr)).exp();
        self.kd = (-6.91 / (t60.max(0.01) * sr)).exp();
    }

    #[inline]
    pub fn tick(&mut self, sr: f32) -> f32 {
        if self.target == 0.0 && self.env == 0.0 {
            return 0.0;
        }
        self.env += (self.target - self.env) * self.ka;
        self.target *= self.kd;
        self.hz = self.to + (self.hz - self.to) * self.glide;
        self.phase += self.hz / sr;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        if self.env < 1e-6 && self.target < 1e-6 {
            self.env = 0.0;
            self.target = 0.0;
        }
        (TAU * self.phase).sin() * self.env
    }

    pub fn active(&self) -> bool {
        self.env > 0.0 || self.target > 0.0
    }
}

/// A short noise burst through a low-pass (the crunch of a contact), as a decaying envelope.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Crunch {
    env: f32,
    k: f32,
    lp: [OnePole; 2],
    coef: f32,
}

impl Crunch {
    pub fn hit(&mut self, amp: f32, t60: f32, hz: f32, sr: f32) {
        self.env += amp;
        self.k = (-6.91 / (t60.max(0.002) * sr)).exp();
        self.coef = hz_coef(hz.min(0.45 * sr), sr);
    }

    #[inline]
    pub fn tick(&mut self, white: f32) -> f32 {
        if self.env < 1e-7 {
            self.env = 0.0;
        }
        let y = self.lp[0].lp(white * self.env, self.coef);
        self.env *= self.k;
        self.lp[1].lp(y, self.coef)
    }
}
