//! A heavy stone door or slab grinding open, with a thud when it stops.
//!
//! Measured on CC0 recordings: a heavy stone door opening (PostProdDog 578491) and a heavy stone
//! dragged (CheatinSloth 738784) sit low (log-centroid 160-270 Hz, loudest at 125 Hz, 1-4 kHz
//! 5-20 dB down) and judder: stick-slip of stone on stone, a few to ~25 slips a second, each a
//! knock of the stone's low modes with grit after it.

use super::{instance_seed, smoothstep, Creak, Crunch, Thump};
use crate::blocks::{hz_coef, mix_seed, Brown, OnePole, SlowNoise};
use crate::dsp::{size_scale, Air};
use crate::filter::{FilterMode, Svf};
use crate::generators::landscape::{stone_modes, PieceMode, Pieces};
use crate::math::{soft_clip, Rng};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// Stone door
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A heavy stone door or slab sliding: stick-slip judder, grit, rumble; a thud as it stops.
    StoneDoorParams / StoneDoorParamId {
        grind: "grind/level" = 1.0, GAIN;
        rate: "grind/slips_per_s" = 110.0, exp(5.0, 400.0);
        judder: "grind/judder" = 0.75, UNIT;
        judder_hz: "grind/judder_hz" = 9.0, exp(1.0, 40.0);
        body_hz: "grind/body_hz" = 50.0, exp(25.0, 600.0);
        grit: "grit/level" = 0.5, GAIN;
        rumble: "rumble/level" = 0.3, GAIN;
        thud: "thud/level" = 1.0, GAIN;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const DOOR_LEVEL: f32 = 0.8;

pub struct StoneDoor {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    creak: Creak,
    grit_bp: Svf,
    grit_env: OnePole,
    rumble_lp: [Svf; 2],
    thump: Thump,
    crunch: Crunch,
    rocks: Pieces<6>,
    stone: [PieceMode; 6],
    dust: Crunch,
    s: [f32; 3],
    /// Seconds it has been moving (a door that barely moved does not slam).
    moving: f32,
    lump: SlowNoise,
    air: Air,
    jph: f32,
}

impl StoneDoor {
    fn slam(&mut self, amount: f32, p: &StoneDoorParams) {
        let sr = self.sr;
        let big = size_scale(self.s[1]).sqrt();
        let a = amount * p.thud;
        self.thump.hit(a, 75.0 / big, 42.0 / big, 0.5 * big, sr);
        self.crunch.hit(a * 0.5, 0.05, 1200.0, sr);
        let stone = self.stone;
        for k in 0..3 {
            let hz = 320.0 / big * self.rng.range(0.8, 1.25);
            self.rocks.spawn(0.004 * k as f32, hz, &stone, 0.7, a * (0.5 - 0.12 * k as f32), 0.0, sr);
        }
        self.dust.hit(a * 0.12, 0.6, 3000.0, sr);
    }
}

impl Generator for StoneDoor {
    type P = StoneDoorParams;
    const NAME: &'static str = "stone_door";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A heavy stone door or slab grinding along stone: slow stick-slip judder, grit and a low rumble while `move` is up, and a heavy thud with dust when it stops (or on trigger()).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "move", default: 0.0, doc: "Sliding speed, 0 still .. 1 fast; a stop after moving lands the thud" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small slab .. 1 a great door (lower, slower judder)" },
        InputSpec { name: "distance", default: 0.2, doc: "0 right here .. 1 far off" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, StoneDoorParams)> {
        vec![
            ("Sliding slab", StoneDoorParams { rate: 170.0, judder_hz: 14.0, body_hz: 70.0, grit: 0.8, rumble: 0.2, ..Default::default() }),
            ("Great door", StoneDoorParams { rate: 75.0, judder_hz: 6.0, body_hz: 38.0, rumble: 0.5, thud: 1.3, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xD002_0000);
        StoneDoor {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            creak: Creak::new(seed ^ 3),
            grit_bp: Svf::default(),
            grit_env: OnePole::default(),
            rumble_lp: [Svf::default(); 2],
            thump: Thump::default(),
            crunch: Crunch::default(),
            rocks: Pieces::new(),
            stone: stone_modes(),
            dust: Crunch::default(),
            s: [0.0, 0.5, 0.2],
            moving: 0.0,
            lump: SlowNoise::new(seed ^ 4),
            air: Air::default(),
            jph: 0.0,
        }
    }

    fn snap(&mut self, x: &[f32], _p: &StoneDoorParams) {
        self.s = [x[0], x[1], x[2]];
    }

    fn trigger(&mut self, _x: &[f32], p: &StoneDoorParams) {
        self.slam(1.0, p);
    }

    fn block(&mut self, x: &[f32], p: &StoneDoorParams, out: &mut [f32]) {
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        let k = 1.0 - (-dt / 0.08).exp();
        let m0 = self.s[0];
        for (s, &v) in self.s.iter_mut().zip(x) {
            *s += (v - *s) * k;
        }
        let (mv, size, distance) = (self.s[0], self.s[1], self.s[2]);
        if mv > 0.08 {
            self.moving += dt;
        } else if self.moving > 0.0 {
            if self.moving > 0.25 && x[0] < 0.05 {
                self.slam(0.5 + 0.5 * m0.max(0.3).min(1.0), p);
            }
            if x[0] < 0.05 {
                self.moving = 0.0;
            }
        }
        let big = size_scale(size).sqrt();
        self.creak.tune(p.body_hz / big, 0.12 * big, sr);
        let lump = (0.7 * self.lump.advance(1.2, dt)).exp2();
        let (e0, e1) = (smoothstep(0.0, 0.2, m0), smoothstep(0.0, 0.2, mv));
        // Heavy stone: the slips are fast enough to groan at a pitch (the recording's ladder of
        // harmonics ~180 Hz apart), and the push judders: grip and release a few times a second.
        self.jph = (self.jph + p.judder_hz * (0.7 + 0.6 * mv) * dt * (1.0 + 0.3 * self.rng.next_bipolar())).fract();
        let jud = 1.0 - p.judder * (0.5 + 0.5 * (core::f32::consts::TAU * self.jph).sin());
        let rate = p.rate * (0.6 + 0.6 * mv) / big * (0.8 + 0.2 * jud) * lump.powf(0.2);
        self.grit_bp.set(FilterMode::BandPass, 1400.0 / big.sqrt(), 0.1, sr);
        for f in self.rumble_lp.iter_mut() {
            f.set(FilterMode::LowPass, 140.0 / big, 0.2, sr);
        }
        self.air.set(distance, 16000.0, 600.0, 1.0 - 0.7 * distance, sr);
        let gc = hz_coef(30.0, sr);
        let g = p.gain * DOOR_LEVEL;
        for (i, o) in out.iter_mut().enumerate() {
            let e = e0 + (e1 - e0) * i as f32 / n as f32;
            let c = self.creak.tick(rate, p.grind * 0.3 * e * jud, 0.12, 0.0, sr);
            let w = self.noise.white();
            // Grit follows the judder: louder right after each slip.
            let ge = self.grit_env.lp(c.abs() * 6.0, gc);
            let grit = self.grit_bp.tick(w) * (0.3 + ge).min(1.5) * p.grit * e * 0.8;
            let r = { let a = self.rumble_lp[0].tick(self.brown.tick(w)); self.rumble_lp[1].tick(a) };
            let rum = r * p.rumble * 0.6 * e * (0.85 + 0.15 * lump);
            let (rm, _) = self.rocks.tick();
            let y = soft_clip((c + rum + self.thump.tick(sr)) * 0.9) * 1.1 + grit + self.crunch.tick(w) + rm + self.dust.tick(self.noise.white()) * 0.3;
            *o = self.air.tick(y) * g;
        }
        self.rocks.end_block();
        self.creak.end_block();
    }
}
