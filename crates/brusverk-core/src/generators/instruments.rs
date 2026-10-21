//! Pitched and percussive instrument voices, physically modelled, for music stings, pickups and
//! generative music: a marimba, a kalimba, a slit (log) drum, a shaker, a flute / ocarina and a
//! small metal or glass chime.
//!
//! Each is a public struct a generator owns and plays from its own scheduler:
//! `strike` / `pluck` / `hit` / `shake` / `note` start a sound (any pitch in Hz, velocity 0..1),
//! `tick` renders one sample (the sum of every ringing voice), and `end_block` retires voices that
//! have rung out, once per control block. The struck ones keep a small voice pool, so a chord or
//! a fast run rings on; starting a note never allocates. Levels are set so that a velocity-1 note
//! of every instrument peaks at about 0.5.
//!
//! The bars, tines and tongues are modal synthesis ([`ModalBank`]): each mode is a decaying sine
//! with its own frequency ratio, level and ring time, measured on CC0 recordings
//! (`target/refs/jungle_kit`, sources in its SOURCES.tsv):
//!
//! * **Marimba** (sgossner 373585, joesh2 577702, LloydEvans09 185833): partials at 1, 4.0x
//!   (-16..-20 dB) and 10.0-10.1x (-8..-17 dB), a faint 17x; the fundamental rings 1.5 s at G2,
//!   the 4x about 1 s and the 10x 0.4 s. The tube resonator under the bar is what keeps the
//!   fundamental ringing; `resonator` sets it.
//! * **Kalimba** (foochie_foochie 331047, nemaavla 441134, hollandm 691805): an almost pure
//!   fundamental that rings 5-6 s at 250 Hz and 2 s at 785 Hz; the tine's first bending overtone
//!   at 6.3x (-10..-28 dB) dies in 0.4-0.9 s; a faint 2x (the tine's clamp) and 17.6x. The box
//!   adds a short woody knock under the pluck.
//! * **Slit drum** (sgossner 373446, 375701): a hollow log; each tongue has a fundamental that
//!   rings about 0.9 s at 108 Hz, a strong short tongue mode at 1.69x (-6 dB, 0.2 s) and the
//!   cavity's partials near 2x and 3x; everything above 4x dies in 0.25-0.45 s.
//! * **Shaker** (totalcult 388693, quatricise 734471): seeds in a gourd, Cook's PhISEM: a shake
//!   puts energy in, seeds collide at a rate that follows it, each collision a power-law-sized
//!   tick through the shell's resonances. Measured: 78-99 % of the energy above 2.5 kHz,
//!   centroid 7.7-8.5 kHz.
//! * **Flute / ocarina** (alegemaate 320849, TheDCHeck 379378; quena MarleneAyni 569392): a
//!   near-sine (ocarina: harmonics 40 dB down) or a breathier bamboo flute (2x -14 dB, 3x -20 dB,
//!   4x -23 dB); the tone builds in 15-55 ms with a chiff of breath noise and a slight scoop up
//!   into pitch.

use core::f32::consts::LN_10;

use crate::blocks::{hz_coef, mix_seed, OnePole};
use crate::dsp::{power_event, ModalBank, MAX_MODES};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::noise::Noise;

/// One mode of a bar, tine or tongue: frequency as a ratio of the note, level in dB as heard with
/// a medium mallet, and its ring time (60 dB) at the instrument's reference pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Partial {
    pub ratio: f32,
    pub db: f32,
    pub t60: f32,
}

const fn pt(ratio: f32, db: f32, t60: f32) -> Partial {
    Partial { ratio, db, t60 }
}

#[inline]
fn db(x: f32) -> f32 {
    (x / 20.0 * LN_10).exp()
}

/// Marimba bar (rosewood), at the reference pitch [`MARIMBA_REF_HZ`]. Levels are at the strike;
/// the short high modes then read 5-15 dB lower in a 300 ms spectrum, as the recordings do.
pub const MARIMBA_PARTIALS: [Partial; 4] = [pt(1.0, 0.0, 1.5), pt(4.0, -12.0, 0.55), pt(9.97, -3.0, 0.32), pt(17.1, -20.0, 0.15)];
pub const MARIMBA_REF_HZ: f32 = 262.0;
/// Kalimba tine, at [`KALIMBA_REF_HZ`].
pub const KALIMBA_PARTIALS: [Partial; 4] = [pt(1.0, 0.0, 5.0), pt(2.0, -30.0, 1.6), pt(6.33, -9.0, 0.6), pt(17.6, -32.0, 0.35)];
pub const KALIMBA_REF_HZ: f32 = 262.0;
/// Slit-drum tongue over its hollow log, at [`SLIT_DRUM_REF_HZ`].
pub const SLIT_DRUM_PARTIALS: [Partial; 9] = [
    pt(1.0, 0.0, 0.95),
    pt(1.69, 7.0, 0.21),
    pt(2.0, -12.0, 0.65),
    pt(2.49, -14.0, 0.28),
    pt(3.0, -17.0, 0.68),
    pt(3.41, -10.0, 0.27),
    pt(4.56, -6.0, 0.23),
    pt(5.8, -15.0, 0.34),
    pt(8.9, -19.0, 0.45),
];
pub const SLIT_DRUM_REF_HZ: f32 = 108.0;
/// A small free metal bar (a coin's or key's glint): the free-free bar's 1 : 2.76 : 5.40 : 8.93.
pub const METAL_PARTIALS: [Partial; 4] = [pt(1.0, 0.0, 1.1), pt(2.756, -5.0, 0.7), pt(5.404, -9.0, 0.4), pt(8.933, -14.0, 0.25)];
/// Struck glass (a gem's sparkle): a few inharmonic modes, bright and short.
pub const GLASS_PARTIALS: [Partial; 4] = [pt(1.0, 0.0, 0.7), pt(2.32, -8.0, 0.45), pt(4.25, -14.0, 0.3), pt(6.63, -20.0, 0.2)];

/// The ring-time multiplier of a mode at `hz` relative to its reference pitch: higher modes and
/// notes ring shorter, as measured (`exponent` 0.6 for the marimba, 0.85 for the kalimba).
#[inline]
fn ring_at(hz: f32, ref_hz: f32, exponent: f32) -> f32 {
    (ref_hz / hz.max(1.0)).powf(exponent)
}

/// How a mallet of `hardness` (0 soft yarn .. 1 hard plastic) weights a mode at `hz` relative
/// to the medium mallet the partial levels are measured with: a softer mallet stays in contact
/// longer and so excites the high modes less. Two one-pole corners, 450 Hz soft .. 3.2 kHz hard,
/// 1.1 kHz at medium.
#[inline]
pub fn mallet_weight(hz: f32, hardness: f32) -> f32 {
    let corner = |h: f32| 450.0 * (7.1f32).powf(h.clamp(0.0, 1.0));
    let resp = |c: f32| 1.0 / (1.0 + (hz / c) * (hz / c));
    resp(corner(hardness)) / resp(corner(0.45))
}

// ---------------------------------------------------------------------------------------------
// Struck voices
// ---------------------------------------------------------------------------------------------

/// One ringing note: a modal bank and the level it was last measured at.
#[derive(Clone, Copy, Debug)]
struct Ring {
    bank: ModalBank,
    /// Samples of the strike's force pulse still to feed (a short Hann pulse: the contact).
    kick: u32,
    level: f32,
    on: bool,
}

impl Ring {
    const IDLE: Ring = Ring { bank: ModalBank::new(), kick: 0, level: 0.0, on: false };
}

/// Magnitude response of a unit-area Hann pulse of length T at frequency f, as a function of fT.
fn hann_response(ft: f32) -> f32 {
    if ft < 1e-4 {
        return 1.0;
    }
    if (ft - 1.0).abs() < 1e-3 {
        return 0.5;
    }
    let x = core::f32::consts::PI * ft;
    (x.sin() / x / (1.0 - ft * ft)).abs()
}

/// A pool of ringing notes. A new note takes an idle voice, else the quietest.
#[derive(Clone, Debug)]
pub struct RingPool<const N: usize> {
    voices: [Ring; N],
    /// The contact pulse, in samples; it rounds the onset of the highest modes so no strike
    /// starts with a step.
    pulse: u32,
}

/// Length of the contact pulse that excites a struck voice (a mallet on a bar: 0.2-0.5 ms).
const CONTACT_SECS: f32 = 0.0003;

impl<const N: usize> Default for RingPool<N> {
    fn default() -> Self {
        RingPool { voices: [Ring::IDLE; N], pulse: 14 }
    }
}

impl<const N: usize> RingPool<N> {
    /// Start a note: `modes` as (Hz, linear level, T60 s); modes at or above 0.45 sr are dropped.
    fn start(&mut self, modes: &[(f32, f32, f32)], sr: f32) {
        self.pulse = ((CONTACT_SECS * sr).round() as u32).max(3);
        let k = match self.voices.iter().position(|v| !v.on) {
            Some(k) => k,
            None => (0..N).min_by(|&a, &b| self.voices[a].level.total_cmp(&self.voices[b].level)).unwrap_or(0),
        };
        let v = &mut self.voices[k];
        v.bank.clear();
        v.bank.set_len(modes.len().min(MAX_MODES));
        let pulse_secs = self.pulse as f32 / sr;
        for (i, &(hz, level, t60)) in modes.iter().enumerate().take(MAX_MODES) {
            v.bank.tune(i, hz, t60, sr);
            if v.bank.is_tuned(i) {
                // The pulse only rounds the onset: undo its roll-off (the mallet's is in `level`).
                v.bank.set_gain(i, level / hann_response(hz * pulse_secs).max(0.25));
                v.bank.set_live(i, true);
            }
        }
        v.kick = self.pulse;
        v.level = 1.0;
        v.on = true;
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let mut y = 0.0;
        let n = self.pulse as f32;
        for v in self.voices.iter_mut() {
            if v.on {
                // A Hann pulse of unit area.
                let x = if v.kick > 0 {
                    let i = (self.pulse - v.kick) as f32 + 0.5;
                    v.kick -= 1;
                    (1.0 - (TAU * i / n).cos()) / n
                } else {
                    0.0
                };
                y += v.bank.tick(x);
            }
        }
        y
    }

    pub fn end_block(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.on) {
            v.level = v.bank.energy(2e-6);
            if v.level == 0.0 && v.kick == 0 {
                v.on = false;
            }
        }
    }

    pub fn is_active(&self) -> bool {
        self.voices.iter().any(|v| v.on)
    }

    pub fn clear(&mut self) {
        for v in self.voices.iter_mut() {
            *v = Ring::IDLE;
        }
    }
}

/// The contact click of a mallet, a thumb or a stick: a short burst of low-passed noise.
#[derive(Clone, Copy, Debug)]
struct Knock {
    /// Rises to 1 over 0.5 ms: the noise starts from zero.
    rise: f32,
    rise_step: f32,
    env: f32,
    decay: f32,
    coef: f32,
    lp: [OnePole; 2],
}

impl Knock {
    fn idle() -> Knock {
        Knock { rise: 0.0, rise_step: 0.0, env: 0.0, decay: 0.0, coef: 1.0, lp: [OnePole::default(); 2] }
    }

    fn start(&mut self, level: f32, ms: f32, top_hz: f32, sr: f32) {
        if self.env < 1e-6 {
            self.rise = 0.0;
        }
        self.rise_step = 1.0 / (0.0005 * sr);
        self.env = self.env.max(level);
        self.decay = (-6.91 / (ms * 1e-3 * sr)).exp();
        self.coef = hz_coef(top_hz.min(0.45 * sr), sr);
    }

    #[inline]
    fn tick(&mut self, white: f32) -> f32 {
        if self.env < 1e-6 {
            self.env = 0.0;
            return 0.0;
        }
        let x = white * self.env * self.rise;
        self.rise = (self.rise + self.rise_step).min(1.0);
        self.env *= self.decay;
        let x = self.lp[0].lp(x, self.coef);
        self.lp[1].lp(x, self.coef)
    }

    fn busy(&self) -> bool {
        self.env > 0.0
    }
}

/// A marimba: rosewood bars over tube resonators, played with yarn mallets.
#[derive(Clone, Debug)]
pub struct Marimba {
    sr: f32,
    pool: RingPool<12>,
    knock: Knock,
    noise: Noise,
    rng: Rng,
    /// Ring-time multiplier, 1 as measured.
    pub ring: f32,
    /// The tube resonator: 0 none (a dry bar, the fundamental dies fast) .. 1 full; 0.7 as measured.
    pub resonator: f32,
}

impl Marimba {
    pub fn new(sr: f32, seed: u32) -> Self {
        Marimba { sr, pool: RingPool::default(), knock: Knock::idle(), noise: Noise::new(mix_seed(seed)), rng: Rng::new(mix_seed(seed ^ 0x3A3A)), ring: 1.0, resonator: 0.7 }
    }

    /// Strike the bar tuned to `hz` with `vel` (0..1) and a mallet of `hardness` (0 soft .. 1 hard).
    pub fn strike(&mut self, hz: f32, vel: f32, hardness: f32) {
        let mut modes = [(0.0, 0.0, 0.0); 4];
        // Where the mallet lands varies the overtones by a dB or two.
        for (m, p) in modes.iter_mut().zip(MARIMBA_PARTIALS.iter()) {
            let f = hz * p.ratio;
            let mut t60 = p.t60 * ring_at(f, MARIMBA_REF_HZ * p.ratio, 0.6) * self.ring;
            let mut level = db(p.db) * mallet_weight(f, hardness);
            if p.ratio == 1.0 {
                // The resonator: louder and longer fundamental.
                level *= 0.6 + 0.57 * self.resonator;
                t60 *= 0.35 + 0.93 * self.resonator;
            } else {
                level *= 1.0 + 0.2 * self.rng.next_bipolar();
            }
            *m = (f, level * vel * 0.5, t60.clamp(0.03, 6.0));
        }
        self.pool.start(&modes, self.sr);
        let h = hardness.clamp(0.0, 1.0);
        self.knock.start(vel * (0.02 + 0.06 * h), 2.5 - 1.5 * h, 1500.0 + 4500.0 * h, self.sr);
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let w = self.noise.white();
        self.pool.tick() + self.knock.tick(w)
    }

    pub fn end_block(&mut self) {
        self.pool.end_block();
    }

    pub fn is_active(&self) -> bool {
        self.pool.is_active() || self.knock.busy()
    }

    pub fn clear(&mut self) {
        self.pool.clear();
        self.knock = Knock::idle();
    }
}

/// A kalimba (thumb piano): steel tines on a small wooden box.
#[derive(Clone, Debug)]
pub struct Kalimba {
    sr: f32,
    pool: RingPool<12>,
    /// The box: three wooden modes knocked by every pluck.
    body: ModalBank,
    body_kick: f32,
    body_ringing: bool,
    knock: Knock,
    noise: Noise,
    rng: Rng,
    pub ring: f32,
    /// Level of the box's knock, 1 as measured.
    pub body_level: f32,
}

const KALIMBA_BODY: [(f32, f32, f32); 3] = [(210.0, 1.0, 0.07), (470.0, 0.8, 0.05), (1050.0, 0.4, 0.03)];

impl Kalimba {
    pub fn new(sr: f32, seed: u32) -> Self {
        let mut body = ModalBank::new();
        body.set_len(KALIMBA_BODY.len());
        for (k, &(hz, g, t60)) in KALIMBA_BODY.iter().enumerate() {
            body.tune(k, hz, t60, sr);
            body.set_gain(k, g);
        }
        Kalimba {
            sr,
            pool: RingPool::default(),
            body,
            body_kick: 0.0,
            body_ringing: false,
            knock: Knock::idle(),
            noise: Noise::new(mix_seed(seed)),
            rng: Rng::new(mix_seed(seed ^ 0x6B6B)),
            ring: 1.0,
            body_level: 1.0,
        }
    }

    /// Pluck the tine tuned to `hz` with `vel` (0..1); `hardness` 0 is the flesh of the thumb,
    /// 1 the nail (brighter, more of the 6.3x overtone).
    pub fn pluck(&mut self, hz: f32, vel: f32, hardness: f32) {
        let mut modes = [(0.0, 0.0, 0.0); 4];
        let h = hardness.clamp(0.0, 1.0);
        for (m, p) in modes.iter_mut().zip(KALIMBA_PARTIALS.iter()) {
            let f = hz * p.ratio;
            let t60 = p.t60 * ring_at(hz, KALIMBA_REF_HZ, 0.85) * self.ring;
            let bright = if p.ratio > 3.0 { (0.4 + 1.2 * h) * (1.0 + 0.25 * self.rng.next_bipolar()) } else { 1.0 };
            *m = (f, db(p.db) * bright * vel * 0.5, t60.clamp(0.03, 8.0));
        }
        self.pool.start(&modes, self.sr);
        self.body_kick += vel * 0.006 * self.body_level;
        self.knock.start(vel * (0.01 + 0.03 * h), 1.2, 2500.0 + 4000.0 * h, self.sr);
        for k in 0..KALIMBA_BODY.len() {
            self.body.set_live(k, true);
        }
        self.body_ringing = true;
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let w = self.noise.white();
        // The box is knocked by the same short pulse as the tine (spread over ~0.3 ms).
        let kick = self.body_kick * 0.2;
        self.body_kick -= kick;
        if self.body_kick < 1e-9 {
            self.body_kick = 0.0;
        }
        let b = self.body.tick(kick);
        self.pool.tick() + b + self.knock.tick(w)
    }

    pub fn end_block(&mut self) {
        self.pool.end_block();
        self.body_ringing = self.body.energy(2e-6) > 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.pool.is_active() || self.knock.busy() || self.body_ringing
    }

    pub fn clear(&mut self) {
        self.pool.clear();
        self.body.clear();
        self.knock = Knock::idle();
    }
}

/// A slit drum: a hollowed log with two tongues cut into its top, each its own pitch.
#[derive(Clone, Debug)]
pub struct SlitDrum {
    sr: f32,
    pool: RingPool<6>,
    knock: Knock,
    noise: Noise,
    rng: Rng,
    /// The two tongues' pitches in Hz (a fifth apart by default).
    pub tongues: [f32; 2],
    pub ring: f32,
}

impl SlitDrum {
    pub fn new(sr: f32, seed: u32) -> Self {
        SlitDrum {
            sr,
            pool: RingPool::default(),
            knock: Knock::idle(),
            noise: Noise::new(mix_seed(seed)),
            rng: Rng::new(mix_seed(seed ^ 0x51D7)),
            tongues: [130.8, 196.0],
            ring: 1.0,
        }
    }

    /// Hit tongue 0 (low) or 1 (high).
    pub fn hit_tongue(&mut self, tongue: usize, vel: f32, hardness: f32) {
        let hz = self.tongues[tongue.min(1)];
        self.hit(hz, vel, hardness);
    }

    /// Hit a tongue tuned to `hz`.
    pub fn hit(&mut self, hz: f32, vel: f32, hardness: f32) {
        let mut modes = [(0.0, 0.0, 0.0); SLIT_DRUM_PARTIALS.len()];
        for (m, p) in modes.iter_mut().zip(SLIT_DRUM_PARTIALS.iter()) {
            let f = hz * p.ratio;
            let t60 = p.t60 * ring_at(hz, SLIT_DRUM_REF_HZ, 0.5) * self.ring;
            let level = db(p.db) * mallet_weight(f, 0.3 + 0.4 * hardness) * (1.0 + 0.15 * self.rng.next_bipolar());
            *m = (f, level * vel * 0.22, t60.clamp(0.03, 3.0));
        }
        self.pool.start(&modes, self.sr);
        let h = hardness.clamp(0.0, 1.0);
        self.knock.start(vel * (0.03 + 0.05 * h), 3.0, 1200.0 + 2500.0 * h, self.sr);
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let w = self.noise.white();
        self.pool.tick() + self.knock.tick(w)
    }

    pub fn end_block(&mut self) {
        self.pool.end_block();
    }

    pub fn is_active(&self) -> bool {
        self.pool.is_active() || self.knock.busy()
    }

    pub fn clear(&mut self) {
        self.pool.clear();
        self.knock = Knock::idle();
    }
}

/// A small struck chime: a metal bar's glint (coins, keys) or a glass ping (gems).
#[derive(Clone, Debug)]
pub struct Chime {
    sr: f32,
    pool: RingPool<10>,
    rng: Rng,
    pub ring: f32,
}

impl Chime {
    pub fn new(sr: f32, seed: u32) -> Self {
        Chime { sr, pool: RingPool::default(), rng: Rng::new(mix_seed(seed)), ring: 1.0 }
    }

    /// Strike: `glass` false is metal ([`METAL_PARTIALS`]), true glass ([`GLASS_PARTIALS`]).
    pub fn strike(&mut self, hz: f32, vel: f32, glass: bool) {
        let table = if glass { &GLASS_PARTIALS } else { &METAL_PARTIALS };
        let mut modes = [(0.0, 0.0, 0.0); 4];
        for (m, p) in modes.iter_mut().zip(table.iter()) {
            let f = hz * p.ratio * (1.0 + 0.002 * self.rng.next_bipolar());
            let t60 = p.t60 * ring_at(hz, 2000.0, 0.5) * self.ring;
            *m = (f, db(p.db) * vel * 0.35 * (1.0 + 0.2 * self.rng.next_bipolar()), t60.clamp(0.02, 4.0));
        }
        self.pool.start(&modes, self.sr);
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        self.pool.tick()
    }

    pub fn end_block(&mut self) {
        self.pool.end_block();
    }

    pub fn is_active(&self) -> bool {
        self.pool.is_active()
    }

    pub fn clear(&mut self) {
        self.pool.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// Shaker
// ---------------------------------------------------------------------------------------------

/// A shaker: seeds in a dried gourd (PhISEM). Each `shake` throws the seeds once; they rattle
/// for its length, collisions thinning out as they settle.
#[derive(Clone, Debug)]
pub struct Shaker {
    sr: f32,
    rng: Rng,
    noise: Noise,
    /// Shake energy, the energy the throw is rising to, and its decay per sample.
    energy: f32,
    target: f32,
    energy_k: f32,
    /// The rattle's level (sum of recent collisions) and its decay per sample.
    sound: f32,
    sound_k: f32,
    shell: [Svf; 2],
    hp: OnePole,
    hp_coef: f32,
    /// Seeds: more is a denser, smoother rattle.
    pub seeds: f32,
}

impl Shaker {
    pub fn new(sr: f32, seed: u32) -> Self {
        let mut shell = [Svf::default(); 2];
        shell[0].set(FilterMode::BandPass, 4200.0, 0.55, sr);
        shell[1].set(FilterMode::BandPass, 8800.0, 0.45, sr);
        Shaker {
            sr,
            rng: Rng::new(mix_seed(seed)),
            noise: Noise::new(mix_seed(seed ^ 0x5EED)),
            energy: 0.0,
            target: 0.0,
            energy_k: 0.0,
            sound: 0.0,
            sound_k: (-6.91 / (0.004 * sr)).exp(),
            shell,
            hp: OnePole::default(),
            hp_coef: hz_coef(1800.0, sr),
            seeds: 48.0,
        }
    }

    /// One throw of the seeds with `vel` (0..1), rattling for about `secs`.
    pub fn shake(&mut self, vel: f32, secs: f32) {
        self.target = self.target.max(vel.clamp(0.0, 1.0));
        self.energy_k = (-6.91 / (secs.max(0.02) * self.sr)).exp();
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        if self.energy < 1e-4 && self.sound < 1e-6 && self.target == 0.0 {
            self.energy = 0.0;
            self.sound = 0.0;
            return 0.0;
        }
        // The hand accelerates the seeds over about 15 ms, then they settle.
        if self.target > 0.0 {
            self.energy += (self.target - self.energy) * (1.0 / (0.005 * self.sr));
            if self.energy > 0.9 * self.target {
                self.target = 0.0;
            }
        } else {
            self.energy *= self.energy_k;
        }
        // Collisions per second follow the energy; sizes follow a power law (most are tiny).
        let p = self.energy * self.seeds * 60.0 / self.sr;
        if let Some(size) = power_event(&mut self.rng, p, 2.5) {
            self.sound += size * self.energy;
        }
        let x = self.noise.white() * self.sound;
        self.sound *= self.sound_k;
        let y = self.shell[0].tick(x) + 0.7 * self.shell[1].tick(x);
        self.hp.hp(y, self.hp_coef) * 0.9
    }

    pub fn is_active(&self) -> bool {
        self.energy >= 1e-4 || self.sound >= 1e-6 || self.target > 0.0
    }

    pub fn clear(&mut self) {
        self.energy = 0.0;
        self.target = 0.0;
        self.sound = 0.0;
        self.shell.iter_mut().for_each(|s| s.reset());
        self.hp = OnePole::default();
    }
}

// ---------------------------------------------------------------------------------------------
// Flute / ocarina
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Blow {
    on: bool,
    t: f32,
    hz: f32,
    vel: f32,
    /// Seconds the breath is held before the release.
    hold: f32,
    /// Semitones the note slides by over its length (a comic droop, a lift).
    bend: f32,
    /// Vibrato depth in cents once it sets in.
    vibrato: f32,
    phase: [f32; 4],
    vib_phase: f32,
    breath: Svf,
    chiff: Svf,
    env: f32,
}

impl Blow {
    fn idle() -> Blow {
        Blow {
        on: false,
        t: 0.0,
        hz: 440.0,
        vel: 0.0,
        hold: 0.0,
        bend: 0.0,
        vibrato: 0.0,
        phase: [0.0; 4],
        vib_phase: 0.0,
        breath: Svf::default(),
        chiff: Svf::default(),
        env: 0.0,
        }
    }
}

/// A bamboo flute or an ocarina: a breath-driven, nearly sinusoidal tone.
#[derive(Clone, Debug)]
pub struct Flute {
    sr: f32,
    voices: [Blow; 4],
    noise: Noise,
    /// 0 ocarina (pure, round) .. 1 bamboo flute (breathier, more harmonics).
    pub tone: f32,
    /// Breath noise level, 1 as measured.
    pub breath: f32,
}

/// The tone builds in this long (measured 15-55 ms) and dies in this long after the breath stops.
const FLUTE_ATTACK: f32 = 0.035;
const FLUTE_RELEASE: f32 = 0.09;

impl Flute {
    pub fn new(sr: f32, seed: u32) -> Self {
        Flute { sr, voices: [Blow::idle(); 4], noise: Noise::new(mix_seed(seed)), tone: 0.5, breath: 1.0 }
    }

    /// Blow a note of `hz` for `secs` (the release follows), sliding `bend` semitones over the
    /// note, with `vibrato` cents of vibrato after the first 150 ms (0 for a plain note).
    pub fn note(&mut self, hz: f32, vel: f32, secs: f32, bend: f32, vibrato: f32) {
        let k = self.voices.iter().position(|v| !v.on).unwrap_or_else(|| (0..4).min_by(|&a, &b| self.voices[a].env.total_cmp(&self.voices[b].env)).unwrap_or(0));
        let mut breath = Svf::default();
        breath.set(FilterMode::BandPass, hz.min(0.45 * self.sr), 0.85, self.sr);
        let mut chiff = Svf::default();
        chiff.set(FilterMode::BandPass, (hz * 2.7).min(0.45 * self.sr), 0.3, self.sr);
        self.voices[k] = Blow { on: true, hz, vel: vel.clamp(0.0, 1.0), hold: secs.max(FLUTE_ATTACK), bend, vibrato, breath, chiff, ..Blow::idle() };
    }

    /// Longest a note of `secs` sounds.
    pub fn length(secs: f32) -> f32 {
        secs.max(FLUTE_ATTACK) + FLUTE_RELEASE * 1.5
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        let dt = 1.0 / self.sr;
        let mut y = 0.0;
        let (a2, a3, a4) = (db(-40.0 + 26.0 * self.tone), db(-42.0 + 22.0 * self.tone), db(-45.0 + 22.0 * self.tone));
        let breath_gain = self.breath * (0.03 + 0.05 * self.tone);
        for v in self.voices.iter_mut() {
            if !v.on {
                continue;
            }
            let t = v.t;
            v.t += dt;
            // Breath: rises with a soft curve, holds, releases.
            let target = if t < v.hold { 1.0 } else { 0.0 };
            let rate = if target > v.env { dt / FLUTE_ATTACK * 3.5 } else { dt / FLUTE_RELEASE * 3.0 };
            v.env += (target - v.env) * rate.min(1.0);
            if t >= v.hold && v.env < 1e-4 {
                v.on = false;
                continue;
            }
            // Pitch: a scoop up from 35 cents flat in the first 40 ms, the bend late in the
            // note (it sags at the end), vibrato after 150 ms.
            let scoop = -35.0 * (-t / 0.015).exp();
            let frac = (t / v.hold).clamp(0.0, 1.0);
            let bend = v.bend * 100.0 * frac * frac;
            v.vib_phase += 5.5 * dt;
            v.vib_phase -= v.vib_phase.floor();
            let vib = v.vibrato * ((t - 0.15) / 0.2).clamp(0.0, 1.0) * (TAU * v.vib_phase).sin();
            let inc = v.hz * ((scoop + bend + vib) / 1200.0).exp2() * dt;
            // Louder breath, more harmonics (overblowing brightens a flute).
            let e = v.env;
            let mut s = 0.0;
            for (h, (ph, a)) in v.phase.iter_mut().zip([1.0, a2 * e, a3 * e, a4 * e * e]).enumerate() {
                *ph += inc * (h + 1) as f32;
                *ph -= ph.floor();
                if (h + 1) as f32 * v.hz < 0.45 * self.sr {
                    s += a * (TAU * *ph).sin();
                }
            }
            let w = self.noise.white();
            let chiff = (-t / 0.02).exp() * 0.5;
            let noise = v.breath.tick(w) * breath_gain * 4.0 + v.chiff.tick(w) * chiff * breath_gain * 3.0;
            y += (s * 0.45 + noise) * e * v.vel;
        }
        y
    }

    pub fn end_block(&mut self) {}

    pub fn is_active(&self) -> bool {
        self.voices.iter().any(|v| v.on)
    }

    pub fn clear(&mut self) {
        self.voices = [Blow::idle(); 4];
    }
}
