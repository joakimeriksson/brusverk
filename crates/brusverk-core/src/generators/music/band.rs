//! The band of the adaptive music styles: modelled acoustic instruments, each a small pool of
//! allocation-free voices (the delay lines of the plucked strings are allocated once, in `new`).
//!
//! * **Plucked strings** (nylon guitar, ukulele, harp): Karplus-Strong waveguides (a delay
//!   line one period long, a loop low-pass, an all-pass for exact tuning), plucked by a burst
//!   of filtered noise; the pick position is a comb on the output and the guitar's and
//!   ukulele's bodies are two resonances.
//! * **Accordion**: free reeds, two per note tuned a few cents apart (the beating "musette"),
//!   a buzzy pulse through the reed chamber's formant, a bellows envelope.
//! * **Strings** (a section): three detuned saws per note with their own vibrato, through a
//!   body formant and a low-pass that opens with the bow pressure; legato, short (spiccato)
//!   and tremolo bowing.
//! * **Choir**: two detuned buzzes through three vowel formants ("ah" or "oo").
//! * **Felt piano**: eight slightly stretched partials (a modal piano string), a soft hammer.
//! * **Celesta and glockenspiel**: tuned metal bars (modal).
//! * **Percussion**: cajon (bass and slap), frame drum, a big low drum and a tom, a woodblock,
//!   tambourine and shaker, and a noise swell (a "riser") into a new section.
//!
//! The marimba-family voices, the bamboo flute, the bass, pad and drone are the jungle band's
//! ([`super::instruments`]).

use super::instruments::{
    Drone, Flute, GrainSpec, GrainVoice, ModalSpec, PadVoice, StruckPool, BASS, HAND_BASS,
    HAND_TONE, LOG_DRUM, SHAKER,
};
use crate::blocks::{hz_coef, OnePole};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};

/// The instruments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Ins {
    #[default]
    Guitar,
    Ukulele,
    Harp,
    Accordion,
    Flute,
    Strings,
    StringsShort,
    StringsTrem,
    LowStrings,
    Choir,
    Pad,
    Piano,
    Celesta,
    Glock,
    Bass,
    Drone,
    Kick,
    Slap,
    FrameLow,
    FrameHigh,
    Shaker,
    Tambourine,
    BigDrum,
    Tom,
    Wood,
    Riser,
    /// The SID chip's voices (the chiptune style).
    ChipLead,
    ChipBass,
    ChipArp,
    ChipKick,
    ChipSnare,
    ChipHat,
}

impl Ins {
    pub const COUNT: usize = 32;
    pub fn name(self) -> &'static str {
        [
            "guitar",
            "ukulele",
            "harp",
            "accordion",
            "flute",
            "strings",
            "strings (short)",
            "strings (tremolo)",
            "low strings",
            "choir",
            "pad",
            "felt piano",
            "celesta",
            "glockenspiel",
            "bass",
            "drone",
            "cajon bass",
            "cajon slap",
            "frame drum low",
            "frame drum high",
            "shaker",
            "tambourine",
            "big drum",
            "tom",
            "woodblock",
            "riser",
            "chip lead",
            "chip bass",
            "chip arp",
            "chip kick",
            "chip snare",
            "chip hat",
        ][self as usize]
    }
    /// Instruments with a pitch from the scale (the rest are drums, or tuned to the tonic).
    pub fn pitched(self) -> bool {
        !matches!(
            self,
            Ins::Kick
                | Ins::Slap
                | Ins::FrameLow
                | Ins::FrameHigh
                | Ins::Shaker
                | Ins::Tambourine
                | Ins::BigDrum
                | Ins::Tom
                | Ins::Wood
                | Ins::Riser
                | Ins::ChipKick
                | Ins::ChipSnare
                | Ins::ChipHat
        )
    }
}

fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

/// One decaying sinusoid (a complex one-pole resonator), as in the jungle band.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mode {
    re: f32,
    im: f32,
    c: f32,
    s: f32,
}

impl Mode {
    pub fn tune(&mut self, hz: f32, t60: f32, sr: f32) {
        if !(hz > 0.0 && hz < 0.45 * sr) {
            *self = Mode::default();
            return;
        }
        let r = (-6.91 / (t60.max(1e-3) * sr)).exp();
        let w = TAU * hz / sr;
        self.c = r * w.cos();
        self.s = r * w.sin();
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let re = self.c * self.re - self.s * self.im + x;
        self.im = self.s * self.re + self.c * self.im;
        self.re = re;
        self.im
    }
    /// Add an impulse (rings a sine that starts at zero).
    pub fn kick(&mut self, a: f32) {
        self.re += a;
    }
    pub fn level(&self) -> f32 {
        self.re.abs() + self.im.abs()
    }
    pub fn clear_phase(&mut self) {
        self.re = 0.0;
        self.im = 0.0;
    }
}

// ---------------------------------------------------------------------------------------------
// Plucked strings (Karplus-Strong)
// ---------------------------------------------------------------------------------------------

/// A plucked string's character.
#[derive(Clone, Copy, Debug)]
pub struct PluckSpec {
    /// Ring time (T60) of the fundamental at `ref_hz`, scaled by `(ref_hz / f)^t60_k`.
    pub t60: f32,
    pub ref_hz: f32,
    pub t60_k: f32,
    /// Loop low-pass: 0 (bright, metal-like) .. 0.5 (soft, nylon). Higher strings lose more.
    pub loss: f32,
    /// The pluck's brightness: the excitation's two-pole low-pass at velocity 0 and 1, in
    /// multiples of the fundamental (a finger's pluck falls about 12 dB an octave above it).
    pub soft_hz: f32,
    pub hard_hz: f32,
    /// Pick position (fraction of the string from the bridge): its comb notches the harmonics.
    pub pick: f32,
    /// Body resonances (Hz, T60, level).
    pub body: [(f32, f32, f32); 2],
    /// Finger noise at the pluck.
    pub finger: f32,
    /// Damping when the note is released (T60, s).
    pub damp_t60: f32,
}

pub const NYLON: PluckSpec = PluckSpec {
    t60: 5.5,
    ref_hz: 110.0,
    t60_k: 0.55,
    loss: 0.45,
    soft_hz: 0.55,
    hard_hz: 1.3,
    pick: 0.2,
    body: [(102.0, 0.12, 0.5), (215.0, 0.08, 0.35)],
    finger: 0.01,
    damp_t60: 0.25,
};

pub const UKULELE: PluckSpec = PluckSpec {
    t60: 1.4,
    ref_hz: 330.0,
    t60_k: 0.5,
    loss: 0.4,
    soft_hz: 1.6,
    hard_hz: 3.5,
    pick: 0.22,
    body: [(280.0, 0.07, 0.4), (560.0, 0.05, 0.25)],
    finger: 0.02,
    damp_t60: 0.12,
};

pub const HARP: PluckSpec = PluckSpec {
    t60: 5.5,
    ref_hz: 130.0,
    t60_k: 0.6,
    loss: 0.35,
    soft_hz: 1.0,
    hard_hz: 2.6,
    pick: 0.5,
    body: [(180.0, 0.15, 0.3), (420.0, 0.1, 0.2)],
    finger: 0.03,
    damp_t60: 0.6,
};

const PLUCK_BUF: usize = 4096;

#[derive(Clone, Debug)]
pub struct PluckVoice {
    buf: Vec<f32>,
    w: usize,
    n_int: usize,
    pick_d: usize,
    ap_c: f32,
    ap_x1: f32,
    ap_y1: f32,
    lp_x1: f32,
    loss: f32,
    g: f32,
    g_damp: f32,
    exc_left: u32,
    exc_lp: OnePole,
    exc_lp2: OnePole,
    exc_coef: f32,
    exc_amp: f32,
    finger: f32,
    finger_decay: f32,
    hold: u32,
    held: bool,
    body: [Mode; 2],
    body_g: [f32; 2],
    pub midi: u8,
    pub live: bool,
    pub pan: f32,
    level: f32,
}

impl PluckVoice {
    fn new(sr: f32) -> Self {
        let len = (PLUCK_BUF as f32 * sr / 48000.0).max(1024.0) as usize;
        PluckVoice {
            buf: vec![0.0; len.next_power_of_two()],
            w: 0,
            n_int: 100,
            pick_d: 10,
            ap_c: 0.0,
            ap_x1: 0.0,
            ap_y1: 0.0,
            lp_x1: 0.0,
            loss: 0.5,
            g: 0.99,
            g_damp: 0.9,
            exc_left: 0,
            exc_lp: OnePole::default(),
            exc_lp2: OnePole::default(),
            exc_coef: 0.5,
            exc_amp: 0.0,
            finger: 0.0,
            finger_decay: 0.99,
            hold: 0,
            held: false,
            body: [Mode::default(); 2],
            body_g: [0.0; 2],
            midi: 0,
            live: false,
            pan: 0.0,
            level: 0.0,
        }
    }

    /// Pluck at `f` Hz; `hold` samples later the string is damped (0 = let it ring).
    pub fn pluck(&mut self, spec: &PluckSpec, f: f32, vel: f32, hold: u32, sr: f32) {
        let vel = vel.clamp(0.0, 1.0);
        let mask = self.buf.len() - 1;
        let f = f.clamp(20.0, sr * 0.3);
        // A string still ringing is stopped by the new pluck (the finger lands on it).
        if self.live {
            for v in self.buf.iter_mut() {
                *v *= 0.25;
            }
        }
        // Loss grows with pitch (thin strings lose their treble sooner).
        let loss = (spec.loss * (1.0 + 0.25 * (f / 400.0).log2().max(0.0))).clamp(0.0, 0.5);
        let period = sr / f;
        let total = period - loss;
        let n_int = ((total - 0.15).floor() as usize).clamp(2, mask - 2);
        let frac = total - n_int as f32;
        self.n_int = n_int;
        self.ap_c = (1.0 - frac) / (1.0 + frac);
        self.loss = loss;
        let t60 = (spec.t60 * (spec.ref_hz / f).powf(spec.t60_k)).clamp(0.2, 12.0);
        self.g = 0.001f32.powf(1.0 / (t60 * f));
        self.g_damp = 0.001f32.powf(1.0 / (spec.damp_t60 * f));
        self.pick_d = ((spec.pick * period) as usize).clamp(1, n_int);
        self.exc_left = (period as u32).max(4);
        self.exc_coef = hz_coef(f * (spec.soft_hz + (spec.hard_hz - spec.soft_hz) * vel), sr);
        // Two poles near the fundamental lose level: make it up.
        self.exc_amp = (0.3 + 0.7 * vel) * 2.5;
        self.finger = spec.finger * vel;
        self.finger_decay = (-6.91 / (0.006 * sr)).exp();
        self.hold = hold;
        self.held = true;
        for (k, (bhz, bt, bl)) in spec.body.iter().enumerate() {
            self.body[k].tune(*bhz, *bt, sr);
            self.body_g[k] = *bl * 0.02;
        }
        self.live = true;
        self.level = 1.0;
    }

    #[inline]
    fn tick(&mut self, noise: f32) -> f32 {
        let mask = self.buf.len() - 1;
        let mut x = 0.0;
        if self.exc_left > 0 {
            self.exc_left -= 1;
            let e = self.exc_lp.lp(noise, self.exc_coef);
            x = self.exc_lp2.lp(e, self.exc_coef) * self.exc_amp;
        }
        if self.hold > 0 {
            self.hold -= 1;
            if self.hold == 0 {
                self.held = false;
            }
        }
        let g = if self.held || self.hold == 0 && self.g_damp >= self.g {
            self.g
        } else {
            self.g_damp
        };
        // The loop: delay, all-pass (fraction), one-zero low-pass, loss.
        let d = self.buf[(self.w + self.buf.len() - self.n_int) & mask];
        let ap = self.ap_c * (d - self.ap_y1) + self.ap_x1;
        self.ap_x1 = d;
        self.ap_y1 = ap;
        let lp = (1.0 - self.loss) * ap + self.loss * self.lp_x1;
        self.lp_x1 = ap;
        let y = lp * g + x;
        self.buf[self.w] = y;
        self.w = (self.w + 1) & mask;
        // Pick position: a comb on the output.
        let picked = y - self.buf[(self.w + self.buf.len() - 1 - self.pick_d) & mask];
        let mut out = picked;
        for k in 0..2 {
            out += self.body[k].tick(picked * self.body_g[k]);
        }
        if self.finger > 1e-5 {
            out += noise * self.finger;
            self.finger *= self.finger_decay;
        }
        self.level = self.level.max(y.abs());
        out
    }

    fn end_block(&mut self) {
        if self.level < 1e-4 && self.exc_left == 0 {
            self.live = false;
            self.buf.iter_mut().for_each(|v| *v = 0.0);
            self.ap_x1 = 0.0;
            self.ap_y1 = 0.0;
            self.lp_x1 = 0.0;
        }
        self.level *= 0.0;
    }

    /// Release now (damp).
    pub fn release(&mut self) {
        self.held = false;
        self.hold = 0;
        // Make the damping the active gain.
        if self.g_damp < self.g {
            self.g = self.g_damp;
        }
    }
}

/// A pool of strings. Guitars and ukuleles keep one voice per string (a strum re-plucks
/// strings in order); harps take the quietest.
#[derive(Clone, Debug)]
pub struct PluckPool {
    pub voices: Vec<PluckVoice>,
    pub spec: PluckSpec,
    rr: usize,
}

impl PluckPool {
    pub fn new(spec: PluckSpec, n: usize, sr: f32) -> Self {
        PluckPool {
            voices: (0..n).map(|_| PluckVoice::new(sr)).collect(),
            spec,
            rr: 0,
        }
    }

    /// Pluck on string `string` (a strum), or on the best free voice (`None`).
    pub fn pluck(
        &mut self,
        string: Option<usize>,
        midi: u8,
        vel: f32,
        hold: u32,
        pan: f32,
        sr: f32,
    ) {
        let k = match string {
            Some(s) => s % self.voices.len(),
            None => {
                // A string already playing this note, else a free one, else round robin.
                if let Some(k) = self.voices.iter().position(|v| v.live && v.midi == midi) {
                    k
                } else if let Some(k) = self.voices.iter().position(|v| !v.live) {
                    k
                } else {
                    self.rr = (self.rr + 1) % self.voices.len();
                    self.rr
                }
            }
        };
        let spec = self.spec;
        let v = &mut self.voices[k];
        v.pluck(&spec, hz(midi as f32), vel, hold, sr);
        v.midi = midi;
        v.pan = pan;
    }

    pub fn damp_all(&mut self) {
        for v in self.voices.iter_mut().filter(|v| v.live) {
            v.release();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Sustained voices: accordion, strings, choir
// ---------------------------------------------------------------------------------------------

/// A band-limited sawtooth (polyBLEP) at phase increment `dt`.
#[derive(Clone, Copy, Debug, Default)]
struct Saw {
    t: f32,
}

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

impl Saw {
    #[inline]
    fn tick(&mut self, dt: f32) -> f32 {
        let t = self.t;
        let y = 2.0 * t - 1.0 - blep(t, dt);
        self.t += dt;
        if self.t >= 1.0 {
            self.t -= 1.0;
        }
        y
    }
    /// A pulse of width `pw` from two saws' phases (the same phase, offset).
    #[inline]
    fn pulse(&self, dt: f32, pw: f32) -> f32 {
        let t = self.t;
        let mut v = if t < pw { 1.0 } else { -1.0 };
        v += blep(t, dt);
        v -= blep((t + 1.0 - pw).rem_euclid(1.0), dt);
        v - (2.0 * pw - 1.0)
    }
}

/// How a sustained note is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Bowing {
    #[default]
    Legato,
    Short,
    Tremolo,
}

/// A sustained voice: accordion reeds, a string section's note, or a choir's.
#[derive(Clone, Copy, Debug, Default)]
pub struct SustainVoice {
    osc: [Saw; 3],
    dt: [f32; 3],
    vib: [f32; 3],
    vib_rate: [f32; 3],
    drift: [f32; 3],
    pub hz: f32,
    target_hz: f32,
    amp: f32,
    peak: f32,
    att: f32,
    rel: f32,
    hold: u32,
    on: bool,
    bowing: Bowing,
    short_decay: f32,
    trem_phase: f32,
    t: f32,
    f: [Svf; 3],
    lp: Svf,
    pub midi: u8,
    pub pan: f32,
    pub amp_scale: f32,
    bright: f32,
}

/// Which instrument a [`SustainPool`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Accordion,
    Strings,
    Choir,
}

impl SustainVoice {
    pub fn active(&self) -> bool {
        self.on || self.amp > 1e-4
    }

    fn start(
        &mut self,
        kind: Kind,
        midi: u8,
        vel: f32,
        hold: u32,
        bowing: Bowing,
        sr: f32,
        rng: &mut Rng,
    ) {
        let f = hz(midi as f32);
        let legato = self.active() && self.midi == midi;
        self.midi = midi;
        self.target_hz = f;
        if !legato {
            self.hz = f;
            self.amp = if self.active() { self.amp * 0.5 } else { 0.0 };
            for k in 0..3 {
                self.osc[k].t = rng.next_f32();
                self.vib[k] = rng.next_f32() * TAU;
                self.vib_rate[k] = 4.8 + 1.2 * rng.next_f32();
                self.drift[k] = rng.next_bipolar();
            }
            self.t = 0.0;
        }
        let vel = vel.clamp(0.0, 1.0);
        self.peak = 0.3 + 0.7 * vel;
        self.bright = vel;
        self.hold = hold.max(1);
        self.on = true;
        self.bowing = bowing;
        let (att, rel) = match (kind, bowing) {
            (Kind::Accordion, _) => (0.025, 0.07),
            (Kind::Strings, Bowing::Short) => (0.008, 0.09),
            (Kind::Strings, _) => (0.12 + 0.25 * (1.0 - vel), 0.45),
            (Kind::Choir, _) => (0.3, 0.6),
        };
        self.att = 1.0 / (att * sr);
        self.rel = 1.0 / (rel * sr);
        self.short_decay = (-6.91 / (0.2 * sr)).exp();
    }

    /// Per-block control: pitch, vibrato, filters.
    fn control(&mut self, kind: Kind, frames: usize, sr: f32) {
        if !self.active() {
            return;
        }
        let dt = frames as f32 / sr;
        self.t += dt;
        self.hz += (self.target_hz - self.hz) * (1.0 - (-dt / 0.04).exp());
        let (detune, vib_depth) = match kind {
            // Musette: the second reed 12 cents sharp; the third (if any) 10 flat.
            Kind::Accordion => ([0.0, 0.0072, -0.0058], 0.0),
            Kind::Strings => (
                [-0.0035, 0.0, 0.0038],
                0.0045 * ((self.t - 0.15) / 0.4).clamp(0.0, 1.0),
            ),
            Kind::Choir => (
                [-0.004, 0.0042, 0.0],
                0.006 * ((self.t - 0.2) / 0.6).clamp(0.0, 1.0),
            ),
        };
        for k in 0..3 {
            self.vib[k] += TAU * self.vib_rate[k] * dt;
            if self.vib[k] > TAU {
                self.vib[k] -= TAU;
            }
            let f = self.hz
                * (1.0 + detune[k] + vib_depth * self.vib[k].sin() + 0.0008 * self.drift[k]);
            self.dt[k] = (f / sr).min(0.45);
        }
        match kind {
            Kind::Accordion => {
                // The reed chamber: a broad formant near 1.1 kHz and a gentle top cut.
                // Measured (a Db5): H2 -7, H3-H4 -25, H5-H6 -17..-13 dB: a dip above the
                // fundamental and a reed formant near 3 kHz.
                self.f[0].set(FilterMode::LowPass, 1100.0, 0.1, sr);
                self.f[1].set(FilterMode::BandPass, 3000.0, 0.45, sr);
                self.lp
                    .set(FilterMode::LowPass, 5000.0 + 2000.0 * self.bright, 0.1, sr);
            }
            Kind::Strings => {
                // Body resonances (the violin family's main air and wood modes and the bridge
                // hill) and a bow-pressure low-pass.
                self.f[0].set(FilterMode::BandPass, 480.0, 0.3, sr);
                self.f[1].set(FilterMode::BandPass, 2400.0, 0.3, sr);
                let cut = (self.hz * (9.0 + 8.0 * self.bright)).clamp(1500.0, 9000.0);
                self.lp.set(FilterMode::LowPass, cut, 0.05, sr);
            }
            Kind::Choir => {
                // "Ah" (700, 1150, 2700 Hz), darker with the register.
                // "Ah" (F1 ~650, F2 ~1100, F3 ~2600 Hz) over a soft buzz: the reference choir
                // pad's harmonics fall -7..-17 dB through the first five, -35 above.
                self.f[0].set(FilterMode::BandPass, 650.0, 0.5, sr);
                self.f[1].set(FilterMode::BandPass, 1100.0, 0.55, sr);
                self.f[2].set(FilterMode::BandPass, 2600.0, 0.6, sr);
                self.lp.set(
                    FilterMode::LowPass,
                    (self.hz * 6.0).clamp(800.0, 2400.0),
                    0.05,
                    sr,
                );
            }
        }
    }

    #[inline]
    fn tick(&mut self, kind: Kind, noise: f32, trem_hz: f32, sr: f32) -> f32 {
        if !self.active() {
            return 0.0;
        }
        if self.on {
            match self.bowing {
                Bowing::Short => {
                    // A short stroke: up fast, then dying away, released at the end.
                    if self.amp < self.peak && self.t < 0.02 {
                        self.amp = (self.amp + self.peak * self.att).min(self.peak);
                    } else {
                        self.amp *= self.short_decay;
                    }
                }
                _ => self.amp += (self.peak - self.amp) * self.att.min(1.0) * 3.0,
            }
            if self.hold > 0 {
                self.hold -= 1;
            } else {
                self.on = false;
            }
        } else {
            self.amp -= self.amp * self.rel * 3.0;
            if self.amp < 1e-4 {
                self.amp = 0.0;
                return 0.0;
            }
        }
        let y = match kind {
            Kind::Accordion => {
                let a = self.osc[0].pulse(self.dt[0], 0.22);
                let b = self.osc[1].pulse(self.dt[1], 0.3);
                let s = self.osc[0].tick(self.dt[0]) * 0.5 + self.osc[1].tick(self.dt[1]) * 0.5;
                let raw = a + b + 0.6 * s;
                let shaped = self.f[0].tick(raw) * 1.0 + self.f[1].tick(raw) * 0.75 + raw * 0.04;
                self.lp.tick(shaped) * 0.32
            }
            Kind::Strings => {
                let raw = self.osc[0].tick(self.dt[0])
                    + self.osc[1].tick(self.dt[1])
                    + self.osc[2].tick(self.dt[2])
                    + noise * 0.05;
                let body = self.f[0].tick(raw) * 0.8 + self.f[1].tick(raw) * 0.9 + raw * 0.45;
                self.lp.tick(body) * 0.28
            }
            Kind::Choir => {
                let raw =
                    self.osc[0].tick(self.dt[0]) + self.osc[1].tick(self.dt[1]) + noise * 0.12;
                let v = self.f[0].tick(raw) * 0.6
                    + self.f[1].tick(raw) * 0.25
                    + self.f[2].tick(raw) * 0.06
                    + raw * 0.25;
                self.lp.tick(v) * 0.55
            }
        };
        let mut a = self.amp;
        if self.bowing == Bowing::Tremolo {
            // Bowed tremolo: fast, slightly uneven strokes.
            self.trem_phase += trem_hz / sr * (1.0 + 0.1 * noise);
            if self.trem_phase >= 1.0 {
                self.trem_phase -= 1.0;
            }
            // A smooth stroke shape (no cusp: that would click).
            let st = (TAU * self.trem_phase).sin();
            a *= 0.5 + 0.5 * st * st;
        }
        y * a * self.amp_scale
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SustainPool<const N: usize> {
    pub voices: [SustainVoice; N],
    pub kind: Kind,
}

impl<const N: usize> SustainPool<N> {
    pub fn new(kind: Kind) -> Self {
        SustainPool {
            voices: [SustainVoice::default(); N],
            kind,
        }
    }

    /// Play `midi` for `hold` samples. A note already sounding is continued (a common tone
    /// held through a chord change).
    pub fn note(
        &mut self,
        midi: u8,
        vel: f32,
        hold: u32,
        bowing: Bowing,
        amp: f32,
        pan: f32,
        tie: bool,
        sr: f32,
        rng: &mut Rng,
    ) {
        let k = if let Some(k) = self.voices.iter().position(|v| {
            tie && v.on && v.midi == midi && bowing == Bowing::Legato && v.bowing == Bowing::Legato
        }) {
            // Held through: just extend it.
            self.voices[k].hold = self.voices[k].hold.max(hold);
            self.voices[k].peak = 0.3 + 0.7 * vel.clamp(0.0, 1.0);
            return;
        } else if let Some(k) = self.voices.iter().position(|v| !v.active()) {
            k
        } else {
            // The quietest.
            let mut best = 0;
            let mut q = f32::MAX;
            for (k, v) in self.voices.iter().enumerate() {
                let l = v.amp + if v.on { 1.0 } else { 0.0 };
                if l < q {
                    q = l;
                    best = k;
                }
            }
            best
        };
        let kind = self.kind;
        let v = &mut self.voices[k];
        v.start(kind, midi, vel, hold, bowing, sr, rng);
        v.amp_scale = amp;
        v.pan = pan;
    }

    pub fn control(&mut self, frames: usize, sr: f32) {
        let kind = self.kind;
        for v in self.voices.iter_mut() {
            v.control(kind, frames, sr);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Felt piano (modal string)
// ---------------------------------------------------------------------------------------------

const PIANO_PARTIALS: usize = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct PianoVoice {
    modes: [Mode; PIANO_PARTIALS],
    thump: f32,
    thump_decay: f32,
    thump_lp: OnePole,
    thump_coef: f32,
    gate: f32,
    release: f32,
    hold: u32,
    pub live: bool,
    pub pan: f32,
    pub midi: u8,
}

impl PianoVoice {
    /// Strike: soft felt hammers excite the low partials most; `hold` > 0 lifts the damper off
    /// for that long.
    pub fn strike(&mut self, midi: u8, vel: f32, hold: u32, felt: f32, sr: f32) {
        let f = hz(midi as f32);
        let vel = vel.clamp(0.0, 1.0);
        // Inharmonicity grows up the keyboard.
        let b = 0.00015 * (f / 130.0).max(1.0);
        let t0 = (13.0 * (130.0 / f).powf(0.5)).clamp(1.5, 16.0);
        // The hammer's brightness: felt softens the upper partials (-6..-12 dB per octave).
        let slope = 1.0 + 1.2 * felt - 0.6 * vel;
        for n in 0..PIANO_PARTIALS {
            let k = (n + 1) as f32;
            let fk = f * k * (1.0 + b * k * k).sqrt();
            let t60 = t0 / k.powf(0.7);
            self.modes[n].tune(fk, t60, sr);
            // A felt hammer at ~1/8 of the string: the 8th partial notched.
            let notch = (core::f32::consts::PI * k * 0.12).sin().abs().max(0.05);
            self.modes[n].clear_phase();
            self.modes[n].kick(k.powf(-slope) * notch * (0.25 + 0.75 * vel) * 0.35);
        }
        self.thump = 0.05 * vel;
        self.thump_decay = (-6.91 / (0.03 * sr)).exp();
        self.thump_coef = hz_coef(400.0, sr);
        self.gate = 1.0;
        self.hold = hold;
        self.release = (-6.91 / (0.35 * sr)).exp();
        self.live = true;
        self.midi = midi;
    }

    #[inline]
    fn tick(&mut self, noise: f32) -> f32 {
        let mut y = 0.0;
        for m in self.modes.iter_mut() {
            y += m.tick(0.0);
        }
        if self.thump > 1e-5 {
            y += self.thump_lp.lp(noise, self.thump_coef) * self.thump;
            self.thump *= self.thump_decay;
        }
        if self.hold > 0 {
            self.hold -= 1;
            if self.hold == 0 {
                self.gate = 0.999;
            }
        }
        if self.gate < 1.0 {
            self.gate *= self.release;
        }
        y * self.gate
    }

    fn end_block(&mut self) {
        let e: f32 = self.modes.iter().map(|m| m.level()).sum::<f32>() * self.gate;
        if e < 2e-5 && self.thump < 1e-5 {
            self.live = false;
            self.modes.iter_mut().for_each(|m| m.clear_phase());
        }
    }

    fn loudness(&self) -> f32 {
        self.modes.iter().map(|m| m.level()).sum::<f32>() * self.gate
    }
}

// ---------------------------------------------------------------------------------------------
// Tuned metal and drums (modal specs for the jungle band's struck voice)
// ---------------------------------------------------------------------------------------------

/// Celesta: steel bars over wooden resonators: a nearly pure fundamental, a weak octave from
/// the resonator and the bar's high inharmonic modes dying fast.
pub const CELESTA: ModalSpec = ModalSpec {
    n: 4,
    ratio: [1.0, 2.0, 2.76, 5.4, 0.0],
    soft: [1.0, 0.08, 0.12, 0.05, 0.0],
    hard: [1.0, 0.12, 0.3, 0.15, 0.0],
    t60: [1.0, 0.5, 0.25, 0.1, 0.0],
    ref_t60: 3.6,
    ref_hz: 1047.0,
    t60_k: 0.4,
    t60_max: 3.0,
    click: 0.15,
    click_hz: 4000.0,
    click_s: 0.003,
};

/// Glockenspiel (sgossner's G5): partials at 1 : 3.03 (-11 dB) : 5.67 : 8.93 (-45 dB), long ringing.
pub const GLOCK: ModalSpec = ModalSpec {
    n: 4,
    ratio: [1.0, 3.03, 5.67, 8.93, 0.0],
    soft: [1.0, 0.3, 0.006, 0.006, 0.0],
    hard: [1.0, 0.35, 0.03, 0.02, 0.0],
    t60: [1.0, 0.3, 0.15, 0.1, 0.0],
    ref_t60: 3.5,
    ref_hz: 1568.0,
    t60_k: 0.3,
    t60_max: 4.5,
    click: 0.3,
    click_hz: 6000.0,
    click_s: 0.002,
};

/// Cajon, bass stroke (the palm in the middle of the face): a low thump.
pub const CAJON_BASS: ModalSpec = ModalSpec {
    n: 4,
    ratio: [1.0, 1.37, 2.14, 4.7, 0.0],
    soft: [1.0, 0.5, 0.3, 0.1, 0.0],
    hard: [1.0, 0.6, 0.45, 0.2, 0.0],
    t60: [1.0, 0.6, 1.1, 0.85, 0.0],
    ref_t60: 0.32,
    ref_hz: 136.0,
    t60_k: 0.0,
    t60_max: 0.5,
    click: 0.06,
    click_hz: 700.0,
    click_s: 0.006,
};

/// Cajon, slap at the top edge: wood modes and the snare wires' rattle (a long noise burst).
pub const CAJON_SLAP: ModalSpec = ModalSpec {
    n: 4,
    ratio: [1.0, 1.48, 2.3, 3.1, 0.0],
    soft: [0.5, 0.45, 0.3, 0.2, 0.0],
    hard: [0.5, 0.55, 0.45, 0.35, 0.0],
    t60: [1.0, 0.8, 0.6, 0.5, 0.0],
    ref_t60: 0.12,
    ref_hz: 260.0,
    t60_k: 0.0,
    t60_max: 0.2,
    click: 0.9,
    click_hz: 3200.0,
    click_s: 0.07,
};

/// A big low drum (a large barrel drum played with mallets): membrane modes, a long boom.
pub const BIG_DRUM: ModalSpec = ModalSpec {
    n: 5,
    ratio: [1.0, 1.59, 2.14, 2.3, 2.65],
    soft: [1.0, 0.4, 0.15, 0.1, 0.08],
    hard: [1.0, 0.55, 0.3, 0.2, 0.15],
    t60: [1.0, 0.55, 0.4, 0.35, 0.3],
    ref_t60: 1.5,
    ref_hz: 55.0,
    t60_k: 0.0,
    t60_max: 1.8,
    click: 0.25,
    click_hz: 500.0,
    click_s: 0.015,
};

/// A floor tom: a smaller membrane, shorter.
pub const TOM: ModalSpec = ModalSpec {
    n: 4,
    ratio: [1.0, 1.59, 2.14, 2.65, 0.0],
    soft: [1.0, 0.35, 0.15, 0.08, 0.0],
    hard: [1.0, 0.5, 0.25, 0.15, 0.0],
    t60: [1.0, 0.6, 0.45, 0.35, 0.0],
    ref_t60: 0.55,
    ref_hz: 110.0,
    t60_k: 0.0,
    t60_max: 0.8,
    click: 0.3,
    click_hz: 1500.0,
    click_s: 0.008,
};

/// Tambourine jingles: pairs of thin brass discs, bright and splashy.
pub const TAMBOURINE: GrainSpec = GrainSpec {
    attack_s: 0.004,
    decay_s: 0.16,
    hz: 7000.0,
    res: 0.5,
    density: 0.5,
    hp_hz: 5000.0,
};

// ---------------------------------------------------------------------------------------------
// Riser
// ---------------------------------------------------------------------------------------------

/// A swell of filtered noise rising into a downbeat (a reversed cymbal).
#[derive(Clone, Copy, Debug, Default)]
pub struct Riser {
    t: f32,
    len: f32,
    amp: f32,
    bp: Svf,
    on: bool,
}

impl Riser {
    pub fn start(&mut self, secs: f32, vel: f32) {
        self.t = 0.0;
        self.len = secs.max(0.1);
        self.amp = vel;
        self.on = true;
    }
    pub fn active(&self) -> bool {
        self.on
    }
    fn control(&mut self, frames: usize, sr: f32) {
        if self.on {
            let x = (self.t / self.len).clamp(0.0, 1.0);
            self.bp
                .set(FilterMode::BandPass, 1500.0 * (8.0f32).powf(x), 0.35, sr);
        }
        let _ = frames;
    }
    #[inline]
    fn tick(&mut self, noise: f32, sr: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        self.t += 1.0 / sr;
        let x = self.t / self.len;
        if x >= 1.0 {
            self.on = false;
            return 0.0;
        }
        // Rising swell, cut at the downbeat with a 10 ms fade.
        let env = x * x * x * ((1.0 - x) * self.len / 0.01).min(1.0);
        self.bp.tick(noise) * env * self.amp
    }
}

// ---------------------------------------------------------------------------------------------
// The band
// ---------------------------------------------------------------------------------------------

/// A note for the band.
#[derive(Clone, Copy, Debug, Default)]
pub struct Play {
    pub ins: Ins,
    pub midi: u8,
    pub vel: f32,
    /// How long it is held, in samples (struck instruments ring on unless damped).
    pub hold: u32,
    /// String to use (guitar/ukulele strums), or 255 for any.
    pub string: u8,
    /// Mix level of its part.
    pub amp: f32,
    /// A held part (pads, guide tones): a note already sounding at this pitch is continued
    /// through the chord change instead of struck again.
    pub tie: bool,
}

/// Per-instrument mix: level, pan and reverb send.
#[derive(Clone, Copy, Debug)]
pub struct Mix {
    pub gain: f32,
    pub pan: f32,
    pub send: f32,
}

const fn mx(gain: f32, pan: f32, send: f32) -> Mix {
    Mix { gain, pan, send }
}

/// Default levels, pans and sends, in [`Ins`] order (a style may scale them).
pub const MIX: [Mix; Ins::COUNT] = [
    mx(0.55, -0.25, 0.25), // guitar
    mx(0.6, 0.25, 0.22),   // ukulele
    mx(0.55, -0.35, 0.4),  // harp
    mx(0.42, 0.2, 0.25),   // accordion
    mx(0.2, 0.15, 0.35),   // flute
    mx(0.36, 0.0, 0.45),   // strings
    mx(0.42, 0.1, 0.3),    // strings short
    mx(0.3, -0.1, 0.45),   // strings tremolo
    mx(0.42, -0.15, 0.35), // low strings
    mx(0.3, 0.0, 0.55),    // choir
    mx(0.05, 0.0, 0.3),    // pad
    mx(0.75, -0.1, 0.35),  // piano
    mx(0.3, 0.35, 0.45),   // celesta
    mx(0.24, 0.4, 0.45),   // glock
    mx(0.3, 0.0, 0.05),    // bass
    mx(0.06, 0.0, 0.25),   // drone
    mx(0.42, 0.0, 0.08),   // cajon bass
    mx(0.2, 0.05, 0.12),   // cajon slap
    mx(0.2, -0.2, 0.15),   // frame low
    mx(0.16, -0.2, 0.15),  // frame high
    mx(4.0, 0.5, 0.12),    // shaker
    mx(2.2, -0.45, 0.15),  // tambourine
    mx(0.45, 0.0, 0.3),    // big drum
    mx(0.3, -0.3, 0.25),   // tom
    mx(0.22, 0.35, 0.15),  // woodblock
    mx(0.12, 0.0, 0.4),    // riser
    mx(1.0, 0.0, 0.0),     // chip voices (mixed by the chip)
    mx(1.0, 0.0, 0.0),
    mx(1.0, 0.0, 0.0),
    mx(1.0, 0.0, 0.0),
    mx(1.0, 0.0, 0.0),
    mx(1.0, 0.0, 0.0),
];

/// The acoustic band.
pub struct Band {
    sr: f32,
    pub guitar: PluckPool,
    pub ukulele: PluckPool,
    pub harp: PluckPool,
    pub accordion: SustainPool<10>,
    pub strings: SustainPool<16>,
    pub choir: SustainPool<6>,
    pub flute: Flute,
    pub pad: [PadVoice; 6],
    pub piano: [PianoVoice; 10],
    pub celesta: StruckPool<8>,
    pub bass: StruckPool<2>,
    pub drone: Drone,
    pub drums: StruckPool<8>,
    pub low_drums: StruckPool<4>,
    pub shaker: [GrainVoice; 3],
    pub tamb: [GrainVoice; 3],
    pub riser: Riser,
    drum_pans: [f32; 8],
    low_pans: [f32; 4],
    shaker_i: usize,
    tamb_i: usize,
    noise: Rng,
    grains: Rng,
    rng: Rng,
    /// Scale of each instrument's level (the style's balance).
    pub gain: [f32; Ins::COUNT],
    pub felt: f32,
    /// Speed of string tremolo, Hz.
    pub trem_hz: f32,
}

impl Band {
    pub fn new(sr: f32, seed: u32) -> Self {
        Band {
            sr,
            guitar: PluckPool::new(NYLON, 6, sr),
            ukulele: PluckPool::new(UKULELE, 4, sr),
            harp: PluckPool::new(HARP, 12, sr),
            accordion: SustainPool::new(Kind::Accordion),
            strings: SustainPool::new(Kind::Strings),
            choir: SustainPool::new(Kind::Choir),
            flute: Flute::default(),
            pad: [PadVoice::default(); 6],
            piano: [PianoVoice::default(); 10],
            celesta: StruckPool::default(),
            bass: StruckPool::default(),
            drone: Drone::default(),
            drums: StruckPool::default(),
            low_drums: StruckPool::default(),
            shaker: [GrainVoice::default(); 3],
            tamb: [GrainVoice::default(); 3],
            riser: Riser::default(),
            drum_pans: [0.0; 8],
            low_pans: [0.0; 4],
            shaker_i: 0,
            tamb_i: 0,
            noise: Rng::new(seed ^ 0x5157),
            grains: Rng::new(seed ^ 0x6A11),
            rng: Rng::new(seed ^ 0x77),
            gain: [1.0; Ins::COUNT],
            felt: 0.6,
            trem_hz: 13.0,
        }
    }

    /// Start a note.
    pub fn play(&mut self, p: &Play) {
        let sr = self.sr;
        let f = hz(p.midi as f32);
        let mix = MIX[p.ins as usize];
        let amp = p.amp * self.gain[p.ins as usize];
        let vel = p.vel.clamp(0.0, 1.0);
        let string = if p.string == 255 {
            None
        } else {
            Some(p.string as usize)
        };
        // Register spreads the pitched parts a little across the stage.
        let spread = ((p.midi as f32 - 62.0) / 40.0).clamp(-0.2, 0.2);
        match p.ins {
            Ins::Guitar => self.guitar.pluck(
                string,
                p.midi,
                vel * amp.min(1.5),
                p.hold,
                mix.pan + spread,
                sr,
            ),
            Ins::Ukulele => self.ukulele.pluck(
                string,
                p.midi,
                vel * amp.min(1.5),
                p.hold,
                mix.pan + spread,
                sr,
            ),
            Ins::Harp => self.harp.pluck(
                None,
                p.midi,
                vel * amp.min(1.5),
                0,
                mix.pan + 2.0 * spread,
                sr,
            ),
            Ins::Accordion => self.accordion.note(
                p.midi,
                vel,
                p.hold,
                Bowing::Legato,
                amp,
                mix.pan,
                p.tie,
                sr,
                &mut self.rng,
            ),
            Ins::Strings => self.strings.note(
                p.midi,
                vel,
                p.hold,
                Bowing::Legato,
                amp,
                mix.pan + 2.0 * spread,
                p.tie,
                sr,
                &mut self.rng,
            ),
            Ins::StringsShort => self.strings.note(
                p.midi,
                vel,
                p.hold,
                Bowing::Short,
                amp * MIX[Ins::StringsShort as usize].gain / MIX[Ins::Strings as usize].gain,
                mix.pan + spread,
                p.tie,
                sr,
                &mut self.rng,
            ),
            Ins::StringsTrem => self.strings.note(
                p.midi,
                vel,
                p.hold,
                Bowing::Tremolo,
                amp * MIX[Ins::StringsTrem as usize].gain / MIX[Ins::Strings as usize].gain,
                mix.pan + spread,
                p.tie,
                sr,
                &mut self.rng,
            ),
            Ins::LowStrings => self.strings.note(
                p.midi,
                vel,
                p.hold,
                Bowing::Legato,
                amp * MIX[Ins::LowStrings as usize].gain / MIX[Ins::Strings as usize].gain,
                mix.pan,
                p.tie,
                sr,
                &mut self.rng,
            ),
            Ins::Choir => self.choir.note(
                p.midi,
                vel,
                p.hold,
                Bowing::Legato,
                amp,
                mix.pan + spread,
                p.tie,
                sr,
                &mut self.rng,
            ),
            Ins::Flute => {
                self.flute.note(f, vel, p.hold.max(1), sr);
                self.flute.amp_scale = amp;
                self.flute.pan = mix.pan;
            }
            Ins::Pad => {
                // A pad note held for `hold`: the generator releases it at the next chord.
                if self.pad.iter().any(|v| v.on && v.midi == p.midi) {
                    return;
                }
                let k = self
                    .pad
                    .iter()
                    .position(|v| !v.active())
                    .unwrap_or_else(|| self.pad.iter().position(|v| !v.on).unwrap_or(0));
                self.pad[k].start(p.midi, f, sr);
            }
            Ins::Piano => {
                let mut best = 0;
                let mut q = f32::MAX;
                for (k, v) in self.piano.iter().enumerate() {
                    if !v.live {
                        best = k;
                        break;
                    }
                    let l = v.loudness();
                    if l < q {
                        q = l;
                        best = k;
                    }
                }
                let v = &mut self.piano[best];
                v.strike(p.midi, vel * amp.min(2.0), p.hold, self.felt, sr);
                v.pan = mix.pan + 2.0 * spread;
            }
            Ins::Celesta | Ins::Glock => {
                let spec = if p.ins == Ins::Celesta {
                    CELESTA
                } else {
                    GLOCK
                };
                let v = self.celesta.voice();
                v.strike(&spec, f, vel, amp, 0, sr);
                v.pan = mix.pan;
            }
            Ins::Bass => {
                self.bass.release_all(sr);
                let v = self.bass.voice();
                v.strike(&BASS, f, vel, amp, p.hold.max(1), sr);
                v.pan = 0.0;
            }
            Ins::Drone => {
                self.drone.target = vel * amp;
                self.drone.hz = f;
            }
            Ins::Kick | Ins::Slap | Ins::FrameLow | Ins::FrameHigh | Ins::Wood => {
                let (spec, f) = match p.ins {
                    Ins::Kick => (CAJON_BASS, 120.0),
                    Ins::Slap => (CAJON_SLAP, 260.0),
                    Ins::FrameLow => (HAND_BASS, 66.0),
                    Ins::FrameHigh => (HAND_TONE, 196.0),
                    _ => (LOG_DRUM, f),
                };
                let v = self.drums.voice();
                v.strike(&spec, f, vel, amp, 0, sr);
                v.pan = mix.pan;
            }
            Ins::BigDrum | Ins::Tom => {
                let (spec, f) = if p.ins == Ins::BigDrum {
                    (BIG_DRUM, 55.0)
                } else {
                    (TOM, if p.midi > 0 { f } else { 110.0 })
                };
                let v = self.low_drums.voice();
                v.strike(&spec, f, vel, amp, 0, sr);
                v.pan = mix.pan;
            }
            Ins::Shaker => {
                let i = self.shaker_i;
                self.shaker_i = (i + 1) % self.shaker.len();
                self.shaker[i].hit(&SHAKER, vel * amp, sr);
                self.shaker[i].pan = mix.pan;
            }
            Ins::Tambourine => {
                let i = self.tamb_i;
                self.tamb_i = (i + 1) % self.tamb.len();
                self.tamb[i].hit(&TAMBOURINE, vel * amp, sr);
                self.tamb[i].pan = mix.pan;
            }
            Ins::Riser => self.riser.start(p.hold as f32 / sr, vel * amp),
            _ => {}
        }
    }

    /// Release the pad notes not in `keep`.
    pub fn pad_keep(&mut self, keep: &[u8]) {
        for v in self.pad.iter_mut() {
            if v.on && !keep.contains(&v.midi) {
                v.stop();
            }
        }
    }

    /// Silence the drone (it fades).
    pub fn drone_off(&mut self) {
        self.drone.target = 0.0;
    }

    /// Render one block into the dry mix (`l`, `r`) and the reverb send. `pad_gain` scales the
    /// pad, `trem` is the pad's tremolo depth.
    pub fn render(
        &mut self,
        l: &mut [f32],
        r: &mut [f32],
        send: &mut [f32],
        width: f32,
        pad_gain: f32,
    ) {
        let sr = self.sr;
        let frames = l.len();
        self.flute.control(frames);
        self.accordion.control(frames, sr);
        self.strings.control(frames, sr);
        self.choir.control(frames, sr);
        for v in self.pad.iter_mut() {
            v.control();
        }
        self.drone.control(sr);
        self.riser.control(frames, sr);
        // Pans of the struck pools (copied out so the loops below can borrow freely).
        for (k, v) in self.drums.voices.iter().enumerate() {
            self.drum_pans[k] = v.pan;
        }
        for (k, v) in self.low_drums.voices.iter().enumerate() {
            self.low_pans[k] = v.pan;
        }
        let pad_att = 1.0 / (0.9 * sr);
        let pad_rel = 1.0 / (1.8 * sr);
        let pad_lp = hz_coef(1600.0, sr);
        let drone_k = 1.0 / (2.0 * sr);
        let g = self.gain;
        let gm = |i: Ins| MIX[i as usize].gain;
        let sendof = |i: Ins| MIX[i as usize].send;
        let trem_hz = self.trem_hz;
        for i in 0..frames {
            let noise = self.noise.next_bipolar();
            let (mut a, mut b, mut s) = (0.0f32, 0.0f32, 0.0f32);
            let mut add = |y: f32, pan: f32, snd: f32| {
                let pan = (pan * width).clamp(-1.0, 1.0);
                a += y * (1.0 - pan).min(1.0);
                b += y * (1.0 + pan).min(1.0);
                s += y * snd;
            };
            for (pool, ins) in [
                (&mut self.guitar, Ins::Guitar),
                (&mut self.ukulele, Ins::Ukulele),
                (&mut self.harp, Ins::Harp),
            ] {
                let (gg, ss) = (gm(ins), sendof(ins));
                for v in pool.voices.iter_mut().filter(|v| v.live) {
                    let y = v.tick(noise) * gg;
                    add(y, v.pan, ss);
                }
            }
            for v in self.accordion.voices.iter_mut().filter(|v| v.active()) {
                let y = v.tick(Kind::Accordion, noise, trem_hz, sr) * gm(Ins::Accordion);
                add(y, v.pan, sendof(Ins::Accordion));
            }
            for v in self.strings.voices.iter_mut().filter(|v| v.active()) {
                let y = v.tick(Kind::Strings, noise, trem_hz, sr) * gm(Ins::Strings);
                add(y, v.pan, sendof(Ins::Strings));
            }
            for v in self.choir.voices.iter_mut().filter(|v| v.active()) {
                let y = v.tick(Kind::Choir, noise, trem_hz, sr) * gm(Ins::Choir);
                add(y, v.pan, sendof(Ins::Choir));
            }
            if self.flute.active() {
                let y = self.flute.tick(noise) * gm(Ins::Flute);
                add(y, self.flute.pan, sendof(Ins::Flute));
            }
            for v in self.piano.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * gm(Ins::Piano);
                add(y, v.pan, sendof(Ins::Piano));
            }
            for v in self.celesta.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * gm(Ins::Celesta);
                add(y, v.pan, sendof(Ins::Celesta));
            }
            for v in self.bass.voices.iter_mut().filter(|v| v.live) {
                let y = v.tick(noise) * gm(Ins::Bass);
                add(y, 0.0, sendof(Ins::Bass));
            }
            for (k, v) in self.drums.voices.iter_mut().enumerate() {
                if v.live {
                    let y = v.tick(noise) * 0.4;
                    add(y, self.drum_pans[k], 0.12);
                }
            }
            for (k, v) in self.low_drums.voices.iter_mut().enumerate() {
                if v.live {
                    let y = v.tick(noise) * 0.4;
                    add(y, self.low_pans[k], 0.28);
                }
            }
            for v in self.shaker.iter_mut().filter(|v| v.active()) {
                let y = v.tick(&mut self.grains) * gm(Ins::Shaker) * g[Ins::Shaker as usize];
                add(y, v.pan, sendof(Ins::Shaker));
            }
            for v in self.tamb.iter_mut().filter(|v| v.active()) {
                let y =
                    v.tick(&mut self.grains) * gm(Ins::Tambourine) * g[Ins::Tambourine as usize];
                add(y, v.pan, sendof(Ins::Tambourine));
            }
            if self.riser.active() {
                let y = self.riser.tick(noise, sr) * gm(Ins::Riser);
                add(y, 0.0, sendof(Ins::Riser));
            }
            for v in self.pad.iter_mut().filter(|v| v.active()) {
                let (pa, pb) = v.tick(pad_att, pad_rel, pad_lp);
                add(pa * pad_gain * gm(Ins::Pad), -0.6, 0.35);
                add(pb * pad_gain * gm(Ins::Pad), 0.6, 0.35);
            }
            let d = self.drone.tick(noise, drone_k) * gm(Ins::Drone);
            if d != 0.0 {
                add(d, 0.0, sendof(Ins::Drone));
            }
            l[i] = a;
            r[i] = b;
            send[i] = s;
        }
        let f = frames as u32;
        for v in self
            .celesta
            .voices
            .iter_mut()
            .chain(self.bass.voices.iter_mut())
            .chain(self.drums.voices.iter_mut())
            .chain(self.low_drums.voices.iter_mut())
        {
            if v.live {
                v.end_block(f);
            }
        }
        for pool in [&mut self.guitar, &mut self.ukulele, &mut self.harp] {
            for v in pool.voices.iter_mut().filter(|v| v.live) {
                v.end_block();
            }
        }
        for v in self.piano.iter_mut().filter(|v| v.live) {
            v.end_block();
        }
    }
}

/// One dry note of an instrument, mono, for analysis and A/B listening against recordings.
pub fn render_note(ins: Ins, midi: u8, vel: f32, secs: f32, sr: f32) -> Vec<f32> {
    let mut band = Band::new(sr, 0x5EED);
    let n = (secs * sr) as usize;
    // Plucked and struck notes ring freely; held ones are released at 60 %.
    let hold = if matches!(ins, Ins::Guitar | Ins::Ukulele | Ins::Harp | Ins::Piano) {
        0
    } else {
        (secs * 0.6 * sr) as u32
    };
    band.play(&Play {
        ins,
        midi,
        vel,
        hold,
        string: 255,
        amp: 1.0,
        tie: false,
    });
    let mut out = vec![0.0; n];
    let (mut l, mut r, mut s) = ([0.0f32; 32], [0.0f32; 32], [0.0f32; 32]);
    for c in out.chunks_mut(32) {
        let k = c.len();
        band.render(&mut l[..k], &mut r[..k], &mut s[..k], 0.0, 1.0);
        for (o, v) in c.iter_mut().zip(&l[..k]) {
            *o = *v;
        }
    }
    out
}
