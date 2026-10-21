//! Jungle creatures, for jungle platformers and adventures: a crocodile, a jaguar, a parrot and
//! a toucan's beak, a piranha frenzy.
//!
//! Fun and readable in a game first, realistic second. Where CC0 recordings exist (Freesound,
//! listed in `target/refs/jungle_creatures/*/SOURCES.tsv`) the sounds were measured on them
//! first; each submodule's docs give the numbers and say where a recording was missing.
//!
//! * [`crocodile`]: `crocodile`, a one-shot with four calls: a jaw snap (plus a water slap when
//!   `in_water`), a breathy hiss, the infrasonic bellow that makes the water dance, a tail splash.
//! * [`jaguar`]: `jaguar`, a one-shot: the "sawing" call (a series of grunting coughs, exhale and
//!   inhale alternating), a growl that roughens with `anger`, a pounce snarl.
//! * [`parrot`]: `parrot` (squawk, screech, whistle, chatter) and `toucan` (a woody double beak
//!   clack, or its croaking call).
//! * [`piranha`]: `piranha`, continuous: a frenzy of small splashes and bites, by `frenzy`.
//!
//! The voices are [`crate::generators::voice::Throat`] (the source-filter voice of `babble` and
//! the creatures) driven by [`Utter`] below; water is [`crate::dsp::Bubbles`] and, for the big
//! splashes, a whole [`crate::generators::water::Splash`].

pub mod crocodile;
pub mod jaguar;
pub mod parrot;
pub mod piranha;

use crate::blocks::{mix_seed, Reverb, SlowNoise};
use crate::generators::voice::{Shape, Throat};
use crate::math::TAU;

pub(crate) use super::animals::SETTLE;
pub use super::animals::{db, far, instance_seed, name_seed, semis};

/// A noise envelope: a soft attack into an exponential decay; hits add.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    env: f32,
    target: f32,
    ka: f32,
    kd: f32,
}

impl Hit {
    pub fn hit(&mut self, amp: f32, attack: f32, t60: f32, sr: f32) {
        self.target += amp;
        self.ka = 1.0 - (-1.0 / (attack.max(1e-4) * sr)).exp();
        self.kd = (-6.91 / (t60.max(1e-3) * sr)).exp();
    }

    #[inline]
    pub fn tick(&mut self) -> f32 {
        self.env += (self.target - self.env) * self.ka;
        self.target *= self.kd;
        self.env
    }

    pub fn idle(&self) -> bool {
        self.env < 2e-5 && self.target < 2e-5
    }

    /// Call once per block: snaps a finished envelope to exact zero.
    pub fn quiet(&mut self) {
        if self.idle() {
            self.env = 0.0;
            self.target = 0.0;
        }
    }
}

/// Events due later: (seconds to wait, kind, amplitude, a value).
#[derive(Clone, Copy, Debug)]
pub struct Due {
    q: [(f32, u8, f32, f32); 16],
    on: [bool; 16],
}

impl Default for Due {
    fn default() -> Self {
        Due {
            q: [(0.0, 0, 0.0, 0.0); 16],
            on: [false; 16],
        }
    }
}

impl Due {
    pub fn push(&mut self, wait: f32, kind: u8, amp: f32, val: f32) {
        if let Some(k) = self.on.iter().position(|o| !o) {
            self.q[k] = (wait.max(0.0), kind, amp, val);
            self.on[k] = true;
        }
    }

    /// The next event due within `dt` seconds, if any (call until `None`, then [`Due::advance`]).
    pub fn pop(&mut self, dt: f32) -> Option<(u8, f32, f32)> {
        for k in 0..16 {
            if self.on[k] && self.q[k].0 <= dt {
                self.on[k] = false;
                return Some((self.q[k].1, self.q[k].2, self.q[k].3));
            }
        }
        None
    }

    pub fn advance(&mut self, dt: f32) {
        for k in 0..16 {
            if self.on[k] {
                self.q[k].0 -= dt;
            }
        }
    }

    pub fn pending(&self) -> bool {
        self.on.iter().any(|o| *o)
    }

    pub fn clear(&mut self) {
        self.on = [false; 16];
    }
}

/// One vocal unit: a pitch contour start -> peak -> end (Hz), its length, how it swells and
/// fades, and the voice's character.
#[derive(Clone, Copy, Debug)]
pub struct Utter {
    pub hz: (f32, f32, f32),
    /// Where (0..1) the contour passes its middle point.
    pub mid: f32,
    pub dur: f32,
    /// Attack and release, seconds.
    pub attack: f32,
    pub release: f32,
    pub voiced: f32,
    pub breath: f32,
    pub shape: Shape,
    /// Chaotic pitch: random wander (fraction of the pitch) at about `chaos_hz`, as in the
    /// nonlinear, unstable voices of parrots and big cats.
    pub chaos: f32,
    pub chaos_hz: f32,
    /// Amplitude flutter: depth 0..1 at `flutter_hz` (a growl's pulsing).
    pub flutter: f32,
    pub flutter_hz: f32,
    pub gain: f32,
}

impl Default for Utter {
    fn default() -> Self {
        Utter {
            hz: (200.0, 200.0, 200.0),
            mid: 0.5,
            dur: 0.5,
            attack: 0.02,
            release: 0.1,
            voiced: 1.0,
            breath: 0.0,
            shape: Shape::default(),
            chaos: 0.0,
            chaos_hz: 30.0,
            flutter: 0.0,
            flutter_hz: 8.0,
            gain: 1.0,
        }
    }
}

/// Speaks one [`Utter`] at a time through a [`Throat`].
pub struct Voice {
    throat: Throat,
    wander: SlowNoise,
    u: Utter,
    t: f32,
    pitch: f32,
    active: bool,
    /// Last sample's level, so a new unit never starts with a step.
    fade: f32,
}

impl Voice {
    pub fn new(seed: u32, series: bool) -> Self {
        Voice {
            throat: Throat::new(mix_seed(seed), series),
            wander: SlowNoise::new(mix_seed(seed ^ 0x51)),
            u: Utter::default(),
            t: 0.0,
            pitch: 1.0,
            active: false,
            fade: 0.0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Start `u`, transposed by `pitch` (a ratio).
    pub fn start(&mut self, u: Utter, pitch: f32, sr: f32) {
        if !self.active {
            self.throat.reset();
        }
        self.u = u;
        self.pitch = pitch;
        self.t = 0.0;
        self.active = true;
        let mut s = u.shape;
        s.shift *= pitch.sqrt();
        self.throat.set(&s, sr);
    }

    /// Fill `out` (adds to it).
    pub fn render(&mut self, out: &mut [f32], sr: f32) {
        if !self.active {
            return;
        }
        let dt = 1.0 / sr;
        let u = self.u;
        let (h0, h1, h2) = u.hz;
        let rel = u.release.min(0.5 * u.dur).max(1e-3);
        let att = u.attack.min(0.5 * u.dur).max(5e-4);
        let n = out.len() as f32;
        let wander = self.wander.advance(u.chaos_hz, n * dt);
        for o in out.iter_mut() {
            let x = (self.t / u.dur).min(1.0);
            let hz = if x < u.mid {
                h0 * (h1 / h0).powf(x / u.mid.max(1e-3))
            } else {
                h1 * (h2 / h1).powf((x - u.mid) / (1.0 - u.mid).max(1e-3))
            };
            let a = if self.t < att {
                let v = self.t / att;
                v * v * (3.0 - 2.0 * v)
            } else if self.t > u.dur - rel {
                let v = ((u.dur - self.t) / rel).max(0.0);
                v * v * (3.0 - 2.0 * v)
            } else {
                1.0
            };
            let fl = if u.flutter > 0.0 {
                1.0 - u.flutter * (0.5 - 0.5 * (TAU * u.flutter_hz * self.t).cos())
            } else {
                1.0
            };
            let f0 = hz * self.pitch * (1.0 + u.chaos * wander);
            let y = self.throat.tick(f0, u.voiced, u.breath, sr);
            // Smooth the level at the very start of a unit (the previous unit may still ring).
            self.fade += (a * fl - self.fade) * 0.02;
            *o += y * self.fade * u.gain;
            self.t += dt;
        }
        if self.t >= u.dur && self.fade < 1e-4 {
            self.active = false;
            self.fade = 0.0;
        }
    }
}

/// A room that rings on after a one-shot, then fades to exact silence over its last 50 ms.
pub struct Room {
    reverb: Box<Reverb>,
    left: f32,
}

impl Room {
    pub fn new(sr: f32) -> Self {
        Room {
            reverb: Box::new(Reverb::new(sr)),
            left: 0.0,
        }
    }

    pub fn clear(&mut self) {
        self.reverb.clear();
        self.left = 0.0;
    }

    /// Adds the room to `out`; returns whether it still rings after this block.
    pub fn process(
        &mut self,
        out: &mut [f32],
        sounding: bool,
        send: f32,
        rt: f32,
        sr: f32,
    ) -> bool {
        let start = self.left;
        self.left = if sounding && send > 0.0 {
            rt
        } else {
            (self.left - out.len() as f32 / sr).max(0.0)
        };
        if send > 0.0 && (sounding || start > 0.0) {
            let (a, b) = if sounding {
                (1.0, 1.0)
            } else {
                ((start / 0.05).min(1.0), (self.left / 0.05).min(1.0))
            };
            let step = (b - a) / out.len() as f32;
            let mut fade = a;
            for o in out.iter_mut() {
                fade += step;
                *o += self.reverb.tick(*o, rt, 0.5) * send * fade;
            }
        }
        if !sounding && self.left <= 0.0 {
            self.reverb.clear();
            return false;
        }
        true
    }
}
