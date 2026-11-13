//! Spell one-shots: a spell cast by element, healing, teleporting, enchanting.
//!
//! One engine, [`Caster`], plays them all: a timeline of events (a whoosh burst, a thump, a
//! crack, glass shards, stones, a chord of glassy partials, a glow pad, a pitch sweep) over the
//! element textures of [`super::magic::Textures`], whose strength follows an envelope. A cast
//! is a short program for it. Every trigger re-rolls timing, pitch and level.
//!
//! The parts borrow from real recordings (`target/refs/fantasy`): the fire whoosh is a gas
//! burst's band of low noise swelling in ~50 ms and dying over half a second (`fire_whoosh`:
//! energy 100 Hz - 2 kHz); the ice shatter is glass and ice shards, bright, very short and many
//! (`ice`, `glass_clink`); lightning a spark's crack and buzz (`electric`); healing and enchanting
//! chimes are wind-chime and wine-glass partials (`wind_chimes`, `magic_reference`).

use super::magic::{chime, glass, stone, Textures, ELEMENT};
use super::{blend, fold, instance_seed, pitch_ratio, nearest, Crunch, Env, Life, PieceMode, Pieces, Sine, Stage, Thump, Whoosh};
use crate::blocks::{mix_seed, Brown, BLOCK};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{GAIN, UNIT};

const POWER: InputSpec = InputSpec { name: "power", default: 0.8, doc: "0 a cantrip .. 1 a mighty spell: louder, bigger, longer" };
const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off (duller, quieter, roomier)" };

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ev {
    /// A glass piece at (hz, amp, ring).
    Glass(f32, f32, f32),
    /// A stone piece at (hz, amp).
    Stone(f32, f32),
    /// A hard crack: broadband burst (amp, length s, top Hz).
    Crack(f32, f32, f32),
    /// A low thump (amp, hz).
    Thump(f32, f32),
    /// A splash of bubbles (count, amp).
    Bubbles(f32, f32),
}

const MAX_EVENTS: usize = 48;

/// Output level per element, so every element's cast measures about -14 LUFS (momentary max)
/// at power 0.8, as loud as `shield_hit` and `impact`.
const CAST_LEVEL: [f32; 6] = [2.5, 2.6, 4.6, 2.6, 1.3, 2.8];

/// The spell engine.
pub(crate) struct Caster {
    sr: f32,
    pub rng: Rng,
    noise: Noise,
    brown: Brown,
    tex: Textures,
    tex_w: [f32; 6],
    /// Texture strength envelope: rises to `tex_peak` over `tex_rise` s, falls over `tex_fall` s.
    tex_peak: f32,
    tex_rise: f32,
    tex_fall: f32,
    hum: f32,
    events: [(f32, Ev); MAX_EVENTS],
    n_events: usize,
    whoosh: Whoosh,
    whoosh_env: Env,
    /// Whoosh band: from f0 to f1 at the end of its attack, then towards f2.
    sweep: (f32, f32, f32, f32),
    whoosh_whistle: f32,
    whoosh_pan: f32,
    boom: Env,
    boom_lp: Svf,
    crack: Crunch,
    crack_hp: Svf,
    thump: Thump,
    chord: Pieces<10>,
    shards: Pieces<12>,
    rocks: Pieces<6>,
    glow: [Sine; 3],
    glow_env: Env,
    glow_hz: f32,
    tone: Sine,
    tone_env: Env,
    tone_sweep: (f32, f32, f32),
    pub stage: Stage,
    pub life: Life,
    pitch: f32,
    /// The host's pitch ratio (applies from the next trigger).
    pub pr: f32,
    /// Output level of the program (elements and spells are levelled to each other).
    level: f32,
    min_len: f32,
    glass_modes: [PieceMode; 6],
    chime_modes: [PieceMode; 6],
    stone_modes: [PieceMode; 6],
    tex_buf: [[f32; BLOCK]; 2],
}

impl Caster {
    pub fn new(sr: f32, seed: u32) -> Self {
        Caster {
            sr,
            rng: Rng::new(mix_seed(seed ^ 0x51)),
            noise: Noise::new(mix_seed(seed ^ 0x52)),
            brown: Brown::default(),
            tex: Textures::new(seed ^ 0x53),
            tex_w: [0.0; 6],
            tex_peak: 0.0,
            tex_rise: 0.1,
            tex_fall: 0.5,
            hum: 0.0,
            events: [(0.0, Ev::Thump(0.0, 0.0)); MAX_EVENTS],
            n_events: 0,
            whoosh: Whoosh::default(),
            whoosh_env: Env::default(),
            sweep: (500.0, 1500.0, 400.0, 0.3),
            whoosh_whistle: 0.0,
            whoosh_pan: 0.0,
            boom: Env::default(),
            boom_lp: Svf::default(),
            crack: Crunch::default(),
            crack_hp: Svf::default(),
            thump: Thump::default(),
            chord: Pieces::new(),
            shards: Pieces::new(),
            rocks: Pieces::new(),
            glow: [Sine::default(); 3],
            glow_env: Env::default(),
            glow_hz: 440.0,
            tone: Sine::default(),
            tone_env: Env::default(),
            tone_sweep: (200.0, 800.0, 0.2),
            stage: Stage::new(sr),
            life: Life::default(),
            pitch: 1.0,
            pr: 1.0,
            level: 1.0,
            min_len: 0.1,
            glass_modes: glass(1.0),
            chime_modes: chime(1.0),
            stone_modes: stone(1.0),
            tex_buf: [[0.0; BLOCK]; 2],
        }
    }

    /// Start a new program: clears the timeline.
    pub fn begin(&mut self, pitch: f32, distance: f32, room: f32, rt60: f32, width: f32) {
        self.n_events = 0;
        self.tex_peak = 0.0;
        self.tex_w = [0.0; 6];
        self.hum = 0.0;
        self.pitch = pitch * self.pr;
        self.level = 1.0;
        self.min_len = 0.1;
        self.whoosh_env = Env::default();
        self.boom = Env::default();
        self.glow_env = Env::default();
        self.tone_env = Env::default();
        self.stage.set(distance, room, rt60, width, self.sr);
        self.life.start();
    }

    fn at(&mut self, t: f32, ev: Ev) {
        if self.n_events < MAX_EVENTS {
            self.events[self.n_events] = (t, ev);
            self.n_events += 1;
            self.min_len = self.min_len.max(t + 0.05);
        }
    }

    fn whoosh(&mut self, delay: f32, amp: f32, attack: f32, decay: f32, f0: f32, f1: f32, f2: f32, whistle: f32) {
        let p = self.pitch;
        self.whoosh_env.start(delay, amp, attack, 0.0, decay, self.sr);
        self.sweep = (f0 * p, f1 * p, f2 * p, attack);
        self.whoosh_whistle = whistle;
        self.whoosh_pan = 0.5 * self.rng.next_bipolar();
        self.min_len = self.min_len.max(delay + attack);
    }

    fn textures(&mut self, w: [f32; 6], peak: f32, rise: f32, fall: f32, hum: f32) {
        self.tex_w = w;
        self.tex_peak = peak;
        self.tex_rise = rise.max(0.005);
        self.tex_fall = fall.max(0.01);
        self.hum = hum;
        self.min_len = self.min_len.max(rise);
    }

    fn boom(&mut self, delay: f32, amp: f32, decay: f32, hz: f32) {
        self.boom.start(delay, amp, 0.02, 0.0, decay, self.sr);
        self.boom_lp.set(FilterMode::LowPass, hz, 0.2, self.sr);
    }

    fn glow(&mut self, delay: f32, amp: f32, attack: f32, decay: f32, hz: f32) {
        self.glow_env.start(delay, amp, attack, 0.05, decay, self.sr);
        self.glow_hz = hz * self.pitch;
        self.min_len = self.min_len.max(delay + attack);
    }

    fn tone(&mut self, delay: f32, amp: f32, attack: f32, decay: f32, from: f32, to: f32, glide: f32) {
        self.tone_env.start(delay, amp, attack, 0.0, decay, self.sr);
        self.tone_sweep = (from * self.pitch, to * self.pitch, glide);
        self.tone.phase = 0.0;
        self.min_len = self.min_len.max(delay + attack);
    }

    /// The element programs of `spell_cast`.
    pub fn cast(&mut self, element: f32, power: f32, size: f32, v: f32) {
        let a = power.clamp(0.0, 1.0) * (1.0 + 0.12 * v * self.rng.next_bipolar());
        let big = 0.7 + 0.6 * size;
        let w = blend::<6>(element);
        let jit = |r: &mut Rng| 1.0 + 0.15 * v * r.next_bipolar();
        let k = nearest(element, 6);
        self.level = CAST_LEVEL[k];
        match k {
            0 => {
                // Fire: a gas burst (a "fwoomp"), a thump of air, then roar and crackle.
                let att = 0.05 * jit(&mut self.rng);
                self.whoosh(0.0, a * 0.9, att, 0.6 * big, 150.0, 500.0 + 400.0 * a, 220.0, 0.0);
                self.boom(0.0, a * 0.5, 0.5 * big, 140.0);
                self.at(0.0, Ev::Thump(a * 0.35, 70.0));
                self.textures(w, 0.4 + 0.6 * a, 0.08, 0.9 * big, 0.0);
            }
            1 => {
                // Ice: crystals form in a quick rising run, then shatter.
                let n = 6 + (8.0 * a) as usize;
                let form = 0.22 * big * jit(&mut self.rng);
                for k in 0..n {
                    let u = k as f32 / n as f32;
                    let t = form * u.sqrt();
                    let hz = 1500.0 * (1.0 + 1.6 * u) * jit(&mut self.rng);
                    self.at(t, Ev::Glass(hz, 0.03 * a * (0.4 + 0.6 * u), 0.5));
                }
                self.at(form + 0.02, Ev::Crack(a * 0.6, 0.02, 9000.0));
                let shards = 8 + (14.0 * a) as usize;
                for _ in 0..shards {
                    let d = form + 0.02 + 0.45 * self.rng.next_f32().powi(2) * big;
                    let u = self.rng.next_f32();
                    let hz = 1100.0 + 3400.0 * self.rng.next_f32();
                    self.at(d, Ev::Glass(hz, 0.06 * a * (0.15 + u * u * u), 0.35));
                }
                self.textures(w, 0.5 + 0.5 * a, form, 0.4, 0.0);
            }
            2 => {
                // Lightning: the crack of the discharge, sparks and buzz, a boom rolling after.
                self.at(0.0, Ev::Crack(a * 1.0, 0.006, 14000.0));
                self.at(0.0, Ev::Thump(a * 0.12, 70.0));
                for _ in 0..3 {
                    let d = 0.03 + 0.3 * self.rng.next_f32() * big;
                    let r = self.rng.next_f32();
                    self.at(d, Ev::Crack(a * 0.4 * r, 0.004, 12000.0));
                }
                self.boom(0.02, a * 0.12, 0.9 * big, 160.0);
                self.textures(w, 0.8 + 0.4 * a, 0.01, 0.55 * big, 0.0);
            }
            3 => {
                // Water: a wave rushing out, a slap of a splash, bubbles.
                self.whoosh(0.0, a * 0.6, 0.12, 0.5 * big, 250.0, 900.0, 300.0, 0.0);
                self.at(0.16 * big, Ev::Crack(a * 0.35, 0.05, 3000.0));
                self.at(0.16 * big, Ev::Bubbles(10.0 + 14.0 * a, a));
                self.at(0.0, Ev::Bubbles(6.0, a * 0.6));
                self.textures(w, 0.5 + 0.5 * a, 0.15, 0.7 * big, 0.0);
            }
            4 => {
                // Earth: a rumble swells, the ground heaves with a thud, stones tumble.
                let hit = 0.22 * big * jit(&mut self.rng);
                self.boom(0.0, a * 0.35, 0.5, 120.0);
                self.at(hit, Ev::Thump(a * 0.9, 48.0));
                self.at(hit, Ev::Crack(a * 0.5, 0.06, 900.0));
                let n = 5 + (8.0 * a) as usize;
                for _ in 0..n {
                    let d = hit + 0.02 + 0.6 * self.rng.next_f32() * big;
                    let u = self.rng.next_f32();
                    let r = self.rng.next_f32();
                    self.at(d, Ev::Stone(350.0 + 1100.0 * r, 0.25 * a * (0.2 + u * u)));
                }
                self.boom(hit, a * 0.7, 1.2 * big, 150.0);
                self.textures(w, 0.5 + 0.5 * a, hit, 1.0 * big, 0.0);
            }
            _ => {
                // Arcane: a reversed swell into a bloom of glassy partials, a whoosh, sparkle.
                self.whoosh(0.0, a * 0.5, 0.18, 0.35, 1500.0, 4500.0, 2500.0, 0.6);
                let root = 523.0 * jit(&mut self.rng);
                const CHORD: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 2.5];
                for (k, r) in CHORD.iter().enumerate() {
                    let d = 0.16 + 0.025 * k as f32 * jit(&mut self.rng);
                    self.at(d, Ev::Glass(root * r, 0.05 * a * (1.0 - 0.12 * k as f32), 2.5));
                }
                self.glow(0.1, a * 0.04, 0.12, 1.4 * big, root);
                self.textures(w, 0.3 + 0.5 * a, 0.2, 0.9 * big, 0.5);
            }
        }
    }

    /// `heal`: a rising arpeggio of chimes over a warm glow, sparkle.
    pub fn heal(&mut self, power: f32, v: f32) {
        let a = power.clamp(0.0, 1.0);
        let n = 3 + (5.0 * a) as usize;
        // Major pentatonic, from E5.
        const STEPS: [f32; 8] = [1.0, 1.122, 1.26, 1.498, 1.682, 2.0, 2.245, 2.52];
        let root = 1319.0 * (1.0 + 0.02 * v * self.rng.next_bipolar());
        let gap = 0.07 + 0.03 * (1.0 - a);
        self.level = 2.0;
        for (k, step) in STEPS.iter().take(n).enumerate() {
            let t = gap * k as f32 * (1.0 + 0.1 * v * self.rng.next_bipolar());
            self.at(t, Ev::Glass(root * step, 0.04 * (0.6 + 0.4 * a), 2.0));
        }
        self.glow(0.0, 0.035 * (0.5 + 0.5 * a), 0.25, 1.4 + 1.0 * a, root * 0.5);
        self.textures([0.0, 0.0, 0.0, 0.0, 0.0, 1.0], 0.3 + 0.3 * a, 0.2 + gap * n as f32, 0.8, 0.3);
    }

    /// `teleport`: `arrive` false: sucked away (a rising swell into a pop); true: burst in.
    pub fn teleport(&mut self, power: f32, arrive: bool, v: f32) {
        let a = power.clamp(0.0, 1.0) * (1.0 + 0.1 * v * self.rng.next_bipolar());
        let len = 0.35 + 0.2 * a;
        if arrive {
            self.at(0.0, Ev::Thump(a * 0.4, 90.0));
            self.at(0.0, Ev::Crack(a * 0.4, 0.01, 8000.0));
            self.whoosh(0.0, a * 0.7, 0.02, len * 1.3, 4000.0, 3500.0, 300.0, 0.4);
            self.tone(0.0, a * 0.05, 0.01, len, 1600.0, 180.0, len * 0.4);
            self.textures([0.0, 0.0, 0.3, 0.0, 0.0, 0.7], 0.5 * a, 0.02, len, 0.0);
        } else {
            self.whoosh(0.0, a * 0.7, len, 0.06, 300.0, 3500.0, 4000.0, 0.4);
            self.tone(0.0, a * 0.05, len, 0.08, 180.0, 1600.0, len * 0.5);
            self.at(len, Ev::Thump(a * 0.4, 110.0));
            self.at(len, Ev::Crack(a * 0.35, 0.008, 9000.0));
            self.textures([0.0, 0.0, 0.3, 0.0, 0.0, 0.7], 0.5 * a, len, 0.3, 0.0);
        }
    }

    /// `enchant`: a sparkling run of glassy pings over a glow, `length` 0.4..2.4 s.
    pub fn enchant(&mut self, power: f32, length: f32, v: f32) {
        let a = power.clamp(0.0, 1.0);
        let len = 0.4 + 2.0 * length.clamp(0.0, 1.0);
        self.level = 1.6;
        let n = ((10.0 + 20.0 * a) * len) as usize;
        for k in 0..n.min(MAX_EVENTS - 2) {
            let u = k as f32 / n as f32;
            let t = len * u + 0.04 * self.rng.next_f32();
            // The run climbs through the enchantment.
            let hz = 1700.0 * (1.0 + 1.2 * u) * (1.0 + 0.25 * v * self.rng.next_bipolar());
            let e = (core::f32::consts::PI * u).sin().max(0.2);
            let r = self.rng.next_f32();
            self.at(t, Ev::Glass(hz, 0.025 * a * e * (0.5 + 0.5 * r), 1.4));
        }
        self.glow(0.0, 0.03 * a, 0.3 * len, 0.6 * len + 0.6, 880.0);
        self.whoosh(0.0, 0.25 * a, 0.4 * len, 0.6 * len, 2500.0, 6000.0, 4000.0, 0.3);
        self.textures([0.0, 0.3, 0.0, 0.0, 0.0, 0.7], 0.3 + 0.3 * a, 0.5 * len, 0.5 * len, 0.0);
    }

    pub fn render(&mut self, gain: f32, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let t = self.life.t;
        let mut k = 0;
        while k < self.n_events {
            let (at, ev) = self.events[k];
            if at <= t {
                self.fire(ev);
                self.n_events -= 1;
                self.events[k] = self.events[self.n_events];
            } else {
                k += 1;
            }
        }
        // Texture strength now.
        let c = if t < self.tex_rise { t / self.tex_rise } else { (-(t - self.tex_rise) * 6.91 / self.tex_fall).exp() } * self.tex_peak;
        let (bl, br) = self.tex_buf.split_at_mut(1);
        let (tl, tr) = (&mut bl[0][..n], &mut br[0][..n]);
        if self.tex_peak > 0.0 {
            let w = self.tex_w;
            self.tex.render(c.min(1.0), &w, self.pitch, self.hum * 0.05 * c, tl, tr, sr);
        } else {
            tl.fill(0.0);
            tr.fill(0.0);
        }
        let tex_level = c.min(1.0).powf(0.5);
        // The whoosh band moves along its sweep.
        let wt = t - self.whoosh_env.delay;
        let (f0, f1, f2, att) = self.sweep;
        let hz = if wt < att { f0 * (f1 / f0).powf((wt / att).max(0.0)) } else { f2 + (f1 - f2) * (-(wt - att) / 0.15).exp() };
        self.whoosh.set(hz, 0.4, hz * 1.4, 0.8, sr);
        self.crack_hp.set(FilterMode::HighPass, 600.0, 0.1, sr);
        let tt = (t - self.tone_env.delay).max(0.0);
        let (fa, fb, gl) = self.tone_sweep;
        let tone_hz = fb + (fa - fb) * (-tt / gl.max(0.01)).exp();
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let wn = self.noise.white();
            let dts = 1.0 / sr;
            let wh = self.whoosh.tick(wn, self.whoosh_env.tick(dts), self.whoosh_whistle);
            let boom = self.boom_lp.tick(self.brown.tick(wn) * 6.0) * self.boom.tick(dts);
            let cr = self.crack_hp.tick(self.crack.tick(self.noise.white()));
            let (cm, cs) = self.chord.tick();
            let (sm, ss) = self.shards.tick();
            let (rm, rs) = self.rocks.tick();
            let ge = self.glow_env.tick(dts);
            let glow = if ge > 0.0 {
                (self.glow[0].tick(self.glow_hz, sr) + 0.5 * self.glow[1].tick(self.glow_hz * 1.5 + 0.6, sr) + 0.35 * self.glow[2].tick(self.glow_hz * 2.0 - 0.9, sr)) * ge
            } else {
                0.0
            };
            let te = self.tone_env.tick(dts);
            let tone = if te > 0.0 { (TAU * self.tone.phase).sin() * te } else { 0.0 };
            if te > 0.0 {
                self.tone.tick(tone_hz, sr);
            }
            let m = wh + boom + cr + cm + sm + rm + glow + tone + self.thump.tick(sr) + self.tex_buf[0][i] * tex_level;
            let s = wh * self.whoosh_pan + cs + ss + rs + self.tex_buf[1][i] * tex_level + glow * 0.0;
            let (a, b) = self.stage.tick(m, s);
            *l = a * gain * self.level;
            *r = b * gain * self.level;
        }
        self.chord.end_block();
        self.shards.end_block();
        self.rocks.end_block();
        let min = self.min_len.max(self.tex_rise + 0.2);
        self.life.end_block(left, right, dt, min);
    }

    fn fire(&mut self, ev: Ev) {
        let sr = self.sr;
        let p = self.pitch;
        match ev {
            Ev::Glass(hz, amp, ring) => {
                let pan = 0.7 * self.rng.next_bipolar();
                if ring > 1.0 {
                    // Chimes: healing, arcane, enchanting.
                    let modes = self.chime_modes;
                    self.chord.spawn(0.0, hz * p, &modes, ring / 2.0, amp, pan, sr);
                } else {
                    // Shards: ice and glass.
                    let modes = self.glass_modes;
                    self.shards.spawn(0.0, hz * p, &modes, ring, amp, pan, sr);
                }
            }
            Ev::Stone(hz, amp) => {
                let modes = self.stone_modes;
                self.rocks.spawn(0.0, hz * p, &modes, 0.7, amp, 0.7 * self.rng.next_bipolar(), sr);
            }
            Ev::Crack(amp, len, top) => self.crack.hit(amp, len, top, sr),
            Ev::Thump(amp, hz) => self.thump.hit(amp, hz * p.sqrt(), hz * 0.6 * p.sqrt(), 0.25, sr),
            Ev::Bubbles(count, amp) => {
                for _ in 0..count as usize {
                    let r = 1.2 + 6.0 * self.rng.next_f32().powi(2);
                    self.tex.bubbles.spawn(crate::dsp::minnaert_hz(r) * p, 0.07 * amp * (0.3 + 0.7 * self.rng.next_f32()), 0.05, 1.0, sr);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// spell_cast
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A spell released.
    SpellCastParams / SpellCastParamId {
        pitch: "spell/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        size: "spell/size" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.25, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct SpellCast {
    c: Caster,
}

impl Generator for SpellCast {
    type P = SpellCastParams;
    const NAME: &'static str = "spell_cast";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A spell released, by element: fire bursts with a whoosh and roars on, ice crystallises in a rising run and shatters, \
        lightning cracks and sparks with a boom after, water rushes out and splashes, earth heaves with a thud and tumbling stones, arcane swells \
        into a bloom of glassy partials. trigger() per cast (after `spell_charge`, pass its charge as `power`).";
    const INPUTS: &'static [InputSpec] = &[POWER, DISTANCE, ELEMENT];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, SpellCastParams)> {
        vec![
            ("Big spell", SpellCastParams { size: 0.9, pitch: -3.0, room: 0.4, ..Default::default() }),
            ("Quick spell", SpellCastParams { size: 0.15, pitch: 3.0, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.c.pr = pitch_ratio(ratio);
    }

    fn new(sr: f32) -> Self {
        SpellCast { c: Caster::new(sr, instance_seed(0xCA57_0000)) }
    }

    fn trigger(&mut self, x: &[f32], p: &SpellCastParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[1]];
        self.c.begin((p.pitch / 12.0).exp2(), x[2], p.room, 1.5, p.width);
        self.c.cast(x[1], x[0], p.size, p.variation);
    }

    fn is_active(&self) -> bool {
        self.c.life.on
    }

    fn length(_p: &SpellCastParams) -> Option<f32> {
        Some(5.0)
    }

    fn block(&mut self, x: &[f32], p: &SpellCastParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &SpellCastParams, left: &mut [f32], right: &mut [f32]) {
        self.c.render(p.gain, left, right);
    }
}

model_params! {
    /// Healing, teleporting and enchanting.
    MagicFxParams / MagicFxParamId {
        pitch: "spell/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.3, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

fn fx_presets() -> Vec<(&'static str, MagicFxParams)> {
    vec![
        ("Low", MagicFxParams { pitch: -5.0, ..Default::default() }),
        ("High", MagicFxParams { pitch: 5.0, ..Default::default() }),
        ("Temple", MagicFxParams { room: 0.6, ..Default::default() }),
    ]
}

macro_rules! magic_fx {
    ($ty:ident, $name:literal, $doc:literal, $seed:literal, $len:literal, [$($input:expr),*], |$c:ident, $x:ident, $p:ident| $go:block) => {
        pub struct $ty {
            c: Caster,
        }

        impl Generator for $ty {
            type P = MagicFxParams;
            const NAME: &'static str = $name;
            const CATEGORY: &'static str = "fantasy";
            const DOC: &'static str = $doc;
            const INPUTS: &'static [InputSpec] = &[$($input),*];
            const INPUT_SMOOTH_SECS: f32 = 0.0;
            const ONE_SHOT: bool = true;
            const TRANSPOSES: bool = true;

            fn set_pitch_ratio(&mut self, ratio: f32) {
                self.c.pr = pitch_ratio(ratio);
            }

            fn presets() -> Vec<(&'static str, MagicFxParams)> {
                fx_presets()
            }

            fn new(sr: f32) -> Self {
                $ty { c: Caster::new(sr, instance_seed($seed)) }
            }

            fn trigger(&mut self, $x: &[f32], $p: &MagicFxParams) {
                let distance = $x[1];
                self.c.begin(($p.pitch / 12.0).exp2(), distance, $p.room, 1.6, $p.width);
                let $c = &mut self.c;
                $go
            }

            fn is_active(&self) -> bool {
                self.c.life.on
            }

            fn length(_p: &MagicFxParams) -> Option<f32> {
                Some($len)
            }

            fn block(&mut self, x: &[f32], p: &MagicFxParams, out: &mut [f32]) {
                let mut r = [0.0; BLOCK];
                let n = out.len();
                self.block_stereo(x, p, out, &mut r[..n]);
                fold(out, &r[..n]);
            }

            fn block_stereo(&mut self, _x: &[f32], p: &MagicFxParams, left: &mut [f32], right: &mut [f32]) {
                self.c.render(p.gain, left, right);
            }
        }
    };
}

magic_fx!(Heal, "heal", "Healing: a rising run of glassy chimes over a warm glow, with sparkle. More `power` (more health restored) is more notes, louder and longer. trigger() per heal.",
    0x4EA1_0000, 4.0, [POWER, DISTANCE], |c, x, p| { c.heal(x[0], p.variation); });

magic_fx!(Teleport, "teleport", "Teleport: vanishing is a rising, sucking swell that ends in a pop; arriving a pop that bursts out into a falling whoosh. trigger() per jump.",
    0x7E1E_0000, 2.6,
    [POWER, DISTANCE, InputSpec { name: "arrive", default: 0.0, doc: "0 vanishing (sucked away into a pop) .. 1 arriving (a pop bursting out)" }],
    |c, x, p| { c.teleport(x[0], x[2] > 0.5, p.variation); });

magic_fx!(Enchant, "enchant", "Enchanting an item, a blessing, a buff: a sparkling, climbing run of glassy pings over a soft glow and an airy shimmer. trigger() per enchantment.",
    0xE7C4_0000, 4.0,
    [POWER, DISTANCE, InputSpec { name: "length", default: 0.3, doc: "0 a quick twinkle (0.4 s) .. 1 a long enchantment (2.4 s)" }],
    |c, x, p| { c.enchant(x[0], x[2], p.variation); });
