//! A geyser: a hot pool boiling between eruptions, and eruptions that surge, roar and rain
//! back down.
//!
//! Measured on CC0 recordings: a geyser in eruption (mariethompson 516934) surges every 6-10 s,
//! each surge swelling for 1.3-5 s and falling 20 dB over 4-7 s; at its height it is a broad
//! roar, within 4 dB from 125 Hz to 4 kHz (centroid 0.5-1.5 kHz), brightest as the water rains
//! back. A boiling hot spring between eruptions (tammarpokk 414762) peaks at 250-500 Hz and is
//! 13 dB down at 2 kHz: a swarm of bubbles.

use super::{instance_seed, Burst};
use crate::blocks::{mix_seed, SlowNoise, BLOCK};
use crate::dsp::{minnaert_hz, Air, Bubbles, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

model_params! {
    /// A geyser: the hot pool boiling, eruptions of surges (the jet's roar, chuffing, the water
    /// raining back, steam), a low whump as each surge breaks the surface.
    GeyserParams / GeyserParamId {
        pool: "pool/level" = 0.6, GAIN;
        boil: "pool/bubbles_per_second" = 150.0, exp(5.0, 800.0);
        jet: "jet/level" = 1.0, GAIN;
        surges: "jet/surges" = 4.0, lin(1.0, 12.0);
        surge_s: "jet/surge_s" = 5.0, lin(1.0, 15.0);
        chuff: "jet/chuff" = 0.5, UNIT;
        rain: "rain/level" = 0.7, GAIN;
        steam: "steam/level" = 0.5, GAIN;
        interval: "cycle/interval_s" = 40.0, exp(5.0, 600.0);
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const GEYSER_LEVEL: f32 = 0.8;

pub struct Geyser {
    sr: f32,
    rng: Rng,
    noise: [Noise; 2],
    /// The boiling pool, left and right of centre.
    bubbles: [Bubbles; 2],
    pool_lp: Svf,
    jet_hp: [Svf; 2],
    jet_lp: [Svf; 2],
    surge: Burst,
    steam: Burst,
    steam_hp: Svf,
    whump: Burst,
    whump_lp: Svf,
    rain_dust: PowerDust,
    rain: Burst,
    rain_bp: Svf,
    chuff: SlowNoise,
    /// Surges still to come in this eruption, seconds to the next, and to the next eruption.
    left: u32,
    next_surge: f32,
    next_eruption: f32,
    /// The jet's level a second ago: the water raining back follows it.
    fallback: f32,
    air: Air,
}

impl Geyser {
    fn erupt(&mut self, p: &GeyserParams) {
        self.left = (p.surges * self.rng.range(0.7, 1.3)).round().max(1.0) as u32;
        self.next_surge = 0.0;
    }

    fn render(&mut self, x: &[f32], p: &GeyserParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let (activity, distance) = (x[0], x[1]);
        if activity > 0.0 && self.left == 0 {
            // The next eruption comes sooner the more active the geyser.
            self.next_eruption -= dt * (0.2 + 2.0 * activity * activity);
            if self.next_eruption <= 0.0 {
                self.next_eruption = p.interval * self.rng.range(0.6, 1.4);
                self.erupt(p);
            }
        }
        if self.left > 0 {
            self.next_surge -= dt;
            if self.next_surge <= 0.0 {
                self.left -= 1;
                let a = p.jet * self.rng.range(0.6, 1.0);
                let len = p.surge_s * self.rng.range(0.7, 1.3);
                self.surge.hit(a, len * self.rng.range(0.25, 0.45), len, sr);
                self.whump.hit(a * 0.8, 0.02, 0.4, sr);
                self.steam.hit(p.steam * a, len * 0.6, len * 1.8, sr);
                self.next_surge = len * self.rng.range(0.9, 1.6);
            }
        }
        let jet_e = self.surge.env;
        self.fallback += (jet_e - self.fallback) * (1.0 - (-dt / 1.0).exp());
        let chuff = (p.chuff * 1.4 * self.chuff.advance(1.8, dt)).exp2();
        // Between eruptions the pool boils; during one it churns harder.
        let boil_p = p.boil * (0.3 + 0.7 * activity + 2.0 * jet_e) / sr;
        let rain_p = 900.0 * self.fallback / sr;
        for c in 0..2 {
            self.jet_hp[c].set(FilterMode::HighPass, 110.0, 0.0, sr);
            self.jet_lp[c].set(FilterMode::LowPass, 2000.0 + 2500.0 * jet_e.min(1.0), 0.0, sr);
        }
        self.pool_lp.set(FilterMode::LowPass, 700.0, 0.2, sr);
        self.steam_hp.set(FilterMode::HighPass, 3000.0, 0.1, sr);
        self.whump_lp.set(FilterMode::LowPass, 140.0, 0.4, sr);
        self.rain_bp.set(FilterMode::BandPass, 1800.0, 0.1, sr);
        self.air.set(distance, 16000.0, 1200.0, 1.0 - 0.4 * distance, sr);
        let pool = p.pool * (0.4 + 0.6 * activity);
        let stereo = width > 0.0;
        let norm = 1.0 / (1.0 + width * width).sqrt();
        let level = p.gain * GEYSER_LEVEL;
        for i in 0..n {
            if self.rng.next_f32() < boil_p {
                let r = 3.0 * 5.0f32.powf(self.rng.next_f32().powf(1.5));
                let a = pool * 0.8 * self.rng.next_f32().powi(2);
                let side = (self.rng.next_u32() & 1) as usize;
                self.bubbles[side].spawn(minnaert_hz(r), a, 0.05, 1.0, sr);
            }
            let ra = self.rain_dust.tick(rain_p, 2.5);
            if ra > 0.0 {
                self.rain.hit(ra * p.rain * 0.5, 0.0003, 0.006, sr);
            }
            // Squared, so a surge swells in softly instead of starting with a step.
            let e = self.surge.tick();
            let surge = e * e * chuff * 1.3;
            let mut ch = [0.0f32; 2];
            for (c, o) in ch.iter_mut().enumerate() {
                if c == 1 && !stereo {
                    break;
                }
                let v = self.noise[c].white();
                let pk = self.noise[c].pink() * 2.0;
                let j = self.jet_hp[c].tick(0.5 * (v + pk));
                *o = self.jet_lp[c].tick(j) * surge * 1.4;
            }
            let w = self.noise[0].white();
            let (ba, bb) = (self.bubbles[0].tick(), self.bubbles[1].tick());
            let y = ba + bb + self.pool_lp.tick(w) * pool * 0.2
                + self.steam_hp.tick(w) * self.steam.tick() * 0.25
                + self.whump_lp.tick(w) * self.whump.tick() * 0.8
                + self.rain_bp.tick(w) * self.rain.tick() * 2.0;
            let (m, s) = if stereo { (ch[0] * norm, ch[1] * width * norm) } else { (ch[0], 0.0) };
            mid[i] = self.air.tick(m + y) * level;
            side[i] = (s + 0.6 * (ba - bb) * width) * level;
        }
        for b in self.bubbles.iter_mut() {
            b.end_block(1e-5);
        }
        for b in [&mut self.surge, &mut self.steam, &mut self.whump, &mut self.rain] {
            b.quiet();
        }
    }
}

impl Generator for Geyser {
    type P = GeyserParams;
    const NAME: &'static str = "geyser";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A geyser: the hot pool boiling, and eruptions of surging, chuffing water jets raining back down, with steam. \
        trigger() starts an eruption now.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.3, doc: "0 a quiet hot pool (eruptions only on trigger) .. 1 erupting again and again" },
        InputSpec { name: "distance", default: 0.2, doc: "0 at the rim .. 1 across the basin" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, GeyserParams)> {
        vec![
            ("Hot spring", GeyserParams { jet: 0.0, rain: 0.0, steam: 0.3, pool: 1.0, boil: 300.0, ..Default::default() }),
            ("Great geyser", GeyserParams { surges: 7.0, surge_s: 8.0, interval: 90.0, rain: 1.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x6E75_0000);
        Geyser {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: [Noise::new(mix_seed(seed ^ 2)), Noise::new(mix_seed(seed ^ 3))],
            bubbles: [Bubbles::new(), Bubbles::new()],
            pool_lp: Svf::default(),
            jet_hp: [Svf::default(); 2],
            jet_lp: [Svf::default(); 2],
            surge: Burst::default(),
            steam: Burst::default(),
            steam_hp: Svf::default(),
            whump: Burst::default(),
            whump_lp: Svf::default(),
            rain_dust: PowerDust::new(seed ^ 4),
            rain: Burst::default(),
            rain_bp: Svf::default(),
            chuff: SlowNoise::new(seed ^ 5),
            left: 0,
            next_surge: 0.0,
            next_eruption: 3.0,
            fallback: 0.0,
            air: Air::default(),
        }
    }

    fn trigger(&mut self, _x: &[f32], p: &GeyserParams) {
        self.erupt(p);
    }

    fn block(&mut self, x: &[f32], p: &GeyserParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &GeyserParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}
