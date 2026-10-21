//! The band of `jungle_music`: physically modelled (modal) struck instruments, a breath-driven
//! bamboo flute, a plucked bass, a soft pad and grain shakers. Every voice is allocation free.
//!
//! Struck instruments are banks of decaying sinusoids (complex one-pole resonators) rung by an
//! impulse, with a short noise burst for the contact. Their mode tables are measured on CC0
//! recordings (`target/refs/jungle_music/SOURCES.tsv`, see `tests/jungle_music.rs`):
//!
//! * **Marimba** (sgossner, G3, outrigger mallet): partials at 1 : 4.0 : 10.1 (the bar is
//!   tuned so); the fundamental rings 5.4 s at 196 Hz (its tube resonator keeps it going), the
//!   4x partial 0.28 of that and the 10x 0.075.
//! * **Kalimba** (hollandm, a G5 tine; nemaavla G5): the tine's fundamental rings 2 s; an
//!   octave at -20 dB from the box, and the tine's own inharmonic second mode at 6.4-6.8x. The
//!   pluck starts some 18 dB above the ringing tone and falls in 30 ms: here that mode starts
//!   loud and dies in about 0.1 s, with a noise burst for the thumb.
//! * **Log drum** (a temple block, Sadiquecat): hollow wood, a mode at 3.2x 12-15 dB down; the
//!   block is dead in 0.2 s, a slit drum's tongues ring longer (0.4 s here); two tongues give
//!   two pitches.
//! * **Hand drum** (frame drum, cabled_mess): membrane modes at 1 : 1.43 : 1.86 : 2.41 : 2.78,
//!   ringing 1.2-1.8 s open; played muted here (0.7 s).
//! * **Bamboo flute** (PanPiper5, low bamboo flute): nearly pure: 2nd harmonic -9 dB, 3rd -23,
//!   4th -36; a 100-200 ms breathy attack.
//! * **Shaker** (an egg shaker, totalcult): beads in a shell, 10-90 % of the power between 5.4
//!   and 10 kHz, an event of about 100 ms.

use crate::blocks::{hz_coef, OnePole};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};

/// A complex one-pole resonator: one decaying sinusoid. An impulse into it rings a sine that
/// starts at zero (no click).
#[derive(Clone, Copy, Debug, Default)]
pub struct Res {
    re: f32,
    im: f32,
    c: f32,
    s: f32,
}

impl Res {
    pub fn tune(&mut self, hz: f32, t60: f32, sr: f32) {
        if !(hz > 0.0 && hz < 0.45 * sr) {
            self.c = 0.0;
            self.s = 0.0;
            self.re = 0.0;
            self.im = 0.0;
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
    #[inline]
    fn level(&self) -> f32 {
        self.re.abs() + self.im.abs()
    }
    fn clear(&mut self) {
        self.re = 0.0;
        self.im = 0.0;
    }
}

/// A sine oscillator as a rotating phasor (exact pitch, four multiplies a sample).
#[derive(Clone, Copy, Debug)]
struct Phasor {
    re: f32,
    im: f32,
    c: f32,
    s: f32,
}

impl Default for Phasor {
    fn default() -> Self {
        Phasor { re: 1.0, im: 0.0, c: 1.0, s: 0.0 }
    }
}

impl Phasor {
    fn set_hz(&mut self, hz: f32, sr: f32) {
        let w = TAU * hz / sr;
        self.c = w.cos();
        self.s = w.sin();
        // Keep it on the unit circle.
        let m = (self.re * self.re + self.im * self.im).sqrt();
        if m > 0.0 {
            self.re /= m;
            self.im /= m;
        } else {
            self.re = 1.0;
            self.im = 0.0;
        }
    }
    fn reset(&mut self) {
        self.re = 1.0;
        self.im = 0.0;
    }
    fn renorm(&mut self) {
        let m = (self.re * self.re + self.im * self.im).sqrt();
        if m > 0.0 {
            self.re /= m;
            self.im /= m;
        }
    }
    /// (cos, sin) of the phase, then advance.
    #[inline]
    fn tick(&mut self) -> (f32, f32) {
        let (re, im) = (self.re, self.im);
        self.re = self.c * re - self.s * im;
        self.im = self.s * re + self.c * im;
        (re, im)
    }
}

// ---------------------------------------------------------------------------------------------
// Struck (modal) instruments
// ---------------------------------------------------------------------------------------------

pub const MAX_PARTIALS: usize = 5;

/// A struck instrument's modes: frequency ratios, levels (soft and hard strokes), and ring times
/// relative to the fundamental's.
#[derive(Clone, Copy, Debug)]
pub struct ModalSpec {
    pub n: usize,
    pub ratio: [f32; MAX_PARTIALS],
    /// Levels at velocity 0 and 1 (harder strokes ring the upper modes more).
    pub soft: [f32; MAX_PARTIALS],
    pub hard: [f32; MAX_PARTIALS],
    pub t60: [f32; MAX_PARTIALS],
    /// The fundamental's ring time at `ref_hz`, and how it scales with pitch: `(ref_hz / f)^k`.
    pub ref_t60: f32,
    pub ref_hz: f32,
    pub t60_k: f32,
    pub t60_max: f32,
    /// Contact noise: level, band centre (Hz, or times the fundamental if negative), decay (s).
    pub click: f32,
    pub click_hz: f32,
    pub click_s: f32,
}

pub const MARIMBA: ModalSpec = ModalSpec {
    n: 3,
    ratio: [1.0, 3.99, 10.1, 0.0, 0.0],
    soft: [1.0, 0.16, 0.12, 0.0, 0.0],
    hard: [1.0, 0.3, 1.1, 0.0, 0.0],
    t60: [1.0, 0.28, 0.075, 0.0, 0.0],
    ref_t60: 5.4,
    ref_hz: 196.0,
    t60_k: 1.0,
    t60_max: 4.0,
    click: 0.05,
    click_hz: 1800.0,
    click_s: 0.004,
};

pub const KALIMBA: ModalSpec = ModalSpec {
    n: 3,
    ratio: [1.0, 2.0, 6.55, 0.0, 0.0],
    soft: [1.0, 0.07, 0.5, 0.0, 0.0],
    hard: [1.0, 0.1, 1.5, 0.0, 0.0],
    t60: [1.0, 0.4, 0.06, 0.0, 0.0],
    ref_t60: 2.0,
    ref_hz: 784.0,
    t60_k: 0.5,
    t60_max: 2.8,
    click: 0.7,
    click_hz: 2500.0,
    click_s: 0.008,
};

pub const LOG_DRUM: ModalSpec = ModalSpec {
    n: 3,
    ratio: [1.0, 3.2, 1.9, 0.0, 0.0],
    soft: [1.0, 0.12, 0.05, 0.0, 0.0],
    hard: [1.0, 0.22, 0.08, 0.0, 0.0],
    t60: [1.0, 0.85, 0.4, 0.0, 0.0],
    ref_t60: 0.4,
    ref_hz: 400.0,
    t60_k: 0.3,
    t60_max: 0.9,
    click: 0.3,
    click_hz: 2600.0,
    click_s: 0.004,
};

/// Hand drum, open bass stroke (palm in the middle: the fundamental).
pub const HAND_BASS: ModalSpec = ModalSpec {
    n: 5,
    ratio: [1.0, 1.43, 1.86, 2.41, 2.78],
    soft: [1.0, 0.45, 0.12, 0.08, 0.15],
    hard: [1.0, 0.6, 0.2, 0.15, 0.3],
    t60: [1.0, 0.8, 0.7, 0.6, 0.55],
    ref_t60: 0.7,
    ref_hz: 80.0,
    t60_k: 0.0,
    t60_max: 0.9,
    click: 0.08,
    click_hz: 900.0,
    click_s: 0.006,
};

/// Hand drum, tone/slap stroke at the rim: the upper modes and a slap.
pub const HAND_TONE: ModalSpec = ModalSpec {
    n: 5,
    ratio: [1.0, 1.43, 1.86, 2.41, 2.78],
    soft: [0.5, 0.7, 0.4, 0.3, 0.35],
    hard: [0.5, 0.8, 0.6, 0.45, 0.5],
    t60: [1.0, 0.8, 0.6, 0.5, 0.45],
    ref_t60: 0.28,
    ref_hz: 190.0,
    t60_k: 0.0,
    t60_max: 0.4,
    click: 0.35,
    click_hz: 1700.0,
    click_s: 0.012,
};

/// Plucked bass (upright feel): harmonics 1..5, the upper ones dying first.
pub const BASS: ModalSpec = ModalSpec {
    n: 5,
    ratio: [1.0, 2.0, 3.0, 4.0, 5.0],
    soft: [1.0, 0.45, 0.18, 0.08, 0.04],
    hard: [1.0, 0.55, 0.28, 0.14, 0.07],
    t60: [1.0, 0.6, 0.38, 0.26, 0.2],
    ref_t60: 1.8,
    ref_hz: 100.0,
    t60_k: 0.2,
    t60_max: 2.2,
    click: 0.05,
    click_hz: 450.0,
    click_s: 0.008,
};

/// One struck voice.
#[derive(Clone, Copy, Debug, Default)]
pub struct StruckVoice {
    modes: [Res; MAX_PARTIALS],
    n: usize,
    pub live: bool,
    /// Gate (1 while held; released voices fade over `release`).
    gate: f32,
    release: f32,
    /// Samples until the release starts (0 = never).
    hold: u32,
    click: f32,
    click_decay: f32,
    click_bp: Svf,
    pub pan: f32,
    age: u32,
}

impl StruckVoice {
    /// Strike at `hz`: `vel` (0..1) sets loudness and brightness, `amp` scales the level only;
    /// `hold` > 0 damps the voice after that many samples.
    pub fn strike(&mut self, spec: &ModalSpec, hz: f32, vel: f32, amp: f32, hold: u32, sr: f32) {
        let vel = vel.clamp(0.0, 1.0);
        let t0 = spec.ref_t60 * (spec.ref_hz / hz.max(20.0)).powf(spec.t60_k);
        self.n = spec.n;
        for k in 0..spec.n {
            // Only the long ring of low notes is capped, so the upper modes keep their own decay.
            self.modes[k].tune(hz * spec.ratio[k], (t0 * spec.t60[k]).min(spec.t60_max), sr);
            let level = spec.soft[k] + (spec.hard[k] - spec.soft[k]) * vel;
            // Velocity sets loudness on a gentle curve (a mallet's level is not linear).
            self.modes[k].re += level * (0.25 + 0.75 * vel) * amp;
        }
        self.click = spec.click * vel * amp;
        self.click_decay = (-6.91 / (spec.click_s * sr)).exp();
        let chz = if spec.click_hz < 0.0 { -spec.click_hz * hz } else { spec.click_hz };
        self.click_bp.set(FilterMode::BandPass, chz, 0.3, sr);
        self.gate = 1.0;
        self.hold = hold;
        self.release = (-6.91 / (0.07 * sr)).exp();
        self.live = true;
        self.age = 0;
    }

    #[inline]
    pub fn tick(&mut self, noise: f32) -> f32 {
        let mut y = 0.0;
        for m in self.modes[..self.n].iter_mut() {
            y += m.tick(0.0);
        }
        if self.click > 1e-5 {
            y += self.click_bp.tick(noise * self.click);
            self.click *= self.click_decay;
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

    /// Retire the voice once it has died away (call once a block).
    pub fn end_block(&mut self, frames: u32) {
        self.age = self.age.saturating_add(frames);
        let e: f32 = self.modes[..self.n].iter().map(Res::level).sum::<f32>() * self.gate;
        if e < 2e-5 && self.click < 1e-5 {
            self.live = false;
            self.modes.iter_mut().for_each(Res::clear);
        }
    }

    fn loudness(&self) -> f32 {
        self.modes[..self.n].iter().map(Res::level).sum::<f32>() * self.gate
    }
}

/// A pool of struck voices for one instrument.
#[derive(Clone, Copy, Debug)]
pub struct StruckPool<const N: usize> {
    pub voices: [StruckVoice; N],
}

impl<const N: usize> Default for StruckPool<N> {
    fn default() -> Self {
        StruckPool { voices: [StruckVoice::default(); N] }
    }
}

impl<const N: usize> StruckPool<N> {
    /// A free voice, else the quietest.
    pub fn voice(&mut self) -> &mut StruckVoice {
        let mut best = 0;
        let mut quiet = f32::MAX;
        for (k, v) in self.voices.iter().enumerate() {
            if !v.live {
                best = k;
                break;
            }
            let l = v.loudness();
            if l < quiet {
                quiet = l;
                best = k;
            }
        }
        &mut self.voices[best]
    }

    /// Release every voice that is held (a bass player stopping the last note).
    pub fn release_all(&mut self, sr: f32) {
        for v in self.voices.iter_mut().filter(|v| v.live) {
            v.hold = 0;
            if v.gate >= 1.0 {
                v.gate = 0.999;
                v.release = (-6.91 / (0.04 * sr)).exp();
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Bamboo flute
// ---------------------------------------------------------------------------------------------

/// A bamboo flute: a near-sine with weak harmonics, breath noise around it, a chiff of noise and
/// overblown second harmonic at the start, and delayed vibrato. Monophonic and legato: a note
/// arriving while one sounds glides to it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flute {
    osc: Phasor,
    hz: f32,
    target_hz: f32,
    amp: f32,
    peak: f32,
    /// Seconds since the note began (vibrato and chiff).
    t: f32,
    /// Samples the note is held.
    hold: u32,
    on: bool,
    chiff: f32,
    breath_bp: Svf,
    chiff_bp: Svf,
    hiss_lp: OnePole,
    vib: f32,
    pub pan: f32,
    /// Level scale (the layer's mix level).
    pub amp_scale: f32,
    sr: f32,
    attack: f32,
}

impl Flute {
    pub fn note(&mut self, hz: f32, vel: f32, hold: u32, sr: f32) {
        self.sr = sr;
        let legato = self.on && self.amp > 0.05;
        self.target_hz = hz;
        if !legato {
            self.hz = hz * 0.985;
            self.t = 0.0;
            self.osc.reset();
        }
        self.peak = 0.25 + 0.75 * vel.clamp(0.0, 1.0);
        self.hold = hold;
        self.on = true;
        self.chiff = if legato { 0.35 } else { 1.0 } * vel;
        self.attack = 0.08 + 0.08 * (1.0 - vel);
    }

    pub fn active(&self) -> bool {
        self.on || self.amp > 1e-4
    }

    /// Per-block control: pitch glide, vibrato, filters.
    pub fn control(&mut self, frames: usize) {
        if !self.active() {
            return;
        }
        let sr = self.sr;
        let dt = frames as f32 / sr;
        self.t += dt;
        // Glide (a slip of the finger: 40 ms) and the scoop up into a new note.
        self.hz += (self.target_hz - self.hz) * (1.0 - (-dt / 0.03).exp());
        self.vib += TAU * 5.1 * dt;
        if self.vib > TAU {
            self.vib -= TAU;
        }
        let depth = 0.004 * ((self.t - 0.3) / 0.5).clamp(0.0, 1.0);
        self.osc.set_hz(self.hz * (1.0 + depth * self.vib.sin()), sr);
        self.breath_bp.set(FilterMode::BandPass, self.hz * 2.0, 0.5, sr);
        self.chiff_bp.set(FilterMode::BandPass, (self.hz * 4.0).min(6000.0), 0.4, sr);
    }

    #[inline]
    pub fn tick(&mut self, noise: f32) -> f32 {
        if !self.active() {
            return 0.0;
        }
        if self.on {
            self.amp += (self.peak - self.amp) * (1.0 / (self.attack * self.sr)).min(1.0) * 1.3;
            if self.hold > 0 {
                self.hold -= 1;
            } else {
                self.on = false;
            }
        } else {
            self.amp *= 1.0 - 1.0 / (0.09 * self.sr);
            if self.amp < 1e-4 {
                self.amp = 0.0;
            }
        }
        let (c, s) = self.osc.tick();
        // Harmonics from the phasor: sin 2x = 2 s c, sin 3x = s (3 - 4 s^2), sin 4x.
        let s2 = 2.0 * s * c;
        let s3 = s * (3.0 - 4.0 * s * s);
        let s4 = 2.0 * s2 * (c * c - s * s);
        let over = 1.0 + 1.8 * self.chiff;
        let tone = s + 0.35 * over * s2 + 0.07 * s3 + 0.016 * s4;
        // Breath: around the second harmonic, and a soft hiss that falls off above ~500 Hz (the
        // recording has nothing much above 3 kHz).
        let breath = self.breath_bp.tick(noise) * 0.16 + self.hiss_lp.lp(noise, 0.06) * 0.03;
        let chiff = self.chiff_bp.tick(noise) * self.chiff * 0.6;
        self.chiff *= 1.0 - 1.0 / (0.025 * self.sr);
        ((tone + breath) * self.amp + chiff * self.amp.max(0.3 * self.peak)) * self.amp_scale
    }
}

// ---------------------------------------------------------------------------------------------
// Pad and drone
// ---------------------------------------------------------------------------------------------

/// One pad note: two detuned soft oscillators (fundamental, a little 2nd and 3rd), one to each
/// side, slow attack and release.
#[derive(Clone, Copy, Debug, Default)]
pub struct PadVoice {
    a: Phasor,
    b: Phasor,
    amp: f32,
    target: f32,
    pub midi: u8,
    pub on: bool,
    lp: [OnePole; 2],
}

impl PadVoice {
    pub fn start(&mut self, midi: u8, hz: f32, sr: f32) {
        if self.amp < 1e-4 {
            self.a.reset();
            self.b = Phasor { re: 0.0, im: 1.0, ..Phasor::default() };
        }
        self.midi = midi;
        self.on = true;
        self.target = 1.0;
        self.a.set_hz(hz * 1.0029, sr);
        self.b.set_hz(hz * 0.9971, sr);
    }
    pub fn stop(&mut self) {
        self.on = false;
        self.target = 0.0;
    }
    pub fn active(&self) -> bool {
        self.on || self.amp > 1e-5
    }
    pub fn control(&mut self) {
        self.a.renorm();
        self.b.renorm();
    }
    /// (left, right) before panning: oscillator a leans left, b right.
    #[inline]
    pub fn tick(&mut self, att: f32, rel: f32, lp: f32) -> (f32, f32) {
        let k = if self.target > self.amp { att } else { rel };
        self.amp += (self.target - self.amp) * k;
        let (ca, sa) = self.a.tick();
        let (cb, sb) = self.b.tick();
        let wa = sa + 0.3 * 2.0 * sa * ca + 0.12 * sa * (3.0 - 4.0 * sa * sa);
        let wb = sb + 0.3 * 2.0 * sb * cb + 0.12 * sb * (3.0 - 4.0 * sb * sb);
        (self.lp[0].lp(wa, lp) * self.amp, self.lp[1].lp(wb, lp) * self.amp)
    }
}

/// A low drone for danger: the tonic and its fifth, slowly beating, with a breath of noise.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drone {
    a: Phasor,
    b: Phasor,
    c: Phasor,
    pub level: f32,
    pub target: f32,
    pub hz: f32,
    noise_lp: OnePole,
}

impl Drone {
    pub fn control(&mut self, sr: f32) {
        if self.hz <= 0.0 {
            return;
        }
        self.a.set_hz(self.hz, sr);
        self.b.set_hz(self.hz * 1.4983 * 1.0015, sr);
        self.c.set_hz(self.hz * 2.003, sr);
    }
    #[inline]
    pub fn tick(&mut self, noise: f32, k: f32) -> f32 {
        self.level += (self.target - self.level) * k;
        if self.level < 1e-5 && self.target == 0.0 {
            return 0.0;
        }
        let (_, a) = self.a.tick();
        let (_, b) = self.b.tick();
        let (_, c) = self.c.tick();
        (a + 0.5 * b + 0.2 * c + self.noise_lp.lp(noise, 0.01) * 2.0) * self.level
    }
}

// ---------------------------------------------------------------------------------------------
// Shaker and cabasa
// ---------------------------------------------------------------------------------------------

/// Bead grains in a shell: noise gated by random bead hits under an attack-decay envelope,
/// band-passed to the shell's colour.
#[derive(Clone, Copy, Debug, Default)]
pub struct GrainVoice {
    env: f32,
    /// Samples of attack left, and the per-sample rise.
    attack_left: u32,
    rise: f32,
    peak: f32,
    decay: f32,
    grain: f32,
    density: f32,
    bp: Svf,
    hp: OnePole,
    hp_coef: f32,
    pub pan: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct GrainSpec {
    pub attack_s: f32,
    pub decay_s: f32,
    pub hz: f32,
    pub res: f32,
    pub density: f32,
    pub hp_hz: f32,
}

/// Egg shaker: a 100 ms swish, 5-10 kHz.
pub const SHAKER: GrainSpec = GrainSpec { attack_s: 0.025, decay_s: 0.1, hz: 7200.0, res: 0.15, density: 0.35, hp_hz: 4500.0 };
/// Cabasa: steel beads scraped on a ridged cylinder: brighter, denser, shorter.
pub const CABASA: GrainSpec = GrainSpec { attack_s: 0.008, decay_s: 0.045, hz: 9500.0, res: 0.4, density: 0.6, hp_hz: 6000.0 };

impl GrainVoice {
    pub fn hit(&mut self, spec: &GrainSpec, vel: f32, sr: f32) {
        self.attack_left = (spec.attack_s * sr) as u32;
        self.peak = vel;
        self.rise = vel / self.attack_left.max(1) as f32;
        self.decay = (-6.91 / (spec.decay_s * sr)).exp();
        self.density = spec.density;
        self.bp.set(FilterMode::BandPass, spec.hz, spec.res, sr);
        self.hp_coef = hz_coef(spec.hp_hz, sr);
    }
    pub fn active(&self) -> bool {
        self.attack_left > 0 || self.env > 1e-4
    }
    #[inline]
    pub fn tick(&mut self, rng: &mut Rng) -> f32 {
        if self.attack_left > 0 {
            self.attack_left -= 1;
            self.env = (self.env + self.rise).min(self.peak.max(self.env));
        } else {
            self.env *= self.decay;
        }
        // Bead hits: denser while the envelope is high, each a 0.3 ms tick of noise.
        let r = rng.next_f32();
        if r < self.density * 0.5 {
            self.grain = 0.4 + r / (self.density * 0.5) * 0.6;
        } else {
            self.grain *= 0.9;
        }
        let n = rng.next_bipolar() * self.grain * self.env;
        let y = self.bp.tick(n);
        self.hp.hp(y, self.hp_coef)
    }
}

/// Render one note of an instrument alone (dry, mono) for analysis and A/B listening.
pub fn render_note(inst: super::composer::Inst, midi: f32, vel: f32, secs: f32, sr: f32) -> Vec<f32> {
    use super::composer::Inst;
    let n = (secs * sr) as usize;
    let hz = 440.0 * ((midi - 69.0) / 12.0).exp2();
    let mut out = vec![0.0; n];
    let mut rng = Rng::new(0x5EED);
    match inst {
        Inst::Flute => {
            let mut f = Flute { amp_scale: 1.0, ..Flute::default() };
            f.note(hz, vel, (secs * 0.7 * sr) as u32, sr);
            for c in out.chunks_mut(32) {
                f.control(c.len());
                for s in c.iter_mut() {
                    *s = f.tick(rng.next_bipolar()) * 0.5;
                }
            }
        }
        Inst::Shaker | Inst::Cabasa => {
            let mut g = GrainVoice::default();
            g.hit(if inst == Inst::Shaker { &SHAKER } else { &CABASA }, vel, sr);
            for s in out.iter_mut() {
                *s = g.tick(&mut rng) * 3.0;
            }
        }
        Inst::Pad | Inst::Drone => {
            let mut p = PadVoice::default();
            p.start(midi as u8, hz, sr);
            let (att, rel) = (1.0 / (0.5 * sr), 1.0 / (1.0 * sr));
            for (i, s) in out.iter_mut().enumerate() {
                if i == n / 2 {
                    p.stop();
                }
                let (l, r) = p.tick(att, rel, 0.3);
                *s = 0.3 * (l + r);
            }
        }
        _ => {
            let spec = spec_of(inst);
            let mut v = StruckVoice::default();
            let hold = if inst == Inst::Bass { (secs * 0.6 * sr) as u32 } else { 0 };
            v.strike(&spec, hz, vel, 1.0, hold, sr);
            for s in out.iter_mut() {
                *s = v.tick(rng.next_bipolar()) * 0.4;
            }
        }
    }
    out
}

pub fn spec_of(inst: super::composer::Inst) -> ModalSpec {
    use super::composer::Inst;
    match inst {
        Inst::Kalimba => KALIMBA,
        Inst::LogLow | Inst::LogHigh => LOG_DRUM,
        Inst::HandBass => HAND_BASS,
        Inst::HandTone => HAND_TONE,
        Inst::Bass => BASS,
        _ => MARIMBA,
    }
}
