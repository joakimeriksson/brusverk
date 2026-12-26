//! `animal_call`: calls of real animals, sung from transcriptions of CC0 recordings.
//!
//! The hand-tuned voices of [`super::jungle_creatures`] are readable but not lifelike: a real
//! scream or roar changes its colour, roughness and pitch dozens of times a second. Here those
//! changes are measured (`tools/animals/transcribe_calls.py`: every 6 ms, the level of 30 bands,
//! the pitch, and how voiced the sound is) and performed by a synthetic voice: a band-limited
//! pulse train and noise through 30 band-pass filters. No audio is stored. Every call is sung
//! afresh: its own noise, pitch, pace, takes and gaps, so no two are alike.
//!
//! Sources (Freesound, all CC0): howlers 232748, 414248, 559490; macaw 504988; bats 404152;
//! big cats 571287 (named a jaguar's), 675428 (a panther), 69572 (a lion, for the saw's grunts:
//! no CC0 recording of a jaguar sawing exists there); boar 352698, 620080, 344972 (pigs);
//! snake 553374, 678971; alligator 527844, 437933.

mod takes;

use super::jungle_creatures::{far, instance_seed, semis, Room, SETTLE};
use crate::blocks::mix_seed;
use crate::dsp::Air;
use crate::math::{db_to_gain, limit, Rng, PI};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, ParamKind, GAIN, UNIT};
use takes::*;

static DATA: &[u8] = include_bytes!("calls.bin");
const BANDS: usize = 30;
const FRAME: usize = BANDS + 3;
const HOP: f32 = 0.006;
/// Damping of each band's two filters (as in the transcriber).
const K: f32 = 0.32;

/// A transcribed call: where its frames are, and the gain that brings it to a common level.
#[derive(Clone, Copy, Debug)]
pub struct Take {
    at: usize,
    frames: usize,
    gain: f32,
}

impl Take {
    pub const fn secs(&self) -> f32 {
        self.frames as f32 * HOP
    }

    /// Levels, pitch (Hz) and voicing at frame position `f`.
    fn frame(&self, f: f32, lv: &mut [f32; BANDS]) -> (f32, f32) {
        let i = (f as usize).min(self.frames - 1);
        let j = (i + 1).min(self.frames - 1);
        let u = (f - i as f32).clamp(0.0, 1.0);
        let a = &DATA[(self.at + i) * FRAME..][..FRAME];
        let b = &DATA[(self.at + j) * FRAME..][..FRAME];
        let level = |q: u8| if q == 0 { 0.0 } else { ((q as f32 - 255.0) * 0.35 / 20.0 * core::f32::consts::LOG2_10).exp2() };
        for k in 0..BANDS {
            lv[k] = level(a[k]) * (1.0 - u) + level(b[k]) * u;
        }
        let hz = |r: &[u8]| 20.0 * (u16::from_le_bytes([r[BANDS], r[BANDS + 1]]) as f32 / 6000.0).exp2();
        let v = |r: &[u8]| r[BANDS + 2] as f32 / 255.0;
        (hz(a) * (1.0 - u) + hz(b) * u, v(a) * (1.0 - u) + v(b) * u)
    }
}

/// The calls, in the order of `call/type`.
pub const CALLS: &[&str] = &[
    "Howler troop", "Howler barks", "Macaw", "Bats", "Big cat roar", "Big cat growl", "Big cat snarl", "Jaguar saw", "Boar grunt", "Boar roar", "Boar squeal", "Snake hiss",
    "Snake strike", "Bellow",
];

/// One take to sing: when, which, how loud, pitch ratio, speed, and seconds to stop after (0 = all).
#[derive(Clone, Copy, Debug)]
struct Cue {
    at: f32,
    take: Take,
    amp: f32,
    pitch: f32,
    speed: f32,
    stop: f32,
}

impl Cue {
    const fn new(at: f32, take: Take, amp: f32) -> Cue {
        Cue { at, take, amp, pitch: 1.0, speed: 1.0, stop: 0.0 }
    }
}

model_params! {
    /// A real animal's call, by `call/type`.
    AnimalCallParams / AnimalCallParamId {
        call: "call/type" = 0.0, ParamKind::Enum(CALLS);
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        speed: "voice/speed" = 1.0, exp(0.6, 1.6);
        roughness: "voice/roughness" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.2, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// Two state-variable band-passes in cascade, one band.
#[derive(Clone, Copy, Debug, Default)]
struct Band {
    z: [f32; 4],
    a1: f32,
    a2: f32,
    a3: f32,
    level: f32,
    step: f32,
}

impl Band {
    fn tune(&mut self, hz: f32, sr: f32) {
        let g = (PI * hz.min(0.45 * sr) / sr).tan();
        self.a1 = 1.0 / (1.0 + g * (g + K));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let mut y = x;
        for s in self.z.chunks_exact_mut(2) {
            let v3 = y - s[1];
            let v1 = self.a1 * s[0] + self.a2 * v3;
            let v2 = s[1] + self.a2 * s[0] + self.a3 * v3;
            s[0] = 2.0 * v1 - s[0];
            s[1] = 2.0 * v2 - s[1];
            y = v1 * K;
        }
        y
    }
}

/// A voice singing one take at a time.
struct Throat {
    bands: [Band; BANDS],
    cue: Cue,
    t: f32,
    ring: f32,
    phase: f32,
    noise: Noise,
    on: bool,
}

/// Seconds the filters ring on after a take.
const RING: f32 = 0.12;

impl Throat {
    fn new(seed: u32) -> Self {
        Throat { bands: [Band::default(); BANDS], cue: Cue::new(0.0, HOWLER_BARK_A, 0.0), t: 0.0, ring: 0.0, phase: 0.0, noise: Noise::new(seed), on: false }
    }

    fn start(&mut self, cue: Cue, size: f32, sr: f32) {
        if !self.on {
            self.bands = [Band::default(); BANDS];
        }
        for (k, b) in self.bands.iter_mut().enumerate() {
            // The body follows the pitch half way: a bigger animal is lower and darker.
            let hz = 45.0 * (16000.0f32 / 45.0).powf(k as f32 / (BANDS - 1) as f32) * cue.pitch.sqrt() * size;
            b.tune(hz, sr);
        }
        self.cue = cue;
        self.t = 0.0;
        self.ring = RING;
        self.on = true;
    }

    fn render(&mut self, out: &mut [f32], rough: f32, sr: f32) {
        if !self.on {
            return;
        }
        let n = out.len() as f32;
        let dt = 1.0 / sr;
        let c = self.cue;
        let secs = c.take.secs() / c.speed;
        let end = if c.stop > 0.0 { c.stop.min(secs) } else { secs };
        let mut lv = [0.0f32; BANDS];
        let next = self.t + n * dt;
        let (hz, voiced) = c.take.frame(next * c.speed / HOP, &mut lv);
        // The cut's edges: 8 ms in, 40 ms out.
        let edge = (next / 0.008).min(1.0) * ((end - next) / 0.04).clamp(0.0, 1.0);
        let edge = edge * edge * (3.0 - 2.0 * edge);
        for (b, l) in self.bands.iter_mut().zip(lv) {
            b.step = (l * edge * c.amp * c.take.gain - b.level) / n;
        }
        let f0 = (hz * c.pitch).clamp(15.0, 0.2 * sr);
        // Above about 5 kHz a throat is mostly breath, whatever the pitch below.
        let v = (voiced * (1.5 - rough)).clamp(0.0, 1.0);
        let (tone, breath) = (v.sqrt(), (1.0 - v).sqrt());
        let harmonics = 2.0 * (0.42 * sr / f0).floor() + 1.0;
        let level = (f0 / sr).sqrt();
        for o in out.iter_mut() {
            self.phase += f0 * dt;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let s = (PI * self.phase).sin();
            let pulse = if s.abs() < 1e-4 { harmonics } else { (harmonics * PI * self.phase).sin() / s } * level;
            let w = self.noise.white() * 1.732;
            let (low, high) = (pulse * tone + w * breath, pulse * tone * 0.5 + w * (1.0 - 0.25 * v).sqrt());
            let mut y = 0.0;
            for (k, b) in self.bands.iter_mut().enumerate() {
                b.level += b.step;
                y += b.tick(if k < 24 { low } else { high } * b.level);
            }
            *o += y;
        }
        self.t = next;
        if self.t >= end {
            self.ring -= n * dt;
            if self.ring <= 0.0 {
                self.on = false;
            }
        }
    }
}

const THROATS: usize = 4;
const CUES: usize = 12;
/// Output level of each call (dB), set by LUFS to the voices of `jungle_creatures`.
const LEVELS: [f32; 14] = [6.0, 7.0, 1.0, 4.0, 6.0, 8.0, 4.0, 9.0, 7.0, 7.0, 0.0, -2.0, 2.0, 10.0];

pub struct AnimalCall {
    sr: f32,
    rng: Rng,
    throats: [Throat; THROATS],
    cues: [Option<Cue>; CUES],
    clock: f32,
    size: f32,
    air: Air,
    room: Room,
    active: bool,
    pitch_ratio: f32,
}

impl AnimalCall {
    /// What to sing. `x` = excitement 0..1.
    fn plan(&mut self, call: usize, x: f32) -> ([Option<Cue>; CUES], usize) {
        let r = &mut self.rng;
        let mut q = [None; CUES];
        let mut n = 0;
        let mut add = |c: Cue| {
            if n < CUES {
                q[n] = Some(c);
                n += 1;
            }
        };
        match call {
            // A lead roars, the troop joins a moment later.
            0 => {
                let (a, b) = if r.chance(0.5) { (HOWLER_ROAR_A, HOWLER_ROAR_B) } else { (HOWLER_ROAR_B, HOWLER_ROAR_A) };
                add(Cue { stop: 0.62, ..Cue::new(0.0, HOWLER_BARK_A, 0.8) });
                add(Cue::new(0.45, a, 1.0));
                add(Cue { pitch: r.range(1.06, 1.15), ..Cue::new(r.range(0.7, 1.0), b, 0.5) });
                if x > 0.3 {
                    add(Cue { pitch: r.range(0.88, 0.95), ..Cue::new(r.range(1.0, 1.4), HOWLER_BARK_B, 0.45) });
                }
            }
            1 => {
                add(Cue::new(0.0, HOWLER_BARK_A, 0.9));
                add(Cue::new(HOWLER_BARK_A.secs() - 0.03, HOWLER_BARK_B, 1.0));
            }
            // One scream; excited, one or two more.
            2 => {
                let t = [MACAW_A, MACAW_B, MACAW_C];
                let mut k = (r.next_f32() * 2.0) as usize;
                let mut at = 0.0;
                for i in 0..1 + (x * 1.9 + 0.4 * r.next_f32()) as usize {
                    add(Cue { pitch: r.range(0.95, 1.06), ..Cue::new(at, t[k % 3], if i == 0 { 1.0 } else { r.range(0.6, 0.9) }) });
                    at += t[k % 3].secs() + r.range(0.12, 0.4);
                    k += 1;
                }
            }
            // A squabble: bursts that overlap, from bats of different sizes.
            3 => {
                let t = [BAT_A, BAT_B, BAT_C, BAT_D];
                let mut at = 0.0;
                let first = (r.next_f32() * 4.0) as usize;
                for i in 0..2 + (x * 3.0) as usize {
                    let take = t[(first + i) % 4];
                    add(Cue { pitch: r.range(0.88, 1.12), speed: r.range(0.95, 1.2), ..Cue::new(at, take, r.range(0.55, 1.0)) });
                    at += take.secs() * r.range(0.35, 0.9);
                }
            }
            4 => add(Cue::new(0.0, CAT_ROAR, 1.0)),
            5 => add(Cue { stop: 2.0 + 1.8 * x, ..Cue::new(0.0, CAT_GROWL, 1.0) }),
            6 => add(Cue::new(0.0, CAT_SNARL, 1.0)),
            // The saw: a grunt out, a hoarser, shorter one in, again and again, quickening.
            7 => {
                let mut at = 0.0;
                for i in 0..5 + (x * 5.0) as usize {
                    let out = i % 2 == 0;
                    let take = if i % 4 < 2 { CAT_GRUNT_A } else { CAT_GRUNT_B };
                    let (amp, pitch, speed) = if out { (1.0, 0.92, 2.1) } else { (0.45, 1.25, 2.9) };
                    add(Cue { pitch: pitch * r.range(0.97, 1.03), speed: speed * r.range(0.95, 1.08), ..Cue::new(at, take, amp * r.range(0.85, 1.0)) });
                    at += if out { 0.42 } else { 0.36 } * (1.0 - 0.015 * i as f32) * r.range(0.95, 1.06);
                }
            }
            8 => {
                add(Cue::new(0.0, BOAR_GRUNT, 1.0));
                let mut at = 0.85;
                for _ in 0..(x * 2.9) as usize {
                    add(Cue { pitch: r.range(0.92, 1.06), ..Cue::new(at, BOAR_BARK, r.range(0.6, 0.9)) });
                    at += r.range(0.6, 0.9);
                }
            }
            // A growl breaking out into a bark.
            9 => {
                add(Cue { speed: 1.25, ..Cue::new(0.0, BOAR_GROWL, 1.0) });
                add(Cue::new(0.12, BOAR_BARK, 0.7));
                add(Cue { pitch: 0.92, ..Cue::new(1.55, BOAR_GRUNT, 0.6) });
            }
            10 => add(Cue::new(0.0, BOAR_SQUEAL, 1.0)),
            11 => add(Cue { speed: r.range(0.9, 1.1), ..Cue::new(0.0, SNAKE_HISS, 1.0) }),
            12 => add(Cue { speed: 1.7, ..Cue::new(0.0, SNAKE_SPIT, 1.0) }),
            _ => add(Cue::new(0.0, if r.chance(0.5) { GATOR_BELLOW_A } else { GATOR_BELLOW_B }, 1.0)),
        }
        (q, n)
    }
}

impl Generator for AnimalCall {
    type P = AnimalCallParams;
    const NAME: &'static str = "animal_call";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "Calls of real animals, one-shot by `call/type`: a howler troop, a macaw's scream, squabbling bats, a big cat's roar, growl, \
        snarl and saw, a boar's grunt, roar and squeal, a snake's hiss and strike, an alligator's bellow. Sung by a synthetic voice from the pitch, \
        band levels and roughness measured in CC0 recordings; no two calls alike.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "Soft .. full voice" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 far off (duller, quieter)" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small, high-voiced animal .. 0.5 as recorded .. 1 a giant: lower, darker, slower" },
        InputSpec { name: "excitement", default: 0.4, doc: "0 a single call .. 1 more calls, more voices" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, AnimalCallParams)> {
        let d = AnimalCallParams::default();
        let room = [0.45, 0.45, 0.3, 0.3, 0.3, 0.15, 0.2, 0.35, 0.1, 0.25, 0.1, 0.15, 0.1, 0.3];
        CALLS.iter().enumerate().map(|(i, n)| (*n, AnimalCallParams { call: i as f32, room: room[i], roughness: if i == 7 { 0.95 } else { d.roughness }, ..d })).collect()
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xA41A_CA11);
        AnimalCall {
            sr,
            rng: Rng::new(mix_seed(seed)),
            throats: core::array::from_fn(|i| Throat::new(mix_seed(seed ^ (i as u32 + 7)))),
            cues: [None; CUES],
            clock: 0.0,
            size: 1.0,
            air: Air::default(),
            room: Room::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    fn trigger(&mut self, x: &[f32], p: &AnimalCallParams) {
        let (power, distance, size, excitement) = (x[0].max(0.05), x[1], x[2].clamp(0.0, 1.0), x[3].clamp(0.0, 1.0));
        if !self.active {
            self.room.clear();
            self.air.reset();
        }
        let v = p.variation.clamp(0.0, 1.0);
        let big = 2.0 * size - 1.0;
        let tune = semis(p.pitch - 5.0 * big) * self.pitch_ratio * (1.0 + 0.05 * v * self.rng.next_bipolar());
        let speed = p.speed * semis(-2.5 * big) * (1.0 + 0.06 * v * self.rng.next_bipolar());
        self.size = semis(-1.5 * big);
        let call = (p.call.round() as usize).min(CALLS.len() - 1);
        let level = db_to_gain(LEVELS[call]);
        let (mut cues, n) = self.plan(call, excitement);
        for c in cues[..n].iter_mut().flatten() {
            c.at /= speed;
            c.stop /= speed;
            c.speed *= speed;
            c.pitch *= tune;
            c.amp *= power.powf(0.8) * level;
        }
        self.cues = cues;
        self.clock = 0.0;
        far(&mut self.air, distance, self.sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &AnimalCallParams) -> Option<f32> {
        // The longest plan of each call at its slowest (a giant, varied), then the room.
        let call = [4.2, 3.95, 2.5, 5.6, 2.3, 3.85, 1.45, 4.6, 3.0, 2.4, 1.35, 3.15, 0.95, 3.15][(p.call.round() as usize).min(CALLS.len() - 1)];
        Some(call / p.speed * 1.24 + RING + 0.9 + 2.6 * p.room + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &AnimalCallParams, out: &mut [f32]) {
        out.iter_mut().for_each(|s| *s = 0.0);
        if !self.active {
            return;
        }
        let (sr, size) = (self.sr, self.size);
        for c in self.cues.iter_mut() {
            if c.is_some_and(|c| c.at <= self.clock) {
                // A free throat, or the one nearest its end.
                let k = (0..THROATS).find(|&k| !self.throats[k].on).unwrap_or_else(|| {
                    (0..THROATS).max_by(|&a, &b| self.throats[a].t.total_cmp(&self.throats[b].t)).unwrap_or(0)
                });
                self.throats[k].start(c.take().unwrap(), size, sr);
            }
        }
        self.clock += out.len() as f32 / sr;
        for t in self.throats.iter_mut() {
            t.render(out, p.roughness, sr);
        }
        for o in out.iter_mut() {
            *o = limit(self.air.tick(*o)) * p.gain;
        }
        let sounding = self.throats.iter().any(|t| t.on) || self.cues.iter().any(|c| c.is_some());
        if !self.room.process(out, sounding, 0.35 * p.room, 0.8 + 2.6 * p.room, sr) {
            self.active = false;
        }
    }
}
