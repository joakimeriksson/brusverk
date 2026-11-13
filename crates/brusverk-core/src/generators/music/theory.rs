//! Music theory for the adaptive styles ([`super::adaptive`]): modes from bright to dark,
//! 16-bar sections of written chord progressions with cadences, voice-led chord voicings, and
//! melodies grown from a motif.
//!
//! * **Modes** are parallel (they share the tonic), ordered from bright to dark: Lydian,
//!   Ionian, Mixolydian, Dorian, Aeolian, Phrygian. A darker mood or danger moves the music
//!   down the list, so the theme stays recognisable as it darkens.
//! * **Harmony** is written, not rolled: each mode has a bank of *periods*, a 4-bar phrase
//!   `a` that ends open (a half cadence), the ending `a_end` that replaces its last two bars to
//!   close on the tonic (an authentic or plagal cadence), and a contrasting 4-bar phrase `b`.
//!   A 16-bar section runs `a`, `a` closed, `b`, `a` closed: the A A B A of a song.
//! * **Melody**: a theme is a *motif* (a two-bar rhythm and a contour). A phrase plays the
//!   motif over its first two bars, *sequences* its first bar onto the third bar's chord, and
//!   ends on a cadence figure that steps into its goal: the fifth or second (open) or the tonic
//!   (closed). Notes on the beat are chord tones; between beats the line moves by step; a leap
//!   is followed by a step back. The same chords give the same melody, so the theme returns.
//! * **Voicings** move each voice to the nearest note of the next chord (common tones held).

use crate::math::Rng;

/// Mode pitch classes above the tonic, bright to dark.
pub const MODES: [[u8; 7]; 6] = [
    [0, 2, 4, 6, 7, 9, 11], // Lydian
    [0, 2, 4, 5, 7, 9, 11], // Ionian
    [0, 2, 4, 5, 7, 9, 10], // Mixolydian
    [0, 2, 3, 5, 7, 9, 10], // Dorian
    [0, 2, 3, 5, 7, 8, 10], // Aeolian
    [0, 1, 3, 5, 7, 8, 10], // Phrygian
];
pub const MODE_NAMES: [&str; 6] = [
    "Lydian",
    "Ionian",
    "Mixolydian",
    "Dorian",
    "Aeolian",
    "Phrygian",
];
pub const LYDIAN: u8 = 0;
pub const IONIAN: u8 = 1;
pub const MIXOLYDIAN: u8 = 2;
pub const DORIAN: u8 = 3;
pub const AEOLIAN: u8 = 4;
pub const PHRYGIAN: u8 = 5;

/// Semitones above the tonic of scale degree `deg` (any integer; 7 is the octave) in `mode`.
#[inline]
pub fn degree_semis(mode: u8, deg: i32) -> i32 {
    let m = &MODES[mode as usize % MODES.len()];
    12 * deg.div_euclid(7) + m[deg.rem_euclid(7) as usize] as i32
}

/// The mode for a brightness 0 (darkest) .. 1 (brightest). `lydian` allows the brightest.
pub fn mode_for(brightness: f32, lydian: bool) -> u8 {
    let b = brightness.clamp(0.0, 1.0);
    if b > 0.86 && lydian {
        LYDIAN
    } else if b > 0.56 {
        IONIAN
    } else if b > 0.44 {
        MIXOLYDIAN
    } else if b > 0.3 {
        DORIAN
    } else if b > 0.12 {
        AEOLIAN
    } else {
        PHRYGIAN
    }
}

/// True for the modes with a minor third.
pub fn is_minor(mode: u8) -> bool {
    mode >= DORIAN
}

/// No second chord in the bar.
pub const NO: i8 = 99;

/// One bar of harmony: the chord root (a scale degree) and, if it changes at the half bar, the
/// second chord's root.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Bar {
    pub root: i8,
    pub half: i8,
}

const fn b(root: i8) -> Bar {
    Bar { root, half: NO }
}
const fn b2(root: i8, half: i8) -> Bar {
    Bar { root, half }
}

impl Bar {
    /// The chord sounding in the bar's second half.
    pub fn second(&self) -> i8 {
        if self.half == NO {
            self.root
        } else {
            self.half
        }
    }
    /// The chord at `step` of a bar `bar_steps` long.
    pub fn at(&self, step: u32, bar_steps: u32) -> i8 {
        if self.half != NO && step >= bar_steps / 2 {
            self.half
        } else {
            self.root
        }
    }
}

/// A period: phrase `a` (ends open), the closing ending `a_end` (its bars 3-4) and a contrasting
/// phrase `b`.
#[derive(Clone, Copy, Debug)]
pub struct Period {
    pub a: [Bar; 4],
    pub a_end: [Bar; 2],
    pub b: [Bar; 4],
}

const fn period(a: [Bar; 4], a_end: [Bar; 2], b: [Bar; 4]) -> Period {
    Period { a, a_end, b }
}

// Degrees: 0 I, 1 ii, 2 iii, 3 IV, 4 V, 5 vi, 6 vii (qualities follow the mode).

/// Ionian: the cadences of folk and game tunes.
pub const IONIAN_BANK: &[Period] = &[
    // I vi IV V | I vi IV-V I | IV I ii V
    period(
        [b(0), b(5), b(3), b(4)],
        [b2(3, 4), b(0)],
        [b(3), b(0), b(1), b(4)],
    ),
    // I IV I V | I IV ii-V I | vi IV I V
    period(
        [b(0), b(3), b(0), b(4)],
        [b2(1, 4), b(0)],
        [b(5), b(3), b(0), b(4)],
    ),
    // I iii IV V | I iii IV-V I | vi iii IV ii-V
    period(
        [b(0), b(2), b(3), b(4)],
        [b2(3, 4), b(0)],
        [b(5), b(2), b(3), b2(1, 4)],
    ),
    // I V vi IV | I V IV-V I | IV V iii vi-V
    period(
        [b(0), b(4), b(5), b(3)],
        [b2(3, 4), b(0)],
        [b(3), b(4), b(2), b2(5, 4)],
    ),
];

/// Lydian: dreamy, the raised fourth over a II chord; no IV (it is diminished here).
pub const LYDIAN_BANK: &[Period] = &[
    period(
        [b(0), b(1), b(0), b(1)],
        [b2(5, 1), b(0)],
        [b(2), b(5), b(1), b(4)],
    ),
    period(
        [b(0), b(1), b(5), b(4)],
        [b2(1, 4), b(0)],
        [b(5), b(2), b(1), b(1)],
    ),
];

/// Mixolydian: the flat seventh (bVII), bright but earthy.
pub const MIXOLYDIAN_BANK: &[Period] = &[
    period(
        [b(0), b(6), b(3), b(0)],
        [b2(6, 3), b(0)],
        [b(3), b(4), b(6), b(3)],
    ),
    period(
        [b(0), b(3), b(6), b(3)],
        [b2(6, 4), b(0)],
        [b(5), b(3), b(4), b(6)],
    ),
];

/// Dorian: minor with a bright major IV.
pub const DORIAN_BANK: &[Period] = &[
    period(
        [b(0), b(3), b(0), b(3)],
        [b2(6, 3), b(0)],
        [b(2), b(6), b(3), b(4)],
    ),
    period(
        [b(0), b(6), b(3), b(4)],
        [b2(3, 6), b(0)],
        [b(5), b(2), b(6), b(4)],
    ),
];

/// Aeolian: natural minor; the VI-VII-i rise of adventure music.
pub const AEOLIAN_BANK: &[Period] = &[
    // i VI III VII | i VI VI-VII i | iv i VI VII
    period(
        [b(0), b(5), b(2), b(6)],
        [b2(5, 6), b(0)],
        [b(3), b(0), b(5), b(6)],
    ),
    // i iv i v | i iv VI-VII i | VI III iv v
    period(
        [b(0), b(3), b(0), b(4)],
        [b2(5, 6), b(0)],
        [b(5), b(2), b(3), b(4)],
    ),
    // i VII VI VII | i VII iv-v i | III VII iv v
    period(
        [b(0), b(6), b(5), b(6)],
        [b2(3, 4), b(0)],
        [b(2), b(6), b(3), b(4)],
    ),
];

/// Phrygian: the flat second (bII) of danger.
pub const PHRYGIAN_BANK: &[Period] = &[
    period(
        [b(0), b(1), b(0), b(6)],
        [b2(1, 6), b(0)],
        [b(5), b(1), b(3), b(6)],
    ),
    period(
        [b(0), b(0), b(1), b(1)],
        [b2(6, 1), b(0)],
        [b(3), b(5), b(1), b(6)],
    ),
];

pub fn bank(mode: u8) -> &'static [Period] {
    match mode {
        LYDIAN => LYDIAN_BANK,
        IONIAN => IONIAN_BANK,
        MIXOLYDIAN => MIXOLYDIAN_BANK,
        DORIAN => DORIAN_BANK,
        AEOLIAN => AEOLIAN_BANK,
        _ => PHRYGIAN_BANK,
    }
}

/// The 16 bars of a section: `a`, `a` closed, `b`, `a` closed.
pub fn section_bars(p: &Period) -> [Bar; 16] {
    let mut s = [Bar::default(); 16];
    s[..4].copy_from_slice(&p.a);
    s[4..6].copy_from_slice(&p.a[..2]);
    s[6..8].copy_from_slice(&p.a_end);
    s[8..12].copy_from_slice(&p.b);
    s[12..14].copy_from_slice(&p.a[..2]);
    s[14..16].copy_from_slice(&p.a_end);
    s
}

/// Whether degree `d` is a tone of the triad on `root`.
#[inline]
pub fn is_chord_tone(d: i32, root: i8) -> bool {
    matches!((d - root as i32).rem_euclid(7), 0 | 2 | 4)
}

/// The chord tone nearest `d` (ties go in direction `dir`).
pub fn snap(d: i32, root: i8, dir: i32) -> i32 {
    if is_chord_tone(d, root) {
        return d;
    }
    let dir = if dir >= 0 { 1 } else { -1 };
    if is_chord_tone(d + dir, root) {
        d + dir
    } else {
        d - dir
    }
}

// ---------------------------------------------------------------------------------------------
// Voicings
// ---------------------------------------------------------------------------------------------

/// A chord voicing: MIDI notes, low to high.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voicing {
    pub n: usize,
    pub notes: [u8; 6],
}

impl Voicing {
    pub fn as_slice(&self) -> &[u8] {
        &self.notes[..self.n]
    }
}

/// Pitch classes (semitones above the tonic) of the chord on `root`: the triad plus the
/// seventh (`color` 1) or the ninth (`color` 2).
pub fn chord_pcs(mode: u8, root: i8, color: u8) -> ([i32; 4], usize) {
    let r = root as i32;
    let mut pcs = [
        degree_semis(mode, r),
        degree_semis(mode, r + 2),
        degree_semis(mode, r + 4),
        0,
    ];
    let n = match color {
        1 => {
            pcs[3] = degree_semis(mode, r + 6);
            4
        }
        2 => {
            pcs[3] = degree_semis(mode, r + 8);
            4
        }
        _ => 3,
    };
    for p in pcs.iter_mut() {
        *p = p.rem_euclid(12);
    }
    (pcs, n)
}

/// A close voicing of `voices` notes (doubling the root if the chord has fewer tones) between
/// `lo` and `hi`, moved as little as possible from `prev` (an empty `prev` centres it).
pub fn voice_lead(
    tonic: i32,
    mode: u8,
    root: i8,
    color: u8,
    voices: usize,
    lo: i32,
    hi: i32,
    prev: &Voicing,
) -> Voicing {
    let (pcs, n) = chord_pcs(mode, root, color);
    let voices = voices.clamp(1, 6);
    let mut tones = [0i32; 6];
    for (k, t) in tones.iter_mut().enumerate().take(voices) {
        // Doubling order: root, fifth, third (never a doubled seventh).
        *t = if k < n {
            pcs[k]
        } else {
            pcs[[0, 2, 1][(k - n) % 3]]
        };
    }
    let centre = if prev.n > 0 {
        prev.notes[..prev.n].iter().map(|&m| m as i32).sum::<i32>() as f32 / prev.n as f32
    } else {
        (lo + hi) as f32 * 0.5
    };
    let mut best = Voicing::default();
    let mut best_cost = f32::MAX;
    // Every inversion (which tone is lowest) at every octave that fits.
    for inv in 0..voices {
        for base in lo..=hi {
            if (base - tonic - tones[inv]).rem_euclid(12) != 0 {
                continue;
            }
            let mut v = Voicing {
                n: voices,
                notes: [0; 6],
            };
            let mut cur = base;
            let mut ok = true;
            for k in 0..voices {
                let pc = tones[(inv + k) % voices];
                if k > 0 {
                    cur += 1;
                    while (cur - tonic - pc).rem_euclid(12) != 0 {
                        cur += 1;
                    }
                }
                if cur > hi {
                    ok = false;
                    break;
                }
                v.notes[k] = cur as u8;
            }
            if !ok {
                continue;
            }
            let cost = if prev.n == voices {
                let mut c = 0.0;
                for k in 0..voices {
                    c += (v.notes[k] as f32 - prev.notes[k] as f32).abs();
                }
                c
            } else {
                let mean = v.notes[..voices].iter().map(|&m| m as f32).sum::<f32>() / voices as f32;
                (mean - centre).abs() * voices as f32
            };
            if cost < best_cost {
                best_cost = cost;
                best = v;
            }
        }
    }
    if best.n == 0 {
        // Nothing fits the range: stack from `lo`.
        best.n = voices;
        let mut cur = lo;
        for k in 0..voices {
            while (cur - tonic - tones[k]).rem_euclid(12) != 0 {
                cur += 1;
            }
            best.notes[k] = cur.min(127) as u8;
            cur += 1;
        }
    }
    best
}

/// A guitar-like spread voicing: the root low (between `lo` and `lo + 11`), then the chord's
/// tones stacked upward at least a minor third apart, up to `strings` notes below `hi`.
pub fn spread_voicing(tonic: i32, mode: u8, root: i8, strings: usize, lo: i32, hi: i32) -> Voicing {
    let (pcs, n) = chord_pcs(mode, root, 0);
    let mut bass = lo;
    while (bass - tonic - pcs[0]).rem_euclid(12) != 0 {
        bass += 1;
    }
    let mut v = Voicing {
        n: 1,
        notes: [bass as u8, 0, 0, 0, 0, 0],
    };
    let mut cur = bass;
    while v.n < strings.min(6) {
        let mut next = cur + 3;
        while !pcs[..n]
            .iter()
            .any(|&p| (next - tonic - p).rem_euclid(12) == 0)
        {
            next += 1;
        }
        if next > hi {
            break;
        }
        v.notes[v.n] = next as u8;
        v.n += 1;
        cur = next;
    }
    v
}

// ---------------------------------------------------------------------------------------------
// Melody
// ---------------------------------------------------------------------------------------------

/// A melody note in a phrase: start step from the phrase start, length in steps, and the scale
/// degree above the lead's tonic (7 = an octave up).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MNote {
    pub at: u16,
    pub len: u16,
    pub deg: i8,
    /// 0..1 accent from the metre and the phrase's arch.
    pub accent: f32,
}

pub const LINE_MAX: usize = 40;

/// One phrase of melody (four bars).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub n: usize,
    pub notes: [MNote; LINE_MAX],
}

impl Default for Line {
    fn default() -> Self {
        Line {
            n: 0,
            notes: [MNote::default(); LINE_MAX],
        }
    }
}

impl Line {
    fn push(&mut self, at: u16, deg: i32) {
        if self.n < LINE_MAX {
            self.notes[self.n] = MNote {
                at,
                len: 1,
                deg: deg.clamp(-9, 16) as i8,
                accent: 0.0,
            };
            self.n += 1;
        }
    }
    pub fn as_slice(&self) -> &[MNote] {
        &self.notes[..self.n]
    }
}

/// A metre: steps in a bar and in a beat (4/4: 16 and 4; 3/4: 12 and 4; 6/8: 12 and 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metre {
    pub bar: u32,
    pub beat: u32,
}

pub const FOUR: Metre = Metre { bar: 16, beat: 4 };
pub const THREE: Metre = Metre { bar: 12, beat: 4 };
pub const SIX_EIGHT: Metre = Metre { bar: 12, beat: 6 };

impl Metre {
    pub fn beats(&self) -> u32 {
        self.bar / self.beat
    }
    /// 0 for 4/4, 1 for 3/4, 2 for 6/8.
    pub fn index(&self) -> usize {
        match (self.bar, self.beat) {
            (16, _) => 0,
            (_, 4) => 1,
            _ => 2,
        }
    }
    /// Metric weight of a step: 1 on the downbeat, 0.8 on a beat, 0.6 on half beats, 0.5 else.
    pub fn weight(&self, step: u32) -> f32 {
        let s = step % self.bar;
        if s == 0 {
            1.0
        } else if s % self.beat == 0 {
            if self.bar == 16 && s == 8 {
                0.9
            } else {
                0.8
            }
        } else if (self.beat == 4 && s % 2 == 0) || (self.beat == 6 && s % 3 == 0) {
            0.6
        } else {
            0.5
        }
    }
}

/// Bar rhythms (onset steps) by metre and density (0 calm, 1 flowing, 2 busy): the motif's
/// first bar, and its second bar (fewer notes, the last one held).
const R1: [[&[&[u8]]; 3]; 3] = [
    // 4/4
    [
        &[&[0, 8], &[0, 6, 8], &[0, 4, 8], &[0, 12], &[4, 8, 12]],
        &[
            &[0, 4, 6, 8, 12],
            &[0, 3, 6, 8, 12],
            &[0, 2, 4, 8, 12],
            &[0, 4, 8, 10, 12],
            &[0, 6, 8, 12, 14],
        ],
        &[
            &[0, 2, 4, 6, 8, 10, 12, 14],
            &[0, 2, 3, 4, 6, 8, 12, 14],
            &[0, 3, 6, 8, 10, 12, 14],
            &[0, 2, 4, 6, 8, 12, 13, 14],
        ],
    ],
    // 3/4
    [
        &[&[0, 8], &[0, 4], &[0, 4, 8], &[0, 6, 8]],
        &[&[0, 4, 6, 8], &[0, 2, 4, 8], &[0, 6, 8, 10], &[0, 4, 8, 10]],
        &[
            &[0, 2, 4, 6, 8, 10],
            &[0, 2, 4, 8, 10],
            &[0, 3, 4, 6, 8, 10],
        ],
    ],
    // 6/8
    [
        &[&[0, 6], &[0, 4, 6], &[0, 6, 10]],
        &[
            &[0, 4, 6, 10],
            &[0, 2, 4, 6],
            &[0, 3, 6, 8, 10],
            &[0, 4, 6, 8, 10],
        ],
        &[
            &[0, 2, 4, 6, 8, 10],
            &[0, 2, 4, 6, 10],
            &[0, 3, 4, 6, 8, 10],
        ],
    ],
];

const R2: [[&[&[u8]]; 3]; 3] = [
    [
        &[&[0], &[0, 8], &[0, 12]],
        &[&[0, 4, 8], &[0, 8], &[0, 2, 4], &[0, 6, 8]],
        &[&[0, 2, 4, 8], &[0, 4, 6, 8], &[0, 2, 4, 6, 8]],
    ],
    [
        &[&[0], &[0, 8]],
        &[&[0, 4], &[0, 4, 8], &[0, 2, 4]],
        &[&[0, 2, 4, 8], &[0, 4, 6, 8]],
    ],
    [
        &[&[0], &[0, 6]],
        &[&[0, 4, 6], &[0, 6]],
        &[&[0, 2, 4, 6], &[0, 4, 6, 10]],
    ],
];

/// Cadence bars: approach notes, then the goal (the last onset, held).
const RC: [[&[u8]; 3]; 3] = [
    [&[0, 8], &[0, 4, 8], &[0, 2, 4, 8]],
    [&[0, 4], &[0, 4, 8], &[0, 2, 4, 8]],
    [&[0, 6], &[0, 4, 6], &[0, 2, 4, 6]],
];

/// A theme's seed material: rhythms and a contour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motif {
    r1: u8,
    r2: u8,
    rc: u8,
    density: u8,
    /// Starting degree (above the tonic) the line aims for.
    centre: i8,
    /// Steps of the contour (-2..2), one per note.
    moves: [i8; 16],
}

impl Motif {
    /// A motif at `density` (0..2); `high` starts it higher (a B theme, or a brighter answer).
    pub fn new(rng: &mut Rng, metre: Metre, density: u8, high: bool) -> Self {
        let m = metre.index();
        let d = density.min(2) as usize;
        let pick = |rng: &mut Rng, n: usize| (rng.next_u32() % n as u32) as u8;
        let r1 = pick(rng, R1[m][d].len());
        let r2 = pick(rng, R2[m][d].len());
        let rc = pick(rng, RC[m].len().min(d + 2));
        let centre = if high {
            [4, 5, 7][(rng.next_u32() % 3) as usize]
        } else {
            [2, 4, 4, 0][(rng.next_u32() % 4) as usize]
        };
        // A contour: an arch or a wave of steps with the odd leap.
        let up_first = rng.next_f32() < if high { 0.35 } else { 0.6 };
        let mut moves = [0i8; 16];
        let mut dir: i8 = if up_first { 1 } else { -1 };
        for (k, mv) in moves.iter_mut().enumerate() {
            let r = rng.next_f32();
            *mv = if r < 0.55 {
                dir
            } else if r < 0.72 {
                2 * dir
            } else if r < 0.88 {
                dir = -dir;
                dir
            } else {
                0
            };
            // Arch: turn around in the middle of the motif.
            if k == 3 && rng.next_f32() < 0.6 {
                dir = -dir;
            }
        }
        Motif {
            r1,
            r2,
            rc,
            density: d as u8,
            centre,
            moves,
        }
    }
}

/// The phrase's chord at `at` (steps from the phrase start).
fn chord_at(bars: &[Bar; 4], at: u32, metre: Metre) -> i8 {
    let bar = ((at / metre.bar) as usize).min(3);
    bars[bar].at(at % metre.bar, metre.bar)
}

/// Write one 4-bar phrase of melody from motif `m` over `bars`. `closed` ends on the tonic,
/// otherwise on an open chord tone. Degrees are above the lead's tonic, in -3..10.
pub fn realize(m: &Motif, bars: &[Bar; 4], metre: Metre, closed: bool) -> Line {
    let mi = metre.index();
    let d = m.density as usize;
    let r1 = R1[mi][d][m.r1 as usize % R1[mi][d].len()];
    let r2 = R2[mi][d][m.r2 as usize % R2[mi][d].len()];
    let rc = RC[mi][(m.rc as usize).min(RC[mi].len() - 1)];
    let bar = metre.bar as u16;
    let mut line = Line::default();
    let (lo, hi) = (-3, 10);
    // Bars 1-2: the motif.
    let first_chord = chord_at(bars, 0, metre);
    let mut deg = snap(m.centre as i32, chord_at(bars, r1[0] as u32, metre), 1);
    let mut k = 0usize;
    let mut last_leap = 0i32;
    for (bi, rhythm) in [r1, r2].iter().enumerate() {
        for &at in rhythm.iter() {
            let t = bi as u32 * metre.bar + at as u32;
            if k > 0 {
                let mut mv = m.moves[k % 16] as i32;
                // After a leap, step back.
                if last_leap.abs() >= 2 {
                    mv = -last_leap.signum();
                }
                let mut nd = deg + mv;
                if !(lo..=hi).contains(&nd) {
                    // Turn back at the edge of the range.
                    mv = -mv;
                    nd = deg + mv;
                }
                let strong = at as u32 % metre.beat == 0;
                if strong {
                    nd = snap(nd, chord_at(bars, t, metre), mv);
                }
                // Avoid a third repeat of one pitch.
                if nd == deg && line.n >= 2 && line.notes[line.n - 2].deg as i32 == deg {
                    nd = snap(
                        deg + if deg > 4 { -2 } else { 2 },
                        chord_at(bars, t, metre),
                        1,
                    );
                }
                last_leap = nd - deg;
                deg = nd.clamp(lo, hi);
            }
            line.push(t as u16, deg);
            k += 1;
        }
    }
    // Bar 3: the first bar sequenced onto this bar's chord.
    let shift = {
        let mut s = chord_at(bars, 2 * metre.bar, metre) as i32 - first_chord as i32;
        while s > 3 {
            s -= 7;
        }
        while s < -3 {
            s += 7;
        }
        s
    };
    let n1 = r1.len();
    for j in 0..n1 {
        let src = line.notes[j];
        let t = 2 * metre.bar + src.at as u32;
        let mut nd = src.deg as i32 + shift;
        while nd > hi {
            nd -= 7;
        }
        while nd < lo {
            nd += 7;
        }
        if t % metre.beat == 0 {
            nd = snap(nd, chord_at(bars, t, metre), -1);
        }
        line.push(t as u16, nd);
    }
    // Bar 4: the cadence, stepping into its goal.
    let prev = line.notes[line.n - 1].deg as i32;
    let cad_chord = chord_at(bars, 3 * metre.bar, metre);
    let goal = if closed {
        // The tonic nearest the line.
        if (prev - 7).abs() < prev.abs() {
            7
        } else {
            0
        }
    } else {
        // An open ending: the chord tone nearest the line that is not the tonic.
        let mut best = 4;
        let mut bd = i32::MAX;
        for c in -3..=10 {
            if is_chord_tone(c, cad_chord) && c.rem_euclid(7) != 0 && (c - prev).abs() < bd {
                bd = (c - prev).abs();
                best = c;
            }
        }
        best
    };
    let nc = rc.len() as i32;
    let dir = if prev > goal { 1 } else { -1 };
    // The cadence bar's downbeat is a chord tone (no appoggiatura on the strongest beat of the
    // cadence); the notes after it step down (or up) into the goal.
    let start = if nc > 1 {
        snap(goal + dir * (nc - 1), cad_chord, dir)
    } else {
        goal
    };
    for (j, &at) in rc.iter().enumerate() {
        let left = nc - 1 - j as i32;
        let nd = if j == 0 {
            start
        } else {
            // Close the gap from `start` to the goal by steps, the last note on the goal.
            let from_goal = (start - goal).signum() * left.min((start - goal).abs());
            goal + from_goal
        };
        line.push(3 * bar + at as u16, nd);
    }
    // Lengths (to the next note; the last holds to the phrase end) and accents (metre and the
    // phrase's arch, peaking in bar 3).
    let end = 4 * bar;
    for i in 0..line.n {
        let next = if i + 1 < line.n {
            line.notes[i + 1].at
        } else {
            end - 1
        };
        line.notes[i].len = (next.saturating_sub(line.notes[i].at)).max(1);
        let pos = line.notes[i].at as f32 / end as f32;
        let arch = 0.85 + 0.15 * (core::f32::consts::PI * (pos * 1.25).min(1.0)).sin();
        line.notes[i].accent = (0.55 + 0.45 * metre.weight(line.notes[i].at as u32)) * arch;
    }
    line
}

/// Thin a line for a calm arrangement: only notes on beats remain, held longer.
pub fn thin(line: &Line, metre: Metre) -> Line {
    let mut out = Line::default();
    for (i, n) in line.as_slice().iter().enumerate() {
        if n.at as u32 % metre.beat == 0 || i + 1 == line.n {
            out.notes[out.n] = *n;
            out.n += 1;
        }
    }
    let end = 4 * metre.bar as u16;
    for i in 0..out.n {
        let next = if i + 1 < out.n {
            out.notes[i + 1].at
        } else {
            end - 1
        };
        out.notes[i].len = (next.saturating_sub(out.notes[i].at)).max(1);
    }
    out
}

/// Ornament a line for a busy arrangement: a passing note between notes a third apart with
/// room between them.
pub fn ornament(line: &Line, metre: Metre) -> Line {
    let mut out = Line::default();
    let half = (metre.beat / 2) as u16;
    for i in 0..line.n {
        let n = line.notes[i];
        if out.n >= LINE_MAX {
            break;
        }
        out.notes[out.n] = n;
        out.n += 1;
        if i + 1 < line.n && out.n < LINE_MAX {
            let m = line.notes[i + 1];
            let gap = m.at - n.at;
            if gap >= 2 * half && (m.deg as i32 - n.deg as i32).abs() == 2 {
                out.notes[out.n - 1].len = gap - half;
                out.notes[out.n] = MNote {
                    at: m.at - half,
                    len: half,
                    deg: ((n.deg as i32 + m.deg as i32) / 2) as i8,
                    accent: n.accent * 0.75,
                };
                out.n += 1;
            }
        }
    }
    out
}
