//! Small platformer sounds: pushing through a bush or ferns, sinking in quicksand, a bouncy
//! mushroom's "boing", and climbing a vine or a ladder.

use super::{far, instance_seed, smoothstep, wood_modes, Creak, Crunch, Rustle, Thump};
use crate::blocks::{hz_coef, mix_seed, Brown, OnePole, SlowNoise};
use crate::dsp::{size_scale, Air, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::generators::landscape::{PieceMode, Pieces};
use crate::math::{soft_clip, Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// Bush
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Walking through a bush or ferns: leaf rustle, branch swish, a twig now and then.
    BushParams / BushParamId {
        leaves: "leaves/level" = 1.0, GAIN;
        swish: "swish/level" = 0.6, GAIN;
        twigs: "twigs/per_second" = 0.8, exp(0.05, 10.0);
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Bush {
    sr: f32,
    rng: Rng,
    noise: Noise,
    rustle: Rustle,
    swish_bp: Svf,
    twig_dust: PowerDust,
    twigs: Pieces<4>,
    wood: [PieceMode; 6],
    lump: SlowNoise,
    s: [f32; 2],
}

impl Generator for Bush {
    type P = BushParams;
    const NAME: &'static str = "bush";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "Pushing through a bush or ferns: leaves rustling and branches swishing with the player's speed, and a twig snapping now and then.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.0, doc: "How fast the player moves through it, 0 still .. 1 running" },
        InputSpec { name: "size", default: 0.5, doc: "0 fine ferns and small leaves .. 1 a big leafy bush (lower, fuller)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, BushParams)> {
        vec![("Ferns", BushParams { swish: 0.3, twigs: 0.1, ..Default::default() }), ("Dry thicket", BushParams { twigs: 3.0, swish: 0.8, ..Default::default() })]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB054_0000);
        Bush {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            rustle: Rustle::new(seed ^ 3, sr),
            swish_bp: Svf::default(),
            twig_dust: PowerDust::new(seed ^ 4),
            twigs: Pieces::new(),
            wood: wood_modes(),
            lump: SlowNoise::new(seed ^ 5),
            s: [0.0, 0.5],
        }
    }

    fn snap(&mut self, x: &[f32], _p: &BushParams) {
        self.s = [x[0], x[1]];
    }

    fn block(&mut self, x: &[f32], p: &BushParams, out: &mut [f32]) {
        let sr = self.sr;
        let dt = out.len() as f32 / sr;
        let k = 1.0 - (-dt / 0.08).exp();
        self.s[0] += (x[0] - self.s[0]) * k;
        self.s[1] += (x[1] - self.s[1]) * k;
        let (speed, size) = (self.s[0], self.s[1]);
        let bright = 1.25 - 0.5 * size;
        self.rustle.tune(bright, sr);
        // Strides: the push swells and eases a couple of times a second.
        let lump = (0.8 * self.lump.advance(2.0 + 2.0 * speed, dt)).exp2();
        let act = smoothstep(0.0, 0.15, speed) * speed.sqrt() * lump;
        let rate = 1500.0 * act;
        self.swish_bp.set(FilterMode::BandPass, 700.0 * bright * (0.7 + 0.6 * speed), 0.1, sr);
        let twig_p = p.twigs * speed / sr;
        let wood = self.wood;
        let g = p.gain * 0.14;
        for o in out.iter_mut() {
            let leaves = self.rustle.tick(rate, p.leaves * (0.4 + 0.6 * act).min(1.2) * 0.5, sr);
            let swish = self.swish_bp.tick(self.noise.white()) * p.swish * act * 0.6;
            let t = self.twig_dust.tick(twig_p, 1.5);
            if t > 0.0 {
                let hz = self.rng.range(1800.0, 3500.0);
                self.twigs.spawn(0.0, hz, &wood, 0.4, 0.2 + 0.4 * t, 0.0, sr);
            }
            let (tm, _) = self.twigs.tick();
            *o = (leaves + swish + tm) * g;
        }
        self.twigs.end_block();
    }
}

// ---------------------------------------------------------------------------------------------
// Quicksand
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Quicksand or tar: suction slurps as the player struggles, slow bubbles, a thick gurgle.
    QuicksandParams / QuicksandParamId {
        slurp: "slurp/level" = 1.0, GAIN;
        slurp_hz: "slurp/hz" = 420.0, exp(100.0, 1500.0);
        bubbles: "bubbles/per_second" = 2.0, exp(0.1, 20.0);
        gurgle: "gurgle/level" = 0.5, GAIN;
        thick: "mud/thickness" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const MAX_SLURPS: usize = 4;

#[derive(Clone, Copy, Debug, Default)]
struct Slurp {
    t: f32,
    len: f32,
    hz: f32,
    amp: f32,
    on: bool,
}

pub struct Quicksand {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    slurps: [Slurp; MAX_SLURPS],
    bp: [Svf; MAX_SLURPS],
    bub: [Thump; 3],
    gurgle_lp: Svf,
    lump: SlowNoise,
    /// Seconds to the next slurp.
    next_slurp: f32,
    bubble_dust: PowerDust,
    s: [f32; 2],
}

impl Generator for Quicksand {
    type P = QuicksandParams;
    const NAME: &'static str = "quicksand";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "Sinking in quicksand or tar: suction slurps as the player struggles (deeper is lower and slower), thick bubbles and a gurgle that grows with depth.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "depth", default: 0.3, doc: "How deep the player is in, 0 ankle .. 1 up to the chest" },
        InputSpec { name: "struggle", default: 0.5, doc: "How hard the player fights it, 0 still .. 1 thrashing (more slurps)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, QuicksandParams)> {
        vec![("Tar pit", QuicksandParams { thick: 0.9, slurp_hz: 260.0, bubbles: 0.8, ..Default::default() })]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x05A2_0000);
        Quicksand {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            slurps: [Slurp::default(); MAX_SLURPS],
            bp: [Svf::default(); MAX_SLURPS],
            bub: [Thump::default(); 3],
            gurgle_lp: Svf::default(),
            lump: SlowNoise::new(seed ^ 3),
            next_slurp: 0.2,
            bubble_dust: PowerDust::new(seed ^ 5),
            s: [0.3, 0.5],
        }
    }

    fn snap(&mut self, x: &[f32], _p: &QuicksandParams) {
        self.s = [x[0], x[1]];
    }

    fn block(&mut self, x: &[f32], p: &QuicksandParams, out: &mut [f32]) {
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        let k = 1.0 - (-dt / 0.1).exp();
        self.s[0] += (x[0] - self.s[0]) * k;
        self.s[1] += (x[1] - self.s[1]) * k;
        let (depth, struggle) = (self.s[0], self.s[1]);
        // A slurp: a suction cavity whose resonance falls as the mud closes over the leg.
        // Struggling legs pull in a loose rhythm, not at random: each gap is 0.5-1.5 times the
        // mean, so thrashing is never caught in a lull and stillness never in a flurry. A
        // sudden struggle cuts short a long wait.
        let slurp_rate = (0.3 + 5.0 * struggle) * (0.6 + 0.4 * depth);
        self.next_slurp = self.next_slurp.min(1.5 / slurp_rate) - dt;
        if self.next_slurp <= 0.0 {
            self.next_slurp += self.rng.range(0.5, 1.5) / slurp_rate;
            if let Some(s) = self.slurps.iter_mut().find(|s| !s.on) {
                let len = (0.12 + 0.2 * p.thick + 0.1 * depth) * self.rng.range(0.7, 1.3);
                *s = Slurp { t: 0.0, len, hz: p.slurp_hz * (1.0 - 0.45 * depth) * self.rng.range(0.8, 1.25), amp: 0.4 + 0.6 * struggle, on: true };
            }
        }
        for (s, f) in self.slurps.iter_mut().zip(self.bp.iter_mut()) {
            if s.on {
                let u = (s.t / s.len).min(1.0);
                f.set(FilterMode::BandPass, s.hz * (1.6 - 1.1 * u), 0.85, sr);
            }
        }
        let bub_p = p.bubbles * (0.3 + 0.7 * depth) * dt;
        let b = self.bubble_dust.tick(bub_p, 1.5);
        if b > 0.0 {
            let k = (self.rng.next_u32() % 3) as usize;
            let hz = self.rng.range(90.0, 220.0) * (1.0 - 0.4 * p.thick);
            // A bubble's cavity rises in pitch as it opens.
            self.bub[k].hit(0.15 + 0.3 * b, hz, hz * 1.8, 0.12 + 0.15 * p.thick, sr);
        }
        self.gurgle_lp.set(FilterMode::LowPass, 180.0 * (1.0 - 0.4 * p.thick), 0.3, sr);
        let lump = (0.6 * self.lump.advance(1.5, dt)).exp2();
        let gurgle = p.gurgle * (0.2 + 0.8 * depth) * lump * 0.5;
        let g = p.gain * 0.56;
        for i in 0..n {
            let w = self.noise.white();
            let mut y = 0.0;
            for (s, f) in self.slurps.iter_mut().zip(self.bp.iter_mut()) {
                if !s.on {
                    continue;
                }
                let u = s.t / s.len;
                let env = if u < 0.15 { u / 0.15 } else { ((1.0 - u) / 0.85).max(0.0).powf(1.5) };
                y += f.tick(w) * env * s.amp * p.slurp * 2.5;
                s.t += 1.0 / sr;
                if s.t >= s.len {
                    s.on = false;
                    f.reset();
                }
            }
            let _ = i;
            let bub: f32 = self.bub.iter_mut().map(|b| b.tick(sr)).sum();
            let gl = self.gurgle_lp.tick(self.brown.tick(w)) * gurgle * 3.0;
            // Thick mud does not spike: the suction peaks round off.
            out[i] = soft_clip((y + bub + gl) * 0.8) * 1.25 * g;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Mushroom
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A bouncy mushroom or leaf: a rubbery "boing" with a wobbling spring tone.
    MushroomParams / MushroomParamId {
        hz: "boing/hz" = 180.0, exp(50.0, 800.0);
        bend: "boing/bend" = 0.6, UNIT;
        wobble: "boing/wobble" = 0.5, UNIT;
        ring: "boing/ring_s" = 0.6, exp(0.1, 2.0);
        thud: "thud/level" = 0.6, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Mushroom {
    sr: f32,
    rng: Rng,
    thud: Thump,
    slap: Crunch,
    noise: Noise,
    air: Air,
    t: f32,
    phase: f32,
    mod_phase: f32,
    hz: f32,
    amp: f32,
    ring: f32,
    pitch: f32,
}

impl Generator for Mushroom {
    type P = MushroomParams;
    const NAME: &'static str = "mushroom";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A bouncy mushroom or springy leaf: a soft thud and a cartoony rubbery \"boing\" whose pitch springs up and wobbles as it settles.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "How hard the player lands on it: level, how far the pitch springs" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 far off" },
        InputSpec { name: "size", default: 0.5, doc: "0 a little cap .. 1 a giant mushroom (lower, longer)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, MushroomParams)> {
        vec![("Giant cap", MushroomParams { hz: 110.0, ring: 0.9, ..Default::default() }), ("Springy leaf", MushroomParams { hz: 320.0, wobble: 0.8, ring: 0.35, thud: 0.3, ..Default::default() })]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB016_0000);
        Mushroom { sr, rng: Rng::new(mix_seed(seed ^ 1)), thud: Thump::default(), slap: Crunch::default(), noise: Noise::new(mix_seed(seed ^ 2)), air: Air::default(), t: -1.0, phase: 0.0, mod_phase: 0.0, hz: 180.0, amp: 1.0, ring: 0.6, pitch: 1.0 }
    }

    fn trigger(&mut self, x: &[f32], p: &MushroomParams) {
        let (power, distance, size) = (x[0], x[1], x[2]);
        let scale = size_scale(size).sqrt();
        self.hz = p.hz / scale * (1.0 + 0.08 * p.variation * self.rng.next_bipolar()) * (0.85 + 0.3 * power);
        self.amp = 0.35 + 0.65 * power;
        self.ring = p.ring * scale.sqrt();
        self.t = 0.0;
        self.phase = 0.0;
        self.mod_phase = 0.0;
        self.thud.hit(self.amp * p.thud * 0.6, 120.0 / scale * self.pitch, 60.0 / scale * self.pitch, 0.15, self.sr);
        // The cap's skin slapping the feet: a short, bright rubbery smack.
        self.slap.hit(self.amp * 0.5, 0.03, 5000.0 * self.pitch, self.sr);
        far(&mut self.air, distance, self.sr);
        self.air.reset();
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &MushroomParams) -> Option<f32> {
        Some(p.ring * 2.0f32.sqrt() * 1.0 + 0.3)
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &MushroomParams, out: &mut [f32]) {
        let sr = self.sr;
        if self.t < 0.0 {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let dt = 1.0 / sr;
        let g = p.gain * 0.7 * self.amp;
        for o in out.iter_mut() {
            let t = self.t;
            // The spring: pitch flicks up and falls back, then wobbles as it settles.
            let flick = 1.0 + p.bend * 0.9 * (-t / 0.035).exp();
            let wob = 1.0 + p.wobble * 0.12 * (TAU * self.mod_phase).sin() * (-t / (0.4 * self.ring)).exp();
            let f = self.hz * self.pitch * flick * wob;
            self.mod_phase = (self.mod_phase + 11.0 * dt).fract();
            self.phase = (self.phase + f * dt).fract();
            let ph = TAU * self.phase;
            // A little FM gives the rubbery twang; it mellows as the boing dies.
            let decay = (-6.91 * t / self.ring).exp();
            let env = (t / 0.004).min(1.0) * decay;
            let y = (ph + 0.9 * decay * ph.sin()).sin() * env * 0.6;
            let w = self.noise.white();
            *o = self.air.tick(y + self.thud.tick(sr) + self.slap.tick(w)) * g;
            self.t += dt;
        }
        if self.t > self.ring && !self.thud.active() {
            self.t = -1.0;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Climb
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Climbing a vine or a ladder: a grab per hand and foot, leaves or wood, a creak.
    ClimbParams / ClimbParamId {
        grabs: "climb/grabs_per_s" = 4.0, exp(1.0, 10.0);
        leaves: "leaves/level" = 0.8, GAIN;
        knock: "wood/level" = 0.8, GAIN;
        creak: "creak/level" = 0.5, GAIN;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Climb {
    sr: f32,
    rng: Rng,
    noise: Noise,
    rustle: Rustle,
    creak: Creak,
    wood: Pieces<6>,
    modes: [PieceMode; 6],
    cloth: OnePole,
    cloth_bp: Svf,
    phase: f32,
    burst: f32,
    burst_k: f32,
    strain: f32,
    s: [f32; 2],
}

impl Generator for Climb {
    type P = ClimbParams;
    const NAME: &'static str = "climb";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "Climbing a vine or a ladder: each grab rustles leaves (vine) or knocks a wooden rung (ladder), with a little creak as it takes the weight and the swish of clothes.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.0, doc: "Climbing speed, 0 hanging .. 1 scrambling up" },
        InputSpec { name: "surface", default: 0.0, doc: "0 a leafy vine .. 1 a wooden ladder" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, ClimbParams)> {
        vec![("Ladder", ClimbParams { leaves: 0.2, knock: 1.0, ..Default::default() })]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xC1B0_0000);
        Climb {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            rustle: Rustle::new(seed ^ 3, sr),
            creak: Creak::new(seed ^ 4),
            wood: Pieces::new(),
            modes: wood_modes(),
            cloth: OnePole::default(),
            cloth_bp: Svf::default(),
            phase: 0.9,
            burst: 0.0,
            burst_k: (-6.91 / (0.25 * sr)).exp(),
            strain: 0.0,
            s: [0.0, 0.0],
        }
    }

    fn snap(&mut self, x: &[f32], _p: &ClimbParams) {
        self.s = [x[0], x[1]];
    }

    fn block(&mut self, x: &[f32], p: &ClimbParams, out: &mut [f32]) {
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        let k = 1.0 - (-dt / 0.05).exp();
        self.s[0] += (x[0] - self.s[0]) * k;
        self.s[1] += (x[1] - self.s[1]) * k;
        let (speed, ladder) = (self.s[0], self.s[1]);
        self.creak.tune(380.0 - 120.0 * ladder, 0.05, sr);
        self.cloth_bp.set(FilterMode::BandPass, 1500.0, 0.05, sr);
        let modes = self.modes;
        if speed > 0.03 {
            self.phase += p.grabs * (0.4 + 0.6 * speed) * dt * (1.0 + 0.15 * self.rng.next_bipolar());
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let a = 0.4 + 0.6 * speed * self.rng.range(0.7, 1.0);
                self.burst = (self.burst + a * (1.0 - ladder)).min(1.5);
                if ladder > 0.05 {
                    let hz = 900.0 * self.rng.range(0.85, 1.15);
                    self.wood.spawn(0.0, hz, &modes, 0.6, a * ladder * p.knock * 0.6, 0.0, sr);
                }
                self.strain = (self.strain + a).min(1.2);
            }
        }
        let cloth_coef = hz_coef(8.0, sr);
        let g = p.gain * 0.5;
        for o in out.iter_mut() {
            let rust = self.rustle.tick(800.0 * self.burst.min(1.0), p.leaves * self.burst.min(1.0) * 0.6, sr);
            self.burst *= self.burst_k;
            let c = self.creak.tick(25.0 + 20.0 * self.strain, p.creak * 0.3 * smoothstep(0.1, 0.6, self.strain), 0.5, 0.3, sr);
            self.strain *= 0.99993;
            let (wm, _) = self.wood.tick();
            let act = self.cloth.lp(speed, cloth_coef);
            let cloth = self.cloth_bp.tick(self.noise.white()) * act * 0.05;
            *o = (rust + c + wm + cloth) * g;
        }
        self.wood.end_block();
        self.creak.end_block();
        if self.burst < 1e-5 {
            self.burst = 0.0;
        }
    }
}
