//! Continuous magic: a spell charging up (by element), a magic shield's hum and the ring when it
//! is hit, a swirling portal, a humming crystal.
//!
//! Magic has no recording of its own, so each element borrows a real source's character,
//! measured on CC0 recordings in `target/refs/fantasy`: fire is a gas flame's roar under short
//! broadband crackles (`fire_whoosh`, `torch`); ice is tiny glass and ice ticks, bright and dry
//! (`ice`, `glass_clink`); lightning is a spark gap's dense, very short clicks and a mains buzz
//! (`electric`); water is bubbles (Minnaert pings, as `stream`); earth a low rumble with stones
//! knocking; arcane rubbed glass and singing bowls: a few pure partials, each a beating pair
//! (`singing_bowl`, `magic_reference`).

use super::{blend, bp_norm, fold, instance_seed, material_modes, smoothstep, PieceMode, Pieces, Sine, Stage, Thump};
use crate::blocks::{mix_seed, Brown, SlowNoise, BLOCK};
use crate::dsp::{minnaert_hz, size_scale, Bubbles};
use crate::filter::{FilterMode, Svf};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{GAIN, UNIT};

pub(crate) const ELEMENT: InputSpec = InputSpec {
    name: "element",
    default: 0.0,
    doc: "0 fire, 0.2 ice, 0.4 lightning, 0.6 water, 0.8 earth, 1 arcane (between two blends them)",
};
const DISTANCE: InputSpec = InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = far off (duller, quieter, roomier)" };

/// Glass modes (from `strike`'s drinking glass), ringing `ring` times as long.
pub(crate) fn glass(ring: f32) -> [PieceMode; 6] {
    material_modes(2, [0, 1, 2, 3, 4, 5], ring)
}

/// A chime: a hanging tube's free-free bar modes 1 : 2.76 : 5.40, the second pair beating, for
/// healing and arcane bells. Wind chimes (`target/refs/fantasy/wind_chimes`: giddster 437337,
/// Anthousai 398496) ring 1.2-2 kHz with partials up to ~4 kHz, centroid 0.8-2 kHz; a struck
/// wine glass rings its fundamental with a clean octave above.
pub(crate) fn chime(ring: f32) -> [PieceMode; 6] {
    [(1.0, 2.2 * ring, 1.0), (1.0023, 1.8 * ring, 0.5), (2.0, 1.0 * ring, 0.12), (2.76, 0.9 * ring, 0.3), (2.765, 0.8 * ring, 0.15), (5.40, 0.35 * ring, 0.08)]
}

/// Stone modes (from `strike`'s cobblestones).
pub(crate) fn stone(ring: f32) -> [PieceMode; 6] {
    material_modes(3, [1, 3, 4, 5, 6, 7], ring)
}

/// Short broadband clicks of power-law sizes through a wide band: fire's crackle, a spark gap.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Crackle {
    env: f32,
    bp: Svf,
    k: f32,
}

impl Crackle {
    /// Per block: band centre and click length.
    pub fn set(&mut self, hz: f32, ms: f32, sr: f32) {
        self.bp.set(FilterMode::BandPass, hz.min(0.4 * sr), 0.1, sr);
        self.k = (-1.0 / (ms * 0.001 * sr)).exp();
    }

    /// `p`: chance of a click this sample.
    #[inline]
    pub fn tick(&mut self, rng: &mut Rng, white: f32, p: f32) -> f32 {
        if p > 0.0 && rng.next_f32() < p {
            let u = rng.next_f32();
            self.env = self.env.max(u * u * u);
        }
        self.env *= self.k;
        self.bp.tick(white) * self.env * 1.9
    }
}

/// Level of each element's texture, so that every element charges about as loud (measured as
/// momentary loudness at full charge): fire's roar and earth's rumble carry far more energy than
/// ice's tinkle or water's bubbles.
const TEXTURE_GAIN: [f32; 6] = [0.18, 2.2, 2.5, 8.0, 0.21, 1.0];

/// The six elements' textures at a given strength `c` (0..1), mixed by weight: what a charge holds
/// and what a cast's tail is made of.
pub(crate) struct Textures {
    rng: Rng,
    noise: Noise,
    brown: Brown,
    roar: Svf,
    flutter: SlowNoise,
    crackle: Crackle,
    spark: Crackle,
    frost: Crackle,
    buzz_ph: f32,
    buzz: Svf,
    arcs: SlowNoise,
    pub bubbles: Bubbles,
    swirl: [Svf; 2],
    swirl_lfo: f32,
    rumble: [Svf; 2],
    pub glass: Pieces<10>,
    pub stones: Pieces<6>,
    glass_modes: [PieceMode; 6],
    stone_modes: [PieceMode; 6],
    hum: [Sine; 4],
    trem: f32,
    rot: f32,
    debt: [f32; 4],
}

impl Textures {
    pub fn new(seed: u32) -> Self {
        Textures {
            rng: Rng::new(mix_seed(seed ^ 0x7E01)),
            noise: Noise::new(mix_seed(seed ^ 0x7E02)),
            brown: Brown::default(),
            roar: Svf::default(),
            flutter: SlowNoise::new(seed ^ 0x7E03),
            crackle: Crackle::default(),
            spark: Crackle::default(),
            frost: Crackle::default(),
            buzz_ph: 0.0,
            buzz: Svf::default(),
            arcs: SlowNoise::new(seed ^ 0x7E04),
            bubbles: Bubbles::new(),
            swirl: [Svf::default(); 2],
            swirl_lfo: 0.0,
            rumble: [Svf::default(); 2],
            glass: Pieces::new(),
            stones: Pieces::new(),
            glass_modes: glass(1.0),
            stone_modes: stone(1.0),
            hum: [Sine::default(); 4],
            trem: 0.0,
            rot: 0.0,
            debt: [0.0; 4],
        }
    }

    /// Render a block at strength `c`, element weights `w`, pitch factor `pitch`, into mid/side.
    pub fn render(&mut self, c: f32, w: &[f32; 6], pitch: f32, hum_level: f32, left: &mut [f32], right: &mut [f32], sr: f32) {
        let n = left.len();
        let dt = n as f32 / sr;
        let c = c.clamp(0.0, 1.2);
        let g: [f32; 6] = core::array::from_fn(|k| w[k] * TEXTURE_GAIN[k]);
        let fl = 1.0 + 0.5 * self.flutter.advance(6.0 + 8.0 * c, dt);
        self.roar.set(FilterMode::LowPass, (220.0 + 900.0 * c) * pitch, 0.3, sr);
        self.crackle.set(2400.0, 1.5, sr);
        self.spark.set(5000.0, 0.6, sr);
        self.frost.set(6500.0, 0.4, sr);
        self.buzz.set(FilterMode::BandPass, 1300.0 * pitch, 0.5, sr);
        self.swirl_lfo += (0.4 + 1.2 * c) * dt;
        let sw = (TAU * self.swirl_lfo).sin();
        self.swirl[0].set(FilterMode::BandPass, (700.0 + 450.0 * sw) * pitch, 0.6, sr);
        self.swirl[1].set(FilterMode::BandPass, (700.0 - 450.0 * sw) * pitch * 1.3, 0.6, sr);
        for f in self.rumble.iter_mut() {
            f.set(FilterMode::LowPass, (70.0 + 140.0 * c) * pitch, 0.2, sr);
        }
        self.rot += (0.25 + 1.2 * c) * dt;
        let pan = (TAU * self.rot).sin();
        let arc = (0.5 + 0.5 * self.arcs.advance(9.0, dt)).powi(3);
        // Spawned events: ice and arcane glass, earth stones, water bubbles (per second).
        let rates = [(2.0 + 30.0 * c) * w[1] + (1.0 + 10.0 * c) * w[5], (2.0 + 25.0 * c) * w[4], (12.0 + 120.0 * c) * w[3], 0.0];
        for (d, r) in self.debt.iter_mut().zip(rates) {
            *d += r * dt;
        }
        while self.debt[0] >= 1.0 {
            self.debt[0] -= 1.0;
            let arcane = w[5] / (w[1] + w[5]).max(1e-3);
            let (hz, lvl) = if self.rng.next_f32() < arcane {
                // Arcane sparkles sit on a pentatonic ladder.
                const LADDER: [f32; 6] = [1.0, 1.125, 1.25, 1.5, 1.667, 2.0];
                (880.0 * LADDER[(self.rng.next_f32() * 6.0) as usize % 6] * (1.0 + c), TEXTURE_GAIN[5])
            } else {
                (1500.0 + 3000.0 * self.rng.next_f32(), TEXTURE_GAIN[1])
            };
            let u = self.rng.next_f32();
            self.glass.spawn(0.0, hz * pitch, &self.glass_modes, 0.5 + 2.0 * w[5], 0.02 * lvl * (0.3 + u * u) * (0.4 + c), self.rng.next_bipolar() * 0.8, sr);
        }
        while self.debt[1] >= 1.0 {
            self.debt[1] -= 1.0;
            let u = self.rng.next_f32();
            self.stones.spawn(0.0, (500.0 + 1200.0 * self.rng.next_f32()) * pitch, &self.stone_modes, 0.6, 0.12 * (0.2 + u * u) * (0.4 + c), self.rng.next_bipolar() * 0.7, sr);
        }
        while self.debt[2] >= 1.0 {
            self.debt[2] -= 1.0;
            let r = 1.5 + 5.0 * self.rng.next_f32().powi(2);
            self.bubbles.spawn(minnaert_hz(r) * pitch, 0.05 * (0.3 + 0.7 * self.rng.next_f32()), 0.04, 1.0, sr);
        }
        let hum_f = 55.0 * (2.0 * c).exp2() * pitch;
        let ks = bp_norm(0.6);
        let kb = bp_norm(0.5);
        let crackle_p = (4.0 + 70.0 * c) * w[0] / sr;
        let spark_p = (30.0 + 500.0 * c) * arc * w[2] / sr;
        let frost_p = 220.0 * c * w[1] / sr;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            // Only the elements in the mix are computed.
            let wn = self.noise.white();
            let rng = &mut self.rng;
            let b = if g[0] > 0.0 || g[4] > 0.0 { self.brown.tick(wn) * 6.0 } else { 0.0 };
            // Fire: roar and crackle.
            let fire = if g[0] > 0.0 { self.roar.tick(b) * fl * (0.2 + 0.8 * c) * 0.5 + self.crackle.tick(rng, wn, crackle_p) * (0.4 + 0.6 * c) } else { 0.0 };
            // Ice: frost forming, a fine crackle.
            let ice = if g[1] > 0.0 { self.frost.tick(rng, wn, frost_p) * 0.5 } else { 0.0 };
            // Lightning: sparks and a mains-like buzz that rises with the charge.
            let elec = if g[2] > 0.0 {
                self.buzz_ph = (self.buzz_ph + (100.0 + 120.0 * c) * pitch / sr).fract();
                let saw = 2.0 * self.buzz_ph - 1.0;
                self.spark.tick(rng, wn, spark_p) * 0.9 + self.buzz.tick(saw) * kb * (0.03 + 0.12 * c) * (0.4 + arc)
            } else {
                0.0
            };
            // Water: bubbles and a swirling wash.
            let wash = if g[3] > 0.0 { (self.swirl[0].tick(wn) + self.swirl[1].tick(-wn)) * ks * 0.05 * (0.3 + c) } else { 0.0 };
            let water = self.bubbles.tick() + wash;
            // Earth: a low rumble.
            let rum = if g[4] > 0.0 { let a = self.rumble[0].tick(b); self.rumble[1].tick(a) * (0.3 + 0.9 * c) * 0.9 } else { 0.0 };
            let (gm, gs) = self.glass.tick();
            let (sm, ss) = self.stones.tick();
            // The hum under every element: a chord that rises with the charge.
            let hum = if hum_level > 0.0 {
                self.trem = (self.trem + (3.0 + 6.0 * c) / sr).fract();
                let tr = 0.8 + 0.2 * (TAU * self.trem).sin();
                (self.hum[0].tick(hum_f, sr) + 0.6 * self.hum[1].tick(hum_f * 1.501, sr) + 0.5 * self.hum[2].tick(hum_f * 2.003, sr) + 0.25 * self.hum[3].tick(hum_f * 3.0, sr)) * tr
            } else {
                0.0
            };
            let m = fire * g[0] + ice * g[1] + elec * g[2] + water * g[3] + rum * g[4] + gm + sm + hum * hum_level;
            let s = (fire * g[0] * 0.3 + water * g[3] * 0.6 + elec * g[2] * 0.3) * pan + gs + ss;
            *l = m;
            *r = s;
        }
        self.glass.end_block();
        self.stones.end_block();
        self.bubbles.end_block(1e-5);
    }
}

// ---------------------------------------------------------------------------------------------
// spell_charge
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A spell charging up.
    SpellChargeParams / SpellChargeParamId {
        texture: "charge/texture" = 1.0, GAIN;
        hum: "charge/hum" = 1.0, GAIN;
        pitch: "charge/pitch_semitones" = 0.0, crate::params::lin(-12.0, 12.0);
        room: "space/room" = 0.2, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct SpellCharge {
    sr: f32,
    tex: Textures,
    stage: Stage,
}

impl Generator for SpellCharge {
    type P = SpellChargeParams;
    const NAME: &'static str = "spell_charge";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A spell charging in the hands, by element: fire roars and crackles, ice frosts and tinkles, lightning sparks and buzzes, \
        water bubbles and swirls, earth rumbles and grinds, arcane shimmers. A rising hum under all of it. Ramp `charge` while the button is held; \
        silent at 0. Pair it with `spell_cast` on release.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "charge", default: 0.0, doc: "0 nothing .. 1 fully charged: louder, denser, higher" },
        ELEMENT,
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.08;

    fn presets() -> Vec<(&'static str, SpellChargeParams)> {
        vec![
            ("Pure tone", SpellChargeParams { texture: 0.4, hum: 1.8, ..Default::default() }),
            ("Raw", SpellChargeParams { texture: 1.4, hum: 0.6, ..Default::default() }),
            ("Temple", SpellChargeParams { room: 0.55, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        SpellCharge { sr, tex: Textures::new(instance_seed(0xC4A6_0000)), stage: Stage { far_hz: 2000.0, ..Stage::new(sr) } }
    }

    fn block(&mut self, x: &[f32], p: &SpellChargeParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &SpellChargeParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let c = x[0].clamp(0.0, 1.0);
        let w = blend::<6>(x[1]);
        self.stage.set(x[2], p.room, 1.2, p.width, sr);
        let hum = p.hum * 0.05 * c.powf(0.8) * (1.0 + 2.0 * w[5]);
        self.tex.render(c, &w, (p.pitch / 12.0).exp2(), hum, left, right, sr);
        let level = smoothstep(0.0, 0.08, c) * p.texture.max(0.0) * c.powf(0.7);
        let lh = smoothstep(0.0, 0.08, c);
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (a, b) = self.stage.tick(*l * level.max(lh * 0.0), *r * level);
            *l = a * p.gain;
            *r = b * p.gain;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// magic_shield
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A magic barrier: its hum, and its ring when struck.
    MagicShieldParams / MagicShieldParamId {
        pitch_hz: "hum/hz" = 82.0, crate::params::exp(40.0, 300.0);
        hum: "hum/level" = 1.0, GAIN;
        shimmer: "hum/shimmer" = 1.0, GAIN;
        ring: "hit/ring" = 1.0, GAIN;
        ripple: "hit/ripple" = 1.0, GAIN;
        room: "space/room" = 0.2, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct MagicShield {
    sr: f32,
    rng: Rng,
    noise: Noise,
    hum: [Sine; 5],
    side: [Sine; 2],
    buzz_ph: f32,
    buzz: Svf,
    shimmer: Svf,
    shim_lfo: SlowNoise,
    crackle: Crackle,
    glass: Pieces<6>,
    modes: [PieceMode; 6],
    thump: Thump,
    ripple: f32,
    ripple_ph: f32,
    flare: f32,
    flicker: f32,
    stage: Stage,
}

impl Generator for MagicShield {
    type P = MagicShieldParams;
    const NAME: &'static str = "magic_shield";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A magic barrier: a humming chord with a glassy shimmer while `strength` is up (raising it from 0 is the shield coming up), \
        trigger() for a hit (a glassy ring and a ripple through the hum, as hard as `impact`); `damage` makes it flicker and crackle as it fails.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "strength", default: 0.0, doc: "0 down (silent) .. 1 full strength: louder and brighter" },
        InputSpec { name: "impact", default: 0.7, doc: "Force of the next hit (trigger()): 0 a pebble .. 1 a giant's blow" },
        InputSpec { name: "damage", default: 0.0, doc: "0 intact .. 1 about to break: flicker, crackle, a wavering pitch" },
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.15;

    fn presets() -> Vec<(&'static str, MagicShieldParams)> {
        vec![
            ("Ward", MagicShieldParams { pitch_hz: 140.0, shimmer: 1.4, ..Default::default() }),
            ("Bulwark", MagicShieldParams { pitch_hz: 55.0, hum: 1.3, shimmer: 0.6, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x5D1E_0000);
        MagicShield {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            hum: [Sine::default(); 5],
            side: [Sine::default(); 2],
            buzz_ph: 0.0,
            buzz: Svf::default(),
            shimmer: Svf::default(),
            shim_lfo: SlowNoise::new(seed ^ 3),
            crackle: Crackle::default(),
            glass: Pieces::new(),
            modes: glass(2.5),
            thump: Thump::default(),
            ripple: 0.0,
            ripple_ph: 0.0,
            flare: 0.0,
            flicker: 1.0,
            stage: Stage { far_hz: 2000.0, ..Stage::new(sr) },
        }
    }

    fn trigger(&mut self, x: &[f32], p: &MagicShieldParams) {
        let sr = self.sr;
        let a = x[1].clamp(0.0, 1.0) * (0.3 + 0.7 * x[0].clamp(0.0, 1.0).max(0.2));
        let base = p.pitch_hz * 8.0;
        for k in 0..3 {
            let hz = base * (1.0 + 0.5 * k as f32) * (1.0 + 0.04 * self.rng.next_bipolar());
            self.glass.spawn(0.004 * k as f32, hz, &self.modes, 1.0, a * p.ring * 0.05 * (1.0 - 0.25 * k as f32), self.rng.next_bipolar() * 0.6, sr);
        }
        self.thump.hit(a * 0.25, 90.0, 50.0, 0.15, sr);
        self.ripple = self.ripple.max(a * p.ripple);
        self.flare = self.flare.max(a);
    }

    fn block(&mut self, x: &[f32], p: &MagicShieldParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &MagicShieldParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let (st, dmg) = (x[0].clamp(0.0, 1.0), x[2].clamp(0.0, 1.0));
        self.ripple *= (-dt / 0.35).exp();
        self.flare *= (-dt / 0.25).exp();
        // Failing: the hum drops out for moments, more often the worse the damage.
        if dmg > 0.05 && self.rng.next_f32() < dmg * 6.0 * dt {
            self.flicker = 0.1 + 0.4 * self.rng.next_f32();
        }
        self.flicker += (1.0 - self.flicker) * (1.0 - (-dt / 0.06).exp());
        let wobble = 1.0 + 0.012 * dmg * self.shim_lfo.advance(3.0, dt);
        let lvl = st.powf(0.8) * self.flicker * (1.0 + 1.5 * self.flare) * p.hum;
        let f = p.pitch_hz * (0.9 + 0.1 * st) * wobble;
        self.buzz.set(FilterMode::BandPass, f * 9.0, 0.5, sr);
        self.shimmer.set(FilterMode::BandPass, 4200.0 + 1500.0 * st, 0.55, sr);
        self.crackle.set(3500.0, 0.6, sr);
        let shim = (0.6 + 0.4 * self.shim_lfo.advance(1.3, dt)) * st * p.shimmer * 0.04;
        self.stage.set(x[3], p.room, 1.4, p.width, sr);
        let (kb, ks) = (bp_norm(0.5), bp_norm(0.55));
        let crack_p = dmg * dmg * 150.0 / sr;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            self.ripple_ph = (self.ripple_ph + 9.0 / sr).fract();
            let vib = 1.0 + 0.05 * self.ripple * (TAU * self.ripple_ph).sin();
            let ff = f * vib;
            let h = self.hum[0].tick(ff, sr) + 0.7 * self.hum[1].tick(ff * 2.0 + 0.7, sr) + 0.45 * self.hum[2].tick(ff * 3.0 - 1.1, sr) + 0.25 * self.hum[3].tick(ff * 5.0 + 1.9, sr);
            // A slowly beating pair either side: the shield's width.
            let sd = self.side[0].tick(ff * 2.0 - 0.9, sr) - self.side[1].tick(ff * 3.0 + 1.3, sr);
            self.buzz_ph = (self.buzz_ph + ff / sr).fract();
            let buzz = self.buzz.tick(2.0 * self.buzz_ph - 1.0) * kb * 0.15;
            let wn = self.noise.white();
            let sh = self.shimmer.tick(wn) * ks * shim;
            let cr = self.crackle.tick(&mut self.rng, wn, crack_p) * 0.5;
            let (gm, gs) = self.glass.tick();
            let m = (h * 0.1 + buzz * 0.8) * lvl + sh + cr + gm + self.thump.tick(sr);
            let s = sd * 0.025 * lvl + sh * 0.5 + gs;
            let (a, b) = self.stage.tick(m, s);
            *l = a * p.gain;
            *r = b * p.gain;
        }
        self.glass.end_block();
    }
}

// ---------------------------------------------------------------------------------------------
// portal
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A swirling magic portal.
    PortalParams / PortalParamId {
        drone: "portal/drone" = 1.0, GAIN;
        swirl: "portal/swirl" = 1.0, GAIN;
        spin: "portal/spin_hz" = 0.5, crate::params::exp(0.1, 3.0);
        sparkle: "portal/sparkle" = 1.0, GAIN;
        room: "space/room" = 0.3, UNIT;
        width: "space/width" = 0.9, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct Portal {
    sr: f32,
    rng: Rng,
    noise: Noise,
    brown: Brown,
    drone: [Sine; 4],
    swirl: [Svf; 2],
    sub: Svf,
    gust: SlowNoise,
    wobble: SlowNoise,
    spin: f32,
    crackle: Crackle,
    glass: Pieces<4>,
    modes: [PieceMode; 6],
    debt: f32,
    stage: Stage,
}

impl Generator for Portal {
    type P = PortalParams;
    const NAME: &'static str = "portal";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A magic portal or rift: a deep drone, a wash of air swirling around it (spinning across the stereo field, faster as it \
        grows), gusts, crackle and sparkle. `intensity` from a flicker to a roaring gate; silent at 0.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "intensity", default: 0.6, doc: "0 closed .. 1 roaring open: louder, faster spin, more crackle" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small rift (higher) .. 1 a great gate (deeper, slower)" },
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, PortalParams)> {
        vec![
            ("Rift", PortalParams { drone: 0.6, swirl: 1.3, spin: 1.1, ..Default::default() }),
            ("Ancient gate", PortalParams { drone: 1.4, spin: 0.25, room: 0.6, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0x9027_0000);
        Portal {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            brown: Brown::default(),
            drone: [Sine::default(); 4],
            swirl: [Svf::default(); 2],
            sub: Svf::default(),
            gust: SlowNoise::new(seed ^ 3),
            wobble: SlowNoise::new(seed ^ 4),
            spin: 0.0,
            crackle: Crackle::default(),
            glass: Pieces::new(),
            modes: glass(2.0),
            debt: 0.0,
            stage: Stage { far_hz: 2000.0, ..Stage::new(sr) },
        }
    }

    fn block(&mut self, x: &[f32], p: &PortalParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &PortalParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let (i, size) = (x[0].clamp(0.0, 1.0), x[1]);
        let big = size_scale(size).sqrt();
        self.spin += p.spin * (0.5 + 1.5 * i) / big * dt;
        let a = TAU * self.spin;
        let gust = 0.7 + 0.3 * self.gust.advance(0.7, dt);
        let wob = 1.0 + 0.01 * self.wobble.advance(0.3, dt);
        self.swirl[0].set(FilterMode::BandPass, (500.0 + 350.0 * a.sin()) * (0.8 + 0.6 * i) / big, 0.55, sr);
        self.swirl[1].set(FilterMode::BandPass, (800.0 + 500.0 * a.cos()) * (0.8 + 0.6 * i) / big, 0.6, sr);
        self.sub.set(FilterMode::LowPass, 90.0 / big, 0.2, sr);
        self.crackle.set(3000.0, 0.8, sr);
        self.debt += p.sparkle * 5.0 * i * dt;
        while self.debt >= 1.0 {
            self.debt -= 1.0;
            let u = self.rng.next_f32();
            self.glass.spawn(0.0, (2000.0 + 3500.0 * self.rng.next_f32()) / big.sqrt(), &self.modes, 1.0, 0.012 * (0.3 + u * u), self.rng.next_bipolar() * 0.9, sr);
        }
        self.stage.set(x[2], p.room, 2.0, p.width, sr);
        let lvl = smoothstep(0.0, 0.1, i) * (0.3 + 0.7 * i);
        let f = 48.0 / big * wob * (0.9 + 0.2 * i);
        let (k0, k1) = (bp_norm(0.55), bp_norm(0.6));
        let crack_p = i * i * 25.0 / sr;
        let (pa, pb) = (a.sin(), (a + 1.6).sin());
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let wn = self.noise.white();
            let d = self.drone[0].tick(f, sr) + 0.6 * self.drone[1].tick(f * 1.498, sr) + 0.4 * self.drone[2].tick(f * 2.01, sr) + 0.2 * self.drone[3].tick(f * 3.02, sr);
            let s0 = self.swirl[0].tick(wn) * k0;
            let s1 = self.swirl[1].tick(self.noise.white()) * k1;
            let sub = self.sub.tick(self.brown.tick(wn) * 4.0);
            let cr = self.crackle.tick(&mut self.rng, wn, crack_p) * 0.4;
            let (gm, gs) = self.glass.tick();
            let sw = p.swirl * 0.12 * gust;
            let m = (d * 0.05 * p.drone + sub * 0.4 * p.drone + (s0 + s1) * sw) * lvl + cr + gm;
            let s = (s0 * pa + s1 * pb) * sw * lvl + gs + cr * pa;
            let (ol, or) = self.stage.tick(m, s);
            *l = ol * p.gain;
            *r = or * p.gain;
        }
        self.glass.end_block();
    }
}

// ---------------------------------------------------------------------------------------------
// crystal
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A humming crystal.
    CrystalParams / CrystalParamId {
        hz: "crystal/hz" = 520.0, crate::params::exp(100.0, 2000.0);
        hum: "crystal/hum" = 1.0, GAIN;
        beat: "crystal/beat_hz" = 1.2, crate::params::exp(0.1, 8.0);
        ping: "touch/ring" = 1.0, GAIN;
        room: "space/room" = 0.3, UNIT;
        width: "space/width" = 0.7, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// Partials of a rubbed singing bowl or a sung glass (the crystal's hum): ratio, level. Rubbed,
/// they lock into harmonics (zambolino 439235: 633, 1266, 1898, 3199 Hz, the fundamental 27-34
/// dB over the rest; a sung wine glass, Anthousai 447799: 891 and 1770 Hz). Each is a pair of
/// close modes that beat.
const BOWL: [(f32, f32); 4] = [(1.0, 1.0), (2.0, 0.06), (3.0, 0.035), (5.05, 0.045)];
/// A struck bowl's modes (Vrymaa 785111: a beating pair at 2484 / 2590 Hz, then 6422 and 8637 Hz):
/// inharmonic, as a struck bowl is.
const STRUCK: [PieceMode; 6] = [(1.0, 4.0, 1.0), (1.042, 3.5, 0.7), (2.59, 1.6, 0.35), (3.48, 1.0, 0.25), (5.1, 0.5, 0.1), (7.3, 0.3, 0.05)];

pub struct Crystal {
    sr: f32,
    rng: Rng,
    partials: [[Sine; 2]; 4],
    breath: SlowNoise,
    glass: Pieces<4>,
    stage: Stage,
}

impl Generator for Crystal {
    type P = CrystalParams;
    const NAME: &'static str = "crystal";
    const CATEGORY: &'static str = "fantasy";
    const DOC: &'static str = "A humming magic crystal (a singing bowl's partials, each a slowly beating pair) whose hum swells with `glow`; \
        trigger() strikes it (a touch, a hit: a long glassy ring on the same partials). Crystal caves, glowing gems, a mage tower's focus.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "glow", default: 0.5, doc: "0 dormant (silent) .. 1 blazing: the hum's level and brightness" },
        InputSpec { name: "size", default: 0.5, doc: "0 a small shard (higher) .. 1 a great crystal (lower, longer ring)" },
        InputSpec { name: "force", default: 0.6, doc: "How hard the next trigger() strikes it" },
        DISTANCE,
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, CrystalParams)> {
        vec![
            ("Deep crystal", CrystalParams { hz: 180.0, beat: 0.6, ..Default::default() }),
            ("Shard", CrystalParams { hz: 1300.0, beat: 2.5, hum: 0.8, ..Default::default() }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xC7A1_0000);
        Crystal { sr, rng: Rng::new(mix_seed(seed ^ 1)), partials: [[Sine::default(); 2]; 4], breath: SlowNoise::new(seed ^ 2), glass: Pieces::new(), stage: Stage { far_hz: 2000.0, ..Stage::new(sr) } }
    }

    fn trigger(&mut self, x: &[f32], p: &CrystalParams) {
        let f = p.hz / size_scale(x[1]);
        let modes = STRUCK;
        let ring = size_scale(x[1]).sqrt();
        self.glass.spawn(0.0, f * (1.0 + 0.003 * self.rng.next_bipolar()), &modes, ring, x[2] * p.ping * 0.05, 0.3 * self.rng.next_bipolar(), self.sr);
    }

    fn block(&mut self, x: &[f32], p: &CrystalParams, out: &mut [f32]) {
        let mut r = [0.0; BLOCK];
        let n = out.len();
        self.block_stereo(x, p, out, &mut r[..n]);
        fold(out, &r[..n]);
    }

    fn block_stereo(&mut self, x: &[f32], p: &CrystalParams, left: &mut [f32], right: &mut [f32]) {
        let sr = self.sr;
        let n = left.len();
        let dt = n as f32 / sr;
        let g = x[0].clamp(0.0, 1.0);
        let f = p.hz / size_scale(x[1]);
        let breath = 0.75 + 0.25 * self.breath.advance(0.35, dt);
        self.stage.set(x[3], p.room, 2.0, p.width, sr);
        let lvl = g.powf(1.2) * breath * p.hum * 0.13;
        let mut lv = [0.0; 4];
        for (k, (_, l)) in BOWL.iter().enumerate() {
            // The upper partials come in as it glows brighter.
            lv[k] = l * if k == 0 { 1.0 } else { 3.0 * g.powf(0.5 + 0.5 * k as f32) };
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (mut m, mut s) = (0.0, 0.0);
            for (k, (ratio, _)) in BOWL.iter().enumerate() {
                let hz = f * ratio;
                let a = self.partials[k][0].tick(hz, sr);
                let b = self.partials[k][1].tick(hz + p.beat * (1.0 + 0.6 * k as f32), sr);
                m += (a + b) * lv[k];
                s += (a - b) * lv[k] * 0.5;
            }
            let (gm, gs) = self.glass.tick();
            let (ol, or) = self.stage.tick(m * lvl + gm, s * lvl + gs);
            *l = ol * p.gain;
            *r = or * p.gain;
        }
        self.glass.end_block();
    }
}
