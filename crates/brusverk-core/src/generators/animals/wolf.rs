//! Wolves: a single howl, yips and barks, and a pack chorus.
//!
//! **Transcribed from CC0 recordings** (`target/refs/animals/wolf`; `tools/animals/howl.py`
//! tracks the fundamental by harmonic summation with a 10 ms hop and reduces each call to
//! keypoints by RDP in semitones):
//!
//! * A lone grey wolf (betchkal, Cooper Creek, four howls): howls last 7..9 s at 350..410 Hz.
//!   Three shapes recur: a fast scoop up about 5 semitones in 0.3 s and a long hold that drifts
//!   by under a semitone; an early peak (+1.4 st at 10 %) and a slow fall of 3 st to the end;
//!   a rise of 2 st that sinks back over the howl and falls off at the end. The pitch wobbles
//!   only 2..9 cents rms (around 5 Hz) around its 250 ms smoothing. Harmonics 2 and 3 sit at
//!   -12 and -13 dB, 4 and 5 at -30 and -34, 6..8 at -42..-55 dB.
//! * Pack choruses (Yellowstone, Bay Mountain, two more): each voice howls 1..3 s, wobbles
//!   20..40 cents, and breaks: jumps of 3..5 semitones up and back within 30 ms (a yodel), or a
//!   falling end that drops up to an octave. Voices sit a few semitones apart, never on a
//!   chord, between 300 and 500 Hz (pups higher).
//! * Yips (Bay Mountain): arches 0.1..0.15 s long, up 3..4 semitones and down 5, at about
//!   600..700 Hz, 4..5 a second, brighter than howls (harmonics 2..3 near the fundamental).
//!
//! The voice is additive ([`super::Partials`]): eight harmonics at the measured levels, the
//! contour joined in semitones and smoothed (real howls never turn corners), the measured
//! wobble, and a little breath; barks use the creature [`Throat`]. A valley echo is the room.

use super::{contour_at, far, instance_seed, levels_db, name_seed, semis, Key, Partials, SETTLE};
use crate::blocks::{hz_coef, mix_seed, OnePole, Reverb, SlowNoise, BLOCK};
use crate::dsp::{balance, Air};
use crate::filter::{FilterMode, Svf};
use crate::generators::voice::{Shape, Throat};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::osc::Waveform;
use crate::params::{exp, int, lin, GAIN, UNIT};

/// A transcribed call type.
#[derive(Clone, Copy, Debug)]
pub struct Score {
    /// Seconds (shortest, longest) at `shape/length` 1.
    pub dur: (f32, f32),
    pub keys: &'static [Key],
    /// Pitch wobble, cents rms around the smoothed contour, and its rate (Hz).
    pub wobble: f32,
    pub wobble_hz: f32,
}

/// Howl shapes of a lone wolf (betchkal, Cooper Creek: howls at 1.8, 11.5, 29.3, 40.6 s).
pub const SOLO: [Score; 3] = [
    // Scoop up 5 st in 0.3 s, a long drifting hold, a short fall at the end.
    Score { dur: (5.5, 8.5), keys: &[(0.0, -5.0, 0.0), (0.03, -1.5, 0.55), (0.06, 0.0, 0.85), (0.19, 0.5, 1.0), (0.39, 0.2, 1.0), (0.6, 0.6, 0.95), (0.8, 0.3, 0.9), (0.93, -0.4, 0.7), (1.0, -1.6, 0.0)], wobble: 9.0, wobble_hz: 5.3 },
    // Early peak (+1.4 st at 10 %), then a slow fall of 3 st.
    // The end breaks between two registers as the breath runs out (29.3 s, 83..96 %).
    Score {
        dur: (6.5, 8.5),
        keys: &[(0.0, -1.0, 0.0), (0.03, -0.2, 0.7), (0.08, 1.2, 1.0), (0.26, -0.5, 0.95), (0.54, -0.7, 0.85), (0.8, -2.6, 0.65), (0.83, -3.6, 0.6), (0.85, -1.7, 0.55), (0.9, -3.0, 0.45), (0.92, -1.7, 0.4), (0.95, -3.1, 0.3), (1.0, -3.3, 0.0)],
        wobble: 9.0,
        wobble_hz: 5.8,
    },
    // Rise 2 st, sink back, fall away.
    Score { dur: (6.0, 8.5), keys: &[(0.0, -0.5, 0.0), (0.04, 0.8, 0.75), (0.084, 2.2, 1.0), (0.4, 1.4, 0.95), (0.684, 0.7, 0.9), (0.88, -1.7, 0.6), (1.0, -0.9, 0.0)], wobble: 10.0, wobble_hz: 4.7 },
];

/// Chorus voices: shorter, wobblier, with breaks (Yellowstone and Bay Mountain packs).
pub const CHORUS: [Score; 4] = [
    // A yodel: jumps of 3 st up and back (Yellowstone 3.9 s; the voice holds for several
    // seconds between breaks).
    Score {
        dur: (3.0, 6.0),
        keys: &[(0.0, -0.8, 0.0), (0.04, 0.0, 0.8), (0.2, -0.5, 0.9), (0.207, 2.9, 1.0), (0.29, 0.7, 0.95), (0.5, 0.9, 0.85), (0.6, 0.4, 0.9), (0.607, 3.2, 0.95), (0.7, 1.0, 0.9), (0.9, 0.6, 0.75), (1.0, -0.6, 0.0)],
        wobble: 25.0,
        wobble_hz: 4.7,
    },
    // A swoop: up 5 st, held, and broken back down (Paresh 7.5 s).
    Score { dur: (2.0, 4.0), keys: &[(0.0, -0.5, 0.0), (0.1, 0.0, 0.8), (0.23, 5.1, 1.0), (0.42, 4.5, 1.0), (0.6, 4.4, 0.9), (0.665, 0.4, 0.85), (0.93, -0.3, 0.6), (1.0, -1.5, 0.0)], wobble: 30.0, wobble_hz: 3.1 },
    // A hold that falls off, the end dropping most of an octave (Yellowstone 31 s, Bay Mtn 22 s).
    Score { dur: (2.5, 5.0), keys: &[(0.0, -1.0, 0.0), (0.06, 0.0, 0.85), (0.5, -0.3, 1.0), (0.83, -0.9, 0.85), (0.92, -3.5, 0.6), (1.0, -9.0, 0.0)], wobble: 15.0, wobble_hz: 4.1 },
    // A rising wail that settles (Yellowstone 7.2 s).
    Score { dur: (2.0, 4.0), keys: &[(0.0, -0.5, 0.0), (0.109, 3.5, 0.9), (0.395, 1.8, 1.0), (0.8, 1.3, 0.85), (1.0, 0.6, 0.0)], wobble: 25.0, wobble_hz: 3.2 },
];

/// A yip: a quick arch (Bay Mountain 1.8..2.6 s and 9.9..10.8 s).
pub const YIP: Score = Score { dur: (0.09, 0.15), keys: &[(0.0, -3.0, 0.0), (0.15, -1.2, 0.8), (0.45, 0.4, 1.0), (0.8, -2.2, 0.6), (1.0, -5.0, 0.0)], wobble: 0.0, wobble_hz: 5.0 };
/// A bark: a short rough "wuf".
pub const BARK: Score = Score { dur: (0.12, 0.2), keys: &[(0.0, 0.0, 0.0), (0.1, 1.5, 1.0), (0.5, 0.0, 0.6), (1.0, -3.0, 0.0)], wobble: 0.0, wobble_hz: 5.0 };

/// Yips sit this far above the howl (600..700 Hz over 380).
pub const YIP_RATIO: f32 = 1.65;
/// Barks sit this far below it.
pub const BARK_RATIO: f32 = 0.6;
/// Yips follow each other at 4..5 a second.
pub const YIP_GAP: (f32, f32) = (0.2, 0.24);

/// Harmonic levels of a howl (dB re the fundamental), as measured on the lone wolf (median of
/// four howls; h2 -7..-13, h3 -12..-18, h4 -27..-32, h5 -30..-37, h6 -39..-50, h7 -51..-58).
pub const HOWL_DB: [f32; 8] = [0.0, -11.0, -14.0, -29.0, -33.0, -44.0, -54.0, -60.0];
/// Yips are brighter.
pub const YIP_DB: [f32; 8] = [0.0, -6.0, -6.0, -14.0, -16.0, -30.0, -40.0, -50.0];

const N_PARTIALS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Howl,
    Yip,
    Bark,
}

/// One wolf's voice: plays one call at a time.
pub struct Howler {
    partials: Partials,
    throat: Throat,
    noise: Noise,
    breath_bp: Svf,
    drift: SlowNoise,
    rng: Rng,
    kind: Kind,
    keys: &'static [Key],
    levels: [f32; N_PARTIALS],
    eff: [f32; N_PARTIALS],
    base: f32,
    dur: f32,
    t: f32,
    semi: OnePole,
    amp: OnePole,
    semi_coef: f32,
    amp_coef: f32,
    wob_phase: f32,
    wob_hz: f32,
    wob_depth: f32,
    gain: f32,
    active: bool,
    started: bool,
}

impl Howler {
    pub fn new(seed: u32) -> Self {
        Howler {
            partials: Partials::default(),
            throat: Throat::new(seed ^ 0xBA4C, false),
            noise: Noise::new(mix_seed(seed ^ 0x4E01)),
            breath_bp: Svf::default(),
            drift: SlowNoise::new(seed ^ 0xD41F),
            rng: Rng::new(mix_seed(seed ^ 0x3A11)),
            kind: Kind::Howl,
            keys: SOLO[0].keys,
            levels: [0.0; N_PARTIALS],
            eff: [0.0; N_PARTIALS],
            base: 380.0,
            dur: 1.0,
            t: 0.0,
            semi: OnePole::default(),
            amp: OnePole::default(),
            semi_coef: 0.0,
            amp_coef: 0.0,
            wob_phase: 0.0,
            wob_hz: 5.0,
            wob_depth: 0.0,
            gain: 0.0,
            active: false,
            started: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Restart the random streams (repeatable renders).
    pub fn reseed(&mut self, seed: u32) {
        self.noise = Noise::new(mix_seed(seed ^ 0x4E01));
        self.drift = SlowNoise::new(seed ^ 0xD41F);
        self.rng = Rng::new(mix_seed(seed ^ 0x3A11));
        self.throat.reseed(seed ^ 0xBA4C);
    }

    /// Start a call. `brightness` 0.5 is the measured harmonic balance, `wobble` scales the
    /// measured pitch wobble.
    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, kind: Kind, score: &Score, base: f32, dur: f32, gain: f32, brightness: f32, wobble: f32, sr: f32) {
        self.kind = kind;
        self.keys = score.keys;
        self.base = base;
        self.dur = dur.max(0.02);
        self.t = 0.0;
        self.gain = gain;
        let table = if kind == Kind::Yip { &YIP_DB } else { &HOWL_DB };
        let k = 1.5 - brightness.clamp(0.0, 1.0);
        let mut dbs = [0.0; N_PARTIALS];
        for (d, t) in dbs.iter_mut().zip(table) {
            *d = t * k;
        }
        levels_db(&dbs, &mut self.levels);
        // Long calls glide (12 Hz smoothing rounds every corner); short ones follow closely.
        let smooth = match kind {
            Kind::Howl => 12.0,
            _ => 60.0,
        };
        self.semi_coef = hz_coef(smooth, sr);
        self.amp_coef = hz_coef(if kind == Kind::Howl { 25.0 } else { 120.0 }, sr);
        self.wob_hz = score.wobble_hz * (1.0 + 0.15 * self.rng.next_bipolar());
        // Real wobble is irregular: a little of it periodic, most of it slow noise (together
        // about 0.53 x depth rms).
        self.wob_depth = score.wobble * wobble / 100.0 / 0.53;
        self.wob_phase = self.rng.next_f32();
        self.started = false;
        self.breath_bp.set(FilterMode::BandPass, (base * 2.5).min(0.4 * sr), 0.2, sr);
        if kind == Kind::Bark {
            let shape = Shape { vowel: 0.6, shift: 0.85, q: 0.9, sub: 0.45, sub_n: 2, jitter: 0.05, shimmer: 0.2, tilt_hz: 2200.0, wave: Waveform::Saw };
            self.throat.set(&shape, sr);
            self.throat.reset();
        }
        self.active = true;
    }

    /// One sample.
    #[inline]
    pub fn tick(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let dt = 1.0 / sr;
        let u = self.t / self.dur;
        let (s, a) = contour_at(self.keys, u.min(1.0));
        if !self.started {
            self.semi = OnePole::default();
            self.semi.lp(s, 1.0);
            self.started = true;
        }
        let s = self.semi.lp(s, self.semi_coef);
        let a = self.amp.lp(if u >= 1.0 { 0.0 } else { a }, self.amp_coef);
        self.t += dt;
        self.wob_phase += self.wob_hz * dt;
        if self.wob_phase >= 1.0 {
            self.wob_phase -= 1.0;
        }
        let wob = if self.wob_depth > 0.0 { self.wob_depth * (0.5 * (TAU * self.wob_phase).sin() + 0.8 * self.drift.advance(2.0 * self.wob_hz, dt)) } else { 0.0 };
        let f = self.base * semis(s + wob);
        let y = match self.kind {
            Kind::Bark => self.throat.tick(f, a, a * 0.6, sr) * 3.5,
            _ => {
                let breath = self.breath_bp.tick(self.noise.white()) * 0.05;
                (self.partials.tick(f, &self.eff, sr) + breath) * a
            }
        };
        if u >= 1.0 && a < 1e-4 {
            self.active = false;
            self.partials.reset();
            self.amp = OnePole::default();
            self.breath_bp.reset();
        }
        y * self.gain
    }

    /// Once per block: darker when quieter (the mouth opens at the loudest).
    pub fn block(&mut self) {
        let (_, a) = contour_at(self.keys, (self.t / self.dur).min(1.0));
        let a = a.clamp(0.05, 1.0);
        for (k, (e, l)) in self.eff.iter_mut().zip(&self.levels).enumerate() {
            *e = l * a.powf(0.25 * k as f32);
        }
    }
}

/// Ends a sound's room tail smoothly: the reverb rings on, then fades over its last 50 ms.
pub(crate) struct Tail {
    pub reverb: Reverb,
    pub left: f32,
}

impl Tail {
    pub fn new(sr: f32) -> Self {
        Tail { reverb: Reverb::new(sr), left: 0.0 }
    }
}

// ---------------------------------------------------------------------------------------------
// A wolf: a voice plus its yip bouts
// ---------------------------------------------------------------------------------------------

/// A voice with a queue of yips or barks to follow.
pub struct Wolf {
    pub voice: Howler,
    queue: u32,
    queue_kind: Kind,
    gap: f32,
}

impl Wolf {
    pub fn new(seed: u32) -> Self {
        Wolf { voice: Howler::new(seed), queue: 0, queue_kind: Kind::Yip, gap: 0.0 }
    }

    pub fn is_active(&self) -> bool {
        self.voice.is_active() || self.queue > 0
    }

    pub fn queue(&mut self, kind: Kind, n: u32, first_gap: f32) {
        self.queue_kind = kind;
        self.queue = n;
        self.gap = first_gap;
    }

    pub fn clear(&mut self) {
        self.queue = 0;
    }

    /// Advance a block; starts queued yips/barks at the measured spacing.
    pub fn block(&mut self, n: usize, base: f32, gain: f32, brightness: f32, sr: f32) {
        if self.queue > 0 {
            self.gap -= n as f32 / sr;
            if self.gap <= 0.0 && !self.voice.is_active() {
                let r = &mut self.voice.rng;
                let (score, ratio) = if self.queue_kind == Kind::Bark { (&BARK, BARK_RATIO) } else { (&YIP, YIP_RATIO) };
                let dur = r.range(score.dur.0, score.dur.1);
                let hz = base * ratio * semis(1.5 * r.next_bipolar());
                let g = gain * r.range(0.6, 1.0) * if self.queue_kind == Kind::Bark { 1.0 } else { 0.55 };
                let gap = r.range(YIP_GAP.0, YIP_GAP.1) * if self.queue_kind == Kind::Bark { 1.8 } else { 1.0 };
                let kind = self.queue_kind;
                self.voice.start(kind, score, hz, dur, g, brightness, 0.0, sr);
                self.queue -= 1;
                self.gap = gap;
            }
        }
        self.voice.block();
    }
}

// ---------------------------------------------------------------------------------------------
// wolf_howl and wolf_yip (one-shots)
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A wolf's voice, shared by `wolf_howl`, `wolf_yip` and `wolf_pack`; presets are wolves.
    WolfParams / WolfParamId {
        pitch: "voice/pitch_hz" = 380.0, exp(150.0, 900.0);
        brightness: "voice/brightness" = 0.5, UNIT;
        wobble: "voice/wobble" = 1.0, exp(0.25, 4.0);
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

fn wolf_presets() -> Vec<(&'static str, WolfParams)> {
    let d = WolfParams::default();
    vec![
        // A lone wolf across a valley: long howls, a long echo.
        ("Lone wolf", WolfParams { length: 1.25, room: 0.8, ..d }),
        // Close by: brighter, a short room.
        ("Close", WolfParams { brightness: 0.75, room: 0.2, ..d }),
        // A young wolf: higher, wobblier, shorter.
        ("Young wolf", WolfParams { pitch: 540.0, brightness: 0.6, wobble: 2.0, length: 0.7, ..d }),
        // A coyote: high, quick, yippy.
        ("Coyote", WolfParams { pitch: 620.0, brightness: 0.65, wobble: 2.5, length: 0.55, room: 0.35, ..d }),
        // A huge, dark beast (a dire wolf or a werewolf).
        ("Dire wolf", WolfParams { pitch: 230.0, brightness: 0.7, wobble: 0.7, length: 1.2, room: 0.65, ..d }),
    ]
}

/// Output level of the wolf voices (a howl at full power peaks near -6 dBFS).
const WOLF_GAIN: f32 = 0.25;
const ROOM_FADE: f32 = 0.05;

fn room_rt(p: &WolfParams) -> f32 {
    0.8 + 3.2 * p.room
}

/// Shared by the two one-shots: one wolf, Air and a valley room.
struct OneWolf {
    sr: f32,
    seed: u32,
    wolf: Wolf,
    air: Air,
    tail: Tail,
    rng: Rng,
    base: f32,
    brightness: f32,
    gain: f32,
    active: bool,
    pitch_ratio: f32,
}

impl OneWolf {
    fn new(sr: f32, seed: u32) -> Self {
        OneWolf { sr, seed, wolf: Wolf::new(seed), air: Air::default(), tail: Tail::new(sr), rng: Rng::new(mix_seed(seed ^ 0x77)), base: 380.0, brightness: 0.5, gain: 0.0, active: false, pitch_ratio: 1.0 }
    }

    /// Common trigger setup; returns the variation.
    fn begin(&mut self, x: &[f32], p: &WolfParams) -> f32 {
        let v = p.variation.clamp(0.0, 1.0);
        if v <= 0.0 && !self.active {
            self.rng = Rng::new(mix_seed(self.seed ^ 0x77));
            self.wolf.voice.reseed(self.seed);
            self.tail.reverb.clear();
        }
        let (power, distance, pitch) = (x[0], x[1], x[2]);
        self.base = p.pitch * semis((pitch - 0.5) * 13.0 + v * 1.2 * self.rng.next_bipolar()) * self.pitch_ratio;
        self.brightness = (p.brightness + 0.15 * (power - 0.7)).clamp(0.0, 1.0);
        self.gain = WOLF_GAIN * (0.2 + 0.8 * power) * (1.0 + 0.2 * v * self.rng.next_bipolar());
        far(&mut self.air, distance, self.sr);
        self.active = true;
        v
    }

    fn render(&mut self, p: &WolfParams, out: &mut [f32]) {
        if !self.active {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let sr = self.sr;
        self.wolf.block(out.len(), self.base, self.gain, self.brightness, sr);
        for o in out.iter_mut() {
            *o = self.air.tick(self.wolf.voice.tick(sr));
        }
        let sounding = self.wolf.is_active();
        let rt = room_rt(p);
        let send = 0.5 * p.room;
        let start = self.tail.left;
        self.tail.left = if sounding { rt } else { (self.tail.left - out.len() as f32 / sr).max(0.0) };
        if send > 0.0 && (sounding || start > 0.0) {
            let (a, b) = if sounding { (1.0, 1.0) } else { ((start / ROOM_FADE).min(1.0), (self.tail.left / ROOM_FADE).min(1.0)) };
            let step = (b - a) / out.len() as f32;
            let mut fade = a;
            for o in out.iter_mut() {
                fade += step;
                *o += self.tail.reverb.tick(*o, rt, 0.55) * send * fade;
            }
        }
        for o in out.iter_mut() {
            *o *= p.gain;
        }
        if !sounding && self.tail.left <= 0.0 {
            self.active = false;
            self.air.reset();
            self.tail.reverb.clear();
        }
        debug_assert!(out.len() <= BLOCK);
    }
}

const WOLF_INPUTS: &[InputSpec] = &[
    InputSpec { name: "power", default: 1.0, doc: "A soft call .. full voice: level and brightness" },
    InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off (duller, quieter)" },
    InputSpec { name: "pitch", default: 0.5, doc: "0 a big low wolf (-6 st) .. 0.5 as the preset .. 1 a pup (+7 st)" },
    InputSpec { name: "excitement", default: 0.3, doc: "0..0.5 a lone wolf's long howl; above 0.5 a short chorus howl with breaks, and above 0.6 yips after it" },
];

/// `wolf_howl`: one howl, transcribed.
pub struct WolfHowl {
    one: OneWolf,
}

impl Generator for WolfHowl {
    type P = WolfParams;
    const NAME: &'static str = "wolf_howl";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A wolf's howl, transcribed from CC0 recordings: a lone wolf's 5..9 s howls (a scoop up and a long hold, an early peak \
        and a slow fall, a rise that sinks away) or, excited, a pack voice's short howl with breaks, then yips. Smooth contours with the measured \
        wobble and harmonics; a valley echo.";
    const INPUTS: &'static [InputSpec] = WOLF_INPUTS;
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.one.pitch_ratio = ratio;
    }

    fn presets() -> Vec<(&'static str, WolfParams)> {
        wolf_presets()
    }

    fn new(sr: f32) -> Self {
        WolfHowl { one: OneWolf::new(sr, name_seed(Self::NAME)) }
    }

    fn trigger(&mut self, x: &[f32], p: &WolfParams) {
        let v = self.one.begin(x, p);
        let exc = x[3];
        let r = &mut self.one.rng;
        let (score, yips) = if exc < 0.5 {
            (SOLO[(r.next_u32() % SOLO.len() as u32) as usize], 0)
        } else {
            (CHORUS[(r.next_u32() % CHORUS.len() as u32) as usize], ((exc - 0.6).max(0.0) * 12.0).round() as u32)
        };
        let u = r.next_f32();
        let dur = (score.dur.0 + (score.dur.1 - score.dur.0) * (0.5 + (u - 0.5) * 2.0 * v.max(0.2)).clamp(0.0, 1.0)) * p.length;
        let (base, gain, br, sr) = (self.one.base, self.one.gain, self.one.brightness, self.one.sr);
        self.one.wolf.clear();
        self.one.wolf.voice.start(Kind::Howl, &score, base, dur, gain, br, p.wobble, sr);
        if yips > 0 {
            self.one.wolf.queue(Kind::Yip, yips, dur + 0.15);
        }
    }

    fn is_active(&self) -> bool {
        self.one.active
    }

    fn length(p: &WolfParams) -> Option<f32> {
        let longest = SOLO.iter().chain(CHORUS.iter()).map(|s| s.dur.1).fold(0.0, f32::max);
        Some(longest * p.length + 0.15 + 5.0 * 0.3 + 0.2 + room_rt(p) + 2.0 * BLOCK as f32 / 8000.0 + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &WolfParams, out: &mut [f32]) {
        self.one.render(p, out);
    }
}

/// `wolf_yip`: a bout of yips, or barks.
pub struct WolfYip {
    one: OneWolf,
}

impl Generator for WolfYip {
    type P = WolfParams;
    const NAME: &'static str = "wolf_yip";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A wolf's yips (quick 0.1 s arches, 4..5 a second, as measured in a pack chorus) or, with `bark`, gruff barks. \
        `excitement` sets how many.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "A soft call .. full voice" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off" },
        InputSpec { name: "pitch", default: 0.5, doc: "0 a big low wolf .. 1 a pup" },
        InputSpec { name: "excitement", default: 0.5, doc: "0 one call .. 1 a bout of eight" },
        InputSpec { name: "bark", default: 0.0, doc: "0 yips .. 1 barks" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.one.pitch_ratio = ratio;
    }

    fn presets() -> Vec<(&'static str, WolfParams)> {
        wolf_presets()
    }

    fn new(sr: f32) -> Self {
        WolfYip { one: OneWolf::new(sr, name_seed(Self::NAME)) }
    }

    fn trigger(&mut self, x: &[f32], p: &WolfParams) {
        self.one.begin(x, p);
        let n = 1 + (x[3] * 7.0).round() as u32;
        let kind = if x[4] >= 0.5 { Kind::Bark } else { Kind::Yip };
        self.one.wolf.clear();
        self.one.wolf.queue(kind, n, 0.0);
    }

    fn is_active(&self) -> bool {
        self.one.active
    }

    fn length(p: &WolfParams) -> Option<f32> {
        Some(8.0 * YIP_GAP.1 * 1.8 + 0.25 + room_rt(p) + 2.0 * BLOCK as f32 / 8000.0 + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &WolfParams, out: &mut [f32]) {
        self.one.render(p, out);
    }
}

// ---------------------------------------------------------------------------------------------
// wolf_pack
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A pack: `pack/size` wolves a few semitones apart (`pack/spread_semitones`), each at its
    /// own distance and place, joining the chorus one by one.
    WolfPackParams / WolfPackParamId {
        size: "pack/size" = 5.0, int(1, 8);
        spread: "pack/spread_semitones" = 4.0, lin(0.0, 8.0);
        pitch: "voice/pitch_hz" = 380.0, exp(150.0, 900.0);
        brightness: "voice/brightness" = 0.5, UNIT;
        wobble: "voice/wobble" = 1.0, exp(0.25, 4.0);
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        width: "space/width" = 0.8, UNIT;
        room: "space/room" = 0.55, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const PACK: usize = 8;
/// Each wolf's pitch offset at spread 4 (semitones): a few apart, never a chord.
const OFFSETS: [f32; PACK] = [0.0, 2.6, -3.4, 4.3, -1.6, 6.1, -5.3, 1.2];
/// Extra distance and pan of each wolf.
const PLACES: [(f32, f32); PACK] = [(0.0, 0.0), (0.15, -0.5), (0.3, 0.55), (0.1, -0.25), (0.45, 0.7), (0.25, 0.3), (0.55, -0.75), (0.35, 0.15)];

struct PackWolf {
    wolf: Wolf,
    air: Air,
    wait: f32,
    detune: f32,
}

/// `wolf_pack`: a chorus.
pub struct WolfPack {
    sr: f32,
    wolves: Vec<PackWolf>,
    rng: Rng,
    reverb: Reverb,
}

impl Generator for WolfPack {
    type P = WolfPackParams;
    const NAME: &'static str = "wolf_pack";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A wolf pack at night: up to eight wolves a few semitones apart, at their own distances, joining a chorus one by one \
        (the leader's long howl first, then shorter howls that break and yodel). `chorus` sets how many howl, `excitement` adds yips and barks. Stereo.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "chorus", default: 0.6, doc: "0 silent .. a lone howl now and then .. 1 the whole pack howling" },
        InputSpec { name: "excitement", default: 0.3, doc: "0 mournful long howls .. 1 short broken howls, yips and barks" },
        InputSpec { name: "distance", default: 0.3, doc: "0 among the pack .. 1 across the valley" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, WolfPackParams)> {
        let d = WolfPackParams::default();
        vec![
            ("Small pack", WolfPackParams { size: 3.0, ..d }),
            ("Big pack", WolfPackParams { size: 8.0, spread: 5.0, ..d }),
            ("Coyotes", WolfPackParams { size: 5.0, pitch: 620.0, wobble: 2.5, length: 0.55, brightness: 0.65, room: 0.35, ..d }),
            ("Valley", WolfPackParams { room: 0.85, width: 1.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x3017_0000);
        let mut rng = Rng::new(mix_seed(seed ^ 0x11));
        let wolves = (0..PACK)
            .map(|i| PackWolf { wolf: Wolf::new(mix_seed(seed ^ (i as u32 + 1).wrapping_mul(0x5bd1_e995))), air: Air::default(), wait: 0.3 + i as f32 * rng.range(0.6, 1.4), detune: rng.next_bipolar() * 0.5 })
            .collect();
        WolfPack { sr, wolves, rng, reverb: Reverb::new(sr) }
    }

    fn block(&mut self, x: &[f32], p: &WolfPackParams, out: &mut [f32]) {
        let (mut l, mut rr) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        let n = out.len();
        self.render(x, p, 0.0, &mut l[..n], &mut rr[..n]);
        out.copy_from_slice(&l[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &WolfPackParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}

impl WolfPack {
    fn render(&mut self, x: &[f32], p: &WolfPackParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt_block = n as f32 / sr;
        let (chorus, exc, distance) = (x[0], x[1], x[2]);
        let size = (p.size.round() as usize).clamp(1, PACK);
        let howling = self.wolves[..size].iter().filter(|w| w.wolf.is_active()).count();
        left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
        let norm = 1.0 / (size as f32).sqrt().max(1.0) * 2.2;
        for i in 0..size {
            let w = &mut self.wolves[i];
            // The whole pack is never further than a valley away: distance 1 is 70 % of `far`.
            far(&mut w.air, 0.7 * (distance + PLACES[i].0 * (1.0 - distance)).min(1.0), sr);
            let base = p.pitch * semis(OFFSETS[i] * p.spread / 4.0 + w.detune);
            let gain = WOLF_GAIN * norm;
            if !w.wolf.is_active() {
                w.wait -= dt_block;
                if w.wait <= 0.0 {
                    // Wolf i joins once the chorus reaches its place in the pack; the leader
                    // howls even at a low chorus. Others are drawn in by those howling.
                    let need = i as f32 / size as f32;
                    let pull = 0.15 * howling as f32 / size as f32;
                    if chorus > 0.02 && chorus + pull >= need {
                        let r = &mut self.rng;
                        let yip_bout = r.next_f32() < 0.6 * exc * exc && i > 0;
                        let bark = r.next_f32() < 0.12 * exc;
                        if bark {
                            w.wolf.queue(Kind::Bark, 1 + (r.next_u32() % 3), 0.0);
                        } else if yip_bout {
                            w.wolf.queue(Kind::Yip, 3 + (r.next_u32() % 5), 0.0);
                        } else {
                            let solo = (i == 0 && exc < 0.6) || r.next_f32() > 0.4 + exc;
                            let score = if solo { SOLO[(r.next_u32() % 3) as usize] } else { CHORUS[(r.next_u32() % 4) as usize] };
                            let dur = r.range(score.dur.0, score.dur.1) * p.length;
                            let g = gain * r.range(0.7, 1.0);
                            w.wolf.voice.start(Kind::Howl, &score, base, dur, g, p.brightness, p.wobble, sr);
                            if exc > 0.6 && r.next_f32() < exc {
                                w.wolf.queue(Kind::Yip, 2 + (r.next_u32() % 4), dur + 0.1);
                            }
                        }
                        // Pause before the next call: short in a full chorus, long for a lone wolf.
                        w.wait = r.range(0.4, 2.5) * (0.6 + 5.0 * (1.0 - chorus).powi(2)) + if i == 0 { r.range(0.5, 2.0) } else { 0.0 };
                    } else {
                        w.wait = 0.5;
                    }
                }
            }
            w.wolf.block(n, base, gain, p.brightness, sr);
            if !w.wolf.voice.is_active() && !w.wolf.is_active() {
                continue;
            }
            let (pl, pr) = balance(PLACES[i].1 * width);
            for k in 0..n {
                let y = w.air.tick(w.wolf.voice.tick(sr));
                left[k] += y * pl;
                right[k] += y * pr;
            }
        }
        // A shared valley: the far wolves wetter.
        let rt = 0.8 + 3.2 * p.room;
        let send = 0.5 * p.room * (0.6 + 0.6 * distance);
        if send > 0.0 {
            for k in 0..n {
                let m = 0.5 * (left[k] + right[k]);
                let (wet, side) = self.reverb.tick_stereo(m, rt, 0.55);
                left[k] += (wet + side * width) * send;
                right[k] += (wet - side * width) * send;
            }
        }
        for s in left.iter_mut().chain(right.iter_mut()) {
            *s *= p.gain;
        }
    }
}
