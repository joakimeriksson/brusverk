//! A desert: sand carried by the wind, sand sliding down a dune, and singing dunes.
//!
//! Measured on CC0 recordings: wind-blown sand on a dune (Vrymaa 825860) is a dense hiss of
//! grains, nearly flat from 250 Hz to 8 kHz (centroid 1.1 kHz, 38 % of the energy above
//! 2.5 kHz, 5 dB down at 16 kHz), swelling and dying with the gusts by 14 dB (p90-p10 of the
//! 100 ms level). A booming dune (Johnnie_Holiday 653126) hums: a steady tone 40 dB over the
//! band around it, with a 74 Hz fundamental under a stronger 148 Hz second harmonic and
//! harmonics 3-5 at -8, -15, -11 dB below that, wandering by a few percent and fading top first
//! as the avalanche stops. (Published measurements of booming dunes give 70-105 Hz.) Pair it
//! with the `wind` generator's Desert preset for the air itself.

use super::{instance_seed, smoothstep};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise, BLOCK};
use crate::dsp::PowerDust;
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

/// The booming dune's partials 1-10 relative to the strongest (the second), as measured:
/// the even ones are the 148 Hz series (-8, -15, -11, -16 dB), the odd ones weak.
const BOOM_PARTIALS: [f32; 10] = [0.35, 1.0, 0.15, 0.4, 0.1, 0.18, 0.05, 0.28, 0.03, 0.16];

model_params! {
    /// A desert: a gusting hiss of sand grains, the rush of sand sliding down a dune, and the
    /// low hum of a booming dune.
    DesertParams / DesertParamId {
        sand: "sand/level" = 1.0, GAIN;
        sand_lo: "sand/low_hz" = 120.0, exp(80.0, 2000.0);
        sand_hi: "sand/high_hz" = 12000.0, exp(2000.0, 18000.0);
        grains: "sand/grains" = 0.6, UNIT;
        gust_rate: "sand/gusts_hz" = 0.3, exp(0.03, 3.0);
        threshold: "sand/threshold" = 0.15, UNIT;
        slide: "slide/level" = 0.8, GAIN;
        slide_hz: "slide/hz" = 900.0, exp(200.0, 4000.0);
        boom: "boom/level" = 0.8, GAIN;
        boom_hz: "boom/hz" = 74.0, exp(40.0, 200.0);
        wander: "boom/wander" = 0.8, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const DESERT_LEVEL: f32 = 0.38;

pub struct Desert {
    sr: f32,
    rng: Rng,
    noise: [Noise; 2],
    sand_hp: [[Svf; 2]; 2],
    sand_lp: [Svf; 2],
    grain_dust: PowerDust,
    grain: f32,
    grain_hp: OnePole,
    gust: SlowNoise,
    flutter: SlowNoise,
    slide_bp: [Svf; 2],
    slide_low: Svf,
    boom_env: f32,
    boom_phase: f32,
    boom_wander: SlowNoise,
    boom_am: SlowNoise,
    boom_lp: Svf,
}

impl Desert {
    fn render(&mut self, x: &[f32], p: &DesertParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let (wind, slide, boom) = (x[0], x[1], x[2]);
        // Sand moves only above a threshold wind (saltation), then fast: the gusts carry it.
        let g = self.gust.advance(p.gust_rate, dt);
        let s = (wind * (1.0 + 0.45 * g)).clamp(0.0, 1.4);
        let carried = smoothstep(p.threshold, p.threshold + 0.6, s);
        let flutter = (0.6 * self.flutter.advance(4.0, dt)).exp2();
        let sand = p.sand * carried * flutter * 0.5;
        for c in 0..2 {
            self.sand_hp[c][0].set(FilterMode::HighPass, p.sand_lo, 0.0, sr);
            self.sand_hp[c][1].set(FilterMode::LowPass, 2500.0, 0.0, sr);
            self.sand_lp[c].set(FilterMode::LowPass, p.sand_hi, 0.0, sr);
            self.slide_bp[c].set(FilterMode::BandPass, p.slide_hz, 0.05, sr);
        }
        self.slide_low.set(FilterMode::LowPass, 250.0, 0.1, sr);
        let grain_p = 3000.0 * p.grains * (carried + 0.6 * slide) / sr;
        let grain_k = (-1.0 / (0.0004 * sr)).exp();
        let grain_hp = hz_coef(1500.0, sr);
        let slide_l = p.slide * slide * 0.6;
        // The boom swells over about a second once sand flows, and dies top first.
        let want = boom * smoothstep(0.1, 0.5, slide);
        let k = 1.0 - (-dt / if want > self.boom_env { 0.6 } else { 1.5 }).exp();
        let e0 = self.boom_env;
        self.boom_env += (want - self.boom_env) * k;
        let e1 = self.boom_env;
        self.boom_lp.set(FilterMode::LowPass, p.boom_hz * (3.0 + 12.0 * e1), 0.0, sr);
        let wander = 1.0 + 0.03 * p.wander * self.boom_wander.advance(0.7, dt);
        let am = 1.0 + 0.25 * p.wander * self.boom_am.advance(9.0, dt);
        let f0 = p.boom_hz * wander;
        let inc = f0 / sr;
        let boom_l = p.boom * 0.35 * am;
        let stereo = width > 0.0;
        let norm = 1.0 / (1.0 + width * width).sqrt();
        for i in 0..n {
            let mut ch = [0.0f32; 2];
            for (c, o) in ch.iter_mut().enumerate() {
                if c == 1 && !stereo {
                    break;
                }
                let w = self.noise[c].white();
                let h = self.sand_hp[c][0].tick(w);
                let h = h + 0.6 * self.sand_hp[c][1].tick(h);
                let h = self.sand_lp[c].tick(h);
                *o = h * sand + self.slide_bp[c].tick(w) * slide_l;
            }
            let w = self.noise[0].white();
            // Grains: a dense rain of tiny clicks, most faint.
            let a = self.grain_dust.tick(grain_p, 3.0);
            if a > 0.0 {
                self.grain += a * if self.rng.next_u32() & 1 == 0 { 1.0 } else { -1.0 };
            }
            self.grain *= grain_k;
            let grains = self.grain_hp.hp(self.grain, grain_hp) * (sand + slide_l) * 2.0;
            let rumble = self.slide_low.tick(w) * slide_l * 0.8;
            // The singing dune: a hum on 74 Hz with its measured partials.
            let e = e0 + (e1 - e0) * (i as f32 / n as f32);
            let mut hum = 0.0;
            if e > 1e-5 {
                self.boom_phase = (self.boom_phase + inc).fract();
                let ph = TAU * self.boom_phase;
                for (j, a) in BOOM_PARTIALS.iter().enumerate() {
                    hum += (ph * (j + 1) as f32).sin() * a;
                }
                hum = self.boom_lp.tick(hum) * e * boom_l;
            }
            let (m, s) = if stereo { (ch[0] * norm, ch[1] * width * norm) } else { (ch[0], 0.0) };
            mid[i] = (m + grains + rumble + hum) * p.gain * DESERT_LEVEL;
            side[i] = s * p.gain * DESERT_LEVEL;
        }
    }
}

impl Generator for Desert {
    type P = DesertParams;
    const NAME: &'static str = "desert";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A desert: a gusting hiss of sand grains carried by the wind (pair it with wind's Desert preset), sand sliding down a dune, and the low hum of a singing dune.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "wind", default: 0.5, doc: "The wind over the sand: below ~0.15 no sand moves, then a hiss that swells with every gust" },
        InputSpec { name: "slide", default: 0.0, doc: "Sand sliding down a dune face: 0 none .. 1 an avalanche (a rush and a low rumble)" },
        InputSpec { name: "boom", default: 0.0, doc: "0 a quiet dune .. 1 a booming (singing) dune: while sand slides it hums near 74 Hz" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, DesertParams)> {
        vec![
            ("Sandstorm", DesertParams { sand: 1.4, grains: 0.9, gust_rate: 0.6, threshold: 0.1, sand_lo: 180.0, ..Default::default() }),
            ("Dune crest", DesertParams { sand: 0.7, grains: 0.8, sand_lo: 600.0, sand_hi: 12000.0, ..Default::default() }),
            ("Booming dune", DesertParams { boom: 1.0, boom_hz: 90.0, slide: 0.6, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xDE5E_0000);
        Desert {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: [Noise::new(mix_seed(seed ^ 2)), Noise::new(mix_seed(seed ^ 3))],
            sand_hp: [[Svf::default(); 2]; 2],
            sand_lp: [Svf::default(); 2],
            grain_dust: PowerDust::new(seed ^ 4),
            grain: 0.0,
            grain_hp: OnePole::default(),
            gust: SlowNoise::new(seed ^ 5),
            flutter: SlowNoise::new(seed ^ 6),
            slide_bp: [Svf::default(); 2],
            slide_low: Svf::default(),
            boom_env: 0.0,
            boom_phase: 0.0,
            boom_wander: SlowNoise::new(seed ^ 7),
            boom_am: SlowNoise::new(seed ^ 8),
            boom_lp: Svf::default(),
        }
    }

    fn snap(&mut self, x: &[f32], _p: &DesertParams) {
        self.boom_env = x[2] * smoothstep(0.1, 0.5, x[1]);
    }

    fn block(&mut self, x: &[f32], p: &DesertParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &DesertParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}
