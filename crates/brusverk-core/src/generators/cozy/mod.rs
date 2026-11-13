//! Cozy and farming games: farm and pet animals, garden and farm work, fishing, the kitchen, the
//! house and shop, and the mill and cart.
//!
//! Every sound was tuned against CC0 recordings from Freesound (listed with their URLs in
//! `target/refs/cozy/<group>/SOURCES.tsv`; analysis scripts in `tools/cozy/`). Each submodule's
//! docs give its numbers.
//!
//! * [`call`]: the animal voice engine. A call is a list of syllables, each with a transcribed
//!   pitch contour, a vowel that moves, roughness, vibrato and tremolo, breath and a nose.
//! * [`pets`]: `dog_bark`, `dog_whine`, `dog_pant`, `dog_growl`, `cat_meow`, `cat_purr`,
//!   `cat_hiss`.
//! * [`farm`]: `rooster`, `cow_moo`, `sheep_bleat`, `goat_bleat`, `pig_grunt`, `duck_quack`, and
//!   the continuous `chicken_flock` and `herd` (sheep, goats, cows, ducks or pigs in a field).
//! * [`garden`]: `dig`, `watering_can`, `harvest`, `rustle`.
//! * [`wood`]: `chop`, `saw`, `hammer`.
//! * [`fishing`]: `fishing_cast`, `reel`, `bobber`, `fish_splash`.
//! * [`kitchen`]: `sizzle`, `boil`, `kettle`.
//! * [`home`]: `door`, `shop_bell`, `coins`.
//! * [`mill`]: `windmill`, `water_wheel`, `cart`.
//!
//! Animal voices are in the `animals` category next to the wolf and the horse (a game looking for
//! a dog looks there); the work and household sounds are the `cozy` family. Already elsewhere:
//! a fireplace is `fire` (Campfire), hooves are `horse`, wind chimes are `models/wind_chimes.toml`,
//! a bird in the garden is `bird`, pouring a jug is `pour`.
//!
//! # Driving them from a game
//!
//! What a cozy game sets (events: start inputs before `play()`; continuous: every frame):
//!
//! * `dog_bark` / `dog_whine`: `size` per dog breed, `excitement`/`mood` from the dog's state
//!   (a visitor at the gate, feeding time), `distance` from the camera. `dog_pant`: `effort` from
//!   the dog's recent running. `dog_growl`: `anger` 0 normally, up when a stranger comes close.
//! * `cat_meow`: `mood` from hunger or wanting attention, `size` per cat. `cat_purr`:
//!   `contentment` while petted (ramp it up, down when the petting stops). `cat_hiss`: `anger`.
//! * `chicken_flock` / `herd`: `activity` from time of day (0 at night, high at feeding time),
//!   `mood` raised for a moment when the player runs through them, `distance` from the pen.
//!   `rooster`: at dawn. `cow_moo`, `sheep_bleat`, `goat_bleat`, `pig_grunt`, `duck_quack`:
//!   on interaction (petting, feeding), `size` per animal, `mood`/`excitement` from its happiness.
//! * `dig`: one per tool swing; `wetness` from the weather or watering, `tool` from the item.
//!   `harvest`: `kind` from the crop (root or fruit), `size` from the crop.
//! * `watering_can`: `flow` while the button is held, `target` soil or leafy crop, `wetness` from
//!   how watered the tile is. `rustle`: `speed` from the player's speed in crops, `density` from
//!   the crop's growth stage, `dryness` from the season.
//! * `chop`: per swing; `split` 1 on the swing that finishes the log, `size` from the log.
//!   `saw`: `speed` while sawing (0 when idle). `hammer`: per blow, `depth` = blows so far /
//!   blows needed.
//! * `fishing_cast`: `power` from the cast meter. `bobber`: `bite` 0 when it lands, 0.5..1 when
//!   a fish nibbles (with the fish's eagerness). `reel`: `speed` from the crank, `drag` while the
//!   fish pulls. `fish_splash`: `size` from the fish, `power` from its fight.
//! * `sizzle`, `boil`, `kettle`: `heat` from the stove's dial (ramped; the kettle whistles above
//!   0.85), `amount`/`size`/`lid` from what is on it.
//! * `door`: `action` 0 opening, 1 closing, `power` from how fast; presets per door type.
//!   `shop_bell`: on the shop door opening. `coins`: `amount` from the sum, `purse` 1 when paying
//!   from the purse, 0 when coins land on the counter.
//! * `windmill`, `water_wheel`: `speed` from the wind or the stream, `load` while milling.
//!   `cart`: `speed` from the cart, `surface` from the ground under it, `load` from the cargo.
//!
//! Every event takes `power` and `distance` first, varies on every trigger (`shape/variation`
//! 0 repeats it exactly) and transposes with the player's pitch; continuous sounds follow their
//! inputs every frame and fall silent at 0 where that makes sense.

pub mod call;
pub mod farm;
pub mod fishing;
pub mod garden;
pub mod home;
pub mod kitchen;
pub mod mill;
pub mod pets;
pub mod wood;

use crate::blocks::{hz_coef, OnePole, Reverb, BLOCK};
use crate::dsp::Air;
use crate::math::Rng;
use crate::noise::Noise;
use crate::params::Params;

pub use crate::generators::animals::{db, far, instance_seed, name_seed, semis};
use crate::generators::animals::SETTLE;

/// Fade of a room tail's last part (seconds).
const ROOM_FADE: f32 = 0.05;

/// Ring time (s) of the room for `space/room` 0..1: a porch .. a barn.
#[inline]
pub fn room_rt(room: f32) -> f32 {
    0.3 + 1.5 * room.clamp(0.0, 1.0)
}

/// Upper bound on what a one-shot adds after its source has stopped (room, blocks, the meter).
#[inline]
pub fn tail_secs(room: f32) -> f32 {
    // Without a room nothing rings on after the source (see `Space::process`).
    (if room > 0.0 { room_rt(room) } else { 0.0 }) + 2.0 * BLOCK as f32 / 8000.0 + SETTLE + 0.05
}

/// Distance and room for a one-shot: air in front of a room that rings out after the source
/// stops and fades over its last 50 ms, so every event ends at exact silence.
pub struct Space {
    sr: f32,
    air: Air,
    reverb: Reverb,
    left: f32,
}

impl Space {
    pub fn new(sr: f32) -> Self {
        Space { sr, air: Air::default(), reverb: Reverb::new(sr), left: 0.0 }
    }

    /// Set the distance (0 here .. 1 far: duller and quieter).
    pub fn start(&mut self, distance: f32) {
        far(&mut self.air, distance, self.sr);
    }

    /// Forget everything (a repeatable render).
    pub fn clear(&mut self) {
        self.air.reset();
        self.reverb.clear();
        self.left = 0.0;
    }

    /// Put a block through the air and the room. `sounding`: the source still plays. Returns
    /// whether anything still sounds after this block.
    pub fn process(&mut self, out: &mut [f32], sounding: bool, room: f32) -> bool {
        for o in out.iter_mut() {
            *o = self.air.tick(*o);
        }
        let rt = room_rt(room);
        let send = 0.45 * room.clamp(0.0, 1.0);
        let start = self.left;
        self.left = if sounding { rt } else { (self.left - out.len() as f32 / self.sr).max(0.0) };
        if send > 0.0 && (sounding || start > 0.0) {
            let (a, b) = if sounding { (1.0, 1.0) } else { ((start / ROOM_FADE).min(1.0), (self.left / ROOM_FADE).min(1.0)) };
            let step = (b - a) / out.len().max(1) as f32;
            let mut fade = a;
            for o in out.iter_mut() {
                fade += step;
                *o += self.reverb.tick(*o, rt, 0.55) * send * fade;
            }
        }
        let alive = sounding || (send > 0.0 && self.left > 0.0);
        if !alive {
            self.clear();
        }
        alive
    }
}

/// Distance and room for a continuous sound.
pub struct Ambience {
    sr: f32,
    air: Air,
    reverb: Reverb,
}

impl Ambience {
    pub fn new(sr: f32) -> Self {
        Ambience { sr, air: Air::default(), reverb: Reverb::new(sr) }
    }

    pub fn process(&mut self, out: &mut [f32], distance: f32, room: f32) {
        // A continuous sound stays audible from the next room or across the yard: duller (down to
        // 5 kHz) and 6 dB quieter at distance 1, not the 12 dB and 400 Hz of a far event.
        let d = distance.clamp(0.0, 1.0);
        self.air.set(d, 18000.0, 5000.0, 1.0 - 0.5 * d, self.sr);
        let rt = room_rt(room);
        let send = 0.45 * room.clamp(0.0, 1.0) * (0.7 + 0.6 * distance);
        for o in out.iter_mut() {
            let y = self.air.tick(*o);
            *o = y + if send > 0.0 { self.reverb.tick(y, rt, 0.55) * send } else { 0.0 };
        }
    }
}

/// A rough texture of noise grains: each impulse lifts an envelope that decays in `ms`; noise
/// times that envelope. Impulse sizes come from the caller (power-law for real textures), so it
/// crackles, crunches or patters instead of ringing (no resonant pings).
#[derive(Clone, Copy, Debug, Default)]
pub struct Grit {
    env: f32,
    decay: f32,
}

impl Grit {
    /// Grain length (time to fall 60 dB).
    pub fn set(&mut self, ms: f32, sr: f32) {
        self.decay = (-6.91 / (ms.max(0.05) * 1e-3 * sr)).exp();
    }

    #[inline]
    pub fn tick(&mut self, impulse: f32, white: f32) -> f32 {
        self.env = self.env * self.decay + impulse;
        if self.env < 1e-7 {
            self.env = 0.0;
        }
        white * self.env
    }

    pub fn level(&self) -> f32 {
        self.env
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
    }
}

/// Band-pass made of a one-pole high-pass then two one-pole low-passes: a broad, gentle band
/// (no ringing), the way most real friction and soil sounds sit.
#[derive(Clone, Copy, Debug, Default)]
pub struct Band {
    hp: OnePole,
    lp: [OnePole; 2],
    hc: f32,
    lc: f32,
}

impl Band {
    pub fn set(&mut self, lo: f32, hi: f32, sr: f32) {
        self.hc = hz_coef(lo.max(10.0), sr);
        self.lc = hz_coef(hi.min(0.45 * sr), sr);
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let h = self.hp.hp(x, self.hc);
        let y = self.lp[0].lp(h, self.lc);
        self.lp[1].lp(y, self.lc)
    }

    pub fn reset(&mut self) {
        *self = Band { hc: self.hc, lc: self.lc, ..Default::default() };
    }
}

/// The randomness of a one-shot: fresh on every trigger unless `variation` is 0, when it
/// restarts from the same seed so the event repeats exactly.
pub struct Dice {
    seed: u32,
    pub rng: Rng,
    pub noise: Noise,
}

impl Dice {
    pub fn new(seed: u32) -> Self {
        Dice { seed, rng: Rng::new(crate::blocks::mix_seed(seed ^ 0x77)), noise: Noise::new(crate::blocks::mix_seed(seed ^ 0x4E)) }
    }

    /// Call at each trigger; returns the variation 0..1.
    pub fn roll(&mut self, variation: f32) -> f32 {
        let v = variation.clamp(0.0, 1.0);
        if v <= 0.0 {
            *self = Dice::new(self.seed);
        }
        v
    }

    /// A factor of 1 ± `amount * v` (uniform).
    #[inline]
    pub fn vary(&mut self, amount: f32, v: f32) -> f32 {
        1.0 + amount * v * self.rng.next_bipolar()
    }

    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        self.rng.range(lo, hi)
    }

    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.rng.next_f32() < p
    }

    #[inline]
    pub fn white(&mut self) -> f32 {
        self.noise.white()
    }
}

/// What every cozy event engine implements; [`shot!`] turns it into a [`crate::model::Generator`].
pub trait Shot: Send + 'static {
    type P: Params + Send;
    fn new(sr: f32, seed: u32) -> Self;
    fn trigger(&mut self, x: &[f32], p: &Self::P);
    fn is_active(&self) -> bool;
    /// Upper bound on the event's length, tail included.
    fn length(p: &Self::P) -> f32;
    fn render(&mut self, x: &[f32], p: &Self::P, out: &mut [f32]);
    fn set_pitch_ratio(&mut self, ratio: f32);
}

/// An event generator from a [`Shot`] engine.
macro_rules! shot {
    ($ty:ident, $engine:ty, $name:literal, $cat:literal, $inputs:expr, $presets:expr, $doc:expr) => {
        pub struct $ty {
            e: $engine,
        }

        impl $crate::model::Generator for $ty {
            type P = <$engine as $crate::generators::cozy::Shot>::P;
            const NAME: &'static str = $name;
            const CATEGORY: &'static str = $cat;
            const DOC: &'static str = $doc;
            const INPUTS: &'static [$crate::model::InputSpec] = $inputs;
            const INPUT_SMOOTH_SECS: f32 = 0.0;
            const ONE_SHOT: bool = true;
            const TRANSPOSES: bool = true;

            fn set_pitch_ratio(&mut self, ratio: f32) {
                $crate::generators::cozy::Shot::set_pitch_ratio(&mut self.e, ratio);
            }

            fn presets() -> Vec<(&'static str, Self::P)> {
                $presets
            }

            fn new(sr: f32) -> Self {
                $ty { e: <$engine as $crate::generators::cozy::Shot>::new(sr, $crate::generators::cozy::name_seed($name)) }
            }

            fn trigger(&mut self, x: &[f32], p: &Self::P) {
                $crate::generators::cozy::Shot::trigger(&mut self.e, x, p);
            }

            fn is_active(&self) -> bool {
                $crate::generators::cozy::Shot::is_active(&self.e)
            }

            fn length(p: &Self::P) -> Option<f32> {
                Some(<$engine as $crate::generators::cozy::Shot>::length(p))
            }

            fn block(&mut self, x: &[f32], p: &Self::P, out: &mut [f32]) {
                $crate::generators::cozy::Shot::render(&mut self.e, x, p, out);
            }
        }
    };
}
pub(crate) use shot;

/// A scheduled sub-event of a one-shot (a coin's clink, a bell's strike, a splash).
#[derive(Clone, Copy, Debug, Default)]
pub struct Ev {
    /// Seconds after the trigger.
    pub at: f32,
    pub amp: f32,
    pub kind: u8,
    pub x: f32,
}

const MAX_EVENTS: usize = 48;

/// A small unordered list of [`Ev`]s, fired when their time comes.
#[derive(Clone, Copy, Debug)]
pub struct Events {
    ev: [Ev; MAX_EVENTS],
    n: usize,
}

impl Default for Events {
    fn default() -> Self {
        Events { ev: [Ev::default(); MAX_EVENTS], n: 0 }
    }
}

impl Events {
    pub fn clear(&mut self) {
        self.n = 0;
    }

    pub fn push(&mut self, e: Ev) {
        if self.n < MAX_EVENTS {
            self.ev[self.n] = e;
            self.n += 1;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The latest time of any pending event.
    pub fn last(&self) -> f32 {
        self.ev[..self.n].iter().map(|e| e.at).fold(0.0, f32::max)
    }

    /// Take one event due before `until`, if any.
    pub fn pop_due(&mut self, until: f32) -> Option<Ev> {
        let i = self.ev[..self.n].iter().position(|e| e.at < until)?;
        let e = self.ev[i];
        self.n -= 1;
        self.ev[i] = self.ev[self.n];
        Some(e)
    }
}

/// One mode of a [`Knock`]: frequency ratio, level (dB) and ring time (s) at ring 1.
pub type Mode = (f32, f32, f32);

const KNOCK_PULSES: usize = 6;

#[derive(Clone, Copy, Debug, Default)]
struct Pulse {
    wait: i32,
    t: f32,
    len: f32,
    amp: f32,
}

impl Pulse {
    #[inline]
    fn tick(&mut self) -> f32 {
        if self.amp == 0.0 {
            return 0.0;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let t = self.t;
        self.t += 1.0;
        if t >= self.len {
            self.amp = 0.0;
            return 0.0;
        }
        // The sample sum of sin(pi (t + 0.5) / len) is about 2 len / pi: a unit impulse overall.
        self.amp * (core::f32::consts::PI * (t + 0.5) / self.len).sin() * (core::f32::consts::FRAC_PI_2 / self.len)
    }
}

/// A struck body (modal synthesis, as `strike` does it): ringing modes driven by half-sine force
/// pulses whose length is the contact time, so a soft or slow contact only reaches the low modes.
pub struct Knock {
    bank: crate::dsp::ModalBank,
    pulses: [Pulse; KNOCK_PULSES],
    sr: f32,
}

impl Knock {
    pub fn new(sr: f32) -> Self {
        Knock { bank: crate::dsp::ModalBank::new(), pulses: [Pulse::default(); KNOCK_PULSES], sr }
    }

    /// Tune to `modes` at `hz` (ratio 1), ring times times `ring`; `pos` (0..1, where it is
    /// struck) shapes the levels.
    pub fn tune(&mut self, modes: &[Mode], hz: f32, ring: f32, pos: f32) {
        let n = modes.len().min(crate::dsp::MAX_MODES);
        self.bank.set_len(n);
        for (k, &(ratio, d, t60)) in modes.iter().take(n).enumerate() {
            let shape = 0.3 + 0.7 * (core::f32::consts::PI * (k as f32 + 1.0) * pos).sin().abs();
            self.bank.tune(k, hz * ratio, (t60 * ring).clamp(0.003, 12.0), self.sr);
            if self.bank.is_tuned(k) {
                self.bank.set_gain(k, db(d) * shape);
            }
        }
    }

    /// Hit after `wait` seconds with a contact of `contact` seconds and strength `amp`.
    pub fn hit(&mut self, wait: f32, contact: f32, amp: f32) {
        let slot = (0..KNOCK_PULSES).min_by(|&a, &b| self.pulses[a].amp.abs().total_cmp(&self.pulses[b].amp.abs())).unwrap_or(0);
        self.pulses[slot] = Pulse { wait: (wait * self.sr) as i32, t: 0.0, len: (contact * self.sr).max(1.0), amp };
        for k in 0..self.bank.len() {
            if self.bank.is_tuned(k) {
                self.bank.set_live(k, true);
            }
        }
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let mut x = 0.0;
        for p in self.pulses.iter_mut() {
            x += p.tick();
        }
        self.bank.tick(x)
    }

    /// One sample driven by a continuous force `x` as well as the pulses (call [`Knock::wake`]
    /// once per block while driving it).
    #[inline]
    pub fn tick_in(&mut self, x: f32) -> f32 {
        let mut f = x;
        for p in self.pulses.iter_mut() {
            f += p.tick();
        }
        self.bank.tick(f)
    }

    /// Mark every mode as ringing (for continuous driving).
    pub fn wake(&mut self) {
        for k in 0..self.bank.len() {
            if self.bank.is_tuned(k) {
                self.bank.set_live(k, true);
            }
        }
    }

    /// Once per block; whether anything still rings or waits.
    pub fn end_block(&mut self) -> bool {
        let pending = self.pulses.iter().any(|p| p.amp != 0.0);
        let e = self.bank.energy(1e-6);
        if pending {
            // A hit still waiting must find its modes awake.
            self.wake();
        }
        pending || e > 3e-5
    }

    pub fn clear(&mut self) {
        self.bank.clear();
        self.pulses = [Pulse::default(); KNOCK_PULSES];
    }
}
