//! `chip_sfx`: classic C64 game sound effects, played on the SID core the way C64 games did it.
//!
//! A C64 game had no samples to spare. It started a sound by writing a voice's registers, then
//! its raster interrupt (50 times a second on PAL) stepped a tiny per-voice script: slide the
//! frequency, flip through an arpeggio, sweep the pulse width, switch waveform, drop the gate,
//! move the filter. Every preset here is such a script ([`Sfx`] / [`Track`]), run frame by frame
//! into real register writes on [`crate::sid::Sid`], so the chip's own quirks (12-bit pulse
//! steps, 16-bit frequency steps, the envelope's exponential release, the 6581's filter and
//! thumps) are part of the sound.
//!
//! All scripts and melodies are written for Brusverk. Nothing is named after weapons or war.

use crate::blocks::{mix_seed, BLOCK};
use crate::dsp::Air;
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::params::{exp, ParamKind, GAIN, UNIT};
use crate::sid::{ctrl, mode, reg, ChipModel, Sid, DECAY_SECS};

pub const SFX_NAMES: [&str; 13] = ["Jump", "Coin", "Power-up", "Extra life", "Zap", "Boom", "Hit", "Hurt", "Menu blip", "Select", "Pickup", "Game over", "Level start"];
pub const FRAME_NAMES: [&str; 2] = ["PAL 50 Hz", "NTSC 60 Hz"];
/// `chip/adsr_bug`: off plays every note on time (as a driver with a hard restart would); on
/// lets the chip's envelope delay bug hold back some retriggered notes by up to 33 ms.
pub const OFF_ON: [&str; 2] = ["Off", "On"];
const FRAME_HZ: [f64; 2] = [50.0, 60.0];

/// Silence kept after the last envelope reaches zero (the DC blocker and the decimation filter
/// settle), and the time `Native`'s peak meter then needs (see `Native::is_finished`).
const TAIL: f32 = 0.15;
const SETTLE: f32 = 0.12;
/// Longest attack delay the envelope's rate counter can add (the ADSR delay bug).
const ADSR_BUG: f32 = 0.034;
/// Pulse-width sweeps bounce between these.
const PW_MIN: f32 = 128.0;
const PW_MAX: f32 = 3968.0;

const T_: u8 = ctrl::TRI;
const S_: u8 = ctrl::SAW;
const P_: u8 = ctrl::PULSE;
const N_: u8 = ctrl::NOISE;
const RING: u8 = ctrl::RING;

/// One voice's script. Times are in frames (1/50 s on PAL); pitches in semitones above `hz`.
#[derive(Clone, Copy, Debug)]
pub struct Track {
    /// Frames before this voice starts.
    pub delay: u16,
    /// Frames the script runs; then the gate drops and the voice rings out on its release.
    pub frames: u16,
    /// Frames the gate is held (when there are no `notes`).
    pub gate: u16,
    pub ad: u8,
    pub sr: u8,
    /// Waveform (and ring / sync) bits of the control register, without the gate.
    pub wave: u8,
    pub hz: f32,
    /// Frequency slide in semitones per frame, and how much the slide changes per frame.
    pub slide: f32,
    pub curve: f32,
    /// Arpeggio: semitone offsets stepped every `arp_frames` frames.
    pub arp: &'static [i8],
    pub arp_frames: u8,
    /// Vibrato depth (semitones) and period (frames).
    pub vib: f32,
    pub vib_frames: f32,
    /// 12-bit pulse width and its sweep per frame (bouncing at the ends).
    pub pw: u16,
    pub pw_rate: i16,
    /// Waveform switches: from frame `.0` on, the wave is `.1`.
    pub waves: &'static [(u16, u8)],
    /// Notes (jingles): from frame `.0`, `.1` semitones, gate held `.2` frames; each one
    /// retriggers the envelope.
    pub notes: &'static [(u16, i8, u16)],
}

const T: Track = Track {
    delay: 0,
    frames: 10,
    gate: 5,
    ad: 0x00,
    sr: 0xF4,
    wave: P_,
    hz: 440.0,
    slide: 0.0,
    curve: 0.0,
    arp: &[],
    arp_frames: 1,
    vib: 0.0,
    vib_frames: 6.0,
    pw: 0x800,
    pw_rate: 0,
    waves: &[],
    notes: &[],
};

impl Track {
    /// Frame (after the sound's start) of the last gate-on, and the frame the gate finally drops
    /// (without per-trigger variation).
    pub fn last_gate_on(&self) -> u32 {
        self.delay as u32 + self.notes.iter().map(|n| n.0 as u32).max().unwrap_or(0)
    }

    pub fn gate_off(&self) -> u32 {
        let off = if self.notes.is_empty() { self.gate as u32 } else { self.notes.iter().map(|n| n.0 as u32 + n.2 as u32).max().unwrap_or(0) };
        self.delay as u32 + off.min(self.frames as u32)
    }

    /// Frame (after the sound's start) at which the script ends and the gate is down.
    pub fn end_frame(&self) -> u32 {
        let notes = self.notes.iter().map(|n| n.0 as u32 + n.2 as u32).max().unwrap_or(0);
        self.delay as u32 + (self.frames as u32).max(notes).max(if self.notes.is_empty() { self.gate as u32 } else { 0 })
    }
}

/// A filter script: routing bits (1 = voice 1, 2 = voice 2, 4 = voice 3), mode bits
/// ([`mode::LP`] etc.), resonance, an 11-bit cutoff and its slide per frame within `min..max`.
#[derive(Clone, Copy, Debug)]
pub struct Filt {
    pub route: u8,
    pub mode: u8,
    pub res: u8,
    pub fc: f32,
    pub slide: f32,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Sfx {
    pub tracks: &'static [Track],
    pub filter: Option<Filt>,
    /// Voice 3 drives ring modulation or sync but is not heard (the 3OFF bit).
    pub off3: bool,
    /// A melody: variation detunes the whole thing a little but keeps its timing and intervals.
    pub jingle: bool,
    /// Loudness trim (matched by LUFS to the ui kit).
    pub gain: f32,
}

const C4: f32 = 261.63;
const G4: f32 = 392.0;
const C5: f32 = 523.25;

/// The presets' scripts, in [`SFX_NAMES`] order.
pub const SFX: [Sfx; 13] = [
    // Jump: a pulse "boing" sliding up and slowing, the width widening as it rises.
    Sfx {
        tracks: &[Track { frames: 14, gate: 8, sr: 0xF5, hz: 196.0, slide: 1.05, curve: -0.045, pw: 0x380, pw_rate: 0x60, ..T }],
        filter: None,
        off3: false,
        jingle: false,
        gain: 0.70,
    },
    // Coin: two square notes, a fourth apart, the second ringing.
    Sfx {
        tracks: &[Track { frames: 20, ad: 0x08, sr: 0x88, hz: 987.77, notes: &[(0, 0, 3), (3, 5, 14)], ..T }],
        filter: None,
        off3: false,
        jingle: true,
        gain: 0.62,
    },
    // Power-up: a fast major arpeggio climbing, over a triangle a fifth-arpeggio below.
    Sfx {
        tracks: &[
            Track { frames: 40, gate: 38, sr: 0xA4, hz: C4, slide: 0.22, arp: &[0, 4, 7, 12], pw: 0x200, pw_rate: 0x40, ..T },
            Track { frames: 40, gate: 38, sr: 0x84, wave: T_, hz: C4 / 2.0, slide: 0.22, arp: &[0, 7], arp_frames: 2, ..T },
        ],
        filter: None,
        off3: false,
        jingle: false,
        gain: 0.62,
    },
    // Extra life: a two-octave major run up to a held top note, with an echo on voice 2.
    Sfx {
        tracks: &[
            Track { frames: 36, ad: 0x08, sr: 0xA6, hz: C5, pw: 0x600, pw_rate: 0x30, notes: &[(0, 0, 3), (3, 4, 3), (6, 7, 3), (9, 12, 3), (12, 16, 3), (15, 19, 3), (18, 24, 16)], ..T },
            Track { delay: 4, frames: 36, ad: 0x08, sr: 0x56, hz: C5, pw: 0x300, pw_rate: 0x30, notes: &[(0, 0, 3), (3, 4, 3), (6, 7, 3), (9, 12, 3), (12, 16, 3), (15, 19, 3), (18, 24, 14)], ..T },
        ],
        filter: None,
        off3: false,
        jingle: true,
        gain: 0.34,
    },
    // Zap: a ring-modulated triangle diving from high up (voice 3 is the silent modulator),
    // over a pulse diving with a fast width sweep.
    Sfx {
        tracks: &[
            Track { frames: 14, gate: 10, sr: 0xF4, wave: T_ | RING, hz: 2600.0, slide: -1.6, curve: 0.03, ..T },
            Track { frames: 12, gate: 8, sr: 0xA3, hz: 1300.0, slide: -1.5, pw: 0x200, pw_rate: 0x100, ..T },
            Track { frames: 14, gate: 14, sr: 0xF0, wave: T_, hz: 1900.0, slide: -1.1, ..T },
        ],
        filter: None,
        off3: true,
        jingle: false,
        gain: 0.62,
    },
    // Boom: noise sliding down through a closing low-pass, a low noise rumble under it, and a
    // short triangle thump outside the filter.
    Sfx {
        tracks: &[
            Track { frames: 60, gate: 3, sr: 0xFA, wave: N_, hz: 1800.0, slide: -0.35, ..T },
            Track { frames: 60, gate: 4, ad: 0x01, sr: 0xFB, wave: N_, hz: 260.0, slide: -0.15, ..T },
            Track { frames: 10, gate: 2, sr: 0xF6, wave: T_, hz: 110.0, slide: -1.2, ..T },
        ],
        filter: Some(Filt { route: 3, mode: mode::LP, res: 3, fc: 1500.0, slide: -14.0, min: 60.0, max: 2047.0 }),
        off3: false,
        jingle: false,
        gain: 0.75,
    },
    // Hit: a frame of noise on a pulse thump dropping fast.
    Sfx {
        tracks: &[
            Track { frames: 3, gate: 2, sr: 0xF3, wave: N_, hz: 2400.0, slide: -3.0, ..T },
            Track { frames: 8, gate: 3, sr: 0xF4, hz: 220.0, slide: -2.0, pw: 0x600, ..T },
        ],
        filter: None,
        off3: false,
        jingle: false,
        gain: 0.94,
    },
    // Hurt: a warbling fall (a two-note arpeggio every frame) on pulse, with a saw under it.
    Sfx {
        tracks: &[
            Track { frames: 16, gate: 12, sr: 0xC5, hz: 660.0, slide: -0.45, arp: &[0, -4], pw: 0x300, pw_rate: 0x40, ..T },
            Track { frames: 16, gate: 12, sr: 0x75, wave: S_, hz: 330.0, slide: -0.45, ..T },
        ],
        filter: None,
        off3: false,
        jingle: false,
        gain: 0.62,
    },
    // Menu blip: one short, thin pulse tick.
    Sfx {
        tracks: &[Track { frames: 3, gate: 2, sr: 0x82, hz: 1318.5, pw: 0x400, ..T }],
        filter: None,
        off3: false,
        jingle: true,
        gain: 1.00,
    },
    // Select: two quick notes up a fifth.
    Sfx {
        tracks: &[Track { frames: 8, sr: 0xA4, hz: 880.0, notes: &[(0, 0, 2), (2, 7, 3)], ..T }],
        filter: None,
        off3: false,
        jingle: true,
        gain: 0.75,
    },
    // Pickup: a quick arpeggio flicking upward.
    Sfx {
        tracks: &[Track { frames: 12, gate: 10, sr: 0xA4, hz: 784.0, slide: 0.3, arp: &[0, 4, 7, 12, 16], pw: 0x600, pw_rate: -0x80, ..T }],
        filter: None,
        off3: false,
        jingle: false,
        gain: 0.86,
    },
    // Game over: a falling minor line into a low held note, a triangle bass under it, the
    // filter closing over the melody.
    Sfx {
        tracks: &[
            Track { frames: 76, ad: 0x08, sr: 0x99, hz: G4, vib: 0.2, vib_frames: 7.0, pw: 0x500, pw_rate: 0x18, notes: &[(0, 0, 7), (8, -2, 7), (16, -4, 7), (24, -5, 7), (32, -9, 7), (40, -12, 34)], ..T },
            Track { frames: 76, ad: 0x08, sr: 0xA9, wave: T_, hz: G4 / 4.0, notes: &[(0, 0, 14), (16, -4, 14), (32, -5, 6), (40, 0, 34)], ..T },
        ],
        filter: Some(Filt { route: 1, mode: mode::LP, res: 6, fc: 1300.0, slide: -6.0, min: 300.0, max: 2047.0 }),
        off3: false,
        jingle: true,
        gain: 0.62,
    },
    // Level start: a bright rising call over a bass, with two noise snare hits.
    Sfx {
        tracks: &[
            Track { frames: 50, ad: 0x08, sr: 0xA6, hz: C5, pw: 0x700, pw_rate: 0x20, notes: &[(0, 0, 4), (5, 4, 4), (10, 7, 4), (15, 12, 6), (22, 7, 3), (26, 12, 20)], ..T },
            Track { frames: 50, ad: 0x08, sr: 0xA8, wave: T_, hz: C4 / 2.0, notes: &[(0, 0, 9), (10, -5, 9), (22, 0, 24)], ..T },
            Track { frames: 50, sr: 0xF5, wave: N_, hz: 3000.0, notes: &[(15, 0, 1), (22, 0, 1), (26, 0, 2)], ..T },
        ],
        filter: None,
        off3: false,
        jingle: true,
        gain: 0.55,
    },
];

model_params! {
    /// `sfx/kind` is the effect (the presets set it); `chip/model` the SID revision.
    ChipSfxParams / ChipSfxParamId {
        kind: "sfx/kind" = 0.0, ParamKind::Enum(&SFX_NAMES);
        model: "chip/model" = 0.0, ParamKind::Enum(&ChipModel::NAMES);
        frame_rate: "chip/frame_rate" = 0.0, ParamKind::Enum(&FRAME_NAMES);
        adsr_bug: "chip/adsr_bug" = 0.0, ParamKind::Enum(&OFF_ON);
        speed: "shape/speed" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const POWER: InputSpec = InputSpec { name: "power", default: 1.0, doc: "How strongly it plays: level" };
const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = foreground, 1 = far off (duller and quieter)" };
const PITCH: InputSpec = InputSpec { name: "pitch", default: 0.5, doc: "Transpose: 0.5 = as written, 0 / 1 = an octave down / up (a coin chain can climb with it)" };

fn kind_of(p: &ChipSfxParams) -> usize {
    (p.kind.round().max(0.0) as usize).min(SFX.len() - 1)
}

fn frame_hz(p: &ChipSfxParams) -> f64 {
    FRAME_HZ[(p.frame_rate.round().max(0.0) as usize).min(1)] * p.speed.clamp(0.5, 2.0) as f64
}

/// Per-trigger variation, drawn once.
#[derive(Clone, Copy, Debug, Default)]
struct Vary {
    semis: f32,
    slide: f32,
    pw: f32,
    fc: f32,
    gate: i32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Run {
    /// Frequency slide so far (semitones) and its current rate.
    bend: f32,
    rate: f32,
    pw: f32,
    pw_rate: f32,
    note: f32,
    done: bool,
}

/// One instance: a chip, the running script and the output's distance.
pub struct ChipSfx {
    sid: Sid,
    rng: Rng,
    seed: u32,
    sr: f32,
    sfx: usize,
    vary: Vary,
    run: [Run; 3],
    fc: f32,
    /// Frames since the trigger; samples left until the next frame.
    frame: u32,
    until_frame: f64,
    playing: bool,
    tail: f32,
    transpose: f32,
    ratio: f32,
    level: f32,
    distance: f32,
    air: Air,
}

impl ChipSfx {
    fn hz_of(&self, t: &Track, semis: f32) -> f32 {
        t.hz * ((semis + self.transpose + self.vary.semis) / 12.0).exp2() * self.ratio
    }

    /// Step every voice's script by one frame, writing the registers.
    fn frame(&mut self) {
        let sfx = SFX[self.sfx];
        let f = self.frame;
        for (n, t) in sfx.tracks.iter().enumerate().take(3) {
            let base = 7 * n as u8;
            if f < t.delay as u32 || self.run[n].done {
                continue;
            }
            let local = f - t.delay as u32;
            let mut wave = t.wave;
            for &(at, w) in t.waves {
                if local >= at as u32 {
                    wave = w;
                }
            }
            let ends = t.end_frame() - t.delay as u32;
            let gate_len = (t.gate as i32 + if sfx.jingle { 0 } else { self.vary.gate }).max(1) as u32;
            if local == 0 {
                self.sid.write(base + reg::AD, t.ad);
                self.sid.write(base + reg::SR, t.sr);
                let r = &mut self.run[n];
                r.rate = t.slide * self.vary.slide;
                r.pw = (t.pw as f32 + self.vary.pw).clamp(PW_MIN, PW_MAX);
                r.pw_rate = t.pw_rate as f32;
            }
            // Gate: notes retrigger; otherwise held for `gate` frames.
            let mut gate = false;
            let mut retrigger = false;
            if t.notes.is_empty() {
                gate = local < gate_len;
                retrigger = local == 0;
            } else {
                for &(at, semis, len) in t.notes {
                    if local >= at as u32 && local < at as u32 + len as u32 {
                        gate = true;
                        retrigger |= local == at as u32;
                        self.run[n].note = semis as f32;
                    }
                }
            }
            if local >= ends {
                gate = false;
                self.run[n].done = true;
            }
            let r = self.run[n];
            let arp = if t.arp.is_empty() { 0.0 } else { t.arp[(local / t.arp_frames.max(1) as u32) as usize % t.arp.len()] as f32 };
            let vib = if t.vib > 0.0 { t.vib * (core::f32::consts::TAU * local as f32 / t.vib_frames.max(1.0)).sin() } else { 0.0 };
            let hz = self.hz_of(t, r.note + r.bend + arp + vib);
            let fr = Sid::hz_to_reg(hz, self.sid.clock_hz());
            self.sid.write(base + reg::FREQ_LO, (fr & 0xFF) as u8);
            self.sid.write(base + reg::FREQ_HI, (fr >> 8) as u8);
            let pw = r.pw.round() as u16;
            self.sid.write(base + reg::PW_LO, (pw & 0xFF) as u8);
            self.sid.write(base + reg::PW_HI, (pw >> 8) as u8);
            if retrigger {
                self.sid.write(base + reg::CONTROL, wave);
            }
            self.sid.write(base + reg::CONTROL, wave | if gate { ctrl::GATE } else { 0 });
            // Advance the slide and the pulse sweep for the next frame.
            let r = &mut self.run[n];
            r.bend += r.rate;
            r.rate += t.curve * self.vary.slide;
            r.pw += r.pw_rate;
            if r.pw > PW_MAX || r.pw < PW_MIN {
                r.pw_rate = -r.pw_rate;
                r.pw = r.pw.clamp(PW_MIN, PW_MAX);
            }
        }
        let mut mv = 0x0F;
        if sfx.off3 {
            mv |= mode::OFF3;
        }
        if let Some(fl) = sfx.filter {
            let fc = (self.fc * self.vary.fc).clamp(0.0, 2047.0) as u16;
            self.sid.write(reg::FC_LO, (fc & 7) as u8);
            self.sid.write(reg::FC_HI, (fc >> 3) as u8);
            self.sid.write(reg::RES_FILT, fl.res << 4 | fl.route);
            mv |= fl.mode;
            self.fc = (self.fc + fl.slide).clamp(fl.min, fl.max);
        } else if f == 0 {
            self.sid.write(reg::RES_FILT, 0);
        }
        self.sid.write(reg::MODE_VOL, mv);
        self.frame += 1;
        if self.run.iter().zip(0..3).all(|(r, n)| r.done || n >= sfx.tracks.len()) {
            self.playing = false;
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ChipSfxParams) {
        let input = |i: usize, d: f32| x.get(i).copied().unwrap_or(d);
        let (power, distance, pitch) = (input(0, 1.0), input(1, 0.0), input(2, 0.5));
        let v = p.variation.clamp(0.0, 1.0);
        let model = ChipModel::from_index(p.model.round().max(0.0) as usize);
        self.sid.set_model(model);
        self.sid.set_adsr_bug(p.adsr_bug >= 0.5);
        if !self.is_active() {
            // A fresh chip: no leftover envelope, noise from its power-on seed; with no
            // variation, the same trigger renders the same samples.
            self.sid.reset();
            if v <= 0.0 {
                self.rng = Rng::new(mix_seed(self.seed));
            }
            let mut mv = 0x0F;
            if let Some(f) = SFX[kind_of(p)].filter {
                mv |= f.mode;
            }
            self.sid.write(reg::MODE_VOL, mv);
            self.sid.settle_dc();
            self.air.reset();
        }
        self.sfx = kind_of(p);
        let sfx = SFX[self.sfx];
        let b = |rng: &mut Rng| rng.next_bipolar();
        self.vary = Vary {
            semis: v * if sfx.jingle { 0.25 } else { 0.8 } * b(&mut self.rng),
            slide: 1.0 + 0.15 * v * b(&mut self.rng),
            pw: v * 512.0 * b(&mut self.rng),
            fc: 1.0 + 0.15 * v * b(&mut self.rng),
            gate: (v * 1.4 * b(&mut self.rng)).round() as i32,
        };
        self.run = [Run::default(); 3];
        self.fc = sfx.filter.map(|f| f.fc).unwrap_or(0.0);
        self.transpose = (pitch.clamp(0.0, 1.0) - 0.5) * 24.0;
        self.level = (0.35 + 0.65 * power) * sfx.gain;
        self.distance = distance;
        self.frame = 0;
        self.until_frame = 0.0;
        self.playing = true;
        self.tail = TAIL;
    }

    pub fn is_active(&self) -> bool {
        self.playing || self.tail > 0.0
    }

    /// Upper bound on one trigger with params `p`, tail included.
    pub fn length(p: &ChipSfxParams) -> f32 {
        let sfx = &SFX[kind_of(p)];
        let fhz = frame_hz(p) as f32;
        let v = p.variation.clamp(0.0, 1.0);
        let jitter = if sfx.jingle { 0.0 } else { (v * 1.4).round() };
        sfx.tracks
            .iter()
            .map(|t| (t.gate_off() as f32 + jitter + 2.0) / fhz + DECAY_SECS[(t.sr & 0xF) as usize])
            .fold(0.0, f32::max)
            + ADSR_BUG
            + TAIL
            + SETTLE
    }

    fn render(&mut self, p: &ChipSfxParams, out: &mut [f32]) {
        let sr = self.sr;
        let spf = sr as f64 / frame_hz(p);
        let mut pos = 0;
        while pos < out.len() {
            if self.playing && self.until_frame <= 0.0 {
                self.frame();
                self.until_frame += spf;
            }
            let n = if self.playing { (self.until_frame.ceil() as usize).clamp(1, out.len() - pos) } else { out.len() - pos };
            self.sid.render(&mut out[pos..pos + n]);
            self.until_frame -= n as f64;
            pos += n;
        }
        let silent = (0..3).all(|k| self.sid.envelope(k) == 0);
        let pending = SFX[self.sfx].tracks.iter().any(|t| t.last_gate_on() + 1 >= self.frame);
        if silent && !pending && self.frame > 0 {
            // Every note has rung out: whatever the script still slides is inaudible.
            self.playing = false;
            self.tail -= out.len() as f32 / sr;
        }
        self.air.set(self.distance, 18000.0, 500.0, 1.0 - 0.75 * self.distance, sr);
        let g = self.level * p.gain;
        for s in out.iter_mut() {
            *s = self.air.tick(*s * g);
        }
        // The very end fades over the last few ms of the tail (nothing audible is left there).
        if self.tail <= 0.0 {
            out.iter_mut().for_each(|s| *s = 0.0);
        }
    }
}

impl Generator for ChipSfx {
    type P = ChipSfxParams;
    const NAME: &'static str = "chip_sfx";
    const CATEGORY: &'static str = "chip";
    const DOC: &'static str = "Classic C64 game sound effects on an emulated SID chip, each a 50 Hz register script the way C64 games \
        programmed them: jump, coin, power-up, extra life, zap, boom, hit, hurt, menu blip, select, pickup, game over and level start. \
        `chip/model` picks the 6581 (dirty filter, thumps) or the 8580 (clean); every trigger varies a little.";
    const INPUTS: &'static [InputSpec] = &[POWER, DISTANCE, PITCH];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    /// One preset per effect, everything else at its default.
    fn presets() -> Vec<(&'static str, ChipSfxParams)> {
        SFX_NAMES.iter().enumerate().map(|(i, &n)| (n, ChipSfxParams { kind: i as f32, ..ChipSfxParams::default() })).collect()
    }

    fn new(sr: f32) -> Self {
        let seed = Self::NAME.bytes().fold(0x811C_9DC5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
        let mut sid = Sid::new(ChipModel::Mos6581, sr);
        sid.reset();
        ChipSfx {
            sid,
            rng: Rng::new(mix_seed(seed)),
            seed,
            sr,
            sfx: 0,
            vary: Vary::default(),
            run: [Run::default(); 3],
            fc: 0.0,
            frame: 0,
            until_frame: 0.0,
            playing: false,
            tail: 0.0,
            transpose: 0.0,
            ratio: 1.0,
            level: 1.0,
            distance: 0.0,
            air: Air::default(),
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ChipSfxParams) {
        ChipSfx::trigger(self, x, p);
    }

    fn is_active(&self) -> bool {
        ChipSfx::is_active(self)
    }

    fn length(p: &ChipSfxParams) -> Option<f32> {
        Some(ChipSfx::length(p))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.ratio = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &ChipSfxParams, out: &mut [f32]) {
        debug_assert!(out.len() <= BLOCK);
        self.render(p, out);
    }
}
