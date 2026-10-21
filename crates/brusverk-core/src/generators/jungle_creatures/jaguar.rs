//! A jaguar: the sawing call, a growl, a pounce snarl.
//!
//! No CC0 jaguar recording could be found on Freesound, so the timbre was measured on its
//! nearest relative there, the lion (`target/refs/jungle_creatures/jaguar`: Bidone "Lion
//! roaring", schots "Angry tiger"), and the rhythm follows field descriptions of the jaguar.
//!
//! * A lion's bout ends in a series of grunts: each starts hard (rise 20..50 ms), the voice at
//!   160..200 Hz with a strong fundamental (autocorrelation clarity 0.97..0.99), centroid
//!   165..250 Hz, the 150..400 Hz band holding nearly all the energy (400 Hz..2.5 kHz 14..25 dB
//!   down); late grunts last 0.3..0.4 s.
//! * The jaguar's own call, the "saw" (a hoarse cough like a saw drawn through wood), is 5..10
//!   grunts about 0.3..0.5 s apart, exhaled and inhaled in turn: the exhale louder, lower and
//!   longer, the inhale shorter, breathier and a little higher.
//! * A big cat's growl (schots): a rough voice near 150..190 Hz that breathes at about 3 Hz,
//!   broadband when angry (centroid 815 Hz, 400 Hz..1 kHz the strongest band). Calmer growls
//!   are lower and darker vocal fry (the `creature_growl` measurements: a 25..35 Hz beat over
//!   a 70..100 Hz voice).

use super::{far, instance_seed, Due, Room, Utter, Voice, SETTLE};
use crate::blocks::mix_seed;
use crate::dsp::Air;
use crate::generators::voice::Shape;
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::osc::Waveform;
use crate::params::{exp, int, lin, GAIN, UNIT};

model_params! {
    /// A jaguar's call: `call/type` 0 the saw, 1 a growl, 2 a pounce snarl.
    JaguarParams / JaguarParamId {
        call: "call/type" = 0.0, int(0, 2);
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        interval: "saw/interval" = 0.42, exp(0.25, 0.7);
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.2, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub const SAW: u8 = 0;
pub const GROWL: u8 = 1;
pub const SNARL: u8 = 2;

/// Output level, set by LUFS against `elephant_trumpet` and `creature_roar`.
const JAGUAR_GAIN: f32 = 2.5;
/// The saw's grunts relative to the growl and snarl.
const SAW_LEVEL: f32 = 1.5;

const E_EXHALE: u8 = 0;
const E_INHALE: u8 = 1;
const E_HUFF: u8 = 2;

/// The grunts of a saw for `anger` 0..1 and a roll 0..1: 5 calm .. 10 furious.
pub fn saw_count(anger: f32, roll: f32) -> usize {
    (5.0 + 5.0 * (0.6 * anger.clamp(0.0, 1.0) + 0.4 * roll.clamp(0.0, 1.0))).round() as usize
}

/// An exhaled grunt of the saw.
fn exhale(f0: f32, gain: f32) -> Utter {
    Utter {
        hz: (f0 * 1.04, f0 * 1.1, f0 * 0.82),
        mid: 0.3,
        dur: 0.24,
        attack: 0.018,
        release: 0.13,
        voiced: 1.0,
        breath: 0.15,
        shape: Shape {
            vowel: 3.0,
            shift: 0.55,
            q: 0.8,
            sub: 0.35,
            sub_n: 2,
            jitter: 0.05,
            shimmer: 0.25,
            tilt_hz: 600.0,
            wave: Waveform::Saw,
        },
        chaos: 0.03,
        chaos_hz: 25.0,
        flutter: 0.35,
        flutter_hz: 31.0,
        gain,
    }
}

/// The inhale between: shorter, breathier, higher.
fn inhale(f0: f32, gain: f32) -> Utter {
    Utter {
        hz: (f0 * 1.2, f0 * 1.3, f0 * 1.15),
        mid: 0.5,
        dur: 0.16,
        attack: 0.025,
        release: 0.09,
        voiced: 0.45,
        breath: 0.45,
        shape: Shape {
            vowel: 1.5,
            shift: 0.7,
            q: 0.7,
            sub: 0.4,
            sub_n: 2,
            jitter: 0.08,
            shimmer: 0.3,
            tilt_hz: 900.0,
            wave: Waveform::Saw,
        },
        chaos: 0.05,
        chaos_hz: 30.0,
        flutter: 0.4,
        flutter_hz: 27.0,
        gain: gain * 0.35,
    }
}

pub struct Jaguar {
    sr: f32,
    rng: Rng,
    voice: Voice,
    due: Due,
    air: Air,
    room: Room,
    gain: f32,
    active: bool,
    pitch_ratio: f32,
}

impl Generator for Jaguar {
    type P = JaguarParams;
    const NAME: &'static str = "jaguar";
    const CATEGORY: &'static str = "jungle";
    const DOC: &'static str = "A jaguar, one-shot by `call/type`: the saw (5..10 hoarse grunting coughs 0.3..0.5 s apart, exhaled and \
        inhaled in turn, more and faster with `anger`), a growl that roughens and brightens with `anger`, and a pounce snarl.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec {
            name: "power",
            default: 1.0,
            doc: "Soft .. full voice",
        },
        InputSpec {
            name: "distance",
            default: 0.0,
            doc: "0 right here .. 1 far off in the forest",
        },
        InputSpec {
            name: "anger",
            default: 0.5,
            doc: "0 calm .. 1 furious: more, faster grunts; a rougher, brighter, longer growl",
        },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, JaguarParams)> {
        let d = JaguarParams::default();
        vec![
            ("Saw", d),
            ("Growl", JaguarParams { call: 1.0, ..d }),
            (
                "Pounce snarl",
                JaguarParams {
                    call: 2.0,
                    room: 0.1,
                    ..d
                },
            ),
            (
                "Night saw",
                JaguarParams {
                    room: 0.55,
                    interval: 0.48,
                    ..d
                },
            ),
            (
                "Cub",
                JaguarParams {
                    pitch: 7.0,
                    length: 0.7,
                    ..d
                },
            ),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x7A60_A400);
        Jaguar {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            voice: Voice::new(seed ^ 2, false),
            due: Due::default(),
            air: Air::default(),
            room: Room::new(sr),
            gain: 0.0,
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    fn trigger(&mut self, x: &[f32], p: &JaguarParams) {
        let (power, distance, anger) = (x[0].max(0.05), x[1], x[2]);
        let sr = self.sr;
        let v = p.variation.clamp(0.0, 1.0);
        if !self.active {
            self.room.clear();
            self.air.reset();
        }
        self.due.clear();
        let tune =
            (p.pitch / 12.0).exp2() * self.pitch_ratio * (1.0 + 0.04 * v * self.rng.next_bipolar());
        let g = JAGUAR_GAIN * power.powf(0.8);
        self.gain = g;
        match p.call.round() as u8 {
            SAW => {
                let n = saw_count(anger, self.rng.next_f32());
                let base = p.interval * (1.1 - 0.25 * anger);
                let mut t = 0.0;
                for k in 0..n {
                    // The series speeds up a little, and the last grunts tire.
                    let left = (n - k) as f32;
                    let tired = if left <= 2.0 { 0.75 + 0.1 * left } else { 1.0 };
                    let a = (1.0 + 0.12 * v * self.rng.next_bipolar())
                        * tired
                        * if k == 0 { 0.85 } else { 1.0 };
                    let exh = k % 2 == 0;
                    self.due
                        .push(t, if exh { E_EXHALE } else { E_INHALE }, a, tune);
                    let accel = 1.0 - 0.02 * k as f32;
                    let step = base
                        * accel
                        * if exh { 0.88 } else { 1.12 }
                        * (1.0 + 0.08 * v * self.rng.next_bipolar());
                    // Never closer than 0.25 s: the saw's rhythm is its identity.
                    t += step.max(0.25);
                }
                // The saw ends on its last grunt (a breath after it would read as one more).
            }
            GROWL => {
                // Calm: low vocal fry; angry: higher, rough, bright and breathy.
                let f0 = (80.0 + 90.0 * anger) * tune;
                let dur = self.rng.range(1.6, 2.4) * p.length * (0.8 + 0.6 * anger);
                let u = Utter {
                    hz: (f0 * 0.92, f0 * 1.08, f0 * 0.9),
                    mid: 0.4,
                    dur,
                    attack: 0.18,
                    release: 0.45,
                    voiced: 1.0,
                    breath: 0.15 + 0.45 * anger,
                    shape: Shape {
                        vowel: 3.0 - 3.0 * anger,
                        shift: 0.45 + 0.35 * anger,
                        q: 0.7,
                        sub: 0.6 - 0.2 * anger,
                        sub_n: 3,
                        jitter: 0.05 + 0.07 * anger,
                        shimmer: 0.3,
                        tilt_hz: 600.0 + 4000.0 * anger,
                        wave: Waveform::Saw,
                    },
                    chaos: 0.03 + 0.06 * anger,
                    chaos_hz: 12.0,
                    flutter: 0.7,
                    flutter_hz: self.rng.range(2.6, 3.4),
                    gain: g * 0.45,
                };
                self.voice.start(u, 1.0, sr);
            }
            _ => {
                let f0 = 210.0 * tune * (1.0 + 0.15 * anger);
                let dur = self.rng.range(0.55, 0.75) * p.length.sqrt();
                let u = Utter {
                    hz: (f0 * 0.9, f0 * 1.35, f0 * 0.65),
                    mid: 0.28,
                    dur,
                    attack: 0.02,
                    release: 0.25,
                    voiced: 1.0,
                    breath: 0.8,
                    shape: Shape {
                        vowel: 0.2,
                        shift: 0.75,
                        q: 0.7,
                        sub: 0.5,
                        sub_n: 2,
                        jitter: 0.12,
                        shimmer: 0.35,
                        tilt_hz: 4000.0,
                        wave: Waveform::Saw,
                    },
                    chaos: 0.09,
                    chaos_hz: 40.0,
                    flutter: 0.3,
                    flutter_hz: 23.0,
                    gain: g * 0.45,
                };
                self.voice.start(u, 1.0, sr);
                self.due.push(dur + 0.05, E_HUFF, 0.0, tune);
            }
        }
        far(&mut self.air, distance, sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &JaguarParams) -> Option<f32> {
        let call = match p.call.round() as u8 {
            // Ten grunts at the slowest spacing, the last one's ring.
            SAW => 10.0 * p.interval * 1.1 * 1.12 * 1.08 + 0.3,
            GROWL => 2.4 * p.length * 1.4,
            _ => 0.75 * p.length.sqrt() + 0.05 + 0.3,
        };
        // The room rings 0.8 + 2.6 room seconds after the call.
        Some(call + 0.9 + 2.6 * p.room + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &JaguarParams, out: &mut [f32]) {
        out.iter_mut().for_each(|s| *s = 0.0);
        if !self.active {
            return;
        }
        let sr = self.sr;
        let dt = out.len() as f32 / sr;
        while let Some((kind, a, tune)) = self.due.pop(dt) {
            let f0 = 175.0 * tune;
            // The darker grunts need more level to match the other calls by LUFS.
            let g = self.gain * a * SAW_LEVEL;
            match kind {
                E_EXHALE => {
                    let mut u = exhale(f0 * self.rng.range(0.96, 1.04), g);
                    u.dur *= self.rng.range(0.85, 1.1);
                    self.voice.start(u, 1.0, sr);
                }
                E_INHALE => {
                    let mut u = inhale(f0 * self.rng.range(0.96, 1.04), g);
                    u.dur *= self.rng.range(0.85, 1.1);
                    self.voice.start(u, 1.0, sr);
                }
                _ => {
                    // A last breath out through the nose.
                    let u = Utter {
                        hz: (120.0, 120.0, 110.0),
                        dur: 0.35,
                        attack: 0.12,
                        release: 0.2,
                        voiced: 0.0,
                        breath: 1.0,
                        shape: Shape {
                            vowel: 4.0,
                            shift: 1.0,
                            q: 0.6,
                            ..Shape::default()
                        },
                        gain: self.gain * 0.15,
                        ..Utter::default()
                    };
                    if !self.voice.is_active() {
                        self.voice.start(u, tune, sr);
                    }
                }
            }
        }
        self.due.advance(dt);
        self.voice.render(out, sr);
        for o in out.iter_mut() {
            *o = self.air.tick(*o) * p.gain;
        }
        let sounding = self.voice.is_active() || self.due.pending();
        if !self
            .room
            .process(out, sounding, 0.35 * p.room, 0.8 + 2.6 * p.room, sr)
        {
            self.active = false;
        }
    }
}
