//! The adaptive music styles: who plays what at each intensity, in each scene.
//!
//! Every style follows the same plan for its four intensity tiers: **0** the tune over a bed
//! (melody, harmony, little or no rhythm), **1** the groove comes in (bass, comping, light
//! percussion), **2** full (counter-line, more percussion), **3** peak (busier lines, the
//! percussion at full, risers into phrases). Danger adds each style's tension layer.

use super::adaptive::{
    preset, Arr, Comp, Counter, Music, MusicParams, Orch, Style, APPR, DAY, EVENING, FIFTH,
    MORNING, NIGHT, NONE_PERC, OCT, ROOT, THIRD,
};
use super::band::Ins::{self, *};
use super::theory::{Metre, FOUR, SIX_EIGHT, THREE};

// ---------------------------------------------------------------------------------------------
// Patterns. Steps: 4/4 has 16 a bar (beats on 0, 4, 8, 12); 3/4 has 12 (beats 0, 4, 8);
// 6/8 has 12 (beats 0 and 6, eighths on even steps).
// ---------------------------------------------------------------------------------------------

type BassPat = &'static [(u8, u8, f32, f32)];
type PercPat = &'static [(Ins, u8, f32)];

// Bass.
const B_WHOLE: BassPat = &[(0, ROOT, 15.0, 0.8)];
const B_HALF: BassPat = &[(0, ROOT, 7.0, 0.9), (8, FIFTH, 7.0, 0.75)];
const B_FOLK: BassPat = &[
    (0, ROOT, 6.0, 0.9),
    (8, FIFTH, 4.0, 0.75),
    (14, APPR, 2.0, 0.6),
];
const B_WALK: BassPat = &[
    (0, ROOT, 3.5, 0.9),
    (4, THIRD, 3.5, 0.7),
    (8, FIFTH, 3.5, 0.8),
    (12, APPR, 3.5, 0.7),
];
const B_WALTZ: BassPat = &[(0, ROOT, 3.5, 0.9)];
const B_WALTZ2: BassPat = &[(0, ROOT, 3.5, 0.9), (8, FIFTH, 3.5, 0.55)];
const B_68: BassPat = &[(0, ROOT, 5.0, 0.9), (6, FIFTH, 5.0, 0.7)];
const B_68_HELD: BassPat = &[(0, ROOT, 11.0, 0.8)];
const B_EIGHTS: BassPat = &[
    (0, ROOT, 1.6, 0.95),
    (2, ROOT, 1.6, 0.65),
    (4, ROOT, 1.6, 0.75),
    (6, OCT, 1.6, 0.7),
    (8, ROOT, 1.6, 0.85),
    (10, ROOT, 1.6, 0.65),
    (12, ROOT, 1.6, 0.75),
    (14, APPR, 1.6, 0.7),
];
const B_332: BassPat = &[
    (0, ROOT, 2.6, 0.95),
    (3, ROOT, 2.6, 0.7),
    (6, ROOT, 1.6, 0.75),
    (8, ROOT, 2.6, 0.85),
    (11, ROOT, 2.6, 0.7),
    (14, APPR, 1.6, 0.75),
];
const B_CHIP: BassPat = &[
    (0, ROOT, 1.4, 0.9),
    (2, OCT, 1.2, 0.7),
    (4, ROOT, 1.4, 0.8),
    (6, OCT, 1.2, 0.7),
    (8, FIFTH, 1.4, 0.85),
    (10, OCT, 1.2, 0.7),
    (12, ROOT, 1.4, 0.8),
    (14, APPR, 1.2, 0.75),
];
const B_CHIP_CALM: BassPat = &[
    (0, ROOT, 3.5, 0.85),
    (6, FIFTH, 1.5, 0.6),
    (8, OCT, 3.5, 0.75),
    (14, APPR, 1.5, 0.6),
];

// Strums (step, downstroke, velocity).
const S_CALM: &[(u8, bool, f32)] = &[(0, true, 0.6), (8, true, 0.5)];
const S_FOLK: &[(u8, bool, f32)] = &[
    (0, true, 0.7),
    (4, true, 0.55),
    (6, false, 0.45),
    (10, false, 0.45),
    (12, true, 0.6),
    (14, false, 0.45),
];
const S_BUSY: &[(u8, bool, f32)] = &[
    (0, true, 0.75),
    (2, false, 0.4),
    (4, true, 0.6),
    (6, false, 0.45),
    (8, true, 0.65),
    (10, false, 0.45),
    (12, true, 0.6),
    (14, false, 0.5),
];
const S_WALTZ: &[(u8, bool, f32)] = &[(4, true, 0.45), (8, true, 0.4)];

// Arpeggios (step, index into the spread voicing, velocity).
const A_TRAVIS: &[(u8, u8, f32)] = &[
    (0, 0, 0.7),
    (2, 3, 0.45),
    (4, 2, 0.55),
    (6, 4, 0.45),
    (8, 1, 0.6),
    (10, 3, 0.45),
    (12, 2, 0.5),
    (14, 4, 0.45),
];
const A_ROLL: &[(u8, u8, f32)] = &[
    (0, 0, 0.6),
    (2, 1, 0.45),
    (4, 2, 0.5),
    (6, 3, 0.45),
    (8, 4, 0.55),
    (10, 5, 0.45),
    (12, 4, 0.5),
    (14, 3, 0.42),
];
const A_SLOW: &[(u8, u8, f32)] = &[(0, 0, 0.55), (4, 2, 0.42), (8, 4, 0.48), (12, 3, 0.4)];
const A_SPARK: &[(u8, u8, f32)] = &[(6, 5, 0.32), (10, 4, 0.26), (14, 3, 0.28)];
const A_68: &[(u8, u8, f32)] = &[
    (0, 0, 0.6),
    (2, 2, 0.42),
    (4, 3, 0.45),
    (6, 4, 0.52),
    (8, 3, 0.42),
    (10, 2, 0.4),
];
const A_68_SLOW: &[(u8, u8, f32)] = &[(0, 0, 0.55), (4, 3, 0.4), (6, 4, 0.45)];
const A_WALTZ: &[(u8, u8, f32)] = &[
    (0, 0, 0.55),
    (2, 2, 0.4),
    (4, 3, 0.42),
    (6, 4, 0.4),
    (8, 3, 0.4),
    (10, 2, 0.38),
];
const A_WALTZ_SLOW: &[(u8, u8, f32)] = &[(0, 0, 0.5), (4, 2, 0.38), (8, 3, 0.38)];
const A_CHIP: &[(u8, u8, f32)] = &[(0, 1, 0.7), (4, 1, 0.55), (8, 1, 0.6), (12, 1, 0.55)];

// Chords (step, velocity, length in steps).
const K_WALTZ: &[(u8, f32, u8)] = &[(4, 0.45, 2), (8, 0.4, 2)];
const K_HALF: &[(u8, f32, u8)] = &[(0, 0.55, 8), (8, 0.45, 8)];
const K_OSTINATO: &[(u8, f32, u8)] = &[
    (0, 0.8, 1),
    (2, 0.5, 1),
    (4, 0.6, 1),
    (6, 0.75, 1),
    (8, 0.55, 1),
    (10, 0.65, 1),
    (12, 0.75, 1),
    (14, 0.55, 1),
];
const K_OST16: &[(u8, f32, u8)] = &[
    (0, 0.85, 1),
    (1, 0.4, 1),
    (2, 0.5, 1),
    (3, 0.75, 1),
    (4, 0.45, 1),
    (5, 0.5, 1),
    (6, 0.75, 1),
    (7, 0.45, 1),
    (8, 0.8, 1),
    (9, 0.4, 1),
    (10, 0.5, 1),
    (11, 0.75, 1),
    (12, 0.45, 1),
    (13, 0.5, 1),
    (14, 0.7, 1),
    (15, 0.5, 1),
];
const K_CHIP: &[(u8, f32, u8)] = &[(0, 0.6, 7), (8, 0.55, 7)];

// Percussion.
const P_SHAKER_SOFT: PercPat = &[
    (Shaker, 2, 0.32),
    (Shaker, 6, 0.3),
    (Shaker, 10, 0.32),
    (Shaker, 14, 0.3),
];
const P_SHAKER_8: PercPat = &[
    (Shaker, 0, 0.3),
    (Shaker, 2, 0.5),
    (Shaker, 4, 0.3),
    (Shaker, 6, 0.5),
    (Shaker, 8, 0.3),
    (Shaker, 10, 0.5),
    (Shaker, 12, 0.3),
    (Shaker, 14, 0.5),
];
const P_CAJON: PercPat = &[
    (Kick, 0, 0.85),
    (Slap, 4, 0.6),
    (Kick, 8, 0.7),
    (Kick, 10, 0.45),
    (Slap, 12, 0.65),
];
const P_CAJON_SOFT: PercPat = &[(Kick, 0, 0.6), (Slap, 8, 0.35)];
const P_TAMB: PercPat = &[
    (Tambourine, 4, 0.5),
    (Tambourine, 12, 0.55),
    (Tambourine, 14, 0.25),
];
const P_WALTZ: PercPat = &[(Kick, 0, 0.55), (Shaker, 4, 0.35), (Shaker, 8, 0.3)];
const P_WALTZ_TAMB: PercPat = &[(Tambourine, 4, 0.35), (Tambourine, 8, 0.3)];
const P_FRAME_44: PercPat = &[
    (FrameLow, 0, 0.6),
    (FrameHigh, 6, 0.3),
    (FrameLow, 10, 0.45),
];
const P_BODHRAN: PercPat = &[
    (FrameLow, 0, 0.8),
    (FrameHigh, 2, 0.35),
    (FrameHigh, 4, 0.45),
    (FrameLow, 6, 0.65),
    (FrameHigh, 8, 0.35),
    (FrameHigh, 10, 0.5),
];
const P_BODHRAN_SOFT: PercPat = &[(FrameLow, 0, 0.6), (FrameLow, 6, 0.45)];
const P_68_TAMB: PercPat = &[(Tambourine, 6, 0.4), (Shaker, 2, 0.3), (Shaker, 8, 0.3)];
const P_68_BIG: PercPat = &[(BigDrum, 0, 0.6)];
const P_BIG_SLOW: PercPat = &[(BigDrum, 0, 0.55)];
const P_ACTION1: PercPat = &[(BigDrum, 0, 0.9), (BigDrum, 8, 0.6)];
const P_ACTION2: PercPat = &[
    (BigDrum, 0, 1.0),
    (Tom, 6, 0.55),
    (BigDrum, 10, 0.7),
    (Tom, 12, 0.6),
    (Tom, 14, 0.45),
];
const P_ACTION3: PercPat = &[
    (BigDrum, 0, 1.0),
    (BigDrum, 3, 0.6),
    (Tom, 6, 0.6),
    (BigDrum, 8, 0.85),
    (BigDrum, 10, 0.6),
    (Tom, 12, 0.7),
    (Tom, 13, 0.5),
    (Tom, 14, 0.6),
    (Tom, 15, 0.75),
];
const P_ACTION_DRIVE: PercPat = &[
    (Shaker, 0, 0.35),
    (Shaker, 2, 0.55),
    (Shaker, 4, 0.35),
    (Shaker, 6, 0.55),
    (Shaker, 8, 0.35),
    (Shaker, 10, 0.55),
    (Shaker, 12, 0.35),
    (Shaker, 14, 0.55),
];
const P_TITLE: PercPat = &[(BigDrum, 0, 0.45), (BigDrum, 10, 0.3)];
const P_CHIP_HAT: PercPat = &[
    (ChipHat, 2, 0.5),
    (ChipHat, 6, 0.5),
    (ChipHat, 10, 0.5),
    (ChipHat, 14, 0.5),
];
const P_CHIP_BEAT: PercPat = &[
    (ChipKick, 0, 1.0),
    (ChipSnare, 4, 0.9),
    (ChipKick, 8, 1.0),
    (ChipKick, 10, 0.8),
    (ChipSnare, 12, 0.9),
];
const P_CHIP_BEAT2: PercPat = &[
    (ChipKick, 0, 1.0),
    (ChipHat, 2, 0.5),
    (ChipSnare, 4, 0.9),
    (ChipHat, 6, 0.5),
    (ChipKick, 8, 1.0),
    (ChipKick, 10, 0.8),
    (ChipSnare, 12, 0.9),
    (ChipSnare, 14, 0.7),
    (ChipSnare, 15, 0.8),
];

const HEART: &[(u8, f32)] = &[(0, 0.55), (3, 0.35)];
const HEART_FAST: &[(u8, f32)] = &[(0, 0.6), (3, 0.4), (8, 0.55), (11, 0.4)];

/// Levels by tier: busier arrangements carry more instruments.
fn lvl(a: &Arr, l: [f32; 4]) -> f32 {
    l[a.tier as usize]
}

// ---------------------------------------------------------------------------------------------
// Cozy village / farming day
// ---------------------------------------------------------------------------------------------

/// A cozy village: a nylon guitar, a ukulele, an accordion and a bamboo flute, plucked bass,
/// cajon, shaker and tambourine. Morning picks and the flute sings; day strums and the
/// accordion leads with the flute answering; evening is a waltz; night a lullaby on celesta
/// and harp. Indoors is closer and drier.
pub struct Cozy;

impl Style for Cozy {
    const GAIN: f32 = 0.9;
    const NAME: &'static str = "cozy_music";
    const DOC: &'static str = "Endless cozy village / farming-day music on a nylon guitar, ukulele, accordion, bamboo flute and plucked bass, with cajon, shaker and tambourine. \
        Morning picks and the flute sings, the day strums with the accordion leading, evening is a waltz, night a celesta lullaby. \
        Inputs: intensity (layers), danger, mood, energy, time_of_day, underground (indoors), variation; stings via trigger(). Changes land on the bar.";
    const BPM: f32 = 100.0;
    const SWING: f32 = 0.35;
    const MOOD: f32 = 0.05;
    const HALL: (f32, f32, f32) = (0.6, 1.1, 0.6);

    fn metre(a: &Arr) -> Metre {
        match a.daypart {
            EVENING | NIGHT => THREE,
            _ => FOUR,
        }
    }

    fn tempo(a: &Arr) -> f32 {
        match a.daypart {
            NIGHT => 0.78,
            MORNING => 0.9,
            EVENING => 1.25,
            _ => 1.0,
        }
    }

    fn orch(a: &Arr) -> Orch {
        let t = a.tier;
        let mut o = Orch {
            sting: (Flute, Guitar, Kick),
            room: if a.under { 0.6 } else { 1.0 },
            ..Orch::default()
        };
        match a.daypart {
            MORNING => {
                o.lead = [
                    Some((Flute, 1)),
                    Some((Flute, 1)),
                    Some((Accordion, 1)),
                    Some((Flute, 1)),
                ];
                o.density = 1;
                o.thin = t == 0;
                o.comp = Some((
                    Guitar,
                    Comp::Arp {
                        pat: if t == 0 { A_SLOW } else { A_TRAVIS },
                        lo: 40,
                        hi: 69,
                    },
                ));
                o.bass = (t >= 1).then_some((Bass, B_HALF));
                o.pad = (t <= 1).then_some((Pad, 3, 2, 52, 70));
                o.counter = (t >= 2).then_some((Accordion, Counter::Guide, 0));
                o.perc = [
                    if t >= 1 { P_SHAKER_SOFT } else { NONE_PERC },
                    if t >= 2 { P_CAJON_SOFT } else { NONE_PERC },
                    if t >= 3 { P_TAMB } else { NONE_PERC },
                ];
                o.level = lvl(a, [1.25, 1.0, 0.9, 0.82]);
            }
            DAY => {
                o.lead = [
                    Some((Accordion, 1)),
                    Some((Flute, 1)),
                    Some((Accordion, 1)),
                    Some((Flute, 1)),
                ];
                o.density = 1;
                o.thin = t == 0;
                o.ornament = a.energy == 2 || t == 3;
                o.comp = Some((
                    Ukulele,
                    Comp::Strum {
                        pat: [S_CALM, S_FOLK, S_FOLK, S_BUSY][t as usize],
                        strings: 4,
                        lo: 60,
                        hi: 76,
                    },
                ));
                o.comp2 = (t >= 2).then_some((
                    Guitar,
                    Comp::Arp {
                        pat: A_TRAVIS,
                        lo: 40,
                        hi: 67,
                    },
                ));
                o.bass = (t >= 1).then_some((Bass, if t >= 3 { B_WALK } else { B_FOLK }));
                o.pad = (t == 0).then_some((Pad, 3, 0, 52, 70));
                o.counter = (t >= 3).then_some((Flute, Counter::Thirds, 0));
                o.perc = [
                    if t >= 1 { P_SHAKER_8 } else { NONE_PERC },
                    if t >= 2 { P_CAJON } else { NONE_PERC },
                    if t >= 3 { P_TAMB } else { NONE_PERC },
                ];
                o.ghost = (t >= 2).then_some((Slap, 0.12, 0.18));
                o.level = lvl(a, [1.15, 0.92, 0.8, 0.72]);
            }
            EVENING => {
                // A waltz: oom (bass) pah pah (accordion chords).
                o.lead = [
                    Some((Accordion, 1)),
                    Some((Accordion, 1)),
                    Some((Flute, 1)),
                    Some((Accordion, 1)),
                ];
                o.density = 1;
                o.thin = t == 0;
                o.comp = Some((
                    Guitar,
                    match t {
                        0 => Comp::Arp {
                            pat: A_WALTZ_SLOW,
                            lo: 40,
                            hi: 67,
                        },
                        3 => Comp::Strum {
                            pat: S_WALTZ,
                            strings: 5,
                            lo: 45,
                            hi: 67,
                        },
                        _ => Comp::Arp {
                            pat: A_WALTZ,
                            lo: 40,
                            hi: 67,
                        },
                    },
                ));
                o.comp2 = (t >= 2).then_some((
                    Accordion,
                    Comp::Block {
                        pat: K_WALTZ,
                        voices: 3,
                        lo: 55,
                        hi: 70,
                    },
                ));
                o.bass = (t >= 1).then_some((Bass, if t >= 3 { B_WALTZ2 } else { B_WALTZ }));
                o.pad = (t <= 1).then_some((Pad, 3, 1, 52, 70));
                o.perc = [
                    if t >= 2 { P_WALTZ } else { NONE_PERC },
                    if t >= 3 { P_WALTZ_TAMB } else { NONE_PERC },
                    NONE_PERC,
                ];
                o.level = lvl(a, [1.15, 0.95, 0.85, 0.78]);
            }
            _ => {
                // Night: a lullaby.
                o.lead = [
                    Some((Celesta, 2)),
                    Some((Celesta, 2)),
                    Some((Flute, 1)),
                    Some((Celesta, 2)),
                ];
                o.density = 0;
                o.comp = Some((
                    Harp,
                    Comp::Arp {
                        pat: if t >= 2 { A_WALTZ } else { A_WALTZ_SLOW },
                        lo: 43,
                        hi: 72,
                    },
                ));
                o.bass = (t >= 2).then_some((Bass, B_WALTZ));
                o.pad = Some((Pad, 3, 2, 52, 70));
                o.perc = [
                    if t >= 3 { P_WALTZ } else { NONE_PERC },
                    NONE_PERC,
                    NONE_PERC,
                ];
                o.level = lvl(a, [1.3, 1.15, 1.0, 0.9]);
                o.sting = (Celesta, Harp, FrameLow);
            }
        }
        if a.under {
            // Indoors: the percussion stays outside but for the cajon, softly.
            o.perc[2] = NONE_PERC;
            o.ghost = None;
        }
        if a.danger >= 1 {
            o.drone = a.danger >= 2;
            o.trem = (a.danger >= 2).then_some((50, 66));
            o.perc[2] = NONE_PERC;
        }
        o
    }

    fn presets() -> Vec<(&'static str, MusicParams)> {
        vec![
            (
                "Morning",
                preset(|p| (p.daypart, p.key, p.seed) = (2.0, 7.0, 3.0)),
            ),
            (
                "Day",
                preset(|p| (p.daypart, p.key, p.seed, p.scene_intensity) = (3.0, 7.0, 1.0, 0.45)),
            ),
            (
                "Market",
                preset(|p| {
                    (p.daypart, p.key, p.seed, p.scene_intensity, p.scene_energy) =
                        (3.0, 2.0, 12.0, 0.8, 0.25)
                }),
            ),
            (
                "Evening",
                preset(|p| (p.daypart, p.key, p.seed, p.scene_intensity) = (4.0, 5.0, 5.0, 0.3)),
            ),
            (
                "Night",
                preset(|p| (p.daypart, p.key, p.seed) = (1.0, 0.0, 7.0)),
            ),
            (
                "Indoors",
                preset(|p| {
                    (p.daypart, p.key, p.seed, p.scene_underground, p.room) =
                        (3.0, 7.0, 9.0, 1.0, 0.6)
                }),
            ),
            (
                "Rainy day",
                preset(|p| (p.daypart, p.key, p.seed, p.scene_mood) = (3.0, 9.0, 4.0, -0.25)),
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Calm exploration
// ---------------------------------------------------------------------------------------------

/// Calm exploration: pads, a sparse felt-piano melody answered by the celesta, a slow harp,
/// strings and a soft choir; a frame-drum heartbeat at the top. Caves are bare and long.
pub struct Explore;

impl Style for Explore {
    const GAIN: f32 = 1.0;
    const NAME: &'static str = "explore_music";
    const DOC: &'static str = "Endless calm exploration music: soft pads, a sparse felt-piano melody answered by celesta, a slow harp, strings and a soft choir, \
        a frame-drum pulse at the highest intensity. Mood runs from Lydian wonder to Aeolian; danger brings a drone and tremolo strings; underground is a bare cave with a long echo. Changes land on the bar.";
    const BPM: f32 = 72.0;
    const SWING: f32 = 0.0;
    const MOOD: f32 = 0.08;
    const LYDIAN: bool = true;
    const HALL: (f32, f32, f32) = (1.6, 2.8, 0.45);

    fn metre(_a: &Arr) -> Metre {
        FOUR
    }

    fn tempo(a: &Arr) -> f32 {
        if a.under {
            0.85
        } else {
            1.0
        }
    }

    fn orch(a: &Arr) -> Orch {
        let t = a.tier;
        let night = a.daypart == NIGHT;
        let mut o = Orch {
            sting: (Celesta, Harp, FrameLow),
            room: 1.3,
            ..Orch::default()
        };
        o.lead = [
            Some((Piano, 1)),
            Some((Piano, 1)),
            Some((Celesta, 1)),
            Some((Piano, 1)),
        ];
        o.density = 0;
        o.thin = t == 0;
        o.pad = Some((Pad, 4, 2, 50, 72));
        o.comp = (t >= 1).then_some((
            Harp,
            Comp::Arp {
                pat: if t >= 3 { A_ROLL } else { A_SLOW },
                lo: 43,
                hi: 79,
            },
        ));
        o.comp2 = (t >= 2 && !night).then_some((
            Celesta,
            Comp::Arp {
                pat: A_SPARK,
                lo: 67,
                hi: 96,
            },
        ));
        o.bass = (t >= 1).then_some((LowStrings, B_WHOLE));
        o.counter = (t >= 2).then_some((Strings, Counter::Guide, 0));
        o.perc = [
            if t >= 3 { P_FRAME_44 } else { NONE_PERC },
            if t >= 3 && !night {
                P_SHAKER_SOFT
            } else {
                NONE_PERC
            },
            NONE_PERC,
        ];
        if t >= 2 {
            o.lead[2] = Some((Choir, 1));
        }
        o.level = lvl(a, [1.25, 1.05, 0.95, 0.85]);
        if night {
            o.lead[1] = None;
            o.level *= 0.85;
        }
        if a.under {
            // A cave: the melody on celesta, harp and pad, a long echo.
            o.lead = [
                Some((Celesta, 1)),
                None,
                Some((Celesta, 1)),
                Some((Harp, 1)),
            ];
            o.comp = (t >= 1).then_some((
                Harp,
                Comp::Arp {
                    pat: A_SLOW,
                    lo: 43,
                    hi: 72,
                },
            ));
            o.comp2 = None;
            o.counter = None;
            o.perc = [
                if t >= 2 { P_BIG_SLOW } else { NONE_PERC },
                NONE_PERC,
                NONE_PERC,
            ];
            o.room = 1.6;
        }
        if a.danger >= 1 {
            o.drone = true;
            o.trem = Some((52, 70));
            o.pulse = (a.danger >= 2).then_some((BigDrum, HEART));
            o.comp2 = None;
        }
        o
    }

    fn presets() -> Vec<(&'static str, MusicParams)> {
        vec![
            (
                "Meadow",
                preset(|p| (p.key, p.seed, p.scene_intensity) = (2.0, 2.0, 0.3)),
            ),
            (
                "Wonder",
                preset(|p| {
                    (p.key, p.seed, p.scene_mood, p.scene_intensity) = (4.0, 6.0, 0.35, 0.55)
                }),
            ),
            (
                "Ruins",
                preset(|p| (p.key, p.seed, p.scene_mood) = (9.0, 8.0, -0.3)),
            ),
            (
                "Night",
                preset(|p| (p.key, p.seed, p.daypart) = (5.0, 4.0, 1.0)),
            ),
            (
                "Cave",
                preset(|p| {
                    (p.key, p.seed, p.scene_underground, p.scene_mood) = (2.0, 5.0, 1.0, -0.2)
                }),
            ),
            (
                "Journey",
                preset(|p| {
                    (p.key, p.seed, p.scene_intensity, p.scene_energy) = (7.0, 11.0, 0.85, 0.15)
                }),
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Tension / danger and action
// ---------------------------------------------------------------------------------------------

/// Tension to action: at the bottom a drone, tremolo strings and a heartbeat; then a staccato
/// string ostinato over a driving low-string bass, big drums and toms, a soaring string
/// melody, the choir, risers into each phrase at the top.
pub struct Action;

impl Style for Action {
    const GAIN: f32 = 0.8;
    const NAME: &'static str = "action_music";
    const DOC: &'static str = "Endless tension-to-action music: from a drone, tremolo strings and a heartbeat (calm) to a staccato string ostinato, driving low strings, \
        big drums and toms, a soaring string melody and choir (full), with risers into each phrase at the top. Minor by default (mood brightens it heroic); \
        danger turns it Phrygian. Changes land on the bar.";
    const BPM: f32 = 124.0;
    const SWING: f32 = 0.0;
    const MOOD: f32 = -0.25;
    const HALL: (f32, f32, f32) = (1.3, 2.0, 0.5);

    fn metre(_a: &Arr) -> Metre {
        FOUR
    }

    fn tempo(a: &Arr) -> f32 {
        [0.92, 1.0, 1.0, 1.06][a.tier as usize]
    }

    fn orch(a: &Arr) -> Orch {
        let t = a.tier;
        let mut o = Orch {
            sting: (Strings, StringsShort, BigDrum),
            room: 1.0,
            ..Orch::default()
        };
        match t {
            0 => {
                o.lead = [Some((Piano, 0)), None, Some((Piano, 0)), None];
                o.density = 0;
                o.thin = true;
                o.drone = true;
                o.trem = Some((55, 74));
                o.bass = Some((LowStrings, B_WHOLE));
                o.pulse = Some((BigDrum, if a.danger >= 2 { HEART_FAST } else { HEART }));
                o.level = 1.4;
            }
            1 => {
                o.lead = [None, None, Some((Strings, 1)), None];
                o.density = 1;
                o.comp = Some((
                    StringsShort,
                    Comp::Block {
                        pat: K_OSTINATO,
                        voices: 2,
                        lo: 50,
                        hi: 64,
                    },
                ));
                o.bass = Some((LowStrings, B_332));
                o.pad = Some((Strings, 3, 0, 55, 72));
                o.perc = [P_ACTION1, NONE_PERC, NONE_PERC];
                o.drone = a.danger >= 1;
                o.level = 1.1;
            }
            2 => {
                o.lead = [
                    Some((Strings, 1)),
                    Some((Strings, 1)),
                    Some((Choir, 1)),
                    Some((Strings, 1)),
                ];
                o.density = 1;
                o.comp = Some((
                    StringsShort,
                    Comp::Block {
                        pat: K_OSTINATO,
                        voices: 3,
                        lo: 50,
                        hi: 66,
                    },
                ));
                o.bass = Some((LowStrings, B_EIGHTS));
                o.pad = Some((Choir, 3, 0, 55, 72));
                o.perc = [P_ACTION2, P_ACTION_DRIVE, NONE_PERC];
                o.counter = Some((LowStrings, Counter::Guide, 0));
                o.level = 0.92;
            }
            _ => {
                o.lead = [
                    Some((Strings, 1)),
                    Some((Strings, 1)),
                    Some((Choir, 1)),
                    Some((Strings, 1)),
                ];
                o.density = 1;
                o.ornament = true;
                o.comp = Some((
                    StringsShort,
                    Comp::Block {
                        pat: K_OST16,
                        voices: 2,
                        lo: 50,
                        hi: 64,
                    },
                ));
                o.bass = Some((LowStrings, B_EIGHTS));
                o.pad = Some((Choir, 4, 0, 55, 74));
                o.perc = [P_ACTION3, P_ACTION_DRIVE, NONE_PERC];
                o.counter = Some((Strings, Counter::Thirds, 0));
                o.riser = true;
                o.level = 0.82;
            }
        }
        if a.danger >= 1 && t > 0 {
            o.trem = Some((62, 79));
        }
        if a.danger >= 2 {
            o.drone = true;
        }
        if a.under {
            o.room = 1.4;
        }
        o
    }

    fn presets() -> Vec<(&'static str, MusicParams)> {
        vec![
            (
                "Tension",
                preset(|p| (p.key, p.seed, p.scene_danger) = (2.0, 3.0, 0.4)),
            ),
            (
                "Action",
                preset(|p| (p.key, p.seed, p.scene_intensity) = (2.0, 3.0, 0.6)),
            ),
            (
                "Boss",
                preset(|p| {
                    (
                        p.key,
                        p.seed,
                        p.scene_intensity,
                        p.scene_danger,
                        p.scene_energy,
                    ) = (4.0, 13.0, 0.9, 0.8, 0.2)
                }),
            ),
            (
                "Heroic",
                preset(|p| {
                    (p.key, p.seed, p.scene_intensity, p.scene_mood) = (10.0, 21.0, 0.7, 0.35)
                }),
            ),
            (
                "Stealth",
                preset(|p| (p.key, p.seed, p.scene_danger, p.scene_energy) = (9.0, 5.0, 0.3, -0.3)),
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Fantasy / RPG
// ---------------------------------------------------------------------------------------------

/// A fantasy overworld in 6/8: rolling harp, strings, a flute and choir melody, bodhran (frame
/// drum) and low strings; a dungeon in slow 4/4: choir "oo", low harp, celesta drips, a drone
/// and a distant big drum.
pub struct Fantasy;

impl Style for Fantasy {
    const GAIN: f32 = 0.88;
    const NAME: &'static str = "fantasy_music";
    const DOC: &'static str = "Endless fantasy / RPG music. Overworld (6/8): rolling harp, strings, a flute and choir melody, frame drum (bodhran) and low strings. \
        Dungeon (underground: slow 4/4): choir, low harp, celesta drips, a drone and a distant big drum. Intensity adds layers, danger darkens and brings tremolo strings. \
        Changes land on the bar; the dungeon starts at the next phrase.";
    const BPM: f32 = 66.0;
    const SWING: f32 = 0.0;
    const MOOD: f32 = 0.0;
    const HALL: (f32, f32, f32) = (1.5, 2.4, 0.45);

    fn mood_shift(under: bool) -> f32 {
        if under {
            -0.2
        } else {
            0.0
        }
    }

    fn metre(a: &Arr) -> Metre {
        if a.under {
            FOUR
        } else {
            SIX_EIGHT
        }
    }

    fn tempo(a: &Arr) -> f32 {
        // A 6/8 beat is a dotted quarter; the dungeon walks in quarters, slowly.
        if a.under {
            1.0
        } else {
            1.0 + 0.04 * a.tier as f32
        }
    }

    fn orch(a: &Arr) -> Orch {
        let t = a.tier;
        let mut o = Orch {
            sting: (Flute, Harp, BigDrum),
            room: 1.1,
            ..Orch::default()
        };
        if a.under {
            o.lead = [
                Some((Choir, 1)),
                Some((Celesta, 1)),
                Some((Choir, 1)),
                Some((Harp, 1)),
            ];
            o.density = 0;
            o.thin = t == 0;
            o.pad = Some((Choir, 3, 0, 50, 67));
            o.comp = (t >= 1).then_some((
                Harp,
                Comp::Arp {
                    pat: A_SLOW,
                    lo: 38,
                    hi: 67,
                },
            ));
            o.comp2 = (t >= 2).then_some((
                Celesta,
                Comp::Arp {
                    pat: A_SPARK,
                    lo: 67,
                    hi: 91,
                },
            ));
            o.bass = (t >= 1).then_some((LowStrings, B_WHOLE));
            o.drone = true;
            o.perc = [
                if t >= 2 { P_BIG_SLOW } else { NONE_PERC },
                if t >= 3 { P_FRAME_44 } else { NONE_PERC },
                NONE_PERC,
            ];
            o.pulse = (t >= 3 || a.danger >= 2).then_some((BigDrum, HEART));
            o.counter = (t >= 3).then_some((Strings, Counter::Guide, 0));
            o.room = 1.5;
            o.level = lvl(a, [1.35, 1.15, 1.0, 0.9]);
            o.sting = (Celesta, Harp, BigDrum);
        } else {
            o.lead = [
                Some((Flute, 1)),
                Some((Strings, 1)),
                Some((Flute, 1)),
                Some((Strings, 1)),
            ];
            o.density = 1;
            o.thin = t == 0;
            o.ornament = t == 3;
            o.comp = Some((
                Harp,
                Comp::Arp {
                    pat: if t == 0 { A_68_SLOW } else { A_68 },
                    lo: 43,
                    hi: 79,
                },
            ));
            o.pad = Some((Strings, 3, 0, 52, 70));
            o.bass = (t >= 1).then_some((LowStrings, if t >= 2 { B_68 } else { B_68_HELD }));
            o.counter = (t >= 2).then_some((Strings, Counter::Guide, 0));
            o.perc = [
                if t >= 1 {
                    if t >= 2 {
                        P_BODHRAN
                    } else {
                        P_BODHRAN_SOFT
                    }
                } else {
                    NONE_PERC
                },
                if t >= 3 { P_68_TAMB } else { NONE_PERC },
                if t >= 3 { P_68_BIG } else { NONE_PERC },
            ];
            if t >= 2 {
                o.lead[2] = Some((Choir, 1));
                o.pad = Some((Choir, 3, 0, 52, 70));
            }
            o.riser = false;
            o.level = lvl(a, [1.2, 1.0, 0.88, 0.8]);
            if a.daypart == NIGHT {
                o.lead[1] = Some((Harp, 1));
                o.perc[1] = NONE_PERC;
                o.level *= 0.85;
            }
        }
        if a.danger >= 1 {
            o.trem = Some((55, 74));
            o.drone = true;
            if !a.under && a.danger >= 2 {
                o.perc[2] = P_68_BIG;
            }
        }
        o
    }

    fn presets() -> Vec<(&'static str, MusicParams)> {
        vec![
            (
                "Overworld",
                preset(|p| (p.key, p.seed, p.scene_intensity) = (2.0, 4.0, 0.4)),
            ),
            (
                "Village",
                preset(|p| (p.key, p.seed, p.scene_intensity, p.scene_mood) = (7.0, 9.0, 0.3, 0.2)),
            ),
            (
                "Journey",
                preset(|p| {
                    (p.key, p.seed, p.scene_intensity, p.scene_energy) = (2.0, 4.0, 0.8, 0.2)
                }),
            ),
            (
                "Dungeon",
                preset(|p| {
                    (p.key, p.seed, p.scene_underground, p.scene_mood) = (4.0, 6.0, 1.0, -0.35)
                }),
            ),
            (
                "Deep dungeon",
                preset(|p| {
                    (
                        p.key,
                        p.seed,
                        p.scene_underground,
                        p.scene_mood,
                        p.scene_danger,
                        p.scene_intensity,
                    ) = (4.0, 6.0, 1.0, -0.35, 0.5, 0.6)
                }),
            ),
            (
                "Night",
                preset(|p| (p.key, p.seed, p.daypart, p.scene_mood) = (9.0, 2.0, 1.0, -0.1)),
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Menu / title
// ---------------------------------------------------------------------------------------------

/// A title theme: a felt-piano melody answered by strings, harp arpeggios, a celesta sparkle,
/// low strings and soft timpani-like drums; the choir joins at the top. A loop that never ends.
pub struct Title;

impl Style for Title {
    const GAIN: f32 = 0.82;
    const NAME: &'static str = "title_music";
    const DOC: &'static str = "Endless menu / title theme: a felt-piano melody answered by strings, harp arpeggios, celesta sparkle, low strings and soft big drums; \
        the choir joins at the top. Intensity 0 is the quiet pause-menu loop. Changes land on the bar.";
    const BPM: f32 = 84.0;
    const SWING: f32 = 0.0;
    const MOOD: f32 = 0.12;
    const HALL: (f32, f32, f32) = (1.4, 2.2, 0.45);

    fn metre(_a: &Arr) -> Metre {
        FOUR
    }

    fn orch(a: &Arr) -> Orch {
        let t = a.tier;
        let mut o = Orch {
            sting: (Piano, Harp, BigDrum),
            room: 1.1,
            ..Orch::default()
        };
        o.lead = [
            Some((Piano, 1)),
            Some((Strings, 1)),
            Some((Piano, 1)),
            Some((Strings, 1)),
        ];
        o.density = 1;
        o.thin = t == 0;
        o.pad = Some((Strings, 4, if t == 0 { 2 } else { 0 }, 52, 72));
        o.comp = Some((
            Harp,
            Comp::Arp {
                pat: if t <= 1 { A_SLOW } else { A_ROLL },
                lo: 43,
                hi: 79,
            },
        ));
        o.comp2 = (t >= 1).then_some((
            Piano,
            Comp::Block {
                pat: K_HALF,
                voices: 3,
                lo: 48,
                hi: 64,
            },
        ));
        o.bass = (t >= 1).then_some((LowStrings, if t >= 2 { B_HALF } else { B_WHOLE }));
        o.counter = (t >= 2).then_some((Celesta, Counter::Thirds, 1));
        o.perc = [
            if t >= 2 { P_TITLE } else { NONE_PERC },
            if t >= 3 { P_SHAKER_SOFT } else { NONE_PERC },
            NONE_PERC,
        ];
        if t >= 3 {
            o.lead[2] = Some((Choir, 1));
            o.riser = true;
        }
        o.level = lvl(a, [1.2, 1.0, 0.9, 0.8]);
        if a.danger >= 1 {
            o.trem = Some((60, 76));
            o.drone = a.danger >= 2;
        }
        o
    }

    fn presets() -> Vec<(&'static str, MusicParams)> {
        vec![
            (
                "Title",
                preset(|p| (p.key, p.seed, p.scene_intensity) = (3.0, 11.0, 0.55)),
            ),
            (
                "Pause",
                preset(|p| (p.key, p.seed, p.scene_intensity, p.gain) = (3.0, 11.0, 0.0, 0.8)),
            ),
            (
                "Epic title",
                preset(|p| {
                    (p.key, p.seed, p.scene_intensity, p.scene_mood) = (2.0, 17.0, 0.9, -0.2)
                }),
            ),
            (
                "Credits",
                preset(|p| {
                    (p.key, p.seed, p.scene_intensity, p.scene_energy) = (7.0, 23.0, 0.35, -0.2)
                }),
            ),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Chiptune
// ---------------------------------------------------------------------------------------------

/// Chiptune on the SID chip: a pulse-width-swept lead with vibrato, a plucky pulse bass, and a
/// third voice that arpeggiates the chords and plays the drums from waveform tables.
pub struct Chip;

impl Style for Chip {
    const GAIN: f32 = 0.33;
    const NAME: &'static str = "chip_music";
    const DOC: &'static str = "Endless chiptune on the modelled SID chip (C64 style): a pulse lead with PWM and vibrato, a plucky pulse bass, and one voice for the chords \
        (50 Hz arpeggios) and drums (noise and pulse tables), as a C64 music player drives it. Intensity adds the bass and the drums; danger and mood go minor. Changes land on the bar.";
    const BPM: f32 = 132.0;
    const SWING: f32 = 0.0;
    const CHIP: bool = true;
    const HALL: (f32, f32, f32) = (0.5, 0.6, 0.6);

    fn metre(_a: &Arr) -> Metre {
        FOUR
    }

    fn orch(a: &Arr) -> Orch {
        let t = a.tier;
        let mut o = Orch {
            sting: (ChipLead, ChipArp, ChipKick),
            room: 0.3,
            ..Orch::default()
        };
        o.lead = [
            Some((ChipLead, 1)),
            Some((ChipLead, 1)),
            Some((ChipLead, 1)),
            Some((ChipLead, 1)),
        ];
        o.density = if t >= 2 { 2 } else { 1 };
        o.thin = t == 0;
        o.ornament = t == 3;
        o.comp = Some((
            ChipArp,
            if t == 0 {
                Comp::Arp {
                    pat: A_CHIP,
                    lo: 55,
                    hi: 79,
                }
            } else {
                Comp::Block {
                    pat: K_CHIP,
                    voices: 3,
                    lo: 55,
                    hi: 72,
                }
            },
        ));
        o.bass = (t >= 1).then_some((ChipBass, if t >= 2 { B_CHIP } else { B_CHIP_CALM }));
        o.perc = [
            if t >= 2 {
                if t >= 3 {
                    P_CHIP_BEAT2
                } else {
                    P_CHIP_BEAT
                }
            } else if t == 1 {
                P_CHIP_HAT
            } else {
                NONE_PERC
            },
            NONE_PERC,
            NONE_PERC,
        ];
        o.level = lvl(a, [1.25, 1.0, 0.9, 0.85]);
        o
    }

    fn presets() -> Vec<(&'static str, MusicParams)> {
        vec![
            (
                "Overworld",
                preset(|p| (p.key, p.seed, p.scene_intensity) = (0.0, 8.0, 0.55)),
            ),
            (
                "Title",
                preset(|p| {
                    (p.key, p.seed, p.scene_intensity, p.scene_mood) = (9.0, 14.0, 0.3, 0.1)
                }),
            ),
            (
                "Boss",
                preset(|p| {
                    (
                        p.key,
                        p.seed,
                        p.scene_intensity,
                        p.scene_danger,
                        p.scene_energy,
                    ) = (4.0, 31.0, 0.95, 0.8, 0.3)
                }),
            ),
            (
                "Underground",
                preset(|p| {
                    (
                        p.key,
                        p.seed,
                        p.scene_intensity,
                        p.scene_mood,
                        p.scene_energy,
                    ) = (2.0, 19.0, 0.4, -0.35, -0.3)
                }),
            ),
        ]
    }
}

pub type CozyMusic = Music<Cozy>;
pub type ExploreMusic = Music<Explore>;
pub type ActionMusic = Music<Action>;
pub type FantasyMusic = Music<Fantasy>;
pub type TitleMusic = Music<Title>;
pub type ChipMusic = Music<Chip>;
