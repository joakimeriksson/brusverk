//! The animal voice engine: a call is a list of syllables, sung one after another by a
//! source-filter [`Throat`].
//!
//! A [`Syl`] holds what was measured on a recording of that call: when it starts and how long it
//! lasts, its pitch and level contour (keypoints in semitones, joined and smoothed, as in the
//! wolf's [`crate::generators::animals::contour_at`]), the vowel it moves through (the formants
//! of a mouth opening and closing: a cat's "mi-a-ow", a cow's "mmm-ooo"), how rough the source is
//! (subharmonics, jitter and shimmer: a bark, a pig's grunt), vibrato and tremolo (a goat's
//! bleat), breath noise, and a nasal resonance (a duck's quack, a pig's oink).
//!
//! [`Caller`] plays one call; [`Herd`] runs several animals of one kind, each calling now and
//! then at its own place and distance.

use super::{db, far, semis};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise};
use crate::dsp::{balance, Air};
use crate::filter::{FilterMode, Svf};
use crate::generators::animals::{contour_at, levels_db, Key, Partials, MAX_PARTIALS};
use crate::generators::voice::{Shape, Throat};
use crate::math::{Rng, TAU};
use crate::osc::Waveform;

/// Most syllables in a call.
pub const MAX_SYL: usize = 24;
/// Most keypoints in a syllable's contour.
pub const MAX_KEYS: usize = 8;

/// One syllable of a call.
#[derive(Clone, Copy, Debug)]
pub struct Syl {
    /// Start (seconds after the trigger) and length.
    pub at: f32,
    pub dur: f32,
    /// Pitch (Hz) that the contour's semitones are relative to.
    pub f0: f32,
    pub keys: [Key; MAX_KEYS],
    pub n_keys: usize,
    /// Vowel at the start, the middle and the end (0 a, 1 e, 2 i, 3 o, 4 u), see
    /// [`crate::dsp::vowel`]: a cat's "i-a-ow" is `[2.0, 0.0, 4.0]`.
    pub vowel: [f32; 3],
    /// Formant frequencies times this (> 1 a smaller head), and their Q times `q`.
    pub shift: f32,
    /// The mouth closing: formants times this at the end, gliding from the middle ("a" -> "ow";
    /// the vowel table's order would pass through "e" and "i" on the way).
    pub close: f32,
    pub q: f32,
    /// Level of the voiced source, of breath noise (through the formants) and of a high hiss
    /// (2.5..12 kHz, outside the formants: a cat's hiss, a squeal's air).
    pub voiced: f32,
    pub breath: f32,
    pub hiss: f32,
    /// Roughness: subharmonic depth (every `sub_n`th cycle strong), jitter and shimmer.
    pub sub: f32,
    pub sub_n: u32,
    pub jitter: f32,
    pub shimmer: f32,
    /// Source brightness: a one-pole low-pass on the pulses.
    pub tilt_hz: f32,
    /// Vibrato (Hz, semitones) and tremolo (Hz, depth 0..1).
    pub vib_hz: f32,
    pub vib_st: f32,
    pub trem_hz: f32,
    pub trem: f32,
    /// Presence: the voice above ~1.5 kHz boosted by this (a bleat's bright, buzzy harmonics).
    pub bright: f32,
    /// An additive voice beside the throat: harmonic levels as measured (dB re the fundamental,
    /// up to 12) and its level (0 off). Bleats have flat, bright harmonics no vowel gives.
    pub harm_db: [f32; MAX_PARTIALS],
    pub harm: f32,
    /// Where the presence band starts (Hz).
    pub bright_hz: f32,
    /// How much of the voice below the presence band is taken away (0..1): a bleat's thin,
    /// buzzy top with almost no fundamental.
    pub thin: f32,
    /// A nasal resonance added on top (level, Hz).
    pub nasal: f32,
    pub nasal_hz: f32,
    /// Level of the syllable.
    pub gain: f32,
    /// How fast pitch and level follow the contour (Hz): calls never turn corners.
    pub smooth_hz: f32,
    pub wave: Waveform,
}

impl Syl {
    /// A plain voiced syllable on vowel "a"; the species builders set the rest.
    pub fn new(at: f32, dur: f32, f0: f32, keys: &[Key]) -> Self {
        let mut k = [(0.0, 0.0, 0.0); MAX_KEYS];
        let n = keys.len().min(MAX_KEYS);
        k[..n].copy_from_slice(&keys[..n]);
        Syl {
            at,
            dur: dur.max(0.01),
            f0,
            keys: k,
            n_keys: n,
            vowel: [0.0; 3],
            shift: 1.0,
            close: 1.0,
            q: 1.0,
            voiced: 1.0,
            breath: 0.0,
            hiss: 0.0,
            sub: 0.0,
            sub_n: 2,
            jitter: 0.0,
            shimmer: 0.0,
            tilt_hz: 3000.0,
            vib_hz: 5.0,
            vib_st: 0.0,
            trem_hz: 0.0,
            trem: 0.0,
            bright: 0.0,
            harm_db: [-120.0; MAX_PARTIALS],
            harm: 0.0,
            bright_hz: 1500.0,
            thin: 0.0,
            nasal: 0.0,
            nasal_hz: 1000.0,
            gain: 1.0,
            smooth_hz: 40.0,
            wave: Waveform::Saw,
        }
    }

    pub fn end(&self) -> f32 {
        self.at + self.dur
    }
}

/// A call: up to [`MAX_SYL`] syllables in time order.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub syl: [Syl; MAX_SYL],
    pub n: usize,
}

impl Default for Call {
    fn default() -> Self {
        Call { syl: [Syl::new(0.0, 0.1, 100.0, &[]); MAX_SYL], n: 0 }
    }
}

impl Call {
    pub fn clear(&mut self) {
        self.n = 0;
    }

    pub fn push(&mut self, s: Syl) {
        if self.n < MAX_SYL {
            self.syl[self.n] = s;
            self.n += 1;
        }
    }

    /// When the last syllable ends.
    pub fn end(&self) -> f32 {
        self.syl[..self.n].iter().map(|s| s.end()).fold(0.0, f32::max)
    }

    pub fn last_mut(&mut self) -> Option<&mut Syl> {
        if self.n > 0 {
            Some(&mut self.syl[self.n - 1])
        } else {
            None
        }
    }
}

/// What a species builder is given: the trigger's inputs and the voice's params.
#[derive(Clone, Copy, Debug)]
pub struct CallIn {
    /// 0..1 inputs.
    pub power: f32,
    pub size: f32,
    pub mood: f32,
    /// Pitch factor from the params, the size, the player's pitch and the variation.
    pub pitch: f32,
    /// 0 dark .. 0.5 as measured .. 1 bright.
    pub brightness: f32,
    /// 0 clean .. 0.5 as measured .. 1 rough.
    pub roughness: f32,
    /// Lengths times this.
    pub length: f32,
    pub variation: f32,
}

/// One voice playing one call.
pub struct Caller {
    throat: Throat,
    nasal: Svf,
    hiss: super::Band,
    pres: [OnePole; 2],
    pres_coef: f32,
    noise: crate::noise::Noise,
    dc: OnePole,
    call: Call,
    i: usize,
    t: f32,
    semi: OnePole,
    amp: OnePole,
    started: bool,
    vib_ph: f32,
    trem_ph: f32,
    wander: SlowNoise,
    active: bool,
    level: f32,
    /// The pitch last played (held through gaps and the release).
    cur_hz: f32,
    vo: f32,
    partials: Partials,
    plv: [f32; MAX_PARTIALS],
    /// The level and pitch smoothing's coefficient (an `exp`), made when the syllable changes it.
    coef: CoefMemo,
}

/// [`hz_coef`] of the last (Hz, sample rate) asked, made again only when either changes: not an
/// `exp` a sample.
#[derive(Clone, Copy, Debug)]
struct CoefMemo {
    hz: f32,
    sr: f32,
    coef: f32,
}

impl Default for CoefMemo {
    fn default() -> Self {
        CoefMemo { hz: f32::NAN, sr: f32::NAN, coef: 0.0 }
    }
}

impl CoefMemo {
    #[inline]
    fn get(&mut self, hz: f32, sr: f32) -> f32 {
        if hz != self.hz || sr != self.sr {
            (self.hz, self.sr, self.coef) = (hz, sr, hz_coef(hz, sr));
        }
        self.coef
    }
}

impl Caller {
    pub fn new(seed: u32) -> Self {
        Caller {
            throat: Throat::new(seed ^ 0xC0A1, false),
            nasal: Svf::default(),
            hiss: super::Band::default(),
            pres: [OnePole::default(); 2],
            pres_coef: 0.2,
            noise: crate::noise::Noise::new(mix_seed(seed ^ 0x4155)),
            dc: OnePole::default(),
            call: Call::default(),
            i: 0,
            t: 0.0,
            semi: OnePole::default(),
            amp: OnePole::default(),
            started: false,
            vib_ph: 0.0,
            trem_ph: 0.0,
            wander: SlowNoise::new(seed ^ 0x3A7),
            active: false,
            level: 0.0,
            cur_hz: 100.0,
            vo: 1.0,
            partials: Partials::default(),
            plv: [0.0; MAX_PARTIALS],
            coef: CoefMemo::default(),
        }
    }

    pub fn reseed(&mut self, seed: u32) {
        self.throat.reseed(seed ^ 0xC0A1);
        self.noise = crate::noise::Noise::new(mix_seed(seed ^ 0x4155));
        self.wander = SlowNoise::new(seed ^ 0x3A7);
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn start(&mut self, call: &Call) {
        self.call = *call;
        self.i = 0;
        self.t = 0.0;
        self.started = false;
        self.amp = OnePole::default();
        self.throat.reset();
        self.nasal.reset();
        self.active = call.n > 0;
    }

    /// Once per block: the vocal tract for where the syllable is now.
    pub fn block(&mut self, sr: f32) {
        if !self.active || self.i >= self.call.n {
            return;
        }
        let s = &self.call.syl[self.i];
        let u = ((self.t - s.at) / s.dur).clamp(0.0, 1.0);
        let v = if u < 0.5 { s.vowel[0] + (s.vowel[1] - s.vowel[0]) * 2.0 * u } else { s.vowel[1] + (s.vowel[2] - s.vowel[1]) * (2.0 * u - 1.0) };
        let shift = s.shift * (1.0 + (s.close - 1.0) * (2.0 * u - 1.0).max(0.0));
        let shape = Shape { vowel: v, shift, q: s.q, sub: s.sub, sub_n: s.sub_n, jitter: s.jitter, shimmer: s.shimmer, tilt_hz: s.tilt_hz, wave: s.wave };
        self.throat.set(&shape, sr);
        if s.nasal > 0.0 {
            self.nasal.set(FilterMode::BandPass, s.nasal_hz, 0.85, sr);
        }
        if s.hiss > 0.0 {
            self.hiss.set(2500.0, 12000.0, sr);
        }
        self.pres_coef = hz_coef(s.bright_hz, sr);
    }

    /// One sample.
    #[inline]
    pub fn tick(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let dt = 1.0 / sr;
        let t = self.t;
        self.t += dt;
        // Next syllable?
        while self.i < self.call.n && t >= self.call.syl[self.i].end() {
            self.i += 1;
            self.started = false;
        }
        if self.i >= self.call.n {
            // Let the level smoothing die away, then stop.
            let a = self.amp.lp(0.0, self.coef.get(200.0, sr));
            let y = self.dc.hp(self.throat.tick(self.cur_hz, a * self.vo, 0.0, sr), 0.002) * self.level;
            if a < 1e-5 {
                self.active = false;
            }
            return y;
        }
        let s = &self.call.syl[self.i]; // (a reference: a copy here moved ~300 bytes a sample)
        if t < s.at {
            let a = self.amp.lp(0.0, self.coef.get(s.smooth_hz.max(60.0), sr));
            return self.dc.hp(self.throat.tick(self.cur_hz, a * self.vo, 0.0, sr), 0.002) * self.level;
        }
        let u = (t - s.at) / s.dur;
        let (st, lv) = contour_at(&s.keys[..s.n_keys], u);
        let c = self.coef.get(s.smooth_hz, sr);
        if !self.started {
            self.semi = OnePole::default();
            self.semi.lp(st, 1.0);
            self.started = true;
            self.level = s.gain;
            self.vo = s.voiced;
            if s.harm > 0.0 {
                levels_db(&s.harm_db, &mut self.plv);
                self.partials.reset();
            }
            self.vib_ph = 0.0;
            self.trem_ph = 0.0;
        }
        let st = self.semi.lp(st, c);
        let a = self.amp.lp(lv, c);
        let wn = self.wander.advance(7.0, dt);
        let mut vib = 0.0;
        if s.vib_st > 0.0 {
            self.vib_ph = (self.vib_ph + s.vib_hz * (1.0 + 0.15 * wn) * dt).fract();
            vib = s.vib_st * (TAU * self.vib_ph).sin();
        }
        let mut trem = 1.0;
        if s.trem > 0.0 {
            self.trem_ph = (self.trem_ph + s.trem_hz * (1.0 + 0.1 * wn) * dt).fract();
            trem = 1.0 - s.trem * (0.5 - 0.5 * (TAU * self.trem_ph).cos());
        }
        let f = s.f0 * semis(st + vib);
        self.cur_hz = f;
        let env = a * trem;
        let mut y = self.throat.tick(f, s.voiced * env, s.breath * env, sr);
        if s.harm > 0.0 {
            y += self.partials.tick(f, &self.plv, sr) * s.harm * env;
        }
        if s.nasal > 0.0 {
            y += self.nasal.tick(y) * s.nasal;
        }
        if s.bright > 0.0 {
            let h = self.pres[0].hp(y, self.pres_coef);
            y = y * (1.0 - s.thin) + self.pres[1].hp(h, self.pres_coef) * s.bright;
        }
        if s.hiss > 0.0 {
            y += self.hiss.tick(self.noise.white()) * s.hiss * env;
        }
        let y = self.dc.hp(y, 0.002);
        y * s.gain
    }

}

/// The animals a [`Herd`] can be.
pub type Builder = fn(&mut Rng, &CallIn, &mut Call);

/// Most animals in a herd or flock.
pub const MAX_HERD: usize = 10;

struct Member {
    caller: Caller,
    air: Air,
    wait: f32,
    pan: f32,
    dist: f32,
    pitch: f32,
    size: f32,
}

/// Several animals of one kind, each calling now and then from its own place: a field of sheep,
/// a henhouse, a duck pond.
pub struct Herd {
    members: Vec<Member>,
    rng: Rng,
    call: Call,
}

impl Herd {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(mix_seed(seed ^ 0x4E7D));
        let members = (0..MAX_HERD)
            .map(|i| Member {
                caller: Caller::new(mix_seed(seed ^ (i as u32 + 1).wrapping_mul(0x5bd1_e995))),
                air: Air::default(),
                wait: rng.range(0.05, 1.5) * (1.0 + i as f32 * 0.3),
                pan: rng.next_bipolar(),
                dist: rng.range(0.0, 1.0),
                pitch: semis(rng.next_bipolar() * 2.0),
                size: rng.range(0.2, 0.8),
            })
            .collect();
        Herd { members, rng, call: Call::default() }
    }

    /// Render a block in stereo (added to `left`/`right`).
    /// * `count` animals, each calling on average every `gap` seconds (random, Poisson-like);
    /// * `spread` how far apart they stand (0 all at `distance` .. 1 from near to far);
    /// * `base`: the [`CallIn`] each call starts from (its pitch and size are varied per animal).
    #[allow(clippy::too_many_arguments)]
    pub fn render(&mut self, build: Builder, count: usize, gap: f32, base: &CallIn, distance: f32, spread: f32, width: f32, sr: f32, left: &mut [f32], right: &mut [f32]) {
        let n = left.len();
        let dt = n as f32 / sr;
        let count = count.min(MAX_HERD);
        for (i, m) in self.members.iter_mut().enumerate() {
            if i >= count {
                if !m.caller.is_active() {
                    continue;
                }
            } else if !m.caller.is_active() {
                m.wait -= dt;
                if m.wait <= 0.0 && gap.is_finite() {
                    let r = &mut self.rng;
                    let mut c = *base;
                    c.pitch *= m.pitch * semis(0.7 * r.next_bipolar());
                    c.size = (0.6 * m.size + 0.4 * base.size).clamp(0.0, 1.0);
                    c.mood = (base.mood + 0.25 * r.next_bipolar()).clamp(0.0, 1.0);
                    c.power = (base.power * r.range(0.6, 1.0)).clamp(0.0, 1.0);
                    self.call.clear();
                    build(r, &c, &mut self.call);
                    m.caller.start(&self.call);
                    // Exponential waits: calls come at random, sometimes two close together.
                    let u: f32 = r.next_f32().max(1e-4);
                    m.wait = self.call.end() + (-u.ln()) * gap * count as f32;
                } else if m.wait <= 0.0 {
                    m.wait = 0.25;
                }
            }
            if !m.caller.is_active() {
                continue;
            }
            m.caller.block(sr);
            // Each animal's own distance: duller and quieter (about -14 dB a field away).
            let d = (distance + spread * m.dist * (1.0 - distance)).min(1.0);
            far(&mut m.air, 0.7 * d, sr);
            let g = 1.0 / (1.0 + 3.0 * d);
            let (pl, pr) = balance(m.pan * width);
            let (pl, pr) = (pl * g, pr * g);
            for k in 0..n {
                let y = m.air.tick(m.caller.tick(sr));
                left[k] += y * pl;
                right[k] += y * pr;
            }
        }
    }

    pub fn calling(&self) -> usize {
        self.members.iter().filter(|m| m.caller.is_active()).count()
    }
}

/// dB helper for builders.
#[inline]
pub fn lv(d: f32) -> f32 {
    db(d)
}

// ---------------------------------------------------------------------------------------------
// Animal events
// ---------------------------------------------------------------------------------------------

model_params! {
    /// An animal's voice, shared by every animal call: pitch, brightness, roughness and length
    /// relative to what was measured.
    CallParams / CallParamId {
        pitch: "voice/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        brightness: "voice/brightness" = 0.5, crate::params::UNIT;
        roughness: "voice/roughness" = 0.5, crate::params::UNIT;
        length: "shape/length" = 1.0, crate::params::exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, crate::params::UNIT;
        room: "space/room" = 0.0, crate::params::UNIT;
        gain: "master/gain" = 1.0, crate::params::GAIN;
    }
}

/// A species: how its call is built from the inputs, and its level.
pub trait Species: Send + 'static {
    /// Output level (sets the call's loudness against the other animals).
    const GAIN: f32;
    /// Longest call, in seconds at `shape/length` 1 (for the event's length).
    const LONGEST: f32;
    /// Semitones the voice moves from `size` 0 to 1 (negative: bigger is lower).
    const SIZE_ST: f32;
    fn build(r: &mut Rng, c: &CallIn, call: &mut Call);
}

/// The event engine of every animal call.
pub struct AnimalShot<S: Species> {
    sr: f32,
    seed: u32,
    rng: Rng,
    caller: Caller,
    call: Call,
    space: super::Space,
    level: f32,
    active: bool,
    pitch_ratio: f32,
    _s: core::marker::PhantomData<S>,
}

/// What a call is built from: the inputs (power, -, size, mood), the params, the player's pitch
/// and a random wander.
pub fn call_in(r: &mut Rng, x: &[f32], p: &CallParams, size_st: f32, pitch_ratio: f32) -> CallIn {
    let v = p.variation.clamp(0.0, 1.0);
    let (power, size, mood) = (x[0], x.get(2).copied().unwrap_or(0.5), x.get(3).copied().unwrap_or(0.5));
    CallIn {
        power,
        size,
        mood,
        pitch: semis(p.pitch + (size - 0.5) * size_st + v * 0.8 * r.next_bipolar()) * pitch_ratio,
        brightness: (p.brightness + 0.2 * (power - 0.7)).clamp(0.0, 1.0),
        roughness: p.roughness,
        length: p.length * (1.0 + 0.12 * v * r.next_bipolar()),
        variation: v,
    }
}

impl<S: Species> super::Shot for AnimalShot<S> {
    type P = CallParams;

    fn new(sr: f32, seed: u32) -> Self {
        AnimalShot { sr, seed, rng: Rng::new(mix_seed(seed ^ 0x51)), caller: Caller::new(seed), call: Call::default(), space: super::Space::new(sr), level: 0.0, active: false, pitch_ratio: 1.0, _s: core::marker::PhantomData }
    }

    fn trigger(&mut self, x: &[f32], p: &CallParams) {
        if p.variation <= 0.0 && !self.active {
            self.rng = Rng::new(mix_seed(self.seed ^ 0x51));
            self.caller.reseed(self.seed);
            self.space.clear();
        }
        let c = call_in(&mut self.rng, x, p, S::SIZE_ST, self.pitch_ratio);
        self.call.clear();
        S::build(&mut self.rng, &c, &mut self.call);
        self.caller.start(&self.call);
        self.level = S::GAIN * (0.12 + 0.88 * x[0]) * (1.0 + 0.15 * c.variation * self.rng.next_bipolar());
        self.space.start(x[1]);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &CallParams) -> f32 {
        S::LONGEST * p.length * 1.15 + 0.1 + super::tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &CallParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        self.caller.block(sr);
        let g = self.level * p.gain;
        for o in out.iter_mut() {
            *o = self.caller.tick(sr) * g;
        }
        self.active = self.space.process(out, self.caller.is_active(), p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

/// The inputs of an animal call: power, distance, size and a fourth named by the species.
macro_rules! call_inputs {
    ($size:literal, $mood:literal, $mood_doc:literal) => {
        &[
            $crate::model::InputSpec { name: "power", default: 1.0, doc: "A soft call .. full voice: level and brightness" },
            $crate::model::InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = across the farm (duller, quieter)" },
            $crate::model::InputSpec { name: "size", default: 0.5, doc: $size },
            $crate::model::InputSpec { name: $mood, default: 0.5, doc: $mood_doc },
        ]
    };
}
pub(crate) use call_inputs;

/// Source brightness (Hz of the tilt) for a measured value, moved by `brightness` (0.5 = as
/// measured, an octave either way).
#[inline]
pub fn tilt(measured: f32, c: &CallIn) -> f32 {
    measured * ((c.brightness - 0.5) * 2.0).exp2()
}

/// Roughness scaled by the `voice/roughness` param (0.5 = as measured).
#[inline]
pub fn rough(measured: f32, c: &CallIn) -> f32 {
    (measured * 2.0 * c.roughness).clamp(0.0, 0.95)
}
