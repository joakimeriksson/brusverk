//! Buzzing insects: a single insect flying a path (with Doppler) and a swarm.
//!
//! A flying insect's buzz is its wingbeat: a fundamental at the wingbeat rate with strong
//! harmonics (each stroke pushes air twice), wandering in pitch as it manoeuvres. Measured on
//! CC0 recordings (`target/refs/animals/insect`, `tools/animals/howl.py` with a 4096-point
//! window; harmonics relative to the fundamental):
//!
//! | insect    | wingbeat     | harmonics 2..5 (dB)   | wander               | source |
//! |-----------|--------------|-----------------------|----------------------|--------|
//! | honeybee  | 225..260 Hz (200..300 manoeuvring) | +1, -1, -1, -10 | 35..75 cents at 3..7 Hz | felix.blume "Bee recorded individually" |
//! | bumblebee | 125..145 Hz  | 0, -1, -3, -8         | ~90 cents           | VMan533, DrDufus |
//! | housefly  | 185..200 Hz  | +6, 0, -4, -6         | erratic, darting     | Kinoton "Single House Fly" |
//! | mosquito  | 360..400 Hz (female; a male 650) | -5, -8, -13, -17 | 9..15 cents | IanFSA, TRP |
//! | dragonfly | 31..33 Hz clicks (wing clatter), bright | - | - | antoineopeng |
//!
//! A swarm (Globofonia, Audeption) is many honeybees spread over 250..295 Hz.
//!
//! **Motion.** The insect has a position around the listener: along a straight fly-by
//! (`path`, closest in front at 0.5) or circling the listener's head (`orbit`, erratically for
//! a fly). Its level follows 1/distance, its pan the bearing, air dulls it with distance, and
//! its pitch carries the Doppler shift of its radial speed (`motion/doppler` exaggerates it).

use super::{instance_seed, levels_db, semis};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise, BLOCK};
use crate::dsp::{balance, Air};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, int, lin, ParamKind, GAIN, UNIT};

use super::Partials;

pub const SPECIES: [&str; 5] = ["honeybee", "bumblebee", "housefly", "mosquito", "dragonfly"];

/// One species' buzz.
#[derive(Clone, Copy, Debug)]
pub struct Species {
    /// Wingbeat (Hz) when cruising.
    pub hz: f32,
    /// Partials 1..8 (dB re the fundamental).
    pub db: [f32; 8],
    /// Pitch wander: cents rms and rate (Hz).
    pub wander: f32,
    pub wander_hz: f32,
    /// How far the wingbeat rises when agitated (semitones).
    pub agitated: f32,
    /// How erratic the flight is (0 smooth .. 1 darting).
    pub erratic: f32,
    /// Wing clatter: clicks per wingbeat (dragonfly) and their brightness (Hz).
    pub clicks: f32,
    pub click_hz: f32,
    /// Level at 1 m relative to a honeybee.
    pub level: f32,
    /// Manoeuvres: slow swings of the wingbeat (semitones, about 1 sigma).
    pub manoeuvre: f32,
    /// How far away it is still heard (metres): `distance` 1. A mosquito is only heard close.
    pub range: f32,
}

pub const TABLE: [Species; 5] = [
    Species { hz: 235.0, db: [0.0, 1.0, -1.0, -1.0, -10.0, -9.0, -15.0, -17.0], wander: 70.0, wander_hz: 4.5, agitated: 4.0, erratic: 0.35, clicks: 0.0, click_hz: 0.0, level: 1.0, manoeuvre: 1.6, range: 2.0 },
    Species { hz: 140.0, db: [0.0, 0.0, -1.0, -3.0, -8.0, -10.0, -12.0, -15.0], wander: 90.0, wander_hz: 3.5, agitated: 3.0, erratic: 0.25, clicks: 0.0, click_hz: 0.0, level: 1.6, manoeuvre: 1.2, range: 3.0 },
    Species { hz: 192.0, db: [0.0, 6.0, 0.0, -4.0, -6.0, -9.0, -13.0, -16.0], wander: 70.0, wander_hz: 6.0, agitated: 3.0, erratic: 1.0, clicks: 0.0, click_hz: 0.0, level: 0.7, manoeuvre: 2.0, range: 1.5 },
    Species { hz: 420.0, db: [0.0, -5.0, -8.0, -13.0, -17.0, -16.0, -20.0, -26.0], wander: 22.0, wander_hz: 6.0, agitated: 2.0, erratic: 0.7, clicks: 0.0, click_hz: 0.0, level: 0.6, manoeuvre: 0.6, range: 0.5 },
    Species { hz: 32.0, db: [0.0, -3.0, -6.0, -8.0, -10.0, -12.0, -14.0, -16.0], wander: 20.0, wander_hz: 2.0, agitated: 2.0, erratic: 0.6, clicks: 1.0, click_hz: 3500.0, level: 3.5, manoeuvre: 1.0, range: 1.5 },
];

fn species(p: f32) -> &'static Species {
    &TABLE[(p.round().max(0.0) as usize).min(TABLE.len() - 1)]
}

/// Speed of sound (m/s).
const C: f32 = 343.0;
/// Closest distance for the `distance` input: 0.1 m at 0 .. the species' `range` at 1 (2 m for
/// a bee); further away an insect is below the ambience.
pub fn metres(distance: f32, range: f32) -> f32 {
    0.1 * (range / 0.1).powf(distance.clamp(0.0, 1.0))
}

/// One flying insect: wingbeat voice, its path and its place.
pub struct Buzzer {
    partials: Partials,
    levels: [f32; 8],
    wander: SlowNoise,
    flutter: SlowNoise,
    steer: SlowNoise,
    steer_pitch: SlowNoise,
    radius_n: SlowNoise,
    noise: Noise,
    rng: Rng,
    click_bp: Svf,
    turb_hp: OnePole,
    turb_lp: OnePole,
    turb_coef: f32,
    turb_lp_coef: f32,
    click_env: f32,
    click_phase: f32,
    air: Air,
    /// Position (metres, x to the right, z ahead) and the previous distance.
    pub x: f32,
    pub z: f32,
    pub r: f32,
    angle: f32,
    /// Smoothed pitch factor (wander x Doppler) and gain, ramped across a block.
    ratio: f32,
    gain: f32,
    pan: f32,
    started: bool,
}

impl Buzzer {
    pub fn new(seed: u32) -> Self {
        let mut rng = Rng::new(mix_seed(seed ^ 0x77));
        Buzzer {
            partials: Partials::default(),
            levels: [0.0; 8],
            wander: SlowNoise::new(seed ^ 1),
            flutter: SlowNoise::new(seed ^ 2),
            steer: SlowNoise::new(seed ^ 3),
            steer_pitch: SlowNoise::new(seed ^ 6),
            radius_n: SlowNoise::new(seed ^ 4),
            noise: Noise::new(mix_seed(seed ^ 5)),
            angle: rng.next_f32() * TAU,
            rng,
            click_bp: Svf::default(),
            turb_hp: OnePole::default(),
            turb_lp: OnePole::default(),
            turb_coef: 0.1,
            turb_lp_coef: 0.5,
            click_env: 0.0,
            click_phase: 0.0,
            air: Air::default(),
            x: 0.0,
            z: 1.0,
            r: 1.0,
            ratio: 1.0,
            gain: 0.0,
            pan: 0.0,
            started: false,
        }
    }

    /// Move to (`x`, `z`) over `dt` seconds; returns the Doppler ratio for that motion.
    fn moved(&mut self, x: f32, z: f32, dt: f32, doppler: f32) -> f32 {
        let r = (x * x + z * z).sqrt().max(0.05);
        let vr = if self.started { (r - self.r) / dt } else { 0.0 };
        self.x = x;
        self.z = z;
        self.r = r;
        self.started = true;
        (C / (C + (vr * doppler).clamp(-0.8 * C, 0.8 * C))).clamp(0.5, 2.0)
    }

    /// Circle the point (`cx`, `cz`) at radius about `radius`, at `speed` (0..1), as erratic as
    /// the species. Returns the Doppler ratio.
    #[allow(clippy::too_many_arguments)]
    fn orbit(&mut self, cx: f32, cz: f32, radius: f32, speed: f32, erratic: f32, doppler: f32, dt: f32) -> f32 {
        let steer = self.steer.advance(0.6 + 2.5 * erratic, dt);
        // A darting fly turns back and forth; a bee circles more steadily.
        let w = speed * 3.0 * (1.0 - erratic * 0.6 + erratic * 1.6 * steer);
        self.angle = (self.angle + w * dt).rem_euclid(TAU);
        // The radius breathes in and out by about 20 %: enough to move, not so much that one
        // seed circles twice as close as another.
        let rr = radius * (0.75 + 0.15 * self.radius_n.advance(0.4 + 1.2 * erratic, dt));
        let (s, c) = self.angle.sin_cos();
        self.moved(cx + rr * s, cz + rr * c, dt, doppler)
    }

    /// Render a block (adds to `left`/`right`).
    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, sp: &Species, base_hz: f32, ratio: f32, level: f32, width: f32, near: f32, left: &mut [f32], right: &mut [f32], sr: f32) {
        let n = left.len();
        let dt = 1.0 / sr;
        levels_db(&sp.db, &mut self.levels);
        // Level: a gentler law than 1/distance (games attenuate on top), with a floor so a bee
        // in the ear does not explode.
        let gain_to = level * (0.3 / self.r.max(0.15)).powf(0.75).min(2.0);
        let pan_to = (self.x / self.r.max(0.1)).clamp(-1.0, 1.0) * width;
        // Air only dulls it: the level already follows distance above (`far` would count it twice).
        let dull = ((self.r / near).ln() / (20.0f32).ln()).clamp(0.0, 1.0) * 0.6;
        self.air.set(dull, 18000.0, 400.0, 1.0, sr);
        let (g0, p0, r0) = (self.gain, self.pan, self.ratio);
        let k = 1.0 / n as f32;
        self.turb_coef = hz_coef(1200.0, sr);
        self.turb_lp_coef = hz_coef(4000.0, sr);
        if sp.clicks > 0.0 {
            self.click_bp.set(FilterMode::BandPass, sp.click_hz, 0.3, sr);
        }
        // The wander and flutter move slowly: computed every 16 samples (a third of a ms).
        const SUB: usize = 16;
        let (mut f, mut am) = (base_hz, 1.0);
        for i in 0..n {
            let a = (i + 1) as f32 * k;
            let g = g0 + (gain_to - g0) * a;
            let pan = p0 + (pan_to - p0) * a;
            if i % SUB == 0 {
                let rt = r0 + (ratio - r0) * a;
                let sdt = dt * SUB as f32;
                // Wander: a fast flutter (what a 250 ms smoothing leaves, measured) and slow
                // manoeuvres.
                let fast = sp.wander / 100.0 * 1.6 * self.wander.advance(3.0 * sp.wander_hz, sdt);
                let slow = sp.manoeuvre * 1.4 * self.steer_pitch.advance(0.8, sdt);
                f = base_hz * rt * semis(fast + slow);
                // Wingbeat irregularity: about 10 % level flutter.
                am = 1.0 + 0.1 * self.flutter.advance(25.0, sdt);
            }
            // Wing turbulence: a little noise around the buzz, reaching past its top partial.
            let hp = self.turb_hp.hp(self.noise.white(), self.turb_coef);
            let turb = self.turb_lp.lp(hp, self.turb_lp_coef) * 0.08;
            let mut y = (self.partials.tick(f, &self.levels, sr) + turb) * am;
            if sp.clicks > 0.0 {
                // Wing clatter: a click per stroke, fore and hind pairs a little apart.
                self.click_phase += f * dt;
                if self.click_phase >= 1.0 {
                    self.click_phase -= 1.0;
                    self.click_env = self.rng.range(0.5, 1.0);
                } else if self.click_phase >= 0.5 && self.click_phase - f * dt < 0.5 {
                    self.click_env = self.rng.range(0.3, 0.6);
                }
                y = 0.35 * y + self.click_bp.tick(self.noise.white() * self.click_env) * sp.clicks * 2.0;
                self.click_env *= 0.985;
            }
            let y = self.air.tick(y) * g;
            let (pl, pr) = balance(pan);
            left[i] += y * pl;
            right[i] += y * pr;
        }
        self.gain = gain_to;
        self.pan = pan_to;
        self.ratio = ratio;
    }
}

model_params! {
    /// One insect. `insect/species`: 0 honeybee, 1 bumblebee, 2 housefly, 3 mosquito, 4 dragonfly.
    BuzzParams / BuzzParamId {
        species: "insect/species" = 0.0, ParamKind::Enum(&SPECIES);
        pitch: "wing/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        wander: "wing/wander" = 1.0, exp(0.25, 4.0);
        doppler: "motion/doppler" = 1.0, exp(0.5, 6.0);
        flyby_m: "motion/flyby_metres" = 6.0, exp(1.0, 30.0);
        width: "space/width" = 1.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

fn species_preset(i: f32) -> BuzzParams {
    BuzzParams { species: i, ..Default::default() }
}

/// Output level (a honeybee circling at 0.5 m peaks near -8 dBFS).
const BUZZ_GAIN: f32 = 0.09;

/// `insect_buzz`: one insect.
pub struct InsectBuzz {
    sr: f32,
    bug: Buzzer,
    /// Smoothed flight level (0 landed .. 1 flying) and the previous `path`.
    fly: f32,
    path: f32,
}

impl Generator for InsectBuzz {
    type P = BuzzParams;
    const NAME: &'static str = "insect_buzz";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A flying insect: honeybee (235 Hz wingbeat), bumblebee (140), housefly (192), mosquito (a thin 420 Hz whine) or \
        dragonfly (32 Hz wing clatter), with the measured harmonics and pitch wander. It flies a straight fly-by (`path`) or around the listener's \
        head (`orbit`), panned by bearing, 1/distance, with the Doppler shift of its motion. Stereo.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "flying", default: 1.0, doc: "0 landed (silent) .. 1 flying: the wingbeat spins up as it takes off" },
        InputSpec { name: "path", default: 0.5, doc: "Position along a straight fly-by, left (0) to right (1), closest in front at 0.5: ramp it for a pass" },
        InputSpec { name: "orbit", default: 0.0, doc: "0 follow `path`; above 0 circle the listener's head at this speed (a fly darts, a bee circles)" },
        InputSpec { name: "distance", default: 0.3, doc: "Closest distance: 0 at the ear (0.1 m) .. 0.3 about 0.25 m .. 1 two metres" },
        InputSpec { name: "agitation", default: 0.2, doc: "0 calm .. 1 angry: a higher, faster wingbeat and wilder flight" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.05;

    fn presets() -> Vec<(&'static str, BuzzParams)> {
        vec![
            ("Honeybee", species_preset(0.0)),
            ("Bumblebee", species_preset(1.0)),
            ("Housefly", species_preset(2.0)),
            ("Mosquito", species_preset(3.0)),
            ("Dragonfly", species_preset(4.0)),
            ("Hornet", BuzzParams { species: 0.0, pitch: -5.0, wander: 0.7, gain: 1.4, ..Default::default() }),
            ("Cartoon fly-by", BuzzParams { species: 1.0, doppler: 4.0, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        InsectBuzz { sr, bug: Buzzer::new(instance_seed(0xB022_0000)), fly: 0.0, path: 0.5 }
    }

    fn snap(&mut self, x: &[f32], _p: &BuzzParams) {
        self.fly = x[0];
        self.path = x[1];
    }

    fn block(&mut self, x: &[f32], p: &BuzzParams, out: &mut [f32]) {
        let n = out.len();
        let mut r = [0.0f32; BLOCK];
        self.render(x, p, 0.0, out, &mut r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &BuzzParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}

impl InsectBuzz {
    fn render(&mut self, x: &[f32], p: &BuzzParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let sp = species(p.species);
        let (flying, path, orbit, distance, agit) = (x[0], x[1], x[2], x[3], x[4]);
        // Take-off and landing take about a fifth of a second.
        self.fly += (flying - self.fly) * (1.0 - (-dt / 0.15).exp());
        let d = metres(distance, sp.range);
        let ratio = if orbit > 0.0 {
            self.bug.orbit(0.0, 0.0, d.max(0.15), orbit * (1.0 + agit), sp.erratic, p.doppler, dt)
        } else {
            // The fly-by: the game's ramp of `path` sets the speed.
            self.path = path;
            let xx = (path - 0.5) * 2.0 * p.flyby_m;
            self.bug.moved(xx, d, dt, p.doppler)
        };
        if self.fly < 1e-3 && flying <= 0.0 {
            self.bug.gain = 0.0;
            return;
        }
        // The wingbeat spins up on take-off and rises when agitated.
        let base = sp.hz * semis(p.pitch + sp.agitated * agit - 7.0 * (1.0 - self.fly).powi(2));
        let wander = Species { wander: sp.wander * p.wander * (1.0 + agit), manoeuvre: sp.manoeuvre * p.wander, ..*sp };
        let level = BUZZ_GAIN * sp.level * p.gain * self.fly.min(1.0).powf(1.5);
        self.bug.render(&wander, base, ratio, level, width, 0.1, left, right, sr);
    }
}

// ---------------------------------------------------------------------------------------------
// insect_swarm
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A swarm: `swarm/count` insects of one species, each slightly detuned (`swarm/detune_cents`),
    /// circling a centre `swarm/size_metres` across.
    SwarmParams / SwarmParamId {
        species: "insect/species" = 0.0, ParamKind::Enum(&SPECIES);
        count: "swarm/count" = 16.0, int(2, 32);
        detune: "swarm/detune_cents" = 120.0, lin(0.0, 400.0);
        size: "swarm/size_metres" = 1.5, exp(0.2, 10.0);
        pitch: "wing/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        doppler: "motion/doppler" = 1.0, exp(0.5, 6.0);
        width: "space/width" = 1.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const SWARM_MAX: usize = 32;

/// `insect_swarm`: many insects.
pub struct InsectSwarm {
    sr: f32,
    bugs: Vec<Buzzer>,
    detune: Vec<f32>,
    fade: Vec<f32>,
}

impl Generator for InsectSwarm {
    type P = SwarmParams;
    const NAME: &'static str = "insect_swarm";
    const CATEGORY: &'static str = "animals";
    const DOC: &'static str = "A swarm: up to 32 insects of one species (bees by default), each a little detuned (honeybees in a swarm spread over \
        250..295 Hz), circling a centre at `distance`; `density` sets how many fly, `agitation` raises their wingbeat. Stereo.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "density", default: 0.7, doc: "0 none .. 1 every insect flying" },
        InputSpec { name: "distance", default: 0.4, doc: "Distance to the swarm's centre: 0 around your head .. 1 two metres" },
        InputSpec { name: "agitation", default: 0.3, doc: "0 a calm hive .. 1 an angry swarm: higher, faster, wilder" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, SwarmParams)> {
        let d = SwarmParams::default();
        vec![
            ("Beehive", SwarmParams { count: 24.0, size: 0.6, detune: 90.0, ..d }),
            ("Flies", SwarmParams { species: 2.0, count: 8.0, size: 1.0, ..d }),
            ("Mosquitoes", SwarmParams { species: 3.0, count: 12.0, size: 0.8, detune: 150.0, ..d }),
            ("Bumblebees", SwarmParams { species: 1.0, count: 6.0, size: 2.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5A12_0000);
        let mut rng = Rng::new(mix_seed(seed));
        let bugs = (0..SWARM_MAX).map(|i| Buzzer::new(mix_seed(seed ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9)))).collect();
        // Detunes spread evenly (a Gaussian-ish sum of two uniforms), cents at detune 100.
        let detune = (0..SWARM_MAX).map(|_| (rng.next_bipolar() + rng.next_bipolar()) * 0.5).collect();
        InsectSwarm { sr, bugs, detune, fade: vec![0.0; SWARM_MAX] }
    }

    fn block(&mut self, x: &[f32], p: &SwarmParams, out: &mut [f32]) {
        let n = out.len();
        let mut r = [0.0f32; BLOCK];
        self.render(x, p, 0.0, out, &mut r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &SwarmParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}

impl InsectSwarm {
    fn render(&mut self, x: &[f32], p: &SwarmParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let sp = species(p.species);
        let (density, distance, agit) = (x[0], x[1], x[2]);
        let count = (p.count.round() as usize).clamp(1, SWARM_MAX);
        let cz = metres(distance, sp.range).max(0.05);
        let norm = BUZZ_GAIN * sp.level * p.gain * 1.4 / (count as f32).sqrt();
        let wander = Species { wander: sp.wander * (1.0 + agit), ..*sp };
        for i in 0..count {
            let on = if (i as f32 + 0.5) / count as f32 <= density { 1.0 } else { 0.0 };
            self.fade[i] += (on - self.fade[i]) * (1.0 - (-dt / 0.4).exp());
            if self.fade[i] < 1e-3 && on == 0.0 {
                self.bugs[i].gain = 0.0;
                continue;
            }
            let b = &mut self.bugs[i];
            let speed = 0.3 + 0.5 * agit + 0.1 * (i % 3) as f32;
            let ratio = b.orbit(0.0, cz, p.size * 0.5, speed, sp.erratic, p.doppler, dt);
            let base = sp.hz * semis(p.pitch + sp.agitated * agit + self.detune[i] * p.detune / 100.0);
            b.render(&wander, base, ratio, norm * self.fade[i], width, 0.1, left, right, sr);
        }
    }
}
