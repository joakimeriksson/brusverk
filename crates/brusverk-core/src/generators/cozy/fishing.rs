//! Fishing: the cast (`fishing_cast`), the reel (`reel`), the bobber (`bobber`) and a fish
//! splashing on the line (`fish_splash`).
//!
//! Tuned on CC0 recordings in `target/refs/cozy/fishing`:
//!
//! * Cast (paulprit 529665, mwchristian95 725426): a soft swish rising from ~400 Hz, ~20 dB
//!   under the line's bright splash.
//! * Reel (paulprit 507078, esperri 118973): ratchet clicks of 2..3 ms that follow the crank,
//!   15/s slowing, 25/s starting, 35/s at full wind; gears whine near 4.4 and 7.4 kHz.
//! * Bobber (el_boss 853279): two bursts at 20 and 80 ms, then bubble tones (2..3.5 kHz, and
//!   ~600 Hz gliding up); hi% 46.
//! * Fish splash (paulprit 507093): irregular slaps 0.2..0.5 s apart over a churning bed, low and
//!   mid (centroid 500 Hz, hi% 3), not hissy.

use super::{instance_seed, shot, tail_secs, Ambience, Band, Dice, Ev, Events, Grit, Knock, Mode, Shot, Space};
use crate::blocks::{hz_coef, OnePole, SlowNoise};
use crate::dsp::{minnaert_hz, power_event, size_scale, Bubbles};
use crate::filter::{FilterMode, Svf};
use crate::model::{Generator, InputSpec};
use crate::params::{exp, lin, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// fishing_cast
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A cast: the rod's whoosh, the line running off the reel, and the lure landing out on the
    /// water.
    CastParams / CastParamId {
        whoosh_hz: "whoosh/hz" = 700.0, exp(200.0, 3000.0);
        whoosh: "whoosh/level" = 0.8, UNIT;
        line: "line/level" = 0.5, UNIT;
        plop: "plop/level" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct CastEngine {
    sr: f32,
    dice: Dice,
    whoosh: Svf,
    whoosh_len: f32,
    whoosh_hz: f32,
    line: Grit,
    line_band: Band,
    line_len: f32,
    line_rate: f32,
    bubbles: Bubbles,
    plop_at: f32,
    plop_amp: f32,
    plop_air: OnePole,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for CastEngine {
    type P = CastParams;

    fn new(sr: f32, seed: u32) -> Self {
        CastEngine {
            sr,
            dice: Dice::new(seed),
            whoosh: Svf::default(),
            whoosh_len: 0.3,
            whoosh_hz: 700.0,
            line: Grit::default(),
            line_band: Band::default(),
            line_len: 0.0,
            line_rate: 0.0,
            bubbles: Bubbles::new(),
            plop_at: 0.0,
            plop_amp: 0.0,
            plop_air: OnePole::default(),
            t: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &CastParams) {
        let (power, distance) = (x[0], x[1]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.space.clear();
            self.bubbles.clear();
        }
        let d = &mut self.dice;
        self.whoosh_len = d.range(0.22, 0.32) * (1.2 - 0.3 * power);
        self.whoosh_hz = p.whoosh_hz * self.pitch_ratio * (0.7 + 0.6 * power) * d.vary(0.15, v);
        self.line_len = (0.4 + 1.0 * power) * d.vary(0.15, v);
        self.line_rate = 900.0 * (0.5 + 0.5 * power);
        self.line.set(0.4, self.sr);
        self.line_band.set(1500.0 * self.pitch_ratio, 6500.0 * self.pitch_ratio, self.sr);
        // The lure lands far out: a small plop heard across the water.
        self.plop_at = self.whoosh_len * 0.5 + self.line_len * 0.9;
        self.plop_amp = p.plop * 0.08 * (0.5 + 0.5 * power);
        self.level = (0.25 + 0.75 * power) * d.vary(0.1, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &CastParams) -> f32 {
        0.32 * 1.2 + 1.4 * 1.15 + 0.5 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &CastParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let t0 = self.t;
        // The rod tip sweeps past: the whoosh's band rises and falls.
        let wu = (t0 / self.whoosh_len).clamp(0.0, 1.0);
        let wenv = (core::f32::consts::PI * wu).sin().powi(2);
        self.whoosh.set(FilterMode::BandPass, self.whoosh_hz * (0.6 + 0.8 * wenv), 0.45, sr);
        if self.plop_amp > 0.0 && t0 >= self.plop_at {
            let r = &mut self.dice.rng;
            self.bubbles.spawn(minnaert_hz(r.range(2.5, 4.0)) * self.pitch_ratio, self.plop_amp, 0.2, 1.0, sr);
            self.bubbles.spawn(minnaert_hz(r.range(1.0, 1.8)) * self.pitch_ratio, self.plop_amp * 0.4, 0.1, 1.0, sr);
            self.plop_amp = 0.0;
        }
        let pc = hz_coef(2500.0, sr);
        for o in out.iter_mut() {
            let t = self.t;
            self.t += dt;
            let w = self.dice.white();
            let u = t / self.whoosh_len;
            let we = if u < 1.0 { (core::f32::consts::PI * u).sin().powi(2) } else { 0.0 };
            let whoosh = self.whoosh.tick(w) * we * 0.5 * p.whoosh;
            // Line running off the spool: fast fine ticks that slow down.
            let lu = (t - self.whoosh_len * 0.5) / self.line_len;
            let imp = if (0.0..1.0).contains(&lu) {
                let e = (lu / 0.05).min(1.0) * (1.0 - lu).powi(2);
                power_event(&mut self.dice.rng, self.line_rate * (1.0 - 0.6 * lu) / sr, 1.5).unwrap_or(0.0) * e
            } else {
                0.0
            };
            let line = self.line_band.tick(self.line.tick(imp, w)) * 0.6 * p.line;
            let plop = self.plop_air.lp(self.bubbles.tick(), pc);
            *o = (whoosh + line + plop) * self.level * 3.0 * p.gain;
        }
        self.bubbles.end_block(1e-5);
        let busy = self.t < self.plop_at + 0.05 || self.bubbles.active() > 0 || self.line.level() > 1e-5;
        self.active = self.space.process(out, busy, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    FishingCast,
    CastEngine,
    "fishing_cast",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.8, doc: "A flick .. a long cast: a faster whoosh, more line run off, the lure lands further out" },
        InputSpec { name: "distance", default: 0.0, doc: "0 the angler is right here .. 1 across the lake" },
    ],
    {
        let d = CastParams::default();
        vec![("Spinning rod", d), ("Fly rod", CastParams { whoosh_hz: 450.0, line: 0.15, plop: 0.2, ..d }), ("Cane pole", CastParams { whoosh_hz: 1100.0, line: 0.0, ..d })]
    },
    "A cast: the rod's whoosh as the tip sweeps past, the line running off the reel in fine fast ticks that slow down, and the lure \
     landing out on the water."
);

// ---------------------------------------------------------------------------------------------
// reel
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A fishing reel: cranking in (the gears' clicks), and the drag ratcheting when a fish pulls
    /// line out.
    ReelParams / ReelParamId {
        clicks: "crank/clicks_per_turn" = 16.0, lin(2.0, 32.0);
        turns: "crank/turns_per_second" = 2.0, lin(0.5, 5.0);
        click_hz: "click/hz" = 3600.0, exp(1200.0, 8000.0);
        gears: "gears/level" = 0.5, UNIT;
        drag: "drag/level" = 0.8, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const CLICK: [Mode; 3] = [(1.0, 0.0, 0.02), (1.6, -3.0, 0.015), (2.5, -6.0, 0.01)];

pub struct Reel {
    sr: f32,
    dice: Dice,
    crank: f32,
    ratchet: f32,
    click: Knock,
    pawl: Knock,
    whir: Band,
    whir_mod: f32,
    line: Band,
    tuned: f32,
    space: Ambience,
}

impl Generator for Reel {
    type P = ReelParams;
    const NAME: &'static str = "reel";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A fishing reel: cranking in (clicks at the crank's rate, the gears' whir) and, when a fish takes line, the drag's \
        fast ratchet screaming. `speed` 0 and `drag` 0 is silent.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 not reeling .. 1 cranking fast" },
        InputSpec { name: "drag", default: 0.0, doc: "0 no line going out .. 1 a big fish running: the drag ratchets faster and louder" },
        InputSpec { name: "distance", default: 0.0, doc: "0 in your hands .. 1 another angler down the bank" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.08;

    fn presets() -> Vec<(&'static str, ReelParams)> {
        let d = ReelParams::default();
        vec![
            ("Spinning reel", d),
            ("Baitcaster", ReelParams { clicks: 4.0, click_hz: 2600.0, gears: 0.7, ..d }),
            ("Fly reel", ReelParams { clicks: 16.0, click_hz: 2200.0, gears: 0.1, drag: 1.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        Reel {
            sr,
            dice: Dice::new(instance_seed(0x2EE1)),
            crank: 0.0,
            ratchet: 0.0,
            click: Knock::new(sr),
            pawl: Knock::new(sr),
            whir: Band::default(),
            whir_mod: 0.0,
            line: Band::default(),
            tuned: 0.0,
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &ReelParams, out: &mut [f32]) {
        let (speed, drag, distance) = (x[0], x[1], x[2]);
        let sr = self.sr;
        let dt = 1.0 / sr;
        if self.tuned != p.click_hz {
            self.click.tune(&CLICK, p.click_hz, 1.0, 0.3);
            self.pawl.tune(&CLICK, p.click_hz * 0.8, 0.7, 0.4);
            self.tuned = p.click_hz;
        }
        let crank_hz = p.turns * speed;
        let click_rate = crank_hz * p.clicks;
        // The drag lets line out: its pawl clicks hundreds of times a second.
        let drag_rate = 40.0 + 260.0 * drag;
        let gear_hz = crank_hz * 13.0;
        // Recorded: the gears whine near 4.4 and 7.4 kHz.
        self.whir.set(3000.0, 8000.0, sr);
        self.line.set(2500.0, 8000.0, sr);
        let on = (speed * 8.0).min(1.0);
        for o in out.iter_mut() {
            let mut y = 0.0;
            if click_rate > 0.0 {
                self.crank += click_rate * dt;
                if self.crank >= 1.0 {
                    self.crank -= 1.0;
                    let a = self.dice.range(0.6, 1.0) * 0.5;
                    self.click.hit(0.0, 0.04e-3, a);
                }
            }
            if drag > 0.01 {
                self.ratchet += drag_rate * (1.0 + 0.1 * self.dice.rng.next_bipolar()) * dt;
                if self.ratchet >= 1.0 {
                    self.ratchet -= 1.0;
                    self.pawl.hit(0.0, 0.03e-3, self.dice.range(0.7, 1.0) * 0.4 * p.drag * drag.sqrt());
                }
            }
            self.whir_mod = (self.whir_mod + gear_hz * dt).fract();
            let w = self.dice.white();
            let whir = self.whir.tick(w) * on * (0.6 + 0.4 * (core::f32::consts::TAU * self.whir_mod).sin()) * 0.03 * p.gears;
            let line = self.line.tick(w) * drag * 0.01;
            y += self.click.tick() * 1.0 + self.pawl.tick() * 0.8 + whir + line;
            *o = y * p.gain;
        }
        self.click.end_block();
        self.pawl.end_block();
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// bobber
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A float on the water: it lands with a plop, and when a fish bites it twitches and is
    /// pulled under.
    BobberParams / BobberParamId {
        bubble_mm: "plop/bubble_mm" = 3.0, exp(1.0, 10.0);
        slap: "plop/slap" = 0.4, UNIT;
        drops: "plop/drops" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct BobberEngine {
    sr: f32,
    dice: Dice,
    bubbles: Bubbles,
    slap: Grit,
    slap_band: Band,
    events: Events,
    mm: f32,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl BobberEngine {
    /// A small entry: a slap and the cavity's bubble, then a few droplets.
    fn plop(&mut self, amp: f32, mm: f32, drops: f32, at: f32) {
        let d = &mut self.dice;
        self.events.push(Ev { at, amp, kind: 0, x: mm });
        let n = (drops * 6.0 * amp.sqrt()) as usize;
        for _ in 0..n {
            self.events.push(Ev { at: at + d.range(0.06, 0.28), amp: amp * d.range(0.05, 0.25), kind: 1, x: d.range(0.4, 1.0) });
        }
    }
}

impl Shot for BobberEngine {
    type P = BobberParams;

    fn new(sr: f32, seed: u32) -> Self {
        BobberEngine {
            sr,
            dice: Dice::new(seed),
            bubbles: Bubbles::new(),
            slap: Grit::default(),
            slap_band: Band::default(),
            events: Events::default(),
            mm: 3.0,
            t: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &BobberParams) {
        let (power, distance, size, bite) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.bubbles.clear();
            self.space.clear();
        }
        self.events.clear();
        self.mm = p.bubble_mm * size_scale(size).sqrt();
        let mm = self.mm * self.dice.vary(0.2, v);
        let a = 0.3 + 0.7 * power;
        if bite < 0.5 {
            self.plop(a, mm, p.drops, 0.0);
        } else {
            // Nibbles: small twitches, then the float is pulled under with a gulp.
            let nibbles = 1 + (bite * 3.0) as usize + (self.dice.rng.next_u32() % 2) as usize;
            let mut t = 0.0;
            for _ in 0..nibbles {
                let na = a * self.dice.range(0.15, 0.35);
                self.plop(na, mm * 0.6, 0.0, t);
                t += self.dice.range(0.12, 0.35);
            }
            self.events.push(Ev { at: t + 0.1, amp: a * 0.8, kind: 2, x: mm * 1.6 });
        }
        self.slap.set(2.0, self.sr);
        self.slap_band.set(400.0, 3500.0, self.sr);
        self.level = d_level(&mut self.dice, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &BobberParams) -> f32 {
        5.0 * 0.35 + 0.1 + 0.3 + 0.4 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &BobberParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let until = self.t + out.len() as f32 * dt;
        let pr = self.pitch_ratio;
        while let Some(e) = self.events.pop_due(until) {
            let r = &mut self.dice.rng;
            match e.kind {
                0 => {
                    self.bubbles.spawn(minnaert_hz(e.x) * pr, 0.25 * e.amp, 0.25, 1.0, sr);
                    self.slap.tick(e.amp * p.slap, 0.0);
                }
                1 => self.bubbles.spawn(minnaert_hz(e.x) * pr, e.amp * 0.5, 0.1, 1.2, sr),
                _ => {
                    // Pulled under: a deep gulp and a second, smaller one.
                    self.bubbles.spawn(minnaert_hz(e.x) * pr, 0.3 * e.amp, 0.5, 0.8, sr);
                    self.bubbles.spawn(minnaert_hz(e.x * r.range(0.5, 0.8)) * pr, 0.12 * e.amp, 0.3, 1.0, sr);
                    self.slap.tick(e.amp * p.slap * 0.5, 0.0);
                }
            }
        }
        for o in out.iter_mut() {
            let w = self.dice.white();
            let s = self.slap_band.tick(self.slap.tick(0.0, w)) * 0.4;
            *o = (self.bubbles.tick() + s) * self.level * 3.0 * p.gain;
        }
        self.t = until;
        self.bubbles.end_block(1e-5);
        let busy = !self.events.is_empty() || self.bubbles.active() > 0 || self.slap.level() > 1e-5;
        self.active = self.space.process(out, busy, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

fn d_level(d: &mut Dice, v: f32) -> f32 {
    d.vary(0.12, v)
}

shot!(
    Bobber,
    BobberEngine,
    "bobber",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.6, doc: "Dropped in gently .. cast in hard" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at your feet .. 1 far out on the lake" },
        InputSpec { name: "size", default: 0.4, doc: "0 a tiny quill float .. 1 a big cork: a deeper plop" },
        InputSpec { name: "bite", default: 0.0, doc: "0 the float lands .. 0.5..1 a bite: nibbles (more with a higher value), then pulled under" },
    ],
    {
        let d = BobberParams::default();
        vec![("Float", d), ("Lure", BobberParams { bubble_mm: 4.5, slap: 0.6, ..d }), ("Pebble", BobberParams { bubble_mm: 2.0, slap: 0.2, drops: 0.8, ..d })]
    },
    "A fishing float: it lands with a small plop (a slap, the cavity's bubble, droplets falling back), or, with `bite`, twitches in little \
     nibbles and is pulled under with a gulp."
);

// ---------------------------------------------------------------------------------------------
// fish_splash
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A hooked fish thrashing at the surface.
    FishSplashParams / FishSplashParamId {
        slap_hz: "slap/hz" = 450.0, exp(150.0, 3000.0);
        spray: "spray/level" = 0.6, UNIT;
        thrashes: "fight/thrashes" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct FishSplashEngine {
    sr: f32,
    dice: Dice,
    slap: Grit,
    slap_band: Band,
    body: Svf,
    bubbles: Bubbles,
    events: Events,
    spray_left: f32,
    spray_rate: f32,
    mm: f32,
    t: f32,
    level: f32,
    wob: SlowNoise,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for FishSplashEngine {
    type P = FishSplashParams;

    fn new(sr: f32, seed: u32) -> Self {
        FishSplashEngine {
            sr,
            dice: Dice::new(seed),
            slap: Grit::default(),
            slap_band: Band::default(),
            body: Svf::default(),
            bubbles: Bubbles::new(),
            events: Events::default(),
            spray_left: 0.0,
            spray_rate: 0.0,
            mm: 3.0,
            t: 0.0,
            level: 0.0,
            wob: SlowNoise::new(seed ^ 0x99),
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &FishSplashParams) {
        let (power, distance, size) = (x[0], x[1], x[2]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.bubbles.clear();
            self.space.clear();
        }
        let d = &mut self.dice;
        let s = size_scale(size);
        self.events.clear();
        let n = 2 + ((p.thrashes * 6.0) * (0.4 + 0.6 * power)) as usize;
        let mut t = 0.0;
        for i in 0..n.min(10) {
            let a = (0.4 + 0.6 * d.rng.next_f32()) * if i == 0 { 1.0 } else { d.range(0.4, 1.0) };
            self.events.push(Ev { at: t, amp: a, kind: 0, x: 0.0 });
            t += d.range(0.09, 0.22) * s.powf(0.3);
        }
        // It dives: a gulp of air and a few bubbles after the last thrash.
        self.events.push(Ev { at: t + d.range(0.12, 0.25), amp: 0.5, kind: 1, x: 0.0 });
        self.mm = 4.0 * s.sqrt();
        let lo = p.slap_hz * self.pitch_ratio / s.sqrt();
        self.slap_band.set(lo * 0.2, lo * 2.5, self.sr);
        self.slap.set(25.0 * s.powf(0.3), self.sr);
        self.body.set(FilterMode::BandPass, lo * 0.5, 0.3, self.sr);
        self.level = (0.25 + 0.75 * power) * d.vary(0.1, v);
        self.t = 0.0;
        self.spray_left = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &FishSplashParams) -> f32 {
        let n = (2.0 + p.thrashes * 6.0).min(10.0);
        (n - 1.0) * 0.22 * size_scale(1.0).powf(0.3) + 0.25 + 0.4 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &FishSplashParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = out.len() as f32 * dt;
        let until = self.t + n;
        let pr = self.pitch_ratio;
        while let Some(e) = self.events.pop_due(until) {
            let r = &mut self.dice.rng;
            if e.kind == 1 {
                for k in 0..3 {
                    self.bubbles.spawn(minnaert_hz(self.mm * r.range(0.6, 1.2)) * pr, 0.08 * e.amp / (k + 1) as f32, 0.4, 0.7, sr);
                }
                continue;
            }
            self.slap.tick(e.amp, 0.0);
            self.bubbles.spawn(minnaert_hz(self.mm * r.range(0.8, 1.5)) * pr, 0.15 * e.amp, 0.3, 1.0, sr);
            self.spray_left = 0.25;
            self.spray_rate = 80.0 * e.amp * p.spray;
        }
        // Spray: droplets falling back.
        if self.spray_left > 0.0 {
            self.spray_left -= n;
            let k = (self.spray_rate * n * 3.0) as usize + usize::from(self.dice.chance((self.spray_rate * n).fract()));
            for _ in 0..k.min(3) {
                let r = &mut self.dice.rng;
                self.bubbles.spawn(minnaert_hz(r.range(0.5, 1.5)) * pr, 0.04 * r.next_f32().powi(2), 0.1, 1.2, sr);
            }
        }
        for o in out.iter_mut() {
            let w = self.dice.white();
            let g = self.slap.tick(0.0, w);
            let s = self.slap_band.tick(g) * 0.5 + self.body.tick(g) * 0.4;
            *o = (s * 2.5 + self.bubbles.tick() * 0.6) * self.level * 4.0 * p.gain;
        }
        let _ = self.wob.advance(1.0, n);
        self.t = until;
        self.bubbles.end_block(1e-5);
        let busy = !self.events.is_empty() || self.bubbles.active() > 0 || self.slap.level() > 1e-5 || self.spray_left > 0.0;
        self.active = self.space.process(out, busy, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    FishSplash,
    FishSplashEngine,
    "fish_splash",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.8, doc: "A tired fish .. a fighter: more and harder thrashes" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at your feet .. 1 far out" },
        InputSpec { name: "size", default: 0.4, doc: "0 a minnow .. 1 a big pike: lower, slower, wetter" },
    ],
    {
        let d = FishSplashParams::default();
        vec![("Trout", d), ("Big fish", FishSplashParams { slap_hz: 280.0, thrashes: 0.7, ..d }), ("Little fish", FishSplashParams { slap_hz: 900.0, thrashes: 0.3, spray: 0.4, ..d })]
    },
    "A hooked fish thrashing at the surface: slaps of its body and tail, each with a gulp of air and a spray of droplets falling back."
);

