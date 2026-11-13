//! The room reverb: image-source early reflections into an 8-line feedback delay network whose
//! decay per octave band is the room's reverberation time.
//!
//! * **Early reflections** come from [`early_reflections`]: first- and second-order images of a
//!   shoebox room, each with its delay, level and side, coloured by the walls.
//! * **The tail** is a feedback delay network (Jot): eight delay lines, an orthogonal Hadamard
//!   mix, and in each line a three-band gain (`g = 10^(-3 d / T60)` for a line `d` seconds long)
//!   so every band decays at the room's RT60 for that band. A chain of allpass diffusers in front
//!   makes the onset dense. Line lengths follow the room's mean free path.
//! * **Level** is physical: the reverberant energy relative to the direct sound is
//!   `(distance / critical distance)^2` (diffuse field theory), capped at [`MAX_WET_RATIO`].
//! * **Changing rooms** never clicks. A change that keeps the line lengths (material,
//!   openness, furnishing, distance, a small size change) morphs the gains in place; a new
//!   geometry starts a second network that takes the input while the first one rings out and
//!   fades over the transition time (the tail you leave behind is the old room's).
//!
//! All memory is allocated in [`Room::new`]; [`Room::process`] never allocates, locks or blocks.

#![allow(clippy::needless_range_loop)] // eight lines of DSP state, indexed in step

use super::room::{early_reflections, RoomAcoustics, RoomSettings, MAX_TAPS};
use crate::blocks::hz_coef;

/// Delay lines in the network.
pub const LINES: usize = 8;
const DIFFUSERS: usize = 4;
/// Longest line, seconds (sizes the buffers).
const MAX_LINE_SECS: f32 = 0.12;
const MAX_DIFFUSER_SECS: f32 = 0.03;
/// Longest early reflection, seconds.
const MAX_ER_SECS: f32 = 0.45;
/// Loudest the room's sound (reflections and tail together) gets relative to the direct sound,
/// as an amplitude ratio: 1.5 is +3.5 dB, so a sound gets at most about 5 dB louder in a room.
/// Diffuse field theory gives more far from the source in a small hard room (+12 dB at 2 m in a
/// furnished bedroom), but a mix that jumps that much is rarely what a game wants; the balance
/// between reflections and tail stays physical, and `room_send` above 1 raises the whole room.
pub const MAX_WET_RATIO: f32 = 1.5;

/// Energies (relative to the direct sound) of the tail and the factor on the early reflections,
/// for a reverberant ratio `ratio` and early reflections carrying `er_energy`: the tail is what
/// diffuse theory leaves after the reflections (at least a quarter of it), and both scale down
/// together when they would exceed [`MAX_WET_RATIO`].
pub fn wet_energies(ratio: f32, er_energy: f32) -> (f32, f32) {
    let total = ratio * ratio;
    let tail = (total - er_energy).max(0.25 * total);
    let max = MAX_WET_RATIO * MAX_WET_RATIO;
    let k = if tail + er_energy > max { max / (tail + er_energy) } else { 1.0 };
    (tail * k, k)
}
/// Control block: gains and taps move once per this many samples.
const CTRL: usize = 32;
/// Crossovers of the three-band decay filter (Hz).
const XOVER_LO: f32 = 300.0;
const XOVER_HI: f32 = 2500.0;
/// Line-length modulation: depth (seconds) and a rate per line (Hz). It keeps the network's
/// modes from ringing as fixed pitches (a static FDN has far fewer modes than a real room).
const MOD_SECS: f32 = 0.0006;
const MOD_HZ: [f32; LINES] = [0.31, 0.47, 0.23, 0.59, 0.37, 0.71, 0.27, 0.53];
/// Line lengths relative to the mean; mutually prime after rounding to primes.
const SPREAD: [f32; LINES] = [0.60, 0.68, 0.77, 0.86, 0.96, 1.07, 1.19, 1.33];
const DIFFUSER_SPREAD: [f32; DIFFUSERS] = [0.13, 0.19, 0.27, 0.37];
/// Input gains (times 1/sqrt(8)) and output taps: left hears the even lines, right the odd ones,
/// all in phase. (Sign patterns that sum to zero cancel the bass, where every line carries
/// nearly the same signal.)
const IN_SIGNS: [f32; LINES] = [1.0; LINES];
const OUT_L: [f32; LINES] = [1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0];
const OUT_R: [f32; LINES] = [0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0];
/// Output scale: four lines per channel, 1/sqrt(4).
const OUT_SCALE: f32 = 0.5;
/// The Hadamard mix's normalisation, 1/sqrt(LINES).
const MIX_SCALE: f32 = 0.353_553_4;

/// Reverberant-to-direct amplitude ratio for a source `distance` metres away (at least 1 m):
/// `distance / critical distance`, from diffuse field theory. The rendered room is capped at
/// [`MAX_WET_RATIO`] (see [`wet_energies`]).
pub fn wet_ratio(acoustics: &RoomAcoustics, distance: f32) -> f32 {
    let r = if distance.is_finite() { distance.max(1.0) } else { 2.0 };
    r / acoustics.critical_distance.max(0.05)
}

fn is_prime(n: usize) -> bool {
    if n < 4 {
        return n >= 2;
    }
    if n.is_multiple_of(2) {
        return false;
    }
    let mut d = 3;
    while d * d <= n {
        if n.is_multiple_of(d) {
            return false;
        }
        d += 2;
    }
    true
}

fn next_prime(mut n: usize) -> usize {
    while !is_prime(n) {
        n += 1;
    }
    n
}

/// Line lengths in samples for a room (geometry only).
fn line_lengths(acoustics: &RoomAcoustics, sr: f32, max_line: usize) -> [usize; LINES] {
    let mean = (acoustics.mean_free_path / super::SPEED_OF_SOUND).clamp(0.025, 0.06);
    let mut out = [0usize; LINES];
    let mut prev = 0;
    for (i, k) in SPREAD.iter().enumerate() {
        let n = next_prime(((mean * k * sr) as usize).max(prev + 1).max(31)).min(max_line - (MOD_SECS * sr) as usize - 4);
        out[i] = n;
        prev = n;
    }
    out
}

fn diffuser_lengths(lines: &[usize; LINES], max_diff: usize) -> [usize; DIFFUSERS] {
    let mean = lines.iter().sum::<usize>() as f32 / LINES as f32;
    let mut out = [0usize; DIFFUSERS];
    for (i, k) in DIFFUSER_SPREAD.iter().enumerate() {
        out[i] = next_prime(((mean * k) as usize).max(13)).min(max_diff);
    }
    out
}

/// Per-line decay gains (low, mid, high-over-mid) for the given RT60s.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Decay {
    lo: [f32; LINES],
    mid: [f32; LINES],
    hi_ratio: [f32; LINES],
}

fn decay_gains(rt: &[f32; 6], len: &[usize; LINES], sr: f32) -> Decay {
    let t_lo = 0.5 * (rt[0] + rt[1]);
    let t_mid = 0.5 * (rt[2] + rt[3]);
    let t_hi = (0.35 * rt[4] + 0.65 * rt[5]).min(t_mid);
    let mut d = Decay::default();
    for i in 0..LINES {
        let secs = len[i] as f32 / sr;
        let g = |t: f32| 10f32.powf(-3.0 * secs / t.max(0.03)).min(0.9999);
        d.lo[i] = g(t_lo);
        d.mid[i] = g(t_mid);
        d.hi_ratio[i] = (g(t_hi) / d.mid[i]).min(1.0);
    }
    d
}

/// One feedback delay network with its diffusers. Two of them let a room change geometry
/// without a click.
struct Fdn {
    buf: Vec<f32>,
    max_line: usize,
    len: [usize; LINES],
    /// Write position, shared by all lines (each line reads `delay` samples behind it).
    wpos: usize,
    /// Current (modulated, fractional) delay of each line and its per-sample step.
    delay: [f32; LINES],
    dstep: [f32; LINES],
    /// Slow modulation of each line's length: phase, rate (radians per control block), depth.
    mphase: [f32; LINES],
    mrate: [f32; LINES],
    mdepth: f32,
    s1: [f32; LINES],
    s2: [f32; LINES],
    decay: Decay,
    decay_target: Decay,
    diff: Vec<f32>,
    max_diff: usize,
    dlen: [usize; DIFFUSERS],
    dpos: [usize; DIFFUSERS],
    diff_gain: f32,
    /// Output normalisation (tail energy per unit input energy = 1), current and target.
    norm: f32,
    norm_target: f32,
    /// Input weight (0..1) ramps over ~10 ms when the network starts or stops taking input.
    in_w: f32,
    in_target: f32,
    /// Output weight ramps down over the transition when the network is being left.
    out_w: f32,
    out_step: f32,
    /// Samples since the network last had input; it is skipped once its tail has died.
    quiet: usize,
    ring_samples: usize,
    used: bool,
}

impl Fdn {
    fn new(sr: f32) -> Fdn {
        let max_line = ((MAX_LINE_SECS * sr) as usize).max(64);
        let max_diff = ((MAX_DIFFUSER_SECS * sr) as usize).max(32);
        Fdn {
            buf: vec![0.0; max_line * LINES],
            max_line,
            len: [max_line / 2; LINES],
            wpos: 0,
            delay: [0.0; LINES],
            dstep: [0.0; LINES],
            mphase: core::array::from_fn(|i| i as f32 * 2.4),
            mrate: core::array::from_fn(|i| core::f32::consts::TAU * MOD_HZ[i] * CTRL as f32 / sr),
            mdepth: 0.0,
            s1: [0.0; LINES],
            s2: [0.0; LINES],
            decay: Decay::default(),
            decay_target: Decay::default(),
            diff: vec![0.0; max_diff * DIFFUSERS],
            max_diff,
            dlen: [max_diff; DIFFUSERS],
            dpos: [0; DIFFUSERS],
            diff_gain: 0.6,
            norm: 0.0,
            norm_target: 0.0,
            in_w: 0.0,
            in_target: 0.0,
            out_w: 0.0,
            out_step: 0.0,
            quiet: usize::MAX / 2,
            ring_samples: 0,
            used: false,
        }
    }

    fn clear(&mut self) {
        self.buf.iter_mut().for_each(|x| *x = 0.0);
        self.diff.iter_mut().for_each(|x| *x = 0.0);
        self.s1 = [0.0; LINES];
        self.s2 = [0.0; LINES];
        self.wpos = 0;
        self.dpos = [0; DIFFUSERS];
    }

    /// Start fresh with new line lengths and gains (the network is cleared).
    fn start(&mut self, len: [usize; LINES], cfg: &Config) {
        self.clear();
        self.len = len;
        // Modulation: about half a millisecond, less on very short lines.
        let shortest = len.iter().copied().min().unwrap_or(1) as f32;
        self.mdepth = (MOD_SECS * cfg.sr).min(0.06 * shortest);
        for i in 0..LINES {
            self.delay[i] = len[i] as f32 + self.mdepth * self.mphase[i].sin();
            self.dstep[i] = 0.0;
        }
        self.dlen = diffuser_lengths(&len, self.max_diff);
        self.retarget(cfg, true);
        self.in_w = 0.0;
        self.in_target = 1.0;
        self.out_w = 1.0;
        self.out_step = 0.0;
        self.quiet = 0;
        self.used = true;
    }

    fn retarget(&mut self, cfg: &Config, snap: bool) {
        self.decay_target = decay_gains(&cfg.acoustics.rt60, &self.len, cfg.sr);
        let total: usize = self.len.iter().sum();
        let t_mid = cfg.acoustics.rt60_mid();
        // A diffuse tail of total stored length L samples decaying at T60 puts out
        // sr T60 / (13.8 L) of energy per unit of input energy: normalise that to 1.
        self.norm_target = (13.8 * total as f32 / (cfg.sr * t_mid)).sqrt();
        self.diff_gain = cfg.diffusion;
        self.ring_samples = (cfg.acoustics.rt60.iter().fold(0.0f32, |a, &b| a.max(b)) * 1.2 * cfg.sr) as usize + self.max_line;
        if snap {
            self.decay = self.decay_target;
            self.norm = self.norm_target;
        }
    }

    fn fade_out(&mut self, secs: f32, sr: f32) {
        self.in_target = 0.0;
        self.out_step = 1.0 / (secs.max(0.02) * sr);
    }

    fn is_audible(&self) -> bool {
        self.used && self.out_w > 0.0 && self.quiet < self.ring_samples
    }

    /// Move gains toward their targets (once per control block).
    fn control(&mut self, k: f32) {
        let d = &mut self.decay;
        let t = &self.decay_target;
        for i in 0..LINES {
            d.lo[i] += (t.lo[i] - d.lo[i]) * k;
            d.mid[i] += (t.mid[i] - d.mid[i]) * k;
            d.hi_ratio[i] += (t.hi_ratio[i] - d.hi_ratio[i]) * k;
        }
        self.norm += (self.norm_target - self.norm) * k;
        for i in 0..LINES {
            self.mphase[i] += self.mrate[i];
            if self.mphase[i] > core::f32::consts::TAU {
                self.mphase[i] -= core::f32::consts::TAU;
            }
            let target = self.len[i] as f32 + self.mdepth * self.mphase[i].sin();
            self.dstep[i] = (target - self.delay[i]) / CTRL as f32;
        }
    }

    #[inline]
    fn tick(&mut self, x: f32, a1: f32, a2: f32, in_step: f32) -> (f32, f32) {
        // Input ramp.
        if self.in_w != self.in_target {
            self.in_w = if self.in_target > self.in_w { (self.in_w + in_step).min(self.in_target) } else { (self.in_w - in_step).max(self.in_target) };
        }
        let mut v = x * self.in_w;
        // Diffusers.
        for k in 0..DIFFUSERS {
            let idx = k * self.max_diff + self.dpos[k];
            let d = self.diff[idx];
            let y = d - self.diff_gain * v;
            self.diff[idx] = v + self.diff_gain * y;
            v = y;
            self.dpos[k] += 1;
            if self.dpos[k] >= self.dlen[k] {
                self.dpos[k] = 0;
            }
        }
        // Read, filter.
        let mut y = [0.0f32; LINES];
        let (mut l, mut r) = (0.0, 0.0);
        let ml = self.max_line;
        for i in 0..LINES {
            // Fractional read `delay` samples behind the write position (linear interpolation).
            let d = self.delay[i];
            self.delay[i] += self.dstep[i];
            let di = d as usize;
            let f = d - di as f32;
            let base = i * ml;
            let r0 = (self.wpos + ml - di) % ml;
            let r1 = if r0 == 0 { ml - 1 } else { r0 - 1 };
            let x = self.buf[base + r0] + f * (self.buf[base + r1] - self.buf[base + r0]);
            let (glo, gmid, rh) = (self.decay.lo[i], self.decay.mid[i], self.decay.hi_ratio[i]);
            self.s1[i] += a1 * (x - self.s1[i]);
            let a = gmid * x + (glo - gmid) * self.s1[i];
            self.s2[i] += a2 * (a - self.s2[i]);
            let o = a + (rh - 1.0) * (a - self.s2[i]);
            y[i] = o;
            l += OUT_L[i] * o;
            r += OUT_R[i] * o;
        }
        // Hadamard mix (fast Walsh-Hadamard transform).
        let mut h = 1;
        while h < LINES {
            let mut i = 0;
            while i < LINES {
                for j in i..i + h {
                    let (a, b) = (y[j], y[j + h]);
                    y[j] = a + b;
                    y[j + h] = a - b;
                }
                i += 2 * h;
            }
            h *= 2;
        }
        for i in 0..LINES {
            self.buf[i * ml + self.wpos] = (y[i] + IN_SIGNS[i] * v) * MIX_SCALE;
        }
        self.wpos += 1;
        if self.wpos >= ml {
            self.wpos = 0;
        }
        let g = self.norm * self.out_w * OUT_SCALE;
        if self.out_step > 0.0 {
            self.out_w = (self.out_w - self.out_step).max(0.0);
        }
        (l * g, r * g)
    }

    fn flush_denormals(&mut self) {
        for i in 0..LINES {
            if self.s1[i].abs() < 1e-20 {
                self.s1[i] = 0.0;
            }
            if self.s2[i].abs() < 1e-20 {
                self.s2[i] = 0.0;
            }
        }
    }
}

/// What a [`RoomSettings`] and a distance turn into.
#[derive(Clone, Copy, Debug)]
struct Config {
    sr: f32,
    acoustics: RoomAcoustics,
    diffusion: f32,
}

#[derive(Clone, Copy, Default, Debug)]
struct Tap {
    delay: f32,
    target_delay: f32,
    gl: f32,
    gr: f32,
    tgl: f32,
    tgr: f32,
    /// Waiting for the gain to fade before jumping to a far-away delay.
    jumping: bool,
}

/// A room reverb for one source or one bus: early reflections and a tail. Feed it the dry
/// signal; it returns only the room's sound, at the physical level for the source distance.
pub struct Room {
    sr: f32,
    fdn: [Fdn; 2],
    /// Index of the network taking input.
    cur: usize,
    pending: Option<RoomSettings>,
    settings: RoomSettings,
    distance: f32,
    send: f32,
    transition: f32,
    cfg: Config,
    er: Vec<f32>,
    er_pos: usize,
    taps: [Tap; MAX_TAPS],
    tail_delay: f32,
    tail_delay_target: f32,
    er_tone: [f32; 2],
    er_tone_ratio: f32,
    er_tone_ratio_target: f32,
    /// Wet amplitudes of the early reflections and the tail, current and target.
    er_gain: f32,
    er_gain_target: f32,
    tail_gain: f32,
    tail_gain_target: f32,
    a1: f32,
    a2: f32,
    a_er: f32,
    ctrl_k: f32,
    tap_k: f32,
    in_step: f32,
    ctrl_phase: usize,
    configured: bool,
}

impl Room {
    /// Allocates about 0.4 MB at 48 kHz (two networks and the early-reflection line).
    pub fn new(sample_rate: f32) -> Room {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 { sample_rate } else { 48000.0 };
        let settings = RoomSettings::default();
        let cfg = Config { sr, acoustics: settings.acoustics(), diffusion: 0.6 };
        let dt = CTRL as f32 / sr;
        let mut room = Room {
            sr,
            fdn: [Fdn::new(sr), Fdn::new(sr)],
            cur: 0,
            pending: None,
            settings,
            distance: 3.0,
            send: 1.0,
            transition: 0.6,
            cfg,
            er: vec![0.0; ((MAX_ER_SECS * sr) as usize).max(64)],
            er_pos: 0,
            taps: [Tap::default(); MAX_TAPS],
            tail_delay: 0.0,
            tail_delay_target: 0.0,
            er_tone: [0.0; 2],
            er_tone_ratio: 1.0,
            er_tone_ratio_target: 1.0,
            er_gain: 0.0,
            er_gain_target: 0.0,
            tail_gain: 0.0,
            tail_gain_target: 0.0,
            a1: hz_coef(XOVER_LO, sr),
            a2: hz_coef(XOVER_HI, sr),
            a_er: hz_coef(XOVER_HI, sr),
            ctrl_k: 1.0 - (-dt / 0.08).exp(),
            tap_k: 1.0 - (-dt / 0.05).exp(),
            in_step: 1.0 / (0.01 * sr),
            ctrl_phase: 0,
            configured: false,
        };
        room.apply(&settings, true);
        room
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    /// The room now (the one being moved to, during a transition).
    pub fn settings(&self) -> RoomSettings {
        self.pending.unwrap_or(self.settings)
    }

    pub fn acoustics(&self) -> RoomAcoustics {
        self.settings().acoustics()
    }

    /// Seconds a change of room geometry takes to cross-fade (default 0.6).
    pub fn set_transition(&mut self, secs: f32) {
        self.transition = if secs.is_finite() { secs.clamp(0.02, 10.0) } else { 0.6 };
    }

    /// Distance from the source to the listener in metres: sets the early reflections and the
    /// direct-to-reverberant balance. Default 3 m.
    pub fn set_distance(&mut self, metres: f32) {
        let m = if metres.is_finite() { metres.clamp(0.25, 1000.0) } else { 3.0 };
        if (m - self.distance).abs() > 1e-3 {
            self.distance = m;
            let s = self.settings;
            self.retarget_level(&s);
        }
    }

    /// Multiplier on the room's level (0 dry, 1 physical). Default 1.
    pub fn set_send(&mut self, send: f32) {
        let s = if send.is_finite() { send.clamp(0.0, 4.0) } else { 0.0 };
        if s != self.send {
            self.send = s;
            let st = self.settings;
            self.retarget_level(&st);
        }
    }

    /// Move to a room. Click-free: see the module documentation.
    pub fn set_room(&mut self, settings: &RoomSettings) {
        let s = settings.sanitized();
        if s == self.settings() {
            return;
        }
        self.apply(&s, false);
    }

    /// Jump to a room at once (no transition), clearing the tail. For spawning a source inside a
    /// room.
    pub fn snap_to(&mut self, settings: &RoomSettings) {
        self.pending = None;
        self.configured = false;
        self.apply(&settings.sanitized(), true);
    }

    /// Clear all sound in the room.
    pub fn reset(&mut self) {
        for f in &mut self.fdn {
            f.clear();
            f.quiet = usize::MAX / 2;
        }
        self.er.iter_mut().for_each(|x| *x = 0.0);
        self.er_tone = [0.0; 2];
    }

    /// True while nothing is ringing (the room costs nothing then).
    pub fn is_silent(&self) -> bool {
        !self.fdn.iter().any(|f| f.is_audible()) && self.er_idle()
    }

    /// True when the send is 0 and the room's output has faded to nothing (or it is silent).
    pub fn is_muted(&self) -> bool {
        self.is_silent() || (self.send == 0.0 && self.er_gain < 1e-4 && self.tail_gain < 1e-4)
    }

    fn er_idle(&self) -> bool {
        self.fdn[self.cur].quiet > self.er.len()
    }

    fn retarget_level(&mut self, s: &RoomSettings) {
        let a = s.acoustics();
        let ratio = wet_ratio(&a, self.distance);
        let (taps, n) = early_reflections(s, self.distance);
        let er_energy: f32 = taps[..n].iter().map(|t| t.gain * t.gain).sum();
        let (tail, k) = wet_energies(ratio, er_energy);
        self.tail_gain_target = tail.sqrt() * self.send;
        self.er_gain_target = k.sqrt() * self.send;
        let max = (self.er.len() - 2) as f32;
        for (i, t) in self.taps.iter_mut().enumerate() {
            let (d, gl, gr) = if i < n {
                let r = &taps[i];
                let th = (r.pan + 1.0) * core::f32::consts::FRAC_PI_4;
                ((r.delay * self.sr).clamp(1.0, max), r.gain * th.cos(), r.gain * th.sin())
            } else {
                (t.target_delay.max(1.0), 0.0, 0.0)
            };
            if !self.configured {
                t.delay = d;
                t.gl = gl;
                t.gr = gr;
                t.jumping = false;
            } else if (d - t.delay).abs() > 0.002 * self.sr && (t.gl.abs() + t.gr.abs()) > 1e-6 {
                t.jumping = true;
            }
            t.target_delay = d;
            t.tgl = gl;
            t.tgr = gr;
        }
        // The tail starts with the first reflection.
        self.tail_delay_target = if n > 0 { (taps[0].delay * self.sr).clamp(1.0, max) } else { 1.0 };
        // Reflections lose highs to absorbing walls: about 1.5 bounces' worth.
        let al = s.material.absorption();
        let ratio_hi = ((1.0 - al[5]) / (1.0 - 0.5 * (al[2] + al[3]))).clamp(0.05, 1.0);
        self.er_tone_ratio_target = ratio_hi.powf(0.75);
        if !self.configured {
            self.tail_delay = self.tail_delay_target;
            self.er_gain = self.er_gain_target;
            self.tail_gain = self.tail_gain_target;
            self.er_tone_ratio = self.er_tone_ratio_target;
        }
    }

    fn apply(&mut self, s: &RoomSettings, snap: bool) {
        let acoustics = s.acoustics();
        let diffusion = 0.6 + 0.15 * s.material.scattering();
        let cfg = Config { sr: self.sr, acoustics, diffusion };
        let max_line = self.fdn[0].max_line;
        let lens = line_lengths(&acoustics, self.sr, max_line);
        let same_geometry = self.configured && self.fdn[self.cur].len.iter().zip(&lens).all(|(a, b)| (*a as f32 - *b as f32).abs() <= 0.03 * *b as f32);
        if snap || !self.configured {
            self.cur = 0;
            self.fdn[0].start(lens, &cfg);
            self.fdn[0].in_w = 1.0;
            self.fdn[1].used = false;
            self.fdn[1].out_w = 0.0;
            self.settings = *s;
            self.cfg = cfg;
            self.pending = None;
            self.configured = false;
            self.retarget_level(s);
            self.configured = true;
            return;
        }
        let other = 1 - self.cur;
        let transitioning = self.fdn[other].is_audible() && self.fdn[other].out_step > 0.0;
        if same_geometry {
            // Morph in place.
            self.fdn[self.cur].retarget(&cfg, false);
            self.settings = *s;
            self.cfg = cfg;
            self.pending = None;
            self.retarget_level(s);
        } else if transitioning {
            // One transition at a time; this one starts when the old tail has faded.
            self.pending = Some(*s);
        } else {
            let tr = self.transition;
            let sr = self.sr;
            self.fdn[self.cur].fade_out(tr, sr);
            self.cur = other;
            self.fdn[other].start(lens, &cfg);
            self.settings = *s;
            self.cfg = cfg;
            self.pending = None;
            self.retarget_level(s);
        }
    }

    fn control(&mut self) {
        let k = self.ctrl_k;
        for f in &mut self.fdn {
            if f.used {
                f.control(k);
                f.flush_denormals();
            }
        }
        self.er_gain += (self.er_gain_target - self.er_gain) * k;
        self.tail_gain += (self.tail_gain_target - self.tail_gain) * k;
        self.er_tone_ratio += (self.er_tone_ratio_target - self.er_tone_ratio) * k;
        let tk = self.tap_k;
        for t in &mut self.taps {
            if t.jumping {
                t.gl -= t.gl * tk * 2.0;
                t.gr -= t.gr * tk * 2.0;
                if t.gl.abs() + t.gr.abs() < 1e-4 {
                    t.delay = t.target_delay;
                    t.jumping = false;
                }
            } else {
                t.delay += (t.target_delay - t.delay) * tk;
                t.gl += (t.tgl - t.gl) * tk;
                t.gr += (t.tgr - t.gr) * tk;
            }
        }
        let jump = (self.tail_delay_target - self.tail_delay).abs() > 0.002 * self.sr;
        self.tail_delay = if jump { self.tail_delay_target } else { self.tail_delay + (self.tail_delay_target - self.tail_delay) * tk };
        // A finished transition lets a pending one start.
        let other = 1 - self.cur;
        if self.fdn[other].used && self.fdn[other].out_w <= 0.0 {
            self.fdn[other].used = false;
            if let Some(p) = self.pending.take() {
                self.apply(&p, false);
            }
        }
    }

    #[inline]
    fn read_er(&self, delay: f32) -> f32 {
        let len = self.er.len();
        let i = delay as usize;
        let f = delay - i as f32;
        let a = self.er[(self.er_pos + len - i) % len];
        let b = self.er[(self.er_pos + len - i - 1) % len];
        a + (b - a) * f
    }

    /// Add the room's sound for the stereo input `in_l`/`in_r` to `out_l`/`out_r`. All four
    /// slices must have the same length. Never allocates, locks or blocks.
    pub fn process(&mut self, in_l: &[f32], in_r: &[f32], out_l: &mut [f32], out_r: &mut [f32]) {
        let n = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let len = self.er.len();
        for i in 0..n {
            if self.ctrl_phase == 0 {
                self.control();
            }
            self.ctrl_phase = (self.ctrl_phase + 1) % CTRL;
            let x = 0.5 * (in_l[i] + in_r[i]);
            let x = if x.is_finite() { x } else { 0.0 };
            let loud = x != 0.0;
            if loud {
                for f in &mut self.fdn {
                    if f.in_target > 0.0 {
                        f.quiet = 0;
                    }
                }
            }
            let cur = self.cur;
            let any = self.fdn.iter().any(|f| f.is_audible()) || !self.er_idle();
            if !any {
                for f in &mut self.fdn {
                    f.quiet = f.quiet.saturating_add(1);
                }
                self.er[self.er_pos] = 0.0;
                self.er_pos = (self.er_pos + 1) % len;
                continue;
            }
            self.er[self.er_pos] = x;
            // Early reflections.
            let (mut el, mut er) = (0.0, 0.0);
            for t in &self.taps {
                if t.gl == 0.0 && t.gr == 0.0 {
                    continue;
                }
                let s = self.read_er(t.delay);
                el += s * t.gl;
                er += s * t.gr;
            }
            // Wall colour on the reflections: a high shelf.
            self.er_tone[0] += self.a_er * (el - self.er_tone[0]);
            self.er_tone[1] += self.a_er * (er - self.er_tone[1]);
            let r = self.er_tone_ratio;
            let el = self.er_tone[0] + r * (el - self.er_tone[0]);
            let er = self.er_tone[1] + r * (er - self.er_tone[1]);
            // Tail.
            let tail_in = self.read_er(self.tail_delay);
            let (a1, a2, step) = (self.a1, self.a2, self.in_step);
            let (mut tl, mut tr) = (0.0, 0.0);
            for (k, f) in self.fdn.iter_mut().enumerate() {
                if !f.is_audible() {
                    f.quiet = f.quiet.saturating_add(1);
                    continue;
                }
                let (l, r) = f.tick(tail_in, a1, a2, step);
                tl += l;
                tr += r;
                if !loud || k != cur {
                    f.quiet = f.quiet.saturating_add(1);
                }
            }
            self.er_pos = (self.er_pos + 1) % len;
            out_l[i] += self.er_gain * el + self.tail_gain * tl;
            out_r[i] += self.er_gain * er + self.tail_gain * tr;
        }
    }

    /// Same as [`Room::process`] for a mono input and output.
    pub fn process_mono(&mut self, input: &[f32], out: &mut [f32]) {
        let mut l = [0.0f32; 256];
        let mut r = [0.0f32; 256];
        for (i, o) in input.chunks(256).zip(out.chunks_mut(256)) {
            let n = i.len();
            l[..n].iter_mut().for_each(|s| *s = 0.0);
            r[..n].iter_mut().for_each(|s| *s = 0.0);
            self.process(i, i, &mut l[..n], &mut r[..n]);
            for k in 0..n {
                o[k] += 0.5 * (l[k] + r[k]);
            }
        }
    }
}
