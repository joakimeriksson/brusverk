//! A parrot (squawk, screech, whistle, chatter) and a toucan (beak clack, croak).
//!
//! Measured on CC0 recordings (`target/refs/jungle_creatures/parrot`, `toucan`):
//!
//! * Macaw screams (felix.blume "Macaw Parrot screaming in a park"): 0.1..0.5 s, a harsh,
//!   unstable harmonic voice near 800 Hz (pitch tracking barely holds: clarity 0.4..0.45),
//!   centroid 1.2..2.5 kHz; 1..2.5 kHz is the loudest band, 2.5..6 kHz 5..7 dB down, above
//!   6 kHz 21..27 dB down, under 400 Hz 25..35 dB down.
//! * A pet parrot's squawks (mannhawks "parrot_talking"): arches of about 0.5 s, the voice
//!   400..560 Hz and rising, centroid 1.4..1.6 kHz.
//! * Screeches (Framefive "screeching_Parrot_1"): 0.6..0.8 s, noisy, centroid 2.1 kHz, 2.5 s
//!   apart in a bout.
//! * Toucans (zachrau "Toucans calling", TheKingOfGeeks360 "Keel-billed Toucan"): croaks with
//!   two bands near 1.6 and 2.8 kHz, notes of 0.1..0.3 s in runs, about 0.3 s (zachrau) to
//!   0.6 s (keel-billed) apart. The beak clack was not recorded: it is a light, hollow, woody
//!   knock, twice (the tips, then the bases), 40..70 ms apart.
//!
//! The parrot's chatter is the babble idea (`babble`'s formant vowels, syllables at 6.5..8.5 a
//! second) in a parrot's voice: higher, smaller head, rougher.

use super::{far, instance_seed, Due, Hit, Room, Utter, Voice, SETTLE};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise};
use crate::dsp::Air;
use crate::filter::{FilterMode, Svf};
use crate::generators::voice::Shape;
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::osc::Waveform;
use crate::params::{exp, int, lin, GAIN, UNIT};

model_params! {
    /// A parrot's call: `call/type` 0 squawk, 1 screech, 2 whistle, 3 chatter.
    ParrotParams / ParrotParamId {
        call: "call/type" = 0.0, int(0, 3);
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub const SQUAWK: u8 = 0;
pub const SCREECH: u8 = 1;
pub const WHISTLE: u8 = 2;
pub const CHATTER: u8 = 3;

// Output levels, set by LUFS against `bird` and `creature_squeak`.
const PARROT_GAIN: f32 = 1.4;
const WHISTLE_GAIN: f32 = 0.22;

const E_SQUAWK: u8 = 0;
const E_SCREECH: u8 = 1;
const E_SYLLABLE: u8 = 2;
const E_NOTE: u8 = 3;

/// A squawk: harsh, period-doubled, chaotic, through a small bright vocal tract.
fn squawk(f0: f32, dur: f32, gain: f32) -> Utter {
    Utter {
        hz: (f0 * 0.85, f0 * 1.15, f0 * 0.8),
        mid: 0.35,
        dur,
        attack: 0.012,
        release: 0.06,
        voiced: 1.0,
        breath: 0.2,
        shape: Shape {
            vowel: 0.3,
            shift: 2.0,
            q: 0.6,
            sub: 0.55,
            sub_n: 2,
            jitter: 0.12,
            shimmer: 0.35,
            tilt_hz: 3200.0,
            wave: Waveform::Saw,
        },
        chaos: 0.1,
        chaos_hz: 60.0,
        flutter: 0.25,
        flutter_hz: 45.0,
        gain,
    }
}

fn screech(f0: f32, dur: f32, gain: f32) -> Utter {
    Utter {
        hz: (f0 * 0.9, f0 * 1.05, f0 * 0.85),
        mid: 0.5,
        dur,
        attack: 0.09,
        release: 0.22,
        voiced: 0.7,
        breath: 0.6,
        shape: Shape {
            vowel: 0.8,
            shift: 2.2,
            q: 0.55,
            sub: 0.6,
            sub_n: 3,
            jitter: 0.2,
            shimmer: 0.4,
            tilt_hz: 4000.0,
            wave: Waveform::Saw,
        },
        chaos: 0.15,
        chaos_hz: 70.0,
        flutter: 0.3,
        flutter_hz: 38.0,
        gain,
    }
}

/// Learned whistles: (seconds, from Hz, to Hz, length) notes.
const WHISTLES: [&[(f32, f32, f32, f32)]; 3] = [
    // The wolf whistle: "fweet - fweeoo".
    &[
        (0.0, 1300.0, 2600.0, 0.17),
        (0.27, 1400.0, 2900.0, 0.16),
        (0.43, 2900.0, 1500.0, 0.3),
    ],
    // "Pee-oo".
    &[(0.0, 2400.0, 2500.0, 0.16), (0.2, 2300.0, 1400.0, 0.32)],
    // A rising "whit-whit-wheeet".
    &[
        (0.0, 1500.0, 2000.0, 0.09),
        (0.16, 1500.0, 2100.0, 0.09),
        (0.32, 1500.0, 2800.0, 0.35),
    ],
];

pub struct Parrot {
    sr: f32,
    rng: Rng,
    noise: Noise,
    voice: Voice,
    due: Due,
    // Chatter consonants.
    cons: Hit,
    cons_bp: Svf,
    // Whistle notes.
    w_phase: f32,
    w_from: f32,
    w_to: f32,
    w_t: f32,
    w_len: f32,
    w_amp: f32,
    w_lvl: f32,
    vib: SlowNoise,
    /// The macaw's top falls away steeply above 6 kHz (21..27 dB down).
    top: Svf,
    air: Air,
    room: Room,
    gain: f32,
    tune: f32,
    active: bool,
    pitch_ratio: f32,
}

impl Generator for Parrot {
    type P = ParrotParams;
    const NAME: &'static str = "parrot";
    const CATEGORY: &'static str = "jungle";
    const DOC: &'static str = "A parrot (a macaw), one-shot by `call/type`: a squawk (harsh, chaotic, period-doubled, 0.2..0.45 s), a \
        screech (long and noisy), a learned whistle (a wolf whistle and others), and chatter (mimicked babble: vowel syllables at \
        6.5..8.5 a second in a parrot's voice). `excitement` adds calls to a squawk and speeds the chatter.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec {
            name: "power",
            default: 1.0,
            doc: "Soft .. full voice",
        },
        InputSpec {
            name: "distance",
            default: 0.0,
            doc: "0 on your shoulder .. 1 across the river",
        },
        InputSpec {
            name: "excitement",
            default: 0.5,
            doc: "0 calm .. 1 wild: more squawks in a row, higher and faster chatter",
        },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ParrotParams)> {
        let d = ParrotParams::default();
        vec![
            ("Squawk", d),
            ("Screech", ParrotParams { call: 1.0, ..d }),
            ("Whistle", ParrotParams { call: 2.0, ..d }),
            ("Chatter", ParrotParams { call: 3.0, ..d }),
            (
                "Little parrot",
                ParrotParams {
                    pitch: 6.0,
                    length: 0.7,
                    ..d
                },
            ),
            ("Canopy macaw", ParrotParams { room: 0.5, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x9A22_0700);
        Parrot {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            voice: Voice::new(seed ^ 3, false),
            due: Due::default(),
            cons: Hit::default(),
            cons_bp: Svf::default(),
            w_phase: 0.0,
            w_from: 0.0,
            w_to: 0.0,
            w_t: 0.0,
            w_len: 0.0,
            w_amp: 0.0,
            w_lvl: 0.0,
            vib: SlowNoise::new(seed ^ 4),
            top: Svf::default(),
            air: Air::default(),
            room: Room::new(sr),
            gain: 0.0,
            tune: 1.0,
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    fn trigger(&mut self, x: &[f32], p: &ParrotParams) {
        let (power, distance, exc) = (x[0].max(0.05), x[1], x[2]);
        let v = p.variation.clamp(0.0, 1.0);
        if !self.active {
            self.room.clear();
            self.air.reset();
        }
        self.due.clear();
        self.tune =
            (p.pitch / 12.0).exp2() * self.pitch_ratio * (1.0 + 0.05 * v * self.rng.next_bipolar());
        self.gain = PARROT_GAIN * power.powf(0.8);
        let len = p.length;
        match p.call.round() as u8 {
            SQUAWK => {
                let n = 1 + (exc * 2.4 + 0.6 * self.rng.next_f32()) as usize;
                let mut t = 0.0;
                for k in 0..n {
                    let a = if k == 0 {
                        1.0
                    } else {
                        self.rng.range(0.6, 0.95)
                    };
                    self.due
                        .push(t, E_SQUAWK, a, self.rng.range(0.2, 0.45) * len);
                    t += self.rng.range(0.3, 0.5);
                }
            }
            SCREECH => self
                .due
                .push(0.0, E_SCREECH, 1.0, self.rng.range(0.6, 0.85) * len),
            WHISTLE => {
                let k = (self.rng.next_f32() * WHISTLES.len() as f32) as usize % WHISTLES.len();
                for &(at, a, b, l) in WHISTLES[k] {
                    let r = 1.0 + 0.04 * v * self.rng.next_bipolar();
                    // A note is two events at once: its glide (from, to) and its length.
                    self.due.push(at * len.sqrt(), E_NOTE, a * r, b * r);
                    self.due
                        .push(at * len.sqrt(), E_NOTE + 10, l * len.sqrt(), 0.0);
                }
            }
            _ => {
                let rate = 6.5 + 2.0 * exc;
                let n = ((1.1 + 0.8 * self.rng.next_f32()) * len * rate) as usize;
                let mut t = 0.0;
                for k in 0..n.min(15) {
                    let a = self.rng.range(0.6, 1.0) * if k == n - 1 { 0.8 } else { 1.0 };
                    self.due.push(t, E_SYLLABLE, a, self.rng.next_f32());
                    t += self.rng.range(0.85, 1.15) / rate;
                }
            }
        }
        far(&mut self.air, distance, self.sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &ParrotParams) -> Option<f32> {
        let call = match p.call.round() as u8 {
            // Up to four squawks.
            SQUAWK => 3.0 * 0.5 + 0.45 * p.length,
            SCREECH => 0.85 * p.length,
            WHISTLE => 0.75 * p.length.sqrt(),
            _ => 14.0 * 1.2 / 7.0 + 0.13,
        };
        // The room rings 0.7 + 2 room seconds after the call.
        Some(call + 0.8 + 2.0 * p.room + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &ParrotParams, out: &mut [f32]) {
        out.iter_mut().for_each(|s| *s = 0.0);
        if !self.active {
            return;
        }
        let sr = self.sr;
        let dt = out.len() as f32 / sr;
        let tune = self.tune;
        while let Some((kind, a, val)) = self.due.pop(dt) {
            let g = self.gain * a;
            match kind {
                E_SQUAWK => {
                    let f0 = 600.0 * tune * self.rng.range(0.85, 1.2);
                    self.voice.start(squawk(f0, val, g), 1.0, sr);
                }
                E_SCREECH => {
                    let f0 = 1100.0 * tune * self.rng.range(0.9, 1.1);
                    self.voice.start(screech(f0, val, g * 0.45), 1.0, sr);
                }
                E_SYLLABLE => {
                    // A syllable: a consonant tick and a vowel, the melody of speech, a
                    // parrot's small head.
                    let f0 = 520.0 * tune * (val * 7.0 - 3.0).mul_add(1.0 / 12.0, 0.0).exp2();
                    let vowel = (self.rng.next_f32() * 4.0).round();
                    let dur = self.rng.range(0.07, 0.13);
                    let u = Utter {
                        hz: (f0 * 1.05, f0, f0 * 0.93),
                        mid: 0.3,
                        dur,
                        attack: 0.012,
                        release: 0.04,
                        voiced: 1.0,
                        breath: 0.25,
                        shape: Shape {
                            vowel,
                            shift: 1.55,
                            q: 0.9,
                            sub: 0.15,
                            sub_n: 2,
                            jitter: 0.04,
                            shimmer: 0.15,
                            tilt_hz: 5000.0,
                            wave: Waveform::Saw,
                        },
                        chaos: 0.04,
                        chaos_hz: 40.0,
                        flutter: 0.0,
                        flutter_hz: 1.0,
                        gain: g * 0.65,
                    };
                    self.voice.start(u, 1.0, sr);
                    if self.rng.next_f32() < 0.7 {
                        let hz = self.rng.range(2500.0, 6000.0) * tune;
                        self.cons_bp
                            .set(FilterMode::BandPass, hz.min(0.42 * sr), 0.5, sr);
                        self.cons.hit(g * 0.5, 0.001, 0.025, sr);
                    }
                }
                E_NOTE => {
                    self.w_from = a * tune;
                    self.w_to = val * tune;
                }
                _ => {
                    self.w_len = a;
                    self.w_t = 0.0;
                    self.w_amp = self.gain / PARROT_GAIN * WHISTLE_GAIN;
                }
            }
        }
        self.due.advance(dt);
        self.voice.render(out, sr);
        self.top
            .set(FilterMode::LowPass, (5000.0 * tune).min(0.42 * sr), 0.1, sr);
        for o in out.iter_mut() {
            *o = self.top.tick(*o);
        }
        if !self.cons.idle() {
            for o in out.iter_mut() {
                *o += self.cons_bp.tick(self.noise.white()) * self.cons.tick();
            }
        }
        self.cons.quiet();
        // Whistle: a near-pure tone gliding (even in octaves) with a slight vibrato.
        if self.w_t < self.w_len || self.w_lvl > 1e-5 {
            let vib = self.vib.advance(6.0, dt);
            for o in out.iter_mut() {
                let u = (self.w_t / self.w_len.max(1e-3)).min(1.0);
                let env = if self.w_t >= self.w_len {
                    0.0
                } else if u < 0.12 {
                    u / 0.12
                } else if u > 0.8 {
                    (1.0 - u) / 0.2
                } else {
                    1.0
                };
                self.w_lvl += (env * self.w_amp - self.w_lvl) * 0.01;
                let hz = self.w_from
                    * (self.w_to / self.w_from.max(1.0)).powf(u * u * (3.0 - 2.0 * u))
                    * (1.0 + 0.006 * vib);
                self.w_phase += hz / sr;
                if self.w_phase >= 1.0 {
                    self.w_phase -= 1.0;
                }
                let s = (TAU * self.w_phase).sin();
                *o += (s + 0.12 * s * s * s) * self.w_lvl;
                self.w_t += 1.0 / sr;
            }
            if self.w_t >= self.w_len && self.w_lvl < 1e-5 {
                self.w_lvl = 0.0;
                self.w_len = 0.0;
            }
        }
        for o in out.iter_mut() {
            *o = self.air.tick(*o) * p.gain;
        }
        let sounding = self.voice.is_active()
            || self.due.pending()
            || !self.cons.idle()
            || self.w_t < self.w_len
            || self.w_lvl > 0.0;
        if !self
            .room
            .process(out, sounding, 0.3 * p.room, 0.7 + 2.0 * p.room, sr)
        {
            self.active = false;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// toucan
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A toucan: `call/type` 0 beak clack, 1 croak.
    ToucanParams / ToucanParamId {
        call: "call/type" = 0.0, int(0, 1);
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        hollow: "beak/hollow" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const CLACK_GAIN: f32 = 1.6;

/// The call's length and the room's ring time: a clack is a click, so its room rings briefly.
fn toucan_ring(p: &ToucanParams) -> (f32, f32) {
    if p.call.round() as u8 == 0 {
        (0.2, 0.35 + 1.2 * p.room)
    } else {
        (7.0 * 0.4 * 1.08 + 0.25, 0.6 + 2.0 * p.room)
    }
}
const CROAK_GAIN: f32 = 2.0;
const E_CLACK: u8 = 0;
const E_CROAK: u8 = 1;

/// The beak's modes (Hz) and their 60 dB ring times (s): light, hollow keratin.
const BEAK: [(f32, f32, f32); 4] = [
    (1150.0, 0.035, 1.0),
    (2350.0, 0.025, 0.7),
    (3700.0, 0.018, 0.5),
    (5400.0, 0.012, 0.3),
];

pub struct Toucan {
    sr: f32,
    rng: Rng,
    noise: Noise,
    due: Due,
    knock: Hit,
    modes: [Svf; 4],
    mode_lv: [f32; 4],
    body: Hit,
    body_bp: Svf,
    tick_hp: OnePole,
    voice: Voice,
    air: Air,
    room: Room,
    gain: f32,
    tune: f32,
    active: bool,
    pitch_ratio: f32,
}

impl Generator for Toucan {
    type P = ToucanParams;
    const NAME: &'static str = "toucan";
    const CATEGORY: &'static str = "jungle";
    const DOC: &'static str = "A toucan, one-shot by `call/type`: the beak clack (a light, hollow, woody knock, twice, the second 40..70 ms \
        later; three times when excited) or its croaking call (frog-like notes with bands near 1.6 and 2.8 kHz, in a run).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec {
            name: "power",
            default: 1.0,
            doc: "Soft .. hard",
        },
        InputSpec {
            name: "distance",
            default: 0.0,
            doc: "0 right here .. 1 high in the canopy",
        },
        InputSpec {
            name: "excitement",
            default: 0.3,
            doc: "0 calm .. 1 agitated: more clacks, a longer run of croaks",
        },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ToucanParams)> {
        let d = ToucanParams::default();
        vec![
            ("Beak clack", d),
            ("Croak", ToucanParams { call: 1.0, ..d }),
            (
                "Big bill",
                ToucanParams {
                    pitch: -4.0,
                    hollow: 0.8,
                    ..d
                },
            ),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x70CA_4000);
        Toucan {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            due: Due::default(),
            knock: Hit::default(),
            modes: [Svf::default(); 4],
            mode_lv: [0.0; 4],
            body: Hit::default(),
            body_bp: Svf::default(),
            tick_hp: OnePole::default(),
            voice: Voice::new(seed ^ 3, false),
            air: Air::default(),
            room: Room::new(sr),
            gain: 0.0,
            tune: 1.0,
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    fn trigger(&mut self, x: &[f32], p: &ToucanParams) {
        let (power, distance, exc) = (x[0].max(0.05), x[1], x[2]);
        let v = p.variation.clamp(0.0, 1.0);
        if !self.active {
            self.room.clear();
            self.air.reset();
        }
        self.due.clear();
        self.tune =
            (p.pitch / 12.0).exp2() * self.pitch_ratio * (1.0 + 0.04 * v * self.rng.next_bipolar());
        if p.call.round() as u8 == 0 {
            self.gain = CLACK_GAIN * power.powf(0.7);
            let n = if exc > 0.7 { 3 } else { 2 };
            let mut t = 0.0;
            for k in 0..n {
                let a = if k == 0 {
                    1.0
                } else {
                    self.rng.range(0.55, 0.8)
                };
                self.due.push(
                    t,
                    E_CLACK,
                    a,
                    if k == 0 {
                        1.0
                    } else {
                        self.rng.range(0.9, 0.97)
                    },
                );
                t += self.rng.range(0.04, 0.07);
            }
        } else {
            self.gain = CROAK_GAIN * power.powf(0.8);
            let n = 3 + (exc * 4.0 + self.rng.next_f32()) as usize;
            let gap = self.rng.range(0.28, 0.4);
            for k in 0..n {
                self.due.push(
                    k as f32 * gap * self.rng.range(0.92, 1.08),
                    E_CROAK,
                    self.rng.range(0.75, 1.0),
                    0.0,
                );
            }
        }
        far(&mut self.air, distance, self.sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &ToucanParams) -> Option<f32> {
        // Three clacks and their ring (in a short room ring), or eight croaks.
        let (call, rt) = toucan_ring(p);
        Some(call + rt + 0.1 + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &ToucanParams, out: &mut [f32]) {
        out.iter_mut().for_each(|s| *s = 0.0);
        if !self.active {
            return;
        }
        let sr = self.sr;
        let dt = out.len() as f32 / sr;
        let tune = self.tune;
        while let Some((kind, a, val)) = self.due.pop(dt) {
            let g = self.gain * a;
            if kind == E_CLACK {
                let hollow = 0.6 + 0.8 * p.hollow;
                for (k, &(hz, t60, lv)) in BEAK.iter().enumerate() {
                    let f = (hz * tune * val * self.rng.range(0.97, 1.03)).min(0.42 * sr);
                    // Ring time to an SVF resonance: Q = pi f t60 / 6.91.
                    let q = (core::f32::consts::PI * f * t60 * hollow / 6.91).clamp(1.0, 60.0);
                    self.modes[k].set(FilterMode::BandPass, f, (2.0 - 1.0 / q) / 1.98, sr);
                    // A band-pass peaks at Q: keep the modes' levels as given.
                    self.mode_lv[k] = lv / q.sqrt();
                }
                self.knock.hit(g, 0.003, 0.003, sr);
                self.body.hit(g * 0.5, 0.0005, 0.03, sr);
                self.body_bp
                    .set(FilterMode::BandPass, 480.0 * tune * val, 0.6, sr);
            } else {
                let f0 = 75.0 * tune * self.rng.range(0.93, 1.07);
                let u = Utter {
                    hz: (f0 * 0.95, f0 * 1.05, f0 * 0.9),
                    mid: 0.4,
                    dur: self.rng.range(0.12, 0.22),
                    attack: 0.015,
                    release: 0.06,
                    voiced: 1.0,
                    breath: 0.2,
                    shape: Shape {
                        vowel: 0.0,
                        shift: 2.2,
                        q: 1.6,
                        sub: 0.2,
                        sub_n: 2,
                        jitter: 0.05,
                        shimmer: 0.2,
                        tilt_hz: 8000.0,
                        wave: Waveform::Saw,
                    },
                    chaos: 0.03,
                    chaos_hz: 20.0,
                    flutter: 0.0,
                    flutter_hz: 1.0,
                    gain: g,
                };
                self.voice.start(u, 1.0, sr);
            }
        }
        self.due.advance(dt);
        self.voice.render(out, sr);
        let busy = !(self.knock.idle() && self.body.idle());
        if busy {
            let hp = hz_coef(3000.0, sr);
            for o in out.iter_mut() {
                let w = self.noise.white();
                let k = self.knock.tick();
                let ex = w * k;
                let mut y = 0.0;
                for (m, lv) in self.modes.iter_mut().zip(self.mode_lv) {
                    y += m.tick(ex) * lv;
                }
                let tick = self.tick_hp.hp(w, hp) * k * 0.3;
                *o +=
                    y * 6.0 + tick * 0.5 * k / (k + 0.02) + self.body_bp.tick(w) * self.body.tick();
            }
        } else {
            // Let the modes ring out.
            for o in out.iter_mut() {
                let mut y = 0.0;
                for (m, lv) in self.modes.iter_mut().zip(self.mode_lv) {
                    y += m.tick(0.0) * lv;
                }
                *o += y * 6.0;
            }
        }
        self.knock.quiet();
        self.body.quiet();
        for o in out.iter_mut() {
            *o = self.air.tick(*o) * p.gain;
        }
        let sounding = busy || self.voice.is_active() || self.due.pending();
        let (_, rt) = toucan_ring(p);
        if !self.room.process(out, sounding, 0.3 * p.room, rt, sr) {
            self.active = false;
            self.modes.iter_mut().for_each(|m| m.reset());
        }
    }
}
