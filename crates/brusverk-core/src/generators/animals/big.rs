//! Big voices: an elephant's trumpet, humpback whale song (for underwater scenes) and a
//! hyena's whoops.
//!
//! Transcribed with `tools/animals/howl.py` from CC0 recordings (`target/refs/animals/big`):
//!
//! * Elephant trumpet (D.jones "Elephant Trumpets Growls", ikbenraar): about a second at
//!   650..870 Hz, rising 3..4 semitones in the first fifth, holding, and breaking down at the
//!   end; brassy (harmonics 2..8 at -5, -14, -14, -18, -21, -23, -25 dB) and rough (pitch
//!   wobble 50..90 cents at 6..10 Hz). A low rumble (fundamental near 20 Hz) can follow.
//! * Humpback song (KEVOY "Diving with whales"): units of 0.5..2 s: moans near 310 Hz that
//!   fall 6..10 st at the end, low moans near 175 Hz with a strong second harmonic, quick
//!   whoops up 10 st (170 -> 305 Hz), cries near 535 Hz that drop 11 st at the end, and high
//!   squeals at 2..3 kHz that zigzag; units group into phrases that repeat as a theme.
//! * Hyena (sounagix "Hyena Moan", craigsmith "Lion and hyena fighting"): a moan falls 11 st
//!   (560 -> 290 Hz) in 0.6..1 s with a pure tone (harmonic 2 at -1 dB, the rest under
//!   -20 dB); the giggle is a run of short arches at 3..5 a second. The whoop (rising,
//!   "whoo-OOP", in bouts of several 2..4 s apart) follows the descriptions of Theis et al.
//!   2007, with the moan's timbre; it was not transcribed.

use super::{contour_at, far, instance_seed, levels_db, name_seed, semis, Key, Partials, SETTLE};
use crate::blocks::{hz_coef, mix_seed, OnePole, Reverb, SlowNoise, BLOCK};
use crate::dsp::Air;
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

/// A call unit, transcribed.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    pub hz: f32,
    pub dur: (f32, f32),
    pub keys: &'static [Key],
    /// Partials 1..8 (dB).
    pub db: [f32; 8],
    /// Pitch wobble: cents rms and rate (Hz).
    pub wobble: f32,
    pub wobble_hz: f32,
    /// Breath/rasp noise share (0..1) around `noise_hz`, and amplitude pulsing (Hz, depth).
    pub noise: f32,
    pub noise_hz: f32,
    pub pulse: (f32, f32),
}

const U: Unit = Unit { hz: 300.0, dur: (1.0, 1.0), keys: &[(0.0, 0.0, 0.0), (0.1, 0.0, 1.0), (0.9, 0.0, 1.0), (1.0, 0.0, 0.0)], db: [0.0, -10.0, -20.0, -30.0, -40.0, -50.0, -60.0, -70.0], wobble: 10.0, wobble_hz: 5.0, noise: 0.0, noise_hz: 1000.0, pulse: (0.0, 0.0) };

/// Plays one unit at a time.
pub struct Caller {
    partials: Partials,
    levels: [f32; 8],
    noise: Noise,
    nbp: Svf,
    drift: SlowNoise,
    rng: Rng,
    unit: Unit,
    base: f32,
    dur: f32,
    t: f32,
    semi: OnePole,
    amp: OnePole,
    semi_coef: f32,
    amp_coef: f32,
    gain: f32,
    started: bool,
    active: bool,
}

impl Caller {
    pub fn new(seed: u32) -> Self {
        Caller {
            partials: Partials::default(),
            levels: [0.0; 8],
            noise: Noise::new(mix_seed(seed ^ 0x1)),
            nbp: Svf::default(),
            drift: SlowNoise::new(seed ^ 0x2),
            rng: Rng::new(mix_seed(seed ^ 0x3)),
            unit: U,
            base: 300.0,
            dur: 1.0,
            t: 0.0,
            semi: OnePole::default(),
            amp: OnePole::default(),
            semi_coef: 0.0,
            amp_coef: 0.0,
            gain: 0.0,
            started: false,
            active: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn reseed(&mut self, seed: u32) {
        self.noise = Noise::new(mix_seed(seed ^ 0x1));
        self.drift = SlowNoise::new(seed ^ 0x2);
        self.rng = Rng::new(mix_seed(seed ^ 0x3));
    }

    pub fn start(&mut self, unit: &Unit, pitch: f32, len: f32, gain: f32, sr: f32) {
        self.unit = *unit;
        let u = self.rng.next_f32();
        self.dur = (unit.dur.0 + (unit.dur.1 - unit.dur.0) * u) * len;
        self.base = unit.hz * pitch;
        self.t = 0.0;
        self.gain = gain;
        levels_db(&unit.db, &mut self.levels);
        self.semi_coef = hz_coef(if self.dur > 0.4 { 14.0 } else { 40.0 }, sr);
        self.amp_coef = hz_coef(30.0, sr);
        self.nbp.set(FilterMode::BandPass, unit.noise_hz.min(0.4 * sr), 0.25, sr);
        self.started = false;
        self.active = true;
    }

    #[inline]
    pub fn tick(&mut self, sr: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let dt = 1.0 / sr;
        let u = self.t / self.dur;
        let (s, a) = contour_at(self.unit.keys, u.min(1.0));
        if !self.started {
            self.semi = OnePole::default();
            self.semi.lp(s, 1.0);
            self.started = true;
        }
        let s = self.semi.lp(s, self.semi_coef);
        let a = self.amp.lp(if u >= 1.0 { 0.0 } else { a }, self.amp_coef);
        let w = self.unit.wobble / 100.0 / 0.55 * (0.5 * (TAU * self.unit.wobble_hz * self.t).sin() + 0.8 * self.drift.advance(2.0 * self.unit.wobble_hz, dt));
        let f = self.base * semis(s + w);
        let pulse = if self.unit.pulse.1 > 0.0 { 1.0 - self.unit.pulse.1 * (0.5 - 0.5 * (TAU * self.unit.pulse.0 * self.t).cos()) } else { 1.0 };
        self.t += dt;
        let tone = self.partials.tick(f, &self.levels, sr) * (1.0 - self.unit.noise);
        let rasp = if self.unit.noise > 0.0 { self.nbp.tick(self.noise.white()) * self.unit.noise * 2.0 } else { 0.0 };
        if u >= 1.0 && a < 1e-4 {
            self.active = false;
            self.partials.reset();
            self.amp = OnePole::default();
            self.nbp.reset();
            return 0.0;
        }
        (tone + rasp) * a * pulse * self.gain
    }
}

/// Room for a one-shot: rings on after the call, then fades out over its last 50 ms.
struct Room {
    reverb: Reverb,
    left: f32,
}

impl Room {
    fn new(sr: f32) -> Self {
        Room { reverb: Reverb::new(sr), left: 0.0 }
    }

    /// Returns whether the room still rings after this block.
    fn process(&mut self, out: &mut [f32], sounding: bool, send: f32, rt: f32, damping: f32, sr: f32) -> bool {
        let start = self.left;
        self.left = if sounding { rt } else { (self.left - out.len() as f32 / sr).max(0.0) };
        if send > 0.0 && (sounding || start > 0.0) {
            let (a, b) = if sounding { (1.0, 1.0) } else { ((start / 0.05).min(1.0), (self.left / 0.05).min(1.0)) };
            let step = (b - a) / out.len() as f32;
            let mut fade = a;
            for o in out.iter_mut() {
                fade += step;
                *o += self.reverb.tick(*o, rt, damping) * send * fade;
            }
        }
        if !sounding && self.left <= 0.0 {
            self.reverb.clear();
            return false;
        }
        true
    }
}

model_params! {
    /// A big animal's voice (elephant, hyena).
    BigParams / BigParamId {
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.3, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const BIG_INPUTS: &[InputSpec] = &[
    InputSpec { name: "power", default: 1.0, doc: "Soft .. full voice" },
    InputSpec { name: "distance", default: 0.0, doc: "0 right here, 1 far off" },
    InputSpec { name: "excitement", default: 0.5, doc: "0 calm .. 1 agitated: higher, longer, more calls" },
];

// ---------------------------------------------------------------------------------------------
// elephant_trumpet
// ---------------------------------------------------------------------------------------------

/// The trumpet (D.jones: 650 Hz, up 3.4 st by 23 %, held, falling 2.6 st at the end).
pub const TRUMPET: Unit = Unit {
    hz: 650.0,
    dur: (0.8, 1.3),
    keys: &[(0.0, -0.7, 0.0), (0.06, -0.7, 0.7), (0.12, -0.2, 0.9), (0.17, 1.5, 1.0), (0.23, 3.4, 1.0), (0.87, 3.9, 0.95), (0.95, 1.0, 0.6), (1.0, -2.6, 0.0)],
    db: [0.0, -5.0, -14.0, -14.0, -18.0, -21.0, -23.0, -25.0],
    // The measured 50..90 cents of wobble is mostly rasp: the pitch itself is steady.
    wobble: 15.0,
    wobble_hz: 8.0,
    noise: 0.35,
    noise_hz: 2200.0,
    pulse: (0.0, 0.0),
};

/// The rumble after it: a 20 Hz fundamental with harmonics up to ~200 Hz.
pub const RUMBLE: Unit = Unit {
    hz: 20.0,
    dur: (1.5, 2.5),
    keys: &[(0.0, 0.0, 0.0), (0.2, 0.5, 1.0), (0.7, 0.0, 0.9), (1.0, -1.0, 0.0)],
    db: [0.0, 2.0, 0.0, -2.0, -3.0, -5.0, -7.0, -9.0],
    wobble: 15.0,
    wobble_hz: 3.0,
    noise: 0.1,
    noise_hz: 150.0,
    pulse: (0.0, 0.0),
};

const BIG_GAIN: f32 = 0.18;

/// `elephant_trumpet`.
pub struct ElephantTrumpet {
    sr: f32,
    seed: u32,
    v: Caller,
    rumble: Caller,
    air: Air,
    room: Room,
    rng: Rng,
    queue: Option<(f32, Unit, f32, f32)>,
    active: bool,
    pitch_ratio: f32,
}

impl Generator for ElephantTrumpet {
    type P = BigParams;
    const NAME: &'static str = "elephant_trumpet";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "An elephant's trumpet, transcribed: about a second at 650..870 Hz, rising 3..4 semitones and holding, brassy and \
        rough, breaking down at the end; then a low rumble. Excited, higher and with a second blast.";
    const INPUTS: &'static [InputSpec] = BIG_INPUTS;
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    fn presets() -> Vec<(&'static str, BigParams)> {
        let d = BigParams::default();
        vec![("Calf", BigParams { pitch: 5.0, length: 0.7, ..d }), ("Bull", BigParams { pitch: -3.0, length: 1.3, ..d }), ("Savanna", BigParams { room: 0.6, ..d })]
    }

    fn new(sr: f32) -> Self {
        let seed = name_seed(Self::NAME);
        ElephantTrumpet { sr, seed, v: Caller::new(seed), rumble: Caller::new(seed ^ 0x99), air: Air::default(), room: Room::new(sr), rng: Rng::new(mix_seed(seed)), queue: None, active: false, pitch_ratio: 1.0 }
    }

    fn trigger(&mut self, x: &[f32], p: &BigParams) {
        let v = p.variation.clamp(0.0, 1.0);
        if v <= 0.0 && !self.active {
            self.rng = Rng::new(mix_seed(self.seed));
            self.v.reseed(self.seed);
            self.rumble.reseed(self.seed ^ 0x99);
        }
        let (power, distance, exc) = (x[0], x[1], x[2]);
        let pitch = semis(p.pitch + 3.0 * (exc - 0.5) + v * 1.0 * self.rng.next_bipolar()) * self.pitch_ratio;
        let len = p.length * (0.8 + 0.4 * exc);
        let g = BIG_GAIN * (0.25 + 0.75 * power);
        self.v.start(&TRUMPET, pitch, len, g, self.sr);
        let t1 = TRUMPET.dur.1 * len;
        self.queue = if exc > 0.6 { Some((t1 + 0.25, TRUMPET, pitch * semis(1.5), g * 0.85)) } else { Some((t1 * 0.9, RUMBLE, semis(p.pitch * 0.5), g * 1.4)) };
        far(&mut self.air, distance, self.sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &BigParams) -> Option<f32> {
        let len = p.length * 1.2;
        Some(TRUMPET.dur.1 * len * 2.0 + 0.25 + RUMBLE.dur.1 * len + 0.6 + 2.6 * p.room + 2.0 * BLOCK as f32 / 8000.0 + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &BigParams, out: &mut [f32]) {
        if !self.active {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let sr = self.sr;
        if let Some((at, unit, pitch, g)) = self.queue {
            let at = at - out.len() as f32 / sr;
            if at <= 0.0 {
                let len = p.length;
                if unit.hz < 100.0 {
                    self.rumble.start(&unit, pitch, len, g, sr);
                } else {
                    self.v.start(&unit, pitch, len * 0.8, g, sr);
                }
                self.queue = None;
            } else {
                self.queue = Some((at, unit, pitch, g));
            }
        }
        for o in out.iter_mut() {
            let y = self.v.tick(sr) + self.rumble.tick(sr);
            *o = self.air.tick(y) * p.gain;
        }
        let sounding = self.v.is_active() || self.rumble.is_active() || self.queue.is_some();
        if !self.room.process(out, sounding, 0.4 * p.room, 0.6 + 2.6 * p.room, 0.4, sr) {
            self.active = false;
            self.air.reset();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// hyena_whoop
// ---------------------------------------------------------------------------------------------

/// A whoop: low, rising ("whoo-OOP"), with the moan's pure timbre.
pub const WHOOP: Unit = Unit {
    hz: 290.0,
    dur: (1.0, 1.6),
    keys: &[(0.0, -0.5, 0.0), (0.08, 0.0, 0.8), (0.55, 5.5, 1.0), (0.82, 9.5, 0.9), (1.0, 6.5, 0.0)],
    db: [0.0, -1.0, -21.0, -30.0, -32.0, -44.0, -41.0, -54.0],
    wobble: 20.0,
    wobble_hz: 4.0,
    noise: 0.08,
    noise_hz: 900.0,
    pulse: (0.0, 0.0),
};

/// The moan (sounagix): falls 11 st from 560 Hz.
pub const MOAN: Unit = Unit {
    hz: 560.0,
    dur: (0.6, 1.0),
    keys: &[(0.0, 0.0, 0.0), (0.05, 0.0, 1.0), (0.22, -4.45, 0.95), (0.585, -8.0, 0.8), (0.886, -9.0, 0.5), (1.0, -11.1, 0.0)],
    db: [0.0, -1.0, -21.0, -30.0, -32.0, -44.0, -41.0, -54.0],
    wobble: 20.0,
    wobble_hz: 4.0,
    noise: 0.08,
    noise_hz: 900.0,
    pulse: (0.0, 0.0),
};

/// A giggle note: a short noisy arch.
pub const GIGGLE: Unit = Unit {
    hz: 600.0,
    dur: (0.12, 0.2),
    keys: &[(0.0, -2.0, 0.0), (0.2, 0.0, 1.0), (0.6, 1.0, 0.9), (1.0, -3.0, 0.0)],
    db: [0.0, -4.0, -8.0, -14.0, -18.0, -24.0, -30.0, -36.0],
    wobble: 60.0,
    wobble_hz: 12.0,
    noise: 0.3,
    noise_hz: 1500.0,
    pulse: (0.0, 0.0),
};

/// `hyena_whoop`.
pub struct HyenaWhoop {
    sr: f32,
    seed: u32,
    v: Caller,
    air: Air,
    room: Room,
    rng: Rng,
    /// Calls left in the bout, the time to the next, and their unit, pitch, gain.
    left: u32,
    wait: f32,
    unit: Unit,
    pitch: f32,
    gain: f32,
    len: f32,
    gap: (f32, f32),
    /// Giggles to follow the whoops (excited).
    giggles: u32,
    active: bool,
    pitch_ratio: f32,
}

impl Generator for HyenaWhoop {
    type P = BigParams;
    const NAME: &'static str = "hyena_whoop";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A spotted hyena: a bout of rising whoops ('whoo-OOP', 2..4 s apart) with the timbre of a transcribed moan; \
        excited, the giggle (a run of short noisy arches, 3..5 a second) and a falling moan.";
    const INPUTS: &'static [InputSpec] = BIG_INPUTS;
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }

    fn presets() -> Vec<(&'static str, BigParams)> {
        let d = BigParams::default();
        vec![("Night", BigParams { room: 0.6, ..d }), ("Young", BigParams { pitch: 4.0, ..d })]
    }

    fn new(sr: f32) -> Self {
        let seed = name_seed(Self::NAME);
        HyenaWhoop { sr, seed, v: Caller::new(seed), air: Air::default(), room: Room::new(sr), rng: Rng::new(mix_seed(seed)), left: 0, wait: 0.0, unit: WHOOP, pitch: 1.0, gain: 0.0, len: 1.0, gap: (2.0, 3.5), giggles: 0, active: false, pitch_ratio: 1.0 }
    }

    fn trigger(&mut self, x: &[f32], p: &BigParams) {
        let v = p.variation.clamp(0.0, 1.0);
        if v <= 0.0 && !self.active {
            self.rng = Rng::new(mix_seed(self.seed));
            self.v.reseed(self.seed);
        }
        let (power, distance, exc) = (x[0], x[1], x[2]);
        self.pitch = semis(p.pitch + 2.0 * (exc - 0.5) + v * 1.0 * self.rng.next_bipolar()) * self.pitch_ratio;
        self.gain = BIG_GAIN * (0.25 + 0.75 * power);
        self.len = p.length;
        self.giggles = 0;
        if exc < 0.15 {
            self.unit = MOAN;
            self.left = 1;
            self.gap = (1.0, 1.0);
        } else {
            self.unit = WHOOP;
            self.left = if exc > 0.7 { 2 } else { 2 + (exc * 3.0) as u32 };
            self.gap = (1.5, 3.0);
            // Excited: the whoops break into a giggle.
            if exc > 0.7 {
                self.giggles = 6 + ((exc - 0.7) * 10.0) as u32;
            }
        }
        self.wait = 0.0;
        far(&mut self.air, distance, self.sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &BigParams) -> Option<f32> {
        // The longest bouts: four whoops and their gaps, or two whoops and nine giggles.
        let whoops = 4.0 * WHOOP.dur.1 * p.length + 3.0 * 3.0;
        let giggles = 2.0 * WHOOP.dur.1 * p.length + 3.0 + 9.0 * (GIGGLE.dur.1 * p.length + 0.3);
        Some(whoops.max(giggles) + 0.6 + 2.6 * p.room + 2.0 * BLOCK as f32 / 8000.0 + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &BigParams, out: &mut [f32]) {
        if !self.active {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let sr = self.sr;
        if self.left == 0 && self.giggles > 0 && !self.v.is_active() {
            self.unit = GIGGLE;
            self.left = self.giggles;
            self.giggles = 0;
            self.gap = (0.2, 0.3);
        }
        if self.left > 0 {
            self.wait -= out.len() as f32 / sr;
            if self.wait <= 0.0 && !self.v.is_active() {
                let pitch = self.pitch * semis(0.8 * self.rng.next_bipolar());
                let unit = self.unit;
                self.v.start(&unit, pitch, self.len, self.gain * self.rng.range(0.75, 1.0), sr);
                self.left -= 1;
                self.wait = self.rng.range(self.gap.0, self.gap.1);
            }
        }
        for o in out.iter_mut() {
            *o = self.air.tick(self.v.tick(sr)) * p.gain;
        }
        let sounding = self.v.is_active() || self.left > 0 || self.giggles > 0;
        if !self.room.process(out, sounding, 0.4 * p.room, 0.6 + 2.6 * p.room, 0.4, sr) {
            self.active = false;
            self.air.reset();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// whale_song
// ---------------------------------------------------------------------------------------------

/// Humpback units (KEVOY, "Diving with whales").
pub const WHALE_UNITS: [Unit; 6] = [
    // Moan near 310 Hz, falling at the end (3.4 s, 8.4 s, 12.6 s).
    Unit { hz: 310.0, dur: (1.0, 1.4), keys: &[(0.0, -1.0, 0.0), (0.1, 0.0, 0.9), (0.66, 0.7, 1.0), (0.9, -3.0, 0.7), (1.0, -6.5, 0.0)], db: [0.0, -9.0, -26.0, -25.0, -34.0, -31.0, -38.0, -40.0], wobble: 20.0, wobble_hz: 2.2, noise: 0.05, noise_hz: 600.0, pulse: (0.0, 0.0) },
    // Low moan near 175 Hz with a strong second harmonic (22.7 s, 27.7 s).
    Unit { hz: 175.0, dur: (1.4, 2.0), keys: &[(0.0, -0.5, 0.0), (0.25, 0.0, 0.9), (0.5, 0.1, 1.0), (0.65, 3.4, 0.95), (0.7, -2.1, 0.9), (0.87, 0.9, 0.8), (1.0, 0.0, 0.0)], db: [0.0, 6.0, -2.0, -6.0, -7.0, -11.0, -15.0, -19.0], wobble: 30.0, wobble_hz: 4.0, noise: 0.08, noise_hz: 400.0, pulse: (0.0, 0.0) },
    // Whoop: up 10.6 st in a tenth of a second, held (17.2 s).
    Unit { hz: 170.0, dur: (0.45, 0.6), keys: &[(0.0, 0.0, 0.0), (0.1, 10.6, 1.0), (0.9, 10.2, 0.9), (1.0, 9.0, 0.0)], db: [0.0, -9.0, -24.0, -34.0, -36.0, -35.0, -41.0, -40.0], wobble: 20.0, wobble_hz: 3.7, noise: 0.0, noise_hz: 600.0, pulse: (0.0, 0.0) },
    // Cry near 535 Hz, dropping 11 st at the end (18.1 s).
    Unit { hz: 535.0, dur: (0.6, 0.75), keys: &[(0.0, 0.0, 0.0), (0.05, 0.0, 1.0), (0.94, 0.4, 0.9), (1.0, -11.0, 0.0)], db: [0.0, -8.0, -12.0, -24.0, -11.0, -20.0, -22.0, -32.0], wobble: 15.0, wobble_hz: 2.3, noise: 0.0, noise_hz: 600.0, pulse: (0.0, 0.0) },
    // High squeal zigzagging at 2..3 kHz (15..25 s).
    Unit { hz: 2200.0, dur: (0.5, 0.9), keys: &[(0.0, 0.0, 0.0), (0.1, 1.0, 1.0), (0.3, -1.5, 0.9), (0.5, 1.5, 0.9), (0.7, -1.0, 0.8), (0.9, 2.0, 0.7), (1.0, 0.0, 0.0)], db: [0.0, -12.0, -20.0, -30.0, -40.0, -50.0, -60.0, -70.0], wobble: 40.0, wobble_hz: 8.0, noise: 0.0, noise_hz: 600.0, pulse: (0.0, 0.0) },
    // A pulsed groan, low.
    Unit { hz: 120.0, dur: (0.8, 1.2), keys: &[(0.0, 0.0, 0.0), (0.1, 0.5, 1.0), (0.8, -0.5, 0.9), (1.0, -2.0, 0.0)], db: [0.0, 3.0, 0.0, -4.0, -8.0, -12.0, -16.0, -20.0], wobble: 25.0, wobble_hz: 3.0, noise: 0.15, noise_hz: 300.0, pulse: (11.0, 0.8) },
];

/// Phrases: units in order. A theme repeats one phrase.
const PHRASES: [&[u8]; 4] = [&[1, 2, 0], &[3, 3, 4], &[5, 0, 2], &[1, 3, 4, 0]];

model_params! {
    /// A humpback singing, heard underwater.
    WhaleParams / WhaleParamId {
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        tempo: "song/tempo" = 1.0, exp(0.5, 2.0);
        water: "space/water" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// `whale_song`.
pub struct WhaleSong {
    sr: f32,
    v: Caller,
    rng: Rng,
    air: Air,
    reverb: Reverb,
    lp: [OnePole; 2],
    phrase: usize,
    pos: usize,
    reps: u32,
    wait: f32,
}

impl Generator for WhaleSong {
    type P = WhaleParams;
    const NAME: &'static str = "whale_song";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A humpback whale singing, heard underwater: transcribed units (moans that fall at the end, low moans, whoops up \
        ten semitones, cries that drop away, zigzag squeals at 2..3 kHz, pulsed groans) in phrases that repeat as themes, in a long dark reverb.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "singing", default: 0.8, doc: "0 silent .. 1 singing without pause" },
        InputSpec { name: "distance", default: 0.3, doc: "0 close .. 1 far through the water (darker, quieter)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, WhaleParams)> {
        let d = WhaleParams::default();
        vec![("Deep", WhaleParams { pitch: -4.0, water: 0.9, ..d }), ("Calf", WhaleParams { pitch: 5.0, tempo: 1.3, ..d })]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x3A1E_0000);
        WhaleSong { sr, v: Caller::new(seed), rng: Rng::new(mix_seed(seed ^ 7)), air: Air::default(), reverb: Reverb::new(sr), lp: [OnePole::default(); 2], phrase: 0, pos: 0, reps: 2, wait: 0.5 }
    }

    fn block(&mut self, x: &[f32], p: &WhaleParams, out: &mut [f32]) {
        let sr = self.sr;
        let (singing, distance) = (x[0], x[1]);
        if !self.v.is_active() {
            self.wait -= out.len() as f32 / sr;
            if self.wait <= 0.0 && singing > 0.02 {
                let ph = PHRASES[self.phrase];
                let unit = WHALE_UNITS[ph[self.pos] as usize];
                let pitch = semis(p.pitch + 0.4 * self.rng.next_bipolar());
                self.v.start(&unit, pitch, 1.0 / p.tempo, WHALE_GAIN * self.rng.range(0.7, 1.0), sr);
                self.pos += 1;
                let mut gap = self.rng.range(0.3, 0.9) / p.tempo;
                if self.pos >= ph.len() {
                    self.pos = 0;
                    gap += self.rng.range(1.0, 2.5) / p.tempo;
                    if self.reps > 0 {
                        self.reps -= 1;
                    } else {
                        // A new theme: the next phrase, repeated 2..4 times.
                        self.phrase = (self.phrase + 1) % PHRASES.len();
                        self.reps = 1 + self.rng.next_u32() % 3;
                    }
                }
                // Less singing, longer silences.
                self.wait = gap / singing.max(0.05);
            }
        }
        // Sound carries far underwater: distance 1 is 60 % of `far`.
        far(&mut self.air, 0.6 * distance, sr);
        let lp = hz_coef(5000.0 * (0.25f32).powf(p.water * (0.5 + distance)), sr);
        let rt = 2.0 + 5.0 * p.water;
        for o in out.iter_mut() {
            let y = self.air.tick(self.v.tick(sr));
            let y = self.lp[0].lp(y, lp);
            let y = self.lp[1].lp(y, lp);
            *o = (y + self.reverb.tick(y, rt, 0.6) * (0.3 + 0.5 * p.water)) * p.gain;
        }
    }
}

const WHALE_GAIN: f32 = 0.16;
