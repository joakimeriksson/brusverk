//! A volcano: a lava lake or flow (`lava`) and an eruption (`eruption`).
//!
//! Measured on CC0 recordings: a lava lake close up (e__ 172936, Kilauea) is a steady gas rush
//! loudest at 125 Hz, 6 dB down at 500 Hz and 11 dB down from 2 kHz up, with now and then a
//! burst of spatter centred at 250-500 Hz that swells and dies in about a second. Gas bubbles
//! in thick mud (RTB45 415609, Breviceps 456806) bloop: a cavity tone that starts near 100-150 Hz
//! and rises 1.5-4x as the dome opens, in 60-150 ms for mud and 0.3-0.8 s for the thickest
//! (pitch 60-110 Hz), with power-law sizes. Strombolian eruptions heard from the foot of the
//! cone (felix.blume 663040, Yasur) come every 10-15 s: the treble arrives within 0.15-0.4 s, the
//! low end swells for up to a second, and the whole falls 20 dB in 1.5-5 s; at that distance it is
//! nearly all below 250 Hz (500 Hz -18 dB, 1 kHz -30 dB, 2 kHz -45 dB re the 63 Hz band).

use super::{instance_seed, stone_modes, Bloops, BloopShape, Burst, PieceMode, Pieces};
use crate::blocks::{hz_coef, mix_seed, Brown, OnePole, SlowNoise, BLOCK};
use crate::dsp::Air;
use crate::filter::{FilterMode, Svf};
use crate::math::{soft_clip, Rng};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, lin, GAIN, UNIT};

/// Modes of a glassy flake of cooling crust (obsidian-like): high and short.
const FLAKE: [PieceMode; 3] = [(1.0, 0.04, 1.0), (2.3, 0.025, 0.6), (3.9, 0.015, 0.4)];

model_params! {
    /// Lava: a gas rush, thick bubbles blooping up and bursting, bursts of spatter, the
    /// crackle of cooling crust, steam hissing and venting, and the ground rumbling.
    LavaParams / LavaParamId {
        bed: "bed/level" = 0.5, GAIN;
        bed_hz: "bed/hz" = 130.0, exp(50.0, 400.0);
        bloop: "bloop/level" = 0.7, GAIN;
        bloop_rate: "bloop/per_second" = 1.5, exp(0.1, 12.0);
        bloop_hz: "bloop/hz" = 75.0, exp(25.0, 300.0);
        bloop_time: "bloop/time_s" = 0.35, exp(0.05, 1.5);
        rise: "bloop/rise" = 2.2, lin(1.0, 5.0);
        spatter: "spatter/level" = 0.7, GAIN;
        crackle: "crust/crackle" = 0.6, GAIN;
        crackle_rate: "crust/per_second" = 40.0, exp(1.0, 400.0);
        steam: "steam/hiss" = 0.3, GAIN;
        vents: "steam/vents" = 0.6, GAIN;
        vent_rate: "steam/vents_per_second" = 0.08, exp(0.01, 1.0);
        rumble: "rumble/level" = 0.6, GAIN;
        width: "space/width" = 0.6, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const LAVA_LEVEL: f32 = 0.8;

pub struct Lava {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    bed: [Svf; 2],
    bloops: Bloops<8>,
    pop: Burst,
    pop_bp: Svf,
    spatter: Burst,
    spatter_bp: Svf,
    click: Burst,
    click_hp: OnePole,
    flakes: Pieces<6>,
    hiss: [Svf; 2],
    vent: Burst,
    vent_bp: Svf,
    rumble_lp: Svf,
    surge: [SlowNoise; 3],
    air: Air,
}

impl Lava {
    fn render(&mut self, x: &[f32], p: &LavaParams, width: f32, mid: &mut [f32], side: &mut [f32]) {
        let sr = self.sr;
        let n = mid.len();
        let dt = n as f32 / sr;
        let (activity, crust, distance) = (x[0], x[1], x[2]);
        let rng = &mut self.rng;
        // Bloops: power-law sizes; a big bubble is lower, slower and louder.
        if rng.next_f32() < p.bloop_rate * activity.powf(1.2) * dt {
            let u = rng.next_f32().powi(2);
            let s = BloopShape {
                len: p.bloop_time * (0.5 + 1.5 * u) * rng.range(0.8, 1.2),
                f0: p.bloop_hz * (-u).exp2() * rng.range(0.85, 1.2),
                rise: p.rise * rng.range(0.8, 1.25),
                amp: p.bloop * (0.25 + 0.75 * u),
                fall: 0.04 + 0.08 * u,
                index: rng.range(0.3, 0.9),
                pan: 0.7 * rng.next_bipolar(),
            };
            self.bloops.spawn(rng.next_f32() * dt, &s, sr);
        }
        // Spatter: a slug of gas tearing through the surface.
        if rng.next_f32() < 0.12 * activity * activity * dt {
            let a = p.spatter * (0.3 + 0.7 * rng.next_f32().powi(2));
            self.spatter.hit(a, rng.range(0.15, 0.35), rng.range(0.7, 1.4), sr);
            self.spatter_bp.set(FilterMode::BandPass, rng.range(280.0, 520.0), 0.3, sr);
        }
        if rng.next_f32() < p.vent_rate * activity * dt {
            let a = p.vents * rng.range(0.3, 1.0);
            self.vent.hit(a, rng.range(0.05, 0.15), rng.range(1.0, 3.0), sr);
        }
        let surge_bed = (0.25 * self.surge[0].advance(0.4, dt)).exp2();
        let surge_hiss = (0.8 * self.surge[1].advance(0.25, dt)).exp2();
        let surge_low = (0.7 * self.surge[2].advance(0.15, dt)).exp2();
        self.bed[0].set(FilterMode::HighPass, p.bed_hz * 0.5, 0.1, sr);
        self.bed[1].set(FilterMode::LowPass, 2500.0, 0.0, sr);
        self.hiss[0].set(FilterMode::HighPass, 2500.0, 0.1, sr);
        self.hiss[1].set(FilterMode::LowPass, 14000.0, 0.1, sr);
        self.pop_bp.set(FilterMode::BandPass, 700.0, 0.15, sr);
        self.vent_bp.set(FilterMode::BandPass, 1300.0, 0.1, sr);
        self.rumble_lp.set(FilterMode::LowPass, 55.0, 0.2, sr);
        self.air.set(distance, 16000.0, 1200.0, 1.0 - 0.4 * distance, sr);
        let bed = p.bed * (0.3 + 0.7 * activity) * surge_bed * 1.6;
        // The bed's shelf of hiss above 2 kHz (11 dB down) is the gas rush up close.
        let shelf = p.bed * (0.3 + 0.7 * activity) * 0.1;
        let hiss = p.steam * (0.2 + 0.8 * activity) * surge_hiss * 0.25;
        let rumble = p.rumble * (0.4 + 0.6 * activity) * surge_low * 0.8;
        let click_p = p.crackle_rate * crust / sr;
        let click_hp = hz_coef(2200.0, sr);
        let level = p.gain * LAVA_LEVEL;
        let inv = 1.0 / sr;
        for i in 0..n {
            let w = self.noise.white();
            let (bm, bs, pop) = self.bloops.tick(inv);
            if pop > 0.0 {
                self.pop.hit(pop * 0.6, 0.001, 0.06 + 0.1 * self.rng.next_f32(), sr);
            }
            let c = if click_p > 0.0 { self.rng.next_f32() } else { 1.0 };
            if c < click_p {
                let a = self.rng.next_f32().powi(3);
                self.click.hit(p.crackle * a * 0.6, 0.0002, 0.003, sr);
                if a > 0.3 {
                    let hz = self.rng.range(2200.0, 5500.0);
                    let pan = 0.8 * self.rng.next_bipolar();
                    self.flakes.spawn(0.0, hz, &FLAKE, 1.0, p.crackle * a * 0.3, pan, sr);
                }
            }
            let b = self.bed[0].tick(self.noise.pink());
            let b = self.bed[1].tick(b);
            let h = self.hiss[0].tick(w);
            let h = self.hiss[1].tick(h);
            let (fm, fs) = self.flakes.tick();
            let low = self.rumble_lp.tick(self.brown.tick(w));
            let y = b * bed + h * (shelf + hiss + self.vent.tick() * 0.5)
                + bm
                + self.pop_bp.tick(w) * self.pop.tick()
                + self.spatter_bp.tick(w) * self.spatter.tick() * 2.0
                + self.click_hp.hp(w, click_hp) * self.click.tick()
                + fm
                + self.vent_bp.tick(w) * self.vent.env * 0.6
                + low * rumble;
            mid[i] = self.air.tick(y) * level;
            side[i] = (bs + fs) * width * level;
        }
        self.flakes.end_block();
        for b in [&mut self.pop, &mut self.spatter, &mut self.click, &mut self.vent] {
            b.quiet();
        }
    }
}

impl Generator for Lava {
    type P = LavaParams;
    const NAME: &'static str = "lava";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "Lava: a gas rush, thick bubbles blooping up and bursting, spatter, the crackle of cooling crust, steam vents and a deep rumble.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "activity", default: 0.5, doc: "0 a sluggish crusted flow .. 1 a churning lava lake: more and bigger bloops, spatter, vents" },
        InputSpec { name: "crust", default: 0.3, doc: "0 molten .. 1 a cooling crust: crackles and glassy tinks" },
        InputSpec { name: "distance", default: 0.2, doc: "0 at the edge .. 1 far off (a low rumble)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, LavaParams)> {
        vec![
            ("Lava lake", LavaParams { bed: 0.9, bloop: 0.6, rumble: 0.4, spatter: 1.0, bloop_rate: 2.5, crackle: 0.3, ..Default::default() }),
            ("Cooling flow", LavaParams { bed: 0.45, bloop_rate: 0.5, crackle: 1.0, crackle_rate: 120.0, steam: 0.5, ..Default::default() }),
            ("Mud pot", LavaParams { bed: 0.15, bloop_hz: 140.0, bloop_time: 0.08, rise: 2.2, bloop_rate: 4.0, spatter: 0.2, crackle: 0.0, rumble: 0.2, steam: 0.4, vents: 0.3, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x1A7A_0000);
        Lava {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            bed: [Svf::default(); 2],
            bloops: Bloops::new(),
            pop: Burst::default(),
            pop_bp: Svf::default(),
            spatter: Burst::default(),
            spatter_bp: Svf::default(),
            click: Burst::default(),
            click_hp: OnePole::default(),
            flakes: Pieces::new(),
            hiss: [Svf::default(); 2],
            vent: Burst::default(),
            vent_bp: Svf::default(),
            rumble_lp: Svf::default(),
            surge: [SlowNoise::new(seed ^ 3), SlowNoise::new(seed ^ 4), SlowNoise::new(seed ^ 5)],
            air: Air::default(),
        }
    }

    fn block(&mut self, x: &[f32], p: &LavaParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &LavaParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}

// ---------------------------------------------------------------------------------------------
// eruption
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A Strombolian eruption: a blast (a crack close by and a deep boom), the roar of the gas
    /// jet that swells and dies over seconds, and bombs of lava and rock landing around.
    EruptionParams / EruptionParamId {
        blast: "blast/level" = 0.8, GAIN;
        roar: "roar/level" = 1.0, GAIN;
        roar_s: "roar/length_s" = 3.5, lin(1.0, 10.0);
        roar_hz: "roar/hz" = 2200.0, exp(300.0, 6000.0);
        ejecta: "ejecta/level" = 0.7, GAIN;
        ejecta_count: "ejecta/count" = 14.0, lin(0.0, 40.0);
        rumble: "rumble/level" = 0.8, GAIN;
        variation: "shape/variation" = 0.5, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const ERUPTION_LEVEL: f32 = 0.6;

pub struct Eruption {
    sr: f32,
    rng: Rng,
    noise: [Noise; 2],
    brown: [Brown; 2],
    crack: Burst,
    boom: Burst,
    roar: Burst,
    low: Burst,
    lump: SlowNoise,
    roar_lp: [[Svf; 2]; 2],
    low_lp: [Svf; 2],
    boom_lp: Svf,
    boom_phase: f32,
    boom_hz: f32,
    rocks: Pieces<10>,
    thud: Burst,
    thud_lp: Svf,
    stone: [PieceMode; 6],
    /// Pending bombs: (seconds until they land, size, pan).
    bombs: [(f32, f32, f32); 40],
    air: [Air; 2],
    t: f32,
    end: f32,
    level: f32,
    bright: f32,
    pitch: f32,
    near: f32,
}

impl Eruption {
    fn max_len(p: &EruptionParams) -> f32 {
        p.roar_s * 1.5 * (1.0 + 0.3 * p.variation) + 7.0
    }

    fn render(&mut self, p: &EruptionParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        if self.t < 0.0 {
            left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
            return;
        }
        let dt = n as f32 / sr;
        // Bombs landing this block.
        for k in 0..self.bombs.len() {
            let (wait, size, pan) = self.bombs[k];
            if size <= 0.0 {
                continue;
            }
            if wait <= dt {
                let hz = 450.0 * (-1.5 * size).exp2() * self.rng.range(0.8, 1.25) * self.pitch;
                let stone = self.stone;
                self.rocks.spawn(wait, hz, &stone, 0.8 + size, p.ejecta * self.near * (0.2 + 0.8 * size) * 0.35, pan, sr);
                self.thud.hit(p.ejecta * self.near * size * 0.5, 0.002, 0.05 + 0.08 * size, sr);
                self.bombs[k].1 = 0.0;
            } else {
                self.bombs[k].0 -= dt;
            }
        }
        let lump = (0.9 * self.lump.advance(4.0, dt)).exp2();
        // The jet gets darker as it dies away.
        let open = self.roar.env.max(0.0).sqrt().min(1.0);
        let cut = (250.0 + self.bright * open) * self.pitch;
        for c in 0..2 {
            self.roar_lp[c][0].set(FilterMode::LowPass, cut, 0.1, sr);
            self.roar_lp[c][1].set(FilterMode::LowPass, cut * 1.5, 0.1, sr);
            self.low_lp[c].set(FilterMode::LowPass, (110.0 + 60.0 * self.near) * self.pitch, 0.3, sr);
        }
        self.boom_lp.set(FilterMode::LowPass, 2500.0, 0.1, sr);
        self.thud_lp.set(FilterMode::LowPass, 900.0 * self.pitch, 0.2, sr);
        let fade_end = |t: f32| ((self.end - t) / 1.5).clamp(0.0, 1.0);
        let (fa, fb) = (fade_end(self.t), fade_end(self.t + dt));
        let boom_k = (-1.0 / (0.6 * sr)).exp();
        let stereo = width > 0.0;
        let norm = 1.0 / (1.0 + width * width).sqrt();
        for i in 0..n {
            let fade = fa + (fb - fa) * i as f32 / n as f32;
            let w = self.noise[0].white();
            // The boom: a deep thud whose pitch sags.
            self.boom_hz = 28.0 + (self.boom_hz - 28.0) * boom_k;
            self.boom_phase = (self.boom_phase + self.boom_hz * self.pitch / sr).fract();
            let boom = (core::f32::consts::TAU * self.boom_phase).sin() * self.boom.tick();
            let crack = self.boom_lp.tick(w) * self.crack.tick();
            let (roar_e, low_e) = (self.roar.tick() * lump, self.low.tick());
            let (rm, rs) = self.rocks.tick();
            let thud = self.thud_lp.tick(w) * self.thud.tick();
            let mut ch = [0.0f32; 2];
            for (c, o) in ch.iter_mut().enumerate() {
                if c == 1 && !stereo {
                    break;
                }
                let v = self.noise[c].white();
                let r = self.roar_lp[c][0].tick(v);
                let r = self.roar_lp[c][1].tick(r);
                let l = self.low_lp[c].tick(self.brown[c].tick(v));
                *o = r * roar_e * p.roar * 1.6 + l * low_e * p.rumble * 4.0;
            }
            let m = ch[0] * if stereo { norm } else { 1.0 } + boom * 1.2 + crack + rm + thud;
            let s = if stereo { ch[1] * width * norm + rs * width } else { 0.0 };
            let y = soft_clip(m * self.level) * fade;
            left[i] = self.air[0].tick(y) * p.gain;
            right[i] = if stereo { self.air[1].tick(s * self.level * fade) * p.gain } else { 0.0 };
        }
        self.rocks.end_block();
        self.t += dt;
        if self.t > self.end {
            self.t = -1.0;
        }
    }
}

impl Generator for Eruption {
    type P = EruptionParams;
    const NAME: &'static str = "eruption";
    const CATEGORY: &'static str = "landscape";
    const DOC: &'static str = "A volcanic eruption (Strombolian burst): a blast, the roar of the gas jet dying over seconds, and bombs of lava landing around.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "power", default: 1.0, doc: "A puff .. a big burst: level, length, depth and how many bombs" },
        InputSpec { name: "distance", default: 0.3, doc: "0 at the crater rim .. 0.5 at the foot of the cone .. 1 across the valley (a deep rumble)" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, EruptionParams)> {
        vec![
            ("Small burst", EruptionParams { roar_s: 2.0, ejecta_count: 6.0, blast: 0.5, ..Default::default() }),
            ("Big blast", EruptionParams { roar_s: 6.0, ejecta_count: 30.0, blast: 1.0, roar_hz: 3000.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xE7A0_0000);
        Eruption {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: [Noise::new(mix_seed(seed ^ 2)), Noise::new(mix_seed(seed ^ 3))],
            brown: [Brown::default(); 2],
            crack: Burst::default(),
            boom: Burst::default(),
            roar: Burst::default(),
            low: Burst::default(),
            lump: SlowNoise::new(seed ^ 4),
            roar_lp: [[Svf::default(); 2]; 2],
            low_lp: [Svf::default(); 2],
            boom_lp: Svf::default(),
            boom_phase: 0.0,
            boom_hz: 60.0,
            rocks: Pieces::new(),
            thud: Burst::default(),
            thud_lp: Svf::default(),
            stone: stone_modes(),
            bombs: [(0.0, 0.0, 0.0); 40],
            air: [Air::default(); 2],
            t: -1.0,
            end: 0.0,
            level: 1.0,
            bright: 2000.0,
            pitch: 1.0,
            near: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &EruptionParams) {
        let sr = self.sr;
        let (power, d) = (x[0], x[1]);
        let v = p.variation;
        let rng = &mut self.rng;
        let len = p.roar_s * (0.6 + 0.6 * power) * (1.0 + 0.3 * v * rng.next_bipolar());
        let near = (1.0 - d) * (1.0 - d);
        // Close by the treble arrives at once; far off the onset is smeared.
        let attack = 0.12 + 0.35 * d + 0.1 * v * rng.next_f32();
        self.crack.hit(p.blast * near * (0.4 + 0.6 * power), 0.0005, 0.12, sr);
        self.boom.hit(p.blast * (0.5 + 0.5 * power), 0.02 + 0.25 * d, 0.9 + 0.6 * power, sr);
        self.boom_hz = rng.range(55.0, 80.0);
        self.roar.hit(1.0, attack, len, sr);
        self.low.hit(1.0, attack * 3.0 + 0.3, len * 1.6 + 1.5, sr);
        self.bright = p.roar_hz * (-4.0 * d).exp2() * (0.6 + 0.4 * power);
        // Bombs go up and land 1.5-6 s later, all around; power-law sizes.
        let count = (p.ejecta_count * power * (1.0 - 0.5 * d)).round() as usize;
        self.bombs = [(0.0, 0.0, 0.0); 40];
        for b in self.bombs.iter_mut().take(count.min(40)) {
            *b = (rng.range(1.5, 6.0), 0.1 + 0.9 * rng.next_f32().powi(3), 0.9 * rng.next_bipolar());
        }
        for (c, a) in self.air.iter_mut().enumerate() {
            a.set(d, 18000.0, 600.0, 1.0 - 0.55 * d, sr);
            if c == 0 {
                a.reset();
            }
        }
        self.air[1].reset();
        self.level = ERUPTION_LEVEL * (0.45 + 0.55 * power);
        self.near = 1.0 - 0.7 * d;
        self.t = 0.0;
        self.end = (len * 1.3 + 6.5).min(Self::max_len(p) - 0.1);
    }

    fn is_active(&self) -> bool {
        self.t >= 0.0
    }

    fn length(p: &EruptionParams) -> Option<f32> {
        Some(Self::max_len(p))
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch = ratio;
    }

    fn block(&mut self, _x: &[f32], p: &EruptionParams, out: &mut [f32]) {
        let mut side = [0.0f32; BLOCK];
        let n = out.len();
        self.render(p, 0.0, out, &mut side[..n]);
    }

    fn block_stereo(&mut self, _x: &[f32], p: &EruptionParams, left: &mut [f32], right: &mut [f32]) {
        self.render(p, p.width, left, right);
        super::ms_to_lr(left, right);
    }
}
