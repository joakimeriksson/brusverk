//! Blades, staffs and shields: a swing through the air, blade on blade, a blade drawn from its
//! sheath, a wooden staff knocking, a shield taking a blow.
//!
//! * **Swing**: aerodynamic noise of a moving body. Its loudness follows the speed steeply
//!   (aeolian sound power grows as about the sixth power of speed), its band and whistle move
//!   up with speed (vortex shedding at a Strouhal number of about 0.2), and the object sweeps
//!   past the head, so the band rises and falls a little and the sound pans across. A thin
//!   blade whistles; a staff (a round rod) is a lower, rounder whoom; a cloak is fabric
//!   flapping several times through the swing, with a snap as it stops.
//! * **Blade**: the ringing modes of a steel blade (`BLADE`, measured on sword recordings, see
//!   `fantasy` refs) struck at a random point along it; force reaches higher modes; a glancing
//!   blow drags one edge along the other, so a scrape excites the modes for a while.
//! * **Draw**: the same blade excited by friction while it slides out of the scabbard, with the
//!   "shing" of the tip leaving a metal-mouthed sheath.
//! * **Staff and shield**: `strike`'s measured wood, metal and stone (the same generator),
//!   tuned large, with a body thump.

use super::{blend, bp_norm, fold, instance_seed, pitch_ratio, smoothstep, strike_params, Crunch, Life, Stage, Thump, Whoosh};
use crate::blocks::{mix_seed, BLOCK};
use crate::dsp::{size_scale, ModalBank};
use crate::filter::{FilterMode, Svf};
use crate::generators::materials::{Strike, StrikeParams};
use crate::math::{Rng, PI};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

const SPEED: InputSpec = InputSpec { name: "speed", default: 0.7, doc: "How fast it moves: 0 a lazy wave .. 1 a full-power swing (louder, higher, shorter)" };
const FORCE: InputSpec = InputSpec { name: "force", default: 0.8, doc: "How hard the blow is: 0 a tap .. 1 full force (louder, brighter)" };
const SIZE: InputSpec = InputSpec { name: "size", default: 0.5, doc: "0 small (a dagger, a wand, a buckler) .. 1 huge (a greatsword, a long pole, a tower shield): lower and longer" };
const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off (duller, quieter, roomier)" };

/// Strike `x` (0..1 along the body) on mode `k`: the mode shape of a free bar.
#[inline]
fn shape(k: usize, pos: f32) -> f32 {
    0.2 + 0.8 * (PI * (k as f32 + 1.5) * pos).sin().abs()
}

// ---------------------------------------------------------------------------------------------
// The blade's modes
// ---------------------------------------------------------------------------------------------

/// Modes of a steel blade at size 0.5: (ratio of [`BLADE_HZ`], ring time s, level dB).
/// Measured on sword clashes (`target/refs/fantasy/sword_clang`: Amaiguri 518992, spycrah 471095,
/// marchelonia 588278): the ring is bright, 84-96 % of the energy above 2.5 kHz, centroid 4.7-9
/// kHz, with strong partials at 2.26, 3.04, 4.0 and 10.2 kHz, the 4 kHz octave band loudest and
/// 8 kHz 2-3 dB under it; a loosely held blade rings about 1.2 s, a heavy blow on a held one
/// 0.1-0.15 s. Some partials come in close pairs (bending and torsion), which beat.
const BLADE: [(f32, f32, f32); 12] = [
    (0.36, 0.8, -20.0),
    (1.00, 1.2, -6.0),
    (1.03, 1.0, -10.0),
    (1.343, 1.1, -3.0),
    (1.77, 1.0, 0.0),
    (1.81, 0.9, -6.0),
    (2.30, 0.8, -4.0),
    (2.75, 0.7, -5.0),
    (3.40, 0.6, -6.0),
    (4.50, 0.5, -3.0),
    (5.30, 0.35, -9.0),
    (6.40, 0.25, -12.0),
];
const BLADE_HZ: f32 = 2260.0;

/// A steel blade's ringing modes.
#[derive(Clone, Debug)]
pub(crate) struct BladeRing {
    bank: ModalBank,
    base: [f32; 12],
}

impl BladeRing {
    pub fn new() -> Self {
        BladeRing { bank: ModalBank::new(), base: [0.0; 12] }
    }

    /// Tune for a blade of `size` (0..1), `ring` scaling ring times, detuned by `detune`; struck
    /// at `pos` with modes above `top_hz` weaker (a soft or slow contact). Returns nothing: the
    /// next `tick` input excites it.
    #[allow(clippy::too_many_arguments)]
    pub fn tune(&mut self, size: f32, ring: f32, detune: f32, pos: f32, top_hz: f32, rng: &mut Rng, variation: f32, sr: f32) {
        let s = size_scale(size);
        self.bank.set_len(BLADE.len());
        for (k, &(ratio, t60, db)) in BLADE.iter().enumerate() {
            let hz = BLADE_HZ * ratio / s * detune * (1.0 + 0.008 * variation * rng.next_bipolar());
            let t = 1.6 * t60 * ring * s.powf(0.5) * (1.0 + 0.3 * variation * rng.next_bipolar());
            self.bank.tune(k, hz, t.clamp(0.01, 6.0), sr);
            let soft = 1.0 / (1.0 + (hz / top_hz).powi(2));
            let g = crate::math::db_to_gain(db) * shape(k, pos) * soft;
            let g = if self.bank.is_tuned(k) { g } else { 0.0 };
            self.base[k] = g;
            self.bank.set_gain(k, g);
            self.bank.set_live(k, g != 0.0);
        }
    }

    /// Wake every tuned mode (after the bank retired them).
    pub fn wake(&mut self) {
        for k in 0..self.bank.len() {
            self.bank.set_live(k, self.base[k] != 0.0);
        }
    }

    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        self.bank.tick(x)
    }

    pub fn end_block(&mut self) -> f32 {
        self.bank.energy(1e-7)
    }

    pub fn clear(&mut self) {
        self.bank.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// swing
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A swing through the air. The `object` input picks staff, blade or cloak; these shape it.
    SwingParams / SwingParamId {
        air: "whoosh/level" = 1.0, GAIN;
        whistle: "whoosh/whistle" = 1.0, GAIN;
        tone: "whoosh/tone" = 0.5, UNIT;
        length: "whoosh/length" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.1, UNIT;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Swing {
    pr: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    air: [Whoosh; 3],
    snap: Crunch,
    snap_bp: Svf,
    stage: Stage,
    life: Life,
    dur: f32,
    speed: f32,
    size: f32,
    w: [f32; 3],
    dir: f32,
    flap_hz: f32,
    flap: f32,
    snapped: bool,
    level: f32,
}

impl Generator for Swing {
    type P = SwingParams;
    const NAME: &'static str = "swing";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A swing through the air: a staff's round whoom, a blade's whistling swish or a cloak's flapping whip. \
        Louder, higher and shorter with speed, lower and longer with size; it sweeps past the head and across the stereo field. trigger() per swing.";
    const INPUTS: &'static [InputSpec] = &[
        SPEED,
        DISTANCE,
        SIZE,
        InputSpec { name: "object", default: 0.5, doc: "What swings: 0 a staff or club (round, low whoom), 0.5 a blade (thin, whistling), 1 a cloak or cape (flapping cloth)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, SwingParams)> {
        vec![
            ("Whistling", SwingParams { whistle: 1.8, tone: 0.65, ..Default::default() }),
            ("Soft", SwingParams { whistle: 0.4, tone: 0.3, length: 1.3, ..Default::default() }),
            ("Hall", SwingParams { room: 0.45, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5719_0000);
        Swing {
            sr,
            pr: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            air: [Whoosh::default(); 3],
            snap: Crunch::default(),
            snap_bp: Svf::default(),
            stage: Stage::new(sr),
            life: Life::default(),
            dur: 0.3,
            speed: 0.0,
            size: 0.5,
            w: [0.0; 3],
            dir: 1.0,
            flap_hz: 12.0,
            flap: 0.0,
            snapped: false,
            level: 0.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &SwingParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[1]];
        let v = p.variation;
        let r = &mut self.rng;
        self.speed = (x[0] * (1.0 + 0.12 * v * r.next_bipolar())).clamp(0.05, 1.1);
        self.size = x[1];
        self.w = blend::<3>(x[2]);
        // Bigger things swing longer; faster swings are shorter.
        self.dur = (0.13 + 0.25 * x[1]) * (1.5 - 0.7 * x[0]) * p.length * (1.0 + 0.2 * v * r.next_bipolar());
        self.dir = if r.next_f32() < 0.5 { -1.0 } else { 1.0 };
        self.flap_hz = (7.0 + 14.0 * x[0]) * (1.0 - 0.3 * x[1]) * (1.0 + 0.15 * v * r.next_bipolar());
        self.flap = r.next_f32();
        self.snapped = false;
        // Aeolian power grows as about v^6, so amplitude as v^3; a little softer than physics
        // so a slow swing is still heard.
        self.level = self.speed.powf(2.2) * (0.6 + 0.6 * x[1]);
        self.stage.set(x[3], p.room, 0.9, p.width, self.sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(p: &SwingParams) -> Option<f32> {
        Some(0.65 * p.length + 0.6 + 1.2 * p.room)
    }

    fn block(&mut self, x: &[f32], p: &SwingParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &SwingParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = left.len();
        let u = (self.life.t + 0.5 * n as f32 * dt) / self.dur;
        // The speed through the swing: up fast, down slower, peaking at 40 %.
        let prof = |u: f32| if (0.0..1.0).contains(&u) { (PI * u.powf(0.75)).sin().powi(2) } else { 0.0 };
        let vb = prof(u) * self.speed;
        // Passing the head: up a little, then down.
        let dop = 1.0 + 0.07 * (PI * u.clamp(0.0, 1.0)).cos();
        let big = 1.0 / (0.75 + 0.5 * self.size);
        let tone = (2.0f32).powf(1.6 * (p.tone - 0.5)) * self.pr;
        let hz = |lo: f32, hi: f32| (lo + hi * vb) * big * tone * dop;
        // Staff: a round rod, low band and a hum at its shedding frequency.
        self.air[0].set(hz(160.0, 520.0), 0.3, hz(90.0, 230.0), 0.8, sr);
        // Blade: higher band and a thin whistle off the edge.
        self.air[1].set(hz(800.0, 3000.0), 0.35, hz(1000.0, 2700.0), 0.993, sr);
        // Cloak: broad cloth noise.
        self.air[2].set(hz(260.0, 700.0), 0.15, 1000.0, 0.0, sr);
        self.snap_bp.set(FilterMode::BandPass, 900.0 * big, 0.3, sr);
        let wh = p.whistle;
        let k = bp_norm(0.3);
        for (l, rr) in left.iter_mut().zip(right.iter_mut()) {
            let t = self.life.t;
            let u = t / self.dur;
            let v = prof(u);
            let lvl = self.level * v * v.sqrt() * p.air;
            let w = self.noise.white();
            let mut y = 0.0;
            if lvl > 0.0 {
                y += self.air[0].tick(w, lvl * self.w[0] * 1.6, wh * 0.9);
                y += self.air[1].tick(w, lvl * self.w[1] * 1.4, wh * 5.0);
                if self.w[2] > 0.0 {
                    // Cloth flaps a few times through the swing: each flap a swell of noise.
                    self.flap = (self.flap + self.flap_hz * dt * (0.6 + 0.8 * v)).fract();
                    let f = (PI * self.flap).sin();
                    y += self.air[2].tick(w, lvl * self.w[2] * 2.2 * (0.25 + 0.75 * f * f * f * f), 0.0);
                }
            }
            if !self.snapped && u >= 0.88 && self.w[2] > 0.0 {
                self.snapped = true;
                self.snap.hit(self.level * self.w[2] * 0.9, 0.05, 3000.0, sr);
            }
            y += self.snap_bp.tick(self.snap.tick(self.noise.white())) * k * 2.0;
            let pan = self.dir * (2.0 * u.clamp(0.0, 1.0) - 1.0) * 0.8;
            let (a, b) = self.stage.tick(y, y * pan);
            *l = a * p.gain;
            *rr = b * p.gain;
            self.life.t = t + dt;
        }
        self.life.t -= n as f32 * dt;
        self.life.end_block(left, right, n as f32 * dt, self.dur);
    }
}

// ---------------------------------------------------------------------------------------------
// blade_clang
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Blade on blade (or on armour): the strike, the ring of both blades, a scrape on a glance.
    ClangParams / ClangParamId {
        ring: "blade/ring" = 1.0, exp(0.2, 4.0);
        pitch: "blade/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        brightness: "blade/brightness" = 0.5, UNIT;
        other: "blade/other" = 0.7, GAIN;
        scrape: "scrape/level" = 1.0, GAIN;
        click: "hit/click" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct BladeClang {
    pr: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    rings: [BladeRing; 2],
    pan: [f32; 2],
    click: Crunch,
    click_hp: Svf,
    scrape_env: f32,
    scrape_k: f32,
    scrape_bp: Svf,
    scrape_hz: f32,
    scrape_glide: f32,
    pulse: [f32; 2],
    stage: Stage,
    life: Life,
}

impl Generator for BladeClang {
    type P = ClangParams;
    const NAME: &'static str = "blade_clang";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "Blade meets blade: the hard contact, then both blades ringing (inharmonic steel modes that beat), and on a glancing blow \
        the edge scraping along the other. Force brightens it, size lowers it, `glance` drags it out. trigger() per hit.";
    const INPUTS: &'static [InputSpec] = &[
        FORCE,
        DISTANCE,
        SIZE,
        InputSpec { name: "glance", default: 0.2, doc: "0 a square block (a clean clang) .. 1 a glancing blow (the edges scrape: a long shing)" },
        InputSpec { name: "target", default: 0.0, doc: "What the blade hits: 0 another blade (two rings), 1 armour or a metal boss (one duller ring, shorter)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ClangParams)> {
        vec![
            ("Ringing steel", ClangParams { ring: 2.0, other: 0.9, ..Default::default() }),
            ("Dull iron", ClangParams { ring: 0.4, brightness: 0.25, pitch: -4.0, ..Default::default() }),
            ("Great hall", ClangParams { room: 0.5, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB1AD_0000);
        BladeClang {
            sr,
            pr: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            rings: [BladeRing::new(), BladeRing::new()],
            pan: [0.0; 2],
            click: Crunch::default(),
            click_hp: Svf::default(),
            scrape_env: 0.0,
            scrape_k: 0.0,
            scrape_bp: Svf::default(),
            scrape_hz: 2000.0,
            scrape_glide: 1.0,
            pulse: [0.0; 2],
            stage: Stage::new(sr),
            life: Life::default(),
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ClangParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[4], x[1]];
        let sr = self.sr;
        let (force, size, glance, target, distance) = (x[0], x[1], x[2], x[3], x[4]);
        let v = p.variation;
        let pitch = (p.pitch / 12.0).exp2() * self.pr;
        // A harder hit is a shorter contact: it reaches the high modes.
        let top = 1500.0 * (4.0 * force + 4.0 * p.brightness).exp2() * 0.25;
        // The striking blade rings freely; armour is damped by what is under it.
        let ring = p.ring;
        let pos = self.rng.range(0.05, 0.5);
        self.rings[0].tune(size, ring, pitch, pos, top, &mut self.rng, v, sr);
        // The other blade: a near twin (a different blade, a little off), or armour: lower, dull.
        let other = if target > 0.5 { 0.62 } else { 1.0 + 0.09 * self.rng.next_bipolar() };
        let pos2 = self.rng.range(0.05, 0.5);
        self.rings[1].tune((size + 0.1 * target).min(1.0), ring * (1.0 - 0.85 * target), pitch * other, pos2, top * (1.0 - 0.6 * target), &mut self.rng, v, sr);
        for r in self.rings.iter_mut() {
            r.wake();
        }
        let a = force.powf(1.3) * (1.0 + 0.15 * v * self.rng.next_bipolar());
        self.pulse = [a * 0.08 * (1.0 - 0.5 * target), a * 0.08 * p.other];
        let side = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        self.pan = [0.35 * side, -0.35 * side];
        self.click.hit(a * p.click * 0.9, 0.012 + 0.01 * (1.0 - force), 9000.0, sr);
        self.click_hp.set(FilterMode::HighPass, 1200.0, 0.1, sr);
        // A glance: the edge slides for up to 0.35 s, the contact moving along the blade.
        let len = 0.04 + 0.35 * glance * (1.0 + 0.3 * v * self.rng.next_bipolar());
        self.scrape_env = a * glance * p.scrape * 0.12;
        self.scrape_k = (-6.91 / (len * sr)).exp();
        self.scrape_hz = 1800.0 * pitch / size_scale(size);
        self.scrape_glide = (2.0f32).powf(self.rng.range(-1.0, 1.2) / (len * sr));
        self.stage.set(distance, p.room, 1.3, p.width, sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(p: &ClangParams) -> Option<f32> {
        Some(5.0 * p.ring + 0.4)
    }

    fn block(&mut self, x: &[f32], p: &ClangParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &ClangParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        self.scrape_bp.set(FilterMode::BandPass, self.scrape_hz.clamp(200.0, 0.4 * sr), 0.6, sr);
        let kb = bp_norm(0.6);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let w = self.noise.white();
            let sc = if self.scrape_env > 1e-6 {
                let s = self.scrape_bp.tick(w) * kb * self.scrape_env;
                self.scrape_env *= self.scrape_k;
                self.scrape_hz *= self.scrape_glide;
                s
            } else {
                0.0
            };
            let (e0, e1) = (self.pulse[0] + sc * 0.02, self.pulse[1] + sc * 0.02);
            self.pulse = [0.0; 2];
            let a = self.rings[0].tick(e0);
            let b = self.rings[1].tick(e1);
            let c = self.click_hp.tick(self.click.tick(self.noise.white()));
            let m = a + b + c + sc;
            let s = a * self.pan[0] + b * self.pan[1];
            let (ol, or) = self.stage.tick(m, s);
            *l = ol * p.gain * 3.2;
            *r = or * p.gain * 3.2;
        }
        self.scrape_bp.set(FilterMode::BandPass, self.scrape_hz.clamp(200.0, 0.4 * sr), 0.6, sr);
        for r in self.rings.iter_mut() {
            r.end_block();
        }
        self.life.end_block(left, right, n as f32 / sr, 0.05);
    }
}

// ---------------------------------------------------------------------------------------------
// blade_draw
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A blade drawn from (or slid into) its scabbard.
    DrawParams / DrawParamId {
        scrape: "scrape/level" = 1.0, GAIN;
        ring: "blade/ring" = 1.0, exp(0.2, 4.0);
        shing: "blade/shing" = 1.0, GAIN;
        pitch: "blade/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.1, UNIT;
        width: "space/width" = 0.4, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct BladeDraw {
    pr: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    ring: BladeRing,
    rub: [Svf; 2],
    leather: Svf,
    hilt: Crunch,
    hilt_bp: Svf,
    thump: Thump,
    stage: Stage,
    life: Life,
    dur: f32,
    level: f32,
    metal: f32,
    sheathe: bool,
    ended: bool,
    grain: f32,
    grain_env: f32,
    size: f32,
    pitch: f32,
}

impl Generator for BladeDraw {
    type P = DrawParams;
    const NAME: &'static str = "blade_draw";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A blade drawn from its scabbard: the edge rubbing along the throat, the steel singing more as it slides, and the \"shing\" of \
        the tip leaving a metal-mouthed sheath (a leather one is softer). `out` 0 plays it the other way, ending in the hilt's knock. trigger() per draw.";
    const INPUTS: &'static [InputSpec] = &[
        SPEED,
        DISTANCE,
        SIZE,
        InputSpec { name: "sheath", default: 0.7, doc: "The scabbard: 0 soft leather (a muted rub) .. 1 metal throat (bright scrape and a ringing shing)" },
        InputSpec { name: "out", default: 1.0, doc: "1 draw it out (ends ringing) .. 0 put it away (ends with the hilt's knock)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, DrawParams)> {
        vec![
            ("Ringing steel", DrawParams { ring: 2.2, shing: 1.5, ..Default::default() }),
            ("Quiet", DrawParams { scrape: 0.6, shing: 0.4, ring: 0.5, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xD7A0_0000);
        BladeDraw {
            sr,
            pr: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            ring: BladeRing::new(),
            rub: [Svf::default(); 2],
            leather: Svf::default(),
            hilt: Crunch::default(),
            hilt_bp: Svf::default(),
            thump: Thump::default(),
            stage: Stage::new(sr),
            life: Life::default(),
            dur: 0.5,
            level: 0.0,
            metal: 0.7,
            sheathe: false,
            ended: false,
            grain: 0.0,
            grain_env: 0.0,
            size: 0.5,
            pitch: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &DrawParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[4], x[1]];
        let sr = self.sr;
        let v = p.variation;
        let (speed, size) = (x[0], x[1]);
        self.metal = x[2];
        self.sheathe = x[3] < 0.5;
        self.size = size;
        self.pitch = (p.pitch / 12.0).exp2() * self.pr;
        self.dur = (0.25 + 0.4 * size) * (1.7 - 1.2 * speed) * (1.0 + 0.15 * v * self.rng.next_bipolar());
        self.level = (0.1 + 0.9 * speed.powf(1.5)) * (1.0 + 0.1 * v * self.rng.next_bipolar());
        let pos = self.rng.range(0.1, 0.45);
        self.ring.tune(size, p.ring * (0.4 + 0.6 * self.metal), self.pitch, pos, 3000.0 + 6000.0 * self.metal, &mut self.rng, v, sr);
        self.ring.clear();
        self.ring.wake();
        self.ended = false;
        self.grain = 0.0;
        self.stage.set(x[4], p.room, 1.0, p.width, sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(p: &DrawParams) -> Option<f32> {
        Some(3.2 * p.ring + 1.5)
    }

    fn block(&mut self, x: &[f32], p: &DrawParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &DrawParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = left.len();
        let u = self.life.t / self.dur;
        // The contact runs along the blade, so the rub's band glides: up as it comes out.
        let glide = if self.sheathe { 1.0 - u } else { u }.clamp(0.0, 1.0);
        let big = 1.0 / size_scale(self.size).sqrt();
        let hz = (1400.0 + 2600.0 * glide) * big * self.pitch * (0.6 + 0.4 * self.metal);
        self.rub[0].set(FilterMode::BandPass, hz, 0.35, sr);
        self.rub[1].set(FilterMode::HighPass, 500.0, 0.1, sr);
        self.leather.set(FilterMode::BandPass, 700.0 * big, 0.2, sr);
        self.hilt_bp.set(FilterMode::BandPass, 1800.0, 0.3, sr);
        let (kr, kl) = (bp_norm(0.35), bp_norm(0.2));
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let t = self.life.t;
            let u = t / self.dur;
            // Sliding: a quick start, a steady rub, louder towards the tip for a draw.
            let e = if (0.0..1.0).contains(&u) {
                // Recorded draws peak 100-180 ms in, then fall away as the tip nears the throat.
                let shape = if self.sheathe { 1.0 - 0.4 * u } else { 1.0 - 0.45 * u };
                smoothstep(0.0, 0.2, u) * shape * self.level
            } else {
                0.0
            };
            let w = self.noise.white();
            // The rub is grainy: the edge catches on the throat many times a second.
            self.grain_env *= 0.996;
            if e > 0.0 && self.rng.next_f32() < 400.0 * dt {
                self.grain_env = self.grain_env.max(self.rng.next_f32());
            }
            let grain = 0.5 + 0.8 * self.grain_env;
            let rub = { let a = self.rub[0].tick(w); self.rub[1].tick(a) } * kr * e * grain;
            let soft = self.leather.tick(w) * kl * e * grain;
            let rubbing = (rub * self.metal + soft * (1.0 - self.metal) * 0.7) * p.scrape;
            // The scrape drives the blade's modes, and they sing through it.
            let mut ex = rubbing * 0.002 * (0.3 + self.metal);
            if !self.ended && u >= 1.0 {
                self.ended = true;
                if self.sheathe {
                    // The hilt knocks home; the scabbard holds the blade still.
                    self.hilt.hit(self.level * 0.6, 0.03, 4000.0, sr);
                    self.thump.hit(self.level * 0.25, 180.0, 120.0, 0.08, sr);
                } else {
                    // The tip leaves the throat: a final flick that rings the blade.
                    self.ring.wake();
                    ex += self.level * 0.08 * p.shing * (0.3 + 0.7 * self.metal);
                }
            }
            if ex != 0.0 && e > 0.0 && self.grain == 0.0 {
                // The rub keeps the blade's modes awake (they are retired once quiet).
                self.grain = 1.0;
                self.ring.wake();
            }
            let ring = self.ring.tick(ex);
            let ring = if self.sheathe && self.ended { 0.0 } else { ring };
            let hilt = self.hilt_bp.tick(self.hilt.tick(self.noise.white())) * 2.0 + self.thump.tick(sr);
            let m = rubbing * 0.5 + ring * (0.5 + 0.5 * p.shing) + hilt;
            let s = rubbing * 0.15 * (2.0 * glide - 1.0) + ring * 0.2;
            let (a, b) = self.stage.tick(m, s);
            *l = a * p.gain * 1.5;
            *r = b * p.gain * 1.5;
            self.life.t = t + dt;
        }
        self.ring.end_block();
        self.life.t -= n as f32 * dt;
        self.life.end_block(left, right, n as f32 * dt, self.dur + 0.05);
    }
}

// ---------------------------------------------------------------------------------------------
// staff_knock and shield_block: `strike`'s measured materials
// ---------------------------------------------------------------------------------------------

/// Two `strike` voices and a thump in the shared stage: one body struck by another.
struct Knock {
    sr: f32,
    a: Strike,
    b: Strike,
    pa: StrikeParams,
    pb: StrikeParams,
    thump: Thump,
    crunch: Crunch,
    crunch_bp: Svf,
    noise: Noise,
    stage: Stage,
    life: Life,
    pan: [f32; 2],
    buf: [[f32; BLOCK]; 2],
}

impl Knock {
    fn new(sr: f32, seed: u32) -> Self {
        Knock {
            sr,
            a: Strike::new(sr),
            b: Strike::new(sr),
            pa: StrikeParams::default(),
            pb: StrikeParams::default(),
            thump: Thump::default(),
            crunch: Crunch::default(),
            crunch_bp: Svf::default(),
            noise: Noise::new(mix_seed(seed)),
            stage: Stage::new(sr),
            life: Life::default(),
            pan: [0.0; 2],
            buf: [[0.0; BLOCK]; 2],
        }
    }

    fn render(&mut self, gain: f32, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let sr = self.sr;
        if self.a.is_active() {
            self.a.block(&[], &self.pa, &mut self.buf[0][..n]);
        } else {
            self.buf[0][..n].fill(0.0);
        }
        if self.b.is_active() {
            self.b.block(&[], &self.pb, &mut self.buf[1][..n]);
        } else {
            self.buf[1][..n].fill(0.0);
        }
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let (a, b) = (self.buf[0][i], self.buf[1][i]);
            let c = self.crunch_bp.tick(self.crunch.tick(self.noise.white())) * 1.6;
            let m = a + b + self.thump.tick(sr) + c;
            let s = a * self.pan[0] + b * self.pan[1];
            let (ol, or) = self.stage.tick(m, s);
            *l = ol * gain;
            *r = or * gain;
        }
        self.life.end_block(left, right, n as f32 / sr, 0.05);
    }
}

model_params! {
    /// A wooden staff knocking on the ground or on another staff.
    StaffParams / StaffParamId {
        ring: "staff/ring" = 1.0, exp(0.25, 4.0);
        pitch: "staff/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        ground: "ground/level" = 1.0, GAIN;
        thump: "ground/thump" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.12, UNIT;
        width: "space/width" = 0.4, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct StaffKnock {
    k: Knock,
    rng: Rng,
}

impl Generator for StaffKnock {
    type P = StaffParams;
    const NAME: &'static str = "staff_knock";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A wooden staff knocked down on earth, stone or boards, or clacked against another staff (`strike`'s measured wood \
        and stone, tuned as a long pole). trigger() per knock: a wizard's staff thump, a quarterstaff parry.";
    const INPUTS: &'static [InputSpec] = &[
        FORCE,
        DISTANCE,
        SIZE,
        InputSpec { name: "surface", default: 0.5, doc: "What it hits: 0 earth (a dull thud), 0.5 a stone floor (a hard knock), 1 wood (another staff or the boards: a bright clack)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, StaffParams)> {
        vec![
            ("Wizard staff", StaffParams { ring: 1.4, thump: 1.4, room: 0.3, ..Default::default() }),
            ("Bamboo", StaffParams { ring: 0.6, pitch: 7.0, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.k.a.set_pitch_ratio(pitch_ratio(ratio));
        self.k.b.set_pitch_ratio(pitch_ratio(ratio));
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x57AF_0000);
        StaffKnock { k: Knock::new(sr, seed ^ 1), rng: Rng::new(mix_seed(seed ^ 2)) }
    }

    fn trigger(&mut self, x: &[f32], p: &StaffParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[1]];
        let (force, size, surface, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.k.sr;
        let v = p.variation;
        let w = blend::<3>(surface);
        // The staff: a long pole of wood, lower and longer than a plank. A softer floor holds
        // the contact longer (duller); earth damps it.
        let hard = 0.15 * w[0] + 0.85 * w[1] + 0.9 * w[2];
        self.k.pa = StrikeParams { pitch: p.pitch, ..strike_params(0.0, p.ring * (0.5 + 0.5 * hard), v) };
        self.k.a.trigger(&[force * (0.5 + 0.5 * hard), 0.0, 0.3 + 0.35 * size, hard], &self.k.pa);
        // What it hits: stone or another piece of wood rings too; earth only thuds.
        let other = w[1] + w[2];
        if other > 0.05 {
            let kind = if w[1] > w[2] { 3.0 } else { 0.0 };
            self.k.pb = StrikeParams { pitch: if kind == 0.0 { p.pitch + 2.0 * self.rng.next_bipolar() } else { 0.0 }, ..strike_params(kind, 1.0, v) };
            self.k.b.trigger(&[force * other * 0.8 * p.ground, 0.0, if kind == 0.0 { 0.3 + 0.35 * size } else { 0.5 }, 1.0], &self.k.pb);
        }
        let a = force * (1.0 + 0.15 * v * self.rng.next_bipolar());
        self.k.thump.hit(a * p.thump * (0.3 * w[0] + 0.06 * w[1] + 0.02 * w[2]), 110.0, 60.0, 0.1, sr);
        self.k.crunch.hit(a * w[0] * 0.25 * p.ground, 0.05, 1500.0, sr);
        self.k.crunch_bp.set(FilterMode::BandPass, 500.0, 0.2, sr);
        let side = self.rng.next_bipolar() * 0.3;
        self.k.pan = [side, -side];
        self.k.stage.set(distance, p.room, 0.8, p.width, sr);
        self.k.life.start();
    }

    fn is_active(&self) -> bool {
        self.k.life.on
    }

    fn length(p: &StaffParams) -> Option<f32> {
        Some(0.5 * p.ring + 0.8)
    }

    fn block(&mut self, x: &[f32], p: &StaffParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &StaffParams, left: &mut [f32], right: &mut [f32]) {
        self.k.render(p.gain * 2.0, left, right);
    }
}

model_params! {
    /// A shield taking a blow.
    ShieldParams / ShieldParamId {
        ring: "shield/ring" = 1.0, exp(0.25, 4.0);
        pitch: "shield/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        boom: "shield/boom" = 1.0, GAIN;
        edge: "hit/edge" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.12, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct ShieldBlock {
    k: Knock,
    rng: Rng,
}

impl Generator for ShieldBlock {
    type P = ShieldParams;
    const NAME: &'static str = "shield_block";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A shield taking a blow: a wooden shield's boom and crack, or a metal one's clang, held (and damped) by the arm. \
        `edge` adds the striking blade's own ring. trigger() per block.";
    const INPUTS: &'static [InputSpec] = &[
        FORCE,
        DISTANCE,
        InputSpec { name: "material", default: 0.0, doc: "The shield: 0 wood (planks and leather: a boom and a crack), 1 metal (a clang), between for a wooden shield with an iron rim and boss" },
        SIZE,
        InputSpec { name: "edge", default: 0.5, doc: "What hits it: 0 something blunt (a club, a fist), 1 a blade's edge (a bite and the blade's own ring)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ShieldParams)> {
        vec![
            ("Tower shield", ShieldParams { pitch: -5.0, boom: 1.5, ring: 0.7, ..Default::default() }),
            ("Buckler", ShieldParams { pitch: 7.0, boom: 0.5, ring: 1.4, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.k.a.set_pitch_ratio(pitch_ratio(ratio));
        self.k.b.set_pitch_ratio(pitch_ratio(ratio));
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5E1D_0000);
        ShieldBlock { k: Knock::new(sr, seed ^ 1), rng: Rng::new(mix_seed(seed ^ 2)) }
    }

    fn trigger(&mut self, x: &[f32], p: &ShieldParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[4], x[1]];
        let (force, material, size, edge, distance) = (x[0], x[1], x[2], x[3], x[4]);
        let sr = self.k.sr;
        let v = p.variation;
        let wood = 1.0 - material;
        let a = force * (1.0 + 0.15 * v * self.rng.next_bipolar());
        // The shield: a big plate. Wood: low planks; metal: a plate held by the arm (it rings,
        // but much shorter than a free one).
        let kind = if material < 0.5 { 0.0 } else { 1.0 };
        let ring = p.ring * if kind == 0.0 { 1.3 } else { 0.25 };
        self.k.pa = StrikeParams { pitch: p.pitch - if kind == 0.0 { 2.0 } else { 0.0 }, brightness: 0.35 + 0.3 * force, ..strike_params(kind, ring, v) };
        self.k.a.trigger(&[a, 0.0, 0.55 + 0.3 * size, 0.6 + 0.4 * edge], &self.k.pa);
        // The striking blade (or the metal rim under a wooden shield's hit): a short ring.
        let blade = edge * p.edge * (0.4 + 0.6 * material.max(0.3));
        if blade > 0.05 {
            self.k.pb = StrikeParams { pitch: 7.0 + 3.0 * self.rng.next_bipolar(), ..strike_params(1.0, 0.18, v) };
            self.k.b.trigger(&[a * blade * 0.7, 0.0, 0.35, 1.0], &self.k.pb);
        }
        // The body: a wooden shield booms like a drum; the arm takes the blow.
        let big = size_scale(size).sqrt();
        self.k.thump.hit(a * p.boom * (0.22 * wood + 0.1 * material), 140.0 / big, 80.0 / big, 0.1 + 0.06 * wood, sr);
        self.k.crunch.hit(a * (0.35 * wood + 0.1) * (0.5 + 0.5 * edge), 0.03, 4000.0, sr);
        self.k.crunch_bp.set(FilterMode::BandPass, 1200.0, 0.15, sr);
        let side = self.rng.next_bipolar() * 0.3;
        self.k.pan = [side * 0.5, -side];
        self.k.stage.set(distance, p.room, 0.9, p.width, sr);
        self.k.life.start();
    }

    fn is_active(&self) -> bool {
        self.k.life.on
    }

    fn length(p: &ShieldParams) -> Option<f32> {
        Some(3.0 * p.ring + 1.5)
    }

    fn block(&mut self, x: &[f32], p: &ShieldParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &ShieldParams, left: &mut [f32], right: &mut [f32]) {
        self.k.render(p.gain, left, right);
    }
}
