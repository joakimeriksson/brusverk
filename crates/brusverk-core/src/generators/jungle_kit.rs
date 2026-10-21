//! A jungle-adventure music kit for platformers: `treasure` pickups, `jungle_sting` music stings
//! and a `jungle_ui` menu set, all played on the instruments of [`super::instruments`]: marimba,
//! kalimba, slit drum, shaker, bamboo flute and a small metal / glass chime.
//!
//! Every sound is a short score written in **major-scale degrees** (0 = the tonic, 7 = an octave
//! up), so `music/key` and `music/octave` put a whole game's pickups and stings in the key of its
//! music. All melodies are written for Brusverk.
//!
//! * `treasure`: gem, coin, health (fruit or heart), golden idol and key. `variant` picks one of
//!   a few versions of the figure (randomise it per pickup) and `combo` raises the pickup one
//!   scale step per 1/16, so a chain of coins climbs the scale, as platformers do.
//! * `jungle_sting`: level start, secret found, checkpoint, oops (fell in the water or got
//!   caught: a light-hearted wah-wah), level complete and extra life; 1.5-4 s each, each ending
//!   on the tonic.
//! * `jungle_ui`: menu move (a wooden tick), select (a marimba pluck), back, pause (a soft
//!   kalimba chord).
//!
//! The preset picks the sound (`kit/kind`); one player per sound. A retrigger does not cut what
//! still rings: the new notes join the old, so a fast chain of pickups on one player overlaps
//! the way the real instruments would. After its last note a sound lets the instruments ring for
//! a moment, then fades them over 0.3 s (players damping their bars), so every sound has a known
//! length; the clearing's reverb rings out after that.

use core::marker::PhantomData;

use super::instruments::{Chime, Flute, Kalimba, Marimba, Shaker, SlitDrum};
use super::ui::{tonic_midi, KEY_NAMES, STEPS_PER_UNIT};
use crate::blocks::{hz_coef, mix_seed, OnePole, Reverb, BLOCK};
use crate::math::{midi_to_hz, Rng};
use crate::model::{Generator, InputSpec};
use crate::params::{exp, int, lin, ParamKind, GAIN, UNIT};

/// Semitones of the major scale's degrees.
pub const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Degrees of the major pentatonic scale (the sparkle's pitches).
const PENTA: [i32; 5] = [0, 1, 2, 4, 5];
/// Semitones above the tonic of scale degree `deg` (any integer; 7 is the octave).
pub fn degree_semitones(deg: i32) -> i32 {
    12 * deg.div_euclid(7) + MAJOR[deg.rem_euclid(7) as usize]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inst {
    Marimba,
    Kalimba,
    /// Slit drum; `deg` is the tongue's pitch.
    Drum,
    /// Shaker; `dur` is the length of the shake.
    Shaker,
    /// Flute; `dur` is how long the note is blown, `bend` the semitones it slides.
    Flute,
    /// Metal glint (coins, keys).
    Glint,
    /// A cloud of glass pings on the pentatonic scale over `dur`, `oct` octaves up.
    Sparkle,
}

/// One note of a score. `t` and `dur` are in beats of the score.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub t: f32,
    pub inst: Inst,
    pub deg: i32,
    pub oct: i32,
    pub vel: f32,
    pub dur: f32,
    pub bend: f32,
}

impl Hit {
    /// Whether the note has a pitch in the key (everything but the shaker).
    pub fn pitched(&self) -> bool {
        self.inst != Inst::Shaker
    }
}

/// A sound: seconds per beat, how long the instruments ring after the last note before they
/// are damped, and the notes in time order.
#[derive(Clone, Copy, Debug)]
pub struct Score {
    pub beat: f32,
    pub ring: f32,
    /// Loudness trim in dB, so the kit's sounds sit at their measured loudness (see the tests).
    pub level: f32,
    pub hits: &'static [Hit],
}

impl Score {
    /// When the last note ends, in seconds at tempo 1 (a flute note ends after its breath).
    pub fn notes_end(&self) -> f32 {
        self.hits
            .iter()
            .map(|h| h.t * self.beat + if h.inst == Inst::Flute || h.inst == Inst::Sparkle || h.inst == Inst::Shaker { h.dur * self.beat } else { 0.0 })
            .fold(0.0, f32::max)
    }
}

const fn hit(t: f32, inst: Inst, deg: i32, oct: i32, vel: f32, dur: f32, bend: f32) -> Hit {
    Hit { t, inst, deg, oct, vel, dur, bend }
}
const fn m(t: f32, deg: i32, oct: i32, vel: f32) -> Hit {
    hit(t, Inst::Marimba, deg, oct, vel, 0.0, 0.0)
}
const fn k(t: f32, deg: i32, oct: i32, vel: f32) -> Hit {
    hit(t, Inst::Kalimba, deg, oct, vel, 0.0, 0.0)
}
const fn d(t: f32, deg: i32, vel: f32) -> Hit {
    hit(t, Inst::Drum, deg, -1, vel, 0.0, 0.0)
}
const fn s(t: f32, vel: f32, dur: f32) -> Hit {
    hit(t, Inst::Shaker, 0, 0, vel, dur, 0.0)
}
const fn f(t: f32, deg: i32, oct: i32, vel: f32, dur: f32, bend: f32) -> Hit {
    hit(t, Inst::Flute, deg, oct, vel, dur, bend)
}
const fn g(t: f32, deg: i32, oct: i32, vel: f32) -> Hit {
    hit(t, Inst::Glint, deg, oct, vel, 0.0, 0.0)
}
const fn sp(t: f32, oct: i32, vel: f32, dur: f32) -> Hit {
    hit(t, Inst::Sparkle, 0, oct, vel, dur, 0.0)
}

// ---------------------------------------------------------------------------------------------
// Scores. Degrees: 0 1 2 3 4 5 6 7 = do re mi fa sol la ti do. Octave 0 is the tonic around C4.
// ---------------------------------------------------------------------------------------------

/// Pickups, in `treasure` kind order; each kind has its variants.
pub const TREASURE_NAMES: [&str; 5] = ["Gem", "Coin", "Health", "Idol", "Key"];
pub const TREASURE: [&[Score]; 5] = [
    // Gem: a quick kalimba arpeggio up, a marimba under its top note, a glassy sparkle.
    &[
        Score { beat: 0.045, ring: 0.7, level: -8.4, hits: &[k(0.0, 0, 1, 0.55), k(1.0, 2, 1, 0.6), k(2.0, 4, 1, 0.65), k(3.0, 7, 1, 0.75), k(4.0, 9, 1, 0.85), m(4.0, 7, 1, 0.45), sp(2.5, 2, 0.55, 8.0)] },
        Score { beat: 0.045, ring: 0.7, level: -8.4, hits: &[k(0.0, 2, 1, 0.55), k(1.0, 4, 1, 0.6), k(2.0, 7, 1, 0.65), k(3.0, 9, 1, 0.75), k(4.0, 11, 1, 0.85), m(4.0, 9, 1, 0.45), sp(2.5, 2, 0.55, 8.0)] },
        Score { beat: 0.045, ring: 0.7, level: -8.4, hits: &[k(0.0, 4, 1, 0.55), k(1.0, 7, 1, 0.6), k(2.0, 9, 1, 0.65), k(3.0, 11, 1, 0.75), k(4.0, 14, 1, 0.85), m(4.0, 7, 1, 0.45), sp(2.5, 2, 0.55, 8.0)] },
    ],
    // Coin: two marimba notes up and a metal glint on the second.
    &[
        Score { beat: 0.06, ring: 0.5, level: -4.4, hits: &[m(0.0, 4, 1, 0.7), m(1.0, 7, 1, 0.9), g(1.0, 7, 2, 0.45)] },
        Score { beat: 0.06, ring: 0.5, level: -4.4, hits: &[m(0.0, 2, 1, 0.7), m(1.0, 7, 1, 0.9), g(1.0, 9, 2, 0.45)] },
        Score { beat: 0.06, ring: 0.5, level: -4.4, hits: &[m(0.0, 4, 1, 0.7), m(1.0, 9, 1, 0.9), g(1.0, 11, 2, 0.45)] },
    ],
    // Health (fruit or heart): soft plucks rising, the last two together.
    &[
        Score { beat: 0.075, ring: 0.6, level: -5.9, hits: &[k(0.0, 0, 0, 0.45), m(1.0, 2, 0, 0.5), k(2.0, 4, 0, 0.55), m(3.0, 7, 0, 0.65), k(3.0, 9, 0, 0.45)] },
        Score { beat: 0.075, ring: 0.6, level: -5.9, hits: &[k(0.0, 2, 0, 0.45), m(1.0, 4, 0, 0.5), k(2.0, 5, 0, 0.55), m(3.0, 7, 0, 0.65), k(3.0, 11, 0, 0.45)] },
    ],
    // Golden idol: the low drum, a rolled marimba chord, a kalimba cascade, a held flute and a
    // long sparkle; about 3 s.
    &[Score {
        beat: 0.1,
        ring: 1.0, level: -9.4,
        hits: &[
            d(0.0, 0, 0.9),
            s(0.0, 0.5, 3.0),
            m(0.0, 0, 0, 0.55),
            m(0.5, 2, 0, 0.5),
            m(1.0, 4, 0, 0.55),
            m(1.5, 0, 0, 0.45),
            m(2.0, 2, 0, 0.5),
            m(2.5, 4, 0, 0.55),
            m(3.0, 0, 0, 0.45),
            m(3.5, 2, 0, 0.5),
            m(4.0, 4, 0, 0.55),
            k(2.0, 0, 1, 0.5),
            k(3.0, 2, 1, 0.55),
            k(4.0, 4, 1, 0.6),
            k(5.0, 7, 1, 0.65),
            k(6.0, 9, 1, 0.7),
            k(7.0, 11, 1, 0.75),
            f(4.0, 4, 1, 0.5, 12.0, 0.0),
            sp(4.0, 2, 0.6, 16.0),
            d(8.0, 4, 0.7),
            m(8.0, 7, 0, 0.75),
            m(8.0, 9, 0, 0.6),
            m(8.0, 11, 0, 0.6),
            k(8.0, 14, 1, 0.8),
            g(8.0, 14, 2, 0.4),
        ],
    }],
    // Key: two glints like keys on a ring, a kalimba figure up.
    &[
        Score { beat: 0.055, ring: 0.6, level: -6.1, hits: &[g(0.0, 4, 2, 0.5), k(0.0, 4, 1, 0.6), g(1.0, 7, 2, 0.55), k(1.0, 7, 1, 0.7), k(2.0, 11, 1, 0.8)] },
        Score { beat: 0.055, ring: 0.6, level: -6.1, hits: &[g(0.0, 2, 2, 0.5), k(0.0, 2, 1, 0.6), g(1.0, 7, 2, 0.55), k(1.0, 7, 1, 0.7), k(2.0, 9, 1, 0.8)] },
    ],
];

/// Stings, in `jungle_sting` kind order.
pub const STING_NAMES: [&str; 6] = ["Level start", "Secret", "Checkpoint", "Oops", "Level complete", "Extra life"];
pub const STINGS: [&[Score]; 6] = [
    // Level start: the slit drum calls, the shaker answers, the marimba climbs to a chord with
    // the flute on top.
    &[Score {
        beat: 0.17,
        ring: 0.8, level: -7.8,
        hits: &[
            s(0.0, 0.6, 1.0),
            d(0.0, 0, 0.85),
            d(1.0, 4, 0.75),
            d(2.0, 0, 0.8),
            m(2.0, 4, 0, 0.7),
            m(3.0, 5, 0, 0.7),
            m(4.0, 7, 0, 0.75),
            k(4.0, 4, 1, 0.4),
            m(5.0, 9, 0, 0.8),
            m(6.0, 7, 0, 0.7),
            m(7.0, 9, 0, 0.75),
            d(7.0, 4, 0.6),
            m(8.0, 11, 0, 0.85),
            m(8.0, 7, 0, 0.6),
            m(8.0, 9, 0, 0.6),
            k(8.0, 14, 0, 0.6),
            f(8.0, 11, 0, 0.6, 4.0, 0.0),
            d(8.0, 0, 0.85),
            s(8.0, 0.7, 1.5),
        ],
    }],
    // Secret found: thirds climbing on kalimba over the marimba, landing on a ringing chord in
    // a glassy sparkle.
    &[Score {
        beat: 0.09,
        ring: 1.1, level: -8.1,
        hits: &[
            k(0.0, 2, 1, 0.55),
            m(1.0, 0, 1, 0.45),
            k(2.0, 3, 1, 0.6),
            m(3.0, 1, 1, 0.45),
            k(4.0, 4, 1, 0.62),
            m(5.0, 2, 1, 0.5),
            k(6.0, 5, 1, 0.65),
            m(7.0, 3, 1, 0.5),
            k(8.0, 6, 1, 0.68),
            m(9.0, 4, 1, 0.55),
            k(10.0, 8, 1, 0.7),
            m(11.0, 6, 1, 0.55),
            m(12.0, 7, 0, 0.75),
            m(12.0, 9, 0, 0.6),
            m(12.0, 11, 0, 0.6),
            k(12.0, 7, 1, 0.8),
            f(12.0, 9, 1, 0.4, 8.0, 0.0),
            d(12.0, 0, 0.6),
            sp(12.0, 2, 0.7, 10.0),
        ],
    }],
    // Checkpoint: three marimba notes up, the drum and a kalimba echo an octave up.
    &[Score {
        beat: 0.13,
        ring: 1.4, level: -7.0,
        hits: &[d(0.0, 4, 0.45), m(0.0, 2, 0, 0.65), m(1.0, 4, 0, 0.7), m(2.0, 7, 0, 0.85), m(2.0, 4, 0, 0.5), d(2.0, 0, 0.55), s(2.0, 0.55, 1.5), k(3.0, 7, 1, 0.8), k(4.0, 11, 1, 0.7), k(5.0, 14, 1, 0.85), m(5.0, 7, 0, 0.55), k(5.0, 7, 0, 0.6)],
    }],
    // Oops (fell in the water, got caught): a flute "wah, wah, wah, waaah" stepping down the
    // scale, the last one sagging and wobbling, then a cheeky marimba "bum-bum" on the tonic.
    &[Score {
        beat: 0.22,
        ring: 0.6, level: -5.9,
        hits: &[
            d(0.0, 4, 0.55),
            f(0.0, 4, 0, 0.7, 0.8, 0.0),
            m(0.0, 4, -1, 0.5),
            f(1.0, 3, 0, 0.7, 0.8, 0.0),
            m(1.0, 3, -1, 0.5),
            f(2.0, 2, 0, 0.7, 0.8, 0.0),
            m(2.0, 2, -1, 0.5),
            f(3.0, 1, 0, 0.75, 2.0, -0.6),
            m(3.0, 1, -1, 0.5),
            m(5.5, 4, -1, 0.55),
            m(6.0, 0, 0, 0.7),
            m(6.0, 0, -1, 0.6),
            d(6.0, 0, 0.75),
            s(6.0, 0.5, 1.0),
        ],
    }],
    // Level complete: a drum roll into a marimba and flute fanfare, a kalimba run, the tonic
    // chord in a sparkle; about 3.5 s.
    &[Score {
        beat: 0.15,
        ring: 1.0, level: -9.2,
        hits: &[
            d(0.0, 0, 0.7),
            d(0.5, 4, 0.6),
            d(1.0, 0, 0.75),
            d(1.5, 4, 0.7),
            s(0.0, 0.5, 2.0),
            m(2.0, 4, 0, 0.75),
            f(2.0, 4, 1, 0.45, 0.8, 0.0),
            m(3.0, 7, 0, 0.75),
            f(3.0, 7, 1, 0.45, 0.8, 0.0),
            m(4.0, 9, 0, 0.8),
            f(4.0, 9, 1, 0.45, 0.8, 0.0),
            d(4.0, 0, 0.6),
            m(5.0, 7, 0, 0.7),
            f(5.0, 7, 1, 0.45, 0.8, 0.0),
            m(6.0, 9, 0, 0.8),
            f(6.0, 9, 1, 0.45, 0.8, 0.0),
            d(6.0, 4, 0.6),
            m(7.0, 11, 0, 0.85),
            f(7.0, 11, 1, 0.5, 0.8, 0.0),
            m(8.0, 14, 0, 0.9),
            m(8.0, 9, 0, 0.6),
            m(8.0, 11, 0, 0.6),
            f(8.0, 14, 1, 0.55, 6.0, 0.0),
            d(8.0, 0, 0.9),
            s(8.0, 0.7, 2.0),
            k(8.0, 7, 1, 0.5),
            k(9.0, 9, 1, 0.55),
            k(10.0, 11, 1, 0.6),
            k(11.0, 14, 1, 0.65),
            k(12.0, 16, 1, 0.6),
            sp(8.0, 2, 0.5, 8.0),
        ],
    }],
    // Extra life: a marimba scale run up, then a kalimba hop up to the octave with a glint.
    &[Score {
        beat: 0.065,
        ring: 1.3, level: -7.8,
        hits: &[
            m(0.0, 0, 0, 0.5),
            m(1.0, 1, 0, 0.55),
            m(2.0, 2, 0, 0.6),
            m(3.0, 3, 0, 0.62),
            m(4.0, 4, 0, 0.65),
            m(5.0, 5, 0, 0.68),
            m(6.0, 6, 0, 0.7),
            m(7.0, 7, 0, 0.75),
            d(8.0, 4, 0.6),
            k(8.0, 7, 1, 0.65),
            k(10.0, 11, 1, 0.7),
            k(12.0, 14, 1, 0.85),
            m(12.0, 7, 0, 0.6),
            m(12.0, 9, 0, 0.5),
            g(12.0, 14, 2, 0.4),
            f(12.0, 11, 0, 0.45, 8.0, 0.0),
            s(8.0, 0.5, 1.0),
            sp(12.0, 2, 0.5, 6.0),
        ],
    }],
];

/// Menu sounds, in `jungle_ui` kind order.
pub const UI_NAMES: [&str; 4] = ["Move", "Select", "Back", "Pause"];
pub const UI: [&[Score]; 4] = [
    // Move: a small wooden tick (a high tongue of the slit drum, lightly).
    &[Score { beat: 0.05, ring: 0.12, level: 2.0, hits: &[hit(0.0, Inst::Drum, 0, 1, 0.45, 0.0, 0.0)] }],
    // Select: a marimba pluck with its octave.
    &[Score { beat: 0.05, ring: 0.35, level: -6.9, hits: &[m(0.0, 7, 0, 0.75), m(0.0, 14, 0, 0.35)] }],
    // Back: two marimba notes falling, softer.
    &[Score { beat: 0.06, ring: 0.35, level: -7.1, hits: &[m(0.0, 4, 0, 0.55), m(1.0, 0, 0, 0.5)] }],
    // Pause: a soft kalimba chord, strummed.
    &[Score { beat: 0.035, ring: 0.7, level: -7.6, hits: &[k(0.0, 0, 0, 0.45), k(1.0, 2, 0, 0.42), k(2.0, 4, 0, 0.42), k(3.0, 7, 0, 0.4)] }],
];

// ---------------------------------------------------------------------------------------------
// Parameters
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Shared by `treasure`, `jungle_sting` and `jungle_ui`. `kit/kind` is the sound (the presets
    /// set it); `music/*` put it in the game's key.
    JungleKitParams / JungleKitParamId {
        kind: "kit/kind" = 0.0, int(0, 7);
        key: "music/key" = 0.0, ParamKind::Enum(&KEY_NAMES);
        octave: "music/octave" = 0.0, int(-2, 2);
        tuning: "music/tuning_cents" = 0.0, lin(-50.0, 50.0);
        combo_max: "music/combo_max_steps" = 14.0, int(0, 16);
        tempo: "music/tempo" = 1.0, exp(0.5, 2.0);
        mallet: "instrument/mallet" = 0.5, UNIT;
        ring: "instrument/ring" = 1.0, exp(0.25, 4.0);
        resonator: "instrument/resonator" = 0.7, UNIT;
        flute_tone: "instrument/flute_tone" = 0.6, UNIT;
        sparkle: "layer/sparkle" = 1.0, lin(0.0, 2.0);
        percussion: "layer/percussion" = 1.0, lin(0.0, 2.0);
        space: "space/amount" = 0.3, UNIT;
        room: "space/time" = 1.2, exp(0.3, 4.0);
        variation: "shape/variation" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// The instruments damp over this long after a score's ring time.
pub const FADE: f32 = 0.3;
/// The reverb tail fades out over its last 50 ms instead of stopping.
const TAIL_FADE: f32 = 0.05;
/// Time the peak meter needs after the (already faded) end, see `Native::is_finished`.
const SETTLE: f32 = 0.15;
/// Notes above this fold down an octave (a long combo stays pleasant).
const MAX_HZ: f32 = 4200.0;
const MAX_EVENTS: usize = 96;
/// Timing jitter of every note but the first, at full variation.
const JITTER: f32 = 0.008;

/// The family of sounds a [`Kit`] plays.
pub trait Family: Send + 'static {
    const NAME: &'static str;
    const DOC: &'static str;
    const INPUTS: &'static [InputSpec];
    const KINDS: &'static [&'static str];
    /// Index of the `combo` and `variant` inputs, if the family has them.
    const COMBO: Option<usize>;
    const VARIANT: Option<usize>;
    fn scores(kind: usize) -> &'static [Score];
}

const POWER: InputSpec = InputSpec { name: "power", default: 1.0, doc: "How hard it is played: level and brightness" };
const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = foreground, 1 = far off (duller, quieter, roomier)" };
const COMBO: InputSpec = InputSpec { name: "combo", default: 0.0, doc: "Chain position as n / 16: each 1/16 raises the sound one step of the scale" };
const VARIANT: InputSpec = InputSpec { name: "variant", default: 0.0, doc: "Which version of the figure, 0..1 (randf() per pickup varies repeats)" };

pub struct TreasureFamily;
impl Family for TreasureFamily {
    const NAME: &'static str = "treasure";
    const DOC: &'static str = "Jungle treasure pickups on marimba, kalimba and chimes: gem, coin, health, golden idol, key. \
        In the game's key; `combo` climbs the scale for chains, `variant` picks a version of the figure.";
    const INPUTS: &'static [InputSpec] = &[POWER, DISTANCE, COMBO, VARIANT];
    const KINDS: &'static [&'static str] = &TREASURE_NAMES;
    const COMBO: Option<usize> = Some(2);
    const VARIANT: Option<usize> = Some(3);
    fn scores(kind: usize) -> &'static [Score] {
        TREASURE[kind.min(TREASURE.len() - 1)]
    }
}

pub struct StingFamily;
impl Family for StingFamily {
    const NAME: &'static str = "jungle_sting";
    const DOC: &'static str = "Short cheerful adventure music stings (1.5-4 s) on marimba, kalimba, slit drum, shaker and flute: \
        level start, secret found, checkpoint, oops, level complete, extra life. In the game's key.";
    const INPUTS: &'static [InputSpec] = &[POWER, DISTANCE];
    const KINDS: &'static [&'static str] = &STING_NAMES;
    const COMBO: Option<usize> = None;
    const VARIANT: Option<usize> = None;
    fn scores(kind: usize) -> &'static [Score] {
        STINGS[kind.min(STINGS.len() - 1)]
    }
}

pub struct UiFamily;
impl Family for UiFamily {
    const NAME: &'static str = "jungle_ui";
    const DOC: &'static str = "Menu sounds in the jungle kit's voice: move (a wooden tick), select (a marimba pluck), back, \
        pause (a soft kalimba chord). In the game's key.";
    const INPUTS: &'static [InputSpec] = &[POWER, DISTANCE, COMBO];
    const KINDS: &'static [&'static str] = &UI_NAMES;
    const COMBO: Option<usize> = Some(2);
    const VARIANT: Option<usize> = None;
    fn scores(kind: usize) -> &'static [Score] {
        UI[kind.min(UI.len() - 1)]
    }
}

pub type Treasure = Kit<TreasureFamily>;
pub type JungleSting = Kit<StingFamily>;
pub type JungleUi = Kit<UiFamily>;

// ---------------------------------------------------------------------------------------------
// The band
// ---------------------------------------------------------------------------------------------

/// A note waiting for its time.
#[derive(Clone, Copy, Debug)]
struct Event {
    at: u64,
    inst: Inst,
    hz: f32,
    vel: f32,
    secs: f32,
    bend: f32,
}

const NO_EVENT: Event = Event { at: u64::MAX, inst: Inst::Marimba, hz: 0.0, vel: 0.0, secs: 0.0, bend: 0.0 };

/// The instruments, a scheduler and a clearing to play in.
pub struct Band {
    sr: f32,
    seed: u32,
    pub marimba: Marimba,
    pub kalimba: Kalimba,
    pub drum: SlitDrum,
    pub shaker: Shaker,
    pub flute: Flute,
    pub glint: Chime,
    pub glass: Chime,
    events: [Event; MAX_EVENTS],
    pending: usize,
    next_due: u64,
    now: u64,
    /// The instruments are damped from `fade_at` over FADE; everything is silent at `end`.
    fade_at: u64,
    end: u64,
    reverb: Reverb,
    far: [OnePole; 2],
    rng: Rng,
    distance: f32,
    /// Output trim of the score playing (its `level`).
    trim: f32,
    pitch_ratio: f32,
}

impl Band {
    pub fn new(sr: f32, seed: u32) -> Self {
        Band {
            sr,
            seed,
            marimba: Marimba::new(sr, seed ^ 0x11),
            kalimba: Kalimba::new(sr, seed ^ 0x22),
            drum: SlitDrum::new(sr, seed ^ 0x33),
            shaker: Shaker::new(sr, seed ^ 0x44),
            flute: Flute::new(sr, seed ^ 0x55),
            glint: Chime::new(sr, seed ^ 0x66),
            glass: Chime::new(sr, seed ^ 0x77),
            events: [NO_EVENT; MAX_EVENTS],
            pending: 0,
            next_due: u64::MAX,
            now: 0,
            fade_at: 0,
            end: 0,
            reverb: Reverb::new(sr),
            far: [OnePole::default(); 2],
            rng: Rng::new(mix_seed(seed)),
            distance: 0.0,
            trim: 1.0,
            pitch_ratio: 1.0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.pending > 0 || self.now < self.end
    }

    pub fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    /// The pitch of degree `deg` in octave `oct` (0 = the tonic around C4) with `p`'s key.
    pub fn degree_hz(p: &JungleKitParams, deg: i32, oct: i32) -> f32 {
        let key = p.key.round().clamp(0.0, 11.0) as usize;
        let midi = tonic_midi(key) - 12.0 + 12.0 * (oct as f32 + p.octave.round()) + degree_semitones(deg) as f32;
        midi_to_hz(midi + p.tuning / 100.0)
    }

    fn push(&mut self, e: Event) {
        let slot = if self.pending < MAX_EVENTS {
            self.events.iter().position(|e| e.at == u64::MAX).unwrap_or(0)
        } else {
            // Full: drop the latest-due note.
            (0..MAX_EVENTS).max_by_key(|&i| self.events[i].at).unwrap_or(0)
        };
        if self.events[slot].at == u64::MAX {
            self.pending += 1;
        }
        self.events[slot] = e;
        self.next_due = self.next_due.min(e.at);
    }

    /// Schedule `score` from now.
    pub fn play(&mut self, score: &Score, p: &JungleKitParams, power: f32, distance: f32, steps: i32) {
        let v = p.variation.clamp(0.0, 1.0);
        if v <= 0.0 {
            // No variation: the same trigger renders the same samples.
            self.rng = Rng::new(mix_seed(self.seed));
            if !self.is_active() {
                // Fresh instruments (their noise and strike rolls too); none of them allocates.
                let (sr, seed) = (self.sr, self.seed);
                self.marimba = Marimba::new(sr, seed ^ 0x11);
                self.kalimba = Kalimba::new(sr, seed ^ 0x22);
                self.drum = SlitDrum::new(sr, seed ^ 0x33);
                self.shaker = Shaker::new(sr, seed ^ 0x44);
                self.flute = Flute::new(sr, seed ^ 0x55);
                self.glint = Chime::new(sr, seed ^ 0x66);
                self.glass = Chime::new(sr, seed ^ 0x77);
                self.reverb.clear();
                self.far = [OnePole::default(); 2];
            }
        }
        self.distance = distance;
        let sr = self.sr;
        let beat = score.beat / p.tempo.max(0.1);
        let detune = (v * 4.0 * self.rng.next_bipolar() / 1200.0).exp2() * self.pitch_ratio;
        self.trim = 10f32.powf(score.level / 20.0);
        let level = (0.3 + 0.7 * power) * (1.0 + 0.12 * v * self.rng.next_bipolar());
        for (i, h) in score.hits.iter().enumerate() {
            let jitter = if i == 0 || h.t == 0.0 { 0.0 } else { JITTER * v * self.rng.next_f32() };
            let at = self.now + ((h.t * beat + jitter) * sr) as u64;
            let shift = if matches!(h.inst, Inst::Drum) { 0 } else { steps };
            let mut hz = Self::degree_hz(p, h.deg + shift, h.oct) * detune;
            let cap = if matches!(h.inst, Inst::Glint | Inst::Sparkle) { 2.0 * MAX_HZ } else { MAX_HZ };
            while hz > cap {
                hz *= 0.5;
            }
            let vel = h.vel * level * (1.0 + 0.08 * v * self.rng.next_bipolar());
            if h.inst == Inst::Sparkle {
                // A cloud of glass pings on the pentatonic scale.
                let n = 5 + (self.rng.next_u32() % 3) as usize;
                for j in 0..n {
                    let pent = PENTA[(self.rng.next_u32() % 5) as usize] + 7 * (self.rng.next_u32() % 2) as i32;
                    let mut hz = Self::degree_hz(p, pent + shift, h.oct) * detune;
                    while hz > 2.0 * MAX_HZ {
                        hz *= 0.5;
                    }
                    let t = h.t * beat + h.dur * beat * (j as f32 + 0.5 * self.rng.next_f32()) / n as f32;
                    let a = vel * self.rng.range(0.35, 1.0) * (1.0 - 0.5 * j as f32 / n as f32);
                    self.push(Event { at: self.now + (t * sr) as u64, inst: Inst::Sparkle, hz, vel: a, secs: 0.0, bend: 0.0 });
                }
                continue;
            }
            self.push(Event { at, inst: h.inst, hz, vel, secs: h.dur * beat, bend: h.bend });
        }
        let fade_at = self.now + ((score.notes_end() / p.tempo.max(0.1) + JITTER + score.ring) * sr) as u64;
        self.fade_at = self.fade_at.max(fade_at);
        self.end = self.end.max(self.fade_at + ((FADE + Self::tail(p)) * sr) as u64);
    }

    fn tail(p: &JungleKitParams) -> f32 {
        if p.space > 0.0 {
            0.6 * p.room
        } else {
            0.0
        }
    }

    /// Upper bound on one play of `score` with `p`, tail included.
    pub fn length(score: &Score, p: &JungleKitParams) -> f32 {
        score.notes_end() / p.tempo.max(0.1) + JITTER + score.ring + FADE + Self::tail(p) + 2.0 * BLOCK as f32 / 8000.0 + SETTLE
    }

    pub fn clear(&mut self) {
        self.marimba.clear();
        self.kalimba.clear();
        self.drum.clear();
        self.shaker.clear();
        self.flute.clear();
        self.glint.clear();
        self.glass.clear();
        self.reverb.clear();
        self.far = [OnePole::default(); 2];
    }

    fn fire(&mut self, e: Event, p: &JungleKitParams) {
        let h = (p.mallet + 0.3 * (e.vel - 0.6)).clamp(0.0, 1.0);
        match e.inst {
            Inst::Marimba => self.marimba.strike(e.hz, e.vel, h),
            Inst::Kalimba => self.kalimba.pluck(e.hz, e.vel, h),
            Inst::Drum => self.drum.hit(e.hz, e.vel * p.percussion, h),
            Inst::Shaker => self.shaker.shake(e.vel * p.percussion.min(1.0), e.secs.max(0.05)),
            Inst::Flute => {
                let vib = if e.bend != 0.0 { 45.0 } else if e.secs > 0.4 { 10.0 } else { 0.0 };
                self.flute.note(e.hz, e.vel, e.secs, e.bend, vib)
            }
            Inst::Glint => self.glint.strike(e.hz, e.vel * p.sparkle, false),
            Inst::Sparkle => self.glass.strike(e.hz, e.vel * p.sparkle, true),
        }
    }

    /// Render one block (`out.len() <= BLOCK`).
    pub fn render(&mut self, p: &JungleKitParams, out: &mut [f32]) {
        let sr = self.sr;
        self.marimba.ring = p.ring;
        self.marimba.resonator = p.resonator;
        self.kalimba.ring = p.ring;
        self.drum.ring = p.ring;
        self.flute.tone = p.flute_tone;
        let shaker_gain = 0.5;
        let fade_len = (FADE * sr) as u64;
        let far = hz_coef(18000.0 * (400.0f32 / 18000.0).powf(self.distance), sr);
        let dry = (1.0 - 0.75 * self.distance) * p.gain * self.trim;
        let send = (p.space * (1.0 + 2.0 * self.distance)).min(1.2) * 0.6;
        let damping = 0.35 + 0.4 * self.distance;
        let tail_fade = (TAIL_FADE * sr) as u64;
        for o in out.iter_mut() {
            while self.next_due <= self.now {
                let mut next = u64::MAX;
                for i in 0..MAX_EVENTS {
                    let e = self.events[i];
                    if e.at <= self.now {
                        self.events[i] = NO_EVENT;
                        self.pending -= 1;
                        self.fire(e, p);
                    } else {
                        next = next.min(e.at);
                    }
                }
                self.next_due = next;
            }
            let fade = if self.now < self.fade_at {
                1.0
            } else if self.now < self.fade_at + fade_len {
                let x = (self.now - self.fade_at) as f32 / fade_len as f32;
                0.5 + 0.5 * (core::f32::consts::PI * x).cos()
            } else {
                0.0
            };
            let mut y = 0.0;
            if fade > 0.0 || self.pending > 0 {
                y = self.marimba.tick() + self.kalimba.tick() + self.drum.tick() + self.shaker.tick() * shaker_gain + self.flute.tick() + self.glint.tick() + self.glass.tick();
                y *= fade;
            }
            let x = self.far[0].lp(y, far);
            let x = self.far[1].lp(x, far);
            let left = self.end.saturating_sub(self.now);
            let wet_fade = if self.pending > 0 { 1.0 } else { (left as f32 / tail_fade.max(1) as f32).min(1.0) };
            let wet = if send > 0.0 { self.reverb.tick(x, p.room, damping) * send * wet_fade } else { 0.0 };
            *o = (x + wet) * dry;
            if self.now < self.end || self.pending > 0 {
                self.now += 1;
            }
        }
        self.marimba.end_block();
        self.kalimba.end_block();
        self.drum.end_block();
        self.flute.end_block();
        self.glint.end_block();
        self.glass.end_block();
        if self.now >= self.fade_at + fade_len && self.pending == 0 && (self.marimba.is_active() || self.kalimba.is_active() || self.drum.is_active() || self.shaker.is_active() || self.flute.is_active() || self.glint.is_active() || self.glass.is_active()) {
            // Damped to silence: stop the instruments so nothing rings on under the next play.
            self.marimba.clear();
            self.kalimba.clear();
            self.drum.clear();
            self.shaker.clear();
            self.flute.clear();
            self.glint.clear();
            self.glass.clear();
        }
    }
}

/// Adapter: a [`Family`] of scores as a one-shot [`Generator`].
pub struct Kit<F: Family> {
    band: Band,
    family: PhantomData<F>,
}

fn kind_preset(kind: usize) -> JungleKitParams {
    JungleKitParams { kind: kind as f32, ..JungleKitParams::default() }
}

fn kind_of<F: Family>(p: &JungleKitParams) -> usize {
    (p.kind.round().max(0.0) as usize).min(F::KINDS.len() - 1)
}

impl<F: Family> Generator for Kit<F> {
    type P = JungleKitParams;
    const NAME: &'static str = F::NAME;
    const CATEGORY: &'static str = "music";
    const DOC: &'static str = F::DOC;
    const INPUTS: &'static [InputSpec] = F::INPUTS;
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    /// One preset per sound, everything else at its default: set `music/*` after loading one.
    fn presets() -> Vec<(&'static str, JungleKitParams)> {
        F::KINDS.iter().enumerate().map(|(i, &name)| (name, kind_preset(i))).collect()
    }

    fn new(sr: f32) -> Self {
        let seed = F::NAME.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        Kit { band: Band::new(sr, seed), family: PhantomData }
    }

    fn trigger(&mut self, x: &[f32], p: &JungleKitParams) {
        let input = |i: Option<usize>, d: f32| i.and_then(|i| x.get(i).copied()).unwrap_or(d);
        let (power, distance) = (input(Some(0), 1.0), input(Some(1), 0.0));
        let steps = ((input(F::COMBO, 0.0).clamp(0.0, 1.0) * STEPS_PER_UNIT).round() as i32).min(p.combo_max.round() as i32);
        let scores = F::scores(kind_of::<F>(p));
        let variant = ((input(F::VARIANT, 0.0) * scores.len() as f32) as usize).min(scores.len() - 1);
        self.band.play(&scores[variant], p, power, distance, steps);
    }

    fn is_active(&self) -> bool {
        self.band.is_active()
    }

    fn length(p: &JungleKitParams) -> Option<f32> {
        Some(F::scores(kind_of::<F>(p)).iter().map(|s| Band::length(s, p)).fold(0.0, f32::max))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.band.set_pitch_ratio(ratio);
    }

    fn block(&mut self, _x: &[f32], p: &JungleKitParams, out: &mut [f32]) {
        self.band.render(p, out);
    }
}
