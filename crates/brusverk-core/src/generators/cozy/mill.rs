//! Turning wood: a windmill (`windmill`), a water wheel (`water_wheel`) and a cart on a path
//! (`cart`). All continuous, driven by `speed`, with a rhythm locked to the rotation.
//!
//! Tuned on CC0 recordings in `target/refs/cozy/{mill,cart}`:
//!
//! * Windmill (craigsmith 675532, felix.blume 131924): wooden groans recurring every 1.6..2.1 s,
//!   squeak tones near 1.05..1.2 and 1.95 kHz; centroid ~790 Hz, hi% 6.
//! * Water wheel (ondrosik 195324, SamuelGremaud 544840): a low splash and knock pulse every
//!   ~0.75 s over flowing water, sparse drips; very little above 2.5 kHz (hi% 0.4).
//! * Cart (craigsmith 480023, bruno.auzet 538438): a 500 Hz..1 kHz rumble with loose wooden
//!   clacks and small crunches; hi% 3..15.
//! * Creaks everywhere use the door's measured stick-slip model ([`CREAK_BODY`]).

use super::{instance_seed, Ambience, Band, Dice, Grit, Knock, Mode};
use crate::blocks::{hz_coef, OnePole, SlowNoise};
use crate::dsp::{minnaert_hz, power_event, Bubbles};
use crate::filter::{FilterMode, Svf};

use crate::model::{Generator, InputSpec};
use crate::params::{exp, lin, GAIN, UNIT};

/// The body modes a creak rings, measured on a creaking door (RutgerMuller 104103): 850 Hz
/// strongest; 322, 562 and 1160 Hz at -4..-5 dB; 450, 615, 1380, 1660 and 2000 Hz below. Ratios re
/// the strongest. Short rings, so the 40 Hz stick-slip pulses stay separate (a buzz, not a tone).
pub const CREAK_BODY: [Mode; 9] = [(0.38, -4.0, 0.06), (0.53, -7.0, 0.05), (0.66, -4.0, 0.05), (0.72, -7.0, 0.05), (1.0, 0.0, 0.06), (1.36, -5.0, 0.04), (1.62, -8.0, 0.035), (1.95, -10.0, 0.03), (2.35, -12.0, 0.025)];

/// A wooden creak: stick-slip pulses whose rate glides through a burst, ringing the body's modes.
pub struct Creak {
    body: Knock,
    ph: f32,
    t: f32,
    len: f32,
    rates: (f32, f32, f32),
    level: f32,
}

impl Creak {
    pub fn new(sr: f32) -> Self {
        let mut body = Knock::new(sr);
        body.tune(&CREAK_BODY, 850.0, 1.0, 0.3);
        Creak { body, ph: 0.0, t: 0.0, len: 0.0, rates: (0.0, 0.0, 0.0), level: 0.0 }
    }

    /// Start a creak of `len` s whose pulse rate goes `a` -> `b` (at 40 %) -> `c` Hz, ringing
    /// the body with its strongest mode at `f1`.
    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, len: f32, a: f32, b: f32, c: f32, level: f32, f1: f32, pos: f32) {
        self.t = 0.0;
        self.len = len.max(0.02);
        self.rates = (a, b, c);
        self.level = level;
        self.body.tune(&CREAK_BODY, f1, 1.0, pos);
    }

    pub fn busy(&self) -> bool {
        self.t < self.len
    }

    /// Once per block.
    pub fn end_block(&mut self) -> bool {
        let ringing = self.body.end_block();
        if self.busy() {
            self.body.wake();
        }
        ringing || self.busy()
    }

    #[inline]
    pub fn tick(&mut self, jitter: f32, rng: &mut crate::math::Rng, dt: f32) -> f32 {
        if self.t >= self.len {
            return self.body.tick_in(0.0);
        }
        let u = self.t / self.len;
        self.t += dt;
        let (a, b, c) = self.rates;
        let rate = if u < 0.4 { a + (b - a) * (u / 0.4) } else { b + (c - b) * ((u - 0.4) / 0.6) };
        self.ph += rate * (1.0 + 0.15 * jitter) * dt;
        let mut imp = 0.0;
        if self.ph >= 1.0 {
            self.ph -= 1.0;
            let env = (u / 0.1).min(1.0) * ((1.0 - u) / 0.2).min(1.0) * (0.75 + 0.25 * jitter);
            imp = (1.0 + 0.3 * rng.next_bipolar()) * env * self.level;
        }
        self.body.tick_in(imp)
    }
}

// ---------------------------------------------------------------------------------------------
// windmill
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A wooden windmill: the sails sweeping past, the cap and shaft creaking once a turn, the
    /// wooden gears' teeth, and the millstones grinding when it works.
    WindmillParams / WindmillParamId {
        sails: "sails/count" = 4.0, lin(2.0, 8.0);
        turns: "sails/turns_per_second" = 0.35, lin(0.05, 1.0);
        whoosh_hz: "sails/hz" = 380.0, exp(100.0, 2000.0);
        creak: "creak/level" = 0.6, UNIT;
        creak_hz: "creak/hz" = 45.0, exp(15.0, 300.0);
        cogs: "gears/teeth" = 24.0, lin(6.0, 60.0);
        stones: "stones/level" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const COG: [Mode; 3] = [(1.0, 0.0, 0.05), (1.9, -4.0, 0.035), (3.0, -9.0, 0.02)];

/// Output levels, matched by LUFS to the recordings (a windmill turning about -19 LUFS close,
/// a water wheel -25..-32, a cart -26..-29).
const WINDMILL_LEVEL: f32 = 3.2;
const WHEEL_LEVEL: f32 = 6.0;
const CART_LEVEL: f32 = 2.0;

pub struct Windmill {
    sr: f32,
    dice: Dice,
    angle: f32,
    tooth: f32,
    whoosh: Svf,
    creak: Creak,
    jitter: SlowNoise,
    gust: SlowNoise,
    cog: Knock,
    stones: Grit,
    stone_band: Band,
    rumble: Band,
    space: Ambience,
}

impl Generator for Windmill {
    type P = WindmillParams;
    const NAME: &'static str = "windmill";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A wooden windmill turning: a whoosh as each sail sweeps down past you, the cap and shaft creaking once a turn, the \
        wooden gears' teeth knocking and, with `load`, the millstones grinding. `speed` 0 is becalmed.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 becalmed .. 1 a strong wind: turns, whoosh and creaks" },
        InputSpec { name: "load", default: 0.5, doc: "0 idling .. 1 grinding grain: the millstones' rumble and harder creaks" },
        InputSpec { name: "distance", default: 0.0, doc: "0 under the sails (or inside) .. 1 across the fields" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 1.5;

    fn presets() -> Vec<(&'static str, WindmillParams)> {
        let d = WindmillParams::default();
        vec![
            ("Outside", WindmillParams { stones: 0.2, ..d }),
            ("Inside the mill", WindmillParams { creak: 0.8, stones: 0.9, whoosh_hz: 250.0, room: 0.6, ..d }),
            ("Small farm mill", WindmillParams { sails: 6.0, turns: 0.6, whoosh_hz: 700.0, creak_hz: 80.0, stones: 0.0, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut cog = Knock::new(sr);
        cog.tune(&COG, 420.0, 1.0, 0.3);
        let seed = instance_seed(0x3171);
        Windmill {
            sr,
            dice: Dice::new(seed),
            angle: 0.0,
            tooth: 0.0,
            whoosh: Svf::default(),
            creak: Creak::new(sr),
            jitter: SlowNoise::new(seed ^ 1),
            gust: SlowNoise::new(seed ^ 2),
            cog,
            stones: Grit::default(),
            stone_band: Band::default(),
            rumble: Band::default(),
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &WindmillParams, out: &mut [f32]) {
        let (speed, load, distance) = (x[0], x[1], x[2]);
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = out.len() as f32 * dt;
        let gust = 1.0 + 0.12 * self.gust.advance(0.3, n);
        let rev = p.turns * speed * gust * (1.0 - 0.25 * load);
        let sails = p.sails.round().max(1.0);
        self.whoosh.set(FilterMode::BandPass, p.whoosh_hz * (0.7 + 0.6 * speed), 0.35, sr);
        self.stones.set(3.0, sr);
        self.stone_band.set(150.0, 900.0, sr);
        self.rumble.set(40.0, 220.0, sr);
        let before = self.angle * sails;
        for o in out.iter_mut() {
            self.angle += rev * dt;
            // Each sail sweeps past the tower: a swell of air, sharper at speed.
            let s = (self.angle * sails).fract();
            let sweep = (core::f32::consts::PI * s).sin().powf(2.0 + 6.0 * speed);
            let w = self.dice.white();
            let whoosh = self.whoosh.tick(w) * sweep * speed * 0.35;
            // Wooden gear teeth.
            self.tooth += rev * p.cogs * dt;
            if self.tooth >= 1.0 {
                self.tooth -= 1.0;
                let a = self.dice.range(0.4, 1.0) * (0.15 + 0.35 * load) * speed.sqrt();
                self.cog.hit(0.0, 1.5e-3, a);
            }
            let j = self.jitter.advance(8.0, dt);
            let creak = self.creak.tick(j, &mut self.dice.rng, dt) * 0.35 * p.creak;
            let imp = power_event(&mut self.dice.rng, 300.0 * load * speed / sr, 2.0).unwrap_or(0.0);
            let stones = (self.stone_band.tick(self.stones.tick(imp, w)) * 0.4 + self.rumble.tick(w) * 0.12) * p.stones * load * speed.sqrt();
            *o = (whoosh + creak + self.cog.tick() * 0.5 + stones) * WINDMILL_LEVEL * p.gain;
        }
        // The cap and shaft groan as the sails come round (most sail passes: every 1.5..2 s at a
        // working speed, as recorded), now a low groan, now a higher squeak.
        if rev > 0.0 && before.floor() != (self.angle * sails).floor() && !self.creak.busy() && self.dice.chance(0.75) {
            let d = &mut self.dice;
            let len = (0.4 + 0.8 * d.rng.next_f32()) * (0.6 + 0.4 / (0.3 + speed));
            let c = p.creak_hz * d.range(0.6, 1.4);
            let f1 = if d.chance(0.3) { d.range(1050.0, 1250.0) } else { d.range(450.0, 850.0) };
            self.creak.start(len, c * 0.8, c * (1.0 + 0.4 * load), c * 0.6, (0.4 + 0.6 * load) * speed.sqrt() * d.range(0.6, 1.0), f1, d.range(0.2, 0.5));
        }
        if self.angle > 1000.0 {
            self.angle -= self.angle.floor();
        }
        self.creak.end_block();
        self.cog.end_block();
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// water_wheel
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A wooden water wheel: each paddle slapping into the race, water pouring off, drips, and the
    /// axle creaking.
    WaterWheelParams / WaterWheelParamId {
        paddles: "wheel/paddles" = 12.0, lin(6.0, 32.0);
        turns: "wheel/turns_per_second" = 0.2, lin(0.05, 0.8);
        slap: "paddle/slap" = 0.6, UNIT;
        pour: "water/pour" = 0.6, UNIT;
        creak: "axle/creak" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub struct WaterWheel {
    sr: f32,
    dice: Dice,
    angle: f32,
    paddle: f32,
    slap: Grit,
    slap_band: Band,
    pour: Band,
    pour_mod: SlowNoise,
    bubbles: Bubbles,
    creak: Creak,
    jitter: SlowNoise,
    thunk: Knock,
    space: Ambience,
}

const BOARD: [Mode; 3] = [(1.0, 0.0, 0.06), (1.7, -4.0, 0.04), (2.6, -8.0, 0.03)];

impl Generator for WaterWheel {
    type P = WaterWheelParams;
    const NAME: &'static str = "water_wheel";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A wooden water wheel: each paddle slapping into the race in a steady rhythm, water pouring off the buckets, drips \
        plinking, a wooden thunk and the axle creaking once a turn. `speed` 0 stops the wheel (the water still runs).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 stopped .. 1 turning fast in a full race" },
        InputSpec { name: "flow", default: 0.6, doc: "How much water: a trickle .. a torrent" },
        InputSpec { name: "distance", default: 0.0, doc: "0 beside the wheel .. 1 across the yard" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 1.0;

    fn presets() -> Vec<(&'static str, WaterWheelParams)> {
        let d = WaterWheelParams::default();
        vec![
            ("Mill wheel", d),
            ("Small wheel", WaterWheelParams { paddles: 8.0, turns: 0.4, ..d }),
            ("Overshot", WaterWheelParams { pour: 0.9, slap: 0.3, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut thunk = Knock::new(sr);
        thunk.tune(&BOARD, 180.0, 1.0, 0.3);
        let seed = instance_seed(0x3A7A);
        WaterWheel {
            sr,
            dice: Dice::new(seed),
            angle: 0.0,
            paddle: 0.0,
            slap: Grit::default(),
            slap_band: Band::default(),
            pour: Band::default(),
            pour_mod: SlowNoise::new(seed ^ 1),
            bubbles: Bubbles::new(),
            creak: Creak::new(sr),
            jitter: SlowNoise::new(seed ^ 2),
            thunk,
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &WaterWheelParams, out: &mut [f32]) {
        let (speed, flow, distance) = (x[0], x[1], x[2]);
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = out.len() as f32 * dt;
        let rev = p.turns * speed;
        self.slap.set(60.0, sr);
        self.slap_band.set(70.0, 900.0, sr);
        self.pour.set(90.0, 1300.0, sr);
        let m = 0.6 + 0.4 * self.pour_mod.advance(5.0, n);
        // Drips off the rising paddles.
        let drips = 10.0 * flow * (0.3 + speed);
        if self.dice.chance((drips * n).min(0.9)) {
            let r = self.dice.range(1.0, 3.0);
            let a = 0.04 * self.dice.rng.next_f32();
            self.bubbles.spawn(minnaert_hz(r), a, 0.1, 1.0, sr);
        }
        let before = self.angle;
        for o in out.iter_mut() {
            self.angle += rev * dt;
            self.paddle += rev * p.paddles * dt;
            let mut imp = 0.0;
            if self.paddle >= 1.0 {
                self.paddle -= 1.0;
                imp = self.dice.range(0.6, 1.0) * (0.3 + 0.7 * flow) * speed.sqrt();
                self.thunk.hit(0.0, 3e-3, imp * 0.3);
            }
            let w = self.dice.white();
            let slap = self.slap_band.tick(self.slap.tick(imp, w)) * 0.5 * p.slap;
            let pour = self.pour.tick(w) * m * flow * 0.06 * p.pour;
            let j = self.jitter.advance(8.0, dt);
            let creak = self.creak.tick(j, &mut self.dice.rng, dt) * 0.3 * p.creak;
            *o = (slap + pour + creak + self.thunk.tick() * 0.6 + self.bubbles.tick() * 0.5) * WHEEL_LEVEL * p.gain;
        }
        if rev > 0.0 && before.floor() != self.angle.floor() {
            let d = &mut self.dice;
            let c = d.range(30.0, 60.0);
            self.creak.start(d.range(0.4, 0.8), c * 0.8, c * 1.2, c * 0.7, speed.sqrt() * d.range(0.5, 1.0), d.range(400.0, 700.0), d.range(0.2, 0.5));
            self.angle -= self.angle.floor();
        }
        self.creak.end_block();
        self.thunk.end_block();
        self.bubbles.end_block(1e-5);
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// cart
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A wooden cart: iron-shod wheels rolling on a path, the load rattling, the axle squeaking.
    CartParams / CartParamId {
        wheel_m: "wheel/circumference_m" = 2.5, lin(0.8, 5.0);
        rumble_hz: "rumble/hz" = 380.0, exp(50.0, 1200.0);
        rattle: "body/rattle" = 0.5, UNIT;
        squeak: "axle/squeak" = 0.4, UNIT;
        body_hz: "body/hz" = 260.0, exp(80.0, 1000.0);
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

const CART_BODY: [Mode; 5] = [(1.0, 0.0, 0.05), (1.5, -2.0, 0.04), (2.3, -5.0, 0.03), (3.4, -8.0, 0.025), (4.7, -12.0, 0.02)];

pub struct Cart {
    sr: f32,
    dice: Dice,
    wheel: f32,
    rumble: Band,
    rumble_mod: SlowNoise,
    gravel: Grit,
    gravel_band: Band,
    body: Knock,
    squeak: Creak,
    jitter: SlowNoise,
    bump_lp: OnePole,
    space: Ambience,
}

impl Generator for Cart {
    type P = CartParams;
    const NAME: &'static str = "cart";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A wooden cart or wagon on a path: the wheels' rumble, gravel crunching or cobbles knocking under them, the load and \
        boards rattling over bumps and the axle squeaking once a turn. `speed` 0 stands still.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.5, doc: "0 standing .. 0.5 walking pace .. 1 a trot" },
        InputSpec { name: "surface", default: 0.3, doc: "0 a soft dirt track .. 0.5 gravel .. 1 cobbles" },
        InputSpec { name: "load", default: 0.5, doc: "0 empty (rattly, light) .. 1 heavy (deeper, steadier)" },
        InputSpec { name: "distance", default: 0.0, doc: "0 riding on it .. 1 passing far off" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.2;

    fn presets() -> Vec<(&'static str, CartParams)> {
        let d = CartParams::default();
        vec![
            ("Farm cart", d),
            ("Wheelbarrow", CartParams { wheel_m: 1.1, rumble_hz: 260.0, body_hz: 520.0, squeak: 0.6, rattle: 0.4, ..d }),
            ("Hay wagon", CartParams { wheel_m: 3.5, rumble_hz: 110.0, body_hz: 180.0, rattle: 0.3, ..d }),
            ("Handcart", CartParams { wheel_m: 1.6, rumble_hz: 220.0, body_hz: 400.0, rattle: 0.7, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xCA27);
        Cart {
            sr,
            dice: Dice::new(seed),
            wheel: 0.0,
            rumble: Band::default(),
            rumble_mod: SlowNoise::new(seed ^ 1),
            gravel: Grit::default(),
            gravel_band: Band::default(),
            body: Knock::new(sr),
            squeak: Creak::new(sr),
            jitter: SlowNoise::new(seed ^ 2),
            bump_lp: OnePole::default(),
            space: Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &CartParams, out: &mut [f32]) {
        let (speed, surface, load, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.sr;
        let dt = 1.0 / sr;
        let n = out.len() as f32 * dt;
        let v = 3.5 * speed;
        let moving = v > 0.02;
        let rev = v / p.wheel_m;
        self.body.tune(&CART_BODY, p.body_hz * (1.0 - 0.3 * load), 1.0 - 0.5 * load, 0.3);
        self.rumble.set(p.rumble_hz * 0.3 * (1.0 - 0.3 * load), p.rumble_hz * 2.5, sr);
        let gravel = (1.0 - (surface - 0.5).abs() * 2.0).max(0.0);
        let cobbles = ((surface - 0.5) * 2.0).max(0.0);
        let dirt = ((0.5 - surface) * 2.0).max(0.0);
        self.gravel.set(2.0, sr);
        self.gravel_band.set(300.0, 1800.0, sr);
        let m = 0.6 + 0.4 * self.rumble_mod.advance(6.0 * (0.3 + speed), n);
        // Bumps: cobble joints every ~12 cm (a rattle of knocks at speed), ruts on dirt and gravel.
        let bump_rate = if moving { cobbles * v / 0.12 * 0.6 + (dirt + gravel) * v * 1.2 } else { 0.0 };
        let grain_rate = gravel * v * 2500.0;
        let bc = hz_coef(30.0, sr);
        let before = self.wheel;
        for o in out.iter_mut() {
            self.wheel += rev * dt;
            let w = self.dice.white();
            let roll = self.bump_lp.lp(if moving { 1.0 } else { 0.0 }, bc);
            let r = self.rumble.tick(w) * roll * speed.sqrt() * m * (0.06 + 0.04 * cobbles + 0.03 * gravel) * (0.7 + 0.3 * load);
            let g = power_event(&mut self.dice.rng, grain_rate / sr, 2.2).unwrap_or(0.0);
            let grit = self.gravel_band.tick(self.gravel.tick(g, w)) * 0.15;
            if self.dice.rng.next_f32() < bump_rate * dt {
                let a = self.dice.rng.next_f32().powf(1.5) * (0.3 + 0.7 * speed) * (0.3 + 0.7 * p.rattle) * (1.0 - 0.4 * load);
                self.body.hit(0.0, 1.0e-3, a);
                // An empty cart's boards clatter a second time.
                if load < 0.5 && self.dice.chance(0.4 * p.rattle) {
                    let w2 = self.dice.range(0.01, 0.04);
                    self.body.hit(w2, 0.8e-3, a * 0.5);
                }
            }
            let j = self.jitter.advance(8.0, dt);
            let sq = self.squeak.tick(j, &mut self.dice.rng, dt) * 0.25 * p.squeak;
            *o = (r + grit + self.body.tick() * 0.5 + sq) * CART_LEVEL * p.gain;
        }
        if moving && before.floor() != self.wheel.floor() && p.squeak > 0.0 {
            let d = &mut self.dice;
            let c = d.range(150.0, 300.0) * (0.8 + 0.4 * speed);
            self.squeak.start(d.range(0.15, 0.3) / (0.5 + speed), c * 0.9, c * 1.15, c, d.range(0.5, 1.0) * (0.5 + 0.5 * load), d.range(1200.0, 1800.0), d.range(0.2, 0.5));
            self.wheel -= self.wheel.floor();
        }
        self.squeak.end_block();
        self.body.end_block();
        self.space.process(out, distance, p.room);
    }
}
