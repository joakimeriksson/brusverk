//! A rope bridge: the ropes creak where they are tied as the bridge sways, and every step knocks
//! a plank (`strike`'s wood modes, measured on a plank dropped on the ground), rattles a loose
//! one and stretches the ropes (a quick creak that rises in rate as the rope takes the weight).
//! A step also sets the bridge bouncing, so a running player makes it creak more.

use super::{instance_seed, smoothstep, wood_modes, Creak, Thump};
use crate::blocks::{mix_seed, OnePole};
use crate::generators::landscape::{ms_to_lr, PieceMode, Pieces};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

model_params! {
    /// A rope bridge: rope creak and sway, a plank knock and rope stretch per step.
    RopeBridgeParams / RopeBridgeParamId {
        creak: "creak/level" = 0.8, GAIN;
        creak_hz: "creak/body_hz" = 300.0, exp(120.0, 900.0);
        rate: "creak/slips_per_s" = 18.0, exp(4.0, 120.0);
        sway_hz: "sway/hz" = 0.6, exp(0.2, 2.0);
        plank: "plank/level" = 1.0, GAIN;
        plank_hz: "plank/hz" = 700.0, exp(200.0, 2000.0);
        loose: "plank/loose" = 0.5, UNIT;
        stretch: "rope/stretch" = 0.7, GAIN;
        variation: "shape/variation" = 0.6, UNIT;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const BRIDGE_LEVEL: f32 = 0.42;

pub struct RopeBridge {
    sr: f32,
    rng: Rng,
    noise: Noise,
    /// The two hand ropes, left and right, creak on their own.
    creak: [Creak; 2],
    planks: Pieces<8>,
    wood: [PieceMode; 6],
    bend: Thump,
    sway: f32,
    bounce: f32,
    /// Rope stretch after a step: drive and how far into it.
    stretch: f32,
    stretch_t: f32,
    last_step: bool,
    hp: OnePole,
    s: [f32; 2],
    bphase: f32,
}

impl RopeBridge {
    fn step(&mut self, load: f32, p: &RopeBridgeParams) {
        let sr = self.sr;
        let v = p.variation;
        let amp = (0.45 + 0.55 * load) * p.plank;
        // Every plank is its own: a slightly different pitch and place.
        let hz = p.plank_hz * (1.0 + 0.25 * v * self.rng.next_bipolar()) * (1.0 - 0.15 * load);
        let pan = 0.5 * self.rng.next_bipolar();
        let wood = self.wood;
        self.planks.spawn(0.0, hz, &wood, 0.8, amp, pan, sr);
        // A loose plank clacks against its neighbour a moment later, and sometimes again.
        if self.rng.next_f32() < 0.35 + 0.6 * p.loose {
            let d = 0.025 + 0.05 * self.rng.next_f32();
            self.planks.spawn(d, hz * self.rng.range(1.3, 1.7), &wood, 0.5, amp * (0.25 + 0.35 * p.loose), pan, sr);
            if self.rng.next_f32() < p.loose * 0.6 {
                self.planks.spawn(d * 2.2, hz * self.rng.range(1.3, 1.7), &wood, 0.4, amp * 0.15, pan, sr);
            }
        }
        // The deck gives: a soft, low bend under the foot.
        self.bend.hit(0.35 * amp, 120.0, 70.0, 0.12, sr);
        self.bounce = (self.bounce + 0.5 + 0.5 * load).min(1.5);
        self.stretch = (self.stretch + 0.6 + 0.4 * load).min(1.2);
        self.stretch_t = 0.0;
    }
}

impl Generator for RopeBridge {
    type P = RopeBridgeParams;
    const NAME: &'static str = "rope_bridge";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A rope bridge: ropes creaking as it sways, and per step a wooden plank knock, a loose plank's rattle and the ropes stretching under the weight. Trigger (or raise `step`) on every footfall.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "step", default: 0.0, doc: "A footfall on every rise above 0.5 (or call trigger())" },
        InputSpec { name: "sway", default: 0.3, doc: "How much the bridge swings, 0 still .. 1 swinging hard" },
        InputSpec { name: "load", default: 0.5, doc: "Weight on the bridge, 0 empty .. 1 heavy (deeper planks, faster creak)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, RopeBridgeParams)> {
        vec![
            ("Old and loose", RopeBridgeParams { loose: 0.9, creak: 1.1, rate: 14.0, plank_hz: 600.0, ..Default::default() }),
            ("Sturdy", RopeBridgeParams { loose: 0.1, creak: 0.7, plank_hz: 520.0, stretch: 0.3, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB41D_0000);
        RopeBridge {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            creak: [Creak::new(seed ^ 3), Creak::new(seed ^ 4)],
            planks: Pieces::new(),
            wood: wood_modes(),
            bend: Thump::default(),
            sway: 0.0,
            bounce: 0.0,
            stretch: 0.0,
            stretch_t: 1.0,
            last_step: false,
            hp: OnePole::default(),
            s: [0.3, 0.5],
            bphase: 0.0,
        }
    }

    fn snap(&mut self, x: &[f32], _p: &RopeBridgeParams) {
        self.s = [x[1], x[2]];
        self.last_step = x[0] > 0.5;
    }

    fn trigger(&mut self, x: &[f32], p: &RopeBridgeParams) {
        self.step(x[2], p);
    }

    fn block(&mut self, x: &[f32], p: &RopeBridgeParams, out: &mut [f32]) {
        let mut side = [0.0f32; crate::blocks::BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &RopeBridgeParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        ms_to_lr(left, right);
    }
}

impl RopeBridge {
    fn render(&mut self, x: &[f32], p: &RopeBridgeParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let up = x[0] > 0.5;
        if up && !self.last_step {
            self.step(x[2], p);
        }
        self.last_step = up;
        let k = 1.0 - (-dt / 0.1).exp();
        self.s[0] += (x[1] - self.s[0]) * k;
        self.s[1] += (x[2] - self.s[1]) * k;
        let load = self.s[1];
        for c in self.creak.iter_mut() {
            c.tune(p.creak_hz * (1.0 + 0.1 * load), 0.06, sr);
        }
        // The rope slips where it rubs, fastest through the middle of each sway.
        let amp_sway = (self.s[0] + 0.6 * self.bounce).min(1.4);
        let b0 = self.bounce;
        self.bounce *= (-dt / 0.6).exp();
        self.stretch_t += dt;
        let st0 = self.stretch;
        self.stretch *= (-dt / 0.18).exp();
        let rate = p.rate * (0.5 + 1.2 * load) * (0.7 + 0.5 * amp_sway);
        let stretch_rate = p.rate * (1.0 + 2.5 * (self.stretch_t / 0.15).min(1.0)) * (0.6 + 0.8 * load);
        let inc = p.sway_hz / sr;
        let bounce_rate = 2.2 / sr;
        let level = p.creak * 0.32;
        let g = p.gain * BRIDGE_LEVEL;
        for i in 0..n {
            let u = i as f32 / n as f32;
            self.sway += inc;
            if self.sway >= 1.0 {
                self.sway -= 1.0;
            }
            let ph = TAU * self.sway;
            // Speed of each rope's sway: the ropes swing in opposite phase, and a step's bounce
            // adds a faster wobble.
            let bo = b0 + (self.bounce - b0) * u;
            self.bphase = (self.bphase + bounce_rate).fract();
            let bph = TAU * self.bphase;
            let vl = (ph.cos().abs() * self.s[0] + bo * 0.5 * bph.sin().abs()).min(1.3);
            let vr = ((ph + 1.3).cos().abs() * self.s[0] + bo * 0.5 * (bph + 1.0).sin().abs()).min(1.3);
            let cl = smoothstep(0.15, 0.6, vl * (0.35 + 0.65 * load));
            let cr = smoothstep(0.15, 0.6, vr * (0.35 + 0.65 * load));
            let st = st0 + (self.stretch - st0) * u;
            let l = self.creak[0].tick(rate * (0.8 + 0.4 * vl) + stretch_rate * st, level * (cl + st * p.stretch).min(1.0), 0.5, 0.3, sr);
            let r = self.creak[1].tick(rate * (0.85 + 0.4 * vr) + stretch_rate * st * 0.8, level * (cr + 0.7 * st * p.stretch).min(1.0), 0.5, 0.3, sr);
            let (pm, ps) = self.planks.tick();
            let thud = self.bend.tick(sr);
            let wn = self.noise.white() * 0.002 * self.s[0];
            mid[i] = (self.hp.hp(l + r, 0.02) * 0.7 + pm * 0.5 + thud + wn) * g;
            side[i] = ((l - r) * 0.5 + ps * 0.5) * width * g;
        }
        self.planks.end_block();
        for c in self.creak.iter_mut() {
            c.end_block();
        }
    }
}
