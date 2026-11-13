//! The bow and the arrow: the limbs creaking as the string is drawn, the release (the string's
//! thrum, the limbs' thwack, the arrow's whoosh leaving), and the arrow arriving in wood, earth
//! or a straw target.
//!
//! Measured on CC0 recordings (`target/refs/fantasy/bow_*`, `arrow_*`): a bow drawn is a sparse
//! creak of the wooden limbs and a soft rub of the string (low, 200 Hz - 2 kHz); the release is a
//! short low thrum (the string ringing near 100-150 Hz with harmonics, gone in 0.1-0.2 s) with a
//! sharp slap; the arrow into wood is a hard knock and the shaft's buzzing quiver for 0.2-0.4 s.

use super::{blend, bp_norm, fold, instance_seed, pitch_ratio, smoothstep, strike_params, Creak, Crunch, Life, Stage, Thump, Whoosh};
use crate::blocks::{mix_seed, BLOCK};
use crate::dsp::size_scale;
use crate::filter::{FilterMode, Svf};
use crate::generators::materials::{Strike, StrikeParams};
use crate::math::{Rng, PI, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// bow
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A bow: draw creak, release thrum and the arrow leaving.
    BowParams / BowParamId {
        creak: "draw/creak" = 1.0, GAIN;
        rub: "draw/string_rub" = 1.0, GAIN;
        thrum: "release/thrum" = 1.0, GAIN;
        slap: "release/slap" = 1.0, GAIN;
        whoosh: "release/arrow_whoosh" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.1, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Bow {
    sr: f32,
    rng: Rng,
    noise: Noise,
    creak: Creak,
    rub: Svf,
    /// The draw as the bow feels it (follows the input), and its value a moment ago.
    held: f32,
    recent: f32,
    /// The release: string harmonics, limb thwack, slap, arrow whoosh.
    string_hz: f32,
    string_env: f32,
    string_k: f32,
    phase: f32,
    thwack: Thump,
    slap: Crunch,
    slap_bp: Svf,
    arrow: Whoosh,
    arrow_t: f32,
    arrow_level: f32,
    arrow_pan: f32,
    stage: Stage,
}

impl Bow {
    fn release(&mut self, power: f32, size: f32, p: &BowParams) {
        let sr = self.sr;
        let v = p.variation;
        let a = power.clamp(0.0, 1.0);
        if a < 0.05 {
            return;
        }
        let big = size_scale(size).sqrt();
        self.string_hz = 85.0 / big * (1.0 + 0.06 * v * self.rng.next_bipolar());
        self.string_env = a * p.thrum * 0.5;
        self.string_k = (-6.91 / ((0.12 + 0.1 * size) * sr)).exp();
        self.thwack.hit(a * p.thrum * 0.6, 55.0 / big, 30.0 / big, 0.09, sr);
        self.slap.hit(a * p.slap * 0.45, 0.02, 5000.0, sr);
        self.arrow_t = 0.0;
        self.arrow_level = a.powf(1.5) * p.whoosh;
        self.arrow_pan = 0.4 * self.rng.next_bipolar();
        self.held = 0.0;
        self.recent = 0.0;
    }
}

impl Generator for Bow {
    type P = BowParams;
    const NAME: &'static str = "bow";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A bow: drive `draw` from 0 to 1 as the string is pulled (the limbs creak and the string rubs, more as the tension grows), \
        then drop it to 0 to loose the arrow (or call trigger()): the string's thrum, the limbs' thwack, a slap and the arrow whooshing away. \
        The release is as strong as the draw was.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "draw", default: 0.0, doc: "How far the string is drawn, 0 at rest .. 1 full draw. A sudden drop is the release" },
        InputSpec { name: "size", default: 0.5, doc: "0 a short bow (higher, snappier) .. 1 a longbow (lower, deeper thrum)" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = in your hands, 1 = far off" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, BowParams)> {
        vec![
            ("Longbow", BowParams { creak: 1.4, thrum: 1.3, ..Default::default() }),
            ("Shortbow", BowParams { creak: 1.0, thrum: 0.8, slap: 1.2, ..Default::default() }),
            ("Composite", BowParams { creak: 1.2, thrum: 1.1, slap: 1.3, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB0B0_0000);
        Bow {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            creak: Creak::new(seed ^ 3),
            rub: Svf::default(),
            held: 0.0,
            recent: 0.0,
            string_hz: 120.0,
            string_env: 0.0,
            string_k: 0.0,
            phase: 0.0,
            thwack: Thump::default(),
            slap: Crunch::default(),
            slap_bp: Svf::default(),
            arrow: Whoosh::default(),
            arrow_t: 10.0,
            arrow_level: 0.0,
            arrow_pan: 0.0,
            // A bow is heard a field away, not a valley away.
            stage: Stage { far_hz: 2500.0, ..Stage::new(sr) },
        }
    }

    fn snap(&mut self, x: &[f32], _p: &BowParams) {
        self.held = x[0];
        self.recent = x[0];
    }

    fn trigger(&mut self, x: &[f32], p: &BowParams) {
        let power = self.held.max(x[0]);
        self.release(power, x[1], p);
    }

    fn block(&mut self, x: &[f32], p: &BowParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &BowParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let (draw, size, distance) = (x[0].clamp(0.0, 1.0), x[1], x[2]);
        // The release: the draw falls away faster than any hand lets a string down.
        self.recent += (self.held - self.recent) * (1.0 - (-dt / 0.06).exp());
        if self.recent > 0.2 && draw < self.recent - 0.25 && draw < 0.5 * self.recent {
            let power = self.recent;
            self.release(power, size, p);
        }
        let prev = self.held;
        self.held += (draw - self.held) * (1.0 - (-dt / 0.02).exp());
        let speed = ((self.held - prev).max(0.0) / dt).min(6.0);
        let tension = self.held * self.held;
        let big = size_scale(size).sqrt();
        // Limbs creak at a rate that follows how fast they bend, higher as they tighten.
        self.creak.tune((240.0 + 120.0 * tension) / big, 0.05, sr);
        // Held at full draw the limbs still strain: the archer's arm trembles and they tick.
        let creak_rate = (6.0 + 70.0 * speed) * (0.3 + tension) + 170.0 * tension * tension;
        let creak_amp = p.creak * 0.018 * (0.2 + tension) * smoothstep(0.0, 0.05, self.held) * (0.2 + speed.min(1.0) + 5.5 * tension * tension);
        self.rub.set(FilterMode::BandPass, 900.0 + 900.0 * tension, 0.3, sr);
        let krub = bp_norm(0.3) * p.rub * 0.02 * (speed.min(2.0) * 0.5) * (0.3 + tension);
        self.slap_bp.set(FilterMode::BandPass, 1600.0, 0.2, sr);
        // The arrow leaving: a whoosh that falls in pitch and level as it flies off.
        let at = self.arrow_t;
        let fall = (-at / 0.12).exp();
        self.arrow.set((1300.0 * (0.4 + 0.6 * fall)).max(300.0), 0.4, 1900.0 * (0.5 + 0.5 * fall), 0.85, sr);
        self.stage.set(distance, p.room, 0.8, p.width, sr);
        let ks = bp_norm(0.2);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let w = self.noise.white();
            let mut m = self.creak.tick(creak_rate, creak_amp, 0.5, 0.15, sr) + self.rub.tick(w) * krub;
            // The string: a few harmonics with a sharp onset, the upper ones dying first.
            if self.string_env > 1e-5 {
                self.phase = (self.phase + self.string_hz / sr).fract();
                let ph = TAU * self.phase;
                let e = self.string_env;
                m += e * (ph.sin() + 0.5 * (2.0 * ph).sin() * e.sqrt() + 0.3 * (3.0 * ph).sin() * e);
                self.string_env *= self.string_k;
            }
            m += self.thwack.tick(sr) + self.slap_bp.tick(self.slap.tick(w)) * ks;
            let mut s = 0.0;
            if self.arrow_level > 0.0 {
                let t = self.arrow_t;
                self.arrow_t += 1.0 / sr;
                let e = smoothstep(0.0, 0.02, t) * (-t / 0.11).exp() * self.arrow_level * 0.5;
                let y = self.arrow.tick(self.noise.white(), e, 0.6);
                m += y;
                s += y * self.arrow_pan * smoothstep(0.0, 0.3, t);
                if t > 1.0 {
                    self.arrow_level = 0.0;
                }
            }
            let (a, b) = self.stage.tick(m, s);
            *l = a * p.gain;
            *r = b * p.gain;
        }
        self.creak.end_block();
    }
}

// ---------------------------------------------------------------------------------------------
// arrow_hit
// ---------------------------------------------------------------------------------------------

model_params! {
    /// An arrow arriving.
    ArrowParams / ArrowParamId {
        knock: "hit/knock" = 1.0, GAIN;
        quiver: "hit/quiver" = 1.0, GAIN;
        quiver_hz: "hit/quiver_hz" = 70.0, crate::params::exp(20.0, 200.0);
        whoosh: "flyby/level" = 1.0, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.12, UNIT;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct ArrowHit {
    pr: f32,
    sr: f32,
    rng: Rng,
    noise: Noise,
    wood: Strike,
    pw: StrikeParams,
    buf: [f32; BLOCK],
    thump: Thump,
    crunch: Crunch,
    crunch_lp: Svf,
    straw: Svf,
    straw_env: f32,
    straw_k: f32,
    quiver_env: f32,
    quiver_k: f32,
    quiver_ph: f32,
    quiver_hz: f32,
    buzz: Svf,
    fly: Whoosh,
    stage: Stage,
    life: Life,
    lead: f32,
    fly_level: f32,
    hit: bool,
    target: [f32; 3],
    force: f32,
    pan: f32,
}

impl Generator for ArrowHit {
    type P = ArrowParams;
    const NAME: &'static str = "arrow_hit";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "An arrow arriving: into wood (a hard knock and the shaft's buzzing quiver), earth (a dull thud and spray of soil) or a \
        straw target (a soft thump and rustle), optionally after its whoosh flying in (`flyby`, which delays the hit by up to 0.25 s). trigger() per arrow.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "force", default: 0.8, doc: "Arrow speed: 0 a lob .. 1 a full-draw shot" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off" },
        InputSpec { name: "target", default: 0.0, doc: "What it hits: 0 wood (a post, a door, a tree), 0.5 earth, 1 a straw target or a sack" },
        InputSpec { name: "flyby", default: 0.0, doc: "0 just the hit .. 1 the arrow's whoosh comes in first (from a shooter far off)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ArrowParams)> {
        vec![
            ("Bolt", ArrowParams { quiver: 0.5, quiver_hz: 110.0, knock: 1.3, ..Default::default() }),
            ("Long quiver", ArrowParams { quiver: 1.6, quiver_hz: 50.0, ..Default::default() }),
        ]
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pr = pitch_ratio(ratio);
        self.wood.set_pitch_ratio(self.pr);
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xA770_0000);
        ArrowHit {
            sr,
            pr: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            wood: Strike::new(sr),
            pw: StrikeParams::default(),
            buf: [0.0; BLOCK],
            thump: Thump::default(),
            crunch: Crunch::default(),
            crunch_lp: Svf::default(),
            straw: Svf::default(),
            straw_env: 0.0,
            straw_k: 0.0,
            quiver_env: 0.0,
            quiver_k: 0.0,
            quiver_ph: 0.0,
            quiver_hz: 70.0,
            buzz: Svf::default(),
            fly: Whoosh::default(),
            stage: Stage::new(sr),
            life: Life::default(),
            lead: 0.0,
            fly_level: 0.0,
            hit: false,
            target: [1.0, 0.0, 0.0],
            force: 0.8,
            pan: 0.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ArrowParams) {
        // Inputs in the order the engine knows (force first, distance second), back to this code's order.
        let x = &[x[0], x[2], x[3], x[1]];
        let v = p.variation;
        self.force = x[0] * (1.0 + 0.12 * v * self.rng.next_bipolar());
        self.target = blend::<3>(x[1]);
        self.lead = 0.25 * x[2];
        self.fly_level = x[2] * p.whoosh * (0.4 + 0.6 * x[0]);
        self.hit = false;
        self.quiver_hz = p.quiver_hz * self.pr * (1.0 + 0.2 * v * self.rng.next_bipolar());
        self.pan = 0.6 * self.rng.next_bipolar();
        self.stage.set(x[3], p.room, 0.8, p.width, self.sr);
        self.life.start();
    }

    fn is_active(&self) -> bool {
        self.life.on
    }

    fn length(_p: &ArrowParams) -> Option<f32> {
        Some(1.5)
    }

    fn block(&mut self, x: &[f32], p: &ArrowParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &ArrowParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = 1.0 / sr;
        let t0 = self.life.t;
        if !self.hit && t0 >= self.lead {
            self.hit = true;
            let a = self.force;
            let [w, e, s] = self.target;
            // Wood: `strike`'s wood, hard, and the shaft quivering in it.
            if w > 0.05 {
                self.pw = strike_params(0.0, 0.8, p.variation);
                self.wood.trigger(&[a * w * p.knock, 0.0, 0.35, 1.0], &self.pw);
                self.quiver_env = a * w * p.quiver * 0.12;
                self.quiver_k = (-6.91 / ((0.25 + 0.15 * self.rng.next_f32()) * sr)).exp();
            }
            // Earth: a thud and a spray of soil.
            self.thump.hit(a * (0.35 * e + 0.25 * s + 0.08 * w), 95.0, 55.0, 0.1, sr);
            self.crunch.hit(a * (0.35 * e + 0.1 * w), 0.06 + 0.04 * e, 2500.0, sr);
            // Straw: a soft rustle.
            self.straw_env = a * s * 0.35;
            self.straw_k = (-6.91 / (0.12 * sr)).exp();
        }
        self.crunch_lp.set(FilterMode::BandPass, 900.0, 0.15, sr);
        self.straw.set(FilterMode::BandPass, 2600.0, 0.2, sr);
        self.buzz.set(FilterMode::BandPass, 1100.0, 0.3, sr);
        // The flyby: rising as it comes, the pitch falling as it passes.
        let u = if self.lead > 0.0 { (t0 / self.lead).min(1.2) } else { 2.0 };
        self.fly.set(1100.0 * (1.15 - 0.3 * u.min(1.0)), 0.45, 1700.0 * (1.15 - 0.3 * u.min(1.0)), 0.85, sr);
        if self.wood.is_active() {
            self.wood.block(&[], &self.pw, &mut self.buf[..n]);
        } else {
            self.buf[..n].fill(0.0);
        }
        let (kc, ks, kb) = (bp_norm(0.15), bp_norm(0.2), bp_norm(0.3));
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
            let t = t0 + i as f32 * dt;
            let w = self.noise.white();
            let mut m = self.buf[i] + self.thump.tick(sr) + self.crunch_lp.tick(self.crunch.tick(w)) * kc * 1.5;
            if self.straw_env > 1e-5 {
                // Straw: a burst of crackle, the stalks breaking.
                let c = if self.rng.next_f32() < 0.15 { self.rng.next_bipolar() } else { 0.0 };
                m += self.straw.tick(w + 3.0 * c) * ks * self.straw_env;
                self.straw_env *= self.straw_k;
            }
            if self.quiver_env > 1e-5 {
                // The shaft bends back and forth, buzzing against the wood each swing.
                self.quiver_ph = (self.quiver_ph + self.quiver_hz * dt).fract();
                let swing = (TAU * self.quiver_ph).sin();
                let rattle = swing.abs().powi(6) * self.noise.white();
                m += (self.buzz.tick(rattle) * kb * 1.5 + 0.25 * swing) * self.quiver_env;
                self.quiver_env *= self.quiver_k;
            }
            let mut s = 0.0;
            if self.fly_level > 0.0 && self.lead > 0.0 {
                let u = t / self.lead;
                let e = if u < 1.0 { u * u * u } else { (-(t - self.lead) / 0.03).exp() } * self.fly_level * 0.35;
                let y = self.fly.tick(self.noise.white(), e, 0.5);
                m += y;
                s += y * self.pan * (1.0 - u.min(1.0)) * PI / PI;
            }
            let (a, b) = self.stage.tick(m, s);
            *l = a * p.gain * 2.0;
            *r = b * p.gain * 2.0;
        }
        self.life.end_block(left, right, n as f32 * dt, self.lead + 0.05);
    }
}
