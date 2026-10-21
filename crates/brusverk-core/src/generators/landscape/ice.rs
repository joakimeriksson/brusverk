//! Ice: a frozen lake that sings (`lake_ice`), a glacier that creaks, groans, fizzes and calves
//! (`glacier`), and icicles snapping and shattering (`icicle`).
//!
//! The "pew" of lake ice is dispersion: a crack sends a bending wave through the ice sheet, and
//! bending waves travel faster the higher their frequency, so the treble arrives first and the
//! pitch falls. With a group velocity growing as the square root of frequency, the pitch heard
//! at time t after the crack is `(d / c t)^2`: above its low tail it falls as `(t0 / (t0 + tau))^2`
//! from the first arrival. Measured on CC0 recordings (Vrymaa 737896, toban 613571): sweeps from
//! 1.5-4 kHz down to a 140-200 Hz tail in 0.13-0.5 s (longer the farther the crack); one traced
//! sweep went 1640 -> 656 Hz in 24 ms, 375 Hz at 46 ms, 234 Hz at 70 ms and 141 Hz at 100 ms,
//! which that law with t0 = 25-35 ms follows. They come in bursts, often doubled by a second path
//! 15-60 ms later, and the tail keeps ringing low.

use super::{instance_seed, Burst, PieceMode, Pieces};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise, BLOCK};
use crate::dsp::{minnaert_hz, size_scale, Air, Bubbles, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

/// The pitch of a dispersed crack `tau` seconds after its first arrival: it falls from `hi`
/// towards `lo` as `lo + (hi - lo) (t0 / (t0 + tau))^n`. Bending waves in a plate travel at a
/// speed that grows as the square root of frequency, so a far crack (a large `t0`) sweeps
/// slowly and a near one snaps down at once.
pub fn dispersion_hz(hi: f32, lo: f32, t0: f32, n: f32, tau: f32) -> f32 {
    let r = t0 / (t0 + tau.max(0.0));
    let r = if n == 1.0 { r } else { r.powf(n) };
    lo + (hi - lo) * r
}

// ---------------------------------------------------------------------------------------------
// Dispersed chirps ("pews")
// ---------------------------------------------------------------------------------------------

const PEWS: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
struct Pew {
    on: bool,
    wait: i32,
    tau: f32,
    t0: f32,
    n: f32,
    hi: f32,
    lo: f32,
    phase: f32,
    /// The sweep's envelope and the low tail's, with their per-sample decays.
    e1: f32,
    e2: f32,
    k1: f32,
    k2: f32,
    pan: f32,
}

/// One crack heard through the ice: where it sweeps, how loud and how long.
#[derive(Clone, Copy, Debug)]
struct Sweep {
    hi: f32,
    lo: f32,
    t0: f32,
    n: f32,
    amp: f32,
    /// 60 dB times of the sweep and of the low tail, and the tail's share.
    main: f32,
    tail: f32,
    tail_share: f32,
    pan: f32,
}

#[derive(Clone, Copy, Debug)]
struct PewPool {
    v: [Pew; PEWS],
}

impl PewPool {
    fn new() -> Self {
        PewPool { v: [Pew::default(); PEWS] }
    }

    fn spawn(&mut self, delay: f32, s: &Sweep, sr: f32) {
        let k = match self.v.iter().position(|v| !v.on) {
            Some(k) => k,
            None => (0..PEWS).min_by(|&a, &b| (self.v[a].e1 + self.v[a].e2).total_cmp(&(self.v[b].e1 + self.v[b].e2))).unwrap_or(0),
        };
        let decay = |t60: f32| (-6.91 / (t60.max(0.005) * sr)).exp();
        self.v[k] = Pew {
            on: true,
            wait: (delay.max(0.0) * sr) as i32,
            tau: 0.0,
            t0: s.t0.max(1e-4),
            n: s.n,
            hi: s.hi.min(0.45 * sr),
            lo: s.lo,
            phase: 0.0,
            e1: s.amp * (1.0 - s.tail_share),
            e2: s.amp * s.tail_share,
            k1: decay(s.main),
            k2: decay(s.tail),
            pan: s.pan,
        };
    }

    #[inline]
    fn tick(&mut self, dt: f32) -> (f32, f32) {
        let (mut m, mut side) = (0.0, 0.0);
        for v in self.v.iter_mut().filter(|v| v.on) {
            if v.wait > 0 {
                v.wait -= 1;
                continue;
            }
            let f = dispersion_hz(v.hi, v.lo, v.t0, v.n, v.tau);
            v.phase += f * dt;
            if v.phase >= 1.0 {
                v.phase -= 1.0;
            }
            // A millisecond's onset, so the sweep never clicks on.
            let att = (v.tau * 1000.0).min(1.0);
            let y = (TAU * v.phase).sin() * (v.e1 + v.e2) * att;
            v.e1 *= v.k1;
            v.e2 *= v.k2;
            v.tau += dt;
            if v.e1 + v.e2 < 1e-5 {
                v.on = false;
            }
            m += y;
            side += y * v.pan;
        }
        (m, side)
    }
}

/// A bright crack (the ice snapping close by): band-limited noise under a fast envelope.
#[derive(Clone, Copy, Debug, Default)]
struct Snap {
    env: Burst,
    hp: OnePole,
    lp: OnePole,
}

impl Snap {
    #[inline]
    fn tick(&mut self, w: f32, hp: f32, lp: f32) -> f32 {
        let e = self.env.tick();
        if e == 0.0 {
            return 0.0;
        }
        let y = self.lp.lp(w, lp);
        self.hp.hp(y, hp) * e
    }
}

// ---------------------------------------------------------------------------------------------
// lake_ice
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A frozen lake: cracks heard as dispersed "pews" falling from the treble to a low tail,
    /// sharp snaps close by and deep booms of the sheet settling.
    LakeIceParams / LakeIceParamId {
        top_hz: "crack/top_hz" = 2600.0, exp(500.0, 6000.0);
        low_hz: "crack/low_hz" = 140.0, exp(60.0, 400.0);
        sweep_ms: "crack/sweep_ms" = 30.0, exp(5.0, 150.0);
        dispersion: "crack/dispersion" = 2.0, lin(0.5, 3.0);
        ring: "crack/ring" = 1.0, exp(0.3, 3.0);
        echoes: "crack/echoes" = 0.5, UNIT;
        cluster: "crack/cluster" = 0.6, UNIT;
        snap: "snap/level" = 0.6, GAIN;
        boom: "boom/level" = 0.7, GAIN;
        boom_hz: "boom/hz" = 70.0, exp(30.0, 200.0);
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const LAKE_ICE_LEVEL: f32 = 1.25;

pub struct LakeIce {
    sr: f32,
    rng: Rng,
    noise: Noise,
    pews: PewPool,
    snap: Snap,
    boom: Burst,
    boom_lp: [Svf; 2],
    /// Seconds until the next burst of cracks, cracks still to come in this one, and the time
    /// to the next of them.
    next_burst: f32,
    left: u32,
    next_crack: f32,
    air: Air,
}

impl LakeIce {
    /// One crack at distance `d` (0 underfoot .. 1 across the lake), `delay` seconds from now.
    fn crack(&mut self, p: &LakeIceParams, d: f32, amp: f32, delay: f32) {
        let sr = self.sr;
        let rng = &mut self.rng;
        let d = d.clamp(0.0, 1.0);
        let t0 = p.sweep_ms * 0.001 * (2.5 * (d - 0.4)).exp2() * rng.range(0.7, 1.4);
        let a = amp / (1.0 + 1.5 * d);
        let main = (0.07 + 0.3 * d) * p.ring * rng.range(0.7, 1.3);
        let s = Sweep {
            hi: p.top_hz * (-1.3 * d).exp2() * rng.range(0.7, 1.4),
            lo: p.low_hz * rng.range(0.8, 1.25),
            t0,
            n: p.dispersion * rng.range(0.85, 1.15),
            amp: a,
            main,
            tail: main * 4.0,
            tail_share: 0.4,
            pan: 0.8 * rng.next_bipolar(),
        };
        self.pews.spawn(delay, &s, sr);
        // A second path through the sheet: the same crack a little later, slower and softer.
        if rng.next_f32() < p.echoes {
            let echo = Sweep { t0: t0 * rng.range(1.2, 1.8), amp: a * rng.range(0.3, 0.6), pan: -s.pan * 0.5, ..s };
            self.pews.spawn(delay + rng.range(0.015, 0.06), &echo, sr);
        }
        let near = (1.0 - d) * (1.0 - d);
        {
            self.snap.env.hit(p.snap * (0.12 + 0.88 * near) * amp * 0.8, 0.001, 0.008 + 0.03 * d + 0.02 * rng.next_f32(), sr);
        }
    }

    fn boom(&mut self, p: &LakeIceParams, amp: f32) {
        let sr = self.sr;
        let rng = &mut self.rng;
        self.boom.hit(p.boom * amp * 0.9, rng.range(0.01, 0.05), rng.range(0.6, 1.8), sr);
        // The sheet's own low glide under the thud.
        let hz = p.boom_hz * rng.range(0.8, 1.25);
        let s = Sweep { hi: hz * 2.2, lo: hz * 0.75, t0: rng.range(0.05, 0.15), n: 1.0, amp: p.boom * amp * 0.5, main: 0.8, tail: 1.6, tail_share: 0.4, pan: 0.5 * rng.next_bipolar() };
        self.pews.spawn(0.0, &s, sr);
    }

    fn render(&mut self, x: &[f32], p: &LakeIceParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let dt = mid.len() as f32 / sr;
        let (activity, distance) = (x[0], x[1]);
        // Bursts of cracks: 0 at rest (cracks only on trigger) up to 2.5 bursts a second.
        if activity > 0.0 {
            self.next_burst -= dt * 2.5 * activity.powf(1.5);
            if self.next_burst <= 0.0 {
                self.next_burst = -(1.0 - self.rng.next_f32()).ln();
                let mean = 1.0 + p.cluster * 6.0 * activity;
                self.left = (-(1.0 - self.rng.next_f32()).ln() * mean).ceil().clamp(1.0, 20.0) as u32;
                self.next_crack = 0.0;
            }
            if self.rng.next_f32() < dt * 0.25 * activity {
                let a = self.rng.range(0.4, 1.0);
                self.boom(p, a);
            }
        }
        if self.left > 0 {
            self.next_crack -= dt;
            if self.next_crack <= 0.0 {
                self.left -= 1;
                self.next_crack = 0.03 + 0.15 * -(1.0 - self.rng.next_f32()).ln();
                let d = distance + 0.35 * self.rng.next_bipolar();
                // Power-law sizes: most cracks are small.
                let a = 0.15 + 0.85 * self.rng.next_f32().powi(3);
                let delay = self.rng.next_f32() * dt;
                self.crack(p, d, a, delay);
            }
        }
        self.air.set(distance, 16000.0, 3000.0, 1.0 - 0.25 * distance, sr);
        for f in self.boom_lp.iter_mut() {
            f.set(FilterMode::LowPass, p.boom_hz * 1.5, 0.3, sr);
        }
        let (hp, lp) = (hz_coef(1500.0, sr), hz_coef(9000.0, sr));
        let level = p.gain * LAKE_ICE_LEVEL;
        let inv = 1.0 / sr;
        for i in 0..mid.len() {
            let w = self.noise.white();
            let (pm, ps) = self.pews.tick(inv);
            let snap = self.snap.tick(w, hp, lp);
            let b = self.boom_lp[0].tick(w);
            let boom = self.boom_lp[1].tick(b) * self.boom.tick() * 4.0;
            mid[i] = self.air.tick(pm + snap + boom) * level;
            side[i] = ps * width * level;
        }
        self.snap.env.quiet();
        self.boom.quiet();
    }
}

impl Generator for LakeIce {
    type P = LakeIceParams;
    const NAME: &'static str = "lake_ice";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A frozen lake singing: cracks heard as falling 'pews' (dispersion in the ice sheet), snaps close by and deep booms. \
        trigger() cracks the ice once at the current distance (a step on thin ice).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.4, doc: "0 still (cracks only on trigger) .. 1 the lake sings: bursts of cracks and booms" },
        InputSpec { name: "distance", default: 0.4, doc: "Where the cracks are: 0 underfoot (snaps, fast sweeps) .. 1 across the lake (slow, low pews)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.1;

    fn presets() -> Vec<(&'static str, LakeIceParams)> {
        vec![
            ("Thin ice", LakeIceParams { top_hz: 3800.0, sweep_ms: 5.0, snap: 1.0, boom: 0.3, ring: 0.7, ..Default::default() }),
            ("Thick lake ice", LakeIceParams { top_hz: 1800.0, low_hz: 120.0, sweep_ms: 18.0, ring: 1.6, boom: 1.0, boom_hz: 55.0, ..Default::default() }),
            ("Singing lake", LakeIceParams { cluster: 1.0, echoes: 0.8, ring: 1.3, snap: 0.3, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x1CE0_0000);
        LakeIce {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            pews: PewPool::new(),
            snap: Snap::default(),
            boom: Burst::default(),
            boom_lp: [Svf::default(); 2],
            next_burst: 0.3,
            left: 0,
            next_crack: 0.0,
            air: Air::default(),
        }
    }

    fn trigger(&mut self, x: &[f32], p: &LakeIceParams) {
        let a = self.rng.range(0.8, 1.0);
        self.crack(p, x[1], a, 0.0);
    }

    fn block(&mut self, x: &[f32], p: &LakeIceParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &LakeIceParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}

// ---------------------------------------------------------------------------------------------
// glacier
// ---------------------------------------------------------------------------------------------

/// Bending modes of a free-free bar (an icicle or a shard): ratios 1 : 2.76 : 5.40 : 8.93 :
/// 13.3, ring times in seconds at ratio 1, and levels. Ice rings shorter than glass.
const SHARD: [PieceMode; 5] = [(1.0, 0.30, 1.0), (2.757, 0.2, 0.7), (5.404, 0.12, 0.5), (8.933, 0.08, 0.35), (13.34, 0.05, 0.2)];

/// A creak or a groan: stick-slip pulses (a rate that glides) ringing two body resonances.
#[derive(Clone, Copy, Debug, Default)]
struct Creak {
    on: bool,
    t: f32,
    len: f32,
    attack: f32,
    rate0: f32,
    rate1: f32,
    phase: f32,
    amp: f32,
    jitter: f32,
    pan: f32,
    body: [Svf; 2],
    norm: f32,
}

impl Creak {
    #[allow(clippy::too_many_arguments)]
    fn start(&mut self, len: f32, rate0: f32, rate1: f32, hz: f32, res: f32, amp: f32, pan: f32, sr: f32) {
        self.on = true;
        self.t = 0.0;
        self.len = len;
        self.attack = (0.25 * len).min(0.4);
        self.rate0 = rate0;
        self.rate1 = rate1;
        self.amp = amp;
        self.jitter = 0.3;
        self.pan = pan;
        self.body[0].set(FilterMode::BandPass, hz, res, sr);
        self.body[1].set(FilterMode::BandPass, hz * 2.63, res * 0.97, sr);
        // A one-sample slip into a band-pass rings at about 2 g of its size (g = tan(pi f / sr)).
        self.norm = 0.5 / (core::f32::consts::PI * hz / sr).tan().max(1e-4);
    }

    #[inline]
    fn tick(&mut self, dt: f32, r: f32) -> f32 {
        let mut x = 0.0;
        if self.on {
            let u = self.t / self.len;
            let rise = (self.t / self.attack).min(1.0);
            let env = rise * rise * ((self.len - self.t) / (0.3 * self.len)).clamp(0.0, 1.0);
            let rate = self.rate0 * (self.rate1 / self.rate0).powf(u);
            self.phase += rate * dt * (1.0 + self.jitter * r);
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                x = self.amp * env * (0.6 + 0.4 * r.abs());
            }
            self.t += dt;
            if self.t >= self.len {
                self.on = false;
            }
        }
        let a = self.body[0].tick(x);
        let b = self.body[1].tick(x);
        (a + 0.5 * b) * self.norm
    }
}

model_params! {
    /// A glacier or an iceberg: creaks and deep groans of ice under strain, cracks, the fizz of
    /// melting ice releasing its air, and on trigger() a calving: cracks, the collapse and the
    /// wash of the wave.
    GlacierParams / GlacierParamId {
        groan_hz: "groan/hz" = 85.0, exp(30.0, 300.0);
        groan: "groan/level" = 0.8, GAIN;
        creak_hz: "creak/hz" = 520.0, exp(150.0, 2000.0);
        creak: "creak/level" = 0.6, GAIN;
        rate: "strain/events_per_second" = 0.6, exp(0.05, 4.0);
        crack: "crack/level" = 0.6, GAIN;
        fizz: "melt/fizz" = 0.6, GAIN;
        fizz_rate: "melt/pops_per_second" = 500.0, exp(20.0, 3000.0);
        calve: "calving/level" = 1.0, GAIN;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const GLACIER_LEVEL: f32 = 0.9;
const CREAKS: usize = 4;

pub struct Glacier {
    sr: f32,
    rng: Rng,
    noise: Noise,
    creaks: [Creak; CREAKS],
    pews: PewPool,
    snap: Snap,
    fizz: Bubbles,
    shards: Pieces<6>,
    /// Calving: seconds since the trigger (negative: none), the collapse roar, the wash.
    calve_t: f32,
    roar: Burst,
    wash: Burst,
    roar_lp: [Svf; 2],
    wash_lp: Svf,
    lump: SlowNoise,
    air: Air,
}

impl Glacier {
    fn strain_event(&mut self, p: &GlacierParams, stress: f32) {
        let sr = self.sr;
        let rng = &mut self.rng;
        let k = match self.creaks.iter().position(|c| !c.on) {
            Some(k) => k,
            None => return,
        };
        let pan = 0.7 * rng.next_bipolar();
        let roll = rng.next_f32();
        if roll < 0.45 {
            // A groan: slow and deep, a buzz of slow slips through the deep body.
            let r0 = rng.range(18.0, 40.0);
            let len = rng.range(1.2, 4.0);
            let hz = p.groan_hz * rng.range(0.8, 1.25);
            self.creaks[k].start(len, r0, r0 * rng.range(0.6, 1.5), hz, 0.92, p.groan * rng.range(0.4, 1.0) * 0.5, pan, sr);
        } else if roll < 0.85 {
            // A creak: faster, higher, often rising as the strain builds.
            let r0 = rng.range(30.0, 90.0);
            let len = rng.range(0.3, 1.5);
            let hz = p.creak_hz * rng.range(0.7, 1.4);
            self.creaks[k].start(len, r0, r0 * rng.range(0.7, 2.0), hz, 0.94, p.creak * rng.range(0.3, 1.0) * 0.3, pan, sr);
        } else {
            // A crack through the ice, short and low.
            let a = p.crack * (0.3 + 0.7 * rng.next_f32().powi(2)) * (0.5 + 0.5 * stress);
            let s = Sweep { hi: rng.range(900.0, 1800.0), lo: rng.range(90.0, 150.0), t0: rng.range(0.012, 0.036), n: 2.0, amp: a * 0.6, main: 0.12, tail: 0.4, tail_share: 0.3, pan };
            self.pews.spawn(0.0, &s, sr);
            self.snap.env.hit(a * 0.5, 0.001, 0.02, sr);
        }
    }

    fn render(&mut self, x: &[f32], p: &GlacierParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let (stress, melt, distance) = (x[0], x[1], x[2]);
        if stress > 0.0 && self.rng.next_f32() < dt * p.rate * stress * (0.3 + 0.7 * stress) * 2.0 {
            self.strain_event(p, stress);
        }
        // Calving: cracks for about a second, the collapse, the slab hitting the water, the wash.
        let mut debris_p = 0.0;
        if self.calve_t >= 0.0 {
            let (t0, t1) = (self.calve_t, self.calve_t + dt);
            let rng = &mut self.rng;
            if t1 < 1.2 && rng.next_f32() < dt * 9.0 {
                let a = p.calve * rng.range(0.3, 1.0);
                let s = Sweep { hi: rng.range(800.0, 2000.0), lo: rng.range(80.0, 140.0), t0: rng.range(0.01, 0.03), n: 2.0, amp: a * 0.5, main: 0.15, tail: 0.5, tail_share: 0.3, pan: 0.6 * rng.next_bipolar() };
                self.pews.spawn(0.0, &s, sr);
                self.snap.env.hit(a * 0.6, 0.001, 0.03, sr);
            }
            if t0 < 1.0 && t1 >= 1.0 {
                self.roar.hit(p.calve * 1.0, 0.35, 3.5, sr);
            }
            if t0 < 1.7 && t1 >= 1.7 {
                self.wash.hit(p.calve * 0.8, 0.25, 9.0, sr);
                let s = Sweep { hi: 120.0, lo: 40.0, t0: 0.12, n: 1.0, amp: p.calve * 0.7, main: 1.2, tail: 2.5, tail_share: 0.4, pan: 0.0 };
                self.pews.spawn(0.0, &s, sr);
            }
            if (1.0..4.0).contains(&t0) {
                debris_p = 60.0 * (1.0 - (t0 - 1.0) / 3.0) / sr;
            }
            self.calve_t = if t1 > 14.0 { -1.0 } else { t1 };
        }
        let lump = (1.5 * self.lump.advance(3.0, dt)).exp2();
        for f in self.roar_lp.iter_mut() {
            f.set(FilterMode::LowPass, 1400.0, 0.2, sr);
        }
        self.wash_lp.set(FilterMode::LowPass, 2200.0, 0.1, sr);
        self.air.set(distance, 16000.0, 3500.0, 1.0 - 0.3 * distance, sr);
        let fizz_p = p.fizz_rate * melt / sr;
        let fizz_amp = p.fizz * 0.6;
        let (hp, lp) = (hz_coef(1200.0, sr), hz_coef(8000.0, sr));
        let level = p.gain * GLACIER_LEVEL;
        let inv = 1.0 / sr;
        for i in 0..n {
            let w = self.noise.white();
            let r = self.rng.next_bipolar();
            let (mut m, mut s) = self.pews.tick(inv);
            for c in self.creaks.iter_mut() {
                let y = c.tick(inv, r);
                m += y;
                s += y * c.pan;
            }
            if fizz_p > 0.0 && self.rng.next_f32() < fizz_p {
                let radius = 0.35 * 4.0f32.powf(self.rng.next_f32());
                let a = fizz_amp * self.rng.next_f32().powi(2);
                self.fizz.spawn(minnaert_hz(radius), a, 0.0, 2.0, sr);
            }
            m += self.fizz.tick() + self.snap.tick(w, hp, lp);
            if debris_p > 0.0 && self.rng.next_f32() < debris_p {
                let a = p.calve * 0.4 * self.rng.next_f32().powi(2);
                let hz = 300.0 * self.rng.range(1.0, 8.0);
                let pan = 0.6 * self.rng.next_bipolar();
                self.shards.spawn(0.0, hz, &SHARD, 0.5, a, pan, sr);
            }
            let (dm, ds) = self.shards.tick();
            m += dm;
            s += ds;
            if self.roar.env > 0.0 || self.roar.target > 0.0 {
                let y = self.roar_lp[0].tick(w);
                m += self.roar_lp[1].tick(y) * self.roar.tick() * lump * 1.2;
            }
            if self.wash.env > 0.0 || self.wash.target > 0.0 {
                m += self.wash_lp.tick(self.noise.white()) * self.wash.tick() * 0.6;
            }
            mid[i] = self.air.tick(m) * level;
            side[i] = s * width * level;
        }
        self.fizz.end_block(1e-5);
        self.shards.end_block();
        self.snap.env.quiet();
        self.roar.quiet();
        self.wash.quiet();
    }
}

impl Generator for Glacier {
    type P = GlacierParams;
    const NAME: &'static str = "glacier";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A glacier or an iceberg: creaks, deep groans and cracks of ice under strain, the fizz of melting ice, and on trigger() a calving (cracks, collapse, wave).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "stress", default: 0.4, doc: "0 at rest .. 1 restless: creaks, groans and cracks come often and loud" },
        InputSpec { name: "melt", default: 0.3, doc: "0 frozen .. 1 melting into water: the fizz of tiny air bubbles bursting free" },
        InputSpec { name: "distance", default: 0.2, doc: "0 on the ice .. 1 far across the fjord" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.1;

    fn presets() -> Vec<(&'static str, GlacierParams)> {
        vec![
            ("Iceberg", GlacierParams { groan: 0.6, creak: 0.5, rate: 1.0, fizz: 1.0, fizz_rate: 900.0, ..Default::default() }),
            ("Ice cave", GlacierParams { groan: 1.0, groan_hz: 60.0, creak: 0.8, rate: 1.2, fizz: 0.2, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x6A1C_0000);
        Glacier {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            creaks: [Creak::default(); CREAKS],
            pews: PewPool::new(),
            snap: Snap::default(),
            fizz: Bubbles::new(),
            shards: Pieces::new(),
            calve_t: -1.0,
            roar: Burst::default(),
            wash: Burst::default(),
            roar_lp: [Svf::default(); 2],
            wash_lp: Svf::default(),
            lump: SlowNoise::new(seed ^ 3),
            air: Air::default(),
        }
    }

    fn trigger(&mut self, _x: &[f32], _p: &GlacierParams) {
        self.calve_t = 0.0;
    }

    fn block(&mut self, x: &[f32], p: &GlacierParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &GlacierParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}

// ---------------------------------------------------------------------------------------------
// icicle
// ---------------------------------------------------------------------------------------------

model_params! {
    /// An icicle snapping off and shattering: the snap and the stub ringing, the fall, then the
    /// icicle and its shards ringing like glass but shorter.
    IcicleParams / IcicleParamId {
        hz: "ice/hz" = 1500.0, exp(400.0, 5000.0);
        ring: "ice/ring" = 0.6, exp(0.2, 3.0);
        height: "fall/height_m" = 1.5, lin(0.0, 5.0);
        shards: "shatter/pieces" = 8.0, lin(0.0, 14.0);
        crunch: "shatter/crunch" = 0.7, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const ICICLE_LEVEL: f32 = 0.9;

pub struct Icicle {
    sr: f32,
    rng: Rng,
    noise: Noise,
    pieces: Pieces<14>,
    crack: Burst,
    crunch: Burst,
    /// Samples until the icicle lands (negative: it has).
    land: i32,
    land_amp: f32,
    crack_bp: Svf,
    crunch_hp: Svf,
    /// The clatter of crushed ice after the landing: a decaying rain of tiny clicks.
    clatter_dust: PowerDust,
    clatter: f32,
    clatter_k: f32,
    click: Burst,
    click_hp: OnePole,
    /// The landing's body: the icicle's weight hitting the ground.
    thud: Burst,
    thud_lp: Svf,
    air: Air,
    pitch: f32,
    t: f32,
    end: f32,
}

impl Icicle {
    fn max_len(p: &IcicleParams) -> f32 {
        (2.0 * p.height / 9.81).sqrt() * 1.2 + 2.8 + 1.0 * p.ring
    }

    fn render(&mut self, p: &IcicleParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        if self.t < 0.0 {
            mid.iter_mut().chain(side.iter_mut()).for_each(|s| *s = 0.0);
            return;
        }
        self.crack_bp.set(FilterMode::BandPass, 3500.0 * self.pitch, 0.2, sr);
        self.crunch_hp.set(FilterMode::HighPass, 2000.0 * self.pitch, 0.1, sr);
        self.thud_lp.set(FilterMode::LowPass, 700.0 * self.pitch, 0.3, sr);
        let level = p.gain * ICICLE_LEVEL;
        let click_hp = hz_coef(2500.0 * self.pitch, sr);
        for i in 0..mid.len() {
            if self.land == 0 {
                self.crunch.hit(self.land_amp * p.crunch * 0.9, 0.0005, 0.12, sr);
                self.thud.hit(self.land_amp * p.crunch * 5.0, 0.001, 0.08, sr);
                // Shattered ice: hundreds of tiny pieces skittering, fading over about a second.
                self.clatter = 500.0 * self.land_amp * p.crunch;
            }
            self.land -= 1;
            if self.clatter > 1.0 {
                let a = self.clatter_dust.tick(self.clatter / sr, 3.0);
                if a > 0.0 {
                    let t60 = self.rng.range(0.002, 0.008);
                    self.click.hit(a * 0.5 * self.land_amp, 0.0002, t60, sr);
                }
                self.clatter *= self.clatter_k;
            }
            let w = self.noise.white();
            let (m, s) = self.pieces.tick();
            let crack = self.crack_bp.tick(w) * self.crack.tick();
            let crunch = self.crunch_hp.tick(w) * self.crunch.tick();
            let click = self.click_hp.hp(w, click_hp) * self.click.tick();
            let thud = self.thud_lp.tick(w) * self.thud.tick();
            mid[i] = self.air.tick(m + crack + crunch + click + thud) * level;
            side[i] = s * width * level;
        }
        self.pieces.end_block();
        self.crack.quiet();
        self.crunch.quiet();
        self.click.quiet();
        self.thud.quiet();
        self.t += mid.len() as f32 / sr;
        if self.t > self.end || (self.land < 0 && self.clatter <= 1.0 && !self.pieces.active() && self.crunch.env == 0.0 && self.click.env == 0.0 && self.thud.env == 0.0 && self.crack.env == 0.0) {
            self.t = -1.0;
        }
    }
}

impl Generator for Icicle {
    type P = IcicleParams;
    const NAME: &'static str = "icicle";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "An icicle snapping off and shattering: a snap, the fall, then glassy ringing shards.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "A small tink .. a big icicle smashing" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at the listener .. 1 far off (duller, quieter)" },
        InputSpec { name: "size", default: 0.5, doc: "0 a finger of ice (high, short) .. 1 a huge icicle (low, long)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, IcicleParams)> {
        vec![
            ("Tinkle", IcicleParams { hz: 2600.0, height: 0.6, shards: 9.0, crunch: 0.4, ..Default::default() }),
            ("Big icicle", IcicleParams { hz: 900.0, ring: 1.4, height: 3.0, shards: 5.0, crunch: 1.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x1C1C_0000);
        Icicle {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            pieces: Pieces::new(),
            crack: Burst::default(),
            crunch: Burst::default(),
            land: -1,
            land_amp: 0.0,
            crack_bp: Svf::default(),
            crunch_hp: Svf::default(),
            clatter_dust: PowerDust::new(seed ^ 3),
            clatter: 0.0,
            clatter_k: (-1.0 / (0.4 * sr)).exp(),
            click: Burst::default(),
            click_hp: OnePole::default(),
            thud: Burst::default(),
            thud_lp: Svf::default(),
            air: Air::default(),
            pitch: 1.0,
            t: -1.0,
            end: 0.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &IcicleParams) {
        let sr = self.sr;
        let (power, distance, size) = (x[0], x[1], x[2]);
        let v = p.variation;
        let rng = &mut self.rng;
        let scale = size_scale(size);
        let hz = p.hz / scale * self.pitch * (1.0 + 0.15 * v * rng.next_bipolar());
        let ring = p.ring * scale.powf(0.6);
        let amp = 0.25 + 0.75 * power;
        // The snap, and the stub left on the eave ringing a little lower.
        self.crack.hit(amp * 0.5, 0.001, 0.012, sr);
        self.pieces.spawn(0.0, hz * 0.7, &SHARD, ring * 0.4, amp * 0.25, 0.3 * rng.next_bipolar(), sr);
        // The fall, then the icicle lands and breaks into shards that bounce and ring.
        let fall = (2.0 * p.height / 9.81).sqrt() * (1.0 + 0.15 * v * rng.next_bipolar());
        self.land = (fall * sr) as i32;
        self.land_amp = amp;
        self.pieces.spawn(fall, hz, &SHARD, ring, amp * 0.6, 0.2 * rng.next_bipolar(), sr);
        let count = (p.shards * (0.5 + 0.5 * power)).round() as usize;
        let mut t = fall;
        for _ in 0..count {
            t += 0.005 + 0.06 * -(1.0 - rng.next_f32()).ln();
            let k = rng.range(1.2, 4.5);
            let a = amp * 0.45 * rng.next_f32().powf(2.0).max(0.05);
            self.pieces.spawn(t, hz * k, &SHARD, ring / k.sqrt(), a, 0.8 * rng.next_bipolar(), sr);
        }
        self.air.set(distance, 18000.0, 1500.0, 1.0 - 0.75 * distance, sr);
        self.air.reset();
        self.clatter = 0.0;
        self.t = 0.0;
        self.end = Self::max_len(p) - 0.05;
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &IcicleParams) -> Option<f32> {
        Some(Self::max_len(p))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &IcicleParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &IcicleParams, left: &mut [f32], right: &mut [f32]) {
        self.render(p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}
