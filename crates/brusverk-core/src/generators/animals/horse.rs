//! A horse: hooves by gait and surface, driven by speed, and its voice (whinny, snort, blow).
//!
//! **The gaits are the defining trait**, so their rhythms are exact: each gait is a table of
//! footfalls at fixed phases of the stride, the stride's length follows speed, and every hoof
//! lands on its sample. Measured on CC0 recordings (`target/refs/animals/horse`, onsets from
//! `tools/animals/envzoom.py`, strides grouped by their gaps) and checked against the
//! biomechanics literature (Clayton; Robilliard et al. 2007):
//!
//! | gait   | beats | stride (s)  | footfalls (stride phase)                          | measured |
//! |--------|-------|-------------|---------------------------------------------------|----------|
//! | walk   | 4     | 1.25..0.98  | LH 0, LF 0.26, RH 0.5, RF 0.76 (lateral sequence)  | beats 280..330 ms apart (pavement walk) |
//! | trot   | 2     | 0.80..0.62  | diagonal pairs at 0 and 0.5, hind 20..25 ms first  | beats 282..342 ms apart, a quieter flam ~44 ms before (hard dirt) |
//! | canter | 3     | 0.62..0.46  | trailing hind 0, diagonal pair 0.19..0.11, leading fore 0.39, then suspension | stride 445 ms: beats at 0, 50, 175 ms (Cabalgando) |
//! | gallop | 4     | 0.52..0.42  | hind 0, hind 0.20..0.13, fore 0.40..0.33, lead fore 0.56..0.46, suspension | stride 490 ms: beats at 0, 110, 206, 282 ms (telezon) |
//!
//! The forelegs carry about 60 % of the weight and land louder; at the canter and gallop the
//! horse breathes out once per stride (locomotor-respiratory coupling). Shod hooves on hard
//! ground strike twice (heel then toe, 30..45 ms apart on the pavement walk).
//!
//! **Surfaces** share the `footstep` input order (gravel 0, grass 0.1, dirt 0.2, wood 0.3,
//! stone 0.4, snow 0.5, metal 0.6, water 0.7, mud 0.8), so a game can feed both from one
//! raycast. Measured hits (`tools/impact_measure.py`): hard dirt is a thud (attack centroid
//! ~500 Hz, modes 95..190 Hz); cobblestones clack at 700..900 Hz with a ring at 600..900 Hz;
//! a wooden bridge booms with plank modes at 150..330 Hz (attack centroid 230..530 Hz); grass is
//! dull (centroid ~190 Hz, modes 140 and 265 Hz); gravel crunches (centroid 450..550 Hz).
//!
//! **Voice** (`target/refs/animals/horse_voice`): a whinny starts high and falls about 10
//! semitones (570 to 320 Hz over 1.5 s) with a deep 8 Hz vibrato (+-2 st), over a second, pure
//! high voice at 1.3..2 kHz in its first third (horses whinny with two fundamentals), and ends
//! in low pulses; a snort is breath through fluttering nostrils (30..40 Hz flutter, centroid
//! 0.8..2 kHz, under a third of it above 2.5 kHz); a blow is lower (centroid ~1 kHz, half under
//! 500 Hz) with the lips buzzing at about 40 Hz.

use super::{db, far, instance_seed, levels_db, name_seed, semis, Partials, SETTLE};
use crate::blocks::{hz_coef, mix_seed, OnePole, Reverb, SlowNoise, BLOCK};
use crate::dsp::{power_event, Air, Envelope};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// Gaits
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gait {
    Stand,
    Walk,
    Trot,
    Canter,
    Gallop,
}

pub const GAITS: [&str; 5] = ["stand", "walk", "trot", "canter", "gallop"];

impl Gait {
    pub fn index(self) -> usize {
        self as usize
    }

    /// Beats heard per stride (a trot's diagonal pairs land together).
    pub fn beats(self) -> usize {
        match self {
            Gait::Stand => 0,
            Gait::Walk | Gait::Gallop => 4,
            Gait::Trot => 2,
            Gait::Canter => 3,
        }
    }
}

/// Speed thresholds between gaits (the `speed` input): stand, walk, trot, canter, gallop.
pub const GAIT_SPEED: [f32; 4] = [0.03, 0.25, 0.5, 0.75];
const HYSTERESIS: f32 = 0.02;

/// The gait for `speed`, keeping `current` within the hysteresis band.
pub fn gait_for(speed: f32, current: Gait) -> Gait {
    let pick = |s: f32| match s {
        s if s < GAIT_SPEED[0] => Gait::Stand,
        s if s < GAIT_SPEED[1] => Gait::Walk,
        s if s < GAIT_SPEED[2] => Gait::Trot,
        s if s < GAIT_SPEED[3] => Gait::Canter,
        _ => Gait::Gallop,
    };
    let g = pick(speed);
    if g == current || current == Gait::Stand {
        return g;
    }
    // Only change once speed is clearly past the boundary.
    let up = pick(speed - HYSTERESIS);
    let down = pick(speed + HYSTERESIS);
    if up == g && down == g {
        g
    } else {
        current
    }
}

/// How far into its gait's speed range `speed` is (0..1).
pub fn within(gait: Gait, speed: f32) -> f32 {
    let (lo, hi) = match gait {
        Gait::Stand => return 0.0,
        Gait::Walk => (GAIT_SPEED[0], GAIT_SPEED[1]),
        Gait::Trot => (GAIT_SPEED[1], GAIT_SPEED[2]),
        Gait::Canter => (GAIT_SPEED[2], GAIT_SPEED[3]),
        Gait::Gallop => (GAIT_SPEED[3], 1.0),
    };
    ((speed - lo) / (hi - lo)).clamp(0.0, 1.0)
}

/// Stride length in seconds for a gait at `u` (0..1 through its speed range), for a horse of
/// average size.
pub fn stride_secs(gait: Gait, u: f32) -> f32 {
    let (slow, fast) = match gait {
        Gait::Stand => return 1.0,
        Gait::Walk => (1.25, 0.98),
        Gait::Trot => (0.80, 0.62),
        Gait::Canter => (0.62, 0.46),
        Gait::Gallop => (0.52, 0.42),
    };
    slow + (fast - slow) * u
}

/// One footfall: stride phase, foreleg or not, level (dB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footfall {
    pub phase: f32,
    pub fore: bool,
    pub db: f32,
}

const fn ff(phase: f32, fore: bool, db: f32) -> Footfall {
    Footfall { phase, fore, db }
}

/// The footfalls of one stride (four entries; a trot lands its diagonal pairs a flam apart).
pub fn footfalls(gait: Gait, u: f32) -> [Footfall; 4] {
    match gait {
        Gait::Stand | Gait::Walk => [ff(0.0, false, -2.0), ff(0.26, true, 0.0), ff(0.5, false, -2.0), ff(0.76, true, 0.0)],
        Gait::Trot => {
            let d = 0.03 - 0.01 * u;
            [ff(0.0, false, -6.0), ff(d, true, 0.0), ff(0.5, false, -6.0), ff(0.5 + d, true, 0.0)]
        }
        Gait::Canter => {
            let d = 0.19 - 0.08 * u;
            [ff(0.0, false, -2.0), ff(d, false, -4.0), ff(d + 0.025, true, -1.0), ff(0.39, true, 0.0)]
        }
        Gait::Gallop => [ff(0.0, false, -2.0), ff(0.2 - 0.07 * u, false, -2.0), ff(0.4 - 0.07 * u, true, -0.5), ff(0.56 - 0.10 * u, true, 1.0)],
    }
}

// ---------------------------------------------------------------------------------------------
// Ground
// ---------------------------------------------------------------------------------------------

/// The surfaces, in `surface` input order (as `footstep`: index / 10).
pub const SURFACES: [&str; 9] = ["gravel", "grass", "dirt", "wood", "stone", "snow", "metal", "water", "mud"];

/// What the ground does with a hoof. Hz, seconds (60 dB), levels.
#[derive(Clone, Copy, Debug)]
struct Ground {
    /// The hoof capsule's hollow "clop": two resonances excited by a short burst.
    clop_hz: f32,
    clop_res: f32,
    clop_decay: f32,
    clop: f32,
    /// Weight arriving: a low decaying sine.
    thud_hz: f32,
    thud_decay: f32,
    thud: f32,
    /// A shod hoof on hard ground: a click, then the toe a moment later.
    click_hz: f32,
    click: f32,
    toe_s: f32,
    /// Loose ground: grains per second, band, how long it settles.
    grains: f32,
    grain_lo: f32,
    grain_hi: f32,
    crunch_len: f32,
    crunch: f32,
    /// Struck boards or plate: (Hz, T60 s, gain), and a loose plank knocking after.
    modes: [(f32, f32, f32); 4],
    ring: f32,
    rattle: f32,
    splash: f32,
    suck: f32,
    /// Ground and hoof absorb the top: a 12 dB/oct roll-off from here (Hz). Measured dirt falls
    /// about 30 dB from 1 to 3 kHz; cobbles and plate keep more.
    top_hz: f32,
    trim_db: f32,
}

const NO_MODES: [(f32, f32, f32); 4] = [(100.0, 0.05, 0.0); 4];

const G: Ground = Ground {
    clop_hz: 600.0,
    clop_res: 0.6,
    clop_decay: 0.03,
    clop: 1.0,
    thud_hz: 110.0,
    thud_decay: 0.1,
    thud: 1.0,
    click_hz: 2800.0,
    click: 0.0,
    toe_s: 0.035,
    grains: 0.0,
    grain_lo: 300.0,
    grain_hi: 2500.0,
    crunch_len: 0.08,
    crunch: 0.0,
    modes: NO_MODES,
    ring: 0.0,
    rattle: 0.0,
    splash: 0.0,
    suck: 0.0,
    top_hz: 2500.0,
    trim_db: 0.0,
};

const GROUNDS: [Ground; 9] = [
    // Gravel: stones shift and grind after each hoof.
    Ground { clop_hz: 650.0, clop: 0.6, thud_hz: 105.0, thud: 0.6, grains: 900.0, grain_lo: 300.0, grain_hi: 2400.0, crunch_len: 0.06, crunch: 1.0, top_hz: 4000.0, trim_db: -1.0, ..G },
    // Grass: a dull short thump (modes measured at 140 and 265 Hz).
    Ground { clop_hz: 265.0, clop_res: 0.5, clop_decay: 0.04, clop: 1.6, thud_hz: 140.0, thud_decay: 0.09, thud: 1.4, grains: 500.0, grain_lo: 800.0, grain_hi: 3000.0, crunch_len: 0.05, crunch: 0.12, trim_db: -2.0, ..G },
    // Hard dirt: a thud (modes 95..190 Hz) with a hollow clop and a little grit.
    Ground { clop_hz: 480.0, clop_res: 0.55, clop_decay: 0.035, clop: 1.9, thud_hz: 100.0, thud_decay: 0.07, thud: 0.8, grains: 200.0, grain_lo: 400.0, grain_hi: 2500.0, crunch_len: 0.06, crunch: 0.25, trim_db: -1.0, ..G },
    // A wooden bridge: the boards boom (150..330 Hz), a loose plank knocks after.
    Ground {
        clop_hz: 560.0,
        clop_decay: 0.03,
        clop: 0.8,
        thud_hz: 172.0,
        thud_decay: 0.18,
        thud: 0.45,
        click_hz: 1900.0,
        click: 0.25,
        modes: [(202.0, 0.35, 1.0), (258.0, 0.22, 0.7), (330.0, 0.16, 0.6), (515.0, 0.08, 0.35)],
        ring: 1.6,
        rattle: 0.45,
        trim_db: -1.5,
        ..G
    },
    // Cobblestones: a sharp clack (clop 850 Hz), the shoe's click and toe.
    Ground { clop_hz: 760.0, clop_res: 0.7, clop_decay: 0.025, clop: 1.0, thud_hz: 120.0, thud_decay: 0.06, thud: 0.5, click_hz: 2800.0, click: 0.45, grains: 80.0, grain_lo: 1200.0, grain_hi: 3500.0, crunch_len: 0.04, crunch: 0.08, top_hz: 7000.0, trim_db: 0.0, ..G },
    // Snow: muffled, a dense soft crunch as it packs.
    Ground { clop_hz: 300.0, clop_res: 0.4, clop_decay: 0.03, clop: 0.4, thud_hz: 110.0, thud_decay: 0.08, thud: 0.9, grains: 2200.0, grain_lo: 250.0, grain_hi: 2000.0, crunch_len: 0.14, crunch: 0.7, trim_db: -4.0, ..G },
    // A metal plate (a ramp, a ship's deck): clack and ring.
    Ground { clop_hz: 800.0, clop_res: 0.65, clop_decay: 0.03, thud: 0.4, click_hz: 2600.0, click: 0.7, modes: [(590.0, 0.3, 0.7), (1080.0, 0.36, 1.0), (1790.0, 0.27, 0.6), (2870.0, 0.18, 0.4)], ring: 0.35, top_hz: 8000.0, trim_db: -6.0, ..G },
    // Shallow water: a splash over a slosh.
    Ground { clop_hz: 400.0, clop: 0.3, thud_hz: 100.0, thud: 0.5, grains: 1500.0, grain_lo: 1000.0, grain_hi: 6000.0, crunch_len: 0.08, crunch: 0.6, splash: 1.0, top_hz: 9000.0, trim_db: -5.0, ..G },
    // Mud: a wet slap and the suck as the hoof pulls out.
    Ground { clop_hz: 420.0, clop_res: 0.45, clop: 0.5, thud_hz: 90.0, thud: 0.6, grains: 700.0, grain_lo: 1500.0, grain_hi: 6000.0, crunch_len: 0.06, crunch: 0.5, suck: 1.0, top_hz: 6000.0, trim_db: 2.0, ..G },
];

/// The ground for a `surface` input value.
pub fn surface_index(surface: f32) -> usize {
    ((surface.clamp(0.0, 1.0) * 10.0 + 0.5) as usize).min(GROUNDS.len() - 1)
}

/// A two-pole resonator: a ringing mode or, struck, a decaying sine.
#[derive(Clone, Copy, Debug, Default)]
struct Mode {
    y1: f32,
    y2: f32,
    a1: f32,
    a2: f32,
    s: f32,
}

impl Mode {
    fn set(&mut self, hz: f32, t60: f32, sr: f32) {
        let w = TAU * hz.clamp(20.0, sr * 0.45) / sr;
        let r = (-6.9 / (t60.max(0.003) * sr)).exp();
        self.a1 = 2.0 * r * w.cos();
        self.a2 = -r * r;
        self.s = w.sin();
    }

    fn strike(&mut self, a: f32) {
        self.y1 += a * self.s;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let y = x + self.a1 * self.y1 + self.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = if y.abs() < 1e-20 { 0.0 } else { y };
        y
    }
}

/// One hoof, from its strike until it has rung out.
#[derive(Clone, Copy, Debug, Default)]
struct Hoof {
    on: bool,
    /// Seconds since the strike (negative: lands later in this block).
    t: f32,
    ground: usize,
    level: f32,
    tone: f32,
    ex: f32,
    ex_decay: f32,
    /// The strike's first half millisecond: a ramp, so no hoof starts with a digital step.
    rise: f32,
    clop: [Svf; 2],
    body: Svf,
    thud: Mode,
    click_bp: Svf,
    click: f32,
    click_decay: f32,
    toe_at: f32,
    toe_level: f32,
    toe_done: bool,
    rattle_at: f32,
    rattle_done: bool,
    modes: [Mode; 4],
    grain_env: f32,
    grain: Svf,
    grain_rate: f32,
    crunch_len: f32,
    splash_hp: Svf,
    suck: Mode,
    suck_at: f32,
    suck_done: bool,
    length: f32,
    top: [OnePole; 2],
}

const HOOVES: usize = 8;
/// Overall hoof level: a ridden walk on dirt peaks near -10 dBFS, a gallop near -4.
const HOOF_GAIN: f32 = 0.7;
const CLOP_GAIN: f32 = 2.2;
const THUD_GAIN: f32 = 0.25;
const CLICK_GAIN: f32 = 1.2;
const CRUNCH_GAIN: f32 = 2.0;
const RING_GAIN: f32 = 0.08;
const SPLASH_GAIN: f32 = 0.8;

model_params! {
    /// One horse. Speed (the gait), surface, load and distance are inputs.
    HorseParams / HorseParamId {
        size: "body/size" = 0.5, UNIT;
        shod: "hoof/shod" = 1.0, UNIT;
        brightness: "hoof/brightness" = 0.5, UNIT;
        variation: "hoof/variation" = 0.5, UNIT;
        breath: "breath/level" = 0.5, UNIT;
        tack: "tack/level" = 0.3, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// `horse`: hooves by gait.
pub struct Horse {
    sr: f32,
    noise: Noise,
    rng: Rng,
    hooves: [Hoof; HOOVES],
    gait: Gait,
    phase: f32,
    stride: f32,
    /// This stride's per-footfall timing jitter (stride phase) and level jitter (dB).
    jitter: [(f32, f32); 4],
    speed: f32,
    air: Air,
    reverb: Reverb,
    /// The exhale coupled to the stride, and the saddle's creak.
    breath_env: Envelope,
    breath_bp: Svf,
    breath_lp: OnePole,
    breath_level: f32,
    creak_env: Envelope,
    creak_bp: Svf,
    flutter: SlowNoise,
}

impl Horse {
    /// The current gait (for tests and debugging views).
    pub fn gait(&self) -> Gait {
        self.gait
    }

    fn strike(&mut self, fall: Footfall, x: &[f32], p: &HorseParams, offset: f32, u: f32) {
        let (surface, load) = (x[1], x[2]);
        let gi = surface_index(surface);
        let g = &GROUNDS[gi];
        let sr = self.sr;
        let v = p.variation * 2.0;
        let k = (0..HOOVES).find(|&k| !self.hooves[k].on).unwrap_or_else(|| (0..HOOVES).max_by(|&a, &b| self.hooves[a].t.total_cmp(&self.hooves[b].t)).unwrap_or(0));
        let r = &mut self.rng;
        let gauss = |r: &mut Rng| (r.next_bipolar() + r.next_bipolar() + r.next_bipolar()).clamp(-2.5, 2.5);
        let big = 0.8 + 0.4 * p.size;
        let mass = (0.7 + 0.6 * load) * big;
        // Faster gaits strike harder.
        let force = (0.5 + 0.5 * self.speed) * mass.powf(0.7);
        let level = HOOF_GAIN * force * db(fall.db + g.trim_db + v * 1.0 * gauss(r));
        let tone = (2.0 * (p.brightness - 0.5)).exp2() / big.powf(0.5) * (1.0 + 0.04 * v * gauss(r)) * (1.05 - 0.1 * load);
        let shod = p.shod;
        let h = &mut self.hooves[k];
        *h = Hoof { on: true, t: -offset, ground: gi, level: level * p.gain, tone, ..Hoof::default() };
        h.ex = 1.0;
        h.ex_decay = (-6.9 / (g.clop_decay * sr)).exp();
        let clop = g.clop_hz * tone * (1.0 + 0.05 * v * r.next_bipolar());
        h.clop[0].set(FilterMode::BandPass, clop, g.clop_res, sr);
        h.clop[1].set(FilterMode::BandPass, clop * 1.85, g.clop_res * 0.8, sr);
        h.body.set(FilterMode::LowPass, clop * 0.8, 0.1, sr);
        h.thud.set(g.thud_hz / big * (1.1 - 0.2 * load), g.thud_decay * (0.8 + 0.4 * load), sr);
        h.thud.strike(g.thud * mass * if fall.fore { 1.2 } else { 1.0 });
        h.click = g.click * shod * shod;
        h.click_bp.set(FilterMode::BandPass, g.click_hz * tone.sqrt(), 0.45, sr);
        h.click_decay = (-6.9 / (0.006 * sr)).exp();
        h.toe_at = g.toe_s * (1.0 + 0.2 * v * r.next_bipolar()) * (1.0 - 0.4 * u);
        h.toe_level = if g.click > 0.0 { r.range(0.5, 0.9) } else { 0.0 };
        h.toe_done = h.toe_level <= 0.0;
        h.rattle_at = r.range(0.02, 0.045);
        h.rattle_done = g.rattle <= 0.0;
        for (m, &(hz, t60, gain)) in h.modes.iter_mut().zip(&g.modes) {
            m.set(hz * (1.0 + 0.04 * v * r.next_bipolar()) / big.sqrt(), t60, sr);
            m.strike(gain * g.ring);
        }
        h.grain_rate = g.grains * (0.7 + 0.6 * load) * (0.7 + 0.6 * self.speed);
        h.crunch_len = g.crunch_len * (0.8 + 0.4 * load);
        h.splash_hp.set(FilterMode::HighPass, 900.0, 0.15, sr);
        h.suck_at = r.range(0.12, 0.2) * (1.2 - 0.6 * u);
        h.suck_done = g.suck <= 0.0;
        let ring = if g.ring > 0.0 { g.modes.iter().map(|m| m.1).fold(0.0, f32::max) } else { 0.0 };
        h.length = (0.25f32).max(g.thud_decay * 1.3).max(ring + 0.05).max(h.crunch_len * 2.0 + 0.05) + if g.suck > 0.0 { 0.35 } else { 0.0 } + if g.splash > 0.0 { 0.3 } else { 0.0 };
    }

    fn render_hoof(&mut self, k: usize, out: &mut [f32]) {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let h = &mut self.hooves[k];
        let g = &GROUNDS[h.ground];
        let grain_decay = (-1.0 / (0.004 * sr)).exp();
        let rise_step = 1.0 / (0.0005 * sr);
        let top = hz_coef((g.top_hz * h.tone).min(0.45 * sr), sr);
        let block = out.len() as f32 * dt;
        let tm = (h.t + 0.5 * block).max(0.0);
        let density = if g.crunch > 0.0 { (1.0 - (-tm / 0.01).exp()) * (-tm / h.crunch_len.max(0.01)).exp() } else { 0.0 };
        let grain_p = h.grain_rate * density / sr;
        let splash_env = if g.splash > 0.0 { (1.0 - (-tm / 0.01).exp()) * (-tm / 0.07).exp() * SPLASH_GAIN } else { 0.0 };
        for o in out.iter_mut() {
            h.t += dt;
            if h.t < 0.0 {
                continue;
            }
            if !h.toe_done && h.t >= h.toe_at {
                h.toe_done = true;
                h.click = h.click.max(g.click * h.toe_level);
                h.ex = h.ex.max(0.5 * h.toe_level);
            }
            if !h.rattle_done && h.t >= h.rattle_at {
                // A loose plank knocks back.
                h.rattle_done = true;
                for (m, &(_, _, gain)) in h.modes.iter_mut().zip(&g.modes) {
                    m.strike(gain * g.ring * g.rattle);
                }
                h.ex = h.ex.max(0.25 * g.rattle);
            }
            if !h.suck_done && h.t >= h.suck_at {
                h.suck_done = true;
                h.suck.set(self.rng.range(160.0, 260.0), 0.12, sr);
                h.suck.strike(0.6 * g.suck);
            }
            h.rise = (h.rise + rise_step).min(1.0);
            let w = self.noise.white() * h.rise;
            let e = w * h.ex;
            h.ex *= h.ex_decay;
            let mut y = (h.clop[0].tick(e) + 0.5 * h.clop[1].tick(e)) * g.clop * CLOP_GAIN + h.body.tick(e) * 0.4 * g.clop;
            y += h.thud.tick(0.0) * THUD_GAIN;
            if h.click > 1e-4 {
                y += h.click_bp.tick(w * h.click) * CLICK_GAIN;
                h.click *= h.click_decay;
            }
            if g.ring > 0.0 {
                let mut ring = 0.0;
                for m in h.modes.iter_mut() {
                    ring += m.tick(0.0);
                }
                y += ring * RING_GAIN;
            }
            if g.crunch > 0.0 {
                if let Some(a) = power_event(&mut self.rng, grain_p, 2.0) {
                    h.grain_env = h.grain_env.max(a * density.sqrt());
                    let hz = g.grain_lo * (g.grain_hi / g.grain_lo).powf(self.rng.next_f32()) * h.tone;
                    h.grain.set(FilterMode::BandPass, hz, 0.35, sr);
                }
                if h.grain_env > 1e-4 {
                    y += h.grain.tick(self.noise.pink() * 3.0 * h.grain_env) * g.crunch * CRUNCH_GAIN;
                    h.grain_env *= grain_decay;
                }
            }
            if splash_env > 0.0 {
                y += h.splash_hp.tick(self.noise.pink() * 2.0) * splash_env;
            }
            if g.suck > 0.0 {
                y += h.suck.tick(0.0) * 0.3;
            }
            let y = h.top[0].lp(y, top);
            *o += h.top[1].lp(y, top) * h.level;
        }
        if h.t > h.length {
            h.on = false;
        }
    }
}

impl Generator for Horse {
    type P = HorseParams;
    const NAME: &'static str = "horse";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A horse's hooves, by gait: `speed` picks walk (4-beat), trot (2-beat), canter (3-beat) or gallop (4-beat) and the \
        stride's length, with each gait's measured rhythm; `surface` as `footstep` (gravel, grass, dirt, a wooden bridge, cobblestone, snow, \
        metal, water, mud); `load` for a rider or a pack. Breath on every canter and gallop stride; a saddle creak with a rider.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.15, doc: "0 standing, 0.03..0.25 walk, 0.25..0.5 trot, 0.5..0.75 canter, 0.75..1 gallop (and faster strides within each)" },
        InputSpec { name: "surface", default: 0.2, doc: "Ground, index / 10 as `footstep`: 0 gravel, 0.1 grass, 0.2 dirt, 0.3 wood (bridge), 0.4 stone (cobbles), 0.5 snow, 0.6 metal, 0.7 water, 0.8 mud" },
        InputSpec { name: "load", default: 0.5, doc: "0 a loose horse, 0.5 with a rider, 1 heavily loaded: heavier, lower hooves" },
        InputSpec { name: "gait", default: 0.0, doc: "0 automatic from speed; else force a gait: 0.25 walk, 0.5 trot, 0.75 canter, 1 gallop" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here, 1 far off" },
    ];
    // Surface and gait are indices: never smoothed. Speed has its own inertia.
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, HorseParams)> {
        let d = HorseParams::default();
        vec![
            ("Pony", HorseParams { size: 0.15, brightness: 0.6, ..d }),
            ("Draft horse", HorseParams { size: 0.95, brightness: 0.4, breath: 0.6, ..d }),
            ("Unshod", HorseParams { shod: 0.0, ..d }),
            ("Courtyard", HorseParams { room: 0.4, ..d }),
            ("Distant", HorseParams { brightness: 0.35, breath: 0.2, tack: 0.0, gain: 0.8, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x4085_0000);
        Horse {
            sr,
            noise: Noise::new(mix_seed(seed ^ 1)),
            rng: Rng::new(mix_seed(seed ^ 2)),
            hooves: [Hoof::default(); HOOVES],
            gait: Gait::Stand,
            phase: 0.0,
            stride: 1.0,
            jitter: [(0.0, 0.0); 4],
            speed: 0.0,
            air: Air::default(),
            reverb: Reverb::new(sr),
            breath_env: Envelope::default(),
            breath_bp: Svf::default(),
            breath_lp: OnePole::default(),
            breath_level: 0.0,
            creak_env: Envelope::default(),
            creak_bp: Svf::default(),
            flutter: SlowNoise::new(seed ^ 3),
        }
    }

    fn snap(&mut self, x: &[f32], _p: &HorseParams) {
        self.speed = x[0];
    }

    fn block(&mut self, x: &[f32], p: &HorseParams, out: &mut [f32]) {
        out.iter_mut().for_each(|s| *s = 0.0);
        let sr = self.sr;
        let n = out.len();
        let block = n as f32 / sr;
        self.speed += (x[0] - self.speed) * (1.0 - (-block / 0.4).exp());
        let forced = match x[3] {
            g if g < 0.125 => None,
            g if g < 0.375 => Some(Gait::Walk),
            g if g < 0.625 => Some(Gait::Trot),
            g if g < 0.875 => Some(Gait::Canter),
            _ => Some(Gait::Gallop),
        };
        let want = if x[0] < GAIT_SPEED[0] && self.speed < GAIT_SPEED[0] * 2.0 { Gait::Stand } else { forced.unwrap_or_else(|| gait_for(self.speed, self.gait)) };
        // A standing horse sets off at once; otherwise the gait changes at a stride's end.
        if self.gait == Gait::Stand && want != Gait::Stand {
            self.gait = want;
            self.phase = 0.999_999;
        }
        let size_k = 0.85 + 0.3 * p.size;
        let u = within(self.gait, self.speed);
        if self.gait != Gait::Stand {
            self.stride = stride_secs(self.gait, u) * size_k;
            let rate = 1.0 / self.stride;
            let prev = self.phase;
            let mut cur = prev + rate * block;
            let falls = footfalls(self.gait, u);
            // Footfalls between the old and new phase land on their exact sample.
            let fire = |s: &mut Self, from: f32, to: f32, base: f32, falls: &[Footfall; 4], jitter: &[(f32, f32); 4]| {
                for (f, j) in falls.iter().zip(jitter) {
                    let ph = (f.phase + j.0).max(0.0);
                    if ph >= from && ph < to {
                        let offset = (ph - base) / rate;
                        let mut fall = *f;
                        fall.db += j.1;
                        s.strike(fall, x, p, offset, u);
                    }
                }
            };
            let jitter = self.jitter;
            fire(self, prev, cur.min(1.0), prev, &falls, &jitter);
            if cur >= 1.0 {
                cur -= 1.0;
                // A new stride: maybe a new gait, new jitter (about 5 ms of timing, 2 dB).
                let next = if x[0] < GAIT_SPEED[0] { Gait::Stand } else { forced.unwrap_or_else(|| gait_for(self.speed, self.gait)) };
                self.gait = next;
                let v = p.variation * 2.0;
                let jt = 0.005 / self.stride * v;
                for j in self.jitter.iter_mut() {
                    *j = (jt * self.rng.next_bipolar(), 1.5 * v * self.rng.next_bipolar());
                }
                if self.gait != Gait::Stand {
                    let u2 = within(self.gait, self.speed);
                    let falls2 = footfalls(self.gait, u2);
                    let jitter = self.jitter;
                    let base = prev - 1.0;
                    fire(self, 0.0, cur, base, &falls2, &jitter);
                    // Breath out on every canter and gallop stride, just after the leading fore.
                    if matches!(self.gait, Gait::Canter | Gait::Gallop) && p.breath > 0.0 {
                        self.breath_level = p.breath * (0.5 + 0.5 * self.speed);
                        self.breath_env.trigger(1.0);
                        self.breath_bp.set(FilterMode::BandPass, self.rng.range(700.0, 1000.0), 0.3, sr);
                    }
                    if x[2] > 0.25 && p.tack > 0.0 && self.rng.next_f32() < 0.7 {
                        self.creak_env.trigger(p.tack * (x[2] - 0.2) * self.rng.range(0.5, 1.0));
                        self.creak_bp.set(FilterMode::BandPass, self.rng.range(500.0, 900.0), 0.75, sr);
                    }
                } else {
                    cur = 0.0;
                }
            }
            self.phase = cur;
        }
        for k in 0..HOOVES {
            if self.hooves[k].on {
                self.render_hoof(k, out);
            }
        }
        // Breath and creak.
        let dt = 1.0 / sr;
        let flutter = 1.0 + 0.5 * self.flutter.advance(35.0, block);
        if !self.breath_env.is_idle() || !self.creak_env.is_idle() {
            let lp = hz_coef(1600.0, sr);
            for o in out.iter_mut() {
                let b = self.breath_env.tick(dt, 0.03, 0.06, 0.18, 0.0, 0.05);
                let c = self.creak_env.tick(dt, 0.01, 0.05, 0.12, 0.0, 0.05);
                let w = self.noise.white();
                if b > 0.0 {
                    *o += self.breath_lp.lp(self.breath_bp.tick(w) + 0.3 * w, lp) * b * self.breath_level * flutter * 0.25 * p.gain;
                }
                if c > 0.0 {
                    // Leather: a resonant crackle.
                    let crackle = if self.rng.next_f32() < 0.02 { self.rng.next_bipolar() * 8.0 } else { 0.0 };
                    *o += self.creak_bp.tick(crackle + 0.2 * w) * c * 0.15 * p.gain;
                }
            }
        }
        // A horse stays audible across a field: distance 1 is 70 % of `far`.
        far(&mut self.air, 0.7 * x[4], sr);
        let rt = 0.6 + 1.2 * p.room;
        for o in out.iter_mut() {
            let y = self.air.tick(*o);
            *o = y + if p.room > 0.0 { self.reverb.tick(y, rt, 0.4) * 0.6 * p.room } else { 0.0 };
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The horse's voice
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A horse's voice, shared by `horse_whinny`, `horse_snort` and `horse_blow`.
    HorseVoiceParams / HorseVoiceParamId {
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        breath: "voice/breath" = 0.5, UNIT;
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.2, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

fn horse_voice_presets() -> Vec<(&'static str, HorseVoiceParams)> {
    let d = HorseVoiceParams::default();
    vec![
        ("Pony", HorseVoiceParams { pitch: 4.0, length: 0.8, ..d }),
        ("Stallion", HorseVoiceParams { pitch: -3.0, length: 1.2, breath: 0.6, ..d }),
        ("Stable", HorseVoiceParams { room: 0.5, ..d }),
        ("Donkey-ish", HorseVoiceParams { pitch: -7.0, breath: 0.8, length: 1.4, ..d }),
    ]
}

const VOICE_INPUTS: &[InputSpec] = &[
    InputSpec { name: "power", default: 1.0, doc: "Soft .. full voice" },
    InputSpec { name: "distance", default: 0.0, doc: "0 right here, 1 far off" },
    InputSpec { name: "excitement", default: 0.5, doc: "0 calm .. 1 agitated: longer, higher, more" },
];

/// Whinny keypoints, transcribed (3bagbrew 0.3..1.7 s): (fraction, semitones re the start).
/// The low voice falls about 10 semitones; the vibrato rides on it.
const WHINNY: [(f32, f32); 6] = [(0.0, 0.0), (0.17, -2.5), (0.42, -4.8), (0.7, -6.3), (0.87, -7.5), (1.0, -10.5)];
/// Whinny harmonics (dB re the fundamental), measured: h2 -10, h3 -8, h4 -13, h5 -20 ...
const WHINNY_DB: [f32; 8] = [0.0, -10.0, -8.0, -13.0, -20.0, -26.0, -30.0, -34.0];
/// The high voice (G0): 1.3..2 kHz, nearly pure (h2 -20 dB), in the first third.
const HIGH_DB: [f32; 3] = [0.0, -20.0, -40.0];

/// Which horse call.
#[derive(Clone, Copy, Debug, PartialEq)]
enum HorseCall {
    Whinny,
    Snort,
    Blow,
}

/// One horse call; one per generator.
struct HorseVoice {
    sr: f32,
    seed: u32,
    call: HorseCall,
    low: Partials,
    high: Partials,
    low_lv: [f32; 8],
    high_lv: [f32; 3],
    noise: Noise,
    rng: Rng,
    nose: [Svf; 2],
    lip: Svf,
    air: Air,
    reverb: Reverb,
    t: f32,
    dur: f32,
    f0: f32,
    g0: f32,
    vib_hz: f32,
    vib: f32,
    vib_ph: f32,
    wander: SlowNoise,
    flutter_hz: f32,
    flutter_ph: f32,
    bursts: u32,
    level: f32,
    tail: f32,
    active: bool,
    pitch_ratio: f32,
}

impl HorseVoice {
    fn new(sr: f32, seed: u32, call: HorseCall) -> Self {
        let mut low_lv = [0.0; 8];
        levels_db(&WHINNY_DB, &mut low_lv);
        let mut high_lv = [0.0; 3];
        levels_db(&HIGH_DB, &mut high_lv);
        HorseVoice {
            sr,
            seed,
            call,
            low: Partials::default(),
            high: Partials::default(),
            low_lv,
            high_lv,
            noise: Noise::new(mix_seed(seed ^ 0x51)),
            rng: Rng::new(mix_seed(seed ^ 0x52)),
            nose: [Svf::default(); 2],
            lip: Svf::default(),
            air: Air::default(),
            reverb: Reverb::new(sr),
            t: 0.0,
            dur: 1.0,
            f0: 570.0,
            g0: 1500.0,
            vib_hz: 8.0,
            vib: 2.0,
            flutter_hz: 35.0,
            vib_ph: 0.0,
            wander: SlowNoise::new(seed ^ 0x53),
            flutter_ph: 0.0,
            bursts: 1,
            level: 0.0,
            tail: 0.0,
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &HorseVoiceParams) {
        let v = p.variation.clamp(0.0, 1.0);
        if v <= 0.0 && !self.active {
            self.rng = Rng::new(mix_seed(self.seed ^ 0x52));
            self.noise = Noise::new(mix_seed(self.seed ^ 0x51));
            self.reverb.clear();
        }
        let (power, distance, exc) = (x[0], x[1], x[2]);
        let r = &mut self.rng;
        let pitch = semis(p.pitch + 3.0 * (exc - 0.5) + v * 1.0 * r.next_bipolar()) * self.pitch_ratio;
        let len = p.length * (0.8 + 0.4 * exc) * (1.0 + 0.15 * v * r.next_bipolar());
        match self.call {
            HorseCall::Whinny => {
                self.dur = 1.5 * len;
                self.f0 = 570.0 * pitch;
                self.g0 = r.range(1300.0, 1900.0) * pitch;
                self.vib_hz = 8.1 * (1.0 + 0.1 * v * r.next_bipolar());
                self.vib = 0.8 + 0.5 * exc;
                // Breath through the whole call (the recordings are noisy, not a clean tone).
                self.nose[0].set(FilterMode::BandPass, 1400.0 * pitch.sqrt(), 0.12, self.sr);
                self.vib_ph = 0.0;
            }
            HorseCall::Snort => {
                self.dur = 0.42 * len;
                self.flutter_hz = r.range(30.0, 40.0);
                self.bursts = if exc > 0.6 { 2 } else { 1 };
                self.nose[0].set(FilterMode::BandPass, 900.0 * pitch.sqrt(), 0.35, self.sr);
                self.nose[1].set(FilterMode::BandPass, 1900.0 * pitch.sqrt(), 0.3, self.sr);
            }
            HorseCall::Blow => {
                self.dur = 0.65 * len;
                self.flutter_hz = r.range(36.0, 44.0) * pitch.sqrt();
                self.nose[0].set(FilterMode::BandPass, 700.0 * pitch.sqrt(), 0.3, self.sr);
                self.nose[1].set(FilterMode::LowPass, 1400.0, 0.1, self.sr);
                self.lip.set(FilterMode::BandPass, 380.0 * pitch.sqrt(), 0.55, self.sr);
            }
        }
        self.level = (0.25 + 0.75 * power) * (1.0 + 0.15 * v * r.next_bipolar());
        self.t = 0.0;
        self.flutter_ph = 0.0;
        self.low.reset();
        self.high.reset();
        far(&mut self.air, distance, self.sr);
        self.active = true;
    }

    fn total(&self) -> f32 {
        match self.call {
            HorseCall::Snort if self.bursts > 1 => 2.0 * self.dur + 0.15,
            _ => self.dur,
        }
    }

    fn sample(&mut self, p: &HorseVoiceParams) -> f32 {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let t = self.t;
        self.t += dt;
        match self.call {
            HorseCall::Whinny => {
                let u = (t / self.dur).min(1.0);
                if u >= 1.0 {
                    return 0.0;
                }
                // The low voice: falling contour, deep vibrato, then low pulses (the nicker).
                let mut s = 0.0;
                for w in WHINNY.windows(2) {
                    if u <= w[1].0 {
                        s = w[0].1 + (w[1].1 - w[0].1) * (u - w[0].0) / (w[1].0 - w[0].0);
                        break;
                    }
                }
                // A real whinny's vibrato is irregular: its rate and depth wander.
                let wn = self.wander.advance(9.0, dt);
                self.vib_ph = (self.vib_ph + self.vib_hz * (1.0 + 0.45 * wn) * dt).fract();
                let vib = self.vib * (1.0 + 0.6 * wn) * (TAU * self.vib_ph).sin() * (0.6 + 0.6 * u);
                let f = self.f0 * semis(s + vib);
                let att = (t / 0.08).min(1.0);
                let rel = ((1.0 - u) / 0.12).min(1.0);
                // The nicker: the last fifth pulses at about 10 Hz.
                let pulse = if u > 0.8 { 0.5 + 0.5 * (TAU * 10.0 * t).cos() } else { 1.0 };
                let mut y = self.low.tick(f, &self.low_lv, sr) * att * rel * pulse * 0.5;
                // The high voice: an arch over the first 35 %.
                if u < 0.38 {
                    let hu = u / 0.38;
                    // It starts near 2 kHz and falls about 5 semitones (3bagbrew, poodaddy69).
                    let g = self.g0 * semis(2.0 + 0.8 * (core::f32::consts::PI * hu).sin() - 5.0 * hu);
                    let e = (hu / 0.1).min(1.0) * ((1.0 - hu) / 0.25).min(1.0);
                    y += self.high.tick(g, &self.high_lv, sr) * e * 0.45;
                }
                let b = self.nose[0].tick(self.noise.pink() * 2.0) * 0.5 * p.breath * att * rel;
                y + b
            }
            HorseCall::Snort => {
                let total = self.total();
                if t >= total {
                    return 0.0;
                }
                let tb = if t > self.dur + 0.15 { t - self.dur - 0.15 } else { t };
                if tb > self.dur {
                    return 0.0;
                }
                let u = tb / self.dur;
                let env = (tb / 0.015).min(1.0) * (1.0 - u).powf(1.5);
                self.flutter_ph = (self.flutter_ph + self.flutter_hz * dt).fract();
                let flap = 0.15 + 0.85 * (0.5 + 0.5 * (TAU * self.flutter_ph).cos()).powi(2);
                // Pink breath: a snort's energy is mostly under 2 kHz.
                let w = self.noise.pink() * 2.0;
                let y = self.nose[0].tick(w) * 1.0 + self.nose[1].tick(w) * 0.2;
                y * env * flap * (0.6 + 0.8 * p.breath) * 1.5
            }
            HorseCall::Blow => {
                if t >= self.dur {
                    return 0.0;
                }
                let u = t / self.dur;
                let env = (t / 0.04).min(1.0) * (1.0 - u).powf(1.2);
                self.flutter_ph += self.flutter_hz * dt;
                let mut buzz = 0.0;
                if self.flutter_ph >= 1.0 {
                    self.flutter_ph -= 1.0;
                    buzz = 1.0;
                }
                let w = self.noise.white();
                let lips = self.lip.tick(buzz * 6.0 + 0.3 * w);
                let nb = self.nose[0].tick(w);
                let breath = self.nose[1].tick(nb);
                let flap = 0.5 + 0.5 * (TAU * self.flutter_ph).cos();
                (lips * 0.8 + breath * (0.5 + 0.5 * flap) * (0.6 + 0.8 * p.breath)) * env * 2.2
            }
        }
    }

    fn render(&mut self, p: &HorseVoiceParams, out: &mut [f32]) {
        if !self.active {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let total = self.total();
        let rt = 0.4 + 1.6 * p.room;
        let send = 0.4 * p.room;
        let gain = self.level * HORSE_VOICE_GAIN * p.gain;
        for o in out.iter_mut() {
            let s = self.sample(p) * gain;
            let y = self.air.tick(s);
            *o = y + if send > 0.0 { self.reverb.tick(y, rt, 0.5) * send } else { 0.0 };
        }
        if self.t > total {
            // Ring out the room, then fade it over the last 50 ms.
            self.tail += out.len() as f32 / self.sr;
            let left = rt - self.tail;
            if send > 0.0 && left < 0.05 {
                for o in out.iter_mut() {
                    *o *= (left / 0.05).max(0.0);
                }
            }
            if send <= 0.0 || left <= 0.0 {
                self.active = false;
                self.tail = 0.0;
                self.air.reset();
                self.reverb.clear();
                self.nose.iter_mut().for_each(|f| f.reset());
                self.lip.reset();
            }
        }
    }

    fn length(call: HorseCall, p: &HorseVoiceParams) -> f32 {
        let len = p.length * 1.2 * (1.0 + 0.15 * p.variation);
        let body = match call {
            HorseCall::Whinny => 1.5 * len,
            HorseCall::Snort => 2.0 * 0.42 * len + 0.15,
            HorseCall::Blow => 0.65 * len,
        };
        body + 0.4 + 1.6 * p.room + 2.0 * BLOCK as f32 / 8000.0 + SETTLE + 0.05
    }
}

/// Output level of the horse's voice.
const HORSE_VOICE_GAIN: f32 = 0.55;

macro_rules! horse_call {
    ($ty:ident, $name:literal, $call:expr, $doc:literal) => {
        pub struct $ty {
            v: HorseVoice,
        }

        impl Generator for $ty {
            type P = HorseVoiceParams;
            const NAME: &'static str = $name;
            const CATEGORY: &'static str = "animals";
            const DOC: &'static str = $doc;
            const INPUTS: &'static [InputSpec] = VOICE_INPUTS;
            const INPUT_SMOOTH_SECS: f32 = 0.0;
            const ONE_SHOT: bool = true;
            const TRANSPOSES: bool = true;

            fn set_pitch_ratio(&mut self, ratio: f32) {
                self.v.pitch_ratio = ratio;
            }

            fn presets() -> Vec<(&'static str, HorseVoiceParams)> {
                horse_voice_presets()
            }

            fn new(sr: f32) -> Self {
                $ty { v: HorseVoice::new(sr, name_seed($name), $call) }
            }

            fn trigger(&mut self, x: &[f32], p: &HorseVoiceParams) {
                self.v.trigger(x, p);
            }

            fn is_active(&self) -> bool {
                self.v.active
            }

            fn length(p: &HorseVoiceParams) -> Option<f32> {
                Some(HorseVoice::length($call, p))
            }

            fn block(&mut self, _x: &[f32], p: &HorseVoiceParams, out: &mut [f32]) {
                self.v.render(p, out);
            }
        }
    };
}

horse_call!(HorseWhinny, "horse_whinny", HorseCall::Whinny, "A horse's whinny (neigh), transcribed: a high start falling ~10 semitones over 1.5 s with a deep 8 Hz \
    vibrato, a second pure voice at 1.3..2 kHz in its first third (horses whinny with two fundamentals), and low pulses at the end.");
horse_call!(HorseSnort, "horse_snort", HorseCall::Snort, "A horse's snort: a burst of breath through fluttering nostrils (30..40 Hz), mid-range; \
    excited, two.");
horse_call!(HorseBlow, "horse_blow", HorseCall::Blow, "A horse blowing out through its lips: a low breathy 'brrr' with the lips buzzing at about 40 Hz.");
