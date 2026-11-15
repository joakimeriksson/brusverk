//! The kitchen: a frying pan (`sizzle`), a pot on the boil (`boil`) and a whistling kettle
//! (`kettle`). All continuous, driven by `heat`.
//!
//! Tuned on CC0 recordings in `target/refs/cozy/{sizzle,boil,kettle}`:
//!
//! * Sizzle (wjoojoo 188234, odilonmarcenaro 579088): really bright (hi% 90, peak at 4 kHz,
//!   nothing under 300 Hz), with pops of ~4 ms, 30..40 a second at +6 dB and 6 at +16 dB.
//! * Boil (Piero 36266): a dense mid roar coloured by the pot (223, 440, 568, 1014, 1570,
//!   1904 Hz), crest only 2..6 dB, bursts above +6 dB 11..13 a second; hi% 6.
//! * Kettle (3bagbrew 59572, reconsider59 434760, mycompasstv 456996): one near-sine whistle at
//!   2.5..4.4 kHz (second harmonic -18 dB), a slow drift of ±1..2 % at ~1.4 Hz, a rough fast
//!   amplitude flutter of ±5 dB, and a breathy, unstable onset before it locks.

use super::{instance_seed, semis, Ambience, Band, Dice, Grit, Knock, Mode};
use crate::blocks::{hz_coef, OnePole, SlowNoise};
use crate::dsp::{minnaert_hz, power_event, Bubbles};
use crate::model::{Generator, InputSpec};
use crate::params::{exp, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// sizzle
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Food frying: a dense hiss of tiny bursts, louder spits, and the oil bubbling under it.
    SizzleParams / SizzleParamId {
        hiss_hz: "hiss/hz" = 5500.0, exp(1500.0, 10000.0);
        hiss: "hiss/level" = 0.6, UNIT;
        spits: "spit/per_second" = 12.0, exp(1.0, 60.0);
        spit: "spit/level" = 0.6, UNIT;
        bubble: "oil/level" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Sizzle {
    sr: f32,
    dice: Dice,
    fine: Grit,
    fine_band: Band,
    spit: Grit,
    spit_band: Band,
    oil: Grit,
    oil_band: Band,
    swell: SlowNoise,
    space: Ambience,
}

impl Generator for Sizzle {
    type P = SizzleParams;
    const NAME: &'static str = "sizzle";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "Food in a hot pan: a dense hiss of tiny bursts that swells and settles, spits of water and fat, and the oil bubbling \
        under it. `heat` 0 is a cold pan.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "heat", default: 0.7, doc: "0 a cold pan .. 0.3 gentle .. 1 searing: rate and level of everything" },
        InputSpec { name: "amount", default: 0.5, doc: "A little .. a full pan: level and density" },
        InputSpec { name: "wetness", default: 0.4, doc: "Dry .. wet food (just dropped in, or water splashed): more spits and a louder burst" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at the stove .. 1 the next room" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.4;

    fn presets() -> Vec<(&'static str, SizzleParams)> {
        let d = SizzleParams::default();
        vec![
            ("Bacon", SizzleParams { spits: 20.0, spit: 0.75, ..d }),
            ("Eggs", SizzleParams { hiss_hz: 4000.0, spits: 6.0, spit: 0.45, bubble: 0.7, ..d }),
            ("Steak", SizzleParams { hiss_hz: 3500.0, hiss: 0.8, spits: 10.0, bubble: 0.6, ..d }),
            ("Stir fry", SizzleParams { hiss_hz: 6000.0, hiss: 0.8, spits: 35.0, spit: 0.7, ..d }),
            ("Pancake", SizzleParams { hiss_hz: 3000.0, hiss: 0.45, spits: 2.0, spit: 0.3, bubble: 0.4, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        Sizzle {
            sr,
            dice: Dice::new(instance_seed(0x5122)),
            fine: Grit::default(),
            fine_band: Band::default(),
            spit: Grit::default(),
            spit_band: Band::default(),
            oil: Grit::default(),
            oil_band: Band::default(),
            swell: SlowNoise::new(instance_seed(0x5123)),
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &SizzleParams, out: &mut [f32]) {
        let (heat, amount, wet, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.sr;
        let dt = out.len() as f32 / sr;
        let h = heat.clamp(0.0, 1.0);
        let on = (h * 4.0).min(1.0);
        // The hiss is thousands of tiny bursts a second; it swells and settles by itself.
        let swell = 1.0 + 0.35 * self.swell.advance(1.5, dt);
        let fine_rate = 6000.0 * h * h * (0.4 + 0.6 * amount) * swell * (1.0 + 0.8 * wet);
        let spit_rate = p.spits * h * (0.3 + 0.7 * amount) * (0.4 + 1.6 * wet);
        let oil_rate = 120.0 * h * (0.3 + 0.7 * amount);
        self.fine.set(0.6, sr);
        self.fine_band.set(p.hiss_hz * 0.35, p.hiss_hz * 1.6, sr);
        self.spit.set(4.0, sr);
        self.spit_band.set(900.0, 7000.0, sr);
        self.oil.set(2.5, sr);
        self.oil_band.set(250.0, 1400.0, sr);
        let level = on * (0.4 + 0.6 * amount);
        let (pf, ps, po) = (fine_rate / sr, spit_rate / sr, oil_rate / sr);
        for o in out.iter_mut() {
            let r = &mut self.dice.rng;
            let a = power_event(r, pf, 2.0).unwrap_or(0.0);
            let b = power_event(r, ps, 2.5).unwrap_or(0.0);
            let c = power_event(r, po, 1.5).unwrap_or(0.0);
            let w = self.dice.white();
            let fine = self.fine_band.tick(self.fine.tick(a, w));
            let spit = self.spit_band.tick(self.spit.tick(b, w));
            let oil = self.oil_band.tick(self.oil.tick(c, w));
            *o = (fine * 0.35 * p.hiss + spit * 1.2 * p.spit + oil * 0.4 * p.bubble) * level * 4.5 * p.gain;
        }
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// boil
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A pot of water heating up to a rolling boil: bubbles bursting at the surface, the churn of
    /// the water, and a lid that rattles.
    BoilParams / BoilParamId {
        bubble_mm: "bubbles/mm" = 4.0, exp(1.5, 10.0);
        bubbles: "bubbles/level" = 0.7, UNIT;
        churn: "churn/level" = 0.5, UNIT;
        rattle: "lid/rattle" = 0.6, UNIT;
        room: "space/room" = 0.15, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A pot's resonances, measured on a boiling pot (Piero 36266): 223, 440, 568, 1014, 1570 and
/// 1904 Hz. The churn of the water rings them.
const POT: [Mode; 6] = [(0.39, -6.0, 0.15), (0.77, -4.0, 0.12), (1.0, 0.0, 0.12), (1.79, -2.0, 0.1), (2.76, -4.0, 0.08), (3.35, -5.0, 0.07)];
const POT_HZ: f32 = 568.0;

const LID: [Mode; 5] = [(1.0, 0.0, 0.08), (2.3, -2.0, 0.06), (3.9, -5.0, 0.05), (5.6, -8.0, 0.04), (7.8, -12.0, 0.03)];
const LID_HZ: f32 = 820.0;

pub struct Boil {
    sr: f32,
    dice: Dice,
    bubbles: Bubbles,
    churn: Band,
    churn_mod: SlowNoise,
    hiss: Band,
    lid: Knock,
    pot: Knock,
    pot_hz: f32,
    muffle: [OnePole; 2],
    space: Ambience,
}

impl Generator for Boil {
    type P = BoilParams;
    const NAME: &'static str = "boil";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A pot on the stove: the hiss of heating water, the first bubbles of a simmer, then a rolling boil of bursting bubbles \
        and churning water; with the lid on it is muffled and the lid rattles.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "heat", default: 0.7, doc: "0 still .. 0.3 heating (a faint hiss) .. 0.5 simmering .. 1 a rolling boil" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small saucepan .. 1 a big stock pot: bigger, lower bubbles" },
        InputSpec { name: "lid", default: 0.0, doc: "0 no lid .. 1 lid on: muffled, and the lid rattles at a hard boil" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at the stove .. 1 the next room" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.5;

    fn presets() -> Vec<(&'static str, BoilParams)> {
        let d = BoilParams::default();
        vec![
            ("Saucepan", BoilParams { bubble_mm: 3.0, ..d }),
            ("Stock pot", BoilParams { bubble_mm: 6.0, churn: 0.7, ..d }),
            ("Cauldron", BoilParams { bubble_mm: 8.0, churn: 0.8, bubbles: 0.9, room: 0.4, ..d }),
            ("Porridge", BoilParams { bubble_mm: 7.0, bubbles: 0.9, churn: 0.2, rattle: 0.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut lid = Knock::new(sr);
        lid.tune(&LID, LID_HZ, 1.0, 0.3);
        Boil {
            sr,
            dice: Dice::new(instance_seed(0xB011)),
            bubbles: Bubbles::new(),
            churn: Band::default(),
            churn_mod: SlowNoise::new(instance_seed(0xB012)),
            hiss: Band::default(),
            lid,
            pot: Knock::new(sr),
            pot_hz: 0.0,
            muffle: [OnePole::default(); 2],
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &BoilParams, out: &mut [f32]) {
        let (heat, size, lid, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        let h = heat.clamp(0.0, 1.0);
        // Heating: a faint hiss of bubbles collapsing on the bottom, loudest just before the boil.
        let sing = (h / 0.45).min(1.0) * (1.0 - ((h - 0.45) / 0.3).clamp(0.0, 1.0)) * 0.6;
        // Boiling: bubbles reaching the surface from 0.4, a churn from 0.6.
        // Smooth onsets, so turning the heat up builds rather than switching on.
        let ease = |v: f32| v * v * (3.0 - 2.0 * v);
        let boil = ease(((h - 0.35) / 0.65).clamp(0.0, 1.0));
        let churn = ease(((h - 0.6) / 0.4).clamp(0.0, 1.0));
        let mm = p.bubble_mm * (0.6 + 0.8 * size);
        let rate = (3.0 + 38.0 * boil * boil) * (0.6 + 0.8 * size);
        let pb = rate * dt;
        // Spawn this block's bubbles (at most a few).
        let mut k = 0;
        while k < 4 && self.dice.chance(pb.min(0.95)) {
            let r = &mut self.dice.rng;
            let radius = mm * (0.4 + 0.6 * r.next_f32().powf(0.5));
            let amp = 0.12 * r.next_f32().powf(1.5) * (0.4 + 0.6 * boil) * p.bubbles;
            self.bubbles.spawn(minnaert_hz(radius), amp, 0.08, 1.5, sr);
            k += 1;
        }
        let m = 0.5 + 0.5 * self.churn_mod.advance(3.0, dt);
        self.churn.set(90.0 / (0.7 + 0.6 * size), 2500.0, sr);
        let phz = POT_HZ / (0.7 + 0.6 * size);
        if (phz - self.pot_hz).abs() > 1.0 {
            self.pot.tune(&POT, phz, 1.0, 0.3);
            self.pot_hz = phz;
        }
        self.hiss.set(1200.0, 5000.0, sr);
        // The lid lifts and drops on the steam.
        let lid_on = lid.clamp(0.0, 1.0);
        let rattle_rate = 6.0 * churn * churn * lid_on * p.rattle;
        if rattle_rate > 0.0 && self.dice.chance((rattle_rate * dt).min(0.9)) {
            let a = self.dice.range(0.2, 1.0) * 0.12;
            let wait = self.dice.range(0.0, dt);
            self.lid.hit(wait, 0.15e-3, a);
        }
        let mc = hz_coef(5000.0 * (1.0 - 0.8 * lid_on), sr);
        for o in out.iter_mut() {
            let w = self.dice.white();
            let b = self.bubbles.tick();
            let c = self.churn.tick(w) * churn * (0.4 + 0.6 * m) * p.churn * 0.5;
            let s = self.hiss.tick(w) * sing * 0.06;
            let pot = self.pot.tick_in((c + b * 0.5) * 0.004);
            let y = (b + 0.6 * c + s + pot) * 2.0;
            let m0 = self.muffle[0].lp(y, mc);
            let y = self.muffle[1].lp(m0, mc);
            *o = (y + self.lid.tick() * 0.8) * p.gain;
        }
        self.bubbles.end_block(1e-5);
        self.lid.end_block();
        self.pot.end_block();
        self.pot.wake();
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// kettle
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A stovetop kettle: water heating (a rising roar that settles before the boil), then the
    /// whistle.
    KettleParams / KettleParamId {
        whistle_hz: "whistle/hz" = 2550.0, exp(800.0, 5000.0);
        whistle: "whistle/level" = 0.7, UNIT;
        second: "whistle/second" = 0.2, UNIT;
        roar: "roar/level" = 0.35, UNIT;
        room: "space/room" = 0.15, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Kettle {
    sr: f32,
    dice: Dice,
    roar: Band,
    roar_mod: SlowNoise,
    pops: Grit,
    pop_band: Band,
    tone: [f32; 2],
    wob: SlowNoise,
    flutter: SlowNoise,
    breath: Band,
    space: Ambience,
}

impl Generator for Kettle {
    type P = KettleParams;
    const NAME: &'static str = "kettle";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A kettle on the stove: the water's rising roar and ticking as it heats, a lull just before the boil, then the whistle, \
        breathy at first and rising to a full, wavering two-tone shriek.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "heat", default: 0.5, doc: "0 cold .. 0.6 roaring .. 0.8 the lull .. 0.85 starts to whistle .. 1 full whistle" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at the stove .. 1 the next room" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.6;

    fn presets() -> Vec<(&'static str, KettleParams)> {
        let d = KettleParams::default();
        vec![
            ("Stovetop", d),
            ("Shrill", KettleParams { whistle_hz: 4400.0, second: 0.2, ..d }),
            ("Old copper", KettleParams { whistle_hz: 1800.0, second: 0.6, roar: 0.7, ..d }),
            ("Electric", KettleParams { whistle: 0.0, roar: 1.0, gain: 2.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        Kettle {
            sr,
            dice: Dice::new(instance_seed(0x4E77)),
            roar: Band::default(),
            roar_mod: SlowNoise::new(instance_seed(0x4E78)),
            pops: Grit::default(),
            pop_band: Band::default(),
            tone: [0.0; 2],
            wob: SlowNoise::new(instance_seed(0x4E79)),
            flutter: SlowNoise::new(instance_seed(0x4E7A)),
            breath: Band::default(),
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &KettleParams, out: &mut [f32]) {
        let (heat, distance) = (x[0], x[1]);
        let sr = self.sr;
        let dt1 = 1.0 / sr;
        let dt = out.len() as f32 * dt1;
        let h = heat.clamp(0.0, 1.0);
        // The roar settles before the boil (a stovetop kettle's lull); an electric one keeps boiling.
        let roar = (h / 0.6).min(1.0).powf(1.5) * (1.0 - 0.6 * p.whistle.min(1.0) * ((h - 0.65) / 0.15).clamp(0.0, 1.0));
        let whistle = ((h - 0.83) / 0.17).clamp(0.0, 1.0);
        // The whistle starts breathy and unstable, then locks on.
        let lock = whistle.powf(0.6);
        let m = 0.6 + 0.4 * self.roar_mod.advance(4.0, dt);
        self.roar.set(150.0, 1800.0, sr);
        self.pops.set(1.5, sr);
        self.pop_band.set(700.0, 4000.0, sr);
        let pp = 40.0 * roar / sr;
        let f = p.whistle_hz * semis(1.2 * whistle - 0.6);
        self.breath.set(f * 0.7, f * 1.4, sr);
        // Recorded: a slow drift of ±1..2 % (about 1.4 Hz) once locked; unstable before.
        let wob_depth = 0.2 + 0.5 * (1.0 - lock);
        for o in out.iter_mut() {
            let w = self.dice.white();
            let wob = self.wob.advance(2.8 + 6.0 * (1.0 - lock), dt1);
            let fl = 1.0 + 0.4 * self.flutter.advance(40.0, dt1);
            let fw = f * semis(wob * wob_depth);
            self.tone[0] = (self.tone[0] + fw * dt1).fract();
            self.tone[1] = (self.tone[1] + fw * 1.06 * dt1).fract();
            let ph = core::f32::consts::TAU * self.tone[0];
            // The second harmonic sits 18 dB down; a second whistle a little sharp.
            let tone = ph.sin() + 0.12 * (2.0 * ph).sin() + p.second * (core::f32::consts::TAU * self.tone[1]).sin();
            let imp = power_event(&mut self.dice.rng, pp, 2.5).unwrap_or(0.0);
            let pops = self.pop_band.tick(self.pops.tick(imp, w));
            let r = self.roar.tick(w) * roar * m * 0.4 * p.roar;
            let wl = whistle * p.whistle;
            let flutter = 1.0 - (1.0 - lock) * 0.6 * (0.5 + 0.5 * wob);
            let y = r + pops * 0.3 * p.roar + (tone * 0.18 * lock * flutter * fl + self.breath.tick(w) * 0.12 * (1.0 - 0.6 * lock)) * wl;
            *o = y * 0.75 * p.gain;
        }
        self.space.process(out, distance, p.room);
    }
}
