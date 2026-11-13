//! The alchemist's table: a potion (glass clink, uncorking, drinking), a bubbling cauldron, a
//! book's page or a scroll.
//!
//! Measured on CC0 recordings (`target/refs/fantasy/{glass_clink,cork_pop,drink,bubbling,page,
//! scroll}`): bottles clink on `strike`'s glass modes; a cork comes out with a squeak and a
//! "pop" that is the bottle's neck ringing as a Helmholtz resonator (a few hundred Hz, gone in
//! ~40 ms, lower the emptier the bottle); a gulp is a low throat thump with a bubble's ping; a
//! boil is many small bubbles and the bigger ones bursting with a low "bloop"; a page is a soft
//! crinkle and an air swish ending in a flap.

use super::magic::glass;
use super::{bp_norm, fold, instance_seed, pitch_ratio, smoothstep, Creak, Crunch, Env, Life, PieceMode, Pieces, Stage, Thump};
use crate::blocks::{mix_seed, Brown, SlowNoise, BLOCK};
use crate::dsp::{minnaert_hz, size_scale, Bubbles};
use crate::filter::{FilterMode, Svf};
use crate::generators::platformer::Rustle;
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{GAIN, UNIT};

const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off" };

// ---------------------------------------------------------------------------------------------
// potion
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A potion bottle: clink, uncork, drink.
    PotionParams / PotionParamId {
        glass_hz: "bottle/glass_hz" = 1400.0, crate::params::exp(500.0, 4000.0);
        neck_hz: "bottle/neck_hz" = 420.0, crate::params::exp(150.0, 1500.0);
        squeak: "cork/squeak" = 1.0, GAIN;
        gulps: "drink/gulps" = 3.0, crate::params::lin(1.0, 6.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.08, UNIT;
        width: "space/width" = 0.4, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Potion {
    pr: f32,
    level: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    glass: Pieces<6>,
    modes: [PieceMode; 6],
    creak: Creak,
    squeak_t: f32,
    squeak_len: f32,
    neck: Env,
    neck_hz: f32,
    neck_ph: f32,
    click: Crunch,
    click_hp: Svf,
    gulps: [(f32, f32); 6],
    n_gulps: usize,
    thump: Thump,
    bubbles: Bubbles,
    slosh: Svf,
    slosh_env: Env,
    stage: Stage,
    life: Life,
    fill: f32,
    size: f32,
    pop_at: f32,
    popped: bool,
}

impl Generator for Potion {
    type P = PotionParams;
    const NAME: &'static str = "potion";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A potion bottle: `action` 0 clinks it (glass on glass or a table), 0.5 pulls the cork (a squeak and a ringing pop, \
        lower when emptier), 1 drinks it (a few gulps, each a throat thump and the bottle's glug). trigger() per action.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "force", default: 0.7, doc: "How vigorously: 0 gently (soft clink, slow sips) .. 1 roughly (a hard clink, big gulps)" },
        DISTANCE,
        InputSpec { name: "action", default: 0.0, doc: "0 clink (picked up, set down), 0.5 uncork, 1 drink" },
        InputSpec { name: "fill", default: 0.8, doc: "How full it is: 0 empty .. 1 full (a fuller bottle clinks higher and pops higher)" },
        InputSpec { name: "size", default: 0.4, doc: "0 a tiny vial .. 1 a big flask (lower)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, PotionParams)> {
        vec![
            ("Vial", PotionParams { glass_hz: 2600.0, neck_hz: 750.0, gulps: 1.0, ..Default::default() }),
            ("Big flask", PotionParams { glass_hz: 800.0, neck_hz: 260.0, gulps: 5.0, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
        self.bubbles.pitch = self.pr;
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x9071_0000);
        Potion {
            sr,
            pr: 1.0,
            level: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            glass: Pieces::new(),
            modes: glass(1.0),
            creak: Creak::new(seed ^ 3),
            squeak_t: 10.0,
            squeak_len: 0.0,
            neck: Env::default(),
            neck_hz: 400.0,
            neck_ph: 0.0,
            click: Crunch::default(),
            click_hp: Svf::default(),
            gulps: [(0.0, 0.0); 6],
            n_gulps: 0,
            thump: Thump::default(),
            bubbles: Bubbles::new(),
            slosh: Svf::default(),
            slosh_env: Env::default(),
            stage: Stage::new(sr),
            life: Life::default(),
            fill: 0.8,
            size: 0.4,
            pop_at: 10.0,
            popped: true,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &PotionParams) {
        let x0 = x[0];
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[2], x[3], x[4], x[1]];
        self.level = 0.3 + 0.7 * x0;
        let sr = self.sr;
        let v = p.variation;
        let (action, fill, size) = (x[0], x[1].clamp(0.0, 1.0), x[2]);
        self.fill = fill;
        self.size = size;
        let s = size_scale(size).sqrt() / self.pr;
        let jit = |r: &mut Rng| 1.0 + 0.1 * v * r.next_bipolar();
        self.n_gulps = 0;
        self.squeak_len = 0.0;
        self.popped = true;
        self.pop_at = 0.0;
        if action < 0.25 {
            // Clink: one or two touches of glass, the liquid damping it (fuller is lower and
            // shorter-ringing for a bottle tapped on its side; it is the free glass that rings).
            let hz = p.glass_hz / s * (1.0 - 0.25 * fill) * jit(&mut self.rng);
            let ring = 1.0 - 0.5 * fill;
            let modes = self.modes;
            self.glass.spawn(0.0, hz, &modes, ring, 0.05, -0.2, sr);
            if self.rng.next_f32() < 0.6 {
                let d = 0.04 + 0.08 * self.rng.next_f32();
                self.glass.spawn(d, hz * 1.07 * jit(&mut self.rng), &modes, ring, 0.02, 0.3, sr);
            }
            self.slosh_env.start(0.01, 0.02 * fill, 0.05, 0.05, 0.25, sr);
        } else if action < 0.75 {
            // Uncork: the cork squeaks as it twists out, then the neck pops.
            self.squeak_t = 0.0;
            self.squeak_len = 0.15 + 0.25 * self.rng.next_f32();
            self.pop_at = self.squeak_len;
            self.popped = false;
            // A Helmholtz resonator: lower the more air is in the bottle.
            self.neck_hz = p.neck_hz / s * (0.65 + 0.6 * fill) * jit(&mut self.rng);
        } else {
            // Drink: gulps about 0.45 s apart.
            let n = (p.gulps.round() as usize).clamp(1, 6);
            for k in 0..n {
                let t = 0.05 + k as f32 * 0.45 * jit(&mut self.rng);
                self.gulps[k] = (t, 0.7 + 0.3 * self.rng.next_f32());
            }
            self.n_gulps = n;
        }
        self.stage.set(x[3], p.room, 0.5, p.width, sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(p: &PotionParams) -> Option<f32> {
        Some(0.45 * p.gulps + 0.9)
    }

    fn block(&mut self, x: &[f32], p: &PotionParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &PotionParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = 1.0 / sr;
        let t = self.life.t;
        // Gulps that start this block.
        for k in 0..self.n_gulps {
            let (at, a) = self.gulps[k];
            if at >= 0.0 && at <= t {
                self.gulps[k].0 = -1.0;
                // The swallow: a low thump with a click; the bottle glugs as air goes in.
                self.thump.hit(0.18 * a, 330.0, 200.0, 0.12, sr);
                self.click.hit(0.05 * a, 0.015, 2500.0, sr);
                let r = 4.0 + 4.0 * (1.0 - self.fill) + 2.0 * self.size;
                self.bubbles.spawn(minnaert_hz(r), 0.2 * a, 0.08, 0.5, sr);
                self.bubbles.spawn(minnaert_hz(r * 0.75), 0.12 * a, 0.08, 0.5, sr);
                self.slosh_env.start(0.0, 0.08 * a, 0.12, 0.08, 0.3, sr);
            }
        }
        if !self.popped && t >= self.pop_at {
            self.popped = true;
            self.neck.start(0.0, 0.45, 0.001, 0.0, 0.08, sr);
            self.neck_ph = 0.0;
            self.click.hit(0.25, 0.006, 6000.0, sr);
        }
        self.creak.tune(420.0 / size_scale(self.size).sqrt(), 0.02, sr);
        self.click_hp.set(FilterMode::HighPass, 800.0, 0.1, sr);
        self.slosh.set(FilterMode::BandPass, 450.0, 0.4, sr);
        let ks = bp_norm(0.4);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let w = self.noise.white();
            let mut m = 0.0;
            if self.squeak_t < self.squeak_len {
                let u = self.squeak_t / self.squeak_len;
                self.squeak_t += dt;
                m += self.creak.tick(140.0 + 200.0 * u, 0.05 * p.squeak * smoothstep(0.0, 0.2, u), 0.5, 0.05, sr);
            }
            let e = self.neck.tick(dt);
            if e > 0.0 {
                self.neck_ph = (self.neck_ph + self.neck_hz * dt).fract();
                m += (TAU * self.neck_ph).sin() * e;
            }
            m += self.click_hp.tick(self.click.tick(w)) + self.thump.tick(sr) + self.bubbles.tick();
            m += self.slosh.tick(w) * ks * self.slosh_env.tick(dt);
            let (gm, gs) = self.glass.tick();
            let (a, b) = self.stage.tick(m + gm, gs);
            *l = a * p.gain * 1.4 * self.level;
            *r = b * p.gain * 1.4 * self.level;
        }
        self.creak.end_block();
        self.glass.end_block();
        self.bubbles.end_block(1e-5);
        let last = self.gulps[..self.n_gulps].iter().fold(0.0f32, |a, g| a.max(g.0));
        self.life.end_block(left, right, n as f32 * dt, last.max(self.pop_at.min(2.0)) + 0.1);
    }
}

// ---------------------------------------------------------------------------------------------
// cauldron
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A bubbling cauldron.
    CauldronParams / CauldronParamId {
        bubbles: "boil/bubbles" = 1.0, GAIN;
        bloops: "boil/bloops" = 1.0, GAIN;
        roil: "boil/roil" = 1.0, GAIN;
        thick: "boil/thickness" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A big bubble bursting through a thick brew: a cavity tone rising as the dome thins, a pop.
#[derive(Clone, Copy, Debug, Default)]
struct Bloop {
    t: f32,
    len: f32,
    f0: f32,
    amp: f32,
    ph: f32,
    after: f32,
    pan: f32,
}

pub struct Cauldron {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    bubbles: Bubbles,
    bloops: [Bloop; 4],
    roil: [Svf; 2],
    surge: SlowNoise,
    glass: Pieces<4>,
    modes: [PieceMode; 6],
    debt: [f32; 2],
    stage: Stage,
}

impl Generator for Cauldron {
    type P = CauldronParams;
    const NAME: &'static str = "cauldron";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A bubbling cauldron or boiling pot: a swarm of small bubbles, big ones bursting with a low bloop, the roil of a full \
        boil. `magic` adds a glassy shimmer to the bursts (a witch's brew). Continuous; `heat` from a simmer to a rolling boil.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "heat", default: 0.5, doc: "0 still .. 0.3 simmering .. 1 a rolling boil" },
        InputSpec { name: "size", default: 0.6, doc: "0 a small pot .. 1 a great cauldron (bigger, lower, slower bubbles)" },
        InputSpec { name: "magic", default: 0.0, doc: "0 a plain brew .. 1 a magic one: bursts shimmer and ring" },
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, CauldronParams)> {
        vec![
            ("Thick brew", CauldronParams { thick: 0.9, bloops: 1.5, bubbles: 0.6, ..Default::default() }),
            ("Kettle", CauldronParams { thick: 0.1, bloops: 0.3, bubbles: 1.3, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xCA1D_0000);
        Cauldron {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            bubbles: Bubbles::new(),
            bloops: [Bloop::default(); 4],
            roil: [Svf::default(); 2],
            surge: SlowNoise::new(seed ^ 3),
            glass: Pieces::new(),
            modes: glass(2.0),
            debt: [0.0; 2],
            stage: Stage { far_hz: 2000.0, ..Stage::new(sr) },
        }
    }

    fn block(&mut self, x: &[f32], p: &CauldronParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &CauldronParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let (heat, size, magic) = (x[0].clamp(0.0, 1.0), x[1], x[2].clamp(0.0, 1.0));
        let big = size_scale(size).sqrt();
        // The boil surges: bubbling comes in waves.
        let surge = (1.0 + 0.5 * self.surge.advance(0.8, dt)).max(0.2);
        let h = smoothstep(0.03, 0.35, heat);
        self.debt[0] += (8.0 + 160.0 * heat * heat) * h * surge * p.bubbles * dt;
        self.debt[1] += (0.5 + 5.0 * heat) * h * surge * p.bloops * dt / big;
        while self.debt[0] >= 1.0 {
            self.debt[0] -= 1.0;
            let r = (0.6 + 3.5 * self.rng.next_f32().powi(2)) * big.sqrt();
            let a = 0.09 * (0.3 + 0.7 * self.rng.next_f32()) * (0.5 + 0.5 * heat);
            self.bubbles.spawn(minnaert_hz(r), a, 0.05, 1.0 + 2.0 * p.thick, sr);
        }
        while self.debt[1] >= 1.0 {
            self.debt[1] -= 1.0;
            if let Some(b) = self.bloops.iter_mut().find(|b| b.amp == 0.0) {
                *b = Bloop {
                    t: 0.0,
                    len: (0.05 + 0.12 * p.thick) * big * self.rng.range(0.7, 1.4),
                    f0: 140.0 / big * self.rng.range(0.7, 1.4),
                    amp: 0.07 * self.rng.range(0.4, 1.0) * (0.5 + 0.5 * heat),
                    ph: 0.0,
                    after: 1.0,
                    pan: 0.6 * self.rng.next_bipolar(),
                };
            }
        }
        self.roil[0].set(FilterMode::LowPass, 250.0 / big, 0.3, sr);
        self.roil[1].set(FilterMode::HighPass, 40.0, 0.1, sr);
        self.stage.set(x[3], p.room, 0.8, p.width, sr);
        let roil = p.roil * heat * heat * surge * 0.08;
        let fall = (-6.91 / (0.03 * sr)).exp();
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let w = self.noise.white();
            let mut m = self.bubbles.tick() + { let a = self.roil[0].tick(self.brown.tick(w) * 6.0); self.roil[1].tick(a) } * roil;
            let mut s = 0.0;
            for b in self.bloops.iter_mut().filter(|b| b.amp > 0.0) {
                let u = (b.t / b.len).min(1.0);
                let f = b.f0 * (1.0 + 2.0 * u * u);
                b.ph = (b.ph + f / sr).fract();
                let env = if b.t < b.len {
                    u * u * (3.0 - 2.0 * u)
                } else {
                    if b.after == 1.0 && magic > 0.05 {
                        // The burst rings like glass in a magic brew.
                        let hz = 1800.0 + 2500.0 * self.rng.next_f32();
                        let modes = self.modes;
                        self.glass.spawn(0.0, hz, &modes, 1.0, b.amp * 0.2 * magic, b.pan, sr);
                    }
                    b.after *= fall;
                    b.after
                };
                let y = (TAU * b.ph + 0.8 * (2.0 * TAU * b.ph).sin()).sin() * env * b.amp;
                b.t += 1.0 / sr;
                if b.after < 1e-4 {
                    b.amp = 0.0;
                }
                m += y;
                s += y * b.pan;
            }
            let (gm, gs) = self.glass.tick();
            let (a, bb) = self.stage.tick(m + gm, s + gs);
            *l = a * p.gain * 1.9;
            *r = bb * p.gain * 1.9;
        }
        self.bubbles.end_block(1e-5);
        self.glass.end_block();
    }
}

// ---------------------------------------------------------------------------------------------
// page
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A book's page turned or a scroll unrolled.
    PageParams / PageParamId {
        crinkle: "paper/crinkle" = 1.0, GAIN;
        swish: "paper/swish" = 1.0, GAIN;
        flap: "paper/flap" = 1.0, GAIN;
        stiffness: "paper/stiffness" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.08, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Page {
    pr: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    rustle: Rustle,
    swish: Svf,
    flap: Crunch,
    flap_lp: Svf,
    thump: Thump,
    stage: Stage,
    life: Life,
    dur: f32,
    scroll: bool,
    level: f32,
    flapped: bool,
    dir: f32,
}

impl Generator for Page {
    type P = PageParams;
    const NAME: &'static str = "page";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "Paper: a book's page turned (lifted with a crinkle, an air swish as it swings over, a soft flap as it lands) or a scroll \
        unrolled (a long crackling unfurl, slowing as it opens, and a tap of its rod). trigger() per page.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 a careful turn .. 1 flipped fast" },
        DISTANCE,
        InputSpec { name: "size", default: 0.5, doc: "0 a small notebook .. 1 a great tome or a long scroll" },
        InputSpec { name: "kind", default: 0.0, doc: "0 a book's page, 1 a scroll (parchment) unrolling" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, PageParams)> {
        vec![
            ("Old parchment", PageParams { stiffness: 0.85, crinkle: 1.4, ..Default::default() }),
            ("Thin pages", PageParams { stiffness: 0.15, crinkle: 0.6, flap: 0.6, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x9A6E_0000);
        Page {
            sr,
            pr: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            rustle: Rustle::new(seed ^ 3, sr),
            swish: Svf::default(),
            flap: Crunch::default(),
            flap_lp: Svf::default(),
            thump: Thump::default(),
            stage: Stage::new(sr),
            life: Life::default(),
            dur: 0.4,
            scroll: false,
            level: 0.0,
            flapped: false,
            dir: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &PageParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[1]];
        let v = p.variation;
        let (speed, size) = (x[0], x[1]);
        self.scroll = x[2] > 0.5;
        let j = 1.0 + 0.15 * v * self.rng.next_bipolar();
        self.dur = if self.scroll { (0.8 + 1.2 * size) * (1.3 - 0.6 * speed) } else { (0.25 + 0.2 * size) * (1.5 - 0.9 * speed) } * j;
        self.level = (0.2 + 0.8 * speed.powf(1.5)) * (1.0 + 0.1 * v * self.rng.next_bipolar());
        self.flapped = false;
        self.dir = if self.rng.next_f32() < 0.5 { -1.0 } else { 1.0 };
        self.rustle.tune(if self.scroll { 0.4 } else { 0.22 } * (0.8 + 0.4 * p.stiffness) * self.pr, self.sr);
        self.stage.set(x[3], p.room, 0.5, p.width, self.sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(_p: &PageParams) -> Option<f32> {
        Some(3.4)
    }

    fn block(&mut self, x: &[f32], p: &PageParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &PageParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = 1.0 / sr;
        let u = self.life.t / self.dur;
        // A page swings over: the swish peaks in the middle of the turn.
        self.swish.set(FilterMode::BandPass, self.pr * 400.0 + self.pr * 500.0 * (core::f32::consts::PI * u.clamp(0.0, 1.0)).sin(), 0.2, sr);
        self.flap_lp.set(FilterMode::LowPass, 1800.0, 0.2, sr);
        if !self.flapped && u >= 1.0 {
            self.flapped = true;
            let a = self.level * p.flap;
            if self.scroll {
                self.thump.hit(a * 0.08, 300.0, 200.0, 0.04, sr);
                self.flap.hit(a * 0.15, 0.02, 3000.0, sr);
            } else {
                self.flap.hit(a * 0.45, 0.04, 1800.0, sr);
                self.thump.hit(a * 0.05, 120.0, 80.0, 0.05, sr);
            }
        }
        let ks = bp_norm(0.2);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let t = self.life.t;
            let u = t / self.dur;
            let w = self.noise.white();
            let (crinkle, swish) = if (0.0..1.0).contains(&u) {
                if self.scroll {
                    // Unrolling: crackle, fading as it slows; little air.
                    let e = smoothstep(0.0, 0.05, u) * (1.0 - u).powf(0.7);
                    (e * (0.5 + 0.5 * self.rng.next_f32().powi(8) * 4.0), e * 0.15)
                } else {
                    // Lift (crinkle) then swing over (swish).
                    let lift = smoothstep(0.0, 0.1, u) * (1.0 - smoothstep(0.2, 0.55, u));
                    let swing = (core::f32::consts::PI * u).sin().powi(2);
                    (lift + 0.25 * swing, swing)
                }
            } else {
                (0.0, 0.0)
            };
            let c = self.rustle.tick(100.0 + 900.0 * crinkle * self.level, crinkle * self.level * p.crinkle * 0.35, sr);
            let s = self.swish.tick(w) * ks * swish * self.level * p.swish * 0.35;
            let f = self.flap_lp.tick(self.flap.tick(self.noise.white())) * 1.5 + self.thump.tick(sr);
            let m = c + s + f;
            let pan = self.dir * (2.0 * u.clamp(0.0, 1.0) - 1.0) * 0.4;
            let (a, b) = self.stage.tick(m, (c + s) * pan);
            *l = a * p.gain;
            *r = b * p.gain;
            self.life.t = t + dt;
        }
        self.life.t -= n as f32 * dt;
        self.life.end_block(left, right, n as f32 * dt, self.dur + 0.05);
    }
}
