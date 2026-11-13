//! The adaptive music engine behind `cozy_music`, `explore_music`, `action_music`,
//! `fantasy_music`, `title_music` and `chip_music`: one composer and one mixer, and per style a
//! [`Style`] that says who plays what (the orchestration), in which metre and tempo.
//!
//! **One generator per style**, all with the same inputs and parameters, because a style is a
//! band and a sound: a ukulele cannot morph into a SID chip on the beat, so a game that moves
//! between styles crossfades two players (or two `AudioStreamPlayer`s on the music bus), while
//! everything *within* a style (intensity, danger, mood, time of day, place, tune) is an input
//! that lands on the next bar or phrase. The same input names on every style mean the game code
//! does not change when the style does. It is the pattern of `jungle_music` (a generator per
//! band, scenes as presets) and of the kits (`Kit<F>`, `Ui<T>`: one engine, one type per family).
//!
//! **How it writes** ([`Writer`]): bars of 16 (4/4) or 12 (3/4, 6/8) steps, 4-bar phrases,
//! 16-bar sections whose chords follow a written period ([`theory::Period`]) in the form
//! A A' B A'. The melody of each phrase is realised from the section's motifs
//! ([`theory::realize`]): the A theme returns every A phrase, the B theme is new each section.
//! Chords are voice-led; the bass, the comping (strums, arpeggios, stabs), the counter-line and
//! the percussion follow written patterns of the style.
//!
//! **How it adapts** (the inputs are read at bar starts only, so every change lands on a bar):
//!
//! * `intensity` picks one of four tiers (layers in and out). Rising takes effect on the next
//!   bar, falling on the next phrase (four bars), so the music never deflates mid-phrase.
//! * `danger` darkens the mode on the next bar (at least Dorian, then Aeolian) and brings in
//!   the style's tension layer (drone, tremolo strings, a low pulse).
//! * `mood` 0 dark/minor .. 1 bright/major picks the mode (Phrygian .. Lydian) at phrase starts.
//! * `energy` sets the tempo (-12 % .. +12 %, gliding) and how busy the lines are.
//! * `time_of_day` (0 midnight, 0.25 morning, 0.5 noon, 0.77 evening) and `underground`
//!   (indoors, a cave, a dungeon) change the orchestration at phrase starts.
//! * `variation` (0..1, eight tunes) picks the tune at the next phrase: a location's theme.
//!
//! **Stings** (`trigger()` with `sting/kind`): victory, discovery, failure and level up are
//! written in scale degrees and played by the style's own instruments in the key and mode in
//! force, starting on the next beat, on the music's grid; the lead and comping rest under them.

use super::band::{Band, Ins, Play};
use super::chip_band::ChipBand;
use super::theory::{
    self, degree_semis, is_minor, Bar, Line, Metre, Motif, Period, Voicing, AEOLIAN, DORIAN,
    IONIAN, LYDIAN, NO,
};
use super::KEYS;
use crate::blocks::{hz_coef, mix_seed, settle_coef, OnePole, BLOCK};
use crate::generators::landscape::Cavern;
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::params::{exp, int, lin, ParamKind, GAIN, UNIT};

pub const DAYPARTS: [&str; 5] = ["Follow input", "Night", "Morning", "Day", "Evening"];
pub const STINGS: [&str; 4] = ["Victory", "Discovery", "Failure", "Level up"];

model_params! {
    /// Shared by every adaptive music style. `scene/*` put the music in a scene from a preset
    /// (combined with the game's inputs); `sting/*` choose what `trigger()` plays.
    MusicParams / MusicParamId {
        tempo: "music/tempo_scale" = 1.0, exp(0.5, 2.0);
        key: "music/key" = 0.0, ParamKind::Enum(KEYS);
        seed: "music/seed" = 1.0, int(0, 9999);
        swing: "feel/swing" = 1.0, lin(0.0, 2.0);
        humanize: "feel/humanize" = 1.0, lin(0.0, 2.0);
        lead: "mix/lead" = 1.0, GAIN;
        counter: "mix/counter" = 1.0, GAIN;
        comp: "mix/comp" = 1.0, GAIN;
        bass: "mix/bass" = 1.0, GAIN;
        pad: "mix/pad" = 1.0, GAIN;
        perc: "mix/perc" = 1.0, GAIN;
        tension: "mix/tension" = 1.0, GAIN;
        scene_intensity: "scene/intensity" = 0.0, UNIT;
        scene_danger: "scene/danger" = 0.0, UNIT;
        scene_mood: "scene/mood" = 0.0, lin(-1.0, 1.0);
        scene_energy: "scene/energy" = 0.0, lin(-1.0, 1.0);
        daypart: "scene/daypart" = 0.0, ParamKind::Enum(&DAYPARTS);
        scene_underground: "scene/underground" = 0.0, UNIT;
        variation: "scene/variation" = 0.0, int(0, 7);
        sting: "sting/kind" = 0.0, ParamKind::Enum(&STINGS);
        sting_level: "sting/level" = 1.0, GAIN;
        duck: "sting/duck" = 0.6, UNIT;
        room: "space/room" = 1.0, lin(0.0, 2.0);
        width: "space/width" = 0.8, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub const INPUTS: &[InputSpec] = &[
    InputSpec { name: "intensity", default: 0.3, doc: "0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase" },
    InputSpec { name: "danger", default: 0.0, doc: "0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar" },
    InputSpec { name: "mood", default: 0.6, doc: "0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts" },
    InputSpec { name: "energy", default: 0.5, doc: "Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier" },
    InputSpec { name: "time_of_day", default: 0.5, doc: "0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it" },
    InputSpec { name: "underground", default: 0.0, doc: "0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts" },
    InputSpec { name: "variation", default: 0.0, doc: "Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase" },
];

// ---------------------------------------------------------------------------------------------
// Arrangement and orchestration
// ---------------------------------------------------------------------------------------------

/// Times of day.
pub const NIGHT: u8 = 0;
pub const MORNING: u8 = 1;
pub const DAY: u8 = 2;
pub const EVENING: u8 = 3;

/// The arrangement in force: decided at bar starts, held through the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arr {
    /// 0 calm .. 3 full.
    pub tier: u8,
    /// 0 none, 1 tense, 2 danger.
    pub danger: u8,
    /// Index into [`theory::MODES`].
    pub mode: u8,
    pub daypart: u8,
    pub under: bool,
    /// 0 low, 1 mid, 2 high.
    pub energy: u8,
    /// The tune (0..7).
    pub theme: u8,
    pub key: u8,
    pub metre: Metre,
}

impl Default for Metre {
    fn default() -> Self {
        theory::FOUR
    }
}

/// What a part plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comp {
    /// Strums of a spread (guitar-like) voicing: (step, downstroke, velocity).
    Strum {
        pat: &'static [(u8, bool, f32)],
        strings: u8,
        lo: u8,
        hi: u8,
    },
    /// Single notes of a spread voicing: (step, index into the voicing, velocity).
    Arp {
        pat: &'static [(u8, u8, f32)],
        lo: u8,
        hi: u8,
    },
    /// Chords (close, voice-led): (step, velocity, length in steps).
    Block {
        pat: &'static [(u8, f32, u8)],
        voices: u8,
        lo: u8,
        hi: u8,
    },
}

/// Bass tones: root, fifth, octave, an approach (a step into the next chord), third.
pub const ROOT: u8 = 0;
pub const FIFTH: u8 = 1;
pub const OCT: u8 = 2;
pub const APPR: u8 = 3;
pub const THIRD: u8 = 4;

/// A counter-line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counter {
    /// Held guide tones (third, seventh), moving by step at each chord change.
    Guide,
    /// The melody in thirds below.
    Thirds,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orch {
    /// Lead instrument and octave (above the lead tonic, F#3..F4) for each phrase of the
    /// section (A, A', B, A'); `None` rests.
    pub lead: [Option<(Ins, i8)>; 4],
    /// Motif density 0..2, and whether the line is thinned (calm) or ornamented (busy).
    pub density: u8,
    pub thin: bool,
    pub ornament: bool,
    pub counter: Option<(Ins, Counter, i8)>,
    pub comp: Option<(Ins, Comp)>,
    pub comp2: Option<(Ins, Comp)>,
    /// Bass: instrument and (step, tone, length, velocity).
    pub bass: Option<(Ins, &'static [(u8, u8, f32, f32)])>,
    /// Held chords: instrument, voices, colour (0 triad, 1 seventh, 2 ninth), range.
    pub pad: Option<(Ins, u8, u8, u8, u8)>,
    /// Percussion: (instrument, step, velocity) lists.
    pub perc: [&'static [(Ins, u8, f32)]; 3],
    /// A ghost note now and then: instrument, chance per off-beat 8th, velocity.
    pub ghost: Option<(Ins, f32, f32)>,
    /// Tension: a drone on the tonic; tremolo strings holding the chord (range); a low pulse.
    pub drone: bool,
    pub trem: Option<(u8, u8)>,
    pub pulse: Option<(Ins, &'static [(u8, f32)])>,
    /// A riser into each new phrase.
    pub riser: bool,
    /// Overall level of the arrangement (busier ones are trimmed).
    pub level: f32,
    /// Reverb amount and length scale for this arrangement.
    pub room: f32,
    /// Instruments the stings use: melody, chords, hit.
    pub sting: (Ins, Ins, Ins),
}

pub const NONE_PERC: &[(Ins, u8, f32)] = &[];

impl Default for Orch {
    fn default() -> Self {
        Orch {
            lead: [None; 4],
            density: 1,
            thin: false,
            ornament: false,
            counter: None,
            comp: None,
            comp2: None,
            bass: None,
            pad: None,
            perc: [NONE_PERC; 3],
            ghost: None,
            drone: false,
            trem: None,
            pulse: None,
            riser: false,
            level: 1.0,
            room: 1.0,
            sting: (Ins::Piano, Ins::Harp, Ins::BigDrum),
        }
    }
}

/// A style: its band, metre and tempo, and how it orchestrates an arrangement.
pub trait Style: Send + 'static {
    const NAME: &'static str;
    const DOC: &'static str;
    /// Tempo at energy 0.5 (beats per minute; a 6/8 beat is a dotted quarter).
    const BPM: f32;
    /// Swing of the 8ths (0 straight .. 1 triplet).
    const SWING: f32;
    /// Default mood bias added to the `mood` input (bright styles positive).
    const MOOD: f32 = 0.0;
    const LYDIAN: bool = false;
    /// The SID chip plays it (chiptune).
    const CHIP: bool = false;
    /// Output trim (sets the loudness near `jungle_music`'s: about -16 LUFS calm).
    const GAIN: f32 = 1.0;
    /// Reverb: room scale (Cavern lines), RT60, damping.
    const HALL: (f32, f32, f32) = (1.0, 1.6, 0.5);
    fn metre(a: &Arr) -> Metre;
    /// Mood shift for a place (a dungeon is darker).
    fn mood_shift(under: bool) -> f32 {
        let _ = under;
        0.0
    }
    fn tempo(a: &Arr) -> f32 {
        let _ = a;
        1.0
    }
    fn orch(a: &Arr) -> Orch;
    fn bank(mode: u8) -> &'static [Period] {
        theory::bank(mode)
    }
    fn presets() -> Vec<(&'static str, MusicParams)>;
}

// ---------------------------------------------------------------------------------------------
// The writer
// ---------------------------------------------------------------------------------------------

/// Which mix level a note answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Lead,
    Counter,
    Comp,
    Bass,
    Pad,
    Perc,
    Tension,
    Sting,
}

/// A note starting on a step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ev {
    pub ins: Ins,
    pub role: Role,
    pub midi: u8,
    pub vel: f32,
    /// Length in steps.
    pub dur: f32,
    /// Lateness in steps (strums, flams); the generator adds swing and humanising.
    pub late: f32,
    pub string: u8,
    /// Mode it was written in (stings may borrow the parallel minor).
    pub mode: u8,
}

pub const MAX_EVENTS: usize = 48;

#[derive(Clone, Copy, Debug)]
pub struct Events {
    pub ev: [Ev; MAX_EVENTS],
    pub n: usize,
}

impl Default for Events {
    fn default() -> Self {
        Events {
            ev: [Ev::default(); MAX_EVENTS],
            n: 0,
        }
    }
}

impl Events {
    fn push(&mut self, e: Ev) {
        if self.n < MAX_EVENTS {
            self.ev[self.n] = e;
            self.n += 1;
        }
    }
    pub fn as_slice(&self) -> &[Ev] {
        &self.ev[..self.n]
    }
}

/// The game state the writer reads at bar starts (0..1 unless noted).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    pub intensity: f32,
    pub danger: f32,
    pub mood: f32,
    pub energy: f32,
    pub daypart: u8,
    pub underground: f32,
    pub theme: u8,
    pub key: u8,
    pub seed: u32,
    /// How far the bed ducks under a sting (0..1).
    pub duck: f32,
}

#[inline]
fn hash(a: u32, b: u32) -> u32 {
    mix_seed(a ^ b.wrapping_mul(0x9E37_79B9))
}

/// A sting note: beat offset, part (0 melody, 1 chord, 2 bass, 3 hit), degree (chord root for
/// chords), octave, velocity, length in beats.
type StingNote = (f32, u8, i8, i8, f32, f32);

const VICTORY: &[StingNote] = &[
    (0.0, 3, 0, 0, 0.9, 1.0),
    (0.0, 2, 0, 0, 0.9, 1.5),
    (0.0, 0, 0, 0, 0.75, 0.5),
    (0.5, 0, 2, 0, 0.75, 0.5),
    (1.0, 0, 4, 0, 0.8, 0.5),
    (1.0, 1, 0, 0, 0.7, 1.0),
    (1.5, 0, 7, 0, 0.9, 1.5),
    (2.0, 1, 3, 0, 0.7, 1.0),
    (2.0, 2, 3, 0, 0.85, 1.0),
    (3.0, 0, 6, 0, 0.75, 0.5),
    (3.0, 1, 4, 0, 0.75, 1.0),
    (3.0, 2, 4, 0, 0.85, 1.0),
    (3.5, 0, 8, 0, 0.8, 0.5),
    (4.0, 0, 7, 0, 1.0, 3.5),
    (4.0, 1, 0, 0, 0.85, 3.5),
    (4.0, 2, 0, 0, 1.0, 3.5),
    (4.0, 3, 0, 0, 1.0, 1.0),
];

const DISCOVERY: &[StingNote] = &[
    (0.0, 1, 3, 0, 0.55, 2.0),
    (0.0, 0, 2, 0, 0.55, 0.25),
    (0.25, 0, 4, 0, 0.6, 0.25),
    (0.5, 0, 5, 0, 0.62, 0.25),
    (0.75, 0, 7, 0, 0.66, 0.25),
    (1.0, 0, 9, 0, 0.7, 0.25),
    (1.25, 0, 11, 0, 0.72, 0.25),
    (1.5, 0, 12, 0, 0.76, 0.5),
    (2.0, 1, 0, 0, 0.7, 3.0),
    (2.0, 2, 0, 0, 0.7, 3.0),
    (2.0, 0, 14, 0, 0.85, 3.0),
    (2.0, 3, 0, 0, 0.45, 1.0),
];

const FAILURE: &[StingNote] = &[
    (0.0, 1, 3, 0, 0.6, 2.0),
    (0.0, 2, 3, 0, 0.7, 2.0),
    (0.0, 0, 4, 0, 0.7, 0.9),
    (1.0, 0, 3, 0, 0.68, 0.9),
    (2.0, 1, 4, 0, 0.55, 2.0),
    (2.0, 2, 4, 0, 0.65, 2.0),
    (2.0, 0, 2, 0, 0.66, 0.9),
    (3.0, 0, 1, 0, 0.64, 0.9),
    (4.0, 1, 0, -1, 0.55, 3.0),
    (4.0, 2, 0, -1, 0.75, 3.0),
    (4.0, 0, 0, 0, 0.6, 3.0),
    (4.0, 3, 0, 0, 0.6, 1.0),
];

const LEVEL_UP: &[StingNote] = &[
    (0.0, 2, 0, 0, 0.8, 2.0),
    (0.0, 0, 0, 0, 0.6, 0.25),
    (0.25, 0, 1, 0, 0.62, 0.25),
    (0.5, 0, 2, 0, 0.65, 0.25),
    (0.75, 0, 3, 0, 0.67, 0.25),
    (1.0, 0, 4, 0, 0.7, 0.25),
    (1.25, 0, 5, 0, 0.72, 0.25),
    (1.5, 0, 6, 0, 0.75, 0.25),
    (1.75, 0, 7, 0, 0.78, 0.25),
    (2.0, 0, 9, 0, 0.9, 0.5),
    (2.5, 0, 11, 0, 0.85, 0.5),
    (3.0, 0, 14, 0, 1.0, 2.5),
    (2.0, 1, 4, 0, 0.75, 1.0),
    (3.0, 1, 0, 0, 0.85, 2.5),
    (2.0, 2, 4, 0, 0.85, 1.0),
    (3.0, 2, 0, 0, 0.9, 2.5),
    (3.0, 3, 0, 0, 0.9, 1.0),
];

pub fn sting_score(kind: u8) -> &'static [StingNote] {
    match kind {
        0 => VICTORY,
        1 => DISCOVERY,
        2 => FAILURE,
        _ => LEVEL_UP,
    }
}

/// Length of a sting in beats.
pub fn sting_beats(kind: u8) -> f32 {
    sting_score(kind)
        .iter()
        .map(|n| n.0 + n.5)
        .fold(0.0, f32::max)
}

/// The composer: call [`Writer::step`] once per step.
pub struct Writer<S: Style> {
    step: u64,
    /// Bar count and the step within the bar (bars may change length with the metre).
    bar: u64,
    in_bar: u32,
    arr: Arr,
    changed: bool,
    started: bool,
    seed: u32,
    theme: u8,
    motif_a: Motif,
    motif_b: Motif,
    period: usize,
    bars: [Bar; 16],
    line: Line,
    orch: Orch,
    pad_v: Voicing,
    comp_v: Voicing,
    trem_v: Voicing,
    counter_deg: i32,
    perc_rng: Rng,
    /// Sting: queued kind, and the active one (kind, start step, length in steps).
    sting_queued: Option<u8>,
    sting: Option<(u8, u64, u32, u8)>,
    _s: core::marker::PhantomData<S>,
}

impl<S: Style> Writer<S> {
    pub fn new() -> Self {
        Writer {
            step: 0,
            bar: 0,
            in_bar: 0,
            arr: Arr::default(),
            changed: false,
            started: false,
            seed: u32::MAX,
            theme: 255,
            motif_a: Motif::default(),
            motif_b: Motif::default(),
            period: 0,
            bars: [Bar::default(); 16],
            line: Line::default(),
            orch: Orch::default(),
            pad_v: Voicing::default(),
            comp_v: Voicing::default(),
            trem_v: Voicing::default(),
            counter_deg: 2,
            perc_rng: Rng::new(1),
            sting_queued: None,
            sting: None,
            _s: core::marker::PhantomData,
        }
    }

    pub fn arrangement(&self) -> &Arr {
        &self.arr
    }
    pub fn orch(&self) -> &Orch {
        &self.orch
    }
    pub fn steps(&self) -> u64 {
        self.step
    }
    pub fn changed(&self) -> bool {
        self.changed
    }
    /// The bar about to play (or playing) and the step in it.
    pub fn position(&self) -> (u64, u32) {
        (self.bar, self.in_bar)
    }
    pub fn sting_active(&self) -> bool {
        self.sting.is_some()
    }

    /// Queue a sting; it starts on the next beat.
    pub fn queue_sting(&mut self, kind: u8) {
        self.sting_queued = Some(kind.min(3));
    }

    fn lead_tonic(&self) -> i32 {
        54 + ((self.arr.key as i32 + 6) % 12)
    }

    fn midi(&self, base: i32, deg: i32) -> u8 {
        (base + degree_semis(self.arr.mode, deg)).clamp(24, 108) as u8
    }

    fn setup_themes(&mut self) {
        let metre = self.arr.metre;
        let d = self.orch.density;
        let mut rng = Rng::new(hash(self.seed, 0xA11CE + 977 * self.theme as u32));
        self.motif_a = Motif::new(&mut rng, metre, d, false);
        self.perc_rng = Rng::new(hash(self.seed, 0xD2 + self.theme as u32));
    }

    fn setup_section(&mut self, section: u64) {
        let metre = self.arr.metre;
        let mut rng = Rng::new(hash(
            self.seed ^ (self.theme as u32) << 16,
            0xB000 + section as u32,
        ));
        self.motif_b = Motif::new(&mut rng, metre, self.orch.density, true);
        let bank = S::bank(self.arr.mode);
        self.period =
            (hash(self.seed ^ self.theme as u32, (section / 2) as u32) as usize) % bank.len();
        self.bars = theory::section_bars(&bank[self.period]);
    }

    fn realize_phrase(&mut self) {
        let phrase = ((self.bar / 4) % 4) as usize;
        let mut pb = [Bar::default(); 4];
        pb.copy_from_slice(&self.bars[phrase * 4..phrase * 4 + 4]);
        let m = if phrase == 2 {
            self.motif_b
        } else {
            self.motif_a
        };
        let closed = phrase % 2 == 1;
        let line = theory::realize(&m, &pb, self.arr.metre, closed);
        self.line = if self.orch.thin {
            theory::thin(&line, self.arr.metre)
        } else if self.orch.ornament {
            theory::ornament(&line, self.arr.metre)
        } else {
            line
        };
    }

    fn target(&self, s: &Scene) -> Arr {
        let cur = &self.arr;
        let up = |v: f32, lo: f32, was: bool| if was { v > lo - 0.04 } else { v > lo + 0.04 };
        let tier = if up(s.intensity, 0.75, cur.tier >= 3) {
            3
        } else if up(s.intensity, 0.5, cur.tier >= 2) {
            2
        } else if up(s.intensity, 0.25, cur.tier >= 1) {
            1
        } else {
            0
        };
        let danger = if up(s.danger, 0.66, cur.danger >= 2) {
            2
        } else if up(s.danger, 0.33, cur.danger >= 1) {
            1
        } else {
            0
        };
        let night = s.daypart == NIGHT;
        let bright = s.mood + S::MOOD + S::mood_shift(s.underground > 0.5)
            - 0.3 * s.danger
            - if night { 0.06 } else { 0.0 };
        let mut mode = theory::mode_for(bright, S::LYDIAN);
        if danger >= 1 {
            mode = mode.max(DORIAN);
        }
        if danger >= 2 {
            mode = mode.max(AEOLIAN);
        }
        let energy = if s.energy > 0.67 {
            2
        } else if s.energy < 0.33 {
            0
        } else {
            1
        };
        let mut a = Arr {
            tier,
            danger,
            mode,
            daypart: s.daypart,
            under: up(s.underground, 0.5, cur.under),
            energy,
            theme: s.theme,
            key: s.key % 12,
            metre: theory::FOUR,
        };
        a.metre = S::metre(&a);
        a
    }

    fn bar_start(&mut self, s: &Scene) {
        let t = self.target(s);
        let old = self.arr;
        let phrase_start = self.bar % 4 == 0;
        let mut a = old;
        if !self.started {
            a = t;
        } else {
            if t.tier > a.tier || phrase_start {
                a.tier = t.tier;
            }
            a.danger = t.danger;
            a.energy = t.energy;
            if phrase_start {
                a.daypart = t.daypart;
                a.under = t.under;
                a.key = t.key;
                a.theme = t.theme;
                a.mode = t.mode;
                a.metre = t.metre;
            } else if t.danger != old.danger {
                // Danger darkens (or clears) on the bar.
                let mut m = old.mode;
                if a.danger >= 1 {
                    m = m.max(DORIAN);
                }
                if a.danger >= 2 {
                    m = m.max(AEOLIAN);
                }
                if a.danger < old.danger {
                    m = t.mode.min(m);
                }
                a.mode = m;
            }
        }
        // A new metre only on a section start, or when the scene changed at a phrase start.
        self.changed = self.started && a != old;
        self.arr = a;
        self.orch = S::orch(&a);
        if !self.started
            || (phrase_start && s.seed != self.seed)
            || a.theme != self.theme
            || a.metre != old.metre
        {
            self.seed = s.seed;
            self.theme = a.theme;
            self.setup_themes();
        }
        let section_start = self.bar % 16 == 0;
        let mode_changed = a.mode != old.mode || !self.started;
        if section_start
            || mode_changed
            || a.metre != old.metre
            || a.theme != old.theme
            || self.changed && a.metre != old.metre
        {
            self.setup_section(self.bar / 16);
        }
        if phrase_start || mode_changed || self.changed {
            self.realize_phrase();
        }
        self.started = true;
    }

    /// The chord root at this step.
    fn chord(&self) -> i8 {
        self.bars[(self.bar % 16) as usize].at(self.in_bar, self.arr.metre.bar)
    }

    /// Steps until the chord changes (from this step).
    fn chord_left(&self) -> u32 {
        let bar = self.arr.metre.bar;
        let cur = self.bars[(self.bar % 16) as usize];
        if cur.half != NO && self.in_bar < bar / 2 {
            bar / 2 - self.in_bar
        } else {
            bar - self.in_bar
        }
    }

    fn next_chord(&self) -> i8 {
        let bar = self.arr.metre.bar;
        let cur = self.bars[(self.bar % 16) as usize];
        if cur.half != NO && self.in_bar < bar / 2 {
            cur.half
        } else {
            self.bars[((self.bar + 1) % 16) as usize].root
        }
    }

    /// The notes starting on the next step, from scene `s`.
    pub fn step(&mut self, s: &Scene, out: &mut Events) {
        out.n = 0;
        if self.in_bar == 0 {
            self.bar_start(s);
        } else {
            self.changed = false;
        }
        let i = self.in_bar;
        let metre = self.arr.metre;
        // Stings start on a beat.
        if let Some(kind) = self.sting_queued {
            if i % metre.beat == 0 {
                self.sting_queued = None;
                let len = (sting_beats(kind) * metre.beat as f32).ceil() as u32;
                let mode = match kind {
                    2 if !is_minor(self.arr.mode) => AEOLIAN,
                    1 if self.arr.mode == IONIAN && S::LYDIAN => LYDIAN,
                    _ => self.arr.mode,
                };
                self.sting = Some((kind, self.step, len, mode));
            }
        }
        let mut duck = 1.0;
        let duck_to = 1.0 - 0.9 * s.duck;
        let mut quiet_lead = false;
        if let Some((kind, start, len, mode)) = self.sting {
            let k = (self.step - start) as u32;
            if k >= len {
                self.sting = None;
            } else {
                self.sting_notes(kind, k, mode, out);
                duck = duck_to;
                quiet_lead = true;
            }
        }
        if !quiet_lead {
            self.lead(out);
            self.counter(out);
            self.comp(out, false);
            self.comp(out, true);
        }
        self.pad(out);
        self.bass(out, duck);
        self.perc(out, duck);
        self.tension(out);
        self.step += 1;
        self.in_bar += 1;
        if self.in_bar >= metre.bar {
            self.in_bar = 0;
            self.bar += 1;
        }
    }

    fn sting_notes(&self, kind: u8, k: u32, mode: u8, out: &mut Events) {
        let beat = self.arr.metre.beat as f32;
        let (lead, chord_ins, hit) = self.orch.sting;
        let tonic = self.lead_tonic();
        for &(t, part, deg, oct, vel, len) in sting_score(kind) {
            if (t * beat).round() as u32 != k {
                continue;
            }
            let dur = len * beat;
            match part {
                0 => {
                    let base = tonic + 12 + 12 * oct as i32;
                    let midi = (base + degree_semis(mode, deg as i32)).clamp(36, 100) as u8;
                    out.push(Ev {
                        ins: lead,
                        role: Role::Sting,
                        midi,
                        vel,
                        dur,
                        late: 0.0,
                        string: 255,
                        mode,
                    });
                }
                1 => {
                    // The chord on degree `deg`, close, rolled a little.
                    let v = theory::voice_lead(
                        tonic,
                        mode,
                        deg,
                        0,
                        4,
                        tonic - 5 + 12 * oct as i32,
                        tonic + 14 + 12 * oct as i32,
                        &Voicing::default(),
                    );
                    for (j, &m) in v.as_slice().iter().enumerate() {
                        out.push(Ev {
                            ins: chord_ins,
                            role: Role::Sting,
                            midi: m,
                            vel: vel * 0.8,
                            dur,
                            late: 0.12 * j as f32,
                            string: j as u8,
                            mode,
                        });
                    }
                }
                2 => {
                    let mut m = tonic - 12 + 12 * oct as i32 + degree_semis(mode, deg as i32);
                    while m < tonic - 17 {
                        m += 12;
                    }
                    let bass = self.orch.bass.map(|b| b.0).unwrap_or(Ins::Bass);
                    out.push(Ev {
                        ins: bass,
                        role: Role::Sting,
                        midi: m as u8,
                        vel,
                        dur,
                        late: 0.0,
                        string: 255,
                        mode,
                    });
                }
                _ => {
                    out.push(Ev {
                        ins: hit,
                        role: Role::Sting,
                        midi: (tonic - 24) as u8,
                        vel,
                        dur: 1.0,
                        late: 0.0,
                        string: 255,
                        mode,
                    });
                }
            }
        }
    }

    fn lead(&mut self, out: &mut Events) {
        let phrase = ((self.bar / 4) % 4) as usize;
        let Some((ins, oct)) = self.orch.lead[phrase] else {
            return;
        };
        let at = ((self.bar % 4) as u32 * self.arr.metre.bar + self.in_bar) as u16;
        let tier_vel = [0.62, 0.72, 0.82, 0.92][self.arr.tier as usize];
        let tonic = self.lead_tonic() + 12 * oct as i32;
        for n in self.line.as_slice().iter().filter(|n| n.at == at) {
            let midi = self.midi(tonic, n.deg as i32);
            out.push(Ev {
                ins,
                role: Role::Lead,
                midi,
                vel: tier_vel * n.accent,
                dur: n.len as f32,
                late: 0.0,
                string: 255,
                mode: self.arr.mode,
            });
        }
    }

    fn counter(&mut self, out: &mut Events) {
        let Some((ins, kind, oct)) = self.orch.counter else {
            return;
        };
        let tonic = self.lead_tonic() + 12 * oct as i32;
        match kind {
            Counter::Guide => {
                let bar = self.arr.metre.bar;
                let cur = self.bars[(self.bar % 16) as usize];
                let change = self.in_bar == 0 || (cur.half != NO && self.in_bar == bar / 2);
                if !change {
                    return;
                }
                let root = self.chord() as i32;
                // The third or the seventh (or the fifth) nearest the last guide tone.
                let mut best = self.counter_deg;
                let mut bd = i32::MAX;
                for c in -4..=9 {
                    let rel = (c - root).rem_euclid(7);
                    if matches!(rel, 2 | 6 | 4) {
                        let cost = (c - self.counter_deg).abs() * 2 + if rel == 4 { 1 } else { 0 };
                        if cost < bd {
                            bd = cost;
                            best = c;
                        }
                    }
                }
                self.counter_deg = best;
                let midi = self.midi(tonic, best);
                out.push(Ev {
                    ins,
                    role: Role::Counter,
                    midi,
                    vel: 0.55,
                    dur: self.chord_left() as f32,
                    late: 0.0,
                    string: 255,
                    mode: self.arr.mode,
                });
            }
            Counter::Thirds => {
                let phrase = ((self.bar / 4) % 4) as usize;
                if self.orch.lead[phrase].is_none() {
                    return;
                }
                let lt = self.lead_tonic()
                    + 12 * self.orch.lead[phrase].map(|l| l.1).unwrap_or(0) as i32;
                let at = ((self.bar % 4) as u32 * self.arr.metre.bar + self.in_bar) as u16;
                let root = self.chord();
                for n in self.line.as_slice().iter().filter(|n| n.at == at) {
                    let mut d = n.deg as i32 - 2;
                    if at as u32 % self.arr.metre.beat == 0 && !theory::is_chord_tone(d, root) {
                        d = theory::snap(d, root, -1);
                    }
                    let midi = self.midi(lt + 12 * (oct as i32), d);
                    out.push(Ev {
                        ins,
                        role: Role::Counter,
                        midi,
                        vel: 0.5 * n.accent,
                        dur: n.len as f32,
                        late: 0.02,
                        string: 255,
                        mode: self.arr.mode,
                    });
                }
            }
        }
    }

    fn comp(&mut self, out: &mut Events, second: bool) {
        let Some((ins, comp)) = (if second {
            self.orch.comp2
        } else {
            self.orch.comp
        }) else {
            return;
        };
        let i = self.in_bar as u8;
        let tonic = self.lead_tonic();
        let root = self.chord();
        let mode = self.arr.mode;
        match comp {
            Comp::Strum {
                pat,
                strings,
                lo,
                hi,
            } => {
                let Some(&(_, down, vel)) = pat.iter().find(|p| p.0 == i) else {
                    return;
                };
                let v = theory::spread_voicing(
                    tonic,
                    mode,
                    root,
                    strings as usize,
                    lo as i32,
                    hi as i32,
                );
                let notes = v.as_slice();
                // Upstrokes catch the top strings only; a strum takes 8-25 ms.
                let n = notes.len();
                let (first, last) = if down {
                    (0, n)
                } else {
                    (n.saturating_sub(4), n)
                };
                let spread = if down { 0.07 } else { 0.05 };
                for (j, k) in (first..last).enumerate() {
                    let idx = if down { k } else { last - 1 - (k - first) };
                    let lv = vel * if down { 1.0 - 0.05 * j as f32 } else { 0.7 };
                    out.push(Ev {
                        ins,
                        role: Role::Comp,
                        midi: notes[idx],
                        vel: lv,
                        dur: 0.0,
                        late: spread * j as f32,
                        string: idx as u8,
                        mode,
                    });
                }
            }
            Comp::Arp { pat, lo, hi } => {
                let Some(&(_, idx, vel)) = pat.iter().find(|p| p.0 == i) else {
                    return;
                };
                let v = theory::spread_voicing(tonic, mode, root, 6, lo as i32, hi as i32);
                let notes = v.as_slice();
                if notes.is_empty() {
                    return;
                }
                let m = notes[(idx as usize) % notes.len()];
                out.push(Ev {
                    ins,
                    role: Role::Comp,
                    midi: m,
                    vel,
                    dur: 2.0,
                    late: 0.0,
                    string: (idx as usize % 6) as u8,
                    mode,
                });
            }
            Comp::Block {
                pat,
                voices,
                lo,
                hi,
            } => {
                let Some(&(_, vel, len)) = pat.iter().find(|p| p.0 == i) else {
                    return;
                };
                self.comp_v = theory::voice_lead(
                    tonic,
                    mode,
                    root,
                    0,
                    voices as usize,
                    lo as i32,
                    hi as i32,
                    &self.comp_v,
                );
                for (j, &m) in self.comp_v.as_slice().iter().enumerate() {
                    out.push(Ev {
                        ins,
                        role: Role::Comp,
                        midi: m,
                        vel,
                        dur: len as f32,
                        late: 0.01 * j as f32,
                        string: j as u8,
                        mode,
                    });
                }
            }
        }
    }

    fn pad(&mut self, out: &mut Events) {
        let bar = self.arr.metre.bar;
        let cur = self.bars[(self.bar % 16) as usize];
        let change = self.in_bar == 0 || (cur.half != NO && self.in_bar == bar / 2);
        if !change {
            return;
        }
        let tonic = self.lead_tonic();
        let mode = self.arr.mode;
        let root = self.chord();
        let left = self.chord_left() as f32;
        if let Some((ins, voices, color, lo, hi)) = self.orch.pad {
            self.pad_v = theory::voice_lead(
                tonic,
                mode,
                root,
                color,
                voices as usize,
                lo as i32,
                hi as i32,
                &self.pad_v,
            );
            for &m in self.pad_v.as_slice() {
                out.push(Ev {
                    ins,
                    role: Role::Pad,
                    midi: m,
                    vel: 0.6,
                    dur: left,
                    late: 0.0,
                    string: 255,
                    mode,
                });
            }
        }
        if let Some((lo, hi)) = self.orch.trem {
            self.trem_v =
                theory::voice_lead(tonic, mode, root, 0, 3, lo as i32, hi as i32, &self.trem_v);
            for &m in self.trem_v.as_slice() {
                out.push(Ev {
                    ins: Ins::StringsTrem,
                    role: Role::Tension,
                    midi: m,
                    vel: 0.5 + 0.15 * self.arr.danger as f32,
                    dur: left,
                    late: 0.0,
                    string: 255,
                    mode,
                });
            }
        }
    }

    fn bass(&mut self, out: &mut Events, duck: f32) {
        let Some((ins, pat)) = self.orch.bass else {
            return;
        };
        let i = self.in_bar as u8;
        let Some(&(_, tone, len, vel)) = pat.iter().find(|p| p.0 == i) else {
            return;
        };
        let bt = self.lead_tonic() - 12;
        let root = self.chord() as i32;
        let d = match tone {
            FIFTH => root + 4,
            OCT => root + 7,
            THIRD => root + 2,
            APPR => {
                let n = self.next_chord() as i32;
                if n == root {
                    root + 4
                } else if n > root {
                    n - 1
                } else {
                    n + 1
                }
            }
            _ => root,
        };
        let mut m = bt + degree_semis(self.arr.mode, d);
        let lo = bt - 5;
        while m < lo {
            m += 12;
        }
        while m >= lo + 12 + if tone == OCT { 12 } else { 0 } {
            m -= 12;
        }
        out.push(Ev {
            ins,
            role: Role::Bass,
            midi: m as u8,
            vel: vel * duck,
            dur: len,
            late: 0.0,
            string: 255,
            mode: self.arr.mode,
        });
    }

    fn perc(&mut self, out: &mut Events, duck: f32) {
        let i = self.in_bar as u8;
        let tonic = self.lead_tonic() - 12;
        let r = self.perc_rng.next_f32();
        let metre = self.arr.metre;
        for list in self.orch.perc {
            for &(ins, _, vel) in list.iter().filter(|p| p.1 == i) {
                let midi = if ins == Ins::Wood {
                    (tonic + degree_semis(self.arr.mode, 4) + 12) as u8
                } else {
                    tonic as u8
                };
                out.push(Ev {
                    ins,
                    role: Role::Perc,
                    midi,
                    vel: vel * duck,
                    dur: 1.0,
                    late: 0.0,
                    string: 255,
                    mode: self.arr.mode,
                });
            }
        }
        if let Some((ins, chance, vel)) = self.orch.ghost {
            let off = if metre.beat == 4 {
                i % 2 == 1
            } else {
                i % 2 == 1
            };
            if off && r < chance {
                out.push(Ev {
                    ins,
                    role: Role::Perc,
                    midi: tonic as u8,
                    vel: vel * (0.7 + 0.6 * r / chance.max(1e-3)) * duck,
                    dur: 1.0,
                    late: 0.0,
                    string: 255,
                    mode: self.arr.mode,
                });
            }
        }
        // A riser into the next phrase: starts at the half of the phrase's last bar.
        if self.orch.riser
            && self.bar % 4 == 3
            && self.in_bar == metre.bar / 2
            && self.sting.is_none()
        {
            out.push(Ev {
                ins: Ins::Riser,
                role: Role::Perc,
                midi: 60,
                vel: 0.8,
                dur: (metre.bar / 2) as f32,
                late: 0.0,
                string: 255,
                mode: self.arr.mode,
            });
        }
    }

    fn tension(&mut self, out: &mut Events) {
        let tonic = self.lead_tonic();
        if self.in_bar == 0 && self.orch.drone {
            let vel = 0.5 + 0.2 * self.arr.danger as f32;
            out.push(Ev {
                ins: Ins::Drone,
                role: Role::Tension,
                midi: (tonic - 12) as u8,
                vel,
                dur: self.arr.metre.bar as f32,
                late: 0.0,
                string: 255,
                mode: self.arr.mode,
            });
        }
        if let Some((ins, pat)) = self.orch.pulse {
            if let Some(&(_, vel)) = pat.iter().find(|p| p.0 == self.in_bar as u8) {
                out.push(Ev {
                    ins,
                    role: Role::Tension,
                    midi: (tonic - 24) as u8,
                    vel,
                    dur: 1.0,
                    late: 0.0,
                    string: 255,
                    mode: self.arr.mode,
                });
            }
        }
    }
}

impl<S: Style> Default for Writer<S> {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------------------------
// The generator
// ---------------------------------------------------------------------------------------------

const QUEUE: usize = 160;
pub const LOG_LEN: usize = 4096;
const CHANGE_LEN: usize = 256;
/// Peaks above this (-7 dBFS) are compressed.
const GLUE_THRESHOLD: f32 = 0.45;

/// A note as it started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteRec {
    pub sample: u64,
    pub step: u64,
    /// Bar and step within it.
    pub bar: u64,
    pub in_bar: u32,
    pub ins: Ins,
    pub role: Role,
    pub midi: u8,
    pub vel: f32,
    pub mode: u8,
    pub key: u8,
}

/// An arrangement change, as it took effect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChangeRec {
    pub sample: u64,
    pub step: u64,
    pub bar: u64,
    pub arr: Arr,
}

#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    at: u64,
    rec: NoteRec,
    ev: Ev,
    live: bool,
}

fn daypart(t: f32) -> u8 {
    let h = t.clamp(0.0, 1.0) * 24.0;
    if !(5.0..20.0).contains(&h) {
        NIGHT
    } else if h < 10.0 {
        MORNING
    } else if h < 17.0 {
        DAY
    } else {
        EVENING
    }
}

fn screen(a: f32, b: f32) -> f32 {
    1.0 - (1.0 - a.clamp(0.0, 1.0)) * (1.0 - b.clamp(0.0, 1.0))
}

/// One adaptive music style as a generator.
pub struct Music<S: Style> {
    sr: f32,
    w: Writer<S>,
    evs: Events,
    now: u64,
    to_step: f64,
    step_len: f64,
    bpm: f32,
    started: bool,
    queue: [Pending; QUEUE],
    next_due: u64,
    band: Box<Band>,
    chip: Option<Box<ChipBand>>,
    human: Rng,
    hall: Box<Cavern>,
    level: f32,
    room_amt: f32,
    tone_hz: f32,
    tone_lp: [OnePole; 2],
    env: f32,
    env_release: f32,
    glue: f32,
    buf_l: [f32; BLOCK],
    buf_r: [f32; BLOCK],
    buf_s: [f32; BLOCK],
    log: Vec<NoteRec>,
    log_n: u64,
    changes: Vec<ChangeRec>,
    changes_n: u64,
}

fn ring<T: Copy>(buf: &[T], n: u64) -> Vec<T> {
    let len = buf.len() as u64;
    let first = n.saturating_sub(len);
    (first..n).map(|i| buf[(i % len) as usize]).collect()
}

impl<S: Style> Music<S> {
    /// Every note started so far, oldest first (the last [`LOG_LEN`]).
    pub fn notes(&self) -> Vec<NoteRec> {
        ring(&self.log, self.log_n)
    }
    pub fn note_count(&self) -> u64 {
        self.log_n
    }
    pub fn changes(&self) -> Vec<ChangeRec> {
        ring(&self.changes, self.changes_n)
    }
    pub fn arrangement(&self) -> &Arr {
        self.w.arrangement()
    }
    pub fn tempo_bpm(&self) -> f32 {
        self.bpm
    }
    pub fn writer(&self) -> &Writer<S> {
        &self.w
    }
    /// Length of one step in samples (at the current tempo).
    pub fn step_samples(&self) -> f64 {
        self.step_len
    }

    fn scene(x: &[f32], p: &MusicParams) -> Scene {
        let dp = p.daypart.round() as u8;
        Scene {
            intensity: screen(x[0], p.scene_intensity),
            danger: screen(x[1], p.scene_danger),
            mood: (x[2] + p.scene_mood).clamp(0.0, 1.0),
            energy: (x[3] + p.scene_energy).clamp(0.0, 1.0),
            daypart: if dp == 0 { daypart(x[4]) } else { dp - 1 },
            underground: screen(x[5], p.scene_underground),
            theme: (((x[6].clamp(0.0, 1.0) * 8.0) as u8).min(7) + p.variation.round() as u8) % 8,
            key: p.key.round() as u8,
            seed: p.seed.round() as u32,
            duck: p.duck,
        }
    }

    fn target_bpm(&self, x: &[f32], p: &MusicParams) -> f32 {
        let e = (x[3] + p.scene_energy).clamp(0.0, 1.0);
        S::BPM * p.tempo * (0.88 + 0.24 * e) * S::tempo(self.w.arrangement())
    }

    fn do_step(&mut self, s: &Scene, p: &MusicParams) {
        let step = self.w.steps();
        let (bar, in_bar) = self.w.position();
        self.w.step(s, &mut self.evs);
        if self.w.changed() {
            let rec = ChangeRec {
                sample: self.now,
                step,
                bar,
                arr: *self.w.arrangement(),
            };
            let i = (self.changes_n % CHANGE_LEN as u64) as usize;
            self.changes[i] = rec;
            self.changes_n += 1;
        }
        let a = *self.w.arrangement();
        let metre = a.metre;
        // Swing: the off-beat 8ths of simple metres lean late (toward a triplet).
        let swing = if metre.beat == 4 && in_bar % 4 == 2 {
            S::SWING * p.swing * 0.66
        } else {
            0.0
        };
        let downbeat = in_bar == 0;
        // Pads change with the chord, together.
        let mut pads = [0u8; 6];
        let mut pad_n = 0;
        for k in 0..self.evs.n {
            let ev = self.evs.ev[k];
            if ev.ins == Ins::Pad && pad_n < 6 {
                pads[pad_n] = ev.midi;
                pad_n += 1;
            }
        }
        if pad_n > 0 {
            self.band.pad_keep(&pads[..pad_n]);
        }
        for k in 0..self.evs.n {
            let mut ev = self.evs.ev[k];
            // Bass and drums are tighter than the melody; the first note is exactly on time.
            let spread = match ev.role {
                Role::Bass => 0.025,
                Role::Perc => 0.035,
                Role::Pad | Role::Tension => 0.0,
                _ => 0.06,
            };
            let h = p.humanize;
            let human = if step == 0 {
                0.0
            } else {
                self.human.next_f32() * spread * h * if downbeat { 0.5 } else { 1.0 }
            };
            ev.vel = (ev.vel * (1.0 + (self.human.next_f32() - 0.5) * 0.22 * h)).clamp(0.0, 1.0);
            let late = ev.late
                + human
                + if matches!(ev.role, Role::Pad | Role::Tension) {
                    0.0
                } else {
                    swing
                };
            let at = self.now + (late.max(0.0) as f64 * self.step_len) as u64;
            let rec = NoteRec {
                sample: at,
                step,
                bar,
                in_bar,
                ins: ev.ins,
                role: ev.role,
                midi: ev.midi,
                vel: ev.vel,
                mode: ev.mode,
                key: a.key,
            };
            if let Some(slot) = self.queue.iter_mut().find(|q| !q.live) {
                *slot = Pending {
                    at,
                    rec,
                    ev,
                    live: true,
                };
                self.next_due = self.next_due.min(at);
            }
        }
        if downbeat && !self.w.orch().drone {
            self.band.drone_off();
        }
    }

    fn fire_due(&mut self, p: &MusicParams) {
        let mut next = u64::MAX;
        for k in 0..QUEUE {
            let q = self.queue[k];
            if !q.live {
                continue;
            }
            if q.at <= self.now {
                self.queue[k].live = false;
                self.start(&q.rec, &q.ev, p);
            } else {
                next = next.min(q.at);
            }
        }
        self.next_due = next;
    }

    fn start(&mut self, rec: &NoteRec, ev: &Ev, p: &MusicParams) {
        let mut r = *rec;
        r.sample = self.now;
        let i = (self.log_n % LOG_LEN as u64) as usize;
        self.log[i] = r;
        self.log_n += 1;
        let amp = match ev.role {
            Role::Lead => p.lead,
            Role::Counter => p.counter,
            Role::Comp => p.comp,
            Role::Bass => p.bass,
            Role::Pad => p.pad,
            Role::Perc => p.perc,
            Role::Tension => p.tension,
            Role::Sting => p.sting_level,
        };
        let hold = (ev.dur as f64 * self.step_len * 0.94) as u32;
        let play = Play {
            ins: ev.ins,
            midi: ev.midi,
            vel: ev.vel,
            hold,
            string: ev.string,
            amp,
            tie: matches!(ev.role, Role::Pad | Role::Counter | Role::Tension),
        };
        if let Some(chip) = self.chip.as_mut() {
            chip.play(&play, ev.role, self.step_len as f32);
        } else {
            self.band.play(&play);
        }
    }
}

impl<S: Style> Generator for Music<S> {
    type P = MusicParams;
    const NAME: &'static str = S::NAME;
    const CATEGORY: &'static str = "music";
    const DOC: &'static str = S::DOC;
    const INPUTS: &'static [InputSpec] = INPUTS;
    /// The writer reads the inputs at bar starts; tempo and mix glide by themselves.
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, MusicParams)> {
        S::presets()
    }

    fn new(sr: f32) -> Self {
        let seed = S::NAME.bytes().fold(0x811C_9DC5u32, |h, b| {
            (h ^ b as u32).wrapping_mul(0x0100_0193)
        });
        Music {
            sr,
            w: Writer::new(),
            evs: Events::default(),
            now: 0,
            to_step: 0.0,
            step_len: 1.0,
            bpm: S::BPM,
            started: false,
            queue: [Pending::default(); QUEUE],
            next_due: u64::MAX,
            band: Box::new(Band::new(sr, seed)),
            chip: if S::CHIP {
                Some(Box::new(ChipBand::new(sr)))
            } else {
                None
            },
            human: Rng::new(mix_seed(seed ^ 0x4A_0001)),
            hall: Box::new(Cavern::new(sr)),
            level: 1.0,
            room_amt: 1.0,
            tone_hz: 16000.0,
            tone_lp: [OnePole::default(); 2],
            env: 0.0,
            env_release: (-6.91 / (0.12 * sr)).exp(),
            glue: 1.0,
            buf_l: [0.0; BLOCK],
            buf_r: [0.0; BLOCK],
            buf_s: [0.0; BLOCK],
            log: vec![NoteRec::default(); LOG_LEN],
            log_n: 0,
            changes: vec![ChangeRec::default(); CHANGE_LEN],
            changes_n: 0,
        }
    }

    fn trigger(&mut self, _x: &[f32], p: &MusicParams) {
        self.w.queue_sting(p.sting.round() as u8);
    }

    fn block(&mut self, x: &[f32], p: &MusicParams, out: &mut [f32]) {
        let mut q = *p;
        q.width = 0.0;
        let mut right = [0.0f32; BLOCK];
        let n = out.len().min(BLOCK);
        self.block_stereo(x, &q, &mut out[..n], &mut right[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &MusicParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let frames = left.len().min(BLOCK);
        let dt = frames as f32 / sr;
        let scene = Self::scene(x, p);
        let first = !self.started;
        if first {
            self.do_step(&scene, p);
        }
        let target = self.target_bpm(x, p);
        if first {
            self.bpm = target;
        } else {
            self.bpm += (target - self.bpm) * settle_coef(2.5, dt);
        }
        let a = *self.w.arrangement();
        self.step_len = 60.0 / self.bpm as f64 / a.metre.beat as f64 * sr as f64;
        if first {
            self.to_step = self.step_len;
            self.started = true;
        }
        let orch = *self.w.orch();
        let k = if first { 1.0 } else { settle_coef(1.5, dt) };
        let night = a.daypart == NIGHT;
        self.level += (orch.level - self.level) * k;
        self.room_amt += (orch.room - self.room_amt) * k;
        let tone_target =
            16000.0 * if night { 0.55 } else { 1.0 } * if a.under { 0.6 } else { 1.0 };
        self.tone_hz += (tone_target - self.tone_hz) * k;
        let tone = hz_coef(self.tone_hz, sr);
        let (scale, rt, damp) = S::HALL;
        let rt = rt * if a.under { 1.8 } else { 1.0 } * if night { 1.15 } else { 1.0 };
        self.hall.set(
            scale * if a.under { 1.6 } else { 1.0 },
            rt,
            damp,
            if a.under { 0.25 } else { 0.0 },
            0.3,
        );
        let master = p.gain * self.level * S::GAIN;
        let room = p.room * self.room_amt;
        let w = p.width;
        let mut done = 0;
        // Render in pieces that end at step boundaries, so notes start on their sample.
        while done < frames {
            if self.to_step <= 0.0 {
                self.do_step(&scene, p);
                self.to_step += self.step_len;
            }
            if self.now >= self.next_due {
                self.fire_due(p);
            }
            // Up to the next step or due note, so notes start on their sample.
            let mut n = (frames - done).min(self.to_step.ceil().max(1.0) as usize);
            if self.next_due > self.now {
                n = n.min((self.next_due - self.now) as usize).max(1);
            }
            let (l, r, s) = (
                &mut self.buf_l[..n],
                &mut self.buf_r[..n],
                &mut self.buf_s[..n],
            );
            if let Some(chip) = self.chip.as_mut() {
                chip.render(l, s);
                for i in 0..n {
                    r[i] = l[i];
                }
            } else {
                self.band.render(l, r, s, w, 1.0);
            }
            for i in 0..n {
                let (hl, hr) = self.hall.tick(s[i] * room * 0.5);
                let m = 0.5 * (hl + hr);
                let sd = 0.5 * (hl - hr) * w;
                let yl = self.tone_lp[0].lp(l[i] + m + sd, tone) * master;
                let yr = self.tone_lp[1].lp(r[i] + m - sd, tone) * master;
                let pk = yl.abs().max(yr.abs());
                self.env = if pk > self.env {
                    pk
                } else {
                    self.env * self.env_release
                };
                let g = if self.env > GLUE_THRESHOLD {
                    (GLUE_THRESHOLD / self.env).powf(0.6)
                } else {
                    1.0
                };
                self.glue += (g - self.glue) * if g < self.glue { 0.25 } else { 0.002 };
                left[done + i] = yl * self.glue;
                right[done + i] = yr * self.glue;
            }
            self.now += n as u64;
            self.to_step -= n as f64;
            done += n;
        }
    }
}

/// A preset helper: the defaults with a scene.
pub fn preset(f: impl FnOnce(&mut MusicParams)) -> MusicParams {
    let mut p = MusicParams::default();
    f(&mut p);
    p
}

/// The chord-root degree in force on bar `bar` of a section from `p` (for tests).
pub fn section_chord(p: &Period, bar: usize) -> i8 {
    theory::section_bars(p)[bar % 16].root
}

pub use theory::MODE_NAMES;
