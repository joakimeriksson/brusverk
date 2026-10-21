
//! Waterfall: a shaped roar, surges, thumps, splashes and the plunge pool.

use super::{instance_seed, ms_to_lr, smoothstep, Burst};
use crate::blocks::{mix_seed, SlowNoise, BLOCK};
use crate::dsp::{minnaert_hz, Air, Bubbles, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

model_params! {
    /// A waterfall: a dense roar with the measured spectral shape (a rise below `roar/low_hz`
    /// and a fall above it that steepens with size), slow surges in every band, low thumps of
    /// water mass landing, splashes and the plunge pool's bubbles on top.
    WaterfallParams / WaterfallParamId {
        low_hz: "roar/low_hz" = 220.0, exp(80.0, 1200.0);
        roar: "roar/level" = 1.0, GAIN;
        surge: "roar/surge" = 0.5, UNIT;
        thump: "thump/level" = 0.6, GAIN;
        thump_rate: "thump/per_second" = 25.0, exp(2.0, 120.0);
        splash: "splash/level" = 0.6, GAIN;
        splash_rate: "splash/per_second" = 250.0, exp(10.0, 1500.0);
        bubbles: "pool/bubbles" = 0.5, GAIN;
        spray: "spray/level" = 0.5, GAIN;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const WATERFALL_LEVEL: f32 = 0.65;

pub struct Waterfall {
    sr: f32,
    rng: Rng,
    /// Mid and side roar sources and their filters (high-pass x2, low-pass).
    noise: [Noise; 2],
    hp: [[Svf; 2]; 2],
    lp: [Svf; 2],
    spray: [Svf; 2],
    thump_dust: PowerDust,
    thump: [Burst; 2],
    thump_bp: [Svf; 2],
    splash_dust: PowerDust,
    splash: [Burst; 2],
    splash_bp: [Svf; 2],
    splash_noise: Noise,
    pool: Bubbles,
    surge: [SlowNoise; 4],
    air: [Air; 2],
}

impl Waterfall {
    fn render(&mut self, x: &[f32], p: &WaterfallParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let dt = mid.len() as f32 / sr;
        let (size, dist) = (x[0], x[1]);
        // Spectral shape (measured): a small cascade close up is flat from ~600 Hz to 4 kHz
        // (centroid 2 kHz), a huge falls peaks at 125-500 Hz and falls ~4 dB per octave above.
        let low_hz = p.low_hz * (1.6 * (0.5 - size)).exp2();
        let pinkness = 0.2 + 0.4 * smoothstep(0.0, 1.0, size);
        let top = 10000.0 * (-0.7 * size).exp2();
        for c in 0..2 {
            self.hp[c][0].set(FilterMode::HighPass, low_hz, 0.0, sr);
            self.hp[c][1].set(FilterMode::HighPass, 45.0, 0.0, sr);
            self.lp[c].set(FilterMode::LowPass, top, 0.0, sr);
            self.spray[c].set(FilterMode::HighPass, 2500.0, 0.0, sr);
            self.air[c].set(dist, 18000.0, 2500.0, 1.0, sr);
        }
        // Slow surges, a little deeper in the low bands (measured 100 ms spread: 4-6 dB below
        // 150 Hz, 2-3 dB at 150-600 Hz, about 1 dB above).
        let depth = p.surge;
        let s0 = (depth * 0.25 * self.surge[0].advance(0.35, dt)).exp2();
        let s1 = (depth * 0.4 * self.surge[1].advance(0.6, dt)).exp2();
        let s2 = (depth * 0.6 * self.surge[2].advance(0.9, dt)).exp2();
        let wind = (depth * 0.5 * dist * self.surge[3].advance(0.15, dt)).exp2();
        // Thumps: the water mass landing, low and lumpy, slower and deeper for a bigger fall.
        let thump_hz = 160.0 * (-0.6 * size).exp2();
        for c in 0..2 {
            self.thump_bp[c].set(FilterMode::BandPass, thump_hz, 0.6, sr);
            self.splash_bp[c].set(FilterMode::BandPass, 1400.0 * (-1.3 * size).exp2(), 0.15, sr);
        }
        // A small cascade's plops are few and stand apart (measured low-band kurtosis 3.4-7.8); a
        // big falls' are countless and merge into a Gaussian roar (2.8-3.1).
        let thump_p = p.thump_rate * (0.15 + 1.85 * size) / sr;
        let thump_t60 = 0.08 + 0.3 * size;
        let thump_gain = p.thump * (6.0 - 4.8 * size) * s1;
        let thump_floor = 0.6 * s1 * p.thump * size;
        // Splashes: many short bursts, power-law loud; a big fall has more and evener ones.
        let splash_p = p.splash_rate * (0.6 + 1.4 * size) / sr;
        let splash_skew = 3.0 - 1.5 * size;
        let splash_t60 = 0.015 + 0.03 * size;
        let near = 1.0 - dist;
        let splash_gain = p.splash * (1.2 - 0.9 * size) * 2.5 * near.sqrt();
        let spray_gain = p.spray * near * near * (1.0 - 0.6 * size) * 0.2 * s2;
        let bubble_p = 80.0 * (1.0 - 0.8 * size) * p.bubbles.min(1.0) / sr;
        let bubble_amp = p.bubbles * 0.25 * near * near;
        let roar_gain = p.roar * s0;
        let level = p.gain * WATERFALL_LEVEL * (1.0 - 0.55 * dist) * wind;
        let stereo = width > 0.0;
        let norm = 1.0 / (1.0 + width * width).sqrt();
        for i in 0..mid.len() {
            let mut out = [0.0f32; 2];
            // Thumps and splashes land left or right of centre.
            let a = self.thump_dust.tick(thump_p, 1.5);
            if a > 0.0 {
                let c = (self.rng.next_u32() & 1) as usize;
                let t60 = thump_t60 * self.rng.range(0.6, 1.4);
                self.thump[c].hit(a, 0.008, t60, sr);
            }
            let a = self.splash_dust.tick(splash_p, splash_skew);
            if a > 0.0 {
                let c = (self.rng.next_u32() & 1) as usize;
                let t60 = splash_t60 * self.rng.range(0.5, 1.5);
                self.splash[c].hit(a, 0.001, t60, sr);
            }
            if bubble_amp > 0.0 && self.rng.next_f32() < bubble_p {
                let r = 2.0 * 5.0f32.powf(self.rng.next_f32().powf(1.8));
                let amp = bubble_amp * self.rng.next_f32().powi(2);
                self.pool.spawn(minnaert_hz(r), amp, 0.03, 1.0, sr);
            }
            let bub = self.pool.tick();
            for (c, o) in out.iter_mut().enumerate() {
                if c == 1 && !stereo {
                    break;
                }
                let w = self.noise[c].white();
                let pk = self.noise[c].pink() * 3.0;
                let src = w + (pk - w) * pinkness;
                let h = self.hp[c][0].tick(src);
                let roar = self.lp[c].tick(h);
                let spray = self.spray[c].tick(w);
                let t = self.thump_bp[c].tick(w);
                let low = self.hp[c][1].tick(t);
                *o = roar * roar_gain + spray * spray_gain + low * (thump_floor + self.thump[c].tick() * thump_gain);
            }
            let sw = self.splash_noise.white();
            let sa = self.splash_bp[0].tick(sw) * self.splash[0].tick() * splash_gain;
            let sb = self.splash_bp[1].tick(-sw) * self.splash[1].tick() * splash_gain;
            // The second roar is the side signal: L/R correlation (1 - w^2) / (1 + w^2) at the
            // same level, and width 0 is the mono render.
            let (m, s) = if stereo { (out[0] * norm, out[1] * width * norm) } else { (out[0], 0.0) };
            mid[i] = self.air[0].tick(m + sa + sb + bub) * level;
            side[i] = if stereo { self.air[1].tick(s + (sa - sb) * 0.6 * width) * level } else { 0.0 };
        }
        self.pool.end_block(1e-5);
        for b in self.thump.iter_mut().chain(self.splash.iter_mut()) {
            b.quiet();
        }
    }
}

impl Generator for Waterfall {
    type P = WaterfallParams;
    const NAME: &'static str = "waterfall";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A waterfall from a garden cascade to a huge falls, heard from in the spray to far off: a shaped roar with slow surges, low thumps, splashes and the plunge pool's bubbles.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "size", default: 0.5, doc: "0 a garden cascade (bright, splashy) .. 0.5 a forest falls .. 1 a huge falls (low, dense, thundering)" },
        InputSpec { name: "distance", default: 0.2, doc: "0 in the spray .. 1 far off (a low rumble through the trees)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, WaterfallParams)> {
        vec![
            ("Garden cascade", WaterfallParams { bubbles: 1.0, splash: 0.9, thump: 0.3, ..Default::default() }),
            ("Plunge falls", WaterfallParams { thump: 1.0, thump_rate: 40.0, splash: 0.5, ..Default::default() }),
            ("Rapids cascade", WaterfallParams { splash: 1.0, splash_rate: 500.0, bubbles: 0.8, thump: 0.4, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x3A7E_0000);
        Waterfall {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: [Noise::new(mix_seed(seed ^ 2)), Noise::new(mix_seed(seed ^ 3))],
            hp: [[Svf::default(); 2]; 2],
            lp: [Svf::default(); 2],
            spray: [Svf::default(); 2],
            thump_dust: PowerDust::new(seed ^ 4),
            thump: [Burst::default(); 2],
            thump_bp: [Svf::default(); 2],
            splash_dust: PowerDust::new(seed ^ 5),
            splash: [Burst::default(); 2],
            splash_bp: [Svf::default(); 2],
            splash_noise: Noise::new(mix_seed(seed ^ 6)),
            pool: Bubbles::new(),
            surge: [SlowNoise::new(seed ^ 7), SlowNoise::new(seed ^ 8), SlowNoise::new(seed ^ 9), SlowNoise::new(seed ^ 10)],
            air: [Air::default(); 2],
        }
    }

    fn block(&mut self, x: &[f32], p: &WaterfallParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &WaterfallParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        ms_to_lr(left, right);
    }
}
