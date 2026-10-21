//! The explorer's voice: short, cartoony, friendly calls for a platformer hero. "Hup!" on a
//! jump, "oof" on a hard landing, an effort grunt when climbing, "whoa!" when falling, and a
//! joyful vine yell: "wa-HOO-hoo-HOOO-eee!", a short rising yodel whose register breaks
//! (chest to head voice, a jump of 7-9 semitones in 15 ms with the vowel flipping from "a" to
//! "oo") are what make it a yodel. It is our own: it climbs in steps and ends high and bright;
//! it does not follow the famous jungle yell's falling ululation.
//!
//! The source-filter voice of `voice.rs` ([`crate::generators::voice`]'s `Throat`): a
//! band-limited pulse train with a little jitter and shimmer, breath noise, through three
//! parallel formants ([`Formant`], vowels from [`vowel`]). Here the formants are interpolated
//! directly between keyframes (not through the vowel index, which would pass "o" to "a" via
//! "i" and "e"), each call a keyframe track of pitch, vowel, voicing, breath, frication and
//! register. Cute, not creepy: a high voice (290 Hz) with a small head (formants x1.18), almost
//! no roughness, soft head-voice tops, no vocal fry except a touch in the grunt.

use crate::blocks::{hz_coef, mix_seed, OnePole};
use crate::dsp::{vowel, Air, Formant, MAX_FORMANTS};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::osc::{Oscillator, Waveform};
use crate::params::{exp, lin, ParamKind, GAIN, UNIT};

use super::{far, instance_seed};

/// The calls, in `call/kind` order (also the preset names).
pub const EXPLORER_CALLS: [&str; 5] = ["Hup", "Oof", "Grunt", "Whoa", "Yell"];

model_params! {
    /// A cartoony explorer's calls: jump, landing, climbing effort, falling, vine yell.
    ExplorerVoiceParams / ExplorerVoiceParamId {
        kind: "call/kind" = 0.0, ParamKind::Enum(&EXPLORER_CALLS);
        pitch: "voice/pitch_hz" = 290.0, exp(80.0, 700.0);
        head: "voice/formant_shift" = 1.18, lin(0.7, 1.6);
        breath: "voice/breath" = 0.3, UNIT;
        brightness: "voice/brightness" = 0.5, UNIT;
        speed: "call/speed" = 1.0, lin(0.6, 1.6);
        variation: "shape/variation" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A keyframe: (seconds, semitones re the voice's pitch, vowel 0 a .. 4 u, voicing, breath,
/// frication, register 0 chest .. 1 head).
type Key = (f32, f32, f32, f32, f32, f32, f32);

struct Call {
    keys: &'static [Key],
    /// Vibrato (semitones, Hz) from `vib_from` seconds; frication band (Hz); subharmonic
    /// (vocal fry) depth; a sharp glottal onset.
    vib: (f32, f32),
    vib_from: f32,
    fric_hz: f32,
    fry: f32,
    level: f32,
}

const HUP: Call = Call {
    keys: &[
        (0.000, 1.0, 0.3, 0.0, 0.0, 0.0, 0.0),
        (0.015, 1.0, 0.3, 0.0, 0.5, 0.0, 0.0),
        (0.045, 2.0, 0.2, 0.15, 0.4, 0.0, 0.0),
        (0.062, 3.0, 0.1, 1.0, 0.08, 0.0, 0.0),
        (0.105, 4.5, 0.1, 1.0, 0.05, 0.0, 0.0),
        (0.140, 2.0, 0.6, 0.75, 0.05, 0.0, 0.0),
        (0.158, 0.5, 3.5, 0.0, 0.0, 0.0, 0.0),
        (0.172, 0.5, 3.5, 0.0, 0.0, 0.5, 0.0),
        (0.205, 0.5, 3.5, 0.0, 0.0, 0.0, 0.0),
    ],
    vib: (0.0, 0.0),
    vib_from: 1.0,
    fric_hz: 1400.0,
    fry: 0.0,
    level: 1.0,
};

const OOF: Call = Call {
    keys: &[
        (0.000, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0),
        (0.012, 3.0, 3.1, 1.0, 0.3, 0.0, 0.0),
        (0.070, 1.0, 3.5, 0.9, 0.3, 0.0, 0.0),
        (0.170, -3.0, 4.0, 0.55, 0.35, 0.0, 0.0),
        (0.230, -4.0, 4.0, 0.12, 0.25, 0.45, 0.0),
        (0.300, -4.0, 4.0, 0.0, 0.05, 0.25, 0.0),
        (0.350, -4.0, 4.0, 0.0, 0.0, 0.0, 0.0),
    ],
    vib: (0.0, 0.0),
    vib_from: 1.0,
    fric_hz: 3000.0,
    fry: 0.1,
    level: 1.1,
};

const GRUNT: Call = Call {
    keys: &[
        (0.000, -2.0, 4.0, 0.0, 0.0, 0.0, 0.0),
        (0.030, -2.0, 3.8, 0.7, 0.35, 0.0, 0.0),
        (0.120, -1.0, 3.6, 1.0, 0.25, 0.0, 0.0),
        (0.200, -1.5, 3.4, 0.8, 0.2, 0.0, 0.0),
        (0.255, -3.5, 3.4, 0.0, 0.2, 0.0, 0.0),
        (0.300, -3.5, 3.4, 0.0, 0.0, 0.0, 0.0),
    ],
    vib: (0.0, 0.0),
    vib_from: 1.0,
    fric_hz: 1500.0,
    fry: 0.0,
    level: 1.2,
};

const WHOA: Call = Call {
    keys: &[
        (0.000, 3.0, 4.0, 0.0, 0.05, 0.0, 0.0),
        (0.050, 4.0, 4.0, 0.6, 0.08, 0.0, 0.0),
        (0.130, 8.0, 3.0, 1.0, 0.05, 0.0, 0.2),
        (0.250, 9.0, 0.0, 1.0, 0.05, 0.0, 0.2),
        (0.450, 4.0, 0.0, 0.85, 0.08, 0.0, 0.0),
        (0.600, -1.0, 0.2, 0.25, 0.08, 0.0, 0.0),
        (0.660, -2.0, 0.2, 0.0, 0.0, 0.0, 0.0),
    ],
    vib: (0.35, 6.5),
    vib_from: 0.2,
    fric_hz: 1500.0,
    fry: 0.0,
    level: 0.95,
};

const YELL: Call = Call {
    keys: &[
        (0.000, 0.0, 4.0, 0.0, 0.05, 0.0, 0.0),
        (0.040, 0.0, 3.6, 0.8, 0.05, 0.0, 0.0),
        (0.100, 1.0, 0.0, 1.0, 0.03, 0.0, 0.0),
        (0.200, 2.0, 0.0, 1.0, 0.03, 0.0, 0.0),
        // Break: up into head voice, the vowel flipping to "oo".
        (0.215, 9.0, 4.0, 0.65, 0.05, 0.0, 1.0),
        (0.330, 9.5, 4.0, 1.0, 0.03, 0.0, 1.0),
        // "h" between the hoos, back down to chest.
        (0.360, 5.0, 3.6, 0.35, 0.25, 0.0, 0.3),
        (0.400, 5.0, 4.0, 1.0, 0.03, 0.0, 0.0),
        (0.500, 6.0, 4.0, 1.0, 0.03, 0.0, 0.0),
        // Second, higher break.
        (0.515, 13.0, 4.0, 0.65, 0.05, 0.0, 1.0),
        (0.620, 13.5, 3.8, 1.0, 0.03, 0.0, 1.0),
        (0.800, 14.5, 2.0, 1.0, 0.03, 0.0, 1.0),
        (1.050, 15.5, 2.0, 0.8, 0.05, 0.0, 1.0),
        (1.180, 13.5, 2.0, 0.0, 0.05, 0.0, 1.0),
    ],
    vib: (0.45, 6.0),
    vib_from: 0.68,
    fric_hz: 1500.0,
    fry: 0.0,
    level: 0.85,
};

const CALLS: [Call; 5] = [HUP, OOF, GRUNT, WHOA, YELL];

fn call(kind: f32) -> &'static Call {
    &CALLS[(kind.round().max(0.0) as usize).min(CALLS.len() - 1)]
}

const VOICE_LEVEL: f32 = 1.1;

pub struct ExplorerVoice {
    sr: f32,
    rng: Rng,
    noise: Noise,
    osc: Oscillator,
    formant: Formant,
    tilt: OnePole,
    fric: Svf,
    air: Air,
    /// The call being spoken, and the time into it.
    kind: usize,
    t: f32,
    on: bool,
    /// Per trigger: time stretch, pitch (Hz), formant shift, loudness, brightness.
    stretch: f32,
    f0: f32,
    shift: f32,
    amp: f32,
    bright: f32,
    vowel_off: f32,
    /// Per-cycle jitter and shimmer.
    period: f32,
    shimmer: f32,
    cycle: u32,
    vib_phase: f32,
    pitch: f32,
}

impl ExplorerVoice {
    fn max_len(p: &ExplorerVoiceParams) -> f32 {
        let end = call(p.kind).keys.last().map(|k| k.0).unwrap_or(0.0);
        end * 1.1 / p.speed + 0.3
    }

    /// Interpolated keyframe at time `t` (seconds into the unstretched call).
    fn at(keys: &[Key], t: f32) -> (Key, Key, f32) {
        let k = keys.iter().position(|k| k.0 > t).unwrap_or(keys.len());
        if k == 0 {
            return (keys[0], keys[0], 0.0);
        }
        if k == keys.len() {
            return (keys[k - 1], keys[k - 1], 0.0);
        }
        let (a, b) = (keys[k - 1], keys[k]);
        (a, b, ((t - a.0) / (b.0 - a.0).max(1e-5)).clamp(0.0, 1.0))
    }
}

impl Generator for ExplorerVoice {
    type P = ExplorerVoiceParams;
    const NAME: &'static str = "explorer_voice";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A cartoony, friendly platformer hero's calls: \"hup!\" (jump), \"oof\" (hard landing), an effort grunt (climbing), \"whoa!\" (falling) and a joyful rising vine yodel. Pick the call with call/kind or a preset.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 0.7, doc: "Effort: a soft call .. a full shout (louder, higher, brighter)" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = the camera is on the hero, 1 = far off (duller, quieter)" },
        InputSpec { name: "size", default: 0.5, doc: "Character size: 0 tiny (higher, smaller head) .. 1 big (lower, bigger head)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, ExplorerVoiceParams)> {
        EXPLORER_CALLS.iter().enumerate().map(|(k, &name)| (name, ExplorerVoiceParams { kind: k as f32, ..Default::default() })).collect()
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xE7B1_0000);
        ExplorerVoice {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            osc: Oscillator::new(mix_seed(seed ^ 3)),
            formant: Formant::new(false),
            tilt: OnePole::default(),
            fric: Svf::default(),
            air: Air::default(),
            kind: 0,
            t: 0.0,
            on: false,
            stretch: 1.0,
            f0: 290.0,
            shift: 1.18,
            amp: 1.0,
            bright: 0.5,
            vowel_off: 0.0,
            period: 1.0,
            shimmer: 1.0,
            cycle: 0,
            vib_phase: 0.0,
            pitch: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ExplorerVoiceParams) {
        let (power, distance, size) = (x[0], x[1], x[2]);
        let v = p.variation;
        self.kind = (p.kind.round().max(0.0) as usize).min(CALLS.len() - 1);
        self.t = 0.0;
        self.on = true;
        self.stretch = (1.0 + 0.08 * v * self.rng.next_bipolar()) / p.speed;
        // A small character is higher with a smaller head; effort raises the pitch a little.
        let semis = (0.5 - size) * 14.0 + (power - 0.7) * 3.0 + 0.8 * v * self.rng.next_bipolar();
        self.f0 = p.pitch * (semis / 12.0).exp2();
        self.shift = p.head * ((0.5 - size) * 0.7).exp2() * (1.0 + 0.04 * v * self.rng.next_bipolar());
        self.amp = 0.3 + 0.7 * power;
        self.bright = (p.brightness + 0.4 * (power - 0.5)).clamp(0.0, 1.0);
        self.vowel_off = 0.12 * v * self.rng.next_bipolar();
        self.vib_phase = self.rng.next_f32();
        self.osc.reset(0.0);
        self.formant.reset();
        self.tilt = OnePole::default();
        self.fric.reset();
        far(&mut self.air, distance, self.sr);
        self.air.reset();
    }

    fn is_active(&self) -> bool {
        self.on
    }

    fn length(p: &ExplorerVoiceParams) -> Option<f32> {
        Some(Self::max_len(p))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &ExplorerVoiceParams, out: &mut [f32]) {
        let sr = self.sr;
        if !self.on {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let c = &CALLS[self.kind];
        let n = out.len();
        let dt = 1.0 / sr;
        let end = c.keys.last().map(|k| k.0).unwrap_or(0.0);
        // Formants for this block, interpolated between the keyframes' vowels (in log Hz).
        let tu = self.t / self.stretch;
        let (a, b, u) = Self::at(c.keys, tu + 0.5 * n as f32 * dt / self.stretch);
        let (va, vb) = (vowel((a.2 + self.vowel_off).clamp(0.0, 4.0)), vowel((b.2 + self.vowel_off).clamp(0.0, 4.0)));
        let shift = self.shift * self.pitch;
        let top = 0.42 * sr;
        let mut f = [(0.0, 0.0); MAX_FORMANTS];
        let mut levels = [0.0; MAX_FORMANTS];
        for k in 0..3 {
            let hz = va[k].0 * (vb[k].0 / va[k].0).powf(u) * shift;
            let q = va[k].1 + (vb[k].1 - va[k].1) * u;
            f[k] = (hz.clamp(60.0, top), q.max(0.7));
            levels[k] = va[k].2 + (vb[k].2 - va[k].2) * u;
            // Presence: the upper formants lifted with their frequency (a bright, clear cartoon
            // voice whose "ee" really is an "ee"; a back vowel's low F2 is left as it is).
            if k > 0 {
                levels[k] *= (hz / 1000.0).clamp(1.0, 4.0).sqrt();
            }
        }
        f[3] = ((3300.0 * shift).clamp(60.0, top), 8.0);
        levels[3] = 0.12;
        self.formant.set(&f, sr);
        let reg = a.6 + (b.6 - a.6) * u;
        // Chest voice is bright and buzzy; head voice (and a soft call) is pure.
        let tilt = hz_coef((1800.0 + 4500.0 * self.bright * (1.0 - 0.3 * reg)).min(0.45 * sr), sr);
        self.fric.set(FilterMode::BandPass, (c.fric_hz * shift).min(0.4 * sr), 0.1, sr);
        let breath = p.breath * 2.0;
        let g = p.gain * VOICE_LEVEL * c.level * self.amp;
        for o in out.iter_mut() {
            let tu = self.t / self.stretch;
            let (a, b, u) = Self::at(c.keys, tu);
            let lerp = |x: f32, y: f32| x + (y - x) * u;
            let mut semis = lerp(a.1, b.1);
            if tu > c.vib_from {
                let depth = c.vib.0 * ((tu - c.vib_from) / 0.15).min(1.0);
                self.vib_phase += c.vib.1 * dt;
                if self.vib_phase >= 1.0 {
                    self.vib_phase -= 1.0;
                }
                semis += depth * (TAU * self.vib_phase).sin();
            }
            let f0 = self.f0 * self.pitch * (semis / 12.0).exp2();
            let before = self.osc.phase;
            let s = self.osc.next(Waveform::Saw, (f0 * self.period / sr).clamp(0.0, 0.45), 0.5) * self.shimmer;
            if self.osc.phase < before {
                self.cycle = self.cycle.wrapping_add(1);
                self.period = 1.0 + 0.006 * self.rng.next_bipolar();
                let fry = if c.fry > 0.0 && self.cycle % 2 == 1 { 1.0 - c.fry } else { 1.0 };
                self.shimmer = fry * (1.0 + 0.04 * self.rng.next_bipolar());
            }
            let voiced = self.tilt.lp(s, tilt) * lerp(a.3, b.3);
            let w = self.noise.white();
            let y = self.formant.tick(voiced + w * lerp(a.4, b.4) * breath, &levels);
            let fr = self.fric.tick(w) * lerp(a.5, b.5) * 1.5;
            *o = self.air.tick(y + fr) * g;
            self.t += dt;
        }
        if self.t / self.stretch > end + 0.01 {
            self.on = false;
        }
    }
}
