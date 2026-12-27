//! `fuel_blast`: a vehicle's fuel tank going up.
//!
//! Measured on CC0 recordings (`target/refs/explosion`): a close, big blast keeps its energy
//! below 250 Hz (each octave above is 3..5 dB weaker) and, unlike a short game "boom", stays
//! loud: within 3..10 dB of its peak for a second or more, still rolling at -20 dB after two to
//! three. Its level is ragged, 2..3.5 dB rms of flutter around the slow envelope. The sound is
//! built in the order things happen: the shock, the tank bursting (first thump), the vapour
//! catching (a second, lower and slower one), the fireball's roar, and the roll coming back off
//! the land around it.

use core::sync::atomic::{AtomicU32, Ordering};

use crate::blocks::{hz_coef, mix_seed, DelayLine, OnePole, SlowNoise, BLOCK};
use crate::filter::{FilterMode, Svf};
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
    flutter: [SlowNoise; 3],
    roll: [SlowNoise; 2],
    crack_hp: OnePole,
    body: [Svf; 2],
    fire: [Svf; 2],
    low: [[OnePole; 2]; 2],
    crackle: Svf,
    spark: f32,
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
        (3.6 + 3.4 * p.tail) * p.size.sqrt() * 1.1 + 1.6
    }

    fn render(&mut self, p: &BlastParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let dt = 1.0 / sr;
        let bdt = left.len() as f32 * dt;
        // A bigger fire is lower and takes longer.
        let size = p.size * (0.6 + 0.4 * self.power);
        let slow = size.sqrt();
        let tune = self.tune * self.pitch / size.powf(0.35);
        let bright = (2.4 * (p.brightness - 0.5) + 1.2 * (self.power - 1.0)).exp2();
        let t = self.t;
        let c = t - self.catch * slow;
        let flutter = [
            db_to_gain(4.0 * self.flutter[0].advance(13.0, bdt) + 2.0 * self.flutter[1].advance(34.0, bdt)),
            db_to_gain(6.0 * self.flutter[2].advance(8.0, bdt)),
        ];
        let roll = [db_to_gain(7.0 * self.roll[0].advance(2.6 / slow, bdt)), db_to_gain(7.0 * self.roll[1].advance(2.2 / slow, bdt))];
        let cut = (190.0 + 4200.0 * bright * (-t / (0.07 * slow)).exp() + 1300.0 * bright * swell(c, 0.05, 0.42 * slow)) * tune;
        let hot = (300.0 + 480.0 * bright * swell(c, 0.1, 0.8 * slow)) * tune;
        for k in 0..2 {
            self.body[k].set(FilterMode::LowPass, cut.clamp(40.0, 0.45 * sr), 0.15, sr);
            self.fire[k].set(FilterMode::BandPass, hot.clamp(60.0, 0.4 * sr), 0.25, sr);
        }
        self.crackle.set(FilterMode::BandPass, (2600.0 * bright).clamp(300.0, 0.4 * sr), 0.4, sr);
        let dc = hz_coef(34.0, sr);
        let low = hz_coef(150.0 * tune, sr);
        let hp = hz_coef(1200.0, sr);
        let e_lp = hz_coef(850.0 * bright, sr);
        // Air takes the top off with distance, then the crack; the boom carries.
        let far = hz_coef(17000.0 * (260.0f32 / 17000.0).powf(self.distance.powf(0.8)), sr);
        let level = (0.3 + 0.7 * self.power) * (1.0 - 0.6 * self.distance) * p.gain;
        let deep = 0.45 + 1.1 * p.depth;
        let snap = 0.4 + 1.2 * p.punch;
        let drive = 1.1 + 0.9 * p.punch;
        let tail_d = (0.55 + 1.3 * p.tail) * slow;
        let echo = 2.0 * p.echo * (1.0 + 0.6 * self.distance);
        for i in 0..left.len() {
            let t = self.t;
            let c = t - self.catch * slow;
            self.t += dt;
            self.left_s -= dt;
            // Fade over the last moments, so the end is an end.
            let end = (self.left_s / 0.6).clamp(0.0, 1.0);
            // Two thumps: the tank, then the vapour.
            let f0 = (41.0 + 92.0 * (-t / (0.055 * slow)).exp()) * tune;
            let f1 = (36.0 + 48.0 * (-c.max(0.0) / (0.16 * slow)).exp()) * tune;
            self.ph[0] = (self.ph[0] + f0 * dt).fract();
            if c > 0.0 {
                self.ph[1] = (self.ph[1] + f1 * dt).fract();
            }
            let thump = (TAU * self.ph[0]).sin() * swell(t, 0.003, 0.20 * slow) * 1.15 + (TAU * self.ph[1]).sin() * swell(c, 0.035, 0.50 * slow) * 1.05;
            let w = self.noise[0].white();
            let crack = (w - self.crack_hp.lp(w, hp)) * (swell(t, 0.0004, 0.010) * 0.9 + swell(c, 0.004, 0.03) * 0.3) * bright.min(1.6);
            // Embers and burning petrol spitting.
            if self.rng.next_f32() < 55.0 * dt * swell(c, 0.15, 0.9 * slow) {
                self.spark = self.rng.range(0.2, 1.0);
            }
            self.spark *= 1.0 - 320.0 * dt;
            let spit = self.crackle.tick(w * self.spark) * 0.35;
            let centre = thump * deep + crack * snap + spit;
            let body_env = swell(t, 0.002, 0.11 * slow) * 1.5 + swell(c, 0.05, 0.50 * slow) * 1.35 * flutter[0];
            let fire_env = swell(c, 0.22 * slow, 0.62 * slow) * flutter[1] * 2.6 * p.roar;
            let roll_env = swell(t, 0.30 * slow, tail_d) * 2.3;
            let mut ch = [0.0f32; 2];
            for k in 0..2 {
                let n = self.noise[k].pink() * 3.0;
                let b = self.body[k].tick(n);
                let l0 = self.low[k][0].lp(n, low);
                let l = self.low[k][1].lp(l0, low);
                ch[k] = b * body_env + self.fire[k].tick(n) * fire_env + l * roll_env * roll[k];
            }
            // Mid/side: the noise beds are independent, the thumps and the crack are centred.
            let (m, s) = (0.5 * (ch[0] + ch[1]) * 1.35, 0.5 * (ch[0] - ch[1]) * 1.35);
            let dry = m + centre;
            self.lines.write(self.echo_lp[0].lp(dry, e_lp));
            let (mut em, mut es) = (0.0, 0.0);
            for (at, g, side) in ECHOES {
                let y = self.lines.read((at * self.spread * sr).min(self.lines.max_delay())) * g;
                em += y;
                es += y * side;
            }
            let hold = 0.75 * echo;
            let (mid, side) = (dry + em * hold, (s + es * hold) * width);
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
    const DOC: &'static str = "A vehicle's fuel tank going up: the shock, two deep thumps as the tank bursts and the vapour catches, \
        a ragged roar of fire, and a long roll coming back off the land. Lower, longer and rougher than `explosion`.";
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
            flutter: core::array::from_fn(|k| SlowNoise::new(mix_seed(seed ^ (4 + k as u32)))),
            roll: core::array::from_fn(|k| SlowNoise::new(mix_seed(seed ^ (8 + k as u32)))),
            crack_hp: OnePole::default(),
            body: [Svf::default(); 2],
            fire: [Svf::default(); 2],
            low: [[OnePole::default(); 2]; 2],
            crackle: Svf::default(),
            spark: 0.0,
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
        self.spark = 0.0;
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
