//! A vine (liana) to swing on: the fibrous creak where it hangs from the branch, the rush of air
//! that peaks at the bottom of each swing, and the canopy's leaves rustling when the player
//! grabs it and lets go.
//!
//! The creak is stick-slip ([`Creak`]): measured on a creaky playground swing's rope it is a
//! train of 15-40 clicks a second in ~0.35 s bursts through the bottom of each pass, each click
//! ringing modes ~330 Hz apart between 1 and 3 kHz (log-centroid 1.2 kHz, nothing under
//! 400 Hz). Tension (the swing's load) speeds the slips up; speed decides whether it slips at all.

use super::{instance_seed, smoothstep, Creak, Rustle, Thump};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise};
use crate::filter::{FilterMode, Svf};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

model_params! {
    /// A vine to swing on: creak, swing whoosh, leaves on grab and release.
    VineParams / VineParamId {
        creak: "creak/level" = 1.0, GAIN;
        creak_hz: "creak/body_hz" = 330.0, exp(120.0, 900.0);
        rate: "creak/slips_per_s" = 12.0, exp(4.0, 120.0);
        ring: "creak/ring_s" = 0.05, exp(0.01, 0.3);
        ragged: "creak/ragged" = 0.3, UNIT;
        fibre: "creak/fibre" = 0.25, UNIT;
        whoosh: "whoosh/level" = 0.5, GAIN;
        whoosh_hz: "whoosh/hz" = 380.0, exp(100.0, 2000.0);
        leaves: "leaves/level" = 0.8, GAIN;
        leaves_len: "leaves/length_s" = 0.9, lin(0.2, 3.0);
        gain: "master/gain" = 1.0, GAIN;
    }
}

const VINE_LEVEL: f32 = 0.55;

pub struct Vine {
    sr: f32,
    noise: Noise,
    creak: Creak,
    rustle: Rustle,
    hand: Thump,
    wbp: Svf,
    wlp: OnePole,
    gust: SlowNoise,
    /// Smoothed swing, angle, tension.
    s: [f32; 3],
    grabbed: bool,
    /// Leaves: activity that decays after a grab or release.
    leaf: f32,
    leaf_k: f32,
    /// Extra tension right after a grab (the vine takes the weight).
    jolt: f32,
}

impl Vine {
    fn grab(&mut self, amount: f32, p: &VineParams) {
        self.leaf = (self.leaf + amount).min(1.5);
        self.leaf_k = (-6.91 / (p.leaves_len.max(0.1) * self.sr)).exp();
        self.jolt = (self.jolt + amount).min(1.0);
        self.hand.hit(0.25 * amount, 160.0, 90.0, 0.08, self.sr);
    }
}

impl Generator for Vine {
    type P = VineParams;
    const NAME: &'static str = "vine";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A vine (liana) to swing on: a fibrous stick-slip creak whose rate rises with tension, a rush of air that peaks at the bottom of each swing, and leaves rustling on grab and release.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "swing", default: 0.0, doc: "Angular speed of the swing, 0 hanging still .. 1 flat out" },
        InputSpec { name: "angle", default: 0.5, doc: "Swing angle: 0 and 1 the two ends of the arc, 0.5 the bottom" },
        InputSpec { name: "tension", default: 0.5, doc: "Load on the vine, 0 slack .. 1 the player's weight at speed (raises the creak's rate)" },
        InputSpec { name: "grab", default: 0.0, doc: "1 while the player holds the vine: the rise is a grab, the fall a release (leaves rustle); trigger() also rustles" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, VineParams)> {
        vec![
            ("Thick liana", VineParams { creak_hz: 220.0, rate: 14.0, ring: 0.08, fibre: 0.25, whoosh_hz: 300.0, ..Default::default() }),
            ("Hemp rope", VineParams { creak_hz: 650.0, rate: 22.0, ragged: 1.0, fibre: 1.0, ring: 0.012, leaves: 0.0, whoosh: 1.0, ..Default::default() }),
            ("Thin vine", VineParams { creak_hz: 520.0, rate: 34.0, ring: 0.035, whoosh_hz: 600.0, leaves: 1.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x7111_0000);
        Vine {
            sr,
            noise: Noise::new(mix_seed(seed ^ 1)),
            creak: Creak::new(seed ^ 2),
            rustle: Rustle::new(seed ^ 3, sr),
            hand: Thump::default(),
            wbp: Svf::default(),
            wlp: OnePole::default(),
            gust: SlowNoise::new(seed ^ 4),
            s: [0.0, 0.5, 0.5],
            grabbed: false,
            leaf: 0.0,
            leaf_k: 0.9999,
            jolt: 0.0,
        }
    }

    fn snap(&mut self, x: &[f32], _p: &VineParams) {
        self.s = [x[0], x[1], x[2]];
        self.grabbed = x[3] > 0.5;
    }

    fn trigger(&mut self, _x: &[f32], p: &VineParams) {
        self.grab(1.0, p);
    }

    fn block(&mut self, x: &[f32], p: &VineParams, out: &mut [f32]) {
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        // Grab and release are edges of the `grab` input.
        let held = x[3] > 0.5;
        if held != self.grabbed {
            self.grabbed = held;
            self.grab(if held { 1.0 } else { 0.6 }, p);
        }
        let k = 1.0 - (-dt / 0.03).exp();
        let s0 = self.s;
        for (s, &v) in self.s.iter_mut().zip(x) {
            *s += (v - *s) * k;
        }
        let bottom = |a: f32| 1.0 - (2.0 * (a - 0.5)).abs().min(1.0);
        let (sw0, sw1) = (s0[0], self.s[0]);
        let (b0, b1) = (bottom(s0[1]), bottom(self.s[1]));
        let tension = (self.s[2] + 0.6 * self.jolt).min(1.3);
        self.jolt *= (-dt / 0.25).exp();
        // Creak: slips only while the vine turns on the branch under load: in bursts through the
        // bottom of the arc, where speed and tension peak (measured: ~0.35 s per pass, silent
        // between). A jolt (a grab) creaks on its own.
        let drive = |sw: f32, b: f32| (smoothstep(0.55, 0.9, b) * smoothstep(0.1, 0.45, sw) * (0.4 + 0.6 * tension.min(1.0)) + self.jolt).min(1.0);
        let (c0, c1) = (drive(sw0, b0), drive(sw1, b1));
        let rate = p.rate * (0.45 + 1.4 * tension) * (0.6 + 0.6 * sw1);
        self.creak.tune(p.creak_hz, p.ring, sr);
        // Whoosh: air past the body, bright and loud with speed, peaking at the bottom.
        let gust = 1.0 + 0.25 * self.gust.advance(3.0, dt);
        let w = |sw: f32, b: f32| sw * sw * (0.6 + 0.4 * b * b) * gust;
        let (w0, w1) = (w(sw0, b0), w(sw1, b1));
        // A body swinging through air is a soft, dark rush (a few hundred Hz), not a hiss.
        self.wbp.set(FilterMode::BandPass, p.whoosh_hz * (0.6 + 0.6 * sw1) * (0.85 + 0.3 * b1), 0.45, sr);
        let wlp = hz_coef(1.5 * p.whoosh_hz, sr);
        let leaf_rate = 900.0 * self.leaf.min(1.0);
        let (creak_amp, whoosh_amp) = (p.creak * 0.45, p.whoosh * 1.5);
        let g = p.gain * VINE_LEVEL;
        for (i, o) in out.iter_mut().enumerate() {
            let u = i as f32 / n as f32;
            let c = c0 + (c1 - c0) * u;
            let wv = w0 + (w1 - w0) * u;
            let creak = self.creak.tick(rate, creak_amp * c, p.ragged, p.fibre * 0.6, sr);
            let nz = self.noise.white();
            let whoosh = self.wlp.lp(self.wbp.tick(nz), wlp) * wv * whoosh_amp;
            // Leaves: a burst on grab and release, and the canopy shaking while the vine swings.
            let shake = 0.5 * wv.min(1.0);
            let lf = (self.leaf.min(1.0) + shake).min(1.0);
            let leaves = self.rustle.tick(leaf_rate * self.leaf.min(1.0) + 500.0 * shake, p.leaves * lf * 1.6, sr);
            self.leaf *= self.leaf_k;
            *o = (creak + whoosh + leaves + self.hand.tick(sr)) * g;
        }
        if self.leaf < 1e-4 {
            self.leaf = 0.0;
        }
        self.creak.end_block();
    }
}
