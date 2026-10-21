//! A rolling stone ball (the temple boulder): a low rumble, a thump every time one of its flat
//! faces comes round (so the thumps keep time with the speed: rotations a second = speed /
//! circumference), pebbles kicked up and the ground shaking under it.
//!
//! Measured on CC0 recordings: a bowling ball rolling (driftworks 128969, ZusIsKing 766870) sits
//! at 63-250 Hz with a log-centroid of 125-170 Hz, 500 Hz already 15 dB down, the roll's lumps
//! at ~5.7 a second; a large rock rolling down a hill (craigsmith 438687) adds the crunch of the
//! ground and stones (log-centroid ~620 Hz, flat 125 Hz-4 kHz within 7 dB). The boulder sits
//! between: low and heavy, with a crunchy top that distance takes away first. Close up it gains
//! sub-bass (the ground shaking), so an approach feels big.

use super::{instance_seed, smoothstep, Crunch, Thump};
use crate::blocks::{hz_coef, mix_seed, Brown, OnePole, SlowNoise, BLOCK};
use crate::dsp::{size_scale, Air, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::generators::landscape::{ms_to_lr, stone_modes, PieceMode, Pieces};
use crate::math::{soft_clip, Rng};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, int, GAIN, UNIT};

/// Most flat faces a boulder has.
const MAX_FACES: usize = 8;

model_params! {
    /// A rolling stone ball: rumble, a thump per flat face, pebbles, ground shake.
    BoulderParams / BoulderParamId {
        top_speed: "roll/top_speed_ms" = 7.0, exp(1.0, 30.0);
        diameter: "roll/diameter_m" = 2.0, exp(0.3, 6.0);
        faces: "roll/faces" = 3.0, int(1, MAX_FACES as i32);
        thump: "thump/level" = 1.0, GAIN;
        thump_hz: "thump/hz" = 55.0, exp(25.0, 160.0);
        rumble: "rumble/level" = 0.8, GAIN;
        rumble_hz: "rumble/hz" = 160.0, exp(40.0, 800.0);
        crunch: "crunch/level" = 1.0, GAIN;
        pebbles: "pebbles/level" = 0.6, GAIN;
        shake: "shake/level" = 0.8, GAIN;
        width: "space/width" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const BOULDER_LEVEL: f32 = 0.55;

pub struct Boulder {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    rumble_lp: [Svf; 2],
    crunch_bp: Svf,
    crunch_dust: PowerDust,
    shake_lp: [OnePole; 2],
    thump: Thump,
    hit: Crunch,
    stones: Pieces<6>,
    pebbles: Pieces<12>,
    stone: [PieceMode; 6],
    pebble_dust: PowerDust,
    air: Air,
    lump: SlowNoise,
    /// Rotation (0..1) and each face's height (how hard it lands).
    turn: f32,
    face: [f32; MAX_FACES],
    /// Envelope that the thumps leave on the rumble and the shake.
    after: f32,
    s: [f32; 3],
    /// Thumps so far (for tests).
    pub thumps: u32,
}

impl Generator for Boulder {
    type P = BoulderParams;
    const NAME: &'static str = "boulder";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A rolling stone ball: low rumble, a thump each time a flat face comes round (the rate follows the speed), pebbles kicked up and the ground shaking; it grows big and bass-heavy as it comes close.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.0, doc: "Rolling speed, 0 still .. 1 = roll/top_speed_ms" },
        InputSpec { name: "distance", default: 0.3, doc: "0 on top of the listener .. 1 far down the corridor (dull, quiet)" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small stone ball .. 1 a huge one (lower, slower thumps)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, BoulderParams)> {
        vec![
            ("Temple boulder", BoulderParams { diameter: 2.5, faces: 4.0, thump: 1.2, shake: 1.0, ..Default::default() }),
            ("Stone wheel", BoulderParams { diameter: 1.2, faces: 6.0, thump: 0.6, crunch: 0.4, pebbles: 0.3, rumble_hz: 250.0, ..Default::default() }),
            ("Rock ball", BoulderParams { diameter: 0.6, faces: 2.0, thump: 0.8, thump_hz: 90.0, rumble_hz: 400.0, shake: 0.2, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB01D_0000);
        let mut rng = Rng::new(mix_seed(seed ^ 1));
        // The faces are uneven, but the same every turn: a rolling rhythm, not a random one.
        let face = core::array::from_fn(|k| if k == 0 { 1.0 } else { rng.range(0.45, 0.95) });
        Boulder {
            sr,
            rng,
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            rumble_lp: [Svf::default(); 2],
            crunch_bp: Svf::default(),
            crunch_dust: PowerDust::new(seed ^ 3),
            shake_lp: [OnePole::default(); 2],
            thump: Thump::default(),
            hit: Crunch::default(),
            stones: Pieces::new(),
            pebbles: Pieces::new(),
            stone: stone_modes(),
            pebble_dust: PowerDust::new(seed ^ 4),
            air: Air::default(),
            lump: SlowNoise::new(seed ^ 5),
            turn: 0.0,
            face,
            after: 0.0,
            s: [0.0, 0.3, 0.5],
            thumps: 0,
        }
    }

    fn snap(&mut self, x: &[f32], _p: &BoulderParams) {
        self.s = [x[0], x[1], x[2]];
    }

    fn block(&mut self, x: &[f32], p: &BoulderParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &BoulderParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        ms_to_lr(left, right);
    }
}

impl Boulder {
    fn render(&mut self, x: &[f32], p: &BoulderParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        // A heavy ball has inertia: speed settles over ~0.15 s.
        let k = 1.0 - (-dt / 0.15).exp();
        let s0 = self.s[0];
        for (s, &v) in self.s.iter_mut().zip(x) {
            *s += (v - *s) * k;
        }
        let (speed, distance, size) = (self.s[0], self.s[1], self.s[2]);
        let scale = size_scale(size);
        let d = p.diameter * scale.sqrt();
        let v = speed * p.top_speed;
        let faces = (p.faces.round() as usize).clamp(1, MAX_FACES);
        let turn_inc = v / (core::f32::consts::PI * d) / sr;
        let near = 1.0 - distance;
        // Distance: the crunch and pebbles go first; up close the sub-bass grows.
        self.air.set(distance, 16000.0, 700.0, 1.0 - 0.7 * distance, sr);
        let big = scale.sqrt();
        let thump_hz = p.thump_hz / big.sqrt();
        let lump = (0.5 * self.lump.advance(1.5 + 3.0 * speed, dt)).exp2();
        for f in self.rumble_lp.iter_mut() {
            f.set(FilterMode::LowPass, p.rumble_hz * (0.6 + 0.6 * speed) / big.sqrt(), 0.15, sr);
        }
        self.crunch_bp.set(FilterMode::BandPass, 900.0 * (0.7 + 0.6 * speed), 0.05, sr);
        let shake_coef = hz_coef(45.0 / big.sqrt(), sr);
        let (e0, e1) = (smoothstep(0.0, 0.25, s0) * s0.sqrt(), smoothstep(0.0, 0.25, speed) * speed.sqrt());
        let rumble = p.rumble * 1.4 * big;
        let crunch_p = (250.0 * speed / sr).min(0.3);
        let crunch = p.crunch * 0.5;
        let pebble_p = 25.0 * speed * speed / sr;
        let shake = p.shake * (0.4 + 1.2 * near * near) * big;
        let stone = self.stone;
        let g = p.gain * BOULDER_LEVEL;
        for i in 0..n {
            let e = e0 + (e1 - e0) * i as f32 / n as f32;
            let before = self.turn;
            self.turn += turn_inc;
            if self.turn >= 1.0 {
                self.turn -= 1.0;
            }
            // A face lands when the turn passes one of the faces' angles.
            let (fa, fb) = ((before * faces as f32) as usize, (self.turn * faces as f32) as usize);
            if fa != fb && speed > 0.02 {
                let h = self.face[fb % faces] * (0.9 + 0.2 * self.rng.next_f32());
                let a = h * speed.sqrt() * p.thump;
                self.thump.hit(a * 0.9, thump_hz * 1.8, thump_hz, 0.35 * big, sr);
                self.hit.hit(a * 0.6, 0.03, 1500.0, sr);
                let hz = 260.0 / big * self.rng.range(0.85, 1.15);
                self.stones.spawn(0.0, hz, &stone, 0.6, a * 0.5, 0.2 * self.rng.next_bipolar(), sr);
                self.after = (self.after + a).min(2.0);
                self.thumps += 1;
            }
            self.after *= 0.99985;
            let w = self.noise.white();
            // Rumble: brown noise, low-passed twice, swelling with each landing.
            let r = { let a = self.rumble_lp[0].tick(self.brown.tick(w)); self.rumble_lp[1].tick(a) };
            let rum = r * rumble * e * lump * (0.7 + 0.5 * self.after);
            // Crunch of grit under it: sparse, power-law crackle through a mid band.
            let c = self.crunch_dust.tick(crunch_p, 2.5);
            let grit = self.crunch_bp.tick(w * (0.15 + 4.0 * c)) * crunch * e;
            // Pebbles kicked up.
            let pb = self.pebble_dust.tick(pebble_p, 2.0);
            if pb > 0.0 {
                let hz = self.rng.range(1500.0, 4000.0);
                self.pebbles.spawn(self.rng.range(0.0, 0.25), hz, &stone, 0.4, p.pebbles * (0.05 + 0.3 * pb), 0.9 * self.rng.next_bipolar(), sr);
            }
            let (sm, ss) = self.stones.tick();
            let (pm, ps) = self.pebbles.tick();
            let sub = { let a = self.shake_lp[0].lp(w, shake_coef); self.shake_lp[1].lp(a, shake_coef) * 9.0 * shake * e * (0.4 + 0.6 * self.after.min(1.0)) };
            let th = self.thump.tick(sr) * (0.6 + 0.6 * near);
            let body = soft_clip((rum + th + sub) * 0.9) * 1.1;
            let y = self.air.tick(body * (0.75 + 0.25 * near) + grit + self.hit.tick(w) + sm + pm);
            mid[i] = y * g;
            side[i] = (ss + ps) * width * g * (1.0 - 0.8 * distance);
        }
        self.stones.end_block();
        self.pebbles.end_block();
    }
}
