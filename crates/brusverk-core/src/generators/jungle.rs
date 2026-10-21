//! `jungle`: a living rainforest through the day, built from the other nature generators.
//!
//! It runs, inside itself, the rainforest presets of `birds` (macaws, toucans, the screaming
//! piha, bellbirds, oropendolas; or kookaburras and the invented tropical voices), `primates`
//! (a howler troop, a gibbon pair, a monkey troop), `insects` (the cicada wall by day, katydids
//! and crickets by night), `frogs` (whistling rainforest frogs, coquis) and `rain`, and adds the
//! canopy: big drops falling from the leaves while it rains and for a while after.
//!
//! The day, as recorded in the Amazon and Central America (target/refs/jungle):
//!
//! * **Dawn** (04:30-07:00): the howlers roar, the birds start.
//! * **Day**: birds, monkeys, the cicada wall swelling with the heat; a cicada chorus again at
//!   dusk (the "six o'clock cicadas", 17:30-18:45).
//! * **Evening and night**: frogs and katydids take over; the birds and primates fall silent.
//! * **Rain** patters on the canopy and drips from it after it stops; birds and insects go
//!   quiet in a downpour, frogs call more when it is wet.
//!
//! Cost: about 3 % of one core at 48 kHz (measured, see `tests/jungle.rs`).

use crate::blocks::{hz_coef, mix_seed, OnePole, BLOCK};
use crate::dsp::balance;
use crate::filter::{FilterMode, Svf};
use crate::generators::nature::{Rain, RainParams};
use crate::generators::primates::{Primates, PrimatesParams};
use crate::generators::wildlife::{table, Birds, BirdsParams, Frogs, FrogsParams, Insects, InsectsParams};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::params::{lin, ParamKind, GAIN, UNIT};

/// Regions, in the order of `jungle/region`.
pub const REGIONS: &[&str] = &["Americas", "Asia-Pacific"];

model_params! {
    /// The rainforest: how much of each layer, which region's animals, and the canopy.
    JungleParams / JungleParamId {
        region: "jungle/region" = 0.0, ParamKind::Enum(REGIONS);
        birds: "mix/birds" = 0.8, UNIT;
        howlers: "mix/howlers" = 0.8, UNIT;
        gibbons: "mix/gibbons" = 0.0, UNIT;
        monkeys: "mix/monkeys" = 0.3, UNIT;
        insects: "mix/insects" = 0.8, UNIT;
        frogs: "mix/frogs" = 0.8, UNIT;
        coqui: "frogs/coqui" = 0.0, UNIT;
        rain: "mix/rain" = 0.8, UNIT;
        drip: "canopy/drip" = 0.7, UNIT;
        dry_s: "canopy/dry_s" = 90.0, lin(10.0, 600.0);
        distance: "space/distance" = 0.5, UNIT;
        width: "space/width" = 0.8, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// The `time_of_day` the inner `birds` runs at (06:30: its full chorus); [`day`] scales it.
const BIRD_HOUR: f32 = 6.5 / 24.0;

/// Overall level of the summed layers.
const MIX: f32 = 0.6;

/// Canopy drips sounding at once.
const DRIPS: usize = 12;

#[derive(Clone, Copy, Default)]
struct Drop {
    /// Seconds left (0 = free).
    left: f32,
    phase: f32,
    hz: f32,
    /// Ring decay per sample, the drop's level, and the ring's and the thud's envelopes (the
    /// thud on the leaf is band-passed noise, decaying twice as fast).
    decay: f32,
    level: f32,
    ring: f32,
    thud: f32,
    gl: f32,
    gr: f32,
}

pub struct Jungle {
    sr: f32,
    birds: Birds,
    howlers: Primates,
    gibbons: Primates,
    monkeys: Primates,
    insects: Insects,
    frogs: Frogs,
    rain: Rain,
    /// The params each runs with, kept from block to block (set from ours).
    birds_p: BirdsParams,
    howlers_p: PrimatesParams,
    gibbons_p: PrimatesParams,
    monkeys_p: PrimatesParams,
    insects_p: InsectsParams,
    frogs_p: FrogsParams,
    rain_p: RainParams,
    /// How wet the canopy is, 0..1 (it drips while wet).
    wet: f32,
    /// Rain level actually rendered (fades in and out).
    rain_on: f32,
    drops: [Drop; DRIPS],
    thud_bp: [Svf; DRIPS],
    rng: Rng,
    lp: [OnePole; 2],
}

/// Pieces of the day, by the hour (0..24).
struct Day {
    /// Tropical birds: a dawn chorus, quieter in the midday heat, silent soon after sunset.
    bird: f32,
    howl: f32,
    gibbon: f32,
    monkey: f32,
    cicada: f32,
    frog: f32,
}

fn day(hour: f32) -> Day {
    Day {
        // Howlers roar at first light, again in the evening, now and then by day.
        bird: table(&[(4.6, 0.0), (5.3, 0.8), (6.0, 1.0), (8.0, 0.9), (11.0, 0.55), (15.0, 0.55), (17.0, 0.8), (18.3, 0.45), (18.9, 0.0)], hour),
        howl: table(&[(3.5, 0.0), (4.5, 0.6), (5.0, 1.0), (6.5, 1.0), (8.0, 0.3), (10.0, 0.12), (16.0, 0.12), (17.5, 0.5), (18.5, 0.5), (19.5, 0.0)], hour),
        // Gibbons sing in the early morning.
        gibbon: table(&[(5.0, 0.0), (6.0, 0.8), (7.0, 1.0), (9.5, 0.7), (11.0, 0.0)], hour),
        monkey: table(&[(5.5, 0.0), (7.0, 0.6), (11.0, 0.5), (14.0, 0.3), (17.0, 0.6), (18.5, 0.0)], hour),
        // The cicada wall builds with the heat and bursts out again at dusk.
        cicada: table(&[(6.0, 0.0), (8.0, 0.4), (10.0, 0.8), (14.0, 1.0), (16.5, 0.7), (17.5, 1.0), (18.5, 1.0), (19.3, 0.0)], hour),
        // Frogs from dusk, through the night, fading at dawn; a few by day.
        frog: table(&[(0.0, 1.0), (4.5, 0.8), (6.0, 0.15), (17.0, 0.15), (18.5, 0.8), (20.0, 1.0), (24.0, 1.0)], hour),
    }
}

impl Jungle {
    /// Set every layer's params from ours (cheap: copies and a few products).
    fn configure(&mut self, p: &JungleParams, density: f32, width: f32) {
        let asia = p.region >= 0.5;
        let none = BirdsParams {
            blackbird: 0.0,
            robin: 0.0,
            chaffinch: 0.0,
            great_tit: 0.0,
            cuckoo: 0.0,
            wood_pigeon: 0.0,
            collared_dove: 0.0,
            crow: 0.0,
            sparrow: 0.0,
            skylark: 0.0,
            gull: 0.0,
            woodpecker: 0.0,
            tropical: 0.0,
            owl: 0.0,
            nightingale: 0.0,
            ..Default::default()
        };
        self.birds_p = if asia {
            BirdsParams { kookaburra: 0.5, tropical: 1.0, ..none }
        } else {
            BirdsParams { macaw: 0.6, toucan: 0.5, piha: 0.45, bellbird: 0.35, oropendola: 0.6, ..none }
        };
        let bp = &mut self.birds_p;
        bp.voices = (4.0 + 10.0 * density).round();
        bp.gaps = 0.45;
        bp.distance = 0.3 + 0.6 * p.distance;
        bp.reverb = 0.55;
        bp.rt60 = 2.2;
        bp.width = width;
        let troop = |kind: f32, size: f32, contagion: f32| PrimatesParams {
            kind,
            size,
            contagion,
            distance: 0.35 + 0.6 * p.distance,
            reverb: 0.55,
            rt60: 2.4,
            width,
            ..Default::default()
        };
        self.howlers_p = troop(0.0, (2.0 + 4.0 * density).round(), 0.75);
        self.gibbons_p = troop(1.0, 2.0, 0.9);
        self.monkeys_p = troop(2.0, (2.0 + 5.0 * density).round(), 0.5);
        self.insects_p = InsectsParams {
            cricket_hz: 6200.0,
            crickets: 14.0,
            pulses: 3.0,
            pulse_ms: 8.0,
            rate: 2.2,
            sync: 0.1,
            chorus: 0.7,
            cicada_level: 0.0,
            trop_level: 1.0,
            trop_count: 6.0,
            trop_burst: if asia { 0.15 } else { 1.0 },
            trop_pulse: if asia { 0.0 } else { 0.7 },
            trop_whine: if asia { 1.0 } else { 0.0 },
            trop_wall: 0.7,
            distance: 0.3 + 0.6 * p.distance,
            width,
            ..Default::default()
        };
        self.frogs_p = FrogsParams {
            frogs: 12.0,
            treefrog: 0.25,
            bullfrog: 0.0,
            chorus_frog: 0.0,
            toad: 0.0,
            woodfrog: 0.0,
            tink: 1.0,
            whistle: 0.9,
            coqui: 2.0 * p.coqui,
            turns: 0.4,
            distance: 0.3 + 0.6 * p.distance,
            reverb: 0.45,
            width,
            ..Default::default()
        };
        self.rain_p = RainParams {
            drop_hz: 3000.0,
            drop_spread: 1.8,
            drop_res: 0.6,
            drops_level: 0.24,
            bed_level: 0.3,
            bed_hz: 1800.0,
            splat_level: 0.12,
            splat_hz: 400.0,
            size_spread: 0.45,
            wander: 0.3,
            roof_rate: 120.0,
            roof_hz: 700.0,
            roof_level: 0.35,
            ..Default::default()
        };
    }

    fn render(&mut self, x: &[f32], p: &JungleParams, width: f32, left: &mut [f32], right: &mut [f32]) {
        let (sr, n) = (self.sr, left.len());
        let dt = n as f32 / sr;
        let (time, rain, density) = (x[0].rem_euclid(1.0), x[1].clamp(0.0, 1.0), x[2].clamp(0.0, 1.0));
        let hour = time * 24.0;
        self.configure(p, density, width);
        let d = day(hour);
        // A downpour hushes birds and insects; a wet forest makes the frogs call.
        let hush = 1.0 - 0.75 * rain;
        self.wet += (rain - self.wet) * (1.0 - (-dt / if rain > self.wet { 20.0 } else { p.dry_s / 3.0 }).exp());
        left.iter_mut().chain(right.iter_mut()).for_each(|s| *s = 0.0);
        let mut l = [0.0f32; BLOCK];
        let mut r = [0.0f32; BLOCK];
        let (l, r) = (&mut l[..n], &mut r[..n]);
        let add = |left: &mut [f32], right: &mut [f32], l: &[f32], r: &[f32], g: f32| {
            for i in 0..n {
                left[i] += l[i] * g;
                right[i] += r[i] * g;
            }
        };
        // Birds: their own dawn, day and dusk.
        if p.birds > 0.0 {
            // The chorus is driven by our own tropical day; `birds` is held at its full-day hour.
            self.birds.block_stereo(&[(0.35 + 0.65 * density) * hush * d.bird, BIRD_HOUR], &self.birds_p, l, r);
            add(left, right, l, r, p.birds);
        }
        // Primates.
        for (k, level, curve) in [(0, p.howlers, d.howl), (1, p.gibbons, d.gibbon), (2, p.monkeys, d.monkey)] {
            if level <= 0.0 {
                continue;
            }
            let x = [curve * (0.5 + 0.5 * density) * (1.0 - 0.5 * rain), 0.0];
            match k {
                0 => self.howlers.block_stereo(&x, &self.howlers_p, l, r),
                1 => self.gibbons.block_stereo(&x, &self.gibbons_p, l, r),
                _ => self.monkeys.block_stereo(&x, &self.monkeys_p, l, r),
            }
            // Howlers roar from far off, but they carry.
            let g = if k == 0 { 2.5 } else { 1.0 };
            add(left, right, l, r, level * g);
        }
        // Insects: the cicada wall by day; katydids and crickets by night.
        if p.insects > 0.0 {
            let x = [0.75, (0.3 + 0.7 * density) * (1.0 - 0.6 * rain), d.cicada * hush];
            self.insects.block_stereo(&x, &self.insects_p, l, r);
            // The cicada wall is the loudest thing in the forest by day; the night's katydids
            // are softer.
            add(left, right, l, r, p.insects * (1.0 + 2.2 * d.cicada));
        }
        // Frogs.
        if p.frogs > 0.0 {
            let x = [((d.frog + 0.4 * self.wet) * (0.4 + 0.6 * density)).min(1.0), 0.7];
            self.frogs.block_stereo(&x, &self.frogs_p, l, r);
            add(left, right, l, r, p.frogs);
        }
        // Rain on the canopy (mono, filtered by the leaves above).
        let want = if p.rain > 0.0 && rain > 0.003 { 1.0 } else { 0.0 };
        self.rain_on += (want - self.rain_on) * (1.0 - (-dt / 0.5).exp());
        if self.rain_on > 1e-3 {
            self.rain.block(&[rain, 0.35], &self.rain_p, l);
            let g = p.rain * self.rain_on * 0.8;
            for i in 0..n {
                left[i] += l[i] * g;
                right[i] += l[i] * g;
            }
        }
        self.render_drips(p, width, density, left, right);
        // The layers sum hot; this keeps a teeming forest below full scale.
        let gain = p.gain * MIX;
        for i in 0..n {
            left[i] *= gain;
            right[i] *= gain;
        }
    }

    /// Big drops falling from the canopy onto broad leaves: a short ring (1-4 kHz) and a soft
    /// thud, at random places, while the canopy is wet.
    fn render_drips(&mut self, p: &JungleParams, width: f32, density: f32, left: &mut [f32], right: &mut [f32]) {
        let (sr, n) = (self.sr, left.len());
        let rate = p.drip * self.wet * (10.0 + 50.0 * density);
        if rate < 0.01 && self.drops.iter().all(|d| d.left <= 0.0) {
            return;
        }
        let chance = rate / sr;
        let air = hz_coef(9000.0, sr);
        for i in 0..n {
            if self.rng.chance(chance) {
                if let Some(k) = self.drops.iter().position(|d| d.left <= 0.0) {
                    let near = self.rng.next_f32();
                    let hz = 900.0 * 2.0f32.powf(2.0 * self.rng.next_f32());
                    let t60 = self.rng.range(0.012, 0.035);
                    let level = 0.04 + 0.16 * near * near;
                    let (gl, gr) = balance(self.rng.next_bipolar() * width);
                    self.drops[k] = Drop { left: t60, phase: 0.0, hz, decay: (-6.9 / (t60 * sr)).exp(), level, ring: 1.0, thud: 1.0, gl, gr };
                    self.thud_bp[k].set(FilterMode::BandPass, self.rng.range(250.0, 700.0), 0.5, sr);
                }
            }
            let (mut yl, mut yr) = (0.0, 0.0);
            for (dr, bp) in self.drops.iter_mut().zip(self.thud_bp.iter_mut()) {
                if dr.left <= 0.0 {
                    continue;
                }
                dr.left -= 1.0 / sr;
                dr.phase = (dr.phase + dr.hz / sr).fract();
                // The drop's pitch falls a little as it spreads on the leaf.
                dr.hz *= 0.99995;
                let ring = (TAU * dr.phase).sin() * dr.level * dr.ring;
                let thud = bp.tick(self.rng.next_bipolar() * dr.level * dr.thud) * 0.6;
                dr.ring *= dr.decay;
                dr.thud *= dr.decay * dr.decay;
                if dr.left <= 0.0 {
                    bp.reset();
                }
                let y = ring + thud;
                yl += y * dr.gl;
                yr += y * dr.gr;
            }
            let yl = self.lp[0].lp(yl, air);
            let yr = self.lp[1].lp(yr, air);
            left[i] += yl;
            right[i] += yr;
        }
    }

    fn make(sr: f32) -> Self {
        let mut howlers = Primates::new(sr);
        let mut gibbons = Primates::new(sr);
        let mut monkeys = Primates::new(sr);
        let x = [0.0, 0.0];
        howlers.snap(&x, &PrimatesParams { kind: 0.0, ..Default::default() });
        gibbons.snap(&x, &PrimatesParams { kind: 1.0, ..Default::default() });
        monkeys.snap(&x, &PrimatesParams { kind: 2.0, ..Default::default() });
        Jungle {
            sr,
            birds: Birds::new(sr),
            howlers,
            gibbons,
            monkeys,
            insects: Insects::new(sr),
            frogs: Frogs::new(sr),
            rain: Rain::new(sr),
            birds_p: BirdsParams::default(),
            howlers_p: PrimatesParams::default(),
            gibbons_p: PrimatesParams::default(),
            monkeys_p: PrimatesParams::default(),
            insects_p: InsectsParams::default(),
            frogs_p: FrogsParams::default(),
            rain_p: RainParams::default(),
            wet: 0.0,
            rain_on: 0.0,
            drops: [Drop::default(); DRIPS],
            thud_bp: [Svf::default(); DRIPS],
            rng: Rng::new(mix_seed(0x1A_0001)),
            lp: [OnePole::default(); 2],
        }
    }
}

impl Generator for Jungle {
    type P = JungleParams;
    const NAME: &'static str = "jungle";
    const CATEGORY: &'static str = "nature";
    const DOC: &'static str = "A living rainforest through the day: howler monkeys at dawn, macaws, toucans, the screaming piha and bellbirds, the cicada wall in the heat, frogs and katydids at night, rain on the canopy and drips after it. Built from the birds, primates, insects, frogs and rain generators.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "time_of_day", default: 0.25, doc: "0 = midnight, 0.25 = 06:00 (dawn: howlers, birds), 0.5 = noon (cicadas), 0.77 = 18:30 (dusk cicadas, frogs), 1 = midnight" },
        InputSpec { name: "rain", default: 0.0, doc: "0 = dry, 1 = downpour; the canopy keeps dripping for `canopy/dry_s` after" },
        InputSpec { name: "density", default: 0.6, doc: "How many animals: a thin forest to a teeming one" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 1.0;

    fn presets() -> Vec<(&'static str, JungleParams)> {
        vec![
            ("Amazon", JungleParams::default()),
            ("Asia-Pacific", JungleParams { region: 1.0, howlers: 0.0, gibbons: 0.9, monkeys: 0.4, ..Default::default() }),
            ("Island night", JungleParams { birds: 0.3, howlers: 0.0, monkeys: 0.0, coqui: 1.0, frogs: 1.0, ..Default::default() }),
        ]
    }

    fn snap(&mut self, x: &[f32], p: &JungleParams) {
        let density = x[2].clamp(0.0, 1.0);
        self.configure(p, density, p.width);
        self.wet = x[1].clamp(0.0, 1.0);
        self.rain_on = if x[1] > 0.003 { 1.0 } else { 0.0 };
        let time = x[0].rem_euclid(1.0);
        let d = day(time * 24.0);
        self.birds.snap(&[(0.5 + 0.5 * density) * d.bird, BIRD_HOUR], &self.birds_p);
        self.howlers.snap(&[d.howl, 0.0], &self.howlers_p);
        self.gibbons.snap(&[d.gibbon, 0.0], &self.gibbons_p);
        self.monkeys.snap(&[d.monkey, 0.0], &self.monkeys_p);
    }

    fn new(sr: f32) -> Self {
        Self::make(sr)
    }

    fn block(&mut self, x: &[f32], p: &JungleParams, out: &mut [f32]) {
        let mut right = [0.0f32; BLOCK];
        let n = out.len();
        self.render(x, p, 0.0, out, &mut right[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &JungleParams, left: &mut [f32], right: &mut [f32]) {
        self.render(x, p, p.width, left, right);
    }
}
