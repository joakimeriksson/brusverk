//! `fuel_blast`: a vehicle's fuel tank going up.
//!
//! Transcribed from a CC0 recording of a close, heavy explosion (Freesound 235968, tommccann;
//! `target/refs/explosion`): the level of fourteen bands, 20 Hz to 16 kHz, from the shock to
//! seven seconds later. Noise in the same bands follows those levels, so the whole spectrum hits
//! within 40 ms, stays dense for two seconds and then goes dark from the top down. Under it lie
//! what the recording has less of: a lifted low end and two falling sub thumps, the tank bursting
//! and the vapour catching. Overload glues it together, as it does in the recording.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::blocks::{hz_coef, mix_seed, DelayLine, OnePole, SlowNoise, BLOCK};
use crate::math::{db_to_gain, Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

model_params! {
    /// A fuel explosion. 0.5 (1.0 for size) is the blast as designed.
    BlastParams / BlastParamId {
        size: "blast/size" = 1.0, exp(0.4, 2.5);
        depth: "blast/depth" = 0.5, UNIT;
        punch: "blast/punch" = 0.5, UNIT;
        roar: "blast/roar" = 0.5, UNIT;
        tail: "blast/tail" = 0.5, UNIT;
        echo: "blast/echo" = 0.5, UNIT;
        brightness: "blast/brightness" = 0.5, UNIT;
        variation: "blast/variation" = 0.5, UNIT;
        gain: "master/gain" = 0.9, GAIN;
    }
}

/// Echo times (s), levels and sides: the blast coming back off hills and walls.
const ECHOES: [(f32, f32, f32); 4] = [(0.27, 0.40, -0.7), (0.46, 0.30, 0.8), (0.83, 0.24, -0.4), (1.31, 0.15, 0.5)];

/// Band edges (Hz), moments (s after the shock) and the recording's levels there (dB).
const EDGES: [f32; 15] =
    [20.0, 35.0, 60.0, 100.0, 160.0, 250.0, 400.0, 630.0, 1000.0, 1600.0, 2500.0, 4000.0, 6300.0, 10000.0, 16000.0];
const BANDS: usize = 14;
const TIMES: [f32; 23] = [
    0.0, 0.012, 0.045, 0.08, 0.13, 0.18, 0.28, 0.38, 0.48, 0.63, 0.78, 0.98, 1.23, 1.48, 1.73, 1.98, 2.48, 2.98, 3.48, 3.98, 4.98, 5.98,
    6.98,
];
#[rustfmt::skip]
const LEVELS: [[i8; 23]; BANDS] = [
    [-24, -24, -27, -25, -26, -31, -23, -22, -19, -21, -21, -22, -24, -26, -25, -25, -29, -31, -35, -36, -40, -51, -72],
    [-20, -15, -19, -20, -19, -21, -18, -15, -9, -14, -16, -17, -17, -20, -20, -20, -21, -25, -28, -32, -40, -49, -69],
    [-23, -16, -15, -14, -14, -13, -18, -13, -11, -11, -14, -13, -13, -14, -16, -17, -20, -24, -26, -30, -39, -49, -73],
    [-17, -11, -16, -12, -7, -6, -10, -11, -14, -13, -13, -13, -14, -15, -16, -15, -19, -23, -26, -31, -40, -52, -77],
    [-17, -16, -9, -8, -10, -12, -11, -14, -14, -16, -15, -14, -16, -16, -17, -18, -22, -26, -29, -33, -41, -54, -76],
    [-15, -20, -15, -11, -13, -16, -15, -16, -17, -17, -16, -15, -17, -19, -19, -21, -23, -26, -31, -37, -46, -59, -78],
    [-20, -24, -16, -16, -13, -16, -16, -16, -18, -18, -17, -18, -19, -21, -23, -24, -27, -31, -36, -41, -50, -62, -82],
    [-26, -18, -17, -15, -16, -16, -17, -18, -19, -20, -20, -20, -22, -24, -26, -28, -31, -35, -40, -46, -55, -68, -83],
    [-26, -16, -13, -16, -16, -15, -19, -19, -20, -21, -20, -22, -24, -26, -28, -30, -33, -38, -43, -52, -61, -72, -85],
    [-24, -18, -15, -17, -18, -18, -18, -19, -22, -22, -21, -22, -25, -27, -29, -32, -36, -41, -47, -59, -68, -74, -85],
    [-21, -15, -14, -16, -19, -17, -19, -21, -23, -23, -23, -25, -28, -31, -32, -36, -41, -46, -53, -66, -73, -77, -86],
    [-27, -8, -12, -14, -15, -16, -20, -19, -22, -22, -20, -23, -26, -27, -29, -33, -38, -46, -51, -68, -72, -76, -84],
    [-28, -15, -16, -19, -20, -20, -26, -25, -27, -27, -26, -30, -33, -35, -37, -41, -46, -55, -60, -76, -74, -79, -88],
    [-41, -20, -24, -26, -29, -28, -37, -36, -39, -42, -41, -46, -52, -55, -61, -66, -73, -77, -79, -86, -80, -89, -95],
];

/// Two equal band-pass sections in a row, unity at the centre.
#[derive(Clone, Copy, Default)]
struct Band {
    b0: f32,
    a1: f32,
    a2: f32,
    z: [[f32; 2]; 2],
}

impl Band {
    /// `width` is the noise bandwidth (Hz) of the pair.
    fn set(&mut self, centre: f32, width: f32, sr: f32) {
        let w = TAU * centre.min(0.45 * sr) / sr;
        let alpha = w.sin() * 0.5 * (width * 1.27 / centre);
        let a0 = 1.0 / (1.0 + alpha);
        self.b0 = alpha * a0;
        self.a1 = -2.0 * w.cos() * a0;
        self.a2 = (1.0 - alpha) * a0;
    }

    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let mut x = x;
        for z in &mut self.z {
            let y = self.b0 * x + z[0];
            z[0] = z[1] - self.a1 * y;
            z[1] = -self.b0 * x - self.a2 * y;
            x = y;
        }
        x
    }
}

static INSTANCE: AtomicU32 = AtomicU32::new(0);

/// `fuel_blast`.
pub struct FuelBlast {
    sr: f32,
    on: bool,
    t: f32,
    left_s: f32,
    power: f32,
    distance: f32,
    pitch: f32,
    rng: Rng,
    /// Re-rolled on every trigger: when the vapour catches, tuning, and the echoes' spacing.
    catch: f32,
    tune: f32,
    spread: f32,
    ph: [f32; 2],
    noise: [Noise; 2],
    sway: [SlowNoise; 2],
    /// This blast's own balance, dB per band.
    own: [f32; BANDS],
    gains: [f32; BANDS],
    mid: [Band; BANDS],
    side: [Band; BANDS],
    lines: DelayLine,
    echo_lp: [OnePole; 2],
    far: [[OnePole; 2]; 2],
    dc: [OnePole; 2],
}

/// Rises over `a` seconds, then falls with time constant `d`.
#[inline]
fn swell(t: f32, a: f32, d: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else {
        let up = (t / a).min(1.0);
        up * up * (3.0 - 2.0 * up) * (-(t - a).max(0.0) / d).exp()
    }
}

impl FuelBlast {
    fn seconds(p: &BlastParams) -> f32 {
        Self::stretch(p) * 6.4 + 0.1
    }

    /// How much longer than the recording it lasts.
    fn stretch(p: &BlastParams) -> f32 {
        p.size.sqrt() * (0.6 + 0.8 * p.tail)
    }

    fn render(&mut self, p: &BlastParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let bdt = left.len() as f32 * dt;
        // A bigger fire is lower and takes longer.
        let size = p.size * (0.6 + 0.4 * self.power);
        let slow = size.sqrt();
        let tune = self.tune * self.pitch / size.powf(0.35);
        // The recording's clock: the hit keeps its pace, what follows stretches.
        let now = self.t + bdt;
        let at = if now < 0.05 { now } else { 0.05 + (now - 0.05) / Self::stretch(p) };
        let k = TIMES.iter().rposition(|&x| x <= at).unwrap_or(0).min(TIMES.len() - 2);
        let f = ((at - TIMES[k]) / (TIMES[k + 1] - TIMES[k])).clamp(0.0, 1.0);
        let sway = [2.0 * self.sway[0].advance(2.6 / slow, bdt), 2.0 * self.sway[1].advance(3.3 / slow, bdt)];
        let tilt = 14.0 * (p.brightness - 0.5) + 9.0 * (self.power - 1.0);
        let hit = 12.0 * (p.punch - 0.5) * (1.0 - at / 0.15).max(0.0);
        let mut to = [0.0; BANDS];
        for (b, to) in to.iter_mut().enumerate() {
            let (lo, hi) = (EDGES[b], EDGES[b + 1]);
            let (centre, bw) = ((lo * hi).sqrt() * tune, (hi - lo) * tune);
            self.mid[b].set(centre, bw, sr);
            self.side[b].set(centre, bw, sr);
            let mut db = LEVELS[b][k] as f32 * (1.0 - f) + LEVELS[b][k + 1] as f32 * f + self.own[b] + hit;
            db += match b {
                0 => 18.0 * p.depth - 4.0,
                1 | 2 => 18.0 * p.depth - 1.0,
                3 => 10.0 * p.depth - 1.0,
                4..=7 => 3.0 + 12.0 * (p.roar - 0.5),
                _ => 4.5 + tilt * (b - 7) as f32 / 4.0,
            };
            db += if b < 5 { sway[0] } else { sway[1] };
            // White noise of 1/sqrt(3) rms, spread over the whole spectrum.
            *to = db_to_gain(db) * (3.0 * 0.5 * sr / bw).sqrt();
        }
        let step = 1.0 / left.len() as f32;
        let dc = hz_coef(24.0, sr);
        let e_lp = hz_coef(850.0, sr);
        // Air takes the top off with distance, then the crack; the boom carries.
        let far = hz_coef(17000.0 * (260.0f32 / 17000.0).powf(self.distance.powf(0.8)), sr);
        let level = (0.3 + 0.7 * self.power) * (1.0 - 0.6 * self.distance) * p.gain;
        let deep = 0.2 + 0.7 * p.depth;
        let drive = 0.95 + 0.7 * p.punch;
        let echo = 0.9 * p.echo * (1.0 + 0.6 * self.distance);
        for i in 0..left.len() {
            let t = self.t;
            let c = t - self.catch * slow;
            self.t += dt;
            self.left_s -= dt;
            // Fade over the last moments, so the end is an end.
            let end = (self.left_s / 0.6).clamp(0.0, 1.0);
            // Two thumps: the tank, then the vapour.
            let f0 = (43.0 + 92.0 * (-t / (0.055 * slow)).exp()) * tune;
            let f1 = (37.0 + 40.0 * (-c.max(0.0) / (0.2 * slow)).exp()) * tune;
            self.ph[0] = (self.ph[0] + f0 * dt).fract();
            if c > 0.0 {
                self.ph[1] = (self.ph[1] + f1 * dt).fract();
            }
            let thump = (TAU * self.ph[0]).sin() * swell(t, 0.003, 0.20 * slow) * 1.15 + (TAU * self.ph[1]).sin() * swell(c, 0.035, 0.70 * slow);
            let (nm, ns) = (self.noise[0].white(), self.noise[1].white());
            let (mut m, mut s) = (0.0, 0.0);
            for b in 0..BANDS {
                self.gains[b] += (to[b] - self.gains[b]) * step * (i + 1) as f32;
                m += self.mid[b].tick(nm) * self.gains[b];
                // The low end stays in the middle.
                if width > 0.0 && b > 3 {
                    s += self.side[b].tick(ns) * self.gains[b];
                }
            }
            let dry = m + thump * deep;
            self.lines.write(self.echo_lp[0].lp(m, e_lp));
            let (mut em, mut es) = (0.0, 0.0);
            for (at, g, side) in ECHOES {
                let y = self.lines.read((at * self.spread * sr).min(self.lines.max_delay())) * g;
                em += y;
                es += y * side;
            }
            let (mid, side) = (dry + em * echo, (0.7 * s + es * echo) * width);
            for (k, o) in [&mut left[i], &mut right[i]].into_iter().enumerate() {
                let y = if k == 0 { mid + side } else { mid - side };
                // Overload is part of the sound, and it gives small speakers harmonics of the thumps.
                let y = (y * drive).tanh();
                let y = self.far[k][0].lp(y, far);
                let y = self.far[k][1].lp(y, far);
                let y = y - self.dc[k].lp(y, dc);
                *o = y * level * end;
            }
        }
        if self.left_s <= 0.0 {
            self.on = false;
        }
    }
}

impl Generator for FuelBlast {
    type P = BlastParams;
    const NAME: &'static str = "fuel_blast";
    const CATEGORY: &'static str = "fx";
    const DOC: &'static str = "A vehicle's fuel tank going up: a dense, full-range hit over two deep thumps as the tank bursts \
        and the vapour catches, two seconds of roar, and a long dark roll. Lower, longer and heavier than `explosion`.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "A jerrycan to a full tank: level, length and depth" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right beside you, 1 = far off (the crack goes first, the boom carries)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, BlastParams)> {
        let d = BlastParams::default();
        vec![
            ("Tanker", BlastParams { size: 1.9, depth: 0.7, tail: 0.75, roar: 0.65, brightness: 0.45, ..d }),
            ("Fuel drum", BlastParams { size: 0.6, punch: 0.65, tail: 0.25, brightness: 0.6, ..d }),
            ("Canyon", BlastParams { echo: 1.0, tail: 0.8, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = 0xB1A5_7000u32 ^ INSTANCE.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9E37_79B9);
        FuelBlast {
            sr,
            on: false,
            t: 0.0,
            left_s: 0.0,
            power: 1.0,
            distance: 0.0,
            pitch: 1.0,
            rng: Rng::new(mix_seed(seed ^ 1)),
            catch: 0.16,
            tune: 1.0,
            spread: 1.0,
            ph: [0.0; 2],
            noise: [Noise::new(mix_seed(seed ^ 2)), Noise::new(mix_seed(seed ^ 3))],
            sway: core::array::from_fn(|k| SlowNoise::new(mix_seed(seed ^ (4 + k as u32)))),
            own: [0.0; BANDS],
            gains: [0.0; BANDS],
            mid: [Band::default(); BANDS],
            side: [Band::default(); BANDS],
            lines: DelayLine::new((1.7 * sr) as usize),
            echo_lp: [OnePole::default(); 2],
            far: [[OnePole::default(); 2]; 2],
            dc: [OnePole::default(); 2],
        }
    }

    fn trigger(&mut self, x: &[f32], p: &BlastParams) {
        let v = p.variation * 2.0;
        self.power = x[0].clamp(0.0, 1.0);
        self.distance = x[1].clamp(0.0, 1.0);
        self.catch = 0.16 + 0.05 * v * self.rng.next_bipolar();
        self.tune = (0.14 * v * self.rng.next_bipolar()).exp2();
        self.spread = 1.0 + 0.16 * v * self.rng.next_bipolar();
        self.t = 0.0;
        self.ph = [0.0; 2];
        for g in &mut self.own {
            *g = 1.6 * v * self.rng.next_bipolar();
        }
        self.gains = [0.0; BANDS];
        self.left_s = Self::seconds(p) - 0.1;
        self.lines.clear();
        self.on = true;
    }

    fn is_active(&self) -> bool {
        self.on
    }

    fn length(p: &BlastParams) -> Option<f32> {
        Some(Self::seconds(p))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, x: &[f32], p: &BlastParams, out: &mut [f32]) {
        let _ = x;
        let mut other = [0.0; BLOCK];
        let n = out.len();
        if self.on {
            self.render(p, 0.0, out, &mut other[..n]);
        } else {
            out.fill(0.0);
        }
    }

    fn block_stereo(&mut self, _x: &[f32], p: &BlastParams, left: &mut [f32], right: &mut [f32]) {
        if self.on {
            self.render(p, 1.0, left, right);
        } else {
            left.fill(0.0);
            right.fill(0.0);
        }
    }
}
