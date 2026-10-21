//! The composer behind `jungle_music`: harmony, motifs and rhythm patterns on a 16th-note grid.
//!
//! It is pure and allocation free: [`Composer::step`] is called once per 16th note and returns
//! the notes that start on it. Everything it decides comes from the seed and the scene it is
//! given, so the same seed and the same scene give the same notes.
//!
//! * **Form.** A bar is 16 steps, a phrase 4 bars, a section 4 phrases (16 bars). The chords
//!   follow one 4-bar progression per section. Each phrase is a 2-bar *call* (marimba) and a
//!   2-bar *response* (flute); the phrases of a section run A A B A, A being the section's theme
//!   (the same in every section) and B a contrasting motif (new each section).
//! * **Motifs** are written in scale degrees relative to the chord's root, so a motif follows
//!   the chords (a sequence) and comes back identical whenever the chords do. Notes on the beat
//!   are chord tones; between beats they move mostly by step. A response is the call echoed,
//!   inverted or answered a step lower, ending open (on the fifth) or closed (on the root).
//! * **Harmony.** Day is major (Ionian, sometimes Mixolydian for colour, the melody kept to the
//!   pentatonic); night is Lydian (dreamy); danger turns it Dorian, then Phrygian. Modes share
//!   the tonic, so the theme stays recognisable as it darkens. All notes come from the mode.
//! * **Rhythm** comes from written patterns and Euclidean rhythms, thinned or filled by the
//!   intensity; the generator adds swing and humanised timing and velocity.
//! * **Changes land musically.** The scene is read at bar starts only: rising intensity and the
//!   harmony (danger, caves) change on the next bar, falling intensity and night on the next
//!   phrase.

use crate::dsp::euclid;
use crate::math::Rng;

/// Mode pitch classes above the tonic.
pub const MODES: [[u8; 7]; 5] = [
    [0, 2, 4, 5, 7, 9, 11], // Ionian
    [0, 2, 4, 5, 7, 9, 10], // Mixolydian
    [0, 2, 4, 6, 7, 9, 11], // Lydian
    [0, 2, 3, 5, 7, 9, 10], // Dorian
    [0, 1, 3, 5, 7, 8, 10], // Phrygian
];
pub const MODE_NAMES: [&str; 5] = ["Ionian", "Mixolydian", "Lydian", "Dorian", "Phrygian"];
const IONIAN: u8 = 0;
const MIXOLYDIAN: u8 = 1;
const LYDIAN: u8 = 2;
const DORIAN: u8 = 3;
const PHRYGIAN: u8 = 4;

/// 4-bar progressions (chord roots in scale degrees) per mode.
const PROGRESSIONS: [[[i8; 4]; 3]; 5] = [
    [[0, 4, 5, 3], [0, 5, 3, 4], [0, 3, 0, 4]],
    [[0, 6, 3, 0], [0, 6, 0, 3], [0, 3, 6, 0]],
    [[0, 1, 0, 1], [0, 1, 4, 0], [0, 1, 5, 1]],
    [[0, 3, 0, 3], [0, 6, 3, 0], [0, 2, 3, 0]],
    [[0, 1, 0, 1], [0, 1, 6, 0], [0, 5, 1, 0]],
];

/// Instruments (and voices of the two-tongued log drum and hand drum).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Inst {
    #[default]
    Marimba,
    Kalimba,
    Flute,
    Bass,
    LogLow,
    LogHigh,
    HandBass,
    HandTone,
    Shaker,
    Cabasa,
    Pad,
    Drone,
}

impl Inst {
    pub const ALL: [Inst; 12] = [
        Inst::Marimba,
        Inst::Kalimba,
        Inst::Flute,
        Inst::Bass,
        Inst::LogLow,
        Inst::LogHigh,
        Inst::HandBass,
        Inst::HandTone,
        Inst::Shaker,
        Inst::Cabasa,
        Inst::Pad,
        Inst::Drone,
    ];
    /// Instruments with a pitch from the scale.
    pub fn pitched(self) -> bool {
        !matches!(self, Inst::HandBass | Inst::HandTone | Inst::Shaker | Inst::Cabasa)
    }
    pub fn name(self) -> &'static str {
        ["marimba", "kalimba", "flute", "bass", "log drum low", "log drum high", "hand drum bass", "hand drum tone", "shaker", "cabasa", "pad", "drone"][self as usize]
    }
}

/// Which mix level a note answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Layer {
    #[default]
    Lead,
    Harmony,
    Bass,
    Perc,
    Pad,
}

/// One note starting on this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ev {
    pub inst: Inst,
    pub layer: Layer,
    pub midi: u8,
    /// 0..1.
    pub vel: f32,
    /// Length in steps (sustained instruments release after it; struck ones ring on).
    pub dur: f32,
    /// Lateness in steps (swing and humanising are added by the generator).
    pub late: f32,
}

pub const MAX_EVENTS: usize = 24;

/// The notes of one step.
#[derive(Clone, Copy, Debug)]
pub struct Events {
    pub ev: [Ev; MAX_EVENTS],
    pub n: usize,
}

impl Default for Events {
    fn default() -> Self {
        Events { ev: [Ev::default(); MAX_EVENTS], n: 0 }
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

/// The game state the composer reads at bar starts (all 0..1).
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    pub intensity: f32,
    pub danger: f32,
    /// 1 = full day, 0 = night.
    pub daylight: f32,
    pub underground: f32,
    /// `mix/ambience_friendly`: sparser and less bright.
    pub ambience: f32,
    pub key: u8,
    pub seed: u32,
}

/// The arrangement in force: decided at bar starts, held through the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arrangement {
    /// 0 explore (calm), 1 active, 2 chase.
    pub tier: u8,
    /// Intensity within the tier, in tenths (0..10).
    pub density: u8,
    /// 0 none, 1 tense (Dorian), 2 danger (Phrygian).
    pub danger: u8,
    pub night: bool,
    pub cave: bool,
    pub mode: u8,
    pub key: u8,
}

impl Arrangement {
    /// How far into the chase the tempo should go, 0..1.
    pub fn chase(&self) -> f32 {
        if self.tier < 2 {
            0.0
        } else {
            (0.5 + 0.5 * (self.density as f32 / 10.0 - 0.7) / 0.3).clamp(0.5, 1.0)
        }
    }
}

/// A note of a motif: start step (0..31 over two bars), length in steps, scale degree relative
/// to the chord root.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct MNote {
    at: u8,
    len: u8,
    deg: i8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Motif {
    n: usize,
    notes: [MNote; 14],
}

impl Motif {
    fn push(&mut self, at: u8, deg: i8) {
        if self.n < self.notes.len() {
            self.notes[self.n] = MNote { at, len: 0, deg };
            self.n += 1;
        }
    }
    fn finish(&mut self) {
        for i in 0..self.n {
            let next = if i + 1 < self.n { self.notes[i + 1].at } else { 32 };
            let bar_end = if self.notes[i].at < 16 { 16 } else { 32 };
            self.notes[i].len = (next.min(bar_end) - self.notes[i].at).max(1);
        }
    }
}

/// A call and its two responses (open: ends on the fifth; closed: on the root).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Theme {
    call: Motif,
    open: Motif,
    close: Motif,
}

/// First bars of calls, in 16ths.
const CALL_BAR1: [&[u8]; 6] = [&[0, 3, 6, 8, 12], &[0, 2, 4, 8, 10, 12], &[0, 4, 6, 10, 12], &[2, 4, 6, 8, 12], &[0, 3, 6, 10, 12, 14], &[0, 2, 3, 6, 8, 12]];
/// Second bars: fewer notes, the last held.
const CALL_BAR2: [&[u8]; 5] = [&[0, 2, 4], &[0, 3, 6], &[0, 4], &[0, 2, 6, 8], &[0, 6, 8]];

fn is_chord_tone(d: i8) -> bool {
    matches!(d.rem_euclid(7), 0 | 2 | 4)
}

/// The nearest chord tone (0, 2 or 4 above the root in any octave), preferring `dir`.
fn snap(d: i8, dir: i8) -> i8 {
    if is_chord_tone(d) {
        d
    } else if is_chord_tone(d + dir) {
        d + dir
    } else {
        d - dir
    }
}

/// A short random walk mostly by step, turning after leaps and at the range's edges.
fn walk(rng: &mut Rng, d: i8, dir: &mut i8) -> i8 {
    let r = rng.next_f32();
    let step = if r < 0.6 {
        *dir
    } else if r < 0.8 {
        *dir = -*dir;
        *dir
    } else if r < 0.95 {
        let s = 2 * *dir;
        *dir = -*dir;
        s
    } else {
        0
    };
    let mut nd = d + step;
    if !(-2..=9).contains(&nd) {
        *dir = -*dir;
        nd = d + *dir;
    }
    nd
}

fn gen_call(rng: &mut Rng, high: bool) -> Motif {
    let mut m = Motif::default();
    let r1 = CALL_BAR1[(rng.next_u32() % CALL_BAR1.len() as u32) as usize];
    let r2 = CALL_BAR2[(rng.next_u32() % CALL_BAR2.len() as u32) as usize];
    let starts: [i8; 4] = if high { [4, 7, 7, 4] } else { [0, 2, 4, 2] };
    let mut d = starts[(rng.next_u32() % 4) as usize];
    let mut dir: i8 = if high || d >= 4 { -1 } else { 1 };
    let mut prev = i8::MIN;
    for (i, &at) in r1.iter().enumerate() {
        if i > 0 {
            d = walk(rng, d, &mut dir);
        }
        if at % 4 == 0 {
            d = snap(d, dir);
            // Snapping onto the note just played would stall the line: take the next chord tone.
            if d == prev {
                d = snap(d + 2 * dir, dir);
            }
        }
        m.push(at, d);
        prev = d;
    }
    for (i, &at) in r2.iter().enumerate() {
        d = if i == 0 { snap(d + dir, dir) } else { walk(rng, d, &mut dir) };
        if at % 4 == 0 {
            d = snap(d, dir);
        }
        if i + 1 == r2.len() {
            // A call ends open: on the third or fifth.
            d = if (d - 2).abs() <= (d - 4).abs() { 2 } else { 4 };
        }
        if d == prev && i + 1 < r2.len() {
            d += dir;
        }
        m.push(16 + at, d);
        prev = d;
    }
    m.finish();
    m
}

/// The response to `call`: its first bar echoed (kind 0), inverted (1) or a third lower (2),
/// then a second bar of rhythm `r2` that steps down (or up) to `last` (0 closed, 4 open).
fn gen_response(call: &Motif, kind: u32, last: i8, r2: &[u8]) -> Motif {
    let mut m = Motif::default();
    let first = call.notes[0].deg;
    let mut prev = i8::MIN;
    for n in call.notes[..call.n].iter().filter(|n| n.at < 16) {
        let d = n.deg;
        let mut nd = match kind {
            1 => (2 * first - d).clamp(-2, 9),
            2 => d - 2,
            _ => d,
        };
        if n.at % 4 == 0 {
            nd = snap(nd, -1);
        }
        if nd == prev {
            nd -= 1;
        }
        m.push(n.at, nd);
        prev = nd;
    }
    let mut d = prev;
    for (i, &at) in r2.iter().enumerate() {
        d = if i + 1 == r2.len() {
            last
        } else if d > last + 1 {
            d - 1
        } else if d < last - 1 {
            d + 1
        } else {
            d + 1 + (d >= last) as i8
        };
        m.push(16 + at, d);
    }
    m.finish();
    if m.n > 0 {
        // The last note is held to the end.
        m.notes[m.n - 1].len = 32 - m.notes[m.n - 1].at;
    }
    m
}

fn gen_theme(rng: &mut Rng, high: bool) -> Theme {
    let call = gen_call(rng, high);
    let kind = rng.next_u32() % 3;
    let r2 = CALL_BAR2[(rng.next_u32() % CALL_BAR2.len() as u32) as usize];
    Theme { call, open: gen_response(&call, kind, 4, r2), close: gen_response(&call, kind, 0, r2) }
}

/// Scale degree (any octave) to semitones above the tonic.
#[inline]
pub fn degree_semis(mode: u8, deg: i32) -> i32 {
    let m = &MODES[mode as usize % MODES.len()];
    12 * deg.div_euclid(7) + m[deg.rem_euclid(7) as usize] as i32
}

/// MIDI note of the tonic in the lead register (A3 .. G#4).
#[inline]
pub fn lead_tonic(key: u8) -> i32 {
    57 + ((key as i32 + 3) % 12)
}

#[inline]
fn hash(a: u32, b: u32) -> u32 {
    crate::blocks::mix_seed(a ^ b.wrapping_mul(0x9E37_79B9))
}

/// The composer: call [`Composer::step`] once per 16th note.
#[derive(Clone, Debug)]
pub struct Composer {
    /// Steps since the start.
    step: u64,
    arr: Arrangement,
    /// Whether the arrangement changed at the last bar start.
    changed: bool,
    started: bool,
    seed: u32,
    theme: Theme,
    b: Theme,
    prog: [i8; 4],
    /// Chord root (degree) of this bar and the next.
    chord: i8,
    next_chord: i8,
    /// Last lead note (absolute degree), for folding leaps into the octave.
    last_lead: i32,
    /// Pentatonic melody (day modes).
    penta: bool,
    perc_rng: Rng,
    bass_variant: u32,
    log_variant: u32,
}

impl Composer {
    pub fn new() -> Self {
        Composer {
            step: 0,
            arr: Arrangement::default(),
            changed: false,
            started: false,
            seed: u32::MAX,
            theme: Theme::default(),
            b: Theme::default(),
            prog: [0; 4],
            chord: 0,
            next_chord: 0,
            last_lead: 0,
            penta: true,
            perc_rng: Rng::new(1),
            bass_variant: 0,
            log_variant: 0,
        }
    }

    pub fn arrangement(&self) -> &Arrangement {
        &self.arr
    }

    /// Steps since the start (the next step to play).
    pub fn steps(&self) -> u64 {
        self.step
    }

    /// True right after a bar start that changed the arrangement.
    pub fn changed(&self) -> bool {
        self.changed
    }

    pub fn chord_root(&self) -> i8 {
        self.chord
    }

    fn reseed(&mut self, seed: u32) {
        self.seed = seed;
        let mut rng = Rng::new(hash(seed, 0xA11CE));
        self.theme = gen_theme(&mut rng, false);
        self.perc_rng = Rng::new(hash(seed, 0xD2));
        self.bass_variant = hash(seed, 0xBA55) % 2;
        self.log_variant = hash(seed, 0x106) % 3;
    }

    fn section_setup(&mut self, section: u64) {
        let mut rng = Rng::new(hash(self.seed, 0xB000 + section as u32));
        self.b = gen_theme(&mut rng, true);
        let mode = self.arr.mode as usize;
        let k = hash(self.seed ^ mode as u32, section as u32 / 2) % 3;
        self.prog = PROGRESSIONS[mode][k as usize];
    }

    /// The arrangement for a scene, with hysteresis from the current one.
    fn target(&self, s: &Scene) -> Arrangement {
        let cur = &self.arr;
        let up = |v: f32, lo: f32, was: bool| if was { v > lo - 0.05 } else { v > lo + 0.05 };
        let tier = if up(s.intensity, 0.67, cur.tier >= 2) {
            2
        } else if up(s.intensity, 0.33, cur.tier >= 1) {
            1
        } else {
            0
        };
        let danger = if up(s.danger, 0.65, cur.danger >= 2) {
            2
        } else if up(s.danger, 0.3, cur.danger >= 1) {
            1
        } else {
            0
        };
        let night = !up(s.daylight, 0.35, !cur.night);
        let cave = up(s.underground, 0.5, cur.cave);
        let mode = self.mode_for(danger, night);
        Arrangement { tier, density: (s.intensity * 10.0).round() as u8, danger, night, cave, mode, key: s.key % 12 }
    }

    fn mode_for(&self, danger: u8, night: bool) -> u8 {
        let section = self.step / 256;
        match danger {
            2 => PHRYGIAN,
            1 => DORIAN,
            _ if night => LYDIAN,
            _ if section % 2 == 1 && hash(self.seed, section as u32) % 3 == 0 => MIXOLYDIAN,
            _ => IONIAN,
        }
    }

    fn bar_start(&mut self, s: &Scene) {
        let bar = self.step / 16;
        let phrase_start = bar % 4 == 0;
        let section_start = bar % 16 == 0;
        if !self.started || (phrase_start && s.seed != self.seed) {
            self.reseed(s.seed);
        }
        let t = self.target(s);
        let old = self.arr;
        let mut a = old;
        if !self.started {
            a = t;
        } else {
            // Up on the next bar, down on the next phrase.
            if t.tier > a.tier || phrase_start {
                a.tier = t.tier;
            }
            a.density = if t.tier == a.tier { t.density } else { a.density };
            a.danger = t.danger;
            a.cave = t.cave;
            if phrase_start {
                a.night = t.night;
                a.key = t.key;
            }
            // The mode follows danger on any bar; night and the day modes' colour change with
            // the phrase.
            if a.danger != old.danger || phrase_start {
                a.mode = self.mode_for(a.danger, a.night);
            }
        }
        self.changed = self.started && a != old;
        let mode_changed = a.mode != old.mode || !self.started;
        self.arr = a;
        if section_start || mode_changed {
            self.section_setup(bar / 16);
        }
        self.penta = matches!(a.mode, IONIAN | MIXOLYDIAN);
        self.chord = self.prog[(bar % 4) as usize];
        self.next_chord = self.prog[((bar + 1) % 4) as usize];
        if phrase_start {
            self.last_lead = self.chord as i32 + 2;
        }
        self.started = true;
    }

    /// The notes starting on the next 16th step, from scene `s`.
    pub fn step(&mut self, s: &Scene, out: &mut Events) {
        out.n = 0;
        if self.step % 16 == 0 {
            self.bar_start(s);
        } else {
            self.changed = false;
        }
        let i = (self.step % 16) as u32;
        let bar = self.step / 16;
        self.lead(i, bar, s, out);
        self.harmony(i, bar, s, out);
        self.bass(i, out);
        self.perc(i, bar, s, out);
        self.step += 1;
    }

    fn midi(&self, base: i32, deg: i32) -> u8 {
        (base + degree_semis(self.arr.mode, deg)).clamp(24, 108) as u8
    }

    fn lead(&mut self, i: u32, bar: u64, s: &Scene, out: &mut Events) {
        let a = self.arr;
        let phrase_bar = (bar % 4) as u32;
        let phrase = (bar / 4) % 4;
        let calling = phrase_bar < 2;
        // Night and caves leave space: they rest on every other phrase's response.
        if !calling && (a.cave || (a.night && phrase % 2 == 1)) {
            return;
        }
        let theme = if phrase == 2 { &self.b } else { &self.theme };
        let m = if calling {
            &theme.call
        } else if phrase % 2 == 0 {
            &theme.open
        } else {
            &theme.close
        };
        let at = ((phrase_bar % 2) * 16 + i) as u8;
        let Some(k) = m.notes[..m.n].iter().position(|n| n.at == at) else { return };
        let note = m.notes[k];
        // A closing response comes home to the tonic, whatever the chord.
        let home = !calling && phrase % 2 == 1 && k + 1 == m.n;
        // Fold leaps of more than a fifth into the octave, so the line moves smoothly over
        // the chord changes.
        let mut d = if home { 0 } else { self.chord as i32 + note.deg as i32 };
        while d - self.last_lead > 4 {
            d -= 7;
        }
        while self.last_lead - d > 4 {
            d += 7;
        }
        // Keep it in the lead register (an octave and a half from the fifth below the tonic).
        while d > 9 {
            d -= 7;
        }
        while d < -3 {
            d += 7;
        }
        // Day melodies keep to the pentatonic: the fourth and seventh move on in the line's
        // direction.
        if self.penta && matches!(d.rem_euclid(7), 3 | 6) {
            d += if d >= self.last_lead { 1 } else { -1 };
        }
        self.last_lead = d;
        let tonic = lead_tonic(a.key);
        let (inst, base) = match (calling, a.night, a.cave) {
            (_, _, true) => (Inst::Kalimba, tonic),
            // Night: the low bamboo flute calls, the marimba answers softly.
            (true, true, _) => (Inst::Flute, tonic - 12),
            (false, true, _) => (Inst::Marimba, tonic),
            (true, false, _) => (Inst::Marimba, if a.danger == 2 { tonic - 12 } else { tonic }),
            (false, false, _) => (Inst::Flute, tonic),
        };
        let first = at == 0 || at == 16;
        let tier_vel = [0.55, 0.7, 0.85][a.tier as usize];
        let vel = tier_vel * if first { 1.0 } else if at % 4 == 0 { 0.85 } else { 0.72 };
        let quiet = if a.night || a.cave { 0.75 } else { 1.0 };
        out.push(Ev { inst, layer: Layer::Lead, midi: self.midi(base, d), vel: vel * quiet * (1.0 - 0.2 * s.ambience), dur: note.len as f32, late: 0.0 });
    }

    fn harmony(&mut self, i: u32, bar: u64, s: &Scene, out: &mut Events) {
        let a = self.arr;
        let tonic = lead_tonic(a.key);
        let c = self.chord as i32;
        if i == 0 {
            // Pad chord: a close voicing an octave below the lead, with the ninth at night.
            let n = if a.night { 4 } else { 3 };
            for (k, t) in [0, 2, 4, 8].iter().take(n).enumerate() {
                let mut m = tonic - 12 + degree_semis(a.mode, c + t);
                while m >= tonic + 2 {
                    m -= 12;
                }
                while m < tonic - 10 {
                    m += 12;
                }
                let _ = k;
                out.push(Ev { inst: Inst::Pad, layer: Layer::Pad, midi: m as u8, vel: 1.0, dur: 16.0, late: 0.0 });
            }
            if a.danger > 0 || a.cave {
                out.push(Ev { inst: Inst::Drone, layer: Layer::Pad, midi: (tonic - 24) as u8, vel: if a.danger > 0 { 0.5 + 0.25 * a.danger as f32 } else { 0.4 }, dur: 16.0, late: 0.0 });
            }
        }
        // Kalimba arpeggio on 8ths (16ths in a chase): Euclidean, fuller with intensity, thinner
        // with danger, at night and under the ambience.
        let calling = bar % 4 < 2;
        if !a.cave {
            let dens = a.density as f32 / 10.0;
            let (steps, hits) = match a.tier {
                0 => (8, 2.0 + 3.0 * dens / 0.33),
                1 => (8, 5.0 + 2.0 * (dens - 0.33) / 0.33),
                _ => (8, 7.0 + 1.5 * (dens - 0.67) / 0.33),
            };
            let thin = (1.0 - 0.6 * a.danger as f32 / 2.0) * if a.night { 0.4 } else { 1.0 } * (1.0 - 0.4 * s.ambience);
            let hits = (hits * thin).round().clamp(0.0, steps as f32) as u32;
            let pos = if steps == 8 { (i % 2 == 0).then_some(i / 2) } else { Some(i) };
            if let Some(p) = pos {
                if hits > 0 && euclid(p, hits, steps, 0) {
                    const ARP: [i32; 8] = [0, 2, 4, 7, 4, 2, 7, 4];
                    let d = c + ARP[(p % 8) as usize];
                    let mut m = tonic + degree_semis(a.mode, d);
                    if m > tonic + 16 {
                        m -= 12;
                    }
                    let vel = (if p % 4 == 0 { 0.6 } else { 0.45 }) * if calling { 0.8 } else { 1.0 } * if steps == 16 { 0.7 } else { 1.0 };
                    out.push(Ev { inst: Inst::Kalimba, layer: Layer::Harmony, midi: m as u8, vel, dur: 2.0, late: 0.0 });
                }
            }
        }
        // While the flute answers, the marimba comps (active) or stabs (chase) under it.
        if !calling && !a.night && !a.cave && a.tier >= 1 {
            let (hit, vel) = if a.tier == 1 { ([6u32, 14].contains(&i), 0.32) } else { ([2u32, 6, 10, 13].contains(&i), 0.36) };
            if hit {
                let n = if a.tier == 2 { 3 } else { 2 };
                for t in [2, 4, 7].iter().take(n) {
                    let m = tonic - 12 + degree_semis(a.mode, c + t);
                    out.push(Ev { inst: Inst::Marimba, layer: Layer::Harmony, midi: m.max(40) as u8, vel, dur: 1.0, late: 0.0 });
                }
            }
        }
    }

    fn bass(&mut self, i: u32, out: &mut Events) {
        let a = self.arr;
        if a.tier == 0 || (a.cave && a.tier < 2) {
            return;
        }
        // (step, tone, length): tone 0 root, 1 fifth, 2 octave, 3 approach to the next chord.
        const ACTIVE: [&[(u32, u8, f32)]; 2] = [&[(0, 0, 5.0), (6, 1, 2.0), (8, 0, 4.0), (12, 1, 2.0), (14, 3, 2.0)], &[(0, 0, 3.0), (3, 0, 3.0), (6, 1, 2.0), (8, 2, 4.0), (14, 3, 2.0)]];
        const CHASE: &[(u32, u8, f32)] = &[(0, 0, 1.5), (2, 0, 1.5), (4, 2, 1.5), (6, 0, 1.5), (8, 1, 1.5), (10, 0, 1.5), (12, 2, 1.5), (14, 3, 1.5)];
        let pat = if a.tier == 2 { CHASE } else { ACTIVE[self.bass_variant as usize] };
        let Some(&(_, tone, dur)) = pat.iter().find(|p| p.0 == i) else { return };
        let bt = lead_tonic(a.key) - 24;
        let root = self.chord as i32;
        let d = match tone {
            1 => root + 4,
            2 => root + 7,
            3 => self.next_chord as i32 - 1,
            _ => root,
        };
        let mut m = bt + degree_semis(a.mode, d);
        // Keep the line in one octave around the tonic.
        let lo = bt - 5;
        while m < lo {
            m += 12;
        }
        while m >= lo + 12 + if tone == 2 { 12 } else { 0 } {
            m -= 12;
        }
        let vel = if i == 0 { 0.95 } else if i % 4 == 0 { 0.8 } else { 0.7 };
        out.push(Ev { inst: Inst::Bass, layer: Layer::Bass, midi: m as u8, vel, dur, late: 0.0 });
    }

    fn perc(&mut self, i: u32, bar: u64, s: &Scene, out: &mut Events) {
        let a = self.arr;
        let tonic = lead_tonic(a.key) - 12;
        let low = tonic as u8;
        let high = (tonic + degree_semis(a.mode, 4)) as u8;
        let mut push = |inst, midi: u8, vel: f32| out.push(Ev { inst, layer: Layer::Perc, midi, vel, dur: 1.0, late: 0.0 });
        let dens = a.density as f32 / 10.0;
        let r = self.perc_rng.next_f32();
        let night = if a.night { 0.6 } else { 1.0 };
        if a.cave {
            // Caves: only the low log drum on the downbeat, and a soft answer on beat 3 of a chase.
            if i == 0 && bar % 2 == 0 {
                push(Inst::LogLow, low, 0.6);
            }
            if a.tier >= 1 && i == 8 {
                push(Inst::LogHigh, high, 0.4);
            }
            if a.tier == 2 && (i == 0 || i == 6 || i == 10) {
                push(Inst::HandBass, 0, 0.7);
            }
            return;
        }
        // Shaker: 8ths when calm (offbeats), 16ths from active on.
        let shaker_amb = 1.0 - 0.5 * s.ambience;
        match a.tier {
            0 => {
                // At night only the "and" of two and four.
                let on = if a.night { i == 6 || i == 14 } else { i % 4 == 2 || (i % 2 == 0 && dens > 0.25) };
                if on {
                    let v = if i % 4 == 2 { 0.45 } else { 0.25 };
                    push(Inst::Shaker, 0, v * night * shaker_amb);
                }
            }
            _ => {
                const ACC: [f32; 4] = [0.5, 0.28, 0.7, 0.3];
                let v = ACC[(i % 4) as usize] * if a.tier == 2 { 1.0 } else { 0.8 };
                push(Inst::Shaker, 0, v * night * shaker_amb);
            }
        }
        if a.tier >= 1 && !a.night {
            let cab = if a.tier == 2 { i % 4 == 2 } else { i == 4 || i == 12 };
            if cab {
                push(Inst::Cabasa, 0, 0.5 * shaker_amb);
            }
        }
        if a.tier == 0 {
            return;
        }
        // Log drums: two tongues, root and fifth.
        const LOGS: [[&[(u32, bool, f32)]; 3]; 2] = [
            [
                &[(0, false, 0.8), (6, true, 0.6), (10, false, 0.55), (14, true, 0.5)],
                &[(0, false, 0.8), (3, true, 0.5), (8, false, 0.6), (11, true, 0.55)],
                &[(0, false, 0.8), (7, true, 0.55), (10, true, 0.5), (12, false, 0.55)],
            ],
            [
                &[(0, false, 0.9), (3, true, 0.6), (6, true, 0.65), (8, false, 0.75), (11, true, 0.6), (14, true, 0.7)],
                &[(0, false, 0.9), (2, true, 0.5), (6, false, 0.7), (8, true, 0.65), (10, false, 0.7), (13, true, 0.6), (14, true, 0.55)],
                &[(0, false, 0.9), (3, false, 0.6), (6, true, 0.7), (9, true, 0.55), (12, false, 0.7), (14, true, 0.6)],
            ],
        ];
        let logs = LOGS[(a.tier - 1) as usize][self.log_variant as usize];
        if let Some(&(_, hi, v)) = logs.iter().find(|l| l.0 == i) {
            push(if hi { Inst::LogHigh } else { Inst::LogLow }, if hi { high } else { low }, v * night);
        }
        // Hand drum: bass strokes on the beat, tones on the backbeat, ghost notes between.
        if !a.night || a.tier == 2 {
            let bass_hits: &[u32] = if a.tier == 2 { &[0, 6, 8, 14] } else { &[0, 10] };
            if bass_hits.contains(&i) {
                push(Inst::HandBass, 0, if i == 0 { 0.9 } else { 0.7 });
            } else if i == 4 || i == 12 {
                push(Inst::HandTone, 0, 0.8);
            } else {
                let ghost = if a.tier == 2 { 0.55 } else { 0.25 + 0.3 * (dens - 0.33) };
                if (i % 2 == 1 || a.tier == 2) && r < ghost * (1.0 - 0.5 * s.ambience) {
                    push(Inst::HandTone, 0, 0.22 + 0.15 * r);
                }
            }
        }
    }
}

impl Default for Composer {
    fn default() -> Self {
        Self::new()
    }
}
