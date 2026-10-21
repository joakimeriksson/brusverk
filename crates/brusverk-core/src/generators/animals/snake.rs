//! A snake: a rattlesnake's rattle and a hiss.
//!
//! Measured on CC0 recordings (`target/refs/animals/snake`; `tools/animals/rattle.py`,
//! `wavezoom.py`): a rattle is a train of bursts, one per half-shake of the tail, each a dense
//! clatter of the hollow segments; the bursts fill 70..85 % of their period (7h3_lark: a burst
//! every 43 ms, 35 ms long) and alternate a little in level. The rate depends on the snake and
//! how warm it is: 23 Hz (lark), 45 Hz (bjelicvuk), ~80 Hz (a timber rattlesnake, close);
//! warm western diamondbacks rattle at 50..60 Hz. Close up it is bright (spectral centroid
//! 8..11 kHz, 98 % above 2.5 kHz); from a few metres the top is gone (centroid ~4 kHz). A hiss
//! (xoiziox) is breath noise with two broad resonances near 2.7 and 10 kHz (centroid ~5 kHz,
//! 75..85 % above 2.5 kHz), held for 1..3 s.

use super::instance_seed;
use crate::blocks::{mix_seed, OnePole, SlowNoise};
use crate::dsp::{power_event, Air};
use crate::filter::{FilterMode, Svf};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

model_params! {
    /// A snake. `rattle/hz` is the burst rate at full intensity (a warm rattlesnake 50..60).
    SnakeParams / SnakeParamId {
        rattle_hz: "rattle/hz" = 55.0, exp(15.0, 100.0);
        brightness: "rattle/brightness" = 0.5, UNIT;
        hiss_hz: "hiss/hz" = 2700.0, exp(1000.0, 6000.0);
        variation: "snake/variation" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// Output level: a full rattle at distance 0 peaks near -8 dBFS.
const RATTLE_GAIN: f32 = 0.7;
const HISS_GAIN: f32 = 0.35;

/// `snake`: rattle and hiss.
pub struct Snake {
    sr: f32,
    noise: Noise,
    rng: Rng,
    /// Rattle: burst phase, which half-shake, its level, the clatter's grains.
    phase: f32,
    half: bool,
    burst_level: f32,
    rate_wander: SlowNoise,
    grain_env: f32,
    grain_bp: [Svf; 2],
    grain_next: usize,
    hp: OnePole,
    top: OnePole,
    // Hiss: breath cycles while held.
    hiss_bp: [Svf; 2],
    hiss_env: f32,
    hiss_phase: f32,
    hiss_len: f32,
    hiss_on: f32,
    air: Air,
}

impl Generator for Snake {
    type P = SnakeParams;
    const NAME: &'static str = "snake";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A snake: a rattlesnake's rattle (a train of segment-clatter bursts at `rattle/hz`, 50..60 for a warm diamondback, \
        slower and softer as `rattle` falls) and a hiss (breath through two broad resonances near 2.7 and 10 kHz, in held breaths).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "rattle", default: 0.8, doc: "0 still .. a hesitant slow rattle .. 1 a full warning rattle at full rate" },
        InputSpec { name: "hiss", default: 0.0, doc: "0 none .. 1 a loud hiss, breath after breath" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at your feet .. 1 far off (the bright top goes first)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.15;

    fn presets() -> Vec<(&'static str, SnakeParams)> {
        let d = SnakeParams::default();
        vec![
            ("Diamondback", d),
            ("Cold morning", SnakeParams { rattle_hz: 28.0, ..d }),
            ("Timber rattler", SnakeParams { rattle_hz: 75.0, brightness: 0.6, ..d }),
            ("Cobra (hiss)", SnakeParams { hiss_hz: 2000.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5AA4_0000);
        let mut hiss_bp = [Svf::default(); 2];
        hiss_bp[0].set(FilterMode::BandPass, 2700.0, 0.55, sr);
        hiss_bp[1].set(FilterMode::BandPass, 10000.0, 0.45, sr);
        Snake {
            sr,
            noise: Noise::new(mix_seed(seed ^ 1)),
            rng: Rng::new(mix_seed(seed ^ 2)),
            phase: 0.0,
            half: false,
            burst_level: 0.0,
            rate_wander: SlowNoise::new(seed ^ 3),
            grain_env: 0.0,
            grain_bp: [Svf::default(); 2],
            grain_next: 0,
            hp: OnePole::default(),
            top: OnePole::default(),
            hiss_bp,
            hiss_env: 0.0,
            hiss_phase: 1.0,
            hiss_len: 1.5,
            hiss_on: 0.0,
            air: Air::default(),
        }
    }

    fn block(&mut self, x: &[f32], p: &SnakeParams, out: &mut [f32]) {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = out.len();
        let (rattle, hiss, distance) = (x[0], x[1], x[2]);
        let v = p.variation * 2.0;
        // A hesitant rattle is slower (about 60 % of full rate) and patchier.
        let rate = p.rattle_hz * (0.6 + 0.4 * rattle) * (1.0 + 0.03 * v * self.rate_wander.advance(1.5, n as f32 * dt));
        let bright = (2.0 * (p.brightness - 0.5)).exp2();
        let hp_coef = crate::blocks::hz_coef(2500.0, sr);
        let top_coef = crate::blocks::hz_coef((13000.0 * bright).min(0.45 * sr), sr);
        self.hiss_bp[0].set(FilterMode::BandPass, p.hiss_hz, 0.55, sr);
        // Distance takes the top off (to a centroid near 4 kHz a few metres away).
        self.air.set(distance, 18000.0, 3500.0, 1.0 - 0.6 * distance, sr);
        for o in out.iter_mut() {
            let mut y = 0.0;
            // Rattle.
            if rattle > 0.02 || self.burst_level > 1e-4 || self.grain_env > 1e-4 {
                self.phase += rate * dt;
                if self.phase >= 1.0 {
                    self.phase -= 1.0;
                    self.half = !self.half;
                    // Each half-shake: one direction a little louder; a weak rattle skips some.
                    let skip = rattle < 0.4 && self.rng.next_f32() < (0.4 - rattle);
                    self.burst_level = if rattle > 0.02 && !skip { rattle.powf(0.7) * if self.half { 1.0 } else { 0.85 } * (1.0 + 0.1 * v * self.rng.next_bipolar()) } else { 0.0 };
                }
                // The burst fills about 80 % of the period: a quick attack, a slower fade, and
                // the clatter never quite stops between bursts (a dip of about 15 dB).
                let w = 0.18 + 0.82 * if self.phase < 0.8 { (self.phase / 0.06).min(1.0) * (1.0 - self.phase / 0.8).powf(0.7) } else { 0.0 };
                let density = self.burst_level * w;
                // Segments clatter: dense grains of all sizes.
                if let Some(a) = power_event(&mut self.rng, density * 12000.0 / sr, 1.5) {
                    self.grain_env = self.grain_env.max(a);
                    self.grain_next ^= 1;
                    let hz = 5000.0 * (2.4f32).powf(self.rng.next_f32()) * bright.sqrt();
                    self.grain_bp[self.grain_next].set(FilterMode::BandPass, hz.min(0.42 * sr), 0.4, sr);
                }
                let wn = self.noise.white();
                let grains = if self.grain_env > 1e-4 {
                    let g = wn * self.grain_env;
                    let (a, b) = if self.grain_next == 0 { (g, 0.0) } else { (0.0, g) };
                    self.grain_env *= 0.93;
                    self.grain_bp[0].tick(a) + self.grain_bp[1].tick(b)
                } else {
                    0.0
                };
                let hiss_bed = self.hp.hp(wn, hp_coef) * density * 0.35;
                y += self.top.lp(grains * 1.6 + hiss_bed, top_coef) * RATTLE_GAIN;
            }
            // Hiss: breaths of 1..3 s while held, a short gap between.
            if hiss > 0.01 || self.hiss_env > 1e-4 {
                self.hiss_phase += dt / self.hiss_len;
                if self.hiss_phase >= 1.0 && hiss > 0.01 {
                    self.hiss_phase = 0.0;
                    self.hiss_len = self.rng.range(1.0, 2.6);
                    self.hiss_on = hiss;
                }
                let u = self.hiss_phase;
                let target = if u < 0.85 { self.hiss_on * (u / 0.08).min(1.0) } else { 0.0 };
                self.hiss_env += (target - self.hiss_env) * 0.002;
                let wn = self.noise.white();
                let h = self.hiss_bp[0].tick(wn) + 0.8 * self.hiss_bp[1].tick(wn) + 0.15 * wn;
                y += h * self.hiss_env * HISS_GAIN;
            }
            *o = self.air.tick(y) * p.gain;
        }
    }
}
