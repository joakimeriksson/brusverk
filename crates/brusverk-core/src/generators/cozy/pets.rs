//! Pets: a dog (`dog_bark`, `dog_whine`, `dog_pant`, `dog_growl`) and a cat (`cat_meow`,
//! `cat_purr`, `cat_hiss`).
//!
//! **Transcribed from CC0 recordings** (`target/refs/cozy/{dog,cat}`, measured with
//! `tools/cozy/callstats.py`, `vibrato.py` and `pulse.py`):
//!
//! * Barks last 0.18..0.25 s with an arched pitch (up 3..6 semitones in the middle) and come in
//!   bouts: a big dog (f0 350..430 Hz, formant peaks 400/800/1200 Hz) 2..3 barks 0.30..0.35 s
//!   apart; a medium dog (500..620 Hz, peaks 580/920/1400 Hz, the fundamental strongest) 2..5
//!   barks 0.36..0.40 s apart; a small dog (750..800 Hz, peaks 770 and 1250 Hz) noisy (a third
//!   to a half voiced), single barks 0.55..1.3 s apart.
//! * A whine is a nearly pure tone falling 6..11 semitones (865 -> 450 Hz in 0.6 s, 1020 -> 660
//!   Hz in 1.8 s), swelling to 70 % of the call, with a slow 2..4 Hz wobble of ±50..100 cents.
//! * Panting: 4.5 strokes a second (heavy, slow) up to 10 (fast), out and in alternating; the
//!   out-breath ramps up over 130..155 ms and cuts off, the in-breath starts at once and decays.
//!   Peaks at 490 and 750 Hz (slow), 1.5 and 3..4 kHz (fast).
//! * A soft growl is a pulse train at 18.5..19 Hz with no stable pitch, formants at 200 and
//!   500 Hz (-4 dB), centroid 360 Hz.
//! * A meow (0.9..1.1 s at 560..660 Hz) is defined by its formant sweep: the centroid falls
//!   2.4 -> 0.65 kHz as the mouth closes ("i-a-ow"); vibrato 5..7 Hz ±20..60 cents; level
//!   peaking at 30 % of the call. A kitten's mew is 0.55 s at 1.2..1.3 kHz.
//! * A purr pulses at 25..27 Hz (comb strongest at 50 and 76 Hz), in alternating breaths: a
//!   louder phase of 0.4..0.8 s, a 5..8 dB quieter one of 0.3..0.5 s, split by 50..100 ms dips.
//! * A hiss is 0.55 s of noise centred at 6 kHz (80 % above 2.5 kHz), a 150..200 ms attack.

use super::call::{call_inputs, rough, tilt, AnimalShot, Call, CallIn, Species, Syl};
use super::{instance_seed, semis, shot, Ambience};
use crate::blocks::{hz_coef, mix_seed, OnePole};
use crate::generators::voice::{Shape, Throat};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::osc::Waveform;
use crate::params::{GAIN, UNIT};

/// Geometric interpolation between small (`size` 0), medium (0.5) and big (1) values.
#[inline]
pub fn by_size(size: f32, small: f32, medium: f32, big: f32) -> f32 {
    let s = size.clamp(0.0, 1.0);
    if s < 0.5 {
        small * (medium / small).powf(s * 2.0)
    } else {
        medium * (big / medium).powf(s * 2.0 - 1.0)
    }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// ---------------------------------------------------------------------------------------------
// Dog
// ---------------------------------------------------------------------------------------------

/// A bout of barks.
pub fn bark(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let s = c.size;
    let f0 = by_size(s, 780.0, 560.0, 390.0) * c.pitch * semis(2.0 * c.mood);
    let shift = by_size(s, 1.1, 0.8, 0.6);
    // Bouts: small dogs bark singly, bigger dogs in quick runs; excitement adds barks.
    // A run lasts at most ~2 s: small dogs' barks are further apart, so fewer.
    let n = (1.0 + c.mood * lerp(2.0, 4.0, s) * r.range(0.95, 1.25)).round().clamp(1.0, by_size(s, 3.0, 5.0, 6.0).round()) as usize;
    let ioi = by_size(s, 0.6, 0.38, 0.32) * (1.0 - 0.3 * c.mood);
    let mut at = 0.0;
    for i in 0..n {
        let dur = by_size(s, 0.2, 0.22, 0.195) * r.range(0.88, 1.12) * c.length.sqrt();
        let arch = by_size(s, 2.5, 3.4, 5.5) * r.range(0.8, 1.2);
        let keys = [(0.0, 0.0, 0.0), (0.18, 0.7 * arch, 0.85), (0.4, arch, 1.0), (0.65, arch * 0.9, 0.75), (0.85, 0.2 * arch, 0.3), (1.0, -1.0, 0.0)];
        let mut b = Syl::new(at, dur, f0 * semis(r.range(-0.6, 0.6) - 0.3 * i as f32), &keys);
        b.vowel = [0.4, 0.0, 0.0];
        // Closing to "wuf", but never so far that the first formant meets the fundamental.
        b.close = by_size(s, 0.85, 0.8, 0.9);
        b.shift = shift * r.range(0.95, 1.05);
        // Broad formants: a bark's pitch sweeps through them without ringing them.
        b.q = by_size(s, 1.0, 0.9, 0.6);
        b.voiced = by_size(s, 0.5, 1.0, 1.0);
        b.breath = by_size(s, 0.2, 0.12, 0.15);
        b.sub = rough(by_size(s, 0.25, 0.25, 0.12), c);
        b.jitter = 0.04;
        b.shimmer = 0.2;
        b.tilt_hz = tilt(by_size(s, 900.0, 900.0, 1500.0), c);
        // Small dogs' noisy yaps carry more level per unit of voice.
        b.gain = by_size(s, 0.45, 1.0, 0.55) * if i == 0 { 1.0 } else { r.range(0.7, 0.95) };
        b.smooth_hz = 70.0;
        call.push(b);
        at += ioi * r.range(0.9, 1.15);
        // Small dogs: now and then a quick double "yap-yap" 40 ms apart.
        if s < 0.3 && r.next_f32() < 0.3 && i + 1 < n {
            let mut d = b;
            d.at = b.end() + 0.04;
            d.dur = dur * 0.8;
            d.gain *= 0.8;
            call.push(d);
            at += 0.2;
        }
    }
}

/// A whine (long, falling) or whimpers (short swoops).
pub fn whine(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let f0 = 1050.0 * c.pitch;
    let base = |at: f32, dur: f32, keys: &[(f32, f32, f32)]| {
        let mut w = Syl::new(at, dur, f0, keys);
        w.vowel = [4.0, 3.5, 4.0];
        w.shift = 1.2;
        w.tilt_hz = tilt(2200.0, c);
        w.breath = 0.04;
        w.vib_hz = 3.0;
        w.vib_st = 0.7;
        w.smooth_hz = 15.0;
        w
    };
    if c.mood < 0.3 {
        // Whimpers: two or three short swoops (160..420 ms, ±4..6 st).
        let n = 2 + (r.next_u32() % 2) as usize;
        let mut at = 0.0;
        for _ in 0..n {
            let dur = r.range(0.16, 0.42) * c.length;
            let sw = r.range(4.0, 6.0) * if r.next_f32() < 0.5 { 1.0 } else { -1.0 };
            let mut w = base(at, dur, &[(0.0, 0.0, 0.0), (0.3, 0.5 * sw, 0.9), (0.7, sw, 1.0), (1.0, 0.6 * sw, 0.0)]);
            w.f0 *= semis(r.range(-1.0, 2.0));
            w.smooth_hz = 30.0;
            w.vib_st = 0.3;
            call.push(w);
            at += dur + r.range(0.12, 0.3);
        }
    } else {
        let dur = lerp(0.6, 1.9, (c.mood - 0.3) / 0.7) * c.length * r.range(0.9, 1.1);
        let fall = lerp(6.0, 8.0, c.mood);
        call.push(base(0.0, dur, &[(0.0, 0.0, 0.0), (0.1, 0.5, 0.45), (0.25, -0.42 * fall, 0.6), (0.7, -0.62 * fall, 1.0), (0.9, -0.8 * fall, 0.7), (1.0, -fall, 0.0)]));
    }
}

pub struct BarkS;
impl Species for BarkS {
    const GAIN: f32 = 4.2;
    const LONGEST: f32 = 1.9;
    const SIZE_ST: f32 = 0.0;
    fn build(r: &mut Rng, c: &CallIn, call: &mut Call) {
        bark(r, c, call)
    }
}

pub struct WhineS;
impl Species for WhineS {
    const GAIN: f32 = 2.3;
    const LONGEST: f32 = 2.2;
    const SIZE_ST: f32 = -7.0;
    fn build(r: &mut Rng, c: &CallIn, call: &mut Call) {
        whine(r, c, call)
    }
}

fn dog_presets() -> Vec<(&'static str, super::call::CallParams)> {
    let d = super::call::CallParams::default();
    vec![
        ("Farm dog", d),
        ("Gruff", super::call::CallParams { roughness: 0.85, brightness: 0.35, pitch: -2.0, ..d }),
        ("Yappy", super::call::CallParams { pitch: 3.0, brightness: 0.7, roughness: 0.3, ..d }),
        ("Indoors", super::call::CallParams { room: 0.45, ..d }),
        ("Far off", super::call::CallParams { room: 0.7, brightness: 0.35, ..d }),
    ]
}

shot!(
    DogBark,
    AnimalShot<BarkS>,
    "dog_bark",
    "animals",
    call_inputs!("0 a small dog (high, noisy yaps, singly) .. 0.5 a collie .. 1 a big dog (deep, in runs of two or three)", "excitement", "0 one bark .. 1 an excited run of five or six, higher and quicker"),
    dog_presets(),
    "A dog barking, transcribed from CC0 recordings: barks of 0.2 s with an arched pitch, rough and breathy, in bouts whose length and \
     spacing follow the dog's size (small dogs yap singly, big dogs woof in runs) and excitement."
);

shot!(
    DogWhine,
    AnimalShot<WhineS>,
    "dog_whine",
    "animals",
    call_inputs!("0 a small dog or puppy (higher) .. 1 a big dog", "mood", "0..0.3 a few short whimpers .. 1 a long pleading whine, falling and swelling"),
    dog_presets(),
    "A dog whining, transcribed: a nearly pure tone falling 6..10 semitones and swelling with a slow wobble, or a few short whimpering \
     swoops."
);

// ---------------------------------------------------------------------------------------------
// Continuous voices: pant, growl, purr
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A continuous animal voice (breathing, growling, purring).
    BreathParams / BreathParamId {
        pitch: "voice/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        brightness: "voice/brightness" = 0.5, UNIT;
        rate: "voice/rate" = 1.0, crate::params::exp(0.5, 2.0);
        room: "space/room" = 0.1, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

fn breath_presets() -> Vec<(&'static str, BreathParams)> {
    let d = BreathParams::default();
    vec![("Close", d), ("Big dog", BreathParams { pitch: -4.0, rate: 0.8, brightness: 0.4, ..d }), ("Small dog", BreathParams { pitch: 4.0, rate: 1.3, brightness: 0.6, ..d }), ("Indoors", BreathParams { room: 0.45, ..d })]
}

/// A breath cycle: alternating phases, each with its own length.
struct Cycle {
    t: f32,
    len: f32,
    phase: u32,
}

impl Cycle {
    fn advance(&mut self, dt: f32) -> bool {
        self.t += dt;
        if self.t >= self.len {
            self.t -= self.len;
            self.phase = self.phase.wrapping_add(1);
            true
        } else {
            false
        }
    }

    fn u(&self) -> f32 {
        (self.t / self.len).min(1.0)
    }
}

struct Voice {
    throat: Throat,
    rng: Rng,
    cycle: Cycle,
    level: OnePole,
    space: Ambience,
    sr: f32,
}

impl Voice {
    fn new(sr: f32, salt: u32) -> Self {
        let seed = instance_seed(salt);
        Voice { throat: Throat::new(seed, false), rng: Rng::new(mix_seed(seed ^ 9)), cycle: Cycle { t: 0.0, len: 0.2, phase: 0 }, level: OnePole::default(), space: Ambience::new(sr), sr }
    }
}

/// `dog_pant`: a dog panting.
pub struct DogPant {
    v: Voice,
}

impl Generator for DogPant {
    type P = BreathParams;
    const NAME: &'static str = "dog_pant";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A dog panting, measured on recordings: out- and in-breaths alternating, 4.5 strokes a second when calm and heavy up to \
        10 when hot or after a run; the out-breath ramps up and cuts off, the in-breath decays. `effort` 0 is silent.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "effort", default: 0.5, doc: "0 silent .. 0.3 calm, slow pants .. 1 fast and loud after a run" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small dog (quick, high) .. 1 a big dog (slow, deep)" },
        InputSpec { name: "distance", default: 0.0, doc: "0 at your side .. 1 across the yard" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, BreathParams)> {
        breath_presets()
    }

    fn new(sr: f32) -> Self {
        DogPant { v: Voice::new(sr, 0xDA47) }
    }

    fn block(&mut self, x: &[f32], p: &BreathParams, out: &mut [f32]) {
        let (effort, size, distance) = (x[0], x[1], x[2]);
        let v = &mut self.v;
        let sr = v.sr;
        let dt = 1.0 / sr;
        let e = effort.clamp(0.0, 1.0);
        let strokes = lerp(4.5, 10.0, e) * by_size(size, 1.25, 1.0, 0.8) * p.rate;
        let out_breath = v.cycle.phase % 2 == 0;
        let u = v.cycle.u();
        // Fast panting is brighter (the mouth wide open, the tongue out).
        let shift = by_size(size, 0.95, 0.75, 0.62) * semis(p.pitch * 0.5) * (0.85 + 0.6 * e) * if out_breath { 1.0 } else { 1.12 };
        let shape = Shape { vowel: if out_breath { 0.3 } else { 0.9 }, shift, q: 0.6, tilt_hz: 2000.0, ..Shape::default() };
        v.throat.set(&shape, sr);
        let on = (e * 5.0).min(1.0);
        let lc = hz_coef(8.0, sr);
        let br = ((p.brightness - 0.5) * 1.5).exp2();
        for o in out.iter_mut() {
            if v.cycle.advance(dt) {
                v.cycle.len = (1.0 / strokes) * v.rng.range(0.85, 1.15);
            }
            let u = v.cycle.u();
            let env = if v.cycle.phase % 2 == 0 {
                // Out: ramps up, then cuts off within 15..35 ms.
                if u < 0.85 { (u / 0.85).powf(1.5) } else { (1.0 - u) / 0.15 }
            } else {
                // In: starts at once, decays.
                (u / 0.06).min(1.0) * (1.0 - u).powf(1.5) * 0.7
            };
            let lv = v.level.lp(on, lc);
            *o = v.throat.tick(250.0 * by_size(size, 1.5, 1.0, 0.7), env * 0.04, env * br, sr) * lv * 0.65 * (0.5 + 0.5 * e) * p.gain;
        }
        let _ = u;
        v.space.process(out, distance, p.room);
    }
}

/// `dog_growl`: a dog growling.
pub struct DogGrowl {
    v: Voice,
    inhale: bool,
}

impl Generator for DogGrowl {
    type P = BreathParams;
    const NAME: &'static str = "dog_growl";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A dog growling, measured on recordings: a soft growl is a rattle of pulses at about 19 a second, no pitch, formants at \
        200 and 500 Hz, held through each out-breath with short in-breaths; angrier, it gains a voice under the rattle, brighter and \
        louder (a snarl). `anger` 0 is silent.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "anger", default: 0.4, doc: "0 silent .. 0.3 a low warning rumble .. 1 a snarl" },
        InputSpec { name: "size", default: 0.6, doc: "0 a small dog .. 1 a big dog: deeper, slower rattle" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right in front of you .. 1 across the yard" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, BreathParams)> {
        breath_presets()
    }

    fn new(sr: f32) -> Self {
        let mut v = Voice::new(sr, 0x6A01);
        v.cycle.len = 2.0;
        DogGrowl { v, inhale: false }
    }

    fn block(&mut self, x: &[f32], p: &BreathParams, out: &mut [f32]) {
        let (anger, size, distance) = (x[0], x[1], x[2]);
        let v = &mut self.v;
        let sr = v.sr;
        let dt = 1.0 / sr;
        let a = anger.clamp(0.0, 1.0);
        let big = by_size(size, 1.4, 1.0, 0.75);
        // The rattle's rate; angrier, a voiced growl rises under it.
        let rattle = 19.0 * big * (1.0 + 0.4 * a) * p.rate;
        let voiced_hz = (70.0 + 60.0 * a) * big * semis(p.pitch);
        let snarl = ((a - 0.5) / 0.5).clamp(0.0, 1.0);
        let f0 = rattle + (voiced_hz - rattle) * snarl;
        let sub_n = (f0 / rattle).round().max(1.0) as u32;
        let shape = Shape {
            vowel: 4.0 - a,
            shift: 0.65 * big * (1.0 + 0.35 * a) * semis(p.pitch * 0.5),
            q: 0.8,
            sub: 0.85 * snarl,
            sub_n,
            jitter: 0.08,
            shimmer: 0.3,
            tilt_hz: 300.0 * ((p.brightness - 0.5) * 2.0).exp2() * (1.0 + 2.0 * a),
            wave: Waveform::Saw,
        };
        v.throat.set(&shape, sr);
        let on = (a * 5.0).min(1.0);
        let lc = hz_coef(6.0, sr);
        for o in out.iter_mut() {
            if v.cycle.advance(dt) {
                self.inhale = !self.inhale;
                v.cycle.len = if self.inhale { v.rng.range(0.25, 0.4) } else { v.rng.range(1.5, 3.0) * (1.0 - 0.3 * a) };
            }
            let u = v.cycle.u();
            let (vo, br) = if self.inhale {
                let e = (core::f32::consts::PI * u).sin();
                (0.15 * e, 0.25 * e)
            } else {
                let e = (u / 0.05).min(1.0) * ((1.0 - u) / 0.08).min(1.0);
                (e, e * (0.08 + 0.3 * a))
            };
            let lv = v.level.lp(on * (0.5 + 0.5 * a), lc);
            *o = v.throat.tick(f0, vo, br, sr) * lv * 1.4 * p.gain;
        }
        v.space.process(out, distance, p.room);
    }
}

/// `cat_purr`: a cat purring.
pub struct CatPurr {
    v: Voice,
}

impl Generator for CatPurr {
    type P = BreathParams;
    const NAME: &'static str = "cat_purr";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A cat purring, measured on recordings: pulses at 25..27 a second, in alternating breaths (a louder one of 0.4..0.8 s, a \
        softer one of 0.3..0.5 s) split by short dips. `contentment` 0 is silent.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "contentment", default: 0.7, doc: "0 silent .. 1 a loud, contented purr" },
        InputSpec { name: "size", default: 0.5, doc: "0 a kitten .. 1 a big tom: slower, deeper" },
        InputSpec { name: "distance", default: 0.0, doc: "0 on your lap .. 1 across the room" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.4;

    fn presets() -> Vec<(&'static str, BreathParams)> {
        let d = BreathParams::default();
        vec![("On your lap", d), ("Kitten", BreathParams { pitch: 3.0, rate: 1.1, ..d }), ("Big cat", BreathParams { pitch: -3.0, rate: 0.85, brightness: 0.4, ..d })]
    }

    fn new(sr: f32) -> Self {
        let mut v = Voice::new(sr, 0xC47);
        v.cycle.len = 0.6;
        CatPurr { v }
    }

    fn block(&mut self, x: &[f32], p: &BreathParams, out: &mut [f32]) {
        let (content, size, distance) = (x[0], x[1], x[2]);
        let v = &mut self.v;
        let sr = v.sr;
        let dt = 1.0 / sr;
        let c = content.clamp(0.0, 1.0);
        let f0 = 26.0 * by_size(size, 1.12, 1.0, 0.9) * p.rate;
        // Phases: 0 loud breath, 1 dip, 2 soft breath, 3 dip.
        let ph = v.cycle.phase % 4;
        let shape = Shape {
            vowel: if ph == 0 { 3.5 } else { 4.0 },
            shift: 0.7 * by_size(size, 1.25, 1.0, 0.85) * semis(p.pitch * 0.5),
            q: 0.7,
            jitter: 0.03,
            shimmer: 0.15,
            tilt_hz: 1300.0 * ((p.brightness - 0.5) * 2.0).exp2(),
            ..Shape::default()
        };
        v.throat.set(&shape, sr);
        let lc = hz_coef(5.0, sr);
        for o in out.iter_mut() {
            if v.cycle.advance(dt) {
                let r = &mut v.rng;
                v.cycle.len = match v.cycle.phase % 4 {
                    0 => r.range(0.4, 0.8),
                    2 => r.range(0.3, 0.5),
                    _ => r.range(0.05, 0.1),
                };
            }
            let u = v.cycle.u();
            let e = match v.cycle.phase % 4 {
                0 => 1.0,
                2 => 0.45,
                1 => 1.0 - 0.75 * (core::f32::consts::PI * u).sin(),
                _ => 0.45 - 0.2 * (core::f32::consts::PI * u).sin(),
            };
            let lv = v.level.lp((c * 4.0).min(1.0) * (0.5 + 0.5 * c), lc);
            *o = v.throat.tick(f0, e, 0.06 * e, sr) * lv * 0.9 * p.gain;
        }
        v.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// Cat events
// ---------------------------------------------------------------------------------------------

/// A meow: short mew (`mood` 0) .. long demanding meow (1), blended.
pub fn meow(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let m = c.mood.clamp(0.0, 1.0);
    let s = c.size;
    let f0 = by_size(s, 1250.0, 640.0, 470.0) * c.pitch;
    const U: [f32; 6] = [0.0, 0.1, 0.3, 0.55, 0.8, 1.0];
    const SHORT: [(f32, f32); 6] = [(-3.0, 0.0), (1.0, 0.9), (0.5, 1.0), (-1.0, 0.8), (-3.0, 0.5), (-7.0, 0.0)];
    const LONG: [(f32, f32); 6] = [(-1.0, 0.05), (2.0, 0.6), (3.5, 0.86), (3.0, 0.78), (1.0, 0.3), (-2.5, 0.0)];
    let mut keys = [(0.0, 0.0, 0.0); 6];
    let rise = r.range(0.6, 1.2);
    for k in 0..6 {
        keys[k] = (U[k], lerp(SHORT[k].0, LONG[k].0 * rise, m), lerp(SHORT[k].1, LONG[k].1, m));
    }
    let dur = lerp(0.5, 1.15, m) * r.range(0.85, 1.15) * c.length;
    let mut w = Syl::new(0.0, dur, f0, &keys);
    w.vowel = [2.0, 0.0, 0.0];
    w.close = 0.65;
    w.shift = by_size(s, 1.45, 1.1, 0.95);
    w.tilt_hz = tilt(9000.0, c);
    w.bright = by_size(s, 1.0, 1.5, 1.0);
    w.breath = 0.08;
    w.vib_hz = r.range(5.0, 7.0);
    w.vib_st = 0.4;
    w.jitter = 0.01;
    w.sub = rough(0.05, c);
    w.smooth_hz = 30.0;
    call.push(w);
}

/// A hiss, with a spit first when angry.
pub fn hiss(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let mut at = 0.0;
    let dark = (1.0 - c.brightness) * 0.8;
    if c.mood > 0.5 {
        let mut s = Syl::new(0.0, r.range(0.05, 0.08), 300.0, &[(0.0, 0.0, 0.0), (0.1, 0.0, 1.0), (1.0, 0.0, 0.0)]);
        s.voiced = 0.0;
        s.breath = 0.3 + dark;
        s.hiss = 1.6;
        s.vowel = [1.0; 3];
        s.shift = 2.0;
        s.smooth_hz = 300.0;
        call.push(s);
        at = s.end() + r.range(0.05, 0.12);
    }
    let dur = lerp(0.4, 1.3, c.mood) * r.range(0.85, 1.15) * c.length;
    let mut h = Syl::new(at, dur, 300.0, &[(0.0, 0.0, 0.0), (0.3, 0.0, 1.0), (0.75, 0.0, 0.9), (1.0, 0.0, 0.0)]);
    h.voiced = 0.0;
    h.breath = 0.15 + dark;
    h.hiss = 1.0;
    h.vowel = [1.0; 3];
    h.shift = 2.0 * by_size(c.size, 1.2, 1.0, 0.85);
    h.smooth_hz = 20.0;
    call.push(h);
}

pub struct MeowS;
impl Species for MeowS {
    const GAIN: f32 = 1.2;
    const LONGEST: f32 = 1.4;
    const SIZE_ST: f32 = 0.0;
    fn build(r: &mut Rng, c: &CallIn, call: &mut Call) {
        meow(r, c, call)
    }
}

pub struct HissS;
impl Species for HissS {
    const GAIN: f32 = 0.17;
    const LONGEST: f32 = 0.08 + 0.12 + 1.5;
    const SIZE_ST: f32 = 0.0;
    fn build(r: &mut Rng, c: &CallIn, call: &mut Call) {
        hiss(r, c, call)
    }
}

fn cat_presets() -> Vec<(&'static str, super::call::CallParams)> {
    let d = super::call::CallParams::default();
    vec![
        ("House cat", d),
        ("Kitten", super::call::CallParams { pitch: 5.0, brightness: 0.6, length: 0.7, ..d }),
        ("Old tom", super::call::CallParams { pitch: -3.0, roughness: 0.8, brightness: 0.4, length: 1.3, ..d }),
        ("Indoors", super::call::CallParams { room: 0.4, ..d }),
    ]
}

shot!(
    CatMeow,
    AnimalShot<MeowS>,
    "cat_meow",
    "animals",
    call_inputs!("0 a kitten (high mew) .. 0.5 a cat .. 1 a big tom (lower)", "mood", "0 a short polite mew .. 1 a long demanding meow"),
    cat_presets(),
    "A cat meowing, transcribed: the formants sweep as the mouth opens and closes (\"i-a-ow\"), the pitch rises and falls with a 6 Hz \
     vibrato; short and falling when polite, long and rising when demanding."
);

shot!(
    CatHiss,
    AnimalShot<HissS>,
    "cat_hiss",
    "animals",
    call_inputs!("0 a kitten .. 1 a big cat", "anger", "0 a short warning hiss .. 1 a spit and a long hiss"),
    cat_presets(),
    "A cat hissing: air through bared teeth, centred near 6 kHz, a slow swell; angry, a spit first."
);
