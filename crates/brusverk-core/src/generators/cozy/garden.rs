//! The garden: digging and hoeing (`dig`), a watering can (`watering_can`), pulling and picking
//! crops (`harvest`) and moving through tall grass or a crop field (`rustle`).
//!
//! Tuned on CC0 recordings in `target/refs/cozy/{dig,watering,harvest,rustle}`:
//!
//! * Dig (Ali_6868 384361, RavenWolfProds 503672): a dull mid crunch, centroid ~380 Hz, hi% 3,
//!   a 5..45 ms attack and 45..125 ms decay, then the throw: a quieter scatter of grains.
//! * Watering can (Bricklover 532890): a dense, even shower with no rhythm (periodicity 0.13), a
//!   flat roar peaking at 500 Hz with droplet ticks on top (~1.5 ms, 23 a second at +6 dB); hi% 34.
//! * Harvest (WxLMusic365 700532, Jofae 387083, kyles 637746): a low tearing thump at 150..250 Hz,
//!   then root-snap ticks ~9 a second; a stem snap is 1..3 sharp clicks within 50 ms.
//! * Rustle (zazz.sound.design 613567, Nox_Sound 559082): broad leaf friction (hi% ~60,
//!   centroid ~3.7 kHz) that swells with each stride.

use super::{instance_seed, shot, tail_secs, Ambience, Band, Dice, Ev, Events, Grit, Knock, Mode, Shot, Space};
use crate::blocks::{hz_coef, OnePole, SlowNoise};
use crate::dsp::{minnaert_hz, power_event, Bubbles};
use crate::model::{Generator, InputSpec};
use crate::params::{exp, lin, GAIN, UNIT};

/// A crunchy texture over time: power-law grains whose rate follows an envelope.
#[derive(Clone, Copy, Debug, Default)]
struct Crunch {
    grit: Grit,
    band: Band,
    /// Start, length (s), grains per second at the peak, peak time as a fraction, level.
    at: f32,
    len: f32,
    rate: f32,
    peak: f32,
    level: f32,
    skew: f32,
}

impl Crunch {
    fn set(&mut self, at: f32, len: f32, rate: f32, peak: f32, level: f32, grain_ms: f32, lo: f32, hi: f32, sr: f32) {
        self.at = at;
        self.len = len.max(1e-3);
        self.rate = rate;
        self.peak = peak.clamp(0.01, 0.99);
        self.level = level;
        self.skew = 2.0;
        self.grit.set(grain_ms, sr);
        self.band.set(lo, hi, sr);
    }

    fn off(&mut self) {
        self.level = 0.0;
    }

    #[inline]
    fn tick(&mut self, t: f32, dice: &mut Dice, w: f32, sr: f32) -> f32 {
        let u = (t - self.at) / self.len;
        let imp = if self.level > 0.0 && (0.0..1.0).contains(&u) {
            let e = if u < self.peak { u / self.peak } else { (1.0 - u) / (1.0 - self.peak) };
            power_event(&mut dice.rng, self.rate * e / sr, self.skew).unwrap_or(0.0) * self.level
        } else {
            0.0
        };
        self.band.tick(self.grit.tick(imp, w))
    }

    fn busy(&self, t: f32) -> bool {
        (self.level > 0.0 && t < self.at + self.len) || self.grit.level() > 1e-5
    }
}

// ---------------------------------------------------------------------------------------------
// dig
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A spade or a hoe in garden soil: the blade going in, the soil crunching, stones, and the
    /// spadeful thrown aside.
    DigParams / DigParamId {
        soil_hz: "soil/hz" = 450.0, exp(150.0, 3000.0);
        stones: "soil/stones" = 0.3, UNIT;
        throw: "throw/level" = 0.6, UNIT;
        blade: "blade/level" = 0.4, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const SPADE: [Mode; 4] = [(1.0, 0.0, 0.05), (1.8, -4.0, 0.04), (2.9, -7.0, 0.03), (4.2, -10.0, 0.02)];
const SPADE_HZ: f32 = 1100.0;
const SOIL: [Mode; 3] = [(1.0, 0.0, 0.03), (1.7, -4.0, 0.02), (2.6, -8.0, 0.015)];
const SOIL_HZ: f32 = 110.0;

pub struct DigEngine {
    sr: f32,
    dice: Dice,
    blade: Knock,
    thud: Knock,
    push: Crunch,
    stones: Crunch,
    throw: Crunch,
    scrape: Crunch,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for DigEngine {
    type P = DigParams;

    fn new(sr: f32, seed: u32) -> Self {
        DigEngine {
            sr,
            dice: Dice::new(seed),
            blade: Knock::new(sr),
            thud: Knock::new(sr),
            push: Crunch::default(),
            stones: Crunch::default(),
            throw: Crunch::default(),
            scrape: Crunch::default(),
            t: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &DigParams) {
        let (power, distance, wet, tool) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.blade.clear();
            self.thud.clear();
            self.space.clear();
        }
        let sr = self.sr;
        let d = &mut self.dice;
        let pr = self.pitch_ratio;
        // Wet soil is darker and squelchier (longer grains), dry soil crumbly.
        let hz = p.soil_hz * (1.3 - 0.7 * wet) * pr * d.vary(0.15, v);
        let grain = 1.5 + 4.0 * wet;
        self.blade.tune(&SPADE, SPADE_HZ * pr * d.vary(0.05, v), 0.6, d.range(0.2, 0.5));
        self.thud.tune(&SOIL, SOIL_HZ * pr * d.vary(0.1, v), 1.0 + wet, 0.3);
        let hoe = tool >= 0.5;
        let a = 0.25 + 0.75 * power;
        if hoe {
            // A chop: the blade strikes, bites a few cm, and is dragged back.
            self.blade.hit(0.0, 0.25e-3, p.blade * 0.3 * a);
            self.thud.hit(0.0, 4e-3, 0.15 * a);
            let len = d.range(0.05, 0.09);
            self.push.set(0.0, len, 9000.0 * a, 0.15, 0.25 * a, grain, hz * 0.6, hz * 4.0, sr);
            let drag_at = len + d.range(0.08, 0.15);
            let drag = d.range(0.15, 0.25);
            self.scrape.set(drag_at, drag, 2500.0, 0.4, 0.25 * a, grain * 1.5, hz * 0.3, hz * 2.0, sr);
            // The loosened soil crumbles off the blade (a recorded hoe stroke lasts ~0.4 s).
            self.throw.set(drag_at + drag * 0.8, d.range(0.2, 0.3), 2500.0 * a, 0.15, 0.25 * a, grain * 1.4, hz * 0.3, hz * 1.8, sr);
        } else {
            // The spade: pushed in (a crunch that builds), levered, and the soil thrown aside.
            let len = d.range(0.12, 0.22) * (1.2 - 0.4 * power);
            self.blade.hit(0.0, 0.4e-3, p.blade * a);
            self.thud.hit(0.01, 6e-3, 0.5 * a);
            self.push.set(0.0, len, 7000.0 * a, 0.35, 0.55 * a, grain, hz * 0.25, hz * 1.8, sr);
            self.scrape.off();
            if power > 0.3 && p.throw > 0.0 {
                let at = len + d.range(0.3, 0.5);
                self.throw.set(at, d.range(0.3, 0.5) * (0.7 + 0.6 * power), 5000.0 * power, 0.12, 0.45 * p.throw * a, grain * 1.4, hz * 0.25, hz * 1.6, sr);
            } else {
                self.throw.off();
            }
        }
        let stones = p.stones * (1.0 - 0.6 * wet);
        self.stones.set(0.0, 0.18, 80.0 * stones * a, 0.3, 0.6 * stones, 0.8, 1800.0 * pr, 5000.0 * pr, sr);
        self.level = d.vary(0.12, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &DigParams) -> f32 {
        // The spade's push (0.24 s when it is thrown), the pause and the longest throw.
        0.24 + 0.5 + 0.5 * 1.3 + 0.03 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &DigParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        for o in out.iter_mut() {
            let t = self.t;
            self.t += dt;
            let w = self.dice.white();
            let mut y = self.blade.tick() * 0.15 + self.thud.tick() * 2.5;
            y += self.push.tick(t, &mut self.dice, w, sr) * 1.0;
            y += self.stones.tick(t, &mut self.dice, w, sr) * 0.5;
            y += self.throw.tick(t, &mut self.dice, w, sr) * 1.0;
            y += self.scrape.tick(t, &mut self.dice, w, sr) * 1.0;
            *o = y * self.level * 4.0 * p.gain;
        }
        let t = self.t;
        let busy = self.push.busy(t) | self.stones.busy(t) | self.throw.busy(t) | self.scrape.busy(t);
        let ringing = self.blade.end_block() | self.thud.end_block() | busy;
        self.active = self.space.process(out, ringing, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    Dig,
    DigEngine,
    "dig",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.8, doc: "Effort: a light scoop .. a full push (and a spadeful thrown aside)" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = across the field" },
        InputSpec { name: "wetness", default: 0.3, doc: "0 dry, crumbly soil .. 1 wet, heavy mud: darker, squelchier, fewer stones heard" },
        InputSpec { name: "tool", default: 0.0, doc: "0 a spade (push in, lever, throw) .. 1 a hoe (a chop and a drag)" },
    ],
    {
        let d = DigParams::default();
        vec![
            ("Garden bed", d),
            ("Stony ground", DigParams { stones: 0.9, soil_hz: 600.0, ..d }),
            ("Sand", DigParams { soil_hz: 1000.0, stones: 0.05, throw: 0.8, ..d }),
            ("Clay", DigParams { soil_hz: 280.0, stones: 0.1, throw: 0.4, ..d }),
        ]
    },
    "Digging garden soil: a spade pushed in (a crunch that builds, the blade's dull tick, a thud) and the spadeful thrown aside, or a hoe's \
     chop and drag. Wet soil is darker and squelchier; stones tick."
);

// ---------------------------------------------------------------------------------------------
// watering_can
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A watering can's rose: a shower of drops pattering on soil or leaves.
    WateringParams / WateringParamId {
        drops: "drops/per_second" = 2500.0, exp(200.0, 8000.0);
        soil_hz: "soil/hz" = 900.0, exp(300.0, 3000.0);
        leaf_hz: "leaf/hz" = 2500.0, exp(800.0, 6000.0);
        puddle: "puddle/level" = 0.4, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct WateringCan {
    sr: f32,
    dice: Dice,
    soil: Grit,
    soil_band: Band,
    leaf: Grit,
    leaf_band: Band,
    hiss: Band,
    roar: Band,
    bubbles: Bubbles,
    flutter: SlowNoise,
    space: Ambience,
}

impl Generator for WateringCan {
    type P = WateringParams;
    const NAME: &'static str = "watering_can";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A watering can over a bed: a shower of drops from the rose pattering on soil (dull) or leaves (crisp), a puddle \
        plinking as the soil gets wet. `flow` 0 is off.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "flow", default: 0.7, doc: "0 off .. 1 a full can tipped right over" },
        InputSpec { name: "target", default: 0.3, doc: "What it lands on: 0 bare soil .. 1 leafy plants" },
        InputSpec { name: "wetness", default: 0.3, doc: "0 dry soil (soaks it up) .. 1 already soaked: puddles plink" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 across the garden" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.15;

    fn presets() -> Vec<(&'static str, WateringParams)> {
        let d = WateringParams::default();
        vec![
            ("Garden bed", d),
            ("Pot plants", WateringParams { drops: 1200.0, soil_hz: 1300.0, puddle: 0.6, gain: 1.4, ..d }),
            ("Hose spray", WateringParams { drops: 6000.0, ..d }),
            ("Greenhouse", WateringParams { room: 0.3, leaf_hz: 3000.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        WateringCan {
            sr,
            dice: Dice::new(instance_seed(0x3A7E)),
            soil: Grit::default(),
            soil_band: Band::default(),
            leaf: Grit::default(),
            leaf_band: Band::default(),
            hiss: Band::default(),
            roar: Band::default(),
            bubbles: Bubbles::new(),
            flutter: SlowNoise::new(instance_seed(0x3A7F)),
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &WateringParams, out: &mut [f32]) {
        let (flow, target, wet, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.sr;
        let dt = out.len() as f32 / sr;
        let f = flow.clamp(0.0, 1.0);
        let rate = p.drops * f * (1.0 + 0.15 * self.flutter.advance(4.0, dt));
        let (ps, pl) = (rate * (1.0 - target) / sr, rate * target / sr);
        self.soil.set(1.2 + 2.5 * wet, sr);
        self.soil_band.set(p.soil_hz * 0.3, p.soil_hz * 2.2, sr);
        self.leaf.set(0.7, sr);
        self.leaf_band.set(p.leaf_hz * 0.4, p.leaf_hz * 2.0, sr);
        self.hiss.set(1500.0, 6000.0, sr);
        // The shower's steady roar, flat and peaking near 500 Hz under the droplet ticks.
        self.roar.set(150.0, 1500.0, sr);
        // Puddles: drops into standing water ring as small bubbles.
        let plinks = 25.0 * f * wet * p.puddle * (1.0 - target);
        if plinks > 0.0 && self.dice.chance((plinks * dt).min(0.9)) {
            let r = self.dice.range(0.8, 2.5);
            let a = 0.05 * self.dice.rng.next_f32().powf(2.0);
            self.bubbles.spawn(minnaert_hz(r), a, 0.1, 1.0, sr);
        }
        let on = (f * 5.0).min(1.0);
        for o in out.iter_mut() {
            let r = &mut self.dice.rng;
            let a = power_event(r, ps, 2.0).unwrap_or(0.0);
            let b = power_event(r, pl, 2.0).unwrap_or(0.0);
            let w = self.dice.white();
            let soil = self.soil_band.tick(self.soil.tick(a, w));
            let leaf = self.leaf_band.tick(self.leaf.tick(b, w));
            let hiss = self.hiss.tick(w) * 0.01 * on;
            let roar = self.roar.tick(w) * 0.035 * f;
            *o = (soil * 0.55 + leaf * 0.45 + hiss + roar + self.bubbles.tick()) * 3.9 * p.gain;
        }
        self.bubbles.end_block(1e-5);
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// harvest
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Pulling a root crop out of the ground, or picking fruit off a plant.
    HarvestParams / HarvestParamId {
        soil_hz: "soil/hz" = 900.0, exp(300.0, 3000.0);
        snap_hz: "stem/hz" = 2200.0, exp(800.0, 6000.0);
        leaves: "leaves/level" = 0.6, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const STEM: [Mode; 3] = [(1.0, 0.0, 0.012), (1.9, -4.0, 0.01), (3.1, -8.0, 0.008)];
const POP: [Mode; 2] = [(1.0, 0.0, 0.04), (1.8, -6.0, 0.03)];

pub struct HarvestEngine {
    sr: f32,
    dice: Dice,
    tear: Crunch,
    crumbs: Crunch,
    leaves: Crunch,
    stem: Knock,
    pop: Knock,
    events: Events,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for HarvestEngine {
    type P = HarvestParams;

    fn new(sr: f32, seed: u32) -> Self {
        HarvestEngine {
            sr,
            dice: Dice::new(seed),
            tear: Crunch::default(),
            crumbs: Crunch::default(),
            leaves: Crunch::default(),
            stem: Knock::new(sr),
            pop: Knock::new(sr),
            events: Events::default(),
            t: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &HarvestParams) {
        let (power, distance, kind, size) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.stem.clear();
            self.pop.clear();
            self.space.clear();
        }
        let sr = self.sr;
        let d = &mut self.dice;
        let pr = self.pitch_ratio;
        let a = 0.3 + 0.7 * power;
        let big = 0.6 + 0.8 * size;
        self.stem.tune(&STEM, p.snap_hz * pr / big.sqrt() * d.vary(0.15, v), 1.0, d.range(0.2, 0.5));
        self.pop.tune(&POP, 140.0 * pr / big * d.vary(0.1, v), 1.0, 0.3);
        self.events.clear();
        if kind < 0.5 {
            // A root: roots tear (a building crunch with snaps), the crop pops free, crumbs fall.
            let len = d.range(0.25, 0.45) * big;
            let hz = p.soil_hz * pr;
            self.tear.set(0.0, len, 6000.0 * a, 0.75, 0.5 * a, 2.0, hz * 0.35, hz * 2.2, sr);
            // Root-snap ticks, about 9 a second through the pull (recorded).
            for _ in 0..(3 + (5.0 * power) as usize) {
                self.events.push(Ev { at: d.range(0.15, 1.3) * len, amp: d.range(0.2, 0.7) * a, kind: 0, x: 0.0 });
            }
            self.events.push(Ev { at: len, amp: a, kind: 1, x: 0.0 });
            self.crumbs.set(len + 0.03, d.range(0.2, 0.35), 3000.0 * a, 0.15, 0.3 * a, 2.5, hz * 0.3, hz * 1.8, sr);
            self.leaves.set(len * 0.8, 0.35, 2500.0 * a * p.leaves, 0.3, 0.25 * p.leaves * a, 1.0, 1200.0 * pr, 5000.0 * pr, sr);
        } else {
            // Fruit: the plant shakes (leaves), the stem snaps.
            let snap = d.range(0.12, 0.25);
            self.tear.off();
            // The branch springs back after the snap and its leaves settle.
            self.leaves.set(0.0, snap + d.range(0.35, 0.5), 3500.0 * a * p.leaves, 0.3, 0.35 * p.leaves * a, 1.0, 1200.0 * pr, 5000.0 * pr, sr);
            self.events.push(Ev { at: snap, amp: a, kind: 0, x: 0.0 });
            self.events.push(Ev { at: snap + 0.002, amp: 0.5 * a, kind: 0, x: 0.0 });
            self.crumbs.off();
        }
        self.level = d.vary(0.12, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &HarvestParams) -> f32 {
        // The longest pull, then the crumbs.
        0.45 * 1.4 + 0.03 + 0.35 + 0.05 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &HarvestParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let until = self.t + out.len() as f32 * dt;
        while let Some(e) = self.events.pop_due(until) {
            let wait = (e.at - self.t).max(0.0);
            if e.kind == 0 {
                self.stem.hit(wait, 0.08e-3, e.amp);
            } else {
                self.pop.hit(wait, 5e-3, e.amp);
            }
        }
        for o in out.iter_mut() {
            let t = self.t;
            self.t += dt;
            let w = self.dice.white();
            let mut y = self.stem.tick() * 1.0 + self.pop.tick() * 1.2;
            y += self.tear.tick(t, &mut self.dice, w, sr);
            y += self.crumbs.tick(t, &mut self.dice, w, sr);
            y += self.leaves.tick(t, &mut self.dice, w, sr) * 0.6;
            *o = y * self.level * 0.7 * p.gain;
        }
        let t = self.t;
        let busy = self.tear.busy(t) | self.crumbs.busy(t) | self.leaves.busy(t) | !self.events.is_empty();
        let ringing = self.stem.end_block() | self.pop.end_block() | busy;
        self.active = self.space.process(out, ringing, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    Harvest,
    HarvestEngine,
    "harvest",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.8, doc: "A gentle pull .. a hard yank" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = across the field" },
        InputSpec { name: "kind", default: 0.0, doc: "0 a root crop pulled out of the soil (carrot, turnip) .. 1 fruit picked off a plant (a stem snaps)" },
        InputSpec { name: "size", default: 0.5, doc: "0 a radish or a berry .. 1 a big turnip or a pumpkin: lower, longer" },
    ],
    {
        let d = HarvestParams::default();
        vec![
            ("Carrot", d),
            ("Potato", HarvestParams { soil_hz: 700.0, leaves: 0.4, ..d }),
            ("Apple", HarvestParams { snap_hz: 1800.0, leaves: 0.8, ..d }),
            ("Berries", HarvestParams { snap_hz: 3200.0, leaves: 0.5, ..d }),
        ]
    },
    "Harvesting: a root crop pulled from the soil (roots tearing in a building crunch with little snaps, the pop as it comes free, crumbs \
     falling, the leaves) or fruit picked (the plant shaking, the stem snapping)."
);

// ---------------------------------------------------------------------------------------------
// rustle
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Moving through tall grass or a crop field: a swish per step, leaves brushing, stalks
    /// knocking.
    RustleParams / RustleParamId {
        step_hz: "steps/rate_hz" = 1.8, lin(0.8, 3.5);
        swish: "swish/level" = 0.6, UNIT;
        leaf_hz: "leaf/hz" = 1800.0, exp(600.0, 6000.0);
        stalks: "stalks/level" = 0.3, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const STALK: [Mode; 3] = [(1.0, 0.0, 0.04), (2.4, -5.0, 0.025), (4.1, -10.0, 0.015)];

pub struct Rustle {
    sr: f32,
    dice: Dice,
    phase: f32,
    env: f32,
    leaf: Grit,
    leaf_band: Band,
    swish: Band,
    stalk: Knock,
    hold: OnePole,
    space: Ambience,
}

impl Generator for Rustle {
    type P = RustleParams;
    const NAME: &'static str = "rustle";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "Moving through tall grass or a crop field: a swish of leaves with every step, crisper when dry, and stalks knocking \
        in thick crops. `speed` 0 is standing still.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 still .. 0.5 walking .. 1 running through" },
        InputSpec { name: "density", default: 0.5, doc: "0 sparse grass .. 1 a thick crop (wheat, corn): louder, longer, stalks knock" },
        InputSpec { name: "dryness", default: 0.4, doc: "0 green and soft .. 1 dry straw: crisper and brighter" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 across the field" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.1;

    fn presets() -> Vec<(&'static str, RustleParams)> {
        let d = RustleParams::default();
        vec![
            ("Tall grass", RustleParams { stalks: 0.1, ..d }),
            ("Wheat", RustleParams { leaf_hz: 2600.0, stalks: 0.2, ..d }),
            ("Corn field", RustleParams { leaf_hz: 2400.0, stalks: 0.7, swish: 0.8, ..d }),
            ("Hay", RustleParams { leaf_hz: 3200.0, stalks: 0.0, swish: 0.5, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut stalk = Knock::new(sr);
        stalk.tune(&STALK, 520.0, 1.0, 0.3);
        Rustle {
            sr,
            dice: Dice::new(instance_seed(0x2057)),
            phase: 0.0,
            env: 0.0,
            leaf: Grit::default(),
            leaf_band: Band::default(),
            swish: Band::default(),
            stalk,
            hold: OnePole::default(),
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &RustleParams, out: &mut [f32]) {
        let (speed, density, dry, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.sr;
        let dt = 1.0 / sr;
        let moving = speed > 0.02;
        let rate = p.step_hz * (0.5 + 0.9 * speed);
        let lhz = p.leaf_hz * (0.7 + 0.8 * dry);
        self.leaf.set(1.6 - 1.0 * dry, sr);
        self.leaf_band.set(lhz * 0.35, lhz * 2.2, sr);
        self.swish.set(250.0, 2200.0 + 1500.0 * dry, sr);
        // Each swish lasts most of a step; thick crops hold the leaves against you longer.
        let decay = (-6.91 / ((0.18 + 0.25 * density) * sr)).exp();
        let leaf_rate = (900.0 + 3000.0 * density) * (0.6 + 0.8 * dry);
        let level = 0.3 + 0.7 * density;
        let hc = hz_coef(30.0, sr);
        for o in out.iter_mut() {
            if moving {
                self.phase += rate * dt;
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    self.env += (0.6 + 0.5 * speed) * self.dice.range(0.7, 1.0);
                    if p.stalks > 0.0 && self.dice.chance(density * 0.8) {
                        let a = self.dice.range(0.3, 1.0) * p.stalks * density;
                        let w = self.dice.range(0.0, 0.12);
                        self.stalk.hit(w, 0.5e-3, a);
                    }
                }
            }
            self.env *= decay;
            // Still a little rustle while moving, between steps.
            let e = self.hold.lp(self.env + if moving { 0.1 * speed } else { 0.0 }, hc);
            let imp = power_event(&mut self.dice.rng, leaf_rate * e / sr, 2.2).unwrap_or(0.0);
            let w = self.dice.white();
            let leaf = self.leaf_band.tick(self.leaf.tick(imp, w));
            let swish = self.swish.tick(w) * e * 0.08 * p.swish;
            *o = (leaf * 0.8 + swish + self.stalk.tick() * 0.4) * level * 3.5 * p.gain;
        }
        self.stalk.end_block();
        self.space.process(out, distance, p.room);
    }
}

