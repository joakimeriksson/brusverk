//! Temple trap events: a pressure plate's stone clunk, a dart trap (blowpipe puff, whoosh, thunk
//! into wood with the dart quivering), spikes springing out (snap and rattle), and the temple
//! starting to collapse (deep rumble, dust and falling debris from the rockslide's stone pieces).
//!
//! Measured on CC0 recordings: a blowpipe (loudernoises 334168) is a low "pff" (loudest at
//! 125-250 Hz, log-centroid 190 Hz) more than a hiss; a dart trap's hit (jacobo1304 866990) is
//! bright and short (log-centroid 2.8 kHz).

use super::{far, instance_seed, metal_modes, wood_modes, Crunch, Thump};
use crate::blocks::{hz_coef, mix_seed, Brown, OnePole, SlowNoise, BLOCK};
use crate::dsp::{size_scale, Air, PowerDust};
use crate::filter::{FilterMode, Svf};
use crate::generators::landscape::{ms_to_lr, stone_modes, PieceMode, Pieces};
use crate::math::{soft_clip, Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, int, lin, ParamKind, GAIN, UNIT};

const EVENT_INPUTS: &[InputSpec] = &[
    InputSpec { name: "power", default: 1.0, doc: "How hard: a light touch .. full force (level, brightness)" },
    InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 far off (duller, quieter)" },
    InputSpec { name: "size", default: 0.5, doc: "0 small .. 1 huge (lower, longer)" },
];

/// A thump that waits before it lands.
#[derive(Clone, Copy, Debug, Default)]
struct Later {
    wait: i32,
    amp: f32,
    hz: f32,
    to: f32,
    t60: f32,
}

impl Later {
    fn at(delay: f32, amp: f32, hz: f32, to: f32, t60: f32, sr: f32) -> Self {
        Later { wait: (delay * sr) as i32 + 1, amp, hz, to, t60 }
    }

    #[inline]
    fn tick(&mut self, th: &mut Thump, sr: f32) {
        if self.wait > 0 {
            self.wait -= 1;
            if self.wait == 0 {
                th.hit(self.amp, self.hz, self.to, self.t60, sr);
            }
        }
    }
}

/// A crunch (noise burst) that waits before it starts.
#[derive(Clone, Copy, Debug, Default)]
struct LaterCrunch {
    wait: i32,
    amp: f32,
    t60: f32,
    hz: f32,
}

impl LaterCrunch {
    fn at(delay: f32, amp: f32, t60: f32, hz: f32, sr: f32) -> Self {
        LaterCrunch { wait: (delay * sr) as i32 + 1, amp, t60, hz }
    }

    #[inline]
    fn tick(&mut self, c: &mut Crunch, sr: f32) {
        if self.wait > 0 {
            self.wait -= 1;
            if self.wait == 0 {
                c.hit(self.amp, self.t60, self.hz, sr);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pressure plate
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A stone pressure plate: the click of stone on stone, the clunk as it bottoms, a latch.
    PressurePlateParams / PressurePlateParamId {
        click: "click/level" = 0.8, GAIN;
        clunk: "clunk/level" = 1.0, GAIN;
        sink: "clunk/delay_s" = 0.045, lin(0.01, 0.2);
        stone_hz: "stone/hz" = 700.0, exp(150.0, 3000.0);
        latch: "latch/level" = 0.4, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const PLATE_LEVEL: f32 = 0.9;

pub struct PressurePlate {
    sr: f32,
    rng: Rng,
    noise: Noise,
    rocks: Pieces<8>,
    stone: [PieceMode; 6],
    thump: Thump,
    later: Later,
    crunch: Crunch,
    later_crunch: LaterCrunch,
    air: Air,
    t: f32,
    end: f32,
    pitch: f32,
}

impl Generator for PressurePlate {
    type P = PressurePlateParams;
    const NAME: &'static str = "pressure_plate";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A stone pressure plate: the click of stone on stone, a heavy clunk as it sinks and bottoms out, and the latch of the mechanism below.";
    const INPUTS: &'static [InputSpec] = EVENT_INPUTS;
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, PressurePlateParams)> {
        vec![
            ("Big slab", PressurePlateParams { stone_hz: 450.0, sink: 0.08, clunk: 1.2, ..Default::default() }),
            ("Small tile", PressurePlateParams { stone_hz: 1100.0, sink: 0.025, clunk: 0.7, latch: 0.7, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x91A7_0000);
        PressurePlate {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            rocks: Pieces::new(),
            stone: stone_modes(),
            thump: Thump::default(),
            later: Later::default(),
            crunch: Crunch::default(),
            later_crunch: LaterCrunch::default(),
            air: Air::default(),
            t: -1.0,
            end: 0.0,
            pitch: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &PressurePlateParams) {
        let sr = self.sr;
        let (power, distance, size) = (x[0], x[1], x[2]);
        let v = p.variation;
        let scale = size_scale(size).sqrt() / self.pitch;
        let a = 0.35 + 0.65 * power;
        let hz = p.stone_hz / scale * (1.0 + 0.12 * v * self.rng.next_bipolar());
        let stone = self.stone;
        // The click: the plate's edge knocks its frame.
        self.rocks.spawn(0.0, hz * 1.6, &stone, 0.35, a * p.click * 0.45, 0.0, sr);
        self.crunch.hit(a * p.click * 0.25, 0.006, 5000.0 * self.pitch, sr);
        // The clunk: it bottoms out, low and heavy.
        let sink = p.sink * scale.sqrt() * (1.0 + 0.2 * v * self.rng.next_bipolar());
        self.rocks.spawn(sink, hz * 0.5, &stone, 0.8, a * p.clunk * 0.6, 0.0, sr);
        self.rocks.spawn(sink + 0.003, hz * 0.37, &stone, 0.9, a * p.clunk * 0.35, 0.0, sr);
        self.later = Later::at(sink, a * p.clunk * 0.8, 130.0 / scale, 65.0 / scale, 0.22 * scale, sr);
        self.later_crunch = LaterCrunch::at(sink, a * p.clunk * 0.3, 0.02, 1800.0 * self.pitch, sr);
        // The latch below: two small clicks.
        let l = sink + 0.07 + 0.05 * self.rng.next_f32();
        self.rocks.spawn(l, hz * 2.4, &stone, 0.25, a * p.latch * 0.25, 0.0, sr);
        self.rocks.spawn(l + 0.03 + 0.02 * self.rng.next_f32(), hz * 2.1, &stone, 0.25, a * p.latch * 0.15, 0.0, sr);
        far(&mut self.air, distance, sr);
        self.air.reset();
        self.t = 0.0;
        self.end = l + 0.08;
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &PressurePlateParams) -> Option<f32> {
        Some(p.sink * 2.0 * 1.2 + 1.6)
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &PressurePlateParams, out: &mut [f32]) {
        let sr = self.sr;
        if self.t < 0.0 {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let g = p.gain * PLATE_LEVEL;
        for o in out.iter_mut() {
            self.later.tick(&mut self.thump, sr);
            self.later_crunch.tick(&mut self.crunch, sr);
            let w = self.noise.white();
            let (m, _) = self.rocks.tick();
            let y = soft_clip(m + self.thump.tick(sr) + self.crunch.tick(w));
            *o = self.air.tick(y) * g;
        }
        self.rocks.end_block();
        self.t += out.len() as f32 / sr;
        if self.t > self.end && !self.rocks.active() && !self.thump.active() {
            self.t = -1.0;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Dart trap
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A dart trap: a blowpipe puff in the wall, the dart's whoosh, a thunk into wood.
    DartTrapParams / DartTrapParamId {
        count: "darts/count" = 1.0, int(1, 5);
        spacing: "darts/spacing_s" = 0.09, lin(0.03, 0.4);
        puff: "puff/level" = 0.8, GAIN;
        puff_hz: "puff/hz" = 200.0, exp(80.0, 800.0);
        whoosh: "whoosh/level" = 0.6, GAIN;
        thunk: "thunk/level" = 1.0, GAIN;
        wood_hz: "thunk/wood_hz" = 1300.0, exp(300.0, 4000.0);
        quiver: "thunk/quiver" = 0.5, GAIN;
        variation: "shape/variation" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const DART_LEVEL: f32 = 0.65;
const MAX_DARTS: usize = 5;

#[derive(Clone, Copy, Debug, Default)]
struct Dart {
    /// Seconds from the trigger to firing and to landing; level, pitch factor, place.
    fire: f32,
    land: f32,
    amp: f32,
    hz: f32,
    pan: f32,
    landed: bool,
    fired: bool,
}

pub struct DartTrap {
    sr: f32,
    rng: Rng,
    noise: Noise,
    darts: [Dart; MAX_DARTS],
    n: usize,
    puff_env: f32,
    puff_k: f32,
    puff_bp: Svf,
    puff_lp: [OnePole; 2],
    whoosh_bp: Svf,
    wood: Pieces<10>,
    wood_modes: [PieceMode; 6],
    crunch: Crunch,
    quiver: Thump,
    quiver_lfo: f32,
    air: Air,
    t: f32,
    end: f32,
    pitch: f32,
    flight: f32,
}

impl Generator for DartTrap {
    type P = DartTrapParams;
    const NAME: &'static str = "dart_trap";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "A dart trap: a blowpipe puff from the wall, the dart's whoosh past, and a thunk into wood with the dart quivering. darts/count fires a volley.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "How hard it fires: level and speed" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 far off (duller, quieter)" },
        InputSpec { name: "flight", default: 0.4, doc: "Time in the air before it hits: 0 point blank (~0.06 s) .. 1 across the room (~0.5 s)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, DartTrapParams)> {
        vec![
            ("Volley", DartTrapParams { count: 4.0, spacing: 0.08, ..Default::default() }),
            ("Into stone", DartTrapParams { wood_hz: 2600.0, quiver: 0.0, thunk: 0.7, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xDA27_0000);
        DartTrap {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            darts: [Dart::default(); MAX_DARTS],
            n: 0,
            puff_env: 0.0,
            puff_k: 0.0,
            puff_bp: Svf::default(),
            puff_lp: [OnePole::default(); 2],
            whoosh_bp: Svf::default(),
            wood: Pieces::new(),
            wood_modes: wood_modes(),
            crunch: Crunch::default(),
            quiver: Thump::default(),
            quiver_lfo: 0.0,
            air: Air::default(),
            t: -1.0,
            end: 0.0,
            pitch: 1.0,
            flight: 0.4,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &DartTrapParams) {
        let (power, distance, flight) = (x[0], x[1], x[2]);
        let v = p.variation;
        self.n = (p.count.round() as usize).clamp(1, MAX_DARTS);
        self.flight = flight;
        let air_time = (0.06 + 0.44 * flight) * (1.15 - 0.3 * power);
        for k in 0..self.n {
            let fire = k as f32 * p.spacing * (1.0 + 0.3 * v * self.rng.next_bipolar()).max(0.3);
            self.darts[k] = Dart {
                fire,
                land: fire + air_time * (1.0 + 0.1 * v * self.rng.next_bipolar()),
                amp: (0.35 + 0.65 * power) * (1.0 - 0.15 * v * self.rng.next_f32()),
                hz: 1.0 + 0.15 * v * self.rng.next_bipolar(),
                pan: if self.n > 1 { 0.6 * self.rng.next_bipolar() } else { 0.0 },
                landed: false,
                fired: false,
            };
        }
        far(&mut self.air, distance, self.sr);
        self.air.reset();
        self.t = 0.0;
        self.end = self.darts[..self.n].iter().map(|d| d.land).fold(0.0, f32::max) + 0.05;
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &DartTrapParams) -> Option<f32> {
        // The last dart lands by 0.63 s after it fires (no flight is longer); then the wood rings
        // out (and the dart quivers), and the peak meter settles.
        Some((p.count - 1.0) * p.spacing * 1.3 + 0.63 + if p.quiver > 0.0 { 0.8 } else { 0.4 } + 0.25)
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &DartTrapParams, out: &mut [f32]) {
        let sr = self.sr;
        if self.t < 0.0 {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let n = out.len();
        let dt = n as f32 / sr;
        let t0 = self.t;
        for k in 0..self.n {
            let d = self.darts[k];
            if !d.fired && d.fire <= t0 {
                self.darts[k].fired = true;
                self.puff_env += d.amp * p.puff;
                self.puff_k = (-6.91 / (0.07 * sr)).exp();
            }
            if !d.landed && d.land <= t0 {
                self.darts[k].landed = true;
                let hz = p.wood_hz * d.hz * self.pitch;
                let wm = self.wood_modes;
                self.wood.spawn(0.0, hz, &wm, 0.5, d.amp * p.thunk * 0.7, d.pan, sr);
                self.wood.spawn(0.0, hz * 0.45, &wm, 0.7, d.amp * p.thunk * 0.35, d.pan, sr);
                self.crunch.hit(d.amp * p.thunk * 0.35, 0.005, 6000.0 * self.pitch, sr);
                if p.quiver > 0.0 {
                    self.quiver.hit(d.amp * p.quiver * 0.25, 260.0 * self.pitch * d.hz, 180.0 * self.pitch * d.hz, 0.4, sr);
                }
            }
        }
        // The pipe's air column: a resonant low-pass (no high skirt, unlike a band-pass).
        self.puff_bp.set(FilterMode::LowPass, p.puff_hz * 1.3 * self.pitch, 0.6, sr);
        // A blowpipe is a low "pff" (measured loudest at 125-250 Hz), not a hiss: the breath
        // noise is low-passed twice.
        let puff_lp = hz_coef(600.0 * self.pitch, sr);
        // Whoosh: the dart's air, swelling as it comes, falling in pitch as it passes and hits.
        let (mut wl, mut wf) = (0.0, 0.0f32);
        let tm = t0 + 0.5 * dt;
        for d in self.darts[..self.n].iter() {
            // The dart leaves the pipe ~15 ms after the puff; its whoosh starts there.
            let start = d.fire + 0.02;
            if tm > start && tm < d.land + 0.02 {
                let u = ((tm - start) / (d.land - start).max(0.01)).min(1.0);
                wl += (u * 2.0).min(1.0) * (1.0 - 0.5 * u) * d.amp;
                wf = wf.max(2600.0 - 1400.0 * u);
            }
        }
        self.whoosh_bp.set(FilterMode::BandPass, (wf.max(800.0) * self.pitch).min(0.4 * sr), 0.2, sr);
        let whoosh = p.whoosh * 0.6 * wl * (1.0 - 0.5 * self.flight);
        let g = p.gain * DART_LEVEL;
        let qrate = 22.0 / sr;
        for o in out.iter_mut() {
            let w = self.noise.white();
            let breath = self.puff_lp[0].lp(w, puff_lp);
            let puff = (self.puff_bp.tick(w) * 0.9 + self.puff_lp[1].lp(breath, puff_lp) * 1.6) * self.puff_env;
            self.puff_env *= self.puff_k;
            let wh = self.whoosh_bp.tick(w) * whoosh;
            let (m, _) = self.wood.tick();
            self.quiver_lfo = (self.quiver_lfo + qrate).fract();
            let q = self.quiver.tick(sr) * (0.6 + 0.4 * (TAU * self.quiver_lfo).sin());
            *o = self.air.tick(puff + wh + m + self.crunch.tick(w) + q) * g;
        }
        if self.puff_env < 1e-6 {
            self.puff_env = 0.0;
        }
        self.wood.end_block();
        self.t += dt;
        if self.t > self.end && self.puff_env == 0.0 && !self.wood.active() && !self.quiver.active() {
            self.t = -1.0;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Spikes
// ---------------------------------------------------------------------------------------------

/// Spike materials, in `spikes/material` order.
pub const SPIKE_MATERIALS: [&str; 2] = ["metal", "wood"];

model_params! {
    /// Spikes springing out: a snap and the rattle of the spikes settling in their sockets.
    SpikesParams / SpikesParamId {
        material: "spikes/material" = 0.0, ParamKind::Enum(&SPIKE_MATERIALS);
        hz: "spikes/hz" = 1100.0, exp(200.0, 4000.0);
        snap: "snap/level" = 1.0, GAIN;
        shing: "snap/slide" = 0.5, GAIN;
        rattle: "rattle/level" = 0.6, GAIN;
        rattles: "rattle/count" = 5.0, int(0, 10);
        variation: "shape/variation" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const SPIKES_LEVEL: f32 = 0.48;

pub struct Spikes {
    sr: f32,
    rng: Rng,
    noise: Noise,
    pieces: Pieces<12>,
    thump: Thump,
    crunch: Crunch,
    slide: Crunch,
    slide_bp: Svf,
    air: Air,
    t: f32,
    end: f32,
    pitch: f32,
}

impl Generator for Spikes {
    type P = SpikesParams;
    const NAME: &'static str = "spikes";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "Spikes springing out of the floor: the slide and snap of metal (or wood) and the rattle of the spikes settling in their sockets.";
    const INPUTS: &'static [InputSpec] = EVENT_INPUTS;
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, SpikesParams)> {
        vec![
            ("Wooden stakes", SpikesParams { material: 1.0, hz: 650.0, shing: 0.2, rattles: 5.0, ..Default::default() }),
            ("Iron row", SpikesParams { hz: 800.0, rattles: 8.0, rattle: 0.8, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5B1C_0000);
        Spikes {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            pieces: Pieces::new(),
            thump: Thump::default(),
            crunch: Crunch::default(),
            slide: Crunch::default(),
            slide_bp: Svf::default(),
            air: Air::default(),
            t: -1.0,
            end: 0.0,
            pitch: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &SpikesParams) {
        let sr = self.sr;
        let (power, distance, size) = (x[0], x[1], x[2]);
        let v = p.variation;
        let scale = size_scale(size).sqrt() / self.pitch;
        let a = 0.35 + 0.65 * power;
        let metal = p.material < 0.5;
        let modes = if metal { metal_modes() } else { wood_modes() };
        let hz = p.hz / scale * (1.0 + 0.1 * v * self.rng.next_bipolar());
        // The snap: the spikes hit their stops together.
        self.pieces.spawn(0.0, hz, &modes, 0.4, a * p.snap * 0.5, 0.0, sr);
        self.pieces.spawn(0.002, hz * 1.13, &modes, 0.35, a * p.snap * 0.3, 0.3, sr);
        self.pieces.spawn(0.004, hz * 0.89, &modes, 0.35, a * p.snap * 0.3, -0.3, sr);
        self.crunch.hit(a * p.snap * 0.4, 0.004, 7000.0 * self.pitch, sr);
        self.slide.hit(a * p.shing * 0.25, 0.05, 9000.0 * self.pitch, sr);
        self.slide_bp.set(FilterMode::BandPass, (if metal { 4500.0 } else { 2000.0 } * self.pitch).min(0.4 * sr), 0.3, sr);
        self.thump.hit(a * p.snap * 0.35, 140.0 / scale, 80.0 / scale, 0.12, sr);
        // The rattle: the spikes wobble in their sockets, faster and smaller as they settle.
        let mut t = 0.03 + 0.01 * self.rng.next_f32();
        let mut gap = 0.035;
        let mut amp = a * p.rattle * 0.5;
        for _ in 0..(p.rattles.round() as usize) {
            let pan = 0.6 * self.rng.next_bipolar();
            let h = hz * self.rng.range(0.9, 1.4);
            self.pieces.spawn(t, h, &modes, if metal { 0.3 } else { 0.6 }, amp * self.rng.range(0.6, 1.0), pan, sr);
            t += gap * self.rng.range(0.7, 1.3);
            gap *= 0.85;
            amp *= 0.8;
        }
        far(&mut self.air, distance, sr);
        self.air.reset();
        self.t = 0.0;
        self.end = t + 0.05;
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &SpikesParams) -> Option<f32> {
        Some(if p.material < 0.5 { 0.6 } else { 0.5 } + 0.03 * p.rattles)
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &SpikesParams, out: &mut [f32]) {
        let sr = self.sr;
        if self.t < 0.0 {
            out.iter_mut().for_each(|s| *s = 0.0);
            return;
        }
        let g = p.gain * SPIKES_LEVEL;
        for o in out.iter_mut() {
            let w = self.noise.white();
            let (m, _) = self.pieces.tick();
            let s = self.slide_bp.tick(self.slide.tick(w)) * 3.0;
            *o = self.air.tick(m + self.crunch.tick(w) + s + self.thump.tick(sr)) * g;
        }
        self.pieces.end_block();
        self.t += out.len() as f32 / sr;
        if self.t > self.end && !self.pieces.active() && !self.thump.active() {
            self.t = -1.0;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Temple collapse
// ---------------------------------------------------------------------------------------------

model_params! {
    /// The temple caving in: deep rumble, cracking stone, falling blocks and debris, dust.
    CollapseParams / CollapseParamId {
        rumble: "rumble/level" = 1.0, GAIN;
        rumble_hz: "rumble/hz" = 90.0, exp(30.0, 400.0);
        cracks: "cracks/per_second" = 3.0, exp(0.3, 30.0);
        blocks: "blocks/level" = 1.0, GAIN;
        debris: "debris/per_second" = 25.0, exp(1.0, 200.0);
        dust: "dust/level" = 0.4, GAIN;
        width: "space/width" = 0.8, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const COLLAPSE_LEVEL: f32 = 0.32;

pub struct Collapse {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    rumble_lp: [Svf; 2],
    sub_lp: [OnePole; 2],
    surge: SlowNoise,
    crack_dust: PowerDust,
    debris_dust: PowerDust,
    blocks: Pieces<8>,
    debris: Pieces<16>,
    stone: [PieceMode; 6],
    thump: Thump,
    crunch: Crunch,
    dust_bp: Svf,
    dust_env: OnePole,
    air: Air,
    s: [f32; 2],
}

impl Generator for Collapse {
    type P = CollapseParams;
    const NAME: &'static str = "temple_collapse";
    const CATEGORY: &'static str = "platformer";
    const DOC: &'static str = "The temple starting to collapse: a deep surging rumble, stone cracking, blocks falling with a thud, debris (the rockslide's stone pieces) and trickling dust. Ramp `intensity` up as the escape gets frantic.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "intensity", default: 0.5, doc: "0 a first tremor .. 1 everything coming down" },
        InputSpec { name: "distance", default: 0.0, doc: "0 inside it .. 1 from outside, far off" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, CollapseParams)> {
        vec![
            ("Tremor", CollapseParams { cracks: 1.0, debris: 6.0, blocks: 0.5, dust: 0.6, ..Default::default() }),
            ("Cave-in", CollapseParams { cracks: 8.0, debris: 60.0, rumble_hz: 70.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xC011_0000);
        Collapse {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            rumble_lp: [Svf::default(); 2],
            sub_lp: [OnePole::default(); 2],
            surge: SlowNoise::new(seed ^ 3),
            crack_dust: PowerDust::new(seed ^ 4),
            debris_dust: PowerDust::new(seed ^ 5),
            blocks: Pieces::new(),
            debris: Pieces::new(),
            stone: stone_modes(),
            thump: Thump::default(),
            crunch: Crunch::default(),
            dust_bp: Svf::default(),
            dust_env: OnePole::default(),
            air: Air::default(),
            s: [0.5, 0.0],
        }
    }

    fn snap(&mut self, x: &[f32], _p: &CollapseParams) {
        self.s = [x[0], x[1]];
    }

    fn block(&mut self, x: &[f32], p: &CollapseParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &CollapseParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        ms_to_lr(left, right);
    }
}

impl Collapse {
    fn render(&mut self, x: &[f32], p: &CollapseParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let k = 1.0 - (-dt / 0.3).exp();
        let i0 = self.s[0];
        self.s[0] += (x[0] - self.s[0]) * k;
        self.s[1] += (x[1] - self.s[1]) * k;
        let (it, distance) = (self.s[0], self.s[1]);
        let surge = (0.9 * self.surge.advance(0.7, dt)).exp2();
        for f in self.rumble_lp.iter_mut() {
            f.set(FilterMode::LowPass, p.rumble_hz * (0.7 + 0.6 * it), 0.2, sr);
        }
        self.dust_bp.set(FilterMode::BandPass, 2800.0, 0.05, sr);
        self.air.set(distance, 16000.0, 500.0, 1.0 - 0.7 * distance, sr);
        let sub_coef = hz_coef(35.0, sr);
        let crack_p = p.cracks * (0.2 + 0.8 * it) * it * surge / sr;
        let debris_p = (p.debris * it * it * surge / sr).min(0.3);
        let stone = self.stone;
        let g = p.gain * COLLAPSE_LEVEL;
        let dc = hz_coef(3.0, sr);
        for i in 0..n {
            let e = i0 + (self.s[0] - i0) * i as f32 / n as f32;
            let w = self.noise.white();
            let c = self.crack_dust.tick(crack_p, 2.0);
            if c > 0.0 {
                // A block breaks loose: the crack, then its fall landing a moment later.
                let hz = self.rng.range(250.0, 900.0) * (1.0 - 0.5 * c);
                let pan = 0.8 * self.rng.next_bipolar();
                self.blocks.spawn(0.0, hz * 2.5, &stone, 0.4, p.blocks * (0.15 + 0.4 * c), pan, sr);
                self.blocks.spawn(0.15 + 0.4 * self.rng.next_f32(), hz, &stone, 0.9, p.blocks * (0.12 + 0.35 * c), pan, sr);
                self.crunch.hit(p.blocks * 0.3 * c, 0.01, 4000.0, sr);
                if c > 0.4 {
                    self.thump.hit(p.blocks * 0.4 * c, 90.0, 45.0, 0.6, sr);
                }
            }
            let d = self.debris_dust.tick(debris_p, 2.5);
            if d > 0.0 {
                let hz = self.rng.range(1200.0, 4500.0);
                self.debris.spawn(self.rng.range(0.0, 0.1), hz, &stone, 0.35, 0.05 + 0.3 * d, 0.9 * self.rng.next_bipolar(), sr);
            }
            let r = { let a = self.rumble_lp[0].tick(self.brown.tick(w)); self.rumble_lp[1].tick(a) };
            let sub = { let a = self.sub_lp[0].lp(w, sub_coef); self.sub_lp[1].lp(a, sub_coef) * 20.0 };
            let rum = (r * 1.6 + sub) * p.rumble * e * surge;
            let act = self.dust_env.lp(e * surge, dc);
            let dust = self.dust_bp.tick(self.noise.white()) * p.dust * 0.15 * act;
            let (bm, bs) = self.blocks.tick();
            let (dm, ds) = self.debris.tick();
            let body = soft_clip((rum + self.thump.tick(sr)) * 0.9) * 1.1;
            mid[i] = self.air.tick(body + bm + dm + dust + self.crunch.tick(w)) * g;
            side[i] = (bs + ds) * width * g * (1.0 - 0.7 * distance);
        }
        self.blocks.end_block();
        self.debris.end_block();
    }
}
