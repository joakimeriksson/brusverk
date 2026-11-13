//! What a character wears, moving with them: a robe's rustle, leather's creak, chainmail's
//! jingle, plate's clank. A continuous layer driven by the character's speed; pair it with
//! `footstep` for the feet.
//!
//! Measured on CC0 recordings (`target/refs/fantasy/{cloth_move,leather,chainmail,plate}`):
//! cloth is a soft swish (most energy 500 Hz - 4 kHz) with fine crackle; leather a sparse
//! stick-slip creak of a few hundred Hz; chainmail a dense shower of tiny ring clicks, very
//! bright (3-10 kHz), in bursts with each step and arm swing; plate a few heavier, damped clanks
//! per step (1-4 kHz) and scraping. Everything comes in bursts with the gait: one per footfall
//! and a smaller one between (the arms).

use super::{blend, bp_norm, fold, instance_seed, Creak, PieceMode, Pieces, Stage, Thump};
use crate::blocks::{mix_seed, BLOCK};
use crate::filter::{FilterMode, Svf};
use crate::generators::platformer::Rustle;
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::{Noise, Pink};
use crate::params::{GAIN, UNIT};

model_params! {
    /// Armour and clothing moving with a character.
    ArmourParams / ArmourParamId {
        steps: "gait/steps_per_s" = 1.9, crate::params::exp(0.8, 4.0);
        sway: "gait/between_steps" = 0.5, UNIT;
        cloth: "layer/cloth" = 1.0, GAIN;
        leather: "layer/leather" = 1.0, GAIN;
        mail: "layer/chainmail" = 1.0, GAIN;
        plate: "layer/plate" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.08, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// Tiny steel rings of chainmail: a ring's few modes, bright and very short.
const RING_MODES: [PieceMode; 4] = [(1.0, 0.03, 1.0), (1.71, 0.025, 0.7), (2.53, 0.02, 0.5), (3.4, 0.015, 0.3)];
/// A plate of armour on padding: a few damped plate modes.
const PLATE_MODES: [PieceMode; 6] = [(1.0, 0.16, 1.0), (1.59, 0.13, 0.8), (2.14, 0.11, 0.7), (2.65, 0.09, 0.6), (3.16, 0.07, 0.4), (4.06, 0.05, 0.3)];

pub struct Armour {
    sr: f32,
    rng: Rng,
    noise: Noise,
    rustle: Rustle,
    creak: Creak,
    rings: Pieces<12>,
    plates: Pieces<6>,
    scrape: Svf,
    cloth_lp: Svf,
    pink: Pink,
    thump: Thump,
    stage: Stage,
    /// Gait phase (0..1 per step) and the activity of the current jostle, decaying.
    phase: f32,
    half: bool,
    jostle: f32,
    jostle_k: f32,
    mail_debt: f32,
}

impl Armour {
    fn jostle(&mut self, amount: f32, x: &[f32], p: &ArmourParams) {
        let sr = self.sr;
        let v = p.variation;
        let a = amount * (1.0 + 0.3 * v * self.rng.next_bipolar());
        self.jostle = self.jostle.max(a);
        let w = blend::<4>(x[1]);
        let weight = x[2];
        // Plate: one to three clanks, the pieces knocking together, and a scrape.
        let n = 1 + (self.rng.next_f32() * 2.5 * a) as usize;
        for k in 0..n {
            let hz = (1300.0 + 900.0 * self.rng.next_f32()) * (1.2 - 0.4 * weight);
            let delay = 0.012 * k as f32 + 0.03 * self.rng.next_f32();
            self.plates.spawn(delay, hz, &PLATE_MODES, 0.8 + 0.4 * weight, a * w[3] * p.plate * 0.28 * (1.0 - 0.3 * k as f32), self.rng.next_bipolar() * 0.5, sr);
        }
        self.thump.hit(a * (0.08 * w[3] + 0.015 * w[2]) * (0.5 + weight), 90.0, 60.0, 0.06, sr);
    }
}

impl Generator for Armour {
    type P = ArmourParams;
    const NAME: &'static str = "armour";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "Armour and clothing moving with a character, as a continuous layer: a robe's rustle, leather's creak, chainmail's \
        jingle or plate's clank, in bursts with the gait (each footfall and the arm swing between). Drive `speed` from the character's speed; \
        it walks its own gait, or call trigger() on every footstep to sync it to `footstep`.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.0, doc: "The character's speed: 0 standing still (silent) .. 0.4 walking .. 1 running (more, harder bursts, faster gait)" },
        InputSpec { name: "material", default: 0.33, doc: "What they wear: 0 a cloth robe, 0.33 leather, 0.67 chainmail, 1 plate (between blends the two neighbours)" },
        InputSpec { name: "weight", default: 0.5, doc: "0 light and small .. 1 a heavy, armoured giant: lower, harder clanks" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = the player, 1 = far off" },
        InputSpec { name: "gait", default: 1.0, doc: "1: walks its own gait at `speed`. 0: no gait of its own, only trigger() (call it from your footsteps)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.1;

    fn presets() -> Vec<(&'static str, ArmourParams)> {
        vec![
            ("Knight", ArmourParams { plate: 1.3, mail: 1.2, steps: 1.7, ..Default::default() }),
            ("Rogue", ArmourParams { leather: 0.7, cloth: 0.7, steps: 2.2, ..Default::default() }),
            ("Mage", ArmourParams { cloth: 1.3, sway: 0.7, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xA2A0_0000);
        Armour {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            rustle: Rustle::new(seed ^ 3, sr),
            creak: Creak::new(seed ^ 4),
            rings: Pieces::new(),
            plates: Pieces::new(),
            scrape: Svf::default(),
            cloth_lp: Svf::default(),
            pink: Pink::default(),
            thump: Thump::default(),
            // A character is heard across a hall, not across a valley.
            stage: Stage { far_hz: 3000.0, ..Stage::new(sr) },
            phase: 0.0,
            half: false,
            jostle: 0.0,
            jostle_k: 0.0,
            mail_debt: 0.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ArmourParams) {
        let a = 0.5 + 0.5 * x[0];
        self.jostle(a, x, p);
    }

    fn block(&mut self, x: &[f32], p: &ArmourParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &ArmourParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let (speed, weight) = (x[0].clamp(0.0, 1.0), x[2]);
        let w = blend::<4>(x[1]);
        // The gait: steps quicken with speed; a full step, then a lighter arm swing between.
        if speed > 0.03 && x[4] >= 0.5 {
            let rate = p.steps * (0.7 + 0.9 * speed) * (1.0 - 0.15 * weight);
            self.phase += rate * dt * (1.0 + 0.05 * self.rng.next_bipolar());
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.half = false;
                let a = speed.powf(0.8);
                self.jostle(a, x, p);
            } else if !self.half && self.phase >= 0.5 {
                self.half = true;
                let a = speed.powf(0.8) * p.sway;
                self.jostle(a, x, p);
            }
        }
        // Each jostle is a burst of activity ~0.15-0.3 s long that every layer follows.
        self.jostle_k = (-dt / (0.09 + 0.06 * weight)).exp();
        self.jostle *= self.jostle_k;
        let act = self.jostle + 0.08 * speed;
        // Cloth is dull (recorded rustles: centroid 80-120 Hz, most energy under 500 Hz), not
        // the bright crinkle of leaves.
        self.rustle.tune(0.3, sr);
        self.cloth_lp.set(FilterMode::LowPass, 500.0 + 500.0 * act.min(1.0), 0.15, sr);
        self.creak.tune(130.0 * (1.2 - 0.4 * weight), 0.03, sr);
        self.scrape.set(FilterMode::BandPass, 2200.0, 0.4, sr);
        // Chainmail: ring clicks at a rate that follows the activity.
        self.mail_debt += act * act * 1400.0 * dt * w[2] * p.mail;
        let mut spawned = 0;
        while self.mail_debt >= 1.0 && spawned < 4 {
            self.mail_debt -= 1.0;
            spawned += 1;
            let u = self.rng.next_f32();
            let hz = 3200.0 + 5500.0 * self.rng.next_f32();
            let delay = self.rng.next_f32() * dt;
            self.rings.spawn(delay, hz, &RING_MODES, 1.0, 0.07 * (0.2 + u * u * u) * (0.6 + act), self.rng.next_bipolar() * 0.7, sr);
        }
        self.mail_debt = self.mail_debt.min(4.0);
        self.stage.set(x[3], p.room, 0.6, p.width, sr);
        let ks = bp_norm(0.4);
        let cloth = act * (w[0] * p.cloth + 0.4 * w[1] * p.leather) * 0.25;
        let leather = act * w[1] * p.leather * 0.22;
        let scrape = act * w[3] * p.plate * 0.05;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let wn = self.noise.white();
            let swish = self.cloth_lp.tick(self.pink.next(wn)) * cloth * 3.0;
            let mut m = self.rustle.tick(150.0 + 600.0 * act, cloth * 0.25, sr) + swish;
            m += self.creak.tick(18.0 + 60.0 * act, leather, 0.7, 0.2, sr);
            m += self.scrape.tick(wn) * ks * scrape;
            let (rm, rs) = self.rings.tick();
            let (pm, ps) = self.plates.tick();
            m += rm + pm + self.thump.tick(sr);
            let (a, b) = self.stage.tick(m, rs + ps);
            *l = a * p.gain * 1.7;
            *r = b * p.gain * 1.7;
        }
        self.rings.end_block();
        self.plates.end_block();
        self.creak.end_block();
    }
}
