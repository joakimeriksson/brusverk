//! Wild animals for adventure games: wolves, a horse, buzzing insects, bats, snakes, and a few
//! big voices (elephant, humpback whale, hyena).
//!
//! Every sound here was measured on CC0 recordings from Freesound (listed with their URLs in
//! `target/refs/animals/SOURCES.tsv`; the analysis scripts are in `tools/animals/`): pitch
//! contours were tracked and reduced to keypoints, the way the bird engine transcribes songs
//! ([`crate::generators::birdsong`]); rhythms (gaits, wingbeats, rattles) were measured from
//! onsets and envelope autocorrelation; timbres from harmonic levels and spectral centroids.
//! Each submodule's docs give its numbers.
//!
//! * [`wolf`]: `wolf_howl` (one howl), `wolf_yip` (yips and barks), `wolf_pack` (a chorus).
//! * [`horse`]: `horse` (hooves by gait and surface, driven by speed), `horse_whinny`,
//!   `horse_snort`, `horse_blow`.
//! * [`insects`]: `insect_buzz` (bee, bumblebee, housefly, mosquito, dragonfly, flying a path
//!   with Doppler) and `insect_swarm`.
//! * [`bats`]: `bat_colony` (a cave: squeaks and wing flutter).
//! * [`snake`]: `snake` (a rattlesnake's rattle and a hiss).
//! * [`big`]: `elephant_trumpet`, `whale_song`, `hyena_whoop`.

pub mod bats;
pub mod big;
pub mod horse;
pub mod insects;
pub mod snake;
pub mod wolf;

use core::sync::atomic::{AtomicU32, Ordering};

use crate::blocks::mix_seed;
use crate::dsp::Air;
use crate::math::TAU;

/// Time the peak meter needs after a one-shot's (already faded) end, see `Native::is_finished`.
pub(crate) const SETTLE: f32 = 0.15;

/// A pitch-and-level keypoint of a transcribed call: (time as a fraction 0..1 of the call,
/// semitones relative to the call's pitch, level 0..1). Joined by straight lines in
/// semitones, then smoothed, as real voices never turn corners.
pub type Key = (f32, f32, f32);

/// Semitones and level of a contour at `u` (0..1).
#[inline]
pub fn contour_at(keys: &[Key], u: f32) -> (f32, f32) {
    let n = keys.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    if u <= keys[0].0 {
        return (keys[0].1, keys[0].2);
    }
    for w in keys.windows(2) {
        let (a, b) = (w[0], w[1]);
        if u <= b.0 {
            let f = if b.0 > a.0 { (u - a.0) / (b.0 - a.0) } else { 1.0 };
            return (a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f);
        }
    }
    (keys[n - 1].1, keys[n - 1].2)
}

/// Most partials a [`Partials`] voice sounds.
pub const MAX_PARTIALS: usize = 12;

/// An additive voice: a fundamental and its harmonics at set levels, all from one rotating
/// phasor (the rest by the Chebyshev recurrence; a sine and cosine only when the pitch moves).
/// Partials near Nyquist fade out instead of folding over.
#[derive(Clone, Copy, Debug)]
pub struct Partials {
    c: f32,
    s: f32,
    inc: f32,
    cw: f32,
    sw: f32,
}

impl Default for Partials {
    fn default() -> Self {
        Partials { c: 1.0, s: 0.0, inc: -1.0, cw: 1.0, sw: 0.0 }
    }
}

impl Partials {
    pub fn reset(&mut self) {
        *self = Partials::default();
    }

    /// One sample at `f0` Hz with partial levels `levels` (level 1 is the fundamental).
    #[inline]
    pub fn tick(&mut self, f0: f32, levels: &[f32], sr: f32) -> f32 {
        let inc = (f0 / sr).clamp(0.0, 0.45);
        if inc != self.inc {
            self.inc = inc;
            (self.sw, self.cw) = (TAU * inc).sin_cos();
        }
        let (c, s) = (self.c * self.cw - self.s * self.sw, self.c * self.sw + self.s * self.cw);
        // Keep the phasor on the unit circle (one Newton step).
        let k = 1.5 - 0.5 * (c * c + s * s);
        (self.c, self.s) = (c * k, s * k);
        let (s1, c1) = (self.s, self.c);
        let two_c = 2.0 * c1;
        let (mut prev, mut s) = (0.0, s1);
        let mut out = 0.0;
        for (k, &lv) in levels.iter().enumerate() {
            if k > 0 {
                let next = two_c * s - prev;
                prev = s;
                s = next;
            }
            let f = inc * (k + 1) as f32;
            if f >= 0.45 {
                break;
            }
            // Fade the top partials out between 0.38 and 0.45 of the sample rate.
            let fade = if f > 0.38 { (0.45 - f) / 0.07 } else { 1.0 };
            out += lv * s * fade;
        }
        out
    }
}

/// Partial levels from dB (fundamental first).
pub fn levels_db(db: &[f32], out: &mut [f32]) {
    for (o, d) in out.iter_mut().zip(db) {
        *o = (d / 20.0 * core::f32::consts::LOG2_10).exp2();
    }
}

/// Distance: duller and quieter (as the creature calls in `voice.rs`).
pub fn far(air: &mut Air, distance: f32, sr: f32) {
    let d = distance.clamp(0.0, 1.0);
    air.set(d, 18000.0, 400.0, 1.0 - 0.75 * d, sr);
}

#[inline]
pub fn semis(s: f32) -> f32 {
    (s / 12.0).exp2()
}

/// A fresh seed per instance of a continuous generator, so two wolves or two horses never
/// sound in unison.
pub fn instance_seed(salt: u32) -> u32 {
    static INSTANCES: AtomicU32 = AtomicU32::new(0);
    let id = INSTANCES.fetch_add(1, Ordering::Relaxed);
    mix_seed(salt ^ id.wrapping_mul(0x9E37_79B9))
}

/// A seed from a generator's name (stable across runs).
pub fn name_seed(name: &str) -> u32 {
    name.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// Linear gain for dB.
#[inline]
pub fn db(d: f32) -> f32 {
    (d / 20.0 * core::f32::consts::LOG2_10).exp2()
}
