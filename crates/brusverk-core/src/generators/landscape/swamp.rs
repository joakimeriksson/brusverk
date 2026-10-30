//! A swamp or bog: marsh gas bubbling up through water and mud, mud sucking and plopping, and
//! the still air over it.
//!
//! Measured on CC0 recordings of mud pots and bubbling mud (RTB45 415608/415609, Breviceps
//! 456806, qubodup 783118, CHallSmith 870749, Yin_Yang_Jake007 411887): 2-3.5 bubbles a second,
//! power-law sizes (CCDF slopes -1.2 to -2.8), each 100-550 ms. In mud the cavity tone starts at
//! 60-150 Hz and rises 1.4-1.5x (median, second half against first) to burst; through looser,
//! wetter mud the bubbles ring higher (200-900 Hz) and steadier.

use super::{instance_seed, BloopShape, Bloops, Burst};
use crate::blocks::{mix_seed, Brown, SlowNoise, BLOCK};
use crate::dsp::{minnaert_hz, Air, Bubbles};
use crate::filter::{FilterMode, Svf};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

model_params! {
    /// A swamp: strings of marsh-gas bubbles (blubs in water, gloopy bloops in mud), squelches
    /// of mud, and a faint low drone of still air.
    SwampParams / SwampParamId {
        bubbles: "gas/level" = 1.0, GAIN;
        rate: "gas/strings_per_second" = 1.2, exp(0.05, 6.0);
        string: "gas/bubbles_per_string" = 4.0, lin(1.0, 12.0);
        mud_hz: "mud/hz" = 150.0, exp(40.0, 400.0);
        mud_time: "mud/time_s" = 0.1, exp(0.04, 1.0);
        rise: "mud/rise" = 3.0, lin(1.0, 5.0);
        water_mm: "water/bubble_mm" = 6.0, exp(1.5, 20.0);
        squelch: "squelch/level" = 0.8, GAIN;
        squelch_rate: "squelch/per_second" = 0.0, lin(0.0, 3.0);
        drone: "air/drone" = 0.05, GAIN;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const SWAMP_LEVEL: f32 = 0.85;

/// A foot or a stick pulled out of mud: air rushing into the hole (a hiss through a cavity
/// whose pitch rises as it opens), then the hole closing with a plop.
#[derive(Clone, Copy, Debug, Default)]
struct Squelch {
    t: f32,
    len: f32,
    hz0: f32,
    hz1: f32,
    amp: f32,
    bp: Svf,
}

pub struct Swamp {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    bloops: Bloops<10>,
    /// Water blubs, left and right of centre.
    blubs: [Bubbles; 2],
    pop: Burst,
    pop_bp: Svf,
    /// The string being released: bubbles left and seconds to the next.
    left: u32,
    next: f32,
    squelch: Squelch,
    slap: Burst,
    slap_lp: Svf,
    drone: [Svf; 2],
    drift: SlowNoise,
    air: Air,
}

impl Swamp {
    fn bubble(&mut self, p: &SwampParams, mud: f32, delay: f32) {
        let sr = self.sr;
        let rng = &mut self.rng;
        let u = rng.next_f32().powf(1.8);
        let a = p.bubbles * (0.1 + 0.9 * u);
        let pan = 0.8 * rng.next_bipolar();
        if rng.next_f32() < mud {
            let s = BloopShape {
                len: p.mud_time * (0.6 + 1.6 * u) * rng.range(0.8, 1.25) * (0.5 + 0.6 * mud),
                f0: p.mud_hz * (-0.8 * u).exp2() * rng.range(0.8, 1.25) * (1.6 - 0.6 * mud),
                rise: p.rise * rng.range(0.8, 1.25),
                amp: a * 0.8,
                fall: 0.03 + 0.05 * u,
                index: rng.range(0.1, 0.4),
                pan,
            };
            self.bloops.spawn(delay, &s, sr);
        } else {
            // Through water: a blub, the bubble's Minnaert ring as it reaches the surface.
            let r = p.water_mm * (1.5 * (u - 0.3)).exp2() * rng.range(0.85, 1.15);
            let side = (rng.next_u32() & 1) as usize;
            self.blubs[side].spawn(minnaert_hz(r), a * 0.5, 0.15, 0.6, sr);
            self.pop.hit(a * 0.08, 0.001, 0.02, sr);
        }
    }

    fn squelch(&mut self, p: &SwampParams, mud: f32) {
        let rng = &mut self.rng;
        let thick = 0.5 + 0.5 * mud;
        self.squelch = Squelch {
            t: 0.0,
            len: rng.range(0.18, 0.4) * thick,
            hz0: rng.range(180.0, 300.0),
            hz1: rng.range(500.0, 900.0),
            amp: p.squelch * rng.range(0.6, 1.0),
            bp: self.squelch.bp,
        };
    }

    fn render(&mut self, x: &[f32], p: &SwampParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let (bubbling, mud, distance) = (x[0], x[1], x[2]);
        // Strings of bubbles: a pocket of gas let go, a few bubbles in a row.
        if self.left == 0 && self.rng.next_f32() < p.rate * bubbling * dt {
            self.left = (1.0 + self.rng.next_f32() * 2.0 * (p.string - 1.0)).round() as u32;
            self.next = 0.0;
        }
        if self.left > 0 {
            self.next -= dt;
            if self.next <= 0.0 {
                self.left -= 1;
                // Mud lets bubbles through slowly; water quickly.
                self.next = (0.05 + 0.25 * mud) * -(1.0 - self.rng.next_f32()).ln() + 0.03;
                let delay = self.rng.next_f32() * dt;
                self.bubble(p, mud, delay);
            }
        }
        if p.squelch_rate > 0.0 && self.rng.next_f32() < p.squelch_rate * dt {
            self.squelch(p, mud);
        }
        // The squelch: suction, then a plop and a wet slap as the hole closes.
        let q = &mut self.squelch;
        let mut q_amp = 0.0;
        if q.amp > 0.0 {
            let u = (q.t / q.len).min(1.0);
            q.bp.set(FilterMode::BandPass, q.hz0 * (q.hz1 / q.hz0).powf(u * u), 0.75, sr);
            q_amp = q.amp * (u * 3.0).min(1.0) * (1.0 - u * u);
            q.t += dt;
            if q.t >= q.len {
                let a = q.amp;
                q.amp = 0.0;
                let s = BloopShape { len: 0.06, f0: p.mud_hz * 0.9, rise: 2.5, amp: a * 0.7, fall: 0.05, index: 0.5, pan: 0.0 };
                self.bloops.spawn(0.0, &s, sr);
                self.slap.hit(a * 0.6, 0.002, 0.08, sr);
            }
        }
        self.pop_bp.set(FilterMode::BandPass, 1200.0, 0.1, sr);
        self.slap_lp.set(FilterMode::LowPass, 1400.0, 0.2, sr);
        let drift = (0.5 * self.drift.advance(0.1, dt)).exp2();
        self.drone[0].set(FilterMode::LowPass, 90.0, 0.2, sr);
        self.drone[1].set(FilterMode::BandPass, 220.0, 0.2, sr);
        self.air.set(distance, 16000.0, 1500.0, 1.0 - 0.25 * distance, sr);
        let drone = p.drone * drift;
        let level = p.gain * SWAMP_LEVEL;
        let inv = 1.0 / sr;
        for i in 0..n {
            let w = self.noise.white();
            let (bm, bs, pop) = self.bloops.tick(inv);
            if pop > 0.0 {
                self.pop.hit(pop * 0.6, 0.001, 0.025, sr);
            }
            let low = self.drone[0].tick(self.brown.tick(w)) * 2.0 + self.drone[1].tick(w) * 0.15;
            let (ba, bb) = (self.blubs[0].tick(), self.blubs[1].tick());
            let y = bm + ba + bb + self.pop_bp.tick(w) * self.pop.tick() + self.squelch.bp.tick(w) * q_amp * 2.0 + self.slap_lp.tick(w) * self.slap.tick() + low * drone;
            mid[i] = self.air.tick(y) * level;
            side[i] = (bs + 0.6 * (ba - bb)) * width * level;
        }
        for b in self.blubs.iter_mut() {
            b.end_block(1e-5);
        }
        self.pop.quiet();
        self.slap.quiet();
    }
}

impl Generator for Swamp {
    type P = SwampParams;
    const NAME: &'static str = "swamp";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A swamp or bog: marsh gas bubbling up (blubs in water, slow gloopy bloops in mud), mud squelching and a faint still-air drone. \
        trigger() pulls a foot out of the mud (suck and plop).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "bubbling", default: 0.5, doc: "0 still .. 1 seething with gas" },
        InputSpec { name: "mud", default: 0.6, doc: "0 boggy water (blubs) .. 1 thick mud (slow, low, gloopy bloops)" },
        InputSpec { name: "distance", default: 0.1, doc: "0 at your feet .. 1 across the marsh" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, SwampParams)> {
        vec![
            ("Peat bog", SwampParams { mud_hz: 80.0, mud_time: 0.3, rate: 0.5, string: 3.0, drone: 0.25, ..Default::default() }),
            ("Marsh water", SwampParams { water_mm: 8.0, rate: 1.2, string: 6.0, ..Default::default() }),
            ("Mud flats", SwampParams { squelch_rate: 1.5, rate: 1.2, mud_hz: 140.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5A40_0000);
        Swamp {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            bloops: Bloops::new(),
            blubs: [Bubbles::new(), Bubbles::new()],
            pop: Burst::default(),
            pop_bp: Svf::default(),
            left: 0,
            next: 0.0,
            squelch: Squelch::default(),
            slap: Burst::default(),
            slap_lp: Svf::default(),
            drone: [Svf::default(); 2],
            drift: SlowNoise::new(seed ^ 3),
            air: Air::default(),
        }
    }

    fn trigger(&mut self, x: &[f32], p: &SwampParams) {
        self.squelch(p, x[1]);
    }

    fn block(&mut self, x: &[f32], p: &SwampParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &SwampParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}
