//! `jungle_music`: endless, cheerful jungle-adventure music, composed and played live, that
//! follows the game.
//!
//! No audio files: a [`composer::Composer`] writes the notes on a 16th-note grid (harmony,
//! motifs in call and response, patterned and Euclidean rhythms, from a seed) and a band of
//! modelled instruments ([`instruments`]) plays them: marimba, kalimba, a two-tongued log drum,
//! a hand drum, shaker and cabasa, a bamboo flute, a plucked bass, a soft pad and, in danger, a
//! drone. A light shared room places them; underground they play into a long cavern echo
//! (the `cave` generator's [`Cavern`]).
//!
//! Inputs (0..1, smoothed; the composer reads them at bar starts, so every change lands on
//! the beat):
//!
//! * `intensity`: explore (kalimba, soft marimba, light shaker) -> active (groove: bass, log
//!   drums, hand drum, 16th shaker, marimba comping) -> chase (driving percussion, faster
//!   subdivisions, bass ostinato, stabs, the tempo up by `music/chase_tempo`).
//! * `danger`: the harmony turns Dorian, then Phrygian; a low drone and a tremolo on the pad;
//!   fewer bright notes.
//! * `time_of_day`: as the `jungle` ambience's (0 midnight, 0.5 noon). Night is Lydian, sparse,
//!   softer and darker, with more pad and the flute leading.
//! * `underground`: caves: slower, minimal, with a long echo.
//!
//! Every note is logged (see [`JungleMusic::notes`]) so tests can check the music itself.
//!
//! In Godot (one `AudioStreamPlayer` on the music bus; the inputs can be set every frame, the
//! music answers on the next bar):
//!
//! ```gdscript
//! @onready var music: AudioStreamPlayer = $Music
//! var _pb: SoundGeneratorPlayback
//!
//! func _ready() -> void:
//!     var gen := SoundGenerator.create("jungle_music")
//!     gen.set_preset("Explore")
//!     gen.set_param("music/seed", 11)        # the level's tune; same seed, same music
//!     music.stream = gen
//!     music.play()
//!     _pb = music.get_stream_playback() as SoundGeneratorPlayback
//!
//! func _process(_delta: float) -> void:
//!     # Enemies near and chasing -> intensity; a trap room or temple -> danger.
//!     var threat := clampf(1.0 - player.distance_to_nearest_enemy() / 400.0, 0.0, 1.0)
//!     _pb.set_input("intensity", maxf(threat, 0.6 if player.is_running() else 0.2))
//!     _pb.set_input("danger", 1.0 if level.in_temple(player.position) else 0.0)
//!     _pb.set_input("underground", 1.0 if level.underground(player.position) else 0.0)
//!     _pb.set_input("time_of_day", world.time_of_day)  # the same value the jungle ambience gets
//! ```

pub mod adaptive;
pub mod band;
pub mod chip_band;
pub mod composer;
pub mod instruments;
pub mod styles;
pub mod theory;

use composer::{Arrangement, Composer, Ev, Events, Inst, Layer, Scene};
use instruments::{Drone, Flute, GrainVoice, PadVoice, StruckPool, BASS, CABASA, HAND_BASS, HAND_TONE, KALIMBA, LOG_DRUM, MARIMBA, SHAKER};

use crate::blocks::{hz_coef, mix_seed, settle_coef, OnePole, Reverb, BLOCK};
use crate::generators::landscape::Cavern;
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::params::{int, lin, ParamKind, GAIN, UNIT};

/// Keys, in the order of `music/key`.
pub const KEYS: &[&str] = &["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

model_params! {
    /// Jungle music: tempo, key and seed; the level of each layer; and a scene the preset puts
    /// the music in (combined with the game's inputs: the higher of the two wins).
    JungleMusicParams / JungleMusicParamId {
        tempo: "music/tempo_bpm" = 104.0, lin(60.0, 160.0);
        chase_tempo: "music/chase_tempo" = 1.3, lin(1.0, 1.6);
        key: "music/key" = 7.0, ParamKind::Enum(KEYS);
        seed: "music/seed" = 1.0, int(0, 9999);
        swing: "music/swing" = 0.3, UNIT;
        humanize: "music/humanize" = 0.5, UNIT;
        perc: "mix/perc" = 1.0, GAIN;
        bass: "mix/bass" = 1.0, GAIN;
        harmony: "mix/harmony" = 1.0, GAIN;
        lead: "mix/lead" = 1.0, GAIN;
        pad: "mix/pad" = 1.0, GAIN;
        ambience: "mix/ambience_friendly" = 0.0, UNIT;
        scene_intensity: "scene/intensity" = 0.0, UNIT;
        scene_danger: "scene/danger" = 0.0, UNIT;
        scene_night: "scene/night" = 0.0, UNIT;
        scene_underground: "scene/underground" = 0.0, UNIT;
        room: "space/room" = 0.35, UNIT;
        width: "space/width" = 0.8, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// Notes waiting for their (swung, humanised) start.
const QUEUE: usize = 96;
/// Notes kept in the log.
pub const LOG_LEN: usize = 4096;
const CHANGE_LEN: usize = 256;

/// Output level (sets about -16 LUFS for Explore).
const MASTER: f32 = 1.05;
/// Peaks above this (-7 dBFS) are compressed 2.5:1.
const GLUE_THRESHOLD: f32 = 0.45;

/// A note as it started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NoteRec {
    /// Sample it started on.
    pub sample: u64,
    /// The 16th step it belongs to (16 to a bar).
    pub step: u64,
    pub inst: Inst,
    /// The part it plays (the marimba plays both the melody and the comping).
    pub layer: Layer,
    pub midi: u8,
    pub vel: f32,
    /// Mode (index into [`composer::MODES`]) and key in force.
    pub mode: u8,
    pub key: u8,
}

/// An arrangement change, as it took effect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChangeRec {
    pub sample: u64,
    pub step: u64,
    pub arrangement: Arrangement,
}

#[derive(Clone, Copy, Debug, Default)]
struct Pending {
    at: u64,
    step: u64,
    ev: Ev,
    live: bool,
}

/// Daylight 0..1 from `time_of_day` (0 = midnight): dawn 05:00-07:00, dusk 17:30-19:30.
fn daylight(t: f32) -> f32 {
    let h = t.clamp(0.0, 1.0) * 24.0;
    let s = |x: f32| x * x * (3.0 - 2.0 * x);
    if h < 5.0 || h > 19.5 {
        0.0
    } else if h < 7.0 {
        s((h - 5.0) / 2.0)
    } else if h > 17.5 {
        s((19.5 - h) / 2.0)
    } else {
        1.0
    }
}

/// "Screen" blend of an input and a preset's scene: either one alone can reach 1.
fn screen(a: f32, b: f32) -> f32 {
    1.0 - (1.0 - a.clamp(0.0, 1.0)) * (1.0 - b.clamp(0.0, 1.0))
}

fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

// Instrument levels, pans and room sends.
const G_MARIMBA: f32 = 0.42;
const G_KALIMBA: f32 = 0.3;
const G_FLUTE: f32 = 0.2;
const G_BASS: f32 = 0.26;
const G_LOG: f32 = 0.27;
const G_HAND: f32 = 0.18;
const G_SHAKER: f32 = 3.0;
const G_CABASA: f32 = 1.6;
const G_PAD: f32 = 0.05;
const G_DRONE: f32 = 0.07;

pub struct JungleMusic {
    sr: f32,
    comp: Composer,
    evs: Events,
    now: u64,
    to_step: f64,
    step_len: f64,
    bpm: f32,
    started: bool,
    queue: [Pending; QUEUE],
    next_due: u64,
    marimba: StruckPool<10>,
    kalimba: StruckPool<8>,
    logs: StruckPool<4>,
    hand: StruckPool<4>,
    bass: StruckPool<2>,
    flute: Flute,
    pad: [PadVoice; 8],
    drone: Drone,
    shaker: [GrainVoice; 3],
    cabasa: [GrainVoice; 2],
    shaker_i: usize,
    cabasa_i: usize,
    human: Rng,
    noise: Rng,
    grains: Rng,
    room: Reverb,
    cavern: Box<Cavern>,
    /// Smoothed mix states: pad level, cave send, darkness, night level, tremolo depth.
    pad_level: f32,
    cave: f32,
    tone_hz: f32,
    level: f32,
    trem: f32,
    trem_phase: f32,
    tone_lp: [OnePole; 2],
    /// Master compressor: peak envelope, its release per sample, and the gain.
    env: f32,
    env_release: f32,
    glue: f32,
    log: Vec<NoteRec>,
    log_n: u64,
    changes: Vec<ChangeRec>,
    changes_n: u64,
}

impl JungleMusic {
    /// Every note started so far, oldest first (the last [`LOG_LEN`]).
    pub fn notes(&self) -> Vec<NoteRec> {
        ring(&self.log, self.log_n)
    }

    /// Notes started in total.
    pub fn note_count(&self) -> u64 {
        self.log_n
    }

    /// Arrangement changes so far (the last 256), with the sample and step they took effect.
    pub fn changes(&self) -> Vec<ChangeRec> {
        ring(&self.changes, self.changes_n)
    }

    pub fn arrangement(&self) -> &Arrangement {
        self.comp.arrangement()
    }

    pub fn tempo_bpm(&self) -> f32 {
        self.bpm
    }

    fn scene(x: &[f32], p: &JungleMusicParams) -> Scene {
        Scene {
            intensity: screen(x[0], p.scene_intensity),
            danger: screen(x[1], p.scene_danger),
            daylight: daylight(x[2]) * (1.0 - p.scene_night),
            underground: screen(x[3], p.scene_underground),
            ambience: p.ambience,
            key: p.key.round() as u8,
            seed: p.seed.round() as u32,
        }
    }

    fn target_bpm(&self, p: &JungleMusicParams) -> f32 {
        let a = self.comp.arrangement();
        let mut bpm = p.tempo * (1.0 + (p.chase_tempo - 1.0) * a.chase());
        if a.cave {
            bpm *= 0.8;
        }
        bpm
    }

    /// The composer's next step: queue its notes with swing and humanising.
    fn do_step(&mut self, s: &Scene, p: &JungleMusicParams) {
        let step = self.comp.steps();
        self.comp.step(s, &mut self.evs);
        if self.comp.changed() {
            let rec = ChangeRec { sample: self.now, step, arrangement: *self.comp.arrangement() };
            let i = (self.changes_n % CHANGE_LEN as u64) as usize;
            self.changes[i] = rec;
            self.changes_n += 1;
        }
        let i = step % 16;
        let bar_start = i == 0;
        let swing = if i % 2 == 1 { p.swing * 0.33 } else { 0.0 };
        // Pads and the drone change with the bar, never late.
        let mut chord = [0u8; 4];
        let mut chord_n = 0;
        let mut drone = None;
        for k in 0..self.evs.n {
            let ev = self.evs.ev[k];
            match ev.inst {
                Inst::Pad => {
                    if chord_n < 4 {
                        chord[chord_n] = ev.midi;
                        chord_n += 1;
                    }
                    self.log_note(step, &ev);
                }
                Inst::Drone => drone = Some(ev),
                _ => {
                    // Downbeats are played tighter, and the very first one exactly on time.
                    let human = self.human.next_f32() * p.humanize * if step == 0 { 0.0 } else if bar_start { 0.025 } else { 0.07 };
                    let mut ev = ev;
                    ev.vel = (ev.vel * (1.0 + (self.human.next_f32() - 0.5) * 0.3 * p.humanize)).clamp(0.0, 1.0);
                    let late = ev.late + swing + human;
                    let at = self.now + (late as f64 * self.step_len) as u64;
                    if let Some(slot) = self.queue.iter_mut().find(|q| !q.live) {
                        *slot = Pending { at, step, ev, live: true };
                        self.next_due = self.next_due.min(at);
                    }
                }
            }
        }
        if bar_start {
            if chord_n > 0 {
                self.set_chord(&chord[..chord_n]);
            }
            match drone {
                Some(ev) => {
                    self.drone.target = ev.vel;
                    self.drone.hz = hz(ev.midi as f32);
                    self.log_note(step, &ev);
                }
                None => self.drone.target = 0.0,
            }
        }
    }

    fn set_chord(&mut self, notes: &[u8]) {
        for v in self.pad.iter_mut() {
            if v.on && !notes.contains(&v.midi) {
                v.stop();
            }
        }
        for &m in notes {
            if self.pad.iter().any(|v| v.on && v.midi == m) {
                continue;
            }
            let k = self.pad.iter().position(|v| !v.active()).unwrap_or_else(|| self.pad.iter().position(|v| !v.on).unwrap_or(0));
            self.pad[k].start(m, hz(m as f32), self.sr);
        }
    }

    fn log_note(&mut self, step: u64, ev: &Ev) {
        let a = self.comp.arrangement();
        let rec = NoteRec { sample: self.now, step, inst: ev.inst, layer: ev.layer, midi: ev.midi, vel: ev.vel, mode: a.mode, key: a.key };
        let i = (self.log_n % LOG_LEN as u64) as usize;
        self.log[i] = rec;
        self.log_n += 1;
    }

    fn fire_due(&mut self, p: &JungleMusicParams) {
        let mut next = u64::MAX;
        for k in 0..QUEUE {
            let q = self.queue[k];
            if !q.live {
                continue;
            }
            if q.at <= self.now {
                self.queue[k].live = false;
                self.start(q.step, &q.ev, p);
            } else {
                next = next.min(q.at);
            }
        }
        self.next_due = next;
    }

    fn start(&mut self, step: u64, ev: &Ev, p: &JungleMusicParams) {
        self.log_note(step, ev);
        let sr = self.sr;
        let f = hz(ev.midi as f32);
        let amp = match ev.layer {
            Layer::Lead => p.lead,
            Layer::Harmony => p.harmony,
            Layer::Bass => p.bass,
            Layer::Perc => p.perc,
            Layer::Pad => p.pad,
        };
        let hold = (ev.dur as f64 * self.step_len * 0.92) as u32;
        let vel = ev.vel;
        match ev.inst {
            Inst::Marimba => {
                let v = self.marimba.voice();
                // Comping and stabs are dead strokes (the mallet left on the bar); the melody rings.
                let hold = if ev.layer == Layer::Harmony { (2.0 * self.step_len) as u32 } else { 0 };
                v.strike(&MARIMBA, f, vel, amp, hold, sr);
                v.pan = ((ev.midi as f32 - 64.0) / 30.0).clamp(-0.7, 0.7);
            }
            Inst::Kalimba => {
                let v = self.kalimba.voice();
                v.strike(&KALIMBA, f, vel, amp, 0, sr);
                v.pan = 0.35 + ((ev.midi as f32 - 70.0) / 60.0).clamp(-0.2, 0.2);
            }
            Inst::LogLow | Inst::LogHigh => {
                let v = self.logs.voice();
                v.strike(&LOG_DRUM, f, vel, amp, 0, sr);
                v.pan = if ev.inst == Inst::LogLow { -0.4 } else { 0.3 };
            }
            Inst::HandBass | Inst::HandTone => {
                let v = self.hand.voice();
                let (spec, f) = if ev.inst == Inst::HandBass { (&HAND_BASS, 82.0) } else { (&HAND_TONE, 196.0) };
                v.strike(spec, f, vel, amp, 0, sr);
                v.pan = -0.2;
            }
            Inst::Bass => {
                self.bass.release_all(sr);
                let v = self.bass.voice();
                v.strike(&BASS, f, vel, amp, hold.max(1), sr);
                v.pan = 0.0;
            }
            Inst::Flute => {
                self.flute.note(f, vel, hold.max(1), sr);
                self.flute.amp_scale = amp;
                self.flute.pan = 0.2;
            }
            Inst::Shaker => {
                let i = self.shaker_i;
                self.shaker_i = (i + 1) % self.shaker.len();
                self.shaker[i].hit(&SHAKER, vel * amp, sr);
                self.shaker[i].pan = 0.55;
            }
            Inst::Cabasa => {
                let i = self.cabasa_i;
                self.cabasa_i = (i + 1) % self.cabasa.len();
                self.cabasa[i].hit(&CABASA, vel * amp, sr);
                self.cabasa[i].pan = -0.5;
            }
            Inst::Pad | Inst::Drone => {}
        }
    }
}

fn ring<T: Copy>(buf: &[T], n: u64) -> Vec<T> {
    let len = buf.len() as u64;
    let first = n.saturating_sub(len);
    (first..n).map(|i| buf[(i % len) as usize]).collect()
}

impl Generator for JungleMusic {
    type P = JungleMusicParams;
    const NAME: &'static str = "jungle_music";
    const CATEGORY: &'static str = "music";
    const DOC: &'static str = "Endless, cheerful jungle-adventure music composed live from a seed and played by modelled instruments \
        (marimba, kalimba, log drum, hand drum, shaker, bamboo flute, bass, pad). It follows the game: intensity from exploring to a chase, \
        danger darkens the harmony, night is sparse and dreamy, caves slow it into a long echo. Changes land on the bar.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "intensity", default: 0.2, doc: "0 calm exploring .. 0.5 active (groove, bass, log drums) .. 1 chase (driving, faster)" },
        InputSpec { name: "danger", default: 0.0, doc: "0 carefree .. 0.5 tense (minor) .. 1 danger (Phrygian, drone, tremolo)" },
        InputSpec { name: "time_of_day", default: 0.5, doc: "As the jungle ambience: 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30; night is sparse, soft and dreamy" },
        InputSpec { name: "underground", default: 0.0, doc: "0 outdoors .. 1 in a cave: slower, minimal, a long echo" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.5;

    fn presets() -> Vec<(&'static str, JungleMusicParams)> {
        let d = JungleMusicParams::default();
        vec![
            ("Explore", d),
            ("Chase", JungleMusicParams { scene_intensity: 0.9, ..d }),
            ("Night", JungleMusicParams { scene_night: 1.0, room: 0.5, seed: 7.0, ..d }),
            ("Temple", JungleMusicParams { scene_danger: 0.85, scene_intensity: 0.4, tempo: 92.0, key: 2.0, room: 0.5, seed: 3.0, ..d }),
            ("Cave", JungleMusicParams { scene_underground: 1.0, room: 0.2, seed: 5.0, ..d }),
            ("Title", JungleMusicParams { scene_intensity: 0.5, tempo: 100.0, key: 5.0, lead: 1.2, room: 0.45, seed: 11.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        JungleMusic {
            sr,
            comp: Composer::new(),
            evs: Events::default(),
            now: 0,
            to_step: 0.0,
            step_len: 1.0,
            bpm: 104.0,
            started: false,
            queue: [Pending::default(); QUEUE],
            next_due: u64::MAX,
            marimba: StruckPool::default(),
            kalimba: StruckPool::default(),
            logs: StruckPool::default(),
            hand: StruckPool::default(),
            bass: StruckPool::default(),
            flute: Flute::default(),
            pad: [PadVoice::default(); 8],
            drone: Drone::default(),
            shaker: [GrainVoice::default(); 3],
            cabasa: [GrainVoice::default(); 2],
            shaker_i: 0,
            cabasa_i: 0,
            human: Rng::new(mix_seed(0x4A_0001)),
            noise: Rng::new(mix_seed(0x4A_0002)),
            grains: Rng::new(mix_seed(0x4A_0003)),
            room: Reverb::new(sr),
            cavern: Box::new(Cavern::new(sr)),
            pad_level: 0.0,
            cave: 0.0,
            tone_hz: 16000.0,
            level: 1.0,
            trem: 0.0,
            trem_phase: 0.0,
            tone_lp: [OnePole::default(); 2],
            env: 0.0,
            env_release: (-6.91 / (0.12 * sr)).exp(),
            glue: 1.0,
            log: vec![NoteRec::default(); LOG_LEN],
            log_n: 0,
            changes: vec![ChangeRec::default(); CHANGE_LEN],
            changes_n: 0,
        }
    }

    fn block(&mut self, x: &[f32], p: &JungleMusicParams, out: &mut [f32]) {
        // Mono is the stereo mix with no width.
        let mut q = *p;
        q.width = 0.0;
        let mut right = [0.0f32; BLOCK];
        let n = out.len().min(BLOCK);
        self.block_stereo(x, &q, &mut out[..n], &mut right[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &JungleMusicParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let frames = left.len();
        let dt = frames as f32 / sr;
        let scene = Self::scene(x, p);
        let first = !self.started;
        if first {
            // Compose the first downbeat now, so the tempo and mix start in its arrangement.
            self.do_step(&scene, p);
        }
        // Tempo: glides to the arrangement's.
        let target = self.target_bpm(p);
        if first {
            self.bpm = target;
        } else {
            self.bpm += (target - self.bpm) * settle_coef(2.5, dt);
        }
        self.step_len = 60.0 / self.bpm as f64 / 4.0 * sr as f64;
        if first {
            self.to_step = self.step_len;
            self.started = true;
        }
        let a = *self.comp.arrangement();
        // Mix states follow the arrangement smoothly (over about a bar); a new instance starts
        // in its arrangement's.
        let k = if first { 1.0 } else { settle_coef(1.5, dt) };
        let pad_target = if a.cave {
            0.9
        } else if a.night {
            1.0
        } else if a.danger > 0 {
            0.75
        } else {
            [0.45, 0.35, 0.25][a.tier as usize]
        };
        self.pad_level += (pad_target - self.pad_level) * k;
        let cave_target = if a.cave { 1.0 } else { 0.0 };
        self.cave += (cave_target - self.cave) * if first { 1.0 } else { settle_coef(2.0, dt) };
        let night = 1.0 - scene.daylight;
        let tone_target = 16000.0 * (1.0 - 0.55 * night) * (1.0 - 0.6 * self.cave) * (1.0 - 0.6 * p.ambience);
        self.tone_hz += (tone_target - self.tone_hz) * k;
        // Busier arrangements carry more instruments; the level keeps them close to Explore.
        let busy = [1.0, 0.74, 0.62][a.tier as usize];
        let level_target = busy * (1.0 - 0.25 * night) * (1.0 - 0.25 * p.ambience) * if a.cave { 1.5 } else { 1.0 };
        self.level += (level_target - self.level) * k;
        let trem_target = 0.45 * a.danger as f32 / 2.0;
        self.trem += (trem_target - self.trem) * k;
        let tone = hz_coef(self.tone_hz, sr);
        let room_rt = 1.1 + 0.6 * night;
        self.cavern.set(2.5, 5.5, 0.55, 0.65, (0.75 * 60.0 / self.bpm).min(0.58));
        // Voice control.
        self.flute.control(frames);
        for v in self.pad.iter_mut() {
            v.control();
        }
        self.drone.control(sr);
        let pad_att = 1.0 / (0.8 * sr);
        let pad_rel = 1.0 / (1.6 * sr);
        let pad_lp = hz_coef(1800.0 * (1.0 - 0.4 * night), sr);
        let drone_k = 1.0 / (2.0 * sr);
        let trem_inc = TAU * (self.bpm / 60.0 * 2.0) / sr;
        let w = p.width;
        let pad_gain = G_PAD * self.pad_level * p.pad;
        let master = MASTER * p.gain * self.level;
        let room = p.room;
        for i in 0..frames {
            if self.to_step <= 0.0 {
                self.do_step(&scene, p);
                self.to_step += self.step_len;
                self.started = true;
            }
            self.to_step -= 1.0;
            if self.now >= self.next_due {
                self.fire_due(p);
            }
            let noise = self.noise.next_bipolar();
            let (mut l, mut r, mut send, mut cave_send) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let mut add = |y: f32, pan: f32, s: f32, l: &mut f32, r: &mut f32| {
                let pan = pan * w;
                *l += y * (1.0 - pan).min(1.0);
                *r += y * (1.0 + pan).min(1.0);
                send += y * s;
                cave_send += y;
            };
            for v in self.marimba.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * G_MARIMBA;
                add(y, v.pan, 0.25, &mut l, &mut r);
            }
            for v in self.kalimba.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * G_KALIMBA;
                add(y, v.pan, 0.3, &mut l, &mut r);
            }
            for v in self.logs.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * G_LOG;
                add(y, v.pan, 0.2, &mut l, &mut r);
            }
            for v in self.hand.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * G_HAND;
                add(y, v.pan, 0.12, &mut l, &mut r);
            }
            for v in self.bass.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * G_BASS;
                add(y, v.pan, 0.04, &mut l, &mut r);
            }
            if self.flute.active() {
                let y = self.flute.tick(noise) * G_FLUTE;
                add(y, self.flute.pan, 0.35, &mut l, &mut r);
            }
            for v in self.shaker.iter_mut().filter(|v| v.active()) {
                let y = v.tick(&mut self.grains) * G_SHAKER;
                add(y, v.pan, 0.15, &mut l, &mut r);
            }
            for v in self.cabasa.iter_mut().filter(|v| v.active()) {
                let y = v.tick(&mut self.grains) * G_CABASA;
                add(y, v.pan, 0.1, &mut l, &mut r);
            }
            // Pad, with the danger tremolo.
            self.trem_phase += trem_inc;
            if self.trem_phase > TAU {
                self.trem_phase -= TAU;
            }
            let trem = 1.0 - self.trem * (0.5 + 0.5 * self.trem_phase.sin());
            for v in self.pad.iter_mut().filter(|v| v.active()) {
                let (pa, pb) = v.tick(pad_att, pad_rel, pad_lp);
                let (pa, pb) = (pa * pad_gain * trem, pb * pad_gain * trem);
                add(pa, -0.6, 0.3, &mut l, &mut r);
                add(pb, 0.6, 0.3, &mut l, &mut r);
            }
            let d = self.drone.tick(noise, drone_k) * G_DRONE * p.pad;
            if d != 0.0 {
                add(d, 0.0, 0.2, &mut l, &mut r);
            }
            // The room, and the cavern underground.
            let (mid, side) = self.room.tick_stereo(send * room, room_rt, 0.5);
            let dry = 1.0 - 0.35 * self.cave;
            l = l * dry + (mid + side * w) * 0.6;
            r = r * dry + (mid - side * w) * 0.6;
            if self.cave > 1e-3 {
                // Leaving the cave fades its tail out with the send.
                let fade = (self.cave * 10.0).min(1.0);
                let (cl, cr) = self.cavern.tick(cave_send * self.cave * 0.35);
                let (m, s) = ((cl + cr) * 0.5 * fade, (cl - cr) * 0.5 * fade);
                l += m + s * w;
                r += m - s * w;
            }
            // Glue: a gentle peak compressor keeps the stacked downbeats under the limiter.
            let (l, r) = (self.tone_lp[0].lp(l, tone) * master, self.tone_lp[1].lp(r, tone) * master);
            let m = l.abs().max(r.abs());
            self.env = if m > self.env { m } else { self.env * self.env_release };
            let g = if self.env > GLUE_THRESHOLD { (GLUE_THRESHOLD / self.env).powf(0.6) } else { 1.0 };
            self.glue += (g - self.glue) * if g < self.glue { 0.25 } else { 1.0 };
            left[i] = l * self.glue;
            right[i] = r * self.glue;
            self.now += 1;
        }
        let f = frames as u32;
        for v in self.marimba.voices.iter_mut().chain(self.kalimba.voices.iter_mut()).chain(self.logs.voices.iter_mut()).chain(self.hand.voices.iter_mut()).chain(self.bass.voices.iter_mut()) {
            if v.live {
                v.end_block(f);
            }
        }
    }
}
