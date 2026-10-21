//! Primates: howler monkeys, gibbons and a chattering monkey troop.
//!
//! Each animal is a [`Singer`] of the bird engine (`generators/birdsong`): the same smooth,
//! living voice, sung from scores transcribed from CC0 recordings (listed in
//! `target/refs/jungle/SOURCES.tsv`). The troop is placed in space as the `birds` chorus is, and
//! its members answer each other: when one starts, the others join in (`troop/contagion`), which
//! is what makes a howler troop roar together and a gibbon pair duet.
//!
//! * **Howler monkeys** (Freesound 414248, 232748, 332723, 812933, 559490): a roar is 2-5 s of
//!   rough, noisy voice on a 95-115 Hz fundamental, its harmonics shaped by resonances near
//!   0.38, 0.78, 1.25 and 1.95 kHz (the hyoid's sound box): the spectrum peaks at 300-800 Hz and
//!   is 20 dB down by 2.5 kHz. Roars come in sessions with series of grunts ("uh-uh-uh", 0.1-0.3 s
//!   every 0.33-0.38 s) between them, 0.6-1 s breaths between roars; the troop roars together.
//! * **Gibbons** (67355, 437955, 819670): the female's great call is a run of rising whoops,
//!   each starting higher, shorter and sooner than the last (onsets 1.45, 1.1, 0.95, 0.75 s
//!   apart; 1.0 -> 1.55 kHz at the start, up to 2-3 kHz at the top), then a falling coda. The
//!   male answers with hoots (0.12 s, 520 -> 740 Hz, every 0.53 s) and long "waoo" notes (1.1 ->
//!   0.74 -> 0.9 kHz), in a motif of about 3.5 s.
//! * **Monkeys** (437953, 675433): chatter of short arched calls (60-200 ms, 700-850 Hz, rich in
//!   harmonics with peaks near 1.6, 2.4, 3.3 and 4.1 kHz) in clusters 0.12-0.55 s apart; alarmed,
//!   wavering screams on a 1.3 kHz fundamental whose 2nd harmonic (2.7 kHz) is strongest.

use crate::blocks::{OnePole, Reverb, BLOCK};
use crate::generators::birdsong::species::{once, rep, slot, song, syl, tone, Hours, Micro, Phrase, Species, Syllable, Timbre, Variation};
use crate::generators::birdsong::{Control, Singer};
use crate::generators::wildlife::{distance_cues, place, Ear, Spot};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::params::{exp, int, lin, ParamKind, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// Scores
// ---------------------------------------------------------------------------------------------

const HOWLER_FORMANTS: &[(f32, f32, f32)] = &[
    (800.0, 170.0, 1.0),
    (400.0, 120.0, 0.9),
    (560.0, 130.0, 0.6),
    (1150.0, 200.0, 0.55),
    (1600.0, 250.0, 0.3),
    (1900.0, 300.0, 0.25),
];

const HOWLER_SYL: &[Syllable] = &[
    // 0: a roar.
    syl(3.0, &[(0.0, 85.0, 0.0), (0.08, 95.0, 0.55), (0.25, 105.0, 0.85), (0.55, 112.0, 1.0), (0.85, 100.0, 0.8), (1.0, 85.0, 0.0)], 0),
    // 1: a long roar.
    syl(4.5, &[(0.0, 80.0, 0.0), (0.06, 92.0, 0.5), (0.2, 102.0, 0.8), (0.5, 110.0, 1.0), (0.8, 104.0, 0.85), (0.95, 95.0, 0.4), (1.0, 85.0, 0.0)], 0),
    // 2: a grunt.
    syl(0.2, &[(0.0, 90.0, 0.0), (0.2, 108.0, 0.6), (0.6, 104.0, 0.55), (1.0, 90.0, 0.0)], 1),
    // 3: an excited roar.
    syl(1.0, &[(0.0, 95.0, 0.0), (0.1, 115.0, 0.8), (0.5, 120.0, 1.0), (1.0, 95.0, 0.0)], 0),
];

/// Mantled howler (Alouatta palliata) roaring.
pub const HOWLER: Species = Species {
    name: "Howler monkey",
    latin: "Alouatta palliata",
    invented: false,
    syllables: HOWLER_SYL,
    timbres: &[
        Timbre { noise: 0.15, band: 0.9, rough: 0.45, formants: HOWLER_FORMANTS, ..Timbre::PURE },
        Timbre { noise: 0.12, band: 0.8, rough: 0.35, formants: HOWLER_FORMANTS, ..Timbre::PURE },
    ],
    phrases: &[
        Phrase { unit: &[(2, 0.0)], reps: (3, 8), period: (0.38, 0.33), drift: 0.0, swell: 1.2, gap: 0.6 },
        once(&[(0, 0.0)], 0.7),
        once(&[(1, 0.0)], 0.8),
        Phrase { unit: &[(3, 0.0)], reps: (2, 4), period: (1.4, 1.3), drift: 0.05, swell: 1.0, gap: 0.5 },
    ],
    songs: &[song(&[slot(&[0], 0.7), slot(&[1, 2], 1.0), slot(&[1], 0.45)], (1, 1), 1.0)],
    alarm: &[song(&[slot(&[3], 1.0), slot(&[0], 0.5)], (1, 1), 1.0)],
    pause: (9.0, 0.4),
    alarm_pause: (3.0, 0.4),
    bout: (3, 8),
    bout_pause: (60.0, 0.5),
    repeat: 0.5,
    var: Variation { pitch: 0.04, tempo: 0.08, note: 0.03, individual: 0.25 },
    micro: Micro { rate: 20.0, cents: 60.0, flutter: 3.0 },
    level: 1.0,
    hours: Hours::Both,
};

const GIBBON_F_SYL: &[Syllable] = &[
    // 0-4: the great call's whoops, each starting higher and shorter.
    syl(1.4, &[(0.0, 1000.0, 0.0), (0.04, 1010.0, 0.55), (0.5, 1350.0, 0.85), (0.75, 1600.0, 0.95), (0.86, 1950.0, 0.85), (0.95, 2000.0, 0.5), (1.0, 1950.0, 0.0)], 0),
    syl(1.0, &[(0.0, 1100.0, 0.0), (0.05, 1120.0, 0.6), (0.5, 1450.0, 1.0), (0.78, 2500.0, 0.85), (0.92, 2600.0, 0.4), (1.0, 2500.0, 0.0)], 0),
    syl(0.9, &[(0.0, 1200.0, 0.0), (0.05, 1220.0, 0.65), (0.55, 1500.0, 1.0), (0.82, 2600.0, 0.85), (0.95, 2650.0, 0.3), (1.0, 2550.0, 0.0)], 0),
    syl(0.7, &[(0.0, 1300.0, 0.0), (0.06, 1320.0, 0.7), (0.55, 1650.0, 1.0), (0.85, 3000.0, 0.8), (1.0, 2900.0, 0.0)], 0),
    syl(0.5, &[(0.0, 1550.0, 0.0), (0.06, 1560.0, 0.75), (0.45, 2000.0, 1.0), (0.8, 2900.0, 0.7), (1.0, 2800.0, 0.0)], 0),
    // 5: the falling coda.
    syl(1.6, &[(0.0, 2100.0, 0.0), (0.1, 2050.0, 0.3), (0.6, 1500.0, 0.25), (1.0, 1000.0, 0.0)], 0),
    // 6: an introductory "wow".
    syl(0.25, &[(0.0, 800.0, 0.0), (0.3, 1050.0, 0.5), (0.7, 1000.0, 0.45), (1.0, 850.0, 0.0)], 0),
];

/// Female gibbon (Hylobates sp.): the great call.
pub const GIBBON_FEMALE: Species = Species {
    name: "Gibbon (female)",
    latin: "Hylobates sp.",
    invented: false,
    syllables: GIBBON_F_SYL,
    timbres: &[Timbre { harm: [0.08, 0.02, 0.0], noise: 0.03, wobble: 1.0, ..Timbre::PURE }],
    phrases: &[
        rep(&[(6, 0.0)], (3, 7), (0.6, 0.45), 1.0),
        once(&[(0, 0.0), (1, 1.45), (2, 2.55), (3, 3.5), (4, 4.25), (5, 4.95)], 0.0),
    ],
    songs: &[song(&[slot(&[0], 0.8), slot(&[1], 1.0)], (1, 1), 1.0)],
    alarm: &[],
    pause: (20.0, 0.4),
    alarm_pause: (5.0, 0.4),
    bout: (0, 0),
    bout_pause: (0.0, 0.0),
    repeat: 1.0,
    var: Variation { pitch: 0.02, tempo: 0.04, note: 0.01, individual: 0.08 },
    micro: Micro { rate: 30.0, cents: 15.0, flutter: 1.0 },
    level: 1.0,
    hours: Hours::Day,
};

const GIBBON_M_SYL: &[Syllable] = &[
    syl(0.12, &[(0.0, 520.0, 0.0), (0.2, 600.0, 0.7), (0.7, 735.0, 0.9), (1.0, 740.0, 0.0)], 0),
    syl(0.6, &[(0.0, 1137.0, 0.0), (0.1, 1100.0, 0.8), (0.4, 740.0, 0.9), (0.8, 900.0, 0.85), (1.0, 880.0, 0.0)], 0),
    syl(0.42, &[(0.0, 1030.0, 0.0), (0.15, 1000.0, 0.85), (0.6, 960.0, 0.8), (1.0, 815.0, 0.0)], 0),
    syl(0.12, &[(0.0, 600.0, 0.0), (0.3, 1000.0, 0.6), (0.8, 2400.0, 0.8), (1.0, 2600.0, 0.0)], 0),
    syl(0.17, &[(0.0, 570.0, 0.0), (0.3, 860.0, 0.8), (1.0, 890.0, 0.0)], 0),
];

/// Male gibbon: hoots and "waoo" notes, the answer to the female's great call.
pub const GIBBON_MALE: Species = Species {
    name: "Gibbon (male)",
    latin: "Hylobates sp.",
    invented: false,
    syllables: GIBBON_M_SYL,
    timbres: &[tone([0.15, 0.05, 0.01])],
    phrases: &[
        once(&[(0, 0.0), (0, 0.26), (0, 0.415), (1, 0.63), (2, 1.29), (4, 1.92), (0, 2.46), (0, 3.0)], 0.4),
        rep(&[(3, 0.0)], (3, 6), (0.4, 0.35), 0.3),
    ],
    songs: &[song(&[slot(&[0], 1.0), slot(&[1], 0.4)], (1, 4), 1.0)],
    alarm: &[],
    pause: (6.0, 0.4),
    alarm_pause: (3.0, 0.4),
    bout: (0, 0),
    bout_pause: (0.0, 0.0),
    repeat: 0.8,
    var: Variation { pitch: 0.02, tempo: 0.04, note: 0.015, individual: 0.08 },
    micro: Micro { rate: 30.0, cents: 15.0, flutter: 1.0 },
    level: 0.8,
    hours: Hours::Day,
};

const MONKEY_SYL: &[Syllable] = &[
    syl(0.07, &[(0.0, 700.0, 0.0), (0.2, 790.0, 0.8), (0.5, 830.0, 1.0), (0.8, 780.0, 0.7), (1.0, 700.0, 0.0)], 0),
    syl(0.18, &[(0.0, 740.0, 0.0), (0.2, 800.0, 0.8), (0.5, 850.0, 1.0), (0.85, 760.0, 0.6), (1.0, 700.0, 0.0)], 0),
    // 2: the alarm scream, wavering.
    syl(0.36, &[(0.0, 1150.0, 0.0), (0.08, 1300.0, 0.8), (0.25, 1380.0, 1.0), (0.45, 1200.0, 0.9), (0.7, 1380.0, 0.95), (0.9, 1300.0, 0.6), (1.0, 1100.0, 0.0)], 1),
];

/// A generic monkey troop (macaque-like chatter, alarm screams).
pub const MONKEY: Species = Species {
    name: "Monkey",
    latin: "(troop)",
    invented: false,
    syllables: MONKEY_SYL,
    timbres: &[
        Timbre { noise: 0.12, band: 1.0, rough: 0.25, formants: &[(1600.0, 700.0, 1.0), (2400.0, 800.0, 0.9), (3300.0, 900.0, 0.8), (4100.0, 1000.0, 0.9), (5700.0, 1200.0, 0.35)], ..Timbre::PURE },
        Timbre { noise: 0.15, band: 1.0, rough: 0.3, wobble: 2.0, formants: &[(2700.0, 900.0, 1.0), (1300.0, 500.0, 0.6), (4100.0, 1000.0, 0.5), (5500.0, 1200.0, 0.3)], ..Timbre::PURE },
    ],
    phrases: &[
        rep(&[(0, 0.0), (0, 0.15)], (1, 3), (0.5, 0.45), 0.1),
        rep(&[(1, 0.0)], (1, 2), (0.3, 0.3), 0.1),
        rep(&[(2, 0.0)], (1, 3), (0.6, 0.55), 0.1),
        rep(&[(0, 0.0)], (4, 9), (0.12, 0.1), 0.1),
    ],
    songs: &[song(&[slot(&[0, 1], 1.0), slot(&[0, 1, 3], 0.6)], (1, 1), 1.0)],
    alarm: &[song(&[slot(&[2], 1.0), slot(&[3], 0.6)], (1, 1), 1.0)],
    pause: (1.8, 0.6),
    alarm_pause: (1.6, 0.5),
    bout: (4, 10),
    bout_pause: (12.0, 0.5),
    repeat: 0.4,
    var: Variation { pitch: 0.04, tempo: 0.08, note: 0.03, individual: 0.15 },
    micro: Micro { rate: 40.0, cents: 30.0, flutter: 2.0 },
    level: 0.8,
    hours: Hours::Day,
};

// ---------------------------------------------------------------------------------------------
// The `primates` generator
// ---------------------------------------------------------------------------------------------

/// Troop kinds, in the order of `troop/kind`.
pub const KINDS: &[&str] = &["Howler monkeys", "Gibbons", "Monkeys"];

model_params! {
    /// A troop of primates: howler monkeys roaring together, a gibbon pair duetting (the
    /// female's great call, the male's hoots), or a monkey troop chattering; alarm calls when
    /// excited.
    PrimatesParams / PrimatesParamId {
        kind: "troop/kind" = 0.0, ParamKind::Enum(KINDS);
        size: "troop/size" = 4.0, int(1, 8);
        contagion: "troop/contagion" = 0.7, UNIT;
        pitch: "song/pitch" = 1.0, exp(0.7, 1.4);
        tempo: "song/tempo" = 1.0, exp(0.6, 1.6);
        variety: "song/variety" = 0.5, UNIT;
        distance: "space/distance" = 0.5, UNIT;
        reverb: "space/reverb" = 0.5, UNIT;
        rt60: "space/rt60_s" = 1.8, lin(0.2, 4.0);
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const MAX_TROOP: usize = 8;
/// Level of the troop's singers (a close animal alone peaks near -8 dBFS).
const TROOP: f32 = 0.55;

/// The score member `k` of a troop of `kind` sings.
fn member_species(kind: usize, k: usize) -> &'static Species {
    match kind {
        0 => &HOWLER,
        // Pairs: female, male, female, male...
        1 => {
            if k.is_multiple_of(2) {
                &GIBBON_FEMALE
            } else {
                &GIBBON_MALE
            }
        }
        _ => &MONKEY,
    }
}

struct Member {
    singer: Singer,
    spot: Spot,
    lp: OnePole,
    ear: Ear,
    was_singing: bool,
}

pub struct Primates {
    sr: f32,
    kind: usize,
    members: [Member; MAX_TROOP],
    rng: Rng,
    reverb: Reverb,
}

impl Primates {
    fn member(kind: usize, k: usize, sr: f32, rng: &mut Rng) -> Member {
        // The first two are the near animals; a gibbon pair sits together.
        let spot = if k < 2 { Spot::random(rng, 0.1, 0.45) } else { Spot::random(rng, 0.3, 1.0) };
        Member { singer: Singer::with_species(member_species(kind, k), 0x9A_0100 + (kind as u32) * 16 + k as u32, sr), spot, lp: OnePole::default(), ear: Ear::default(), was_singing: false }
    }

    fn render(&mut self, x: &[f32], p: &PrimatesParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let (sr, n) = (self.sr, left.len());
        left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
        let kind = (p.kind as usize).min(KINDS.len() - 1);
        if kind != self.kind && self.members.iter().all(|m| !m.singer.is_busy()) {
            self.kind = kind;
            let mut rng = Rng::new(0x9A_0001 + kind as u32);
            for k in 0..MAX_TROOP {
                self.members[k] = Self::member(kind, k, sr, &mut rng);
            }
        }
        let (activity, excitement) = (x[0], x[1]);
        let size = (p.size as usize).clamp(1, MAX_TROOP);
        let c = Control {
            awake: activity > 0.02,
            rest_scale: (1.0 - 0.6 * excitement) / (0.15 + 2.36 * activity * activity),
            excitement,
            pitch: p.pitch,
            tempo: p.tempo,
            variety: p.variety,
        };
        let space = p.reverb * 1.2;
        let mut send = [0.0f32; BLOCK];
        let mut started = None;
        for (k, m) in self.members.iter_mut().enumerate() {
            let on = k < size;
            let ctl = Control { awake: c.awake && on, ..c };
            let mut dry = [0.0f32; BLOCK];
            m.singer.render(&mut dry[..n], &ctl);
            let singing = m.singer.is_singing();
            if singing && !m.was_singing && started.is_none() {
                started = Some(k);
            }
            m.was_singing = singing;
            if !m.singer.is_busy() && dry[..n].iter().all(|s| *s == 0.0) {
                continue;
            }
            let d = m.spot.effective(p.distance);
            // Low voices carry: the air takes the top away more slowly than for birds.
            let (g, lp, sendk) = distance_cues(d, 16000.0, 2500.0, sr);
            let at = place(m.spot.pan * width, sr);
            let (g, send_gain) = (g * TROOP, sendk * space);
            for i in 0..n {
                let y = m.lp.lp(dry[i] * g, lp);
                m.ear.mix(y, at, &mut left[i], &mut right[i]);
                send[i] += y * send_gain;
            }
        }
        // One starts, the troop joins in: the others start within a second or two.
        if let Some(k) = started {
            for (j, m) in self.members.iter_mut().enumerate().take(size) {
                if j != k && self.rng.chance(p.contagion) {
                    // Howlers roar together and breathe together (they join within 0.7 s); a
                    // gibbon male answers his mate within 1.5 s; monkeys chime in over 2.5 s.
                    let soon = match kind {
                        0 => 0.6,
                        1 if j == (k ^ 1) => 1.5,
                        _ => 2.5,
                    };
                    m.singer.hurry(0.1 + soon * self.rng.next_f32());
                }
            }
        }
        let (gain, rt) = (p.gain, p.rt60);
        for i in 0..n {
            let (m, s) = self.reverb.tick_stereo(send[i], rt, 0.5);
            left[i] = (left[i] + m + s * width) * gain;
            right[i] = (right[i] + m - s * width) * gain;
        }
    }
}

impl Generator for Primates {
    type P = PrimatesParams;
    const NAME: &'static str = "primates";
    const CATEGORY: &'static str = "nature";
    const DOC: &'static str = "Primates from CC0 recordings: a howler monkey troop roaring together, a gibbon pair duetting (the female's accelerating great call), or a chattering monkey troop; alarm screams when excited.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.6, doc: "How often they call: 0 = silent, 0.6 = as recorded, 1 = constantly" },
        InputSpec { name: "excitement", default: 0.0, doc: "0 = calm; towards 1, alarm calls (excited roars, screams)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, PrimatesParams)> {
        vec![
            ("Howler monkeys", PrimatesParams { kind: 0.0, size: 5.0, distance: 0.55, reverb: 0.55, rt60: 2.2, ..Default::default() }),
            ("Howlers far", PrimatesParams { kind: 0.0, size: 6.0, distance: 0.9, reverb: 0.7, rt60: 2.8, ..Default::default() }),
            ("Gibbons", PrimatesParams { kind: 1.0, size: 2.0, contagion: 0.9, distance: 0.45, reverb: 0.5, rt60: 2.0, ..Default::default() }),
            ("Monkey troop", PrimatesParams { kind: 2.0, size: 6.0, contagion: 0.5, distance: 0.35, reverb: 0.35, rt60: 1.4, ..Default::default() }),
        ]
    }

    fn snap(&mut self, x: &[f32], p: &PrimatesParams) {
        let kind = (p.kind as usize).min(KINDS.len() - 1);
        if kind != self.kind {
            self.kind = kind;
            let mut rng = Rng::new(0x9A_0001 + kind as u32);
            for k in 0..MAX_TROOP {
                self.members[k] = Self::member(kind, k, self.sr, &mut rng);
            }
        }
        if x[0] > 0.3 {
            self.members[0].singer.hurry(1.0);
        }
    }

    fn new(sr: f32) -> Self {
        let mut rng = Rng::new(0x9A_0001);
        let members = core::array::from_fn(|k| Self::member(0, k, sr, &mut rng));
        Primates { sr, kind: 0, members, rng: Rng::new(0x9A_0002), reverb: Reverb::new(sr) }
    }

    fn block(&mut self, x: &[f32], p: &PrimatesParams, out: &mut [f32]) {
        let mut right = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut right[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &PrimatesParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}
