//! The house and the shop: a wooden door (`door`), the bell over a shop door (`shop_bell`) and
//! coins (`coins`).
//!
//! Tuned on CC0 recordings in `target/refs/cozy/{door,bell,coins}`:
//!
//! * Door (RutgerMuller 104103, Ryding 125958, chewiesmissus 213404, MootMcnoodles 444409): a
//!   creak is a buzz of stick-slip pulses at 38..41 a second (periodicity 0.9), drifting and
//!   wobbling ±6 Hz, each pulse ringing the door's modes (850 Hz strongest, 322/562/1160 Hz at
//!   -4..-5 dB); a slam is two hits 75 ms apart, broad (500 Hz..8 kHz within 14 dB of each other),
//!   with the latch 95..185 ms from the thump.
//! * Shop bell (775noise 494565): partials 1658 Hz (-9 dB, T60 0.75 s), 5244 (-3, 0.84 s), 5555
//!   (0, 0.24 s), 6504 Hz and short ones at 8.9 and 10.7 kHz; 3..4 clapper strikes 0.12..0.38 s
//!   apart; a beating tail.
//! * Coins (HoseNoseSounds 510735, Anthousai 336580, yuliana_yurukova 776101): a dropped coin
//!   rings at 3.6..3.8 and 13.5..14 kHz over the table's 0.7..1.35 kHz, then spins down with taps
//!   speeding up from 65 to 25..35 ms apart; a purse jingles in bursts of ~0.15 s, mostly at
//!   8..16 kHz.

use super::mill::Creak;
use super::{semis, shot, tail_secs, Band, Dice, Ev, Events, Grit, Knock, Mode, Shot, Space};
use crate::blocks::{hz_coef, OnePole, SlowNoise};
use crate::dsp::{power_event, size_scale};
use crate::model::InputSpec;
use crate::params::{exp, lin, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// door
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A hinged door: the latch, the hinge's creak while it swings, and on closing the slam of the
    /// panel into its frame.
    DoorParams / DoorParamId {
        creak: "hinge/creak" = 0.4, UNIT;
        creak_hz: "hinge/creak_hz" = 45.0, exp(15.0, 400.0);
        panel_hz: "panel/hz" = 110.0, exp(50.0, 400.0);
        latch: "latch/level" = 0.6, UNIT;
        metal: "latch/metal" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.3, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A door panel slammed into its frame: broad, ringing to well above 1 kHz (the slams measured
/// are nearly flat from 500 Hz to 8 kHz, 12..14 dB under the thump).
const PANEL: [Mode; 10] = [(1.0, 0.0, 0.12), (1.45, -2.0, 0.1), (2.1, -4.0, 0.08), (2.9, -5.0, 0.06), (4.0, -6.0, 0.05), (5.6, -7.0, 0.04), (7.7, -8.0, 0.035), (10.9, -9.0, 0.03), (15.2, -10.0, 0.025), (21.0, -12.0, 0.02)];
const LATCH: [Mode; 4] = [(1.0, 0.0, 0.05), (1.6, -3.0, 0.04), (2.7, -6.0, 0.03), (3.8, -9.0, 0.02)];
const LATCH_HZ: f32 = 2400.0;

pub struct DoorEngine {
    sr: f32,
    dice: Dice,
    panel: Knock,
    latch: Knock,
    /// Creak: stick-slip pulses ringing the door's body.
    creak: Creak,
    creak_from: f32,
    creak_len: f32,
    creak_hz: (f32, f32, f32),
    creak_level: f32,
    creak_f1: f32,
    creak_started: bool,
    jitter: SlowNoise,
    events: Events,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for DoorEngine {
    type P = DoorParams;

    fn new(sr: f32, seed: u32) -> Self {
        DoorEngine {
            sr,
            dice: Dice::new(seed),
            panel: Knock::new(sr),
            latch: Knock::new(sr),
            creak: Creak::new(sr),
            creak_from: 0.0,
            creak_len: 0.0,
            creak_hz: (0.0, 0.0, 0.0),
            creak_level: 0.0,
            creak_f1: 850.0,
            creak_started: false,
            jitter: SlowNoise::new(seed ^ 0x77),
            events: Events::default(),
            t: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &DoorParams) {
        let (power, distance, action, size) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.panel.clear();
            self.latch.clear();
            self.space.clear();
            self.jitter = SlowNoise::new(0x77);
        }
        let d = &mut self.dice;
        let s = size_scale(size);
        let tune = self.pitch_ratio * semis(v * 0.5 * d.rng.next_bipolar());
        self.panel.tune(&PANEL, p.panel_hz * tune / s.sqrt(), 0.8 + 0.6 * s.sqrt(), d.range(0.15, 0.45));
        self.latch.tune(&LATCH, LATCH_HZ * tune * (0.7 + 0.6 * p.metal) * d.vary(0.05, v), 0.5 + 1.5 * p.metal, d.range(0.2, 0.5));
        self.events.clear();
        let closing = action >= 0.5;
        // How fast it swings: a slow push .. flung.
        let speed = 0.2 + 0.8 * power;
        if closing {
            let swing = ((0.5 / speed) * d.range(0.8, 1.2) * s.powf(0.3)).min(1.6);
            self.creak_from = 0.0;
            self.creak_len = swing * 0.8;
            // The slam: the panel into the frame, the latch catching, a rattle.
            self.events.push(Ev { at: swing, amp: 0.3 + 0.7 * power, kind: 0, x: 0.6e-3 / (0.4 + 0.6 * power) });
            self.events.push(Ev { at: swing + d.range(0.004, 0.012), amp: p.latch * (0.5 + 0.5 * power), kind: 1, x: 0.1e-3 });
            if power > 0.6 {
                self.events.push(Ev { at: swing + d.range(0.05, 0.09), amp: 0.25 * power, kind: 0, x: 1.0e-3 });
            }
        } else {
            // The latch first, then the swing.
            self.events.push(Ev { at: 0.0, amp: p.latch * 0.7, kind: 1, x: 0.15e-3 });
            self.events.push(Ev { at: d.range(0.05, 0.1), amp: p.latch * 0.4, kind: 1, x: 0.2e-3 });
            self.events.push(Ev { at: 0.02, amp: 0.15, kind: 0, x: 2.0e-3 });
            self.creak_from = d.range(0.08, 0.15);
            self.creak_len = ((0.9 / speed) * d.range(0.8, 1.2) * s.powf(0.3)).min(2.2);
        }
        // A creak: stick-slip at a rate that rises and falls with the swing.
        let c = p.creak_hz * tune * d.vary(0.25, v);
        self.creak_hz = (c * d.range(0.6, 0.9), c * (0.8 + 0.6 * speed), c * d.range(0.5, 0.8));
        self.creak_level = p.creak * (0.5 + 0.5 * power);
        self.creak_f1 = 1000.0 * d.range(0.85, 1.15) * tune / s.powf(0.3);
        self.creak_started = false;
        self.level = (0.3 + 0.7 * power) * d.vary(0.1, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &DoorParams) -> f32 {
        // The longest swing (a slow open of a big door) and the slam's ring.
        0.15 + 2.2 + 0.45 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &DoorParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        let until = self.t + out.len() as f32 * dt;
        while let Some(e) = self.events.pop_due(until) {
            let wait = (e.at - self.t).max(0.0);
            if e.kind == 0 {
                self.panel.hit(wait, e.x, e.amp);
            } else {
                self.latch.hit(wait, e.x, e.amp);
            }
        }
        for o in out.iter_mut() {
            let t = self.t;
            self.t += dt;
            let mut y = self.panel.tick() * 0.9 + self.latch.tick() * 0.7;
            if self.creak_level > 0.0 && !self.creak_started && t >= self.creak_from {
                // The rate glides up then down with the swing; it sticks and slips irregularly.
                let (a, b, c) = self.creak_hz;
                let pos = self.dice.range(0.2, 0.5);
                self.creak.start(self.creak_len, a, b, c, self.creak_level, self.creak_f1, pos);
                self.creak_started = true;
            }
            let j = self.jitter.advance(3.0, dt);
            y += self.creak.tick(j, &mut self.dice.rng, dt) * 0.7;
            *o = y * self.level * p.gain;
        }
        let creaking = self.t < self.creak_from + self.creak_len + 0.05;
        let creak_ringing = self.creak.end_block();
        let ringing = creak_ringing | self.panel.end_block() | self.latch.end_block() | !self.events.is_empty() | creaking;
        self.active = self.space.process(out, ringing, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    Door,
    DoorEngine,
    "door",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.5, doc: "How hard: a gentle push (slow, long creak) .. flung or slammed" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = down the hall" },
        InputSpec { name: "action", default: 0.0, doc: "0 open (latch, then the swing) .. 1 close (the swing, then the slam)" },
        InputSpec { name: "size", default: 0.5, doc: "0 a cupboard door .. 0.5 a house door .. 1 a barn door: lower, slower" },
    ],
    {
        let d = DoorParams::default();
        vec![
            ("Cottage door", d),
            ("Old creaky", DoorParams { creak: 1.0, creak_hz: 38.0, ..d }),
            ("Oiled", DoorParams { creak: 0.0, ..d }),
            ("Barn door", DoorParams { creak: 0.7, creak_hz: 25.0, panel_hz: 70.0, latch: 0.4, room: 0.5, ..d }),
            ("Cupboard", DoorParams { creak: 0.3, creak_hz: 90.0, panel_hz: 260.0, latch: 0.8, metal: 0.8, room: 0.15, ..d }),
            ("Garden gate", DoorParams { creak: 0.6, creak_hz: 70.0, panel_hz: 180.0, latch: 1.0, metal: 1.0, room: 0.0, ..d }),
        ]
    },
    "A wooden door opening (the latch, then the hinge creaking through the swing) or closing (a shorter creak and the slam into \
     the frame, the latch catching). Stick-slip creaks glide with the swing; harder is faster and louder."
);

// ---------------------------------------------------------------------------------------------
// shop_bell
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A small bell on a coiled spring over a shop door: struck again and again as the spring
    /// bounces, each time softer.
    ShopBellParams / ShopBellParamId {
        pitch: "bell/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        ring: "bell/ring" = 1.0, exp(0.3, 3.0);
        bounces: "spring/bounces" = 0.25, UNIT;
        bounce_hz: "spring/hz" = 7.0, lin(3.0, 14.0);
        bells: "bells/count" = 1.0, lin(1.0, 4.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.25, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A small spring-mounted shop bell, measured (775noise 494565): 1658 Hz (-9 dB, T60 0.75 s),
/// 5244 Hz (-3, 0.84 s), 5555 Hz (0, 0.24 s), 6504 Hz (-14), 8.9 and 10.7 kHz short. The pair
/// near 5.4 kHz beats.
const BELL: [Mode; 7] = [(1.0, -9.0, 0.75), (3.163, -3.0, 0.84), (3.35, 0.0, 0.24), (3.24, -8.0, 0.6), (3.923, -14.0, 0.3), (5.37, -8.0, 0.15), (6.45, -10.0, 0.12)];
const BELL_HZ: f32 = 1658.0;

pub struct ShopBellEngine {
    sr: f32,
    dice: Dice,
    bells: [Knock; 4],
    events: Events,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for ShopBellEngine {
    type P = ShopBellParams;

    fn new(sr: f32, seed: u32) -> Self {
        ShopBellEngine { sr, dice: Dice::new(seed), bells: core::array::from_fn(|_| Knock::new(sr)), events: Events::default(), t: 0.0, level: 0.0, space: Space::new(sr), active: false, pitch_ratio: 1.0 }
    }

    fn trigger(&mut self, x: &[f32], p: &ShopBellParams) {
        let (power, distance, size) = (x[0], x[1], x[2]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.bells.iter_mut().for_each(|b| b.clear());
            self.space.clear();
        }
        let d = &mut self.dice;
        let s = size_scale(size);
        let nb = (p.bells.round() as usize).clamp(1, 4);
        // Several bells on one spring sit a few semitones apart (a jingle).
        const STEPS: [f32; 4] = [0.0, 3.1, -2.2, 5.3];
        for (i, b) in self.bells.iter_mut().enumerate().take(nb) {
            let hz = BELL_HZ * semis(p.pitch + STEPS[i] + 0.2 * v * d.rng.next_bipolar()) * self.pitch_ratio / s;
            b.tune(&BELL, hz, p.ring * s.powf(0.5), d.range(0.2, 0.45));
        }
        self.events.clear();
        // The spring: strikes at its bounce period, softer each time; a harder push lasts longer.
        let n = 2 + ((p.bounces * 10.0) * (0.4 + 0.6 * power)) as usize;
        let period = 1.0 / (p.bounce_hz * d.vary(0.1, v) * s.powf(-0.2));
        let mut t = 0.0;
        let mut a = 1.0;
        for _ in 0..n.min(16) {
            for i in 0..nb {
                let jit = if i == 0 { 0.0 } else { d.range(0.003, 0.03) };
                self.events.push(Ev { at: t + jit, amp: a * d.range(0.6, 1.0), kind: i as u8, x: 0.0 });
            }
            t += period * d.range(0.8, 1.25);
            a *= d.range(0.55, 0.8);
        }
        self.level = (0.2 + 0.8 * power) * d.vary(0.1, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &ShopBellParams) -> f32 {
        let strikes = (2.0 + p.bounces * 10.0) * 1.25 / (p.bounce_hz * 0.9 * size_scale(0.0).powf(-0.2)).max(1.0);
        strikes + 1.4 * p.ring * size_scale(1.0).sqrt() * 1.6 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &ShopBellParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let dt = 1.0 / self.sr;
        let until = self.t + out.len() as f32 * dt;
        while let Some(e) = self.events.pop_due(until) {
            let wait = (e.at - self.t).max(0.0);
            self.bells[e.kind as usize & 3].hit(wait, 0.06e-3, e.amp);
        }
        for o in out.iter_mut() {
            let mut y = 0.0;
            for b in self.bells.iter_mut() {
                y += b.tick();
            }
            *o = y * self.level * 0.4 * p.gain;
        }
        self.t = until;
        let mut ringing = !self.events.is_empty();
        for b in self.bells.iter_mut() {
            ringing |= b.end_block();
        }
        self.active = self.space.process(out, ringing, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    ShopBell,
    ShopBellEngine,
    "shop_bell",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.8, doc: "How hard the door knocks it: a tinkle .. a long jangle" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = from the back room" },
        InputSpec { name: "size", default: 0.5, doc: "0 a tiny bell .. 1 a big one: lower, longer" },
    ],
    {
        let d = ShopBellParams::default();
        vec![
            ("Shop door", d),
            ("Jingle bells", ShopBellParams { bells: 3.0, bounce_hz: 9.0, pitch: 3.0, ring: 0.6, ..d }),
            ("Brass bell", ShopBellParams { pitch: -5.0, ring: 1.6, bounces: 0.4, ..d }),
            ("Tiny", ShopBellParams { pitch: 7.0, ring: 0.6, bounces: 0.8, bounce_hz: 11.0, ..d }),
        ]
    },
    "The bell over a shop door: a small brass bell on a coiled spring, struck again and again as the spring bounces, each strike softer. \
     With `bells/count` above 1, a jingle of several."
);

// ---------------------------------------------------------------------------------------------
// coins
// ---------------------------------------------------------------------------------------------

model_params! {
    /// Coins: clinking together in a purse or a hand, or dropped onto a counter.
    CoinsParams / CoinsParamId {
        pitch: "coin/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        ring: "coin/ring" = 1.0, exp(0.3, 3.0);
        counter_hz: "counter/hz" = 850.0, exp(150.0, 2500.0);
        spin: "counter/spin" = 0.5, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A coin's modes (a thin disc: (2,0), (0,1), (3,0), (1,1), (4,0)).
/// A coin's modes (a thin disc), placed on the measured partials of a dropped coin (HoseNoseSounds
/// 510735: 3.6..3.8 kHz and 13.5..14 kHz, ringing 0.3..0.7 s).
const COIN: [Mode; 5] = [(1.0, 0.0, 0.5), (1.73, -6.0, 0.4), (2.33, -5.0, 0.35), (3.7, -2.0, 0.4), (4.11, -10.0, 0.2)];
const COIN_HZ: f32 = 3700.0;
const COUNTER: [Mode; 5] = [(1.0, 0.0, 0.06), (1.7, -3.0, 0.05), (2.6, -6.0, 0.04), (3.7, -9.0, 0.03), (5.1, -13.0, 0.02)];

const COIN_KINDS: usize = 3;

pub struct CoinsEngine {
    sr: f32,
    dice: Dice,
    coins: [Knock; COIN_KINDS],
    counter: Knock,
    events: Events,
    cloth: Grit,
    cloth_band: Band,
    muffle: [OnePole; 2],
    muffle_coef: f32,
    rustle: f32,
    t: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for CoinsEngine {
    type P = CoinsParams;

    fn new(sr: f32, seed: u32) -> Self {
        CoinsEngine {
            sr,
            dice: Dice::new(seed),
            coins: core::array::from_fn(|_| Knock::new(sr)),
            counter: Knock::new(sr),
            events: Events::default(),
            cloth: Grit::default(),
            cloth_band: Band::default(),
            muffle: [OnePole::default(); 2],
            muffle_coef: 1.0,
            rustle: 0.0,
            t: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &CoinsParams) {
        let (power, distance, amount, purse) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.coins.iter_mut().for_each(|c| c.clear());
            self.counter.clear();
            self.space.clear();
        }
        let d = &mut self.dice;
        let in_purse = purse >= 0.5;
        // A cloth purse damps the coins (short rings) and takes the top off.
        let damp = if in_purse { 0.25 } else { 1.0 };
        // Coins knocking edge-on in a purse ring their high modes (the purses recorded sit at 8..16 kHz).
        let up = if in_purse { 5.0 } else { 0.0 };
        for (i, c) in self.coins.iter_mut().enumerate() {
            let hz = COIN_HZ * semis(p.pitch + up + [0.0, -3.4, 2.7][i] + 0.3 * v * d.rng.next_bipolar()) * self.pitch_ratio;
            c.tune(&COIN, hz, p.ring * damp, d.range(0.2, 0.5));
        }
        self.counter.tune(&COUNTER, p.counter_hz * self.pitch_ratio * d.vary(0.08, v), 1.0, d.range(0.2, 0.4));
        self.events.clear();
        let n = 1 + (amount.clamp(0.0, 1.0) * 14.0).round() as usize;
        if in_purse {
            // Shaken: clinks in bursts of ~0.15 s, about two a second (as recorded).
            let shakes = 1 + (power * 2.5) as usize;
            for s in 0..shakes {
                let t0 = s as f32 * d.range(0.42, 0.55);
                for _ in 0..(n + 2).min(14) {
                    let at = t0 + d.range(0.0, 0.15) * d.range(0.3, 1.0);
                    self.events.push(Ev { at, amp: d.rng.next_f32().powf(1.5) * (0.3 + 0.7 * power), kind: (d.rng.next_u32() % 3) as u8, x: 0.0 });
                }
            }
            self.rustle = 0.5 + 0.5 * power;
            // Cloth damps the rings but the clinks stay bright (the purses recorded sit at 8..16 kHz).
            self.muffle_coef = hz_coef(12000.0, self.sr);
        } else {
            // Dropped onto a counter: each coin lands (a tick into the wood and its ring), some
            // bounce, and with luck one spins down faster and faster.
            for _ in 0..n.min(14) {
                let at = d.range(0.0, 0.06 + 0.02 * n as f32);
                let a = (0.4 + 0.6 * d.rng.next_f32()) * (0.3 + 0.7 * power);
                let k = (d.rng.next_u32() % 3) as u8;
                self.events.push(Ev { at, amp: a, kind: k, x: 1.0 });
                if d.chance(0.6) {
                    self.events.push(Ev { at: at + d.range(0.04, 0.09), amp: a * 0.35, kind: k, x: 1.0 });
                }
            }
            if d.chance(p.spin) {
                // Euler's disc: contacts closer and closer together, then a final rattle.
                let k = (d.rng.next_u32() % 3) as u8;
                let mut at = 0.25 + d.range(0.0, 0.1);
                let mut gap = 0.07;
                while gap > 0.025 && at < 1.6 {
                    self.events.push(Ev { at, amp: 0.12 * (0.5 + 0.5 * power), kind: k, x: 0.5 });
                    at += gap;
                    gap *= 0.93;
                }
            }
            self.rustle = 0.0;
            self.muffle_coef = 1.0;
        }
        self.cloth.set(6.0, self.sr);
        self.cloth_band.set(300.0, 2500.0, self.sr);
        self.level = (0.25 + 0.75 * power) * d.vary(0.1, v);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &CoinsParams) -> f32 {
        // The latest spin-down tap (about 1.05 s) and a coin's ring until 80 dB down.
        1.05 + 0.7 * p.ring + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &CoinsParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let dt = 1.0 / self.sr;
        let until = self.t + out.len() as f32 * dt;
        let mut rustling = 0.0;
        while let Some(e) = self.events.pop_due(until) {
            let wait = (e.at - self.t).max(0.0);
            self.coins[e.kind as usize % COIN_KINDS].hit(wait, 0.05e-3, e.amp);
            if e.x > 0.0 {
                self.counter.hit(wait, 0.25e-3, e.amp * 0.5 * e.x);
            }
            rustling += e.amp;
        }
        let pr = (self.rustle * rustling * 2.0).min(1.0) * 0.4;
        for o in out.iter_mut() {
            let w = self.dice.white();
            let imp = if pr > 0.0 { power_event(&mut self.dice.rng, pr, 2.0).unwrap_or(0.0) } else { 0.0 };
            let cloth = self.cloth_band.tick(self.cloth.tick(imp, w)) * 0.3;
            let mut y = 0.0;
            for c in self.coins.iter_mut() {
                y += c.tick();
            }
            let m0 = self.muffle[0].lp(y * 0.25, self.muffle_coef);
            let y = self.muffle[1].lp(m0, self.muffle_coef);
            *o = (y * if self.rustle > 0.0 { 0.9 } else { 1.0 } + self.counter.tick() * 1.2 + cloth) * self.level * p.gain;
        }
        self.t = until;
        let mut ringing = !self.events.is_empty() | self.counter.end_block() | (self.cloth.level() > 1e-5);
        for c in self.coins.iter_mut() {
            ringing |= c.end_block();
        }
        self.active = self.space.process(out, ringing, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    Coins,
    CoinsEngine,
    "coins",
    "cozy",
    &[
        InputSpec { name: "power", default: 0.8, doc: "A gentle jingle or drop .. a hard shake or throw" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = across the shop" },
        InputSpec { name: "amount", default: 0.4, doc: "0 a single coin .. 1 a handful (15)" },
        InputSpec { name: "purse", default: 0.0, doc: "0 dropped on a wooden counter (a coin may spin down) .. 1 jingled in a cloth purse (muffled)" },
    ],
    {
        let d = CoinsParams::default();
        vec![
            ("Counter", d),
            ("Gold coins", CoinsParams { pitch: -3.0, ring: 1.6, ..d }),
            ("Small change", CoinsParams { pitch: 3.0, ring: 0.7, spin: 0.3, ..d }),
            ("Stone counter", CoinsParams { counter_hz: 1800.0, ..d }),
        ]
    },
    "Coins: dropped on a wooden counter (each lands with a tick and a ring, some bounce, and now and then one spins down faster and \
     faster) or jingled in a cloth purse (muffled clinks in bursts and the cloth's rustle). `amount` sets how many."
);
