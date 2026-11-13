//! The dungeon's furniture: a treasure chest, a torch, a lever, a portcullis or gate.
//!
//! Measured on CC0 recordings (`target/refs/fantasy/{chest,latch,chain,portcullis,lever,torch}`):
//! a chest's hinge creaks in stick-slip bursts (a ladder of partials a few hundred Hz apart) and
//! the lid lands with a wooden knock; a latch is a short bright metal click with a second, softer
//! one; a heavy chain is a dense rattle of link clinks, 1-6 kHz; a gate or portcullis groans low,
//! its winch's pawl clicking a few times a second, and lands with a deep thud and an iron clang;
//! a lever ratchets and ends in a clunk.

use super::{bp_norm, fold, instance_seed, pitch_ratio, smoothstep, strike_params, Creak, Crunch, Life, PieceMode, Pieces, Stage, Thump};
use crate::blocks::{mix_seed, Brown, BLOCK};
use crate::dsp::size_scale;
use crate::filter::{FilterMode, Svf};
use crate::generators::materials::{Strike, StrikeParams};
use crate::generators::nature::{Fire, FireParams};
use crate::generators::platformer::metal_modes;
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{GAIN, UNIT};

const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off (duller, quieter, roomier)" };

/// A coin's modes (a small thick disc): ratio, ring time, level.
const COIN: [PieceMode; 4] = [(1.0, 0.35, 1.0), (1.47, 0.25, 0.6), (2.09, 0.18, 0.5), (2.68, 0.12, 0.35)];
/// A latch or pawl: a small piece of iron, short.
const LATCH: [PieceMode; 4] = [(1.0, 0.06, 1.0), (1.71, 0.05, 0.7), (2.6, 0.04, 0.5), (3.9, 0.03, 0.3)];

// ---------------------------------------------------------------------------------------------
// chest
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A treasure chest opening or slamming shut.
    ChestParams / ChestParamId {
        creak: "hinge/creak" = 1.0, GAIN;
        hinge_hz: "hinge/hz" = 170.0, crate::params::exp(60.0, 1200.0);
        latch: "latch/level" = 1.0, GAIN;
        lid: "lid/knock" = 1.0, GAIN;
        coins: "treasure/coins" = 1.0, GAIN;
        sparkle: "treasure/sparkle" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Chest {
    pr: f32,
    level: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    creak: Creak,
    lid: Strike,
    plid: StrikeParams,
    buf: [f32; BLOCK],
    thump: Thump,
    click: Crunch,
    click_hp: Svf,
    metal: Pieces<6>,
    coins: Pieces<10>,
    sparkle: Pieces<4>,
    stage: Stage,
    life: Life,
    /// Timeline: creak from `t0` for `dur`, the lid lands at `t0 + dur`.
    t0: f32,
    dur: f32,
    landed: bool,
    close: bool,
    speed: f32,
    size: f32,
    treasure: f32,
    coin_debt: f32,
    sparkled: bool,
}

impl Generator for Chest {
    type P = ChestParams;
    const NAME: &'static str = "chest";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A treasure chest: the latch clicks, the hinges creak as the lid lifts, the lid knocks back against its stop, and the \
        treasure inside shifts (coins clinking) with a glint. `open` 0 slams it shut instead. trigger() per open or close.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 eased open slowly (a long creak) .. 1 flung open (short creak, a hard knock)" },
        DISTANCE,
        InputSpec { name: "size", default: 0.5, doc: "0 a small casket .. 1 a great iron-bound chest (lower, heavier)" },
        InputSpec { name: "treasure", default: 0.7, doc: "0 empty .. 1 full of gold (coins shift and clink, a glint)" },
        InputSpec { name: "lock", default: 0.5, doc: "0 no latch .. 1 a heavy lock clicking open first" },
        InputSpec { name: "open", default: 1.0, doc: "1 open it .. 0 slam it shut" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ChestParams)> {
        vec![
            ("Old creaky", ChestParams { creak: 1.6, hinge_hz: 120.0, ..Default::default() }),
            ("Oiled", ChestParams { creak: 0.3, ..Default::default() }),
            ("Cave", ChestParams { room: 0.5, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
        self.lid.set_pitch_ratio(self.pr);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xC4E5_0000);
        Chest {
            sr,
            pr: 1.0,
            level: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            creak: Creak::new(seed ^ 3),
            lid: Strike::new(sr),
            plid: StrikeParams::default(),
            buf: [0.0; BLOCK],
            thump: Thump::default(),
            click: Crunch::default(),
            click_hp: Svf::default(),
            metal: Pieces::new(),
            coins: Pieces::new(),
            sparkle: Pieces::new(),
            stage: Stage::new(sr),
            life: Life::default(),
            t0: 0.0,
            dur: 1.0,
            landed: false,
            close: false,
            speed: 0.5,
            size: 0.5,
            treasure: 0.0,
            coin_debt: 0.0,
            sparkled: false,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ChestParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[4], x[5], x[1]];
        let sr = self.sr;
        let v = p.variation;
        let (speed, size, treasure, lock, close) = (x[0], x[1], x[2], x[3], x[4] < 0.5);
        let j = 1.0 + 0.15 * v * self.rng.next_bipolar();
        self.speed = speed;
        // A chest eased open is quieter all through.
        self.level = 0.45 + 0.55 * speed;
        self.size = size;
        self.treasure = treasure;
        self.close = close;
        self.landed = false;
        self.sparkled = false;
        self.coin_debt = 0.0;
        let big = size_scale(size).sqrt() / self.pr;
        if close {
            self.t0 = 0.0;
            self.dur = (0.12 + 0.35 * (1.0 - speed)) * big * j;
        } else {
            // The lock clicks open first.
            if lock > 0.05 {
                let a = lock * p.latch * 0.06;
                let modes = LATCH;
                self.metal.spawn(0.0, 2600.0 / big * j, &modes, 1.0, a, -0.2, sr);
                self.metal.spawn(0.035 + 0.03 * self.rng.next_f32(), 1900.0 / big * j, &modes, 1.0, a * 0.6, 0.2, sr);
                self.click.hit(lock * p.latch * 0.15, 0.008, 6000.0, sr);
            }
            self.t0 = 0.1 * lock + 0.05;
            self.dur = (0.45 + 0.6 * size) * (1.9 - 1.5 * speed) * j;
        }
        self.stage.set(x[5], p.room, 0.9, p.width, sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(_p: &ChestParams) -> Option<f32> {
        Some(3.4)
    }

    fn block(&mut self, x: &[f32], p: &ChestParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &ChestParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let t = self.life.t;
        let big = size_scale(self.size).sqrt() / self.pr;
        let u = (t - self.t0) / self.dur;
        if !self.landed && u >= 1.0 {
            self.landed = true;
            // The lid lands: back against its stop (open) or down on the box (close).
            let a = if self.close { 0.8 + 0.2 * self.speed } else { 0.25 + 0.6 * self.speed } * p.lid;
            self.plid = strike_params(0.0, 1.0, 0.5);
            self.lid.trigger(&[a, 0.0, 0.6 + 0.35 * self.size, 0.9], &self.plid);
            self.thump.hit(a * if self.close { 0.4 } else { 0.15 }, 110.0 / big, 70.0 / big, 0.12, sr);
            if self.close {
                let modes = LATCH;
                self.metal.spawn(0.02, 2300.0 / big, &modes, 1.0, 0.04 * p.latch, 0.1, sr);
                self.coin_debt += 6.0 * self.treasure * p.coins;
            }
        }
        // Coins shift as the lid moves and the chest is jolted.
        let moving = if (0.0..1.0).contains(&u) { 1.0 } else { 0.0 };
        if !self.close {
            self.coin_debt += moving * 14.0 * self.treasure * self.treasure * p.coins * dt * (1.0 - u).max(0.0);
        }
        while self.coin_debt >= 1.0 {
            self.coin_debt -= 1.0;
            let uu = self.rng.next_f32();
            let modes = COIN;
            let hz = 3200.0 + 2200.0 * self.rng.next_f32();
            self.coins.spawn(self.rng.next_f32() * 0.05, hz, &modes, 1.0, 0.035 * (0.2 + uu * uu), 0.6 * self.rng.next_bipolar(), sr);
        }
        if !self.close && !self.sparkled && u > 0.35 && self.treasure > 0.1 {
            self.sparkled = true;
            let modes = super::magic::glass(2.5);
            for k in 0..3 {
                let hz = 2637.0 * [1.0, 1.26, 1.5][k];
                self.sparkle.spawn(0.08 * k as f32, hz, &modes, 1.0, 0.012 * self.treasure * p.sparkle, 0.5 - 0.5 * k as f32, sr);
            }
        }
        if self.lid.is_active() {
            self.lid.block(&[], &self.plid, &mut self.buf[..n]);
        } else {
            self.buf[..n].fill(0.0);
        }
        self.creak.tune(p.hinge_hz / big, 0.06, sr);
        self.click_hp.set(FilterMode::HighPass, 1500.0, 0.1, sr);
        // The hinge: stick-slip at a rate that follows the lid's speed (fastest mid-swing).
        let swing = if (0.0..1.0).contains(&u) { (core::f32::consts::PI * u).sin() } else { 0.0 };
        let rate = (25.0 + 140.0 * self.speed) * (0.3 + 0.7 * swing);
        let amp = p.creak * 0.12 * smoothstep(0.0, 0.05, u.max(0.0)) * (0.4 + 0.6 * swing) * moving;
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let w = self.noise.white();
            let c = self.creak.tick(rate, amp, 0.6, 0.2, sr);
            let (mm, ms) = self.metal.tick();
            let (cm, cs) = self.coins.tick();
            let (sm, ss) = self.sparkle.tick();
            let m = c + self.buf[i] + self.thump.tick(sr) + self.click_hp.tick(self.click.tick(w)) + mm + cm + sm;
            let (a, b) = self.stage.tick(m, ms + cs + ss + c * 0.2);
            *l = a * p.gain * self.level;
            *r = b * p.gain * self.level;
        }
        self.creak.end_block();
        self.metal.end_block();
        self.coins.end_block();
        self.sparkle.end_block();
        self.life.end_block(left, right, dt, self.t0 + self.dur + 0.1);
    }
}

// ---------------------------------------------------------------------------------------------
// torch
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A burning torch.
    TorchParams / TorchParamId {
        flame: "torch/flame" = 1.0, GAIN;
        crackle: "torch/crackle" = 0.3, UNIT;
        whoosh: "swing/whoosh" = 1.0, GAIN;
        room: "space/room" = 0.1, UNIT;
        width: "space/width" = 0.3, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Torch {
    sr: f32,
    fire: Fire,
    fp: FireParams,
    buf: [f32; BLOCK],
    noise: Noise,
    brown: Brown,
    roar: [Svf; 2],
    swing: f32,
    stage: Stage,
}

impl Generator for Torch {
    type P = TorchParams;
    const NAME: &'static str = "torch";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A burning torch on a wall or in a hand: `fire`'s Torch flame (a fluttering roar with a little crackle), and when it is \
        swung through the air the flame roars and whooshes with the motion. Continuous.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "intensity", default: 0.5, doc: "0 guttering .. 1 blazing" },
        InputSpec { name: "swing", default: 0.0, doc: "How fast the torch moves: 0 still on its sconce .. 1 swung hard (the flame roars, a whoosh)" },
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.05;

    fn presets() -> Vec<(&'static str, TorchParams)> {
        vec![
            ("Sconce", TorchParams { whoosh: 0.5, room: 0.35, ..Default::default() }),
            ("Brazier", TorchParams { flame: 1.4, crackle: 0.7, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut fire = Fire::new(sr);
        let fp = FireParams { crackle_rate: 8.0, crackle_level: 0.3, roar_hz: 380.0, flutter: 0.9, roar_level: 0.7, gain: 1.25, ..Default::default() };
        // `fire` has fixed seeds: run each torch ahead by its own amount so two torches never
        // flicker in step.
        let skip = (instance_seed(0x7C4C_0000) % 64) as usize * 512;
        let mut tmp = [0.0; BLOCK];
        for _ in 0..skip / BLOCK {
            fire.block(&[0.5, 0.0], &fp, &mut tmp);
        }
        Torch { sr, fire, fp, buf: [0.0; BLOCK], noise: Noise::new(mix_seed(instance_seed(0x7C4D_0000))), brown: Brown::default(), roar: [Svf::default(); 2], swing: 0.0, stage: Stage::new(sr) }
    }

    fn block(&mut self, x: &[f32], p: &TorchParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &TorchParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let (i, sw) = (x[0].clamp(0.0, 1.0), x[1].clamp(0.0, 1.0));
        self.swing = sw;
        self.fp.crackle_level = p.crackle;
        self.fire.block(&[i, sw], &self.fp, &mut self.buf[..n]);
        // Swung, the flame tears: a low roar rising in level and pitch with the speed.
        self.roar[0].set(FilterMode::BandPass, 250.0 + 500.0 * sw, 0.3, sr);
        self.roar[1].set(FilterMode::LowPass, 900.0 + 900.0 * sw, 0.1, sr);
        let k = bp_norm(0.3);
        let lvl = sw * sw * sw.sqrt() * p.whoosh * 0.6;
        self.stage.set(x[2], p.room, 0.8, p.width, sr);
        for (j, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let w = self.noise.white();
            let roar = { let a = self.roar[0].tick(self.brown.tick(w) * 4.0 + w * 0.3); self.roar[1].tick(a) } * k * lvl;
            let m = self.buf[j] * p.flame * 0.5 + roar;
            let (a, b) = self.stage.tick(m, roar * 0.3);
            *l = a * p.gain;
            *r = b * p.gain;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// lever
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A lever pulled.
    LeverParams / LeverParamId {
        ratchet: "lever/ratchet" = 1.0, GAIN;
        clicks: "lever/clicks" = 6.0, crate::params::lin(0.0, 12.0);
        clunk: "lever/clunk" = 1.0, GAIN;
        mechanism: "lever/mechanism" = 0.5, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.25, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Lever {
    pr: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    clicks: Pieces<6>,
    creak: Creak,
    end: Strike,
    pend: StrikeParams,
    buf: [f32; BLOCK],
    thump: Thump,
    boom: Thump,
    stage: Stage,
    life: Life,
    dur: f32,
    next_click: f32,
    click_gap: f32,
    clunked: bool,
    mech_at: f32,
    mech: bool,
    x: [f32; 4],
}

impl Generator for Lever {
    type P = LeverParams;
    const NAME: &'static str = "lever";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A lever pulled: its pawl ratcheting over the teeth (or a rusty pivot squealing), a heavy clunk as it hits the end, and \
        far off, `lever/mechanism`: something in the walls answering with a low thud. trigger() per pull.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "force", default: 0.7, doc: "How hard it is pulled: 0 eased over .. 1 yanked (faster, a harder clunk)" },
        DISTANCE,
        InputSpec { name: "size", default: 0.5, doc: "0 a small switch .. 1 a great iron lever (lower, slower)" },
        InputSpec { name: "material", default: 1.0, doc: "0 a wooden lever (knocks), 1 iron (clanks)" },
        InputSpec { name: "rust", default: 0.3, doc: "0 oiled .. 1 rusty (the pivot squeals)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, LeverParams)> {
        vec![
            ("Smooth switch", LeverParams { clicks: 0.0, mechanism: 0.0, ..Default::default() }),
            ("Dungeon lever", LeverParams { clicks: 8.0, mechanism: 1.2, room: 0.5, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
        self.end.set_pitch_ratio(self.pr);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x1E7E_0000);
        Lever {
            sr,
            pr: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            clicks: Pieces::new(),
            creak: Creak::new(seed ^ 3),
            end: Strike::new(sr),
            pend: StrikeParams::default(),
            buf: [0.0; BLOCK],
            thump: Thump::default(),
            boom: Thump::default(),
            stage: Stage::new(sr),
            life: Life::default(),
            dur: 0.4,
            next_click: 0.0,
            click_gap: 0.05,
            clunked: false,
            mech_at: 1.0,
            mech: false,
            x: [0.0; 4],
        }
    }

    fn trigger(&mut self, x: &[f32], p: &LeverParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[4], x[1]];
        let v = p.variation;
        self.x = [x[0], x[1], x[2], x[3]];
        let j = 1.0 + 0.15 * v * self.rng.next_bipolar();
        self.dur = (0.25 + 0.35 * x[1]) * (1.7 - 1.2 * x[0]) * j;
        let n = p.clicks.round().max(0.0);
        self.click_gap = if n > 0.0 { self.dur / n } else { 10.0 };
        self.next_click = 0.02;
        self.clunked = false;
        self.mech = false;
        self.mech_at = self.dur + 0.25 + 0.2 * self.rng.next_f32();
        self.stage.set(x[4], p.room, 1.2, p.width, self.sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(_p: &LeverParams) -> Option<f32> {
        Some(3.1)
    }

    fn block(&mut self, x: &[f32], p: &LeverParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &LeverParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let t = self.life.t;
        let [force, size, metal, rust] = self.x;
        let big = size_scale(size).sqrt() / self.pr;
        while t >= self.next_click && self.next_click < self.dur {
            let a = p.ratchet * 0.05 * (0.5 + 0.5 * force) * (0.7 + 0.3 * self.rng.next_f32());
            let modes = if metal > 0.5 { LATCH } else { [(1.0, 0.04, 1.0), (2.3, 0.03, 0.6), (3.7, 0.02, 0.3), (5.1, 0.015, 0.2)] };
            let hz = if metal > 0.5 { 2400.0 } else { 1100.0 } / big * (1.0 + 0.08 * self.rng.next_bipolar());
            self.clicks.spawn(0.0, hz, &modes, 1.0, a, 0.2 * self.rng.next_bipolar(), sr);
            self.next_click += self.click_gap * (1.0 + 0.2 * self.rng.next_bipolar());
        }
        if !self.clunked && t >= self.dur {
            self.clunked = true;
            let a = (0.5 + 0.5 * force) * p.clunk;
            self.pend = strike_params(if metal > 0.5 { 1.0 } else { 0.0 }, if metal > 0.5 { 0.15 } else { 0.8 }, 0.5);
            self.end.trigger(&[a, 0.0, 0.5 + 0.4 * size, 1.0], &self.pend);
            self.thump.hit(a * 0.3, 120.0 / big, 70.0 / big, 0.1, sr);
        }
        if !self.mech && t >= self.mech_at && p.mechanism > 0.0 {
            self.mech = true;
            self.boom.hit(0.35 * p.mechanism, 60.0, 40.0, 0.5, sr);
        }
        if self.end.is_active() {
            self.end.block(&[], &self.pend, &mut self.buf[..n]);
        } else {
            self.buf[..n].fill(0.0);
        }
        // A rusty pivot squeals while it moves: stick-slip fast enough to sing.
        self.creak.tune(650.0 / big, 0.03, sr);
        let u = t / self.dur;
        let moving = if (0.0..1.0).contains(&u) { (core::f32::consts::PI * u).sin().sqrt() } else { 0.0 };
        let amp = rust * 0.12 * moving * (0.4 + 0.6 * force);
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let c = self.creak.tick(120.0 + 280.0 * force, amp, 0.4, 0.1, sr);
            let (cm, cs) = self.clicks.tick();
            let _ = self.noise.white();
            let mech = self.boom.tick(sr);
            let m = c + cm + self.buf[i] + self.thump.tick(sr) + mech;
            let (a, b) = self.stage.tick(m, cs + c * 0.1);
            *l = a * p.gain;
            *r = b * p.gain;
        }
        self.clicks.end_block();
        self.creak.end_block();
        self.life.end_block(left, right, dt, self.mech_at + 0.2);
    }
}

// ---------------------------------------------------------------------------------------------
// portcullis
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A portcullis, drawbridge or heavy gate.
    PortcullisParams / PortcullisParamId {
        chain: "chain/rattle" = 1.0, GAIN;
        pawl: "winch/pawl" = 1.0, GAIN;
        pawl_hz: "winch/clicks_per_s" = 7.0, crate::params::exp(1.0, 30.0);
        groan: "gate/groan" = 1.0, GAIN;
        groan_hz: "gate/groan_hz" = 95.0, crate::params::exp(30.0, 600.0);
        slam: "gate/slam" = 1.0, GAIN;
        room: "space/room" = 0.3, UNIT;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Portcullis {
    sr: f32,
    rng: Rng,
    noise: Noise,
    creak: Creak,
    links: Pieces<6>,
    pawls: Pieces<4>,
    bars: Pieces<6>,
    bar_modes: [PieceMode; 6],
    grind: Svf,
    thump: Thump,
    crunch: Crunch,
    crunch_lp: Svf,
    stage: Stage,
    s: [f32; 2],
    moving: f32,
    pawl_ph: f32,
    debt: f32,
    was_down: bool,
}

impl Portcullis {
    fn slam(&mut self, a: f32, down: bool, size: f32, p: &PortcullisParams) {
        let sr = self.sr;
        let big = size_scale(size).sqrt();
        let a = a * p.slam * 2.0;
        if down {
            // The gate drops home: a deep thud, the iron bars ringing, grit.
            self.thump.hit(a * 0.8, 70.0 / big, 38.0 / big, 0.45 * big, sr);
            self.crunch.hit(a * 0.45, 0.12, 1200.0, sr);
            let modes = self.bar_modes;
            for k in 0..4 {
                let hz = 520.0 / big * (1.0 + 0.15 * k as f32) * (1.0 + 0.05 * self.rng.next_bipolar());
                self.bars.spawn(0.004 * k as f32, hz, &modes, 2.0, a * 0.12 * (1.0 - 0.2 * k as f32), 0.6 * self.rng.next_bipolar(), sr);
            }
        } else {
            // The pawl catches at the top: a clunk.
            self.thump.hit(a * 0.3, 110.0 / big, 70.0 / big, 0.12, sr);
            let modes = LATCH;
            self.pawls.spawn(0.0, 1500.0 / big, &modes, 2.0, a * 0.1, 0.0, sr);
        }
    }
}

impl Generator for Portcullis {
    type P = PortcullisParams;
    const NAME: &'static str = "portcullis";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A portcullis, drawbridge or heavy gate on chains: while `move` is up the chains rattle, the winch's pawl clicks (raising) \
        and the timber and iron groan; when it stops it lands with a deep thud and the bars ring (lowered) or the pawl catches (raised). \
        trigger() for a slam at any time.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "move", default: 0.0, doc: "How fast it moves, 0 still .. 1 fast; stopping after a run lands it" },
        InputSpec { name: "raise", default: 1.0, doc: "1 winched up (pawl clicks), 0 let down (the chain runs free, a slam at the bottom)" },
        InputSpec { name: "size", default: 0.6, doc: "0 a small iron gate .. 1 a castle portcullis or drawbridge (lower, slower, heavier)" },
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, PortcullisParams)> {
        vec![
            ("Drawbridge", PortcullisParams { groan: 1.5, groan_hz: 70.0, pawl_hz: 4.0, chain: 1.3, ..Default::default() }),
            ("Iron gate", PortcullisParams { chain: 0.6, pawl: 0.0, groan: 1.3, groan_hz: 420.0, slam: 0.7, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x9C11_0000);
        Portcullis {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            creak: Creak::new(seed ^ 3),
            links: Pieces::new(),
            pawls: Pieces::new(),
            bars: Pieces::new(),
            bar_modes: metal_modes(),
            grind: Svf::default(),
            thump: Thump::default(),
            crunch: Crunch::default(),
            crunch_lp: Svf::default(),
            stage: Stage { far_hz: 1500.0, ..Stage::new(sr) },
            s: [0.0; 2],
            moving: 0.0,
            pawl_ph: 0.0,
            debt: 0.0,
            was_down: false,
        }
    }

    fn snap(&mut self, x: &[f32], _p: &PortcullisParams) {
        self.s = [x[0], x[1]];
    }

    fn trigger(&mut self, x: &[f32], p: &PortcullisParams) {
        self.slam(1.0, x[1] < 0.5, x[2], p);
    }

    fn block(&mut self, x: &[f32], p: &PortcullisParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &PortcullisParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let k = 1.0 - (-dt / 0.06).exp();
        let m0 = self.s[0];
        self.s[0] += (x[0].clamp(0.0, 1.0) - self.s[0]) * k;
        self.s[1] = x[1];
        let (mv, size) = (self.s[0], x[2]);
        let down = x[1] < 0.5;
        if mv > 0.08 {
            self.moving += dt;
            self.was_down = down;
        } else if self.moving > 0.0 && x[0] < 0.05 {
            if self.moving > 0.3 {
                let a = 0.6 + 0.4 * m0.clamp(0.3, 1.0);
                let d = self.was_down;
                self.slam(a, d, size, p);
            }
            self.moving = 0.0;
        }
        let big = size_scale(size).sqrt();
        let e = smoothstep(0.0, 0.15, mv);
        // Chain links clink at a rate that follows the speed; let down, the chain runs fast.
        self.debt += (40.0 + 160.0 * mv) * e * if down { 2.0 } else { 1.0 } * p.chain * dt;
        let mut spawned = 0;
        while self.debt >= 1.0 && spawned < 6 {
            self.debt -= 1.0;
            spawned += 1;
            let u = self.rng.next_f32();
            let hz = (1300.0 + 3000.0 * self.rng.next_f32()) / big.sqrt();
            let modes = LATCH;
            self.links.spawn(self.rng.next_f32() * dt, hz, &modes, 1.2, 0.04 * (0.2 + u * u), 0.7 * self.rng.next_bipolar(), sr);
        }
        self.debt = self.debt.min(6.0);
        // Winching up: the pawl clicks over the ratchet.
        if !down && e > 0.0 {
            self.pawl_ph += p.pawl_hz * mv / big * dt;
            if self.pawl_ph >= 1.0 {
                self.pawl_ph -= 1.0;
                let modes = LATCH;
                self.pawls.spawn(0.0, 1800.0 / big * (1.0 + 0.05 * self.rng.next_bipolar()), &modes, 2.0, 0.06 * p.pawl * e, 0.3, sr);
            }
        }
        self.creak.tune(p.groan_hz / big, 0.15 * big, sr);
        self.grind.set(FilterMode::BandPass, 600.0 / big, 0.2, sr);
        self.crunch_lp.set(FilterMode::LowPass, 1500.0, 0.2, sr);
        self.stage.set(x[3], p.room, 1.5, p.width, sr);
        let groan_rate = (8.0 + 40.0 * mv) / big;
        let groan_amp = p.groan * 0.15 * e;
        let kg = bp_norm(0.2);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let w = self.noise.white();
            let c = self.creak.tick(groan_rate, groan_amp, 0.7, 0.1, sr);
            let g = self.grind.tick(w) * kg * 0.03 * e;
            let (lm, ls) = self.links.tick();
            let (pm, ps) = self.pawls.tick();
            let (bm, bs) = self.bars.tick();
            let cr = self.crunch_lp.tick(self.crunch.tick(self.noise.white()));
            let m = c + g + lm + pm + bm + self.thump.tick(sr) + cr;
            let (a, b) = self.stage.tick(m, ls + ps + bs);
            *l = a * p.gain;
            *r = b * p.gain;
        }
        self.links.end_block();
        self.pawls.end_block();
        self.bars.end_block();
        self.creak.end_block();
    }
}
