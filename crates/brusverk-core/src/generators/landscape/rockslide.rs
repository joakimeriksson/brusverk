//! A rockslide or avalanche: many impacts with power-law sizes (the `strike` generator's stone
//! modes, fed by power-law dust) over the rumble of the moving mass.
//!
//! Measured on CC0 recordings: a slow, blocky rockslide (betchkal 500638) is 14 impacts a second
//! standing 6 dB out of the bed (4.5 a second by 12 dB), sizes with a power-law tail (CCDF slope
//! -1.45), loudest at 1 kHz with the big blocks' thumps at 63 Hz; a landslide (craigsmith 438683)
//! is mostly the rumble, loudest at 125-250 Hz.

use super::{instance_seed, stone_modes, Burst, PieceMode, Pieces};
use crate::blocks::{mix_seed, Brown, OnePole, SlowNoise, BLOCK};
use crate::dsp::{size_scale, Air, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::math::{soft_clip, Rng};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

model_params! {
    /// A rockslide: impacts (stone modes, power-law sizes), the grind of gravel, and the rumble
    /// of the mass; it builds, runs and dies away.
    RockslideParams / RockslideParamId {
        length: "slide/length_s" = 6.0, lin(1.0, 20.0);
        rate: "rocks/per_second" = 30.0, exp(1.0, 150.0);
        skew: "rocks/size_skew" = 2.5, lin(0.5, 5.0);
        rock_hz: "rocks/hz" = 1100.0, exp(100.0, 4000.0);
        rocks: "rocks/level" = 1.0, GAIN;
        gravel: "gravel/level" = 0.6, GAIN;
        rumble: "rumble/level" = 0.8, GAIN;
        rumble_hz: "rumble/hz" = 140.0, exp(30.0, 600.0);
        variation: "shape/variation" = 0.5, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const ROCKSLIDE_LEVEL: f32 = 0.7;

pub struct Rockslide {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    dust: PowerDust,
    rocks: Pieces<16>,
    stone: [PieceMode; 6],
    click: Burst,
    click_lp: Svf,
    gravel_bp: Svf,
    gravel_dust: PowerDust,
    gravel: f32,
    gravel_hp: OnePole,
    rumble_lp: [Svf; 2],
    lump: SlowNoise,
    air: Air,
    t: f32,
    len: f32,
    end: f32,
    power: f32,
    size: f32,
    pitch: f32,
}

impl Rockslide {
    fn max_len(p: &RockslideParams) -> f32 {
        p.length * 1.3 * (1.0 + 0.3 * p.variation) + 2.5
    }

    /// The slide's intensity over time: builds over ~15 %, runs, dies away over the last half.
    fn shape(&self, t: f32) -> f32 {
        let u = t / self.len;
        if !(0.0..=1.0).contains(&u) {
            return 0.0;
        }
        let rise = (u / 0.15).min(1.0);
        let fall = ((1.0 - u) / 0.55).min(1.0);
        rise * rise * fall * fall
    }

    fn render(&mut self, p: &RockslideParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        if self.t < 0.0 {
            mid.iter_mut().chain(side.iter_mut()).for_each(|s| *s = 0.0);
            return;
        }
        let dt = n as f32 / sr;
        let (e0, e1) = (self.shape(self.t), self.shape(self.t + dt));
        let lump = (0.8 * self.lump.advance(2.5, dt)).exp2();
        let rate = p.rate * (0.4 + 0.6 * self.power) * e1 * lump;
        let scale = size_scale(self.size);
        let stone = self.stone;
        self.click_lp.set(FilterMode::LowPass, 3000.0 * self.pitch, 0.1, sr);
        self.gravel_bp.set(FilterMode::BandPass, 1800.0 * self.pitch, 0.05, sr);
        for f in self.rumble_lp.iter_mut() {
            f.set(FilterMode::LowPass, p.rumble_hz * self.pitch / scale.sqrt(), 0.2, sr);
        }
        let gravel_p = 1500.0 * e1 / sr;
        let gravel_k = (-1.0 / (0.0006 * sr)).exp();
        let rumble = p.rumble * (0.5 + 0.5 * self.power) * 0.7;
        for i in 0..n {
            let e = e0 + (e1 - e0) * i as f32 / n as f32;
            // Impacts: power-law sizes; a big block is lower, rings longer and thumps.
            let a = self.dust.tick(rate / sr, p.skew);
            if a > 0.0 {
                let hz = p.rock_hz * self.pitch / scale * (-2.0 * a).exp2() * self.rng.range(0.8, 1.25);
                let pan = 0.9 * self.rng.next_bipolar();
                self.rocks.spawn(0.0, hz, &stone, 0.5 + a, p.rocks * (0.1 + 0.9 * a) * 0.8, pan, sr);
                self.click.hit(p.rocks * a * 0.4, 0.0005, 0.01 + 0.04 * a, sr);
            }
            let g = self.gravel_dust.tick(gravel_p, 3.0);
            if g > 0.0 {
                self.gravel += g * if self.rng.next_u32() & 1 == 0 { 1.0 } else { -1.0 };
            }
            self.gravel *= gravel_k;
            let w = self.noise.white();
            let (rm, rs) = self.rocks.tick();
            let r = self.rumble_lp[0].tick(self.brown.tick(w));
            let low = self.rumble_lp[1].tick(r) * e * lump * rumble;
            let grit = self.gravel_hp.hp(self.gravel, 0.3) * p.gravel * 1.5 + self.gravel_bp.tick(w) * e * p.gravel * 0.15;
            let y = soft_clip((rm + self.click_lp.tick(w) * self.click.tick() + grit + low) * 0.8) * 1.25;
            mid[i] = self.air.tick(y) * p.gain * ROCKSLIDE_LEVEL;
            side[i] = rs * width * p.gain * ROCKSLIDE_LEVEL * 0.8;
        }
        self.rocks.end_block();
        self.click.quiet();
        self.t += dt;
        if self.t > self.end {
            self.t = -1.0;
        }
    }
}

impl Generator for Rockslide {
    type P = RockslideParams;
    const NAME: &'static str = "rockslide";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A rockslide or avalanche: impacts of rocks with power-law sizes, the grind of gravel and the rumble of the moving mass, building, running and dying away.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "A trickle of stones .. a whole slope coming down: level, density, length" },
        InputSpec { name: "distance", default: 0.3, doc: "0 right beside it .. 1 across the valley (a dull roar)" },
        InputSpec { name: "size", default: 0.5, doc: "0 gravel and pebbles .. 1 house-sized blocks (lower, longer)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, RockslideParams)> {
        vec![
            ("Scree trickle", RockslideParams { length: 3.0, rate: 8.0, rock_hz: 1500.0, rumble: 0.2, gravel: 0.9, ..Default::default() }),
            ("Snow avalanche", RockslideParams { length: 12.0, rate: 6.0, rocks: 0.3, gravel: 1.0, rumble: 1.0, rumble_hz: 220.0, ..Default::default() }),
            ("Landslide", RockslideParams { length: 14.0, rate: 30.0, rock_hz: 400.0, rumble: 1.0, rumble_hz: 110.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5C7E_0000);
        Rockslide {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            dust: PowerDust::new(seed ^ 3),
            rocks: Pieces::new(),
            stone: stone_modes(),
            click: Burst::default(),
            click_lp: Svf::default(),
            gravel_bp: Svf::default(),
            gravel_dust: PowerDust::new(seed ^ 4),
            gravel: 0.0,
            gravel_hp: OnePole::default(),
            rumble_lp: [Svf::default(); 2],
            lump: SlowNoise::new(seed ^ 5),
            air: Air::default(),
            t: -1.0,
            len: 1.0,
            end: 0.0,
            power: 1.0,
            size: 0.5,
            pitch: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &RockslideParams) {
        let (power, distance, size) = (x[0], x[1], x[2]);
        self.power = power;
        self.size = size;
        self.len = p.length * (0.5 + 0.5 * power) * (0.7 + 0.6 * size) * (1.0 + 0.3 * p.variation * self.rng.next_bipolar());
        self.len = self.len.min(p.length * 1.3 * (1.0 + 0.3 * p.variation));
        self.air.set(distance, 18000.0, 900.0, (1.0 - 0.7 * distance) * (0.35 + 0.65 * power), self.sr);
        self.air.reset();
        self.t = 0.0;
        self.end = self.len + 2.0;
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &RockslideParams) -> Option<f32> {
        Some(Self::max_len(p))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &RockslideParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &RockslideParams, left: &mut [f32], right: &mut [f32]) {
        self.render(p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}
