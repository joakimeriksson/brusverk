//! Farm animals: `rooster`, `cow_moo`, `sheep_bleat`, `goat_bleat`, `pig_grunt`, `duck_quack`,
//! and the continuous `chicken_flock` and `herd`.
//!
//! **Transcribed from CC0 recordings** (`target/refs/cozy/{chicken,rooster,cow,sheep,goat,pig,
//! duck}`, measured with `tools/cozy/callstats.py` and `vibrato.py`):
//!
//! * Hens cluck in runs of 3..6 (80..115 ms each, about 5 a second, f0 near 400 Hz with the
//!   second harmonic 8 dB above the first: a formant at 760..930 Hz), and a run may end in a
//!   "BAGAWK": 0.5..0.85 s, rising 10.7 semitones (520 -> 880 Hz) in its first fifth, held with a
//!   4 Hz wobble of ±50..90 cents, nearly pure, cut off within 15..40 ms. Runs come every 1.5..2.5 s.
//! * A rooster's crow (1.9 s, around 700 Hz): "cock" (0.15 s, rising), a gap of 0.14 s, "a-doo"
//!   (two quick wiggles), "dle-doooo" held ~0.95 s whose second half turns rough and chaotic
//!   (subharmonics, a noisy band at 1..2.5 kHz), and a clean falling "ooo" at about 600 Hz;
//!   vibrato 4..7 Hz ±85..100 cents; formants near 660 and 1490 Hz.
//! * A moo (2.1 s): f0 glides 110 -> 178 Hz in 0.25 s and holds (vibrato ±75 cents at 8 Hz,
//!   tremolo ±1.8 dB at 7 Hz), the mouth opening "mm-ooo" (centroid 400 -> 750 Hz), the end
//!   falling. A bawl starts breathy and low, then jumps 11 semitones up and stops abruptly.
//! * Sheep: a steady bleat (1.5..1.7 s at 355 Hz, ending 2 semitones lower), vibrato 5.7 Hz ±60
//!   cents, shallow tremolo (±1.5..2.4 dB at 8 Hz), bright and nasal (formants 1.4, 2.3, 4.4 kHz).
//!   Lambs: vibrato ±180 cents at 6 Hz, tremolo ±3 dB.
//! * Goats: a fast, deep tremolo (kid: 9.5..10 Hz, ±8 dB, with pitch jumps on each pulse, f0
//!   ~600 Hz, very bright; adult: 170 -> 213 -> 160 Hz, 10..13 Hz, ±4..6 dB, rough).
//! * Pigs: grunts of 0.17..0.28 s, creaky pulses at 50..62 Hz, nasal and dark (peaks 185,
//!   650 and 1050 Hz), about 2 a second in a bout; a squeal is 1..2.5 s at 590..700 Hz with
//!   strong formants at 1.9 and 3.1 kHz, rough.
//! * Ducks: quacks of 65..80 ms at 310..340 Hz, one nasal formant at 1.45..1.7 kHz 13..18 dB above
//!   the fundamental, about 4.5 a second, the first 7 dB louder than the rest.

use super::call::{call_inputs, rough, tilt, AnimalShot, Builder, Call, CallIn, Herd, Species, Syl};
use super::pets::by_size;
use super::{instance_seed, semis, shot};
use crate::blocks::BLOCK;
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::params::{int, lin, GAIN, UNIT};

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// ---------------------------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------------------------

/// A run of clucks, maybe ending in a BAGAWK (more likely with `mood`).
pub fn cluck_run(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let f0 = 400.0 * c.pitch;
    let n = 3 + (r.next_u32() % 4) as usize;
    let mut at = 0.0;
    for _ in 0..n {
        let dur = r.range(0.08, 0.115);
        let mut k = Syl::new(at, dur, f0 * semis(r.range(-1.0, 1.0)), &[(0.0, 0.5, 0.0), (0.2, 0.0, 1.0), (0.5, -0.5, 0.6), (1.0, -1.5, 0.0)]);
        k.vowel = [0.0, 0.3, 0.3];
        k.close = 0.75;
        k.shift = 1.2;
        k.tilt_hz = tilt(4500.0, c);
        k.breath = 0.12;
        k.bright = 1.5;
        k.sub = rough(0.08, c);
        k.jitter = 0.02;
        k.gain = r.range(0.5, 0.9);
        k.smooth_hz = 80.0;
        call.push(k);
        at += r.range(0.12, 0.3) * (1.0 - 0.3 * c.mood);
    }
    if r.next_f32() < 0.25 + 0.7 * c.mood {
        let dur = r.range(0.5, 0.85) * c.length;
        let mut b = Syl::new(at + 0.15, dur, 880.0 * c.pitch * semis(r.range(-0.8, 0.8)), &[(0.0, -10.7, 0.0), (0.05, -8.0, 0.7), (0.2, 0.0, 1.0), (0.85, 0.2, 0.95), (0.97, -0.5, 0.8), (1.0, -2.0, 0.0)]);
        b.vowel = [0.0, 0.5, 0.5];
        b.shift = 1.5;
        b.tilt_hz = tilt(1600.0, c);
        b.breath = 0.05;
        b.vib_hz = 4.0;
        b.vib_st = 0.7;
        b.smooth_hz = 60.0;
        call.push(b);
    }
}

/// A rooster's crow.
pub fn crow(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let f0 = 700.0 * c.pitch;
    let l = c.length * lerp(0.75, 1.25, c.mood);
    let set = |s: &mut Syl, vowel: f32| {
        s.vowel = [vowel; 3];
        s.shift = 0.85;
        s.tilt_hz = tilt(5000.0, c);
        s.bright = 0.6;
        s.vib_hz = 5.5;
        s.vib_st = 0.9;
        s.breath = 0.1;
        s.smooth_hz = 45.0;
    };
    // "cock"
    let mut a = Syl::new(0.0, 0.15, f0, &[(0.0, -2.0, 0.3), (0.4, 0.6, 1.0), (0.8, 1.0, 0.8), (1.0, 1.2, 0.0)]);
    set(&mut a, 0.8);
    a.vib_st = 0.2;
    call.push(a);
    // "a-doo": two quick wiggles
    let mut b = Syl::new(0.29, 0.15, f0, &[(0.0, 1.0, 0.7), (0.33, -1.2, 0.6), (0.66, 1.0, 0.7), (1.0, 0.8, 0.65)]);
    set(&mut b, 1.0);
    b.smooth_hz = 90.0;
    call.push(b);
    // "dle-doooo": clean, then rough and chaotic
    let held = 0.95 * l * r.range(0.9, 1.1);
    let mut d1 = Syl::new(0.44, held * 0.45, f0, &[(0.0, 0.8, 0.65), (1.0, 0.6, 0.6)]);
    set(&mut d1, 1.0);
    call.push(d1);
    let mut d2 = Syl::new(d1.end(), held * 0.55, f0, &[(0.0, 0.6, 0.6), (0.5, 0.3, 0.6), (1.0, -0.4, 0.55)]);
    set(&mut d2, 1.0);
    d2.sub = rough(0.55, c);
    d2.sub_n = 2 + (r.next_u32() % 2);
    d2.jitter = 0.06 * c.roughness * 2.0;
    d2.shimmer = 0.35;
    d2.breath = 0.35;
    d2.hiss = 0.05;
    call.push(d2);
    // final clean "ooo", falling
    let mut e = Syl::new(d2.end(), 0.33 * l, f0, &[(0.0, -0.5, 0.55), (0.7, -2.5, 0.45), (1.0, -5.0, 0.0)]);
    set(&mut e, 3.2);
    call.push(e);
}

/// A moo (`mood` < 0.7) or a bawl.
pub fn moo(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let f0 = 178.0 * c.pitch;
    let set = |s: &mut Syl| {
        s.vowel = [4.0, 3.0, 3.0];
        s.shift = 1.0 * by_size(c.size, 1.4, 1.0, 0.9);
        s.tilt_hz = tilt(2600.0, c);
        s.vib_hz = 8.0;
        s.vib_st = 0.5;
        s.trem_hz = 7.0;
        s.trem = 0.3;
        s.breath = 0.12;
        s.jitter = 0.01;
        s.sub = rough(0.05, c);
        s.smooth_hz = 12.0;
    };
    if c.mood < 0.7 {
        let dur = lerp(0.9, 2.3, c.mood / 0.7) * c.length * r.range(0.9, 1.1);
        let mut m = Syl::new(0.0, dur, f0, &[(0.0, -8.0, 0.1), (0.12, -0.3, 0.75), (0.3, 0.0, 1.0), (0.85, -1.0, 0.85), (0.95, -2.0, 0.5), (1.0, -4.0, 0.0)]);
        set(&mut m);
        // A short soft moo stays closed: "mmm".
        m.vowel[1] = lerp(4.0, 3.0, c.mood / 0.7);
        call.push(m);
    } else {
        let low = r.range(0.5, 0.7) * c.length;
        let mut a = Syl::new(0.0, low, f0 * 0.6, &[(0.0, -2.0, 0.1), (0.3, 0.0, 0.5), (1.0, 1.0, 0.6)]);
        set(&mut a);
        a.breath = 0.45;
        a.sub = rough(0.4, c);
        a.jitter = 0.05;
        a.smooth_hz = 20.0;
        call.push(a);
        let mut b = Syl::new(low, r.range(1.0, 1.3) * c.length, f0 * 0.6 * semis(11.0), &[(0.0, -1.0, 0.6), (0.15, 0.0, 0.9), (0.85, 0.2, 1.0), (1.0, -1.0, 0.0)]);
        set(&mut b);
        b.vowel = [0.5; 3];
        b.smooth_hz = 40.0;
        call.push(b);
    }
}

/// Sheep (`goat` false) or goat bleats; `mood` adds bleats to a bout and urgency.
pub fn bleat(r: &mut Rng, c: &CallIn, call: &mut Call, goat: bool) {
    let s = c.size;
    let n = 1 + (c.mood * 2.99 * r.range(0.7, 1.0)) as usize;
    let mut at = 0.0;
    for i in 0..n {
        let mut b = if goat {
            // Kid (size 0) .. adult goat (1).
            let f0 = by_size(s, 600.0, 330.0, 175.0) * c.pitch;
            let dur = by_size(s, 0.6, 0.75, 0.9) * r.range(0.85, 1.15) * c.length;
            let mut b = Syl::new(at, dur, f0, &[(0.0, -0.5, 0.0), (0.15, 1.7, 0.9), (0.5, 2.2, 1.0), (0.8, 1.8, 0.8), (1.0, -0.3, 0.0)]);
            b.trem_hz = by_size(s, 9.8, 11.0, 12.5) * r.range(0.92, 1.08);
            b.trem = by_size(s, 0.85, 0.75, 0.6);
            b.vib_hz = b.trem_hz;
            b.vib_st = by_size(s, 1.5, 0.8, 0.3);
            // Formants high above the fundamental: the vowel "a" scaled up (F1..F3 near 1.6, 2.4
            // and 5.4 kHz for a kid, near 760 Hz for an adult's lower voice).
            b.vowel = [0.0; 3];
            b.shift = by_size(s, 2.2, 1.6, 1.05);
            b.tilt_hz = tilt(by_size(s, 9000.0, 6000.0, 3000.0), c);
            b.sub = rough(by_size(s, 0.1, 0.25, 0.4), c);
            // Measured harmonics: a kid's are flat (+3..+6 dB up to h12), an adult's peak at h4.
            const KID: [f32; 12] = [0.0, 3.0, 4.0, 5.0, 5.0, 6.0, 5.0, 5.0, 4.0, 4.0, 3.0, 3.0];
            const ADULT: [f32; 12] = [0.0, 0.0, 3.0, 6.0, 2.0, 0.0, 0.0, -2.0, -2.0, -3.0, -4.0, -5.0];
            let k = (s * 1.4).min(1.0);
            for (h, (a, b2)) in b.harm_db.iter_mut().zip(KID.iter().zip(&ADULT)) {
                *h = a + (b2 - a) * k;
            }
            b.harm = by_size(s, 0.03, 0.04, 0.05);
            b.bright = by_size(s, 1.0, 2.5, 5.0);
            b.bright_hz = by_size(s, 2500.0, 2100.0, 1800.0);
            b.thin = by_size(s, 0.9, 0.8, 0.6);
            b.hiss = by_size(s, 0.1, 0.1, 0.15);
            b.nasal = 0.8;
            b.nasal_hz = 760.0 * b.shift;
            b
        } else {
            // Lamb (size 0) .. ewe .. ram (1).
            let f0 = by_size(s, 345.0, 355.0, 290.0) * c.pitch;
            let dur = by_size(s, 1.0, 1.6, 1.4) * r.range(0.85, 1.15) * c.length;
            let mut b = Syl::new(at, dur, f0, &[(0.0, -0.5, 0.0), (0.15, 0.0, 0.8), (0.5, 0.1, 1.0), (0.8, -0.6, 0.85), (1.0, by_size(s, -3.5, -2.0, -2.0), 0.0)]);
            b.vib_hz = 5.7 * r.range(0.95, 1.05);
            b.vib_st = by_size(s, 1.8, 0.6, 0.3) * (1.0 + 0.5 * c.mood);
            b.trem_hz = 8.0;
            b.trem = by_size(s, 0.5, 0.35, 0.25);
            // Measured formants 1.4, 2.3 and 4.4 kHz: the vowel "a" scaled up about 1.9 times.
            b.vowel = [0.0, 0.0, 0.3];
            b.shift = by_size(s, 1.95, 1.9, 1.4);
            b.tilt_hz = tilt(by_size(s, 8000.0, 9000.0, 4000.0), c);
            b.nasal = 1.2;
            b.nasal_hz = 1400.0 * b.shift / 1.3;
            // Measured harmonics (dB re h1): ewe +1, +10, +15, +11, +10, +15, +5 for h2..h8; a
            // lamb's -1, +8, +9, +4, +9, +11, +11; a ram's darker.
            const LAMB: [f32; 12] = [0.0, -1.0, 8.0, 9.0, 4.0, 9.0, 11.0, 11.0, 8.0, 6.0, 4.0, 2.0];
            const EWE: [f32; 12] = [0.0, 1.0, 10.0, 15.0, 11.0, 10.0, 15.0, 5.0, 6.0, 4.0, 2.0, 0.0];
            const RAM: [f32; 12] = [0.0, 2.0, 6.0, 8.0, 4.0, 2.0, 0.0, -4.0, -6.0, -8.0, -10.0, -12.0];
            for k in 0..12 {
                b.harm_db[k] = if s < 0.5 { LAMB[k] + (EWE[k] - LAMB[k]) * s * 2.0 } else { EWE[k] + (RAM[k] - EWE[k]) * (s * 2.0 - 1.0) };
            }
            b.harm = 0.05;
            b.bright = 3.0;
            b.bright_hz = 3000.0;
            b.thin = 0.6;
            b.hiss = 0.4;
            b.sub = rough(by_size(s, 0.05, 0.1, 0.25), c);
            b
        };
        b.breath = 0.08;
        b.jitter = 0.015;
        b.smooth_hz = 25.0;
        b.f0 *= semis(0.6 * c.mood + if i > 0 { r.range(-0.5, 0.5) } else { 0.0 });
        call.push(b);
        at = b.end() + r.range(0.15, 0.4);
    }
}

/// Grunts (a bout whose length follows `mood`), or a squeal when `mood` is high.
pub fn grunt(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let s = c.size;
    if c.mood > 0.8 {
        let dur = r.range(1.3, 2.0) * c.length;
        let mut q = Syl::new(0.0, dur, by_size(s, 900.0, 650.0, 520.0) * c.pitch, &[(0.0, -2.0, 0.0), (0.15, 0.0, 0.9), (0.6, 0.3, 1.0), (0.9, 0.0, 0.85), (1.0, -1.0, 0.0)]);
        q.vowel = [0.0, 1.0, 1.0];
        q.shift = 1.15;
        q.tilt_hz = tilt(7000.0, c);
        q.nasal = 1.5;
        q.nasal_hz = 3100.0;
        q.bright = 1.5;
        q.gain = 0.35;
        q.sub = rough(0.35, c);
        q.jitter = 0.04;
        q.shimmer = 0.25;
        q.breath = 0.35;
        q.hiss = 0.04;
        q.smooth_hz = 15.0;
        call.push(q);
        return;
    }
    let n = 1 + (c.mood * 5.0 * r.range(0.6, 1.2)).round() as usize;
    let mut at = 0.0;
    for _ in 0..n.min(7) {
        let dur = r.range(0.17, 0.28) * c.length.sqrt();
        let mut g = Syl::new(at, dur, by_size(s, 85.0, 56.0, 46.0) * c.pitch * semis(r.range(-1.5, 1.5) + 3.0 * c.mood), &[(0.0, -1.0, 0.0), (0.5, 0.5, 1.0), (0.8, 0.0, 0.9), (1.0, -1.5, 0.0)]);
        g.vowel = [4.0, 3.5, 4.0];
        g.shift = 0.55 * by_size(s, 1.3, 1.0, 0.9);
        g.tilt_hz = tilt(900.0, c);
        g.nasal = 0.6;
        g.nasal_hz = 1050.0 * by_size(s, 1.2, 1.0, 0.9);
        g.sub = rough(0.3, c);
        g.jitter = 0.08;
        g.shimmer = 0.3;
        g.breath = 0.15;
        g.smooth_hz = 30.0;
        g.gain = r.range(0.7, 1.0);
        call.push(g);
        at += r.range(0.43, 0.63) * (1.0 - 0.4 * c.mood);
    }
}

/// A run of quacks (`mood` sets how many: a "laugh").
pub fn quack(r: &mut Rng, c: &CallIn, call: &mut Call) {
    let s = c.size;
    let n = 1 + (c.mood * 6.0 * r.range(0.85, 1.2)).round() as usize;
    let f0 = by_size(s, 520.0, 325.0, 270.0) * c.pitch;
    let gains = [1.0, 0.56, 0.3, 0.2, 0.19, 0.19, 0.17, 0.16];
    let mut at = 0.0;
    for i in 0..n.min(8) {
        let dur = r.range(0.065, 0.08) * if i == 0 { 1.3 } else { 1.0 } * c.length.sqrt();
        let mut q = Syl::new(at, dur, f0 * semis(if i == 0 { 1.5 } else { r.range(-0.5, 0.5) }), &[(0.0, 0.5, 0.0), (0.25, 0.0, 1.0), (0.6, -0.3, 0.8), (1.0, -1.0, 0.0)]);
        q.vowel = [0.0, 0.0, 1.0];
        q.shift = 1.5 * by_size(s, 1.3, 1.0, 0.9);
        q.tilt_hz = tilt(2500.0, c);
        q.nasal = 3.0;
        q.nasal_hz = 1550.0 * by_size(s, 1.3, 1.0, 0.9);
        q.bright = 0.6;
        q.sub = rough(0.2, c);
        q.jitter = 0.03;
        q.breath = 0.1;
        q.smooth_hz = 90.0;
        q.gain = if n == 1 { 1.0 } else { gains[i] * r.range(0.9, 1.1) };
        call.push(q);
        at += r.range(0.205, 0.235);
    }
}

fn sheep(r: &mut Rng, c: &CallIn, call: &mut Call) {
    bleat(r, c, call, false)
}

fn goat(r: &mut Rng, c: &CallIn, call: &mut Call) {
    bleat(r, c, call, true)
}

macro_rules! species {
    ($ty:ident, $gain:expr, $longest:expr, $size_st:expr, $build:expr) => {
        pub struct $ty;
        impl Species for $ty {
            const GAIN: f32 = $gain;
            const LONGEST: f32 = $longest;
            const SIZE_ST: f32 = $size_st;
            fn build(r: &mut Rng, c: &CallIn, call: &mut Call) {
                ($build)(r, c, call)
            }
        }
    };
}

species!(RoosterS, 2.2, 2.6, -6.0, crow);
species!(MooS, 1.2, 2.8, -10.0, moo);
species!(SheepS, 0.2, 3.0 * 2.2, 0.0, sheep);
species!(GoatS, 0.9, 3.0 * 1.5, 0.0, goat);
species!(PigS, 1.0, 2.6, 0.0, grunt);
species!(DuckS, 0.7, 8.0 * 0.24, 0.0, quack);

fn farm_presets() -> Vec<(&'static str, super::call::CallParams)> {
    let d = super::call::CallParams::default();
    vec![
        ("Farmyard", d),
        ("In the barn", super::call::CallParams { room: 0.5, ..d }),
        ("Across the fields", super::call::CallParams { room: 0.7, brightness: 0.35, ..d }),
        ("Cartoonish", super::call::CallParams { pitch: 4.0, brightness: 0.7, length: 0.75, ..d }),
    ]
}

shot!(
    Rooster,
    AnimalShot<RoosterS>,
    "rooster",
    "animals",
    call_inputs!("0 a bantam (higher, shorter) .. 1 a big rooster", "mood", "0 a short crow .. 1 a long drawn-out one"),
    farm_presets(),
    "A rooster's crow, transcribed: \"cock\", a gap, \"a-doo\", a held \"dle-doooo\" that turns rough and chaotic, and a clean falling \
     \"ooo\", with a wide 5 Hz vibrato."
);

shot!(
    CowMoo,
    AnimalShot<MooS>,
    "cow_moo",
    "animals",
    call_inputs!("0 a calf (higher) .. 1 a bull (lower, bigger)", "mood", "0 a short closed \"mmm\" .. 0.6 a full moo .. above 0.7 a bawl (low and breathy, then up an octave)"),
    farm_presets(),
    "A cow mooing, transcribed: a glide up 8 semitones into a held note with vibrato and tremolo, the mouth opening from \"mm\" to \"ooo\", \
     a falling end; or a bawl that jumps up an octave."
);

shot!(
    SheepBleat,
    AnimalShot<SheepS>,
    "sheep_bleat",
    "animals",
    call_inputs!("0 a lamb (wide quavering vibrato) .. 0.5 a ewe .. 1 a ram (lower, rougher)", "mood", "0 one bleat .. 1 a bout of up to three, more urgent"),
    farm_presets(),
    "A sheep bleating, transcribed: a steady nasal \"baa\" with a 6 Hz vibrato and shallow tremolo, falling at the end; lambs quaver more."
);

shot!(
    GoatBleat,
    AnimalShot<GoatS>,
    "goat_bleat",
    "animals",
    call_inputs!("0 a kid (high, bright) .. 1 an adult goat (low, rough)", "mood", "0 one bleat .. 1 a bout of up to three"),
    farm_presets(),
    "A goat bleating, transcribed: the fast, deep tremolo of \"meh-eh-eh\" (10..13 Hz, ±4..8 dB), the pitch jumping with each pulse."
);

shot!(
    PigGrunt,
    AnimalShot<PigS>,
    "pig_grunt",
    "animals",
    call_inputs!("0 a piglet .. 1 a big sow or boar", "excitement", "0 one grunt .. 0.8 a run of oinks .. above 0.8 a squeal"),
    farm_presets(),
    "A pig grunting, transcribed: creaky nasal grunts (pulses at 50..60 Hz, formants 185, 650 and 1050 Hz) about two a second, or a \
     rough squeal."
);

shot!(
    DuckQuack,
    AnimalShot<DuckS>,
    "duck_quack",
    "animals",
    call_inputs!("0 a duckling .. 1 a big duck", "excitement", "0 one quack .. 1 a laughing run of six or seven, fading"),
    farm_presets(),
    "A duck quacking, transcribed: short nasal quacks (one strong formant near 1.5 kHz), about four a second in a run that starts loud \
     and fades."
);

// ---------------------------------------------------------------------------------------------
// Flocks and herds
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Several animals calling from their own places.
    HerdParams / HerdParamId {
        kind: "herd/kind" = 0.0, int(0, 4);
        count: "herd/count" = 5.0, int(1, 10);
        gap: "herd/gap_seconds" = 6.0, lin(1.0, 30.0);
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        size: "voice/size" = 0.5, UNIT;
        spread: "space/spread" = 0.6, UNIT;
        width: "space/width" = 0.8, UNIT;
        room: "space/room" = 0.2, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// The kinds of `herd`, in `herd/kind` order.
pub const HERD_KINDS: [&str; 5] = ["sheep", "goats", "cows", "ducks", "pigs"];
const HERD_BUILDERS: [Builder; 5] = [sheep, goat, moo, quack, grunt];
/// Level of each kind in a herd (the single-animal events' gains, a little below).
/// Sheep sit 10 dB under the bleat event's level: a calling ewe is loud, a field of them is not.
const HERD_LEVEL: [f32; 5] = [0.25, 1.4, 1.6, 1.2, 1.4];

#[allow(clippy::too_many_arguments)]
fn herd_render(herd: &mut Herd, reverb: &mut crate::blocks::Reverb, build: Builder, level: f32, x: &[f32], p: &HerdParams, width: f32, sr: f32, left: &mut [f32], right: &mut [f32]) {
    let (activity, mood, distance) = (x[0], x[1], x[2]);
    left.fill(0.0);
    right.fill(0.0);
    let count = p.count.round().max(1.0) as usize;
    // Each animal calls about every `gap` seconds at activity 0.5, from 4x as rarely to 3x as often.
    let gap = if activity > 0.01 { p.gap * (4.0f32).powf(1.0 - 2.0 * activity.min(1.0)).max(1.0 / 3.0) / count as f32 } else { f32::INFINITY };
    let c = CallIn { power: 0.4 + 0.6 * activity, size: p.size, mood, pitch: semis(p.pitch), brightness: 0.5, roughness: 0.5, length: 1.0, variation: 1.0 };
    herd.render(build, count, gap, &c, distance * 0.85, p.spread, width, sr, left, right);
    let rt = super::room_rt(p.room);
    let send = 0.4 * p.room * (0.6 + 0.6 * distance);
    for (l, r) in left.iter_mut().zip(right.iter_mut()) {
        if send > 0.0 {
            let (wet, side) = reverb.tick_stereo(0.5 * (*l + *r), rt, 0.55);
            *l += (wet + side * width) * send;
            *r += (wet - side * width) * send;
        }
        *l *= level * p.gain;
        *r *= level * p.gain;
    }
}

/// `herd`: a field of sheep, goats, cows, ducks or pigs.
pub struct HerdGen {
    sr: f32,
    herd: Herd,
    reverb: crate::blocks::Reverb,
}

impl Generator for HerdGen {
    type P = HerdParams;
    const NAME: &'static str = "herd";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A field of farm animals (sheep, goats, cows, ducks or pigs by `herd/kind`), each calling now and then from its own \
        place and distance, with the transcribed calls of the single-animal events. Stereo. `activity` 0 is a quiet field.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.5, doc: "0 quiet .. 0.5 now and then .. 1 all calling (feeding time)" },
        InputSpec { name: "mood", default: 0.3, doc: "0 calm, single calls .. 1 restless: bouts, bawls, squeals" },
        InputSpec { name: "distance", default: 0.3, doc: "0 among them .. 1 a field away" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.5;

    fn presets() -> Vec<(&'static str, HerdParams)> {
        let d = HerdParams::default();
        vec![
            ("Sheep", d),
            ("Lambs and ewes", HerdParams { size: 0.25, count: 7.0, gap: 4.0, ..d }),
            ("Goats", HerdParams { kind: 1.0, ..d }),
            ("Cows", HerdParams { kind: 2.0, count: 4.0, gap: 12.0, ..d }),
            ("Duck pond", HerdParams { kind: 3.0, count: 6.0, gap: 5.0, spread: 0.4, ..d }),
            ("Pig pen", HerdParams { kind: 4.0, count: 4.0, gap: 2.5, spread: 0.2, room: 0.35, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        HerdGen { sr, herd: Herd::new(instance_seed(0x4E2D)), reverb: crate::blocks::Reverb::new(sr) }
    }

    fn block(&mut self, x: &[f32], p: &HerdParams, out: &mut [f32]) {
        let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        let n = out.len();
        let build = HERD_BUILDERS[(p.kind.round() as usize).min(4)];
        herd_render(&mut self.herd, &mut self.reverb, build, HERD_LEVEL[(p.kind.round() as usize).min(4)], x, p, 0.0, self.sr, &mut l[..n], &mut r[..n]);
        out.copy_from_slice(&l[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &HerdParams, left: &mut [f32], right: &mut [f32]) {
        let build = HERD_BUILDERS[(p.kind.round() as usize).min(4)];
        herd_render(&mut self.herd, &mut self.reverb, build, HERD_LEVEL[(p.kind.round() as usize).min(4)], x, p, p.width, self.sr, left, right);
    }
}

/// `chicken_flock`: hens clucking.
pub struct ChickenFlock {
    sr: f32,
    herd: Herd,
    reverb: crate::blocks::Reverb,
}

impl ChickenFlock {
    fn params(p: &HerdParams) -> HerdParams {
        // Hens: runs every 1.5..2.5 s each, at their own size.
        HerdParams { kind: 0.0, ..*p }
    }
}

impl Generator for ChickenFlock {
    type P = HerdParams;
    const NAME: &'static str = "chicken_flock";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "Hens in a yard, transcribed: each clucks in runs of three to six (about five a second, the second harmonic \
        ringing), and now and then a run ends in a rising \"BAGAWK\" (more with `mood`). Stereo. `activity` 0 is a sleepy henhouse.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.5, doc: "0 quiet .. 0.5 pecking about .. 1 feeding time" },
        InputSpec { name: "mood", default: 0.2, doc: "0 content clucking .. 1 alarmed: quicker runs, many BAGAWKs" },
        InputSpec { name: "distance", default: 0.2, doc: "0 among the hens .. 1 across the farm" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, HerdParams)> {
        let d = HerdParams { count: 6.0, gap: 2.5, ..HerdParams::default() };
        vec![
            ("Free range", HerdParams { spread: 0.8, ..d }),
            ("Henhouse", HerdParams { spread: 0.2, room: 0.5, count: 8.0, ..d }),
            ("A few hens", HerdParams { count: 3.0, ..d }),
            ("Bantams", HerdParams { pitch: 4.0, size: 0.2, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        ChickenFlock { sr, herd: Herd::new(instance_seed(0xC41C)), reverb: crate::blocks::Reverb::new(sr) }
    }

    fn block(&mut self, x: &[f32], p: &HerdParams, out: &mut [f32]) {
        let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        let n = out.len();
        herd_render(&mut self.herd, &mut self.reverb, cluck_run, 1.6, x, &Self::params(p), 0.0, self.sr, &mut l[..n], &mut r[..n]);
        out.copy_from_slice(&l[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &HerdParams, left: &mut [f32], right: &mut [f32]) {
        herd_render(&mut self.herd, &mut self.reverb, cluck_run, 1.6, x, &Self::params(p), p.width, self.sr, left, right);
    }
}
