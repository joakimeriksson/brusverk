//! Bats in a cave: the colony's audible social squeaks and the flutter of wings.
//!
//! Echolocation is ultrasound; what people hear in a bat cave is the social chatter and the
//! wings. Measured on CC0 recordings (`target/refs/animals/bat`):
//!
//! * Squeaks (coelhoigor "Bat chirp (close-up)", Lod Cave, Selector): 20..50 ms calls with
//!   their energy at 7..13 kHz (spectral centroid 7..9 kHz), sweeping fast, in bouts at 8..12
//!   calls a second. A large colony (Lod Cave) blurs them into a dense wash at 6..11 kHz.
//! * Wings (craigsmith "Bats flying", Gammelsmurfen778): flaps at 10..11 a second (envelope
//!   autocorrelation 10.3..11.4 Hz), soft (centroid 1.2..1.4 kHz, half the energy under
//!   500 Hz), a pass lasting about a second.
//!
//! Each squeak here is a short FM sweep with a second harmonic, from a pool of bat voices each
//! with its own pitch; far ones are duller and wetter. Flutter passes cross the stereo field.

use super::{instance_seed, semis};
use crate::blocks::{hz_coef, mix_seed, OnePole, Reverb, BLOCK};
use crate::dsp::balance;
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

model_params! {
    /// A bat colony in a cave.
    BatParams / BatParamId {
        pitch: "squeak/pitch_semitones" = 0.0, lin(-12.0, 6.0);
        size: "colony/size" = 0.5, UNIT;
        flaps: "wing/flaps_hz" = 10.8, exp(5.0, 20.0);
        cave: "space/cave" = 0.6, UNIT;
        width: "space/width" = 0.9, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const SQUEAKS: usize = 32;
const PASSES: usize = 4;

#[derive(Clone, Copy, Debug, Default)]
struct Squeak {
    on: bool,
    t: f32,
    dur: f32,
    f0: f32,
    sweep: f32,
    arch: f32,
    phase: f32,
    level: f32,
    pan: f32,
    dull: f32,
    lp: OnePole,
    /// A squeak is a quick trill of steep sweeps (2..6 elements) with a share of noise.
    elems: f32,
    noise: f32,
    bp: Svf,
}

#[derive(Clone, Copy, Debug, Default)]
struct Pass {
    on: bool,
    t: f32,
    dur: f32,
    flap_phase: f32,
    flap_hz: f32,
    level: f32,
    pan_from: f32,
    pan_to: f32,
    env: f32,
    /// A flap swells over a few milliseconds, then dies away.
    rising: bool,
    body: Svf,
    air: Svf,
}

/// A bat's voice: its squeaks start at this pitch (Hz) and sweep.
#[derive(Clone, Copy, Debug)]
struct Voice {
    hz: f32,
    pan: f32,
    dist: f32,
    /// Squeaks left in this bout, and the time to the next.
    bout: u32,
    wait: f32,
}

const VOICES: usize = 10;

/// Output level of the colony.
const BAT_GAIN: f32 = 0.8;

/// `bat_colony`.
pub struct BatColony {
    sr: f32,
    rng: Rng,
    noise: Noise,
    voices: [Voice; VOICES],
    squeaks: [Squeak; SQUEAKS],
    passes: [Pass; PASSES],
    pass_wait: f32,
    reverb: Reverb,
}

impl Generator for BatColony {
    type P = BatParams;
    const NAME: &'static str = "bat_colony";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "Bats in a cave: the colony's audible social squeaks (20..50 ms sweeps at 7..13 kHz, in bouts of 8..12 a second, \
        each bat its own pitch; many blur into a wash) and wing flutter passing by (10..11 flaps a second, soft and low), in a cave. Stereo.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.5, doc: "0 a quiet roost .. 1 a disturbed colony: more bats squeaking, faster" },
        InputSpec { name: "flutter", default: 0.3, doc: "0 none .. 1 bats flying past all the time" },
        InputSpec { name: "distance", default: 0.3, doc: "0 under the roost .. 1 far down the cave (duller, wetter)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, BatParams)> {
        let d = BatParams::default();
        vec![
            ("Small roost", BatParams { size: 0.2, cave: 0.4, ..d }),
            ("Big cave", BatParams { size: 0.9, cave: 0.85, ..d }),
            ("Fruit bats", BatParams { pitch: -12.0, flaps: 7.0, size: 0.6, ..d }),
            ("Dry", BatParams { cave: 0.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xBA75_0000);
        let mut rng = Rng::new(mix_seed(seed));
        let voices = core::array::from_fn(|i| Voice { hz: rng.range(7500.0, 11000.0), pan: rng.next_bipolar() * 0.9, dist: (i as f32 / VOICES as f32) * 0.8 + rng.range(0.0, 0.2), bout: 0, wait: rng.range(0.0, 2.0) });
        BatColony { sr, rng, noise: Noise::new(mix_seed(seed ^ 9)), voices, squeaks: [Squeak::default(); SQUEAKS], passes: [Pass::default(); PASSES], pass_wait: 0.5, reverb: Reverb::new(sr) }
    }

    fn block(&mut self, x: &[f32], p: &BatParams, out: &mut [f32]) {
        let n = out.len();
        let mut r = [0.0f32; BLOCK];
        self.render(x, p, 0.0, out, &mut r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &BatParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}

impl BatColony {
    fn squeak(&mut self, v: usize, distance: f32, p: &BatParams) {
        let sr = self.sr;
        let Some(k) = (0..SQUEAKS).find(|&k| !self.squeaks[k].on) else { return };
        let r = &mut self.rng;
        let voice = self.voices[v];
        let dist = (distance + voice.dist * (1.0 - distance)).min(1.0);
        let top = 0.42 * sr;
        let f0 = (voice.hz * semis(p.pitch + 1.5 * r.next_bipolar())).min(top / 1.3);
        // Three shapes: a downward sweep, an arch, a quick upward flick.
        let (sweep, arch) = match r.next_u32() % 3 {
            0 => (-0.35, 0.0),
            1 => (-0.1, 0.25),
            _ => (0.2, -0.05),
        };
        let dull = hz_coef((16000.0 * (0.3f32).powf(dist)).min(0.45 * sr), sr);
        let mut bp = Svf::default();
        bp.set(FilterMode::BandPass, f0, 0.3, sr);
        let elems = (2 + r.next_u32() % 5) as f32;
        self.squeaks[k] = Squeak {
            on: true,
            t: 0.0,
            dur: r.range(0.02, 0.045),
            f0,
            sweep,
            arch,
            phase: 0.0,
            level: r.range(0.4, 1.0) * (1.0 - 0.5 * dist),
            pan: voice.pan,
            dull,
            lp: OnePole::default(),
            elems,
            noise: r.range(0.3, 0.6),
            bp,
        };
    }

    fn render(&mut self, x: &[f32], p: &BatParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
        let sr = self.sr;
        let n = left.len();
        let dt = 1.0 / sr;
        let block = n as f32 * dt;
        let (activity, flutter, distance) = (x[0], x[1], x[2]);
        // Voices: each bat squeaks in bouts of 3..8 at 8..12 a second, then rests.
        let active = ((2.0 + 8.0 * p.size) * (0.2 + 0.8 * activity)).round() as usize;
        for v in 0..VOICES.min(active.max(if activity > 0.02 { 1 } else { 0 })) {
            self.voices[v].wait -= block;
            if self.voices[v].wait <= 0.0 && activity > 0.02 {
                let r = &mut self.rng;
                if self.voices[v].bout == 0 {
                    self.voices[v].bout = 3 + r.next_u32() % 6;
                }
                self.voices[v].bout -= 1;
                self.voices[v].wait = if self.voices[v].bout > 0 { 1.0 / r.range(8.0, 12.0) } else { r.range(0.3, 3.0) * (1.6 - activity) };
                self.squeak(v, distance, p);
            }
        }
        // A big colony blurs into a wash: far bats squeaking all the time.
        let wash = p.size * p.size * activity * 150.0 * block;
        if self.rng.next_f32() < wash.fract() || wash >= 1.0 {
            for _ in 0..(wash as usize).max(1) {
                let v = (self.rng.next_u32() as usize) % VOICES;
                self.squeak(v, (distance + 0.5).min(1.0), p);
            }
        }
        // Flutter passes: a bat flies by every so often.
        self.pass_wait -= block;
        if self.pass_wait <= 0.0 {
            self.pass_wait = self.rng.range(0.4, 2.0) * (1.2 - flutter) / (0.1 + flutter);
            if flutter > 0.02 {
                if let Some(k) = (0..PASSES).find(|&k| !self.passes[k].on) {
                    let r = &mut self.rng;
                    let from = r.next_bipolar();
                    let mut body = Svf::default();
                    body.set(FilterMode::LowPass, 900.0, 0.2, sr);
                    let mut air = Svf::default();
                    air.set(FilterMode::BandPass, r.range(1200.0, 2000.0), 0.2, sr);
                    self.passes[k] = Pass {
                        on: true,
                        t: 0.0,
                        dur: r.range(0.6, 1.4),
                        flap_phase: 0.0,
                        flap_hz: p.flaps * r.range(0.93, 1.07),
                        level: r.range(0.5, 1.0) * (1.0 - 0.6 * distance),
                        pan_from: from,
                        pan_to: -from * r.range(0.5, 1.0),
                        env: 0.0,
                        rising: false,
                        body,
                        air,
                    };
                }
            }
        }
        // Squeaks.
        for s in self.squeaks.iter_mut().filter(|s| s.on) {
            let (pl, pr) = balance(s.pan * width);
            for i in 0..n {
                let u = s.t / s.dur;
                if u >= 1.0 {
                    s.on = false;
                    break;
                }
                // Each element of the trill sweeps steeply down; the whole call follows its shape.
                let ue = (u * s.elems).fract();
                let f = s.f0 * (1.0 + s.sweep * u + s.arch * 4.0 * u * (1.0 - u)) * (1.25 - 0.45 * ue);
                s.phase = (s.phase + f * dt).fract();
                let w = (core::f32::consts::PI * u).sin();
                let we = (core::f32::consts::PI * ue).sin();
                let tone = (TAU * s.phase).sin() + 0.3 * (2.0 * TAU * s.phase).sin();
                let hiss = s.bp.tick(self.noise.white()) * 1.2;
                let y = (tone * (1.0 - s.noise) + hiss * s.noise) * w * we * s.level;
                let y = s.lp.lp(y, s.dull);
                left[i] += y * pl;
                right[i] += y * pr;
                s.t += dt;
            }
        }
        // Wings: each flap a soft whoosh with a low body.
        for ps in self.passes.iter_mut().filter(|ps| ps.on) {
            for i in 0..n {
                let u = ps.t / ps.dur;
                if u >= 1.0 {
                    ps.on = false;
                    break;
                }
                ps.flap_phase += ps.flap_hz * dt;
                if ps.flap_phase >= 1.0 {
                    ps.flap_phase -= 1.0;
                    ps.rising = true;
                }
                if ps.rising {
                    ps.env += (1.0 - ps.env) * 0.02;
                    ps.rising = ps.env < 0.97;
                } else {
                    ps.env *= 0.9985;
                }
                let shape = (core::f32::consts::PI * u).sin();
                let w = self.noise.white() * ps.env * ps.env;
                let y = (ps.body.tick(w) * 1.6 + ps.air.tick(w) * 0.5) * shape * ps.level * 0.5;
                let pan = (ps.pan_from + (ps.pan_to - ps.pan_from) * u) * width;
                let (pl, pr) = balance(pan);
                left[i] += y * pl;
                right[i] += y * pr;
                ps.t += dt;
            }
        }
        // The cave.
        let rt = 0.6 + 3.0 * p.cave;
        let send = 0.6 * p.cave * (0.5 + 0.8 * distance);
        let g = BAT_GAIN * p.gain;
        for i in 0..n {
            let m = 0.5 * (left[i] + right[i]);
            let (wet, side) = if send > 0.0 { self.reverb.tick_stereo(m, rt, 0.35) } else { (0.0, 0.0) };
            left[i] = (left[i] + (wet + side * width) * send) * g;
            right[i] = (right[i] + (wet - side * width) * send) * g;
        }
    }
}
