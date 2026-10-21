//! A cave, from a small grotto to a cathedral cavern: a deep room tone, drips near and far
//! (the `drip` generator itself), pebbles falling now and then, the moan of air at the
//! entrance (the `wind` generator, tuned low), all sent into [`Cavern`], a long feedback-delay
//! reverb built from the engine's delay lines.

use super::{instance_seed, stone_modes, PieceMode, Pieces};
use crate::blocks::{hz_coef, mix_seed, DelayLine, OnePole, SlowNoise, BLOCK};
use crate::filter::{FilterMode, Svf};
use crate::generators::nature::{Wind, WindParams};
use crate::generators::water::{Drip, DripParams};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// Cavern: a big feedback-delay reverb
// ---------------------------------------------------------------------------------------------

/// Delay line lengths in ms for a room of scale 1; mutually prime-ish so the echoes never line
/// up into a pitch.
const FDN_MS: [f32; 8] = [37.1, 43.7, 53.9, 61.3, 71.9, 83.3, 97.1, 109.7];
/// Largest room scale (a cathedral cavern): lines up to ~450 ms, echoes you can count.
pub const CAVERN_MAX_SCALE: f32 = 4.0;
const ECHO_MAX_S: f32 = 0.6;

/// A long reverb for caves and halls: an 8-line feedback delay network (Householder mixing, a
/// low-pass in every line so the treble dies first, as on rock) plus a slap echo off the far
/// wall. `scale` (1 small .. [`CAVERN_MAX_SCALE`]) stretches every line, `rt60` sets the decay.
/// Allocates in `new` only (about 1.5 MB at 48 kHz); a host can run any buffer through it.
#[derive(Clone, Debug)]
pub struct Cavern {
    lines: [DelayLine; 8],
    lp: [OnePole; 8],
    echo: DelayLine,
    echo_lp: OnePole,
    send_hp: OnePole,
    len: [f32; 8],
    gain: [f32; 8],
    lp_coef: f32,
    echo_len: f32,
    echo_fb: f32,
    hp_coef: f32,
    sr: f32,
}

impl Cavern {
    pub fn new(sr: f32) -> Self {
        let max = |ms: f32| (ms * 0.001 * sr * CAVERN_MAX_SCALE * 1.05) as usize + 4;
        Cavern {
            lines: FDN_MS.map(|ms| DelayLine::new(max(ms))),
            lp: [OnePole::default(); 8],
            echo: DelayLine::new((ECHO_MAX_S * sr) as usize + 4),
            echo_lp: OnePole::default(),
            send_hp: OnePole::default(),
            len: [1.0; 8],
            gain: [0.0; 8],
            lp_coef: 1.0,
            echo_len: 1.0,
            echo_fb: 0.0,
            hp_coef: hz_coef(60.0, sr),
            sr,
        }
    }

    /// Set the room for this block: `scale` 1..4, `rt60` seconds, `damping` 0..1 (darker tail),
    /// `echo` 0..1 (the far wall's slap, `echo_s` seconds away).
    pub fn set(&mut self, scale: f32, rt60: f32, damping: f32, echo: f32, echo_s: f32) {
        let scale = scale.clamp(0.25, CAVERN_MAX_SCALE);
        for ((len, gain), ms) in self.len.iter_mut().zip(self.gain.iter_mut()).zip(FDN_MS) {
            *len = ms * 0.001 * self.sr * scale;
            *gain = 10f32.powf(-3.0 * *len / (self.sr * rt60.max(0.1)));
        }
        self.lp_coef = hz_coef(9000.0 * (-3.0 * damping.clamp(0.0, 1.0)).exp2(), self.sr);
        self.echo_len = (echo_s.clamp(0.02, ECHO_MAX_S) * self.sr).min(self.echo.max_delay());
        self.echo_fb = 0.45 * echo.clamp(0.0, 1.0);
    }

    /// One sample in; (left, right) wet out.
    #[inline]
    pub fn tick(&mut self, x: f32) -> (f32, f32) {
        let x = self.send_hp.hp(x, self.hp_coef);
        // The far wall: a slap echo that repeats a few times, darker each time.
        let e = self.echo.read(self.echo_len);
        let e_in = x + self.echo_lp.lp(e, 0.35) * self.echo_fb;
        self.echo.write(e_in);
        let input = x + e * self.echo_fb;
        let mut y = [0.0f32; 8];
        for (k, out) in y.iter_mut().enumerate() {
            let v = self.lines[k].read(self.len[k]);
            *out = self.lp[k].lp(v, self.lp_coef) * self.gain[k];
        }
        // Householder: every line gets its own output minus a quarter of the sum (lossless).
        let s = y.iter().sum::<f32>() * 0.25;
        for (line, out) in self.lines.iter_mut().zip(y) {
            line.write(out - s + input * 0.35);
        }
        let l = y[0] - y[2] + y[4] - y[6] + 0.5 * (y[1] + y[5]);
        let r = y[1] - y[3] + y[5] - y[7] + 0.5 * (y[2] + y[6]);
        (l, r)
    }

    pub fn clear(&mut self) {
        for l in self.lines.iter_mut() {
            l.clear();
        }
        self.echo.clear();
        self.lp = [OnePole::default(); 8];
    }
}

// ---------------------------------------------------------------------------------------------
// cave
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A cave: room tone, drips near and far, pebbles falling, the entrance's moan, and a long
    /// reverb that grows with the cave.
    CaveParams / CaveParamId {
        tone: "room/tone" = 1.0, GAIN;
        tone_hz: "room/tone_hz" = 1500.0, exp(200.0, 6000.0);
        reverb: "space/reverb" = 0.6, UNIT;
        rt_small: "space/rt60_small_s" = 1.4, lin(0.3, 4.0);
        rt_big: "space/rt60_big_s" = 7.0, lin(2.0, 15.0);
        damping: "space/damping" = 0.45, UNIT;
        echo: "space/echo" = 0.5, UNIT;
        drips: "drips/level" = 1.0, GAIN;
        drip_mm: "drips/bubble_mm" = 4.0, exp(0.8, 8.0);
        pebbles: "pebbles/level" = 0.4, GAIN;
        pebble_rate: "pebbles/per_minute" = 3.0, exp(0.1, 60.0);
        moan: "entrance/moan" = 0.7, GAIN;
        moan_hz: "entrance/hz" = 170.0, exp(50.0, 600.0);
        width: "space/width" = 0.8, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const CAVE_LEVEL: f32 = 1.3;

pub struct Cave {
    sr: f32,
    rng: Rng,
    noise: Noise,
    tone_lp: [Svf; 2],
    drift: SlowNoise,
    near: Drip,
    far: Drip,
    near_p: DripParams,
    far_p: DripParams,
    far_lp: [OnePole; 2],
    wind: Wind,
    wind_p: WindParams,
    pebbles: Pieces<8>,
    stone: [PieceMode; 6],
    grit: [f32; 2],
    grit_lp: Svf,
    cavern: Box<Cavern>,
    buf: [[f32; BLOCK]; 3],
}

impl Cave {
    /// A stone kicked loose: a few bounces of a pebble or two, smaller and quieter each time.
    fn pebble_fall(&mut self, size: f32, amp: f32) {
        let sr = self.sr;
        let rng = &mut self.rng;
        let stones = 1 + (rng.next_f32() * 3.0) as usize;
        let mut t = 0.0;
        let stone = self.stone;
        for _ in 0..stones {
            let hz = rng.range(900.0, 2600.0) * (-0.5 * size).exp2();
            let pan = 0.8 * rng.next_bipolar();
            let mut a = amp * rng.range(0.4, 1.0);
            let mut gap = rng.range(0.12, 0.3);
            let bounces = 2 + (rng.next_f32() * 4.0) as usize;
            let mut tb = t;
            for _ in 0..bounces {
                self.pebbles.spawn(tb, hz * rng.range(0.95, 1.05), &stone, 0.4, a * 0.5, pan, sr);
                tb += gap;
                gap *= rng.range(0.5, 0.75);
                a *= rng.range(0.45, 0.7);
            }
            t += rng.range(0.05, 0.4);
        }
        self.grit[0] = amp * 0.25;
        self.grit[1] = 0.0;
    }

    fn render(&mut self, x: &[f32], p: &CaveParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let (size, drips, wind) = (x[0], x[1], x[2]);
        // The cave: lines from 1x to 4x, the tail from rt_small to rt_big, evenly in octaves.
        let scale = (2.0 * size).exp2();
        let rt = p.rt_small * (p.rt_big / p.rt_small).powf(size);
        self.cavern.set(scale, rt, p.damping, p.echo, 0.06 + 0.4 * size);
        if self.rng.next_f32() < p.pebble_rate / 60.0 * dt {
            let a = p.pebbles * (0.2 + 0.8 * self.rng.next_f32().powi(2));
            self.pebble_fall(size, a);
        }
        // Drips: one near (heard dry), one deeper in (mostly its echoes).
        let drip_rate = 0.02 + 0.25 * drips;
        self.near_p.radius = p.drip_mm;
        self.far_p.radius = p.drip_mm * 1.2;
        let xn = [if drips > 0.0 { drip_rate } else { 0.0 }, 0.55, 1.0];
        let xf = [if drips > 0.0 { drip_rate + 0.05 } else { 0.0 }, 0.6, 1.0];
        let (near_p, far_p) = (self.near_p, self.far_p);
        let [b0, b1, b2] = &mut self.buf;
        self.near.block(&xn, &near_p, &mut b0[..n]);
        self.far.block(&xf, &far_p, &mut b1[..n]);
        // The entrance: a slow, low draught.
        self.wind_p.howl_hz = p.moan_hz;
        let wind_p = self.wind_p;
        self.wind.block(&[0.25 + 0.6 * wind, 0.7], &wind_p, &mut b2[..n]);
        let moan = p.moan * wind * wind.sqrt() * 0.7;
        let drift = (0.6 * self.drift.advance(0.08, dt)).exp2();
        self.tone_lp[0].set(FilterMode::LowPass, p.tone_hz * (1.0 - 0.5 * size), 0.0, sr);
        self.tone_lp[1].set(FilterMode::HighPass, 70.0 * (1.0 - 0.4 * size), 0.0, sr);
        self.grit_lp.set(FilterMode::LowPass, 2500.0, 0.1, sr);
        let tone = p.tone * drift * (0.6 + 0.6 * size) * 0.25;
        let far_coef = hz_coef(2500.0 * (-size).exp2(), sr);
        // In a big cavern the reverberant field outweighs the sound itself.
        let wet = p.reverb * (0.4 + 1.2 * size) * 1.4;
        let grit_k = (-1.0 / (0.03 * sr)).exp();
        let level = p.gain * CAVE_LEVEL;
        let drips_l = p.drips;
        for i in 0..n {
            let w = self.noise.white();
            let t = self.tone_lp[0].tick(self.noise.pink());
            let t = self.tone_lp[1].tick(t);
            let room = t * tone;
            let (pm, ps) = self.pebbles.tick();
            self.grit[0] *= grit_k;
            let grit = self.grit_lp.tick(w) * self.grit[0];
            let near = b0[i] * drips_l;
            let f = self.far_lp[0].lp(b1[i], far_coef);
            let far = self.far_lp[1].lp(f, far_coef) * drips_l * 0.5;
            let m = b2[i] * moan;
            let dry = room + near + far * 0.3 + pm + grit + m * 0.8;
            let send = near * 0.6 + far + pm * 0.8 + grit + m * 0.5 + room * 0.3;
            let (wl, wr) = self.cavern.tick(send);
            let (wl, wr) = (wl * wet, wr * wet);
            let wm = 0.5 * (wl + wr);
            let ws = 0.5 * (wl - wr) * width;
            left[i] = (dry + wm + ws + ps * width * 0.5) * level;
            right[i] = (dry + wm - ws - ps * width * 0.5) * level;
        }
        self.pebbles.end_block();
    }
}

impl Generator for Cave {
    type P = CaveParams;
    const NAME: &'static str = "cave";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A cave from a grotto to a cathedral cavern: a deep room tone, drips near and far with long echoes, pebbles falling, the moan of air at the entrance, and a long reverb that grows with the cave. \
        trigger() knocks a stone loose.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "size", default: 0.5, doc: "0 a small cave (1.4 s tail) .. 1 a cathedral cavern (7 s tail, distinct echoes)" },
        InputSpec { name: "drips", default: 0.4, doc: "0 dry .. 1 dripping everywhere" },
        InputSpec { name: "wind", default: 0.3, doc: "Air moving at the entrance: 0 still .. 1 a moaning draught" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.5;

    fn presets() -> Vec<(&'static str, CaveParams)> {
        vec![
            ("Grotto", CaveParams { rt_small: 0.9, rt_big: 3.0, echo: 0.2, moan: 0.4, pebbles: 0.3, ..Default::default() }),
            ("Cathedral cavern", CaveParams { rt_small: 3.0, rt_big: 10.0, echo: 0.7, damping: 0.35, tone: 0.5, ..Default::default() }),
            ("Mine shaft", CaveParams { tone_hz: 60.0, moan: 1.0, moan_hz: 110.0, echo: 0.6, pebble_rate: 8.0, drips: 0.6, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xCA7E_0000);
        let drip = DripParams { regular: 0.3, ring: 0.8, room: 0.0, rebound: 0.5, ..Default::default() };
        let wind = WindParams { howl_hz: 170.0, howl_res: 0.85, howl_level: 0.8, rumble_level: 0.6, hiss_level: 0.01, whistle_level: 0.0, gust_rate: 0.12, buffet: 0.0, howl_overtone: 0.25, gain: 1.0, ..Default::default() };
        Cave {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            tone_lp: [Svf::default(); 2],
            drift: SlowNoise::new(seed ^ 3),
            near: Drip::new(sr),
            far: Drip::new(sr),
            near_p: drip,
            far_p: DripParams { regular: 0.2, ..drip },
            far_lp: [OnePole::default(); 2],
            wind: Wind::new(sr),
            wind_p: wind,
            pebbles: Pieces::new(),
            stone: stone_modes(),
            grit: [0.0; 2],
            grit_lp: Svf::default(),
            cavern: Box::new(Cavern::new(sr)),
            buf: [[0.0; BLOCK]; 3],
        }
    }

    fn trigger(&mut self, x: &[f32], p: &CaveParams) {
        let a = p.pebbles.max(0.3) * self.rng.range(0.7, 1.0);
        self.pebble_fall(x[0], a);
    }

    fn block(&mut self, x: &[f32], p: &CaveParams, out: &mut [f32]) {
        let mut right = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut right[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &CaveParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}
