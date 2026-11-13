//! Woodwork: an axe into a log (`chop`), a hand saw (`saw`) and a hammer on a nail (`hammer`).
//!
//! Tuned on CC0 recordings in `target/refs/cozy/{chop,saw,hammer}` (see `SOURCES.tsv` there):
//!
//! * Chop (xkeril 753925, JesterWhoo 706978): a woody "tok" peaking at 125..250 Hz (hi% 4..26),
//!   a 5..20 ms attack and 25..50 ms to -20 dB, a second smaller hit ~90 ms later as the axe is
//!   wrenched; a split (TheLittleCrow 589868) is a 0.6 s burst of fibre-tearing crackles starting
//!   ~0.15 s after the hit, then the halves landing.
//! * Saw (AlexanderChe 404060, SoundsLikeYukon 760611): 3..4.2 strokes a second, the push ~5 dB
//!   over the pull, a board resonance at 322 Hz (the strongest peak) and 715 Hz, a faint blade
//!   line near 1.9 kHz 22 dB down; hi% 3..31.
//! * Hammer (Soup_UnderScore 708024, CapsLok 204946, se2001 513346): dry blows (5..10 ms attack,
//!   35..60 ms decay); the nail rings at 1.27..1.6 kHz (T60 0.2..0.35 s), rising 10..20 % as it
//!   goes in; the board adds 88..135 Hz and ~455 Hz.

use super::{semis, shot, tail_secs, Band, Dice, Grit, Knock, Mode, Shot, Space};
use crate::blocks::{hz_coef, OnePole, BLOCK};
use crate::dsp::{power_event, size_scale};
use crate::model::{Generator, InputSpec};
use crate::params::{lin, GAIN, UNIT};

// ---------------------------------------------------------------------------------------------
// chop
// ---------------------------------------------------------------------------------------------

model_params! {
    /// An axe into a log: the bite, the log's thock and, when it splits, the crack and the halves
    /// falling.
    ChopParams / ChopParamId {
        pitch: "wood/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        hardness: "wood/hardness" = 0.5, UNIT;
        bite: "chop/bite" = 0.5, UNIT;
        pieces: "split/pieces" = 0.6, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.1, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// The log's body (a round of wood on a chopping block): its modes, ratios re `LOG_HZ`.
const LOG: [Mode; 7] = [(1.0, 0.0, 0.07), (1.55, -3.0, 0.05), (2.2, -5.0, 0.04), (2.9, -8.0, 0.03), (3.8, -11.0, 0.025), (5.1, -14.0, 0.02), (6.8, -18.0, 0.015)];
const LOG_HZ: f32 = 210.0;
/// A split half hitting the ground.
const PIECE: [Mode; 5] = [(1.0, 0.0, 0.06), (1.7, -4.0, 0.045), (2.6, -7.0, 0.035), (3.7, -10.0, 0.025), (5.3, -14.0, 0.018)];
const PIECE_HZ: f32 = 520.0;

pub struct ChopEngine {
    sr: f32,
    dice: Dice,
    log: Knock,
    pieces: Knock,
    bite: Grit,
    bite_band: Band,
    crack: Grit,
    crack_band: Band,
    /// Seconds since the trigger; crack timing.
    t: f32,
    crack_at: f32,
    crack_len: f32,
    crack_level: f32,
    bite_level: f32,
    level: f32,
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

impl Shot for ChopEngine {
    type P = ChopParams;

    fn new(sr: f32, seed: u32) -> Self {
        ChopEngine {
            sr,
            dice: Dice::new(seed),
            log: Knock::new(sr),
            pieces: Knock::new(sr),
            bite: Grit::default(),
            bite_band: Band::default(),
            crack: Grit::default(),
            crack_band: Band::default(),
            t: 0.0,
            crack_at: 0.0,
            crack_len: 0.0,
            crack_level: 0.0,
            bite_level: 0.0,
            level: 0.0,
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &ChopParams) {
        let (power, distance, size, split) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.log.clear();
            self.pieces.clear();
            self.space.clear();
        }
        let d = &mut self.dice;
        let s = size_scale(size);
        let tune = semis(p.pitch + v * 0.8 * d.rng.next_bipolar()) * self.pitch_ratio / s.sqrt();
        let ring = (0.6 + 0.8 * p.hardness) * s.powf(0.4);
        self.log.tune(&LOG, LOG_HZ * tune * (0.85 + 0.3 * p.hardness), ring, d.range(0.15, 0.45));
        // A hard swing is a short contact: brighter. The axe is wrenched or bounces: a second,
        // smaller hit 90 ms later (recorded at -20 dB).
        self.log.hit(d.range(0.08, 0.1), 2.0e-3, 0.1);
        let contact = 1.2e-3 * (1.6 - p.hardness) / (0.4 + 0.6 * power);
        self.level = (0.15 + 0.85 * power) * d.vary(0.15, v);
        self.log.hit(0.0, contact, 1.0);
        self.bite.set(9.0, self.sr);
        self.bite_band.set(300.0 * self.pitch_ratio, 1800.0 * self.pitch_ratio, self.sr);
        self.bite_level = p.bite * (0.4 + 0.6 * power);
        // The split: fibres tear right after the bite, then the halves fall and bounce.
        let splits = split > 0.0 && d.chance(split.powf(0.7));
        if splits {
            // Recorded: a burst of fibre-tearing crackles starting ~0.15 s after the hit, ~0.6 s long.
            self.crack_at = d.range(0.08, 0.16);
            self.crack_len = d.range(0.35, 0.6) * (0.7 + 0.6 * size);
            self.crack_level = 0.8 * (0.5 + 0.5 * power);
            self.crack.set(3.0, self.sr);
            self.crack_band.set(500.0 * self.pitch_ratio, 3500.0 * self.pitch_ratio, self.sr);
            self.pieces.tune(&PIECE, PIECE_HZ * tune * d.range(0.85, 1.15), ring, d.range(0.1, 0.5));
            let fall = self.crack_at + self.crack_len + d.range(0.03, 0.15);
            let a = p.pieces;
            self.pieces.hit(fall, 2.5e-3, a);
            self.pieces.hit(fall + d.range(0.02, 0.09), 2.5e-3, a * d.range(0.5, 0.9));
            // One bounces.
            self.pieces.hit(fall + d.range(0.15, 0.25), 2.0e-3, a * d.range(0.2, 0.4));
        } else {
            self.crack_level = 0.0;
        }
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &ChopParams) -> f32 {
        0.16 + 0.6 * 1.3 + 0.15 + 0.25 + 0.2 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &ChopParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let sr = self.sr;
        let dt = 1.0 / sr;
        for o in out.iter_mut() {
            let t = self.t;
            self.t += dt;
            let mut y = self.log.tick() * 0.9 + self.pieces.tick() * 0.9;
            // The bite: the blade crushing fibres for ~15 ms.
            let w = self.dice.white();
            if t < 0.02 {
                let imp = power_event(&mut self.dice.rng, 0.35, 2.0).unwrap_or(0.0) * self.bite_level;
                y += self.bite_band.tick(self.bite.tick(imp, w)) * 0.3;
            } else {
                y += self.bite_band.tick(self.bite.tick(0.0, w)) * 0.3;
            }
            if self.crack_level > 0.0 {
                let u = (t - self.crack_at) / self.crack_len;
                let imp = if (0.0..1.0).contains(&u) { power_event(&mut self.dice.rng, 0.004 * (1.0 - u), 2.5).unwrap_or(0.0) * self.crack_level } else { 0.0 };
                y += self.crack_band.tick(self.crack.tick(imp, w)) * 0.6;
            }
            *o = y * self.level * 0.9 * p.gain;
        }
        let ringing = self.log.end_block() | self.pieces.end_block() | (self.t < self.crack_at + self.crack_len + 0.05);
        self.active = self.space.process(out, ringing, p.room);
        debug_assert!(out.len() <= BLOCK);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    Chop,
    ChopEngine,
    "chop",
    "cozy",
    &[
        InputSpec { name: "power", default: 1.0, doc: "A tap .. a full swing: level and brightness" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = across the yard (duller, quieter)" },
        InputSpec { name: "size", default: 0.5, doc: "0 kindling .. 1 a thick round: lower, longer" },
        InputSpec { name: "split", default: 0.0, doc: "0 the axe bites in and sticks .. 1 the log splits: a crack and the halves falling (chance in between)" },
    ],
    {
        let d = ChopParams::default();
        vec![
            ("Firewood", ChopParams { pieces: 0.8, ..d }),
            ("Hardwood", ChopParams { hardness: 0.85, pitch: 2.0, ..d }),
            ("Soft pine", ChopParams { hardness: 0.2, pitch: -2.0, bite: 0.7, ..d }),
            ("Woodshed", ChopParams { room: 0.45, ..d }),
        ]
    },
    "An axe into a log: the blade's bite, the log's dull thock and, with `split`, the crack of the fibres and the two halves falling and \
     bouncing. Bigger logs are lower; every swing differs."
);

// ---------------------------------------------------------------------------------------------
// saw
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A hand saw: strokes back and forth, the teeth rasping at a rate that follows the blade's
    /// speed, the blade ringing a little, the wood body under it.
    SawParams / SawParamId {
        stroke_hz: "stroke/rate_hz" = 2.0, lin(0.5, 3.0);
        pull: "stroke/pull" = 0.55, UNIT;
        teeth: "teeth/per_cm" = 3.0, lin(1.0, 8.0);
        ring: "blade/ring" = 0.3, UNIT;
        wood_hz: "wood/hz" = 322.0, lin(100.0, 2000.0);
        room: "space/room" = 0.1, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// The blade's line near 1.9 kHz (recorded 1.80..2.05 kHz, 22 dB under the board) and neighbours.
/// Short rings: the recording's gaps between strokes are clean, so nothing may ring through them.
const BLADE: [Mode; 3] = [(1.0, 0.0, 0.05), (0.86, -4.0, 0.04), (1.12, -6.0, 0.03)];
const BLADE_HZ: f32 = 1880.0;
/// The board under the saw: its main resonance (322 Hz, the strongest peak) and 715 Hz (-11 dB).
const BOARD_RES: [Mode; 3] = [(1.0, 0.0, 0.035), (2.22, -11.0, 0.03), (1.38, -8.0, 0.025)];

pub struct Saw {
    sr: f32,
    dice: Dice,
    phase: f32,
    tooth: f32,
    grit: Grit,
    band: Band,
    body: Band,
    blade: Knock,
    board: Knock,
    board_hz: f32,
    dust: Band,
    level: OnePole,
    space: super::Ambience,
}

impl Generator for Saw {
    type P = SawParams;
    const NAME: &'static str = "saw";
    const CATEGORY: &'static str = "cozy";
    const DOC: &'static str = "A hand saw through wood: strokes back and forth (the push cuts louder than the pull), the teeth rasping at a rate that \
        follows the blade's speed, the blade's faint ring and the wood under it. `speed` 0 stops.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec { name: "speed", default: 0.6, doc: "0 stopped .. 1 sawing fast: strokes per second and the rasp's pitch" },
        InputSpec { name: "pressure", default: 0.6, doc: "Light .. bearing down: level, grit and a lower rasp" },
        InputSpec { name: "size", default: 0.5, doc: "0 a thin batten .. 1 a thick log: longer strokes, a deeper body" },
        InputSpec { name: "distance", default: 0.0, doc: "0 right here .. 1 across the yard" },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.15;

    fn presets() -> Vec<(&'static str, SawParams)> {
        let d = SawParams::default();
        vec![
            ("Crosscut", SawParams { teeth: 3.5, ..d }),
            ("Rip saw", SawParams { teeth: 2.0, stroke_hz: 1.6, wood_hz: 280.0, ..d }),
            ("Bow saw on a log", SawParams { teeth: 1.5, stroke_hz: 1.4, pull: 0.9, ring: 0.15, wood_hz: 220.0, ..d }),
            ("Workshop", SawParams { room: 0.45, ..d }),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut blade = Knock::new(sr);
        blade.tune(&BLADE, BLADE_HZ, 1.0, 0.3);
        Saw {
            sr,
            dice: Dice::new(super::instance_seed(0x5A3)),
            phase: 0.0,
            tooth: 0.0,
            grit: Grit::default(),
            band: Band::default(),
            body: Band::default(),
            blade,
            board: Knock::new(sr),
            board_hz: 0.0,
            dust: Band::default(),
            level: OnePole::default(),
            space: super::Ambience::new(sr),
        }
    }

    fn block(&mut self, x: &[f32], p: &SawParams, out: &mut [f32]) {
        let (speed, pressure, size, distance) = (x[0], x[1], x[2], x[3]);
        let sr = self.sr;
        let dt = 1.0 / sr;
        let rate = p.stroke_hz * (0.35 + 0.65 * speed) / (0.8 + 0.4 * size);
        let run = if speed > 0.01 { 1.0 } else { 0.0 };
        // Blade speed peaks at ~0.25 m/s per stroke Hz for a 50 cm stroke.
        let vmax = rate * 2.0 * 0.32 * (0.8 + 0.4 * size);
        self.grit.set(1.2 + 1.5 * pressure, sr);
        self.band.set(300.0 * (1.0 - 0.3 * pressure), 2400.0, sr);
        self.body.set(p.wood_hz * 0.5 / (0.7 + 0.6 * size), p.wood_hz * 3.0 / (0.7 + 0.6 * size), sr);
        let bhz = p.wood_hz / (0.7 + 0.6 * size);
        if (bhz - self.board_hz).abs() > 1.0 {
            self.board.tune(&BOARD_RES, bhz, 1.0, 0.3);
            self.board_hz = bhz;
        }
        self.dust.set(1500.0, 6000.0, sr);
        let lc = hz_coef(20.0, sr);
        for o in out.iter_mut() {
            self.phase = (self.phase + rate * dt * run).fract();
            let v = (core::f32::consts::TAU * self.phase).sin();
            let push = v > 0.0;
            let vel = v.abs() * vmax;
            let lvl = self.level.lp(run * (0.3 + 0.7 * pressure) * if push { 1.0 } else { p.pull }, lc);
            // Teeth passing the cut: a regular rasp whose pitch follows the blade speed.
            self.tooth += vel * p.teeth * 100.0 * dt;
            let mut imp = 0.0;
            if self.tooth >= 1.0 {
                self.tooth -= self.tooth.floor();
                // Steeply with the blade's speed: each stroke is a burst with quiet at the turns
                // (recorded: ~0.1 s of rasp, then a gap).
                imp = (0.35 + 0.65 * self.dice.rng.next_f32().powf(1.5)) * lvl * v.abs().powi(2) * 1.6;
            }
            let w = self.dice.white();
            let g = self.grit.tick(imp, w);
            let rasp = self.band.tick(g);
            let body = self.body.tick(g);
            let ring = self.blade.tick_in(g * 0.02 * p.ring);
            let board = self.board.tick_in(g * 0.12);
            let dust = self.dust.tick(w) * lvl * v.abs() * 0.02;
            *o = (rasp * 1.2 + body * 0.5 + board + ring + dust) * 1.6 * p.gain;
        }
        self.blade.end_block();
        self.blade.wake();
        self.board.end_block();
        self.board.wake();
        self.space.process(out, distance, p.room);
    }
}

// ---------------------------------------------------------------------------------------------
// hammer
// ---------------------------------------------------------------------------------------------

model_params! {
    /// A hammer driving a nail into wood: the nail rings higher and shorter as it goes in, and the
    /// last blows thud into the board.
    HammerParams / HammerParamId {
        pitch: "nail/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        ring: "nail/ring" = 0.6, UNIT;
        board: "board/level" = 0.6, UNIT;
        board_hz: "board/hz" = 455.0, lin(80.0, 1200.0);
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.0, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// A nail sticking out of the wood rings as a clamped rod (bending modes 1, 6.27, 17.5) plus
/// the hammer head's own short ring.
const NAIL: [Mode; 4] = [(1.0, 0.0, 0.3), (1.12, -4.0, 0.25), (1.6, -8.0, 0.2), (6.27, -14.0, 0.05)];
const HEAD: [Mode; 4] = [(1.0, 0.0, 0.03), (1.47, -3.0, 0.025), (2.09, -6.0, 0.02), (2.9, -10.0, 0.015)];
const HEAD_HZ: f32 = 3100.0;
/// A plank or post: its main partial (recorded ~455 Hz, T60 0.18..0.3 s), a body thump at
/// 0.2..0.3 of it (88..135 Hz) and duller modes above.
const BOARD: [Mode; 6] = [(1.0, 0.0, 0.3), (0.24, -2.0, 0.1), (1.6, -6.0, 0.08), (2.4, -9.0, 0.05), (3.3, -12.0, 0.03), (4.6, -15.0, 0.02)];

pub struct HammerEngine {
    sr: f32,
    dice: Dice,
    nail: Knock,
    head: Knock,
    board: Knock,
    click: Grit,
    click_band: Band,
    t: f32,
    levels: (f32, f32, f32),
    space: Space,
    active: bool,
    pitch_ratio: f32,
}

/// The ring of a nail being driven, for how far it is in (0..1). Recorded: a 1.27..1.6 kHz cluster
/// that rises 10..20 % over the sequence as the free part shortens (and the board takes over).
pub fn nail_hz(depth: f32, size: f32) -> f32 {
    1320.0 * (1.0 + 0.2 * depth.clamp(0.0, 1.0)) / size_scale(size).powf(0.4)
}

impl Shot for HammerEngine {
    type P = HammerParams;

    fn new(sr: f32, seed: u32) -> Self {
        HammerEngine {
            sr,
            dice: Dice::new(seed),
            nail: Knock::new(sr),
            head: Knock::new(sr),
            board: Knock::new(sr),
            click: Grit::default(),
            click_band: Band::default(),
            t: 0.0,
            levels: (0.0, 0.0, 0.0),
            space: Space::new(sr),
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn trigger(&mut self, x: &[f32], p: &HammerParams) {
        let (power, distance, depth, size) = (x[0], x[1], x[2], x[3]);
        let v = self.dice.roll(p.variation);
        if v <= 0.0 && !self.active {
            self.nail.clear();
            self.head.clear();
            self.board.clear();
            self.space.clear();
        }
        let d = &mut self.dice;
        let tune = semis(p.pitch + v * 0.3 * d.rng.next_bipolar()) * self.pitch_ratio;
        let s = size_scale(size);
        let nail_f = nail_hz(depth, size) * tune * d.vary(0.04, v);
        let in_wood = depth.clamp(0.0, 1.0);
        self.nail.tune(&NAIL, nail_f, (0.4 + 1.2 * p.ring) * (1.0 - 0.7 * in_wood), d.range(0.2, 0.5));
        self.head.tune(&HEAD, HEAD_HZ * tune / s.powf(0.3) * d.vary(0.03, v), 1.0, d.range(0.2, 0.5));
        self.board.tune(&BOARD, p.board_hz * tune / s.sqrt() * d.vary(0.06, v), 1.0, d.range(0.15, 0.45));
        let amp = (0.15 + 0.85 * power) * d.vary(0.12, v);
        // Steel on steel: a very short contact; the board is hit through the nail (softer), and
        // flush, by the hammer itself.
        let contact = 0.08e-3 / (0.4 + 0.6 * power);
        self.nail.hit(0.0, contact, 1.0);
        self.head.hit(0.0, contact, 1.0);
        self.board.hit(0.0, 0.6e-3 * (1.2 - 0.6 * power), 1.0);
        self.levels = (amp * (1.0 - 0.6 * in_wood) * p.ring.max(0.05) * 0.9, amp * 0.25 * (1.0 - 0.5 * in_wood), amp * p.board * (0.15 + 0.6 * in_wood * in_wood));
        self.click.set(1.5, self.sr);
        self.click_band.set(1500.0, 7000.0, self.sr);
        self.click.tick(amp * (0.6 - 0.3 * in_wood), 0.0);
        self.t = 0.0;
        self.space.start(distance);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &HammerParams) -> f32 {
        // The nail's longest ring (at depth 0) until 80 dB down, or the board's.
        (1.4 * 0.3 * (0.4 + 1.2 * p.ring)).max(0.45) + 0.05 + tail_secs(p.room)
    }

    fn render(&mut self, _x: &[f32], p: &HammerParams, out: &mut [f32]) {
        if !self.active {
            out.fill(0.0);
            return;
        }
        let (a, b, c) = self.levels;
        for o in out.iter_mut() {
            let w = self.dice.white();
            let click = self.click_band.tick(self.click.tick(0.0, w));
            *o = (self.nail.tick() * a + self.head.tick() * b + self.board.tick() * c + click * 0.3) * p.gain;
        }
        self.t += out.len() as f32 / self.sr;
        let ringing = self.nail.end_block() | self.head.end_block() | self.board.end_block() | (self.click.level() > 1e-5);
        self.active = self.space.process(out, ringing, p.room);
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
    }
}

shot!(
    Hammer,
    HammerEngine,
    "hammer",
    "cozy",
    &[
        InputSpec { name: "power", default: 1.0, doc: "A tap .. a full blow" },
        InputSpec { name: "distance", default: 0.0, doc: "0 = right here, 1 = across the yard" },
        InputSpec { name: "depth", default: 0.3, doc: "How far the nail is in: 0 just started (rings) .. 1 flush (a dull thud). Raise it blow by blow" },
        InputSpec { name: "size", default: 0.5, doc: "0 a tack .. 1 a big spike" },
    ],
    {
        let d = HammerParams::default();
        vec![
            ("Fence post", HammerParams { board: 0.8, board_hz: 200.0, room: 0.0, ..d }),
            ("Workbench", HammerParams { board_hz: 455.0, room: 0.35, ..d }),
            ("Roof shingle", HammerParams { board_hz: 700.0, board: 0.4, ring: 0.8, ..d }),
        ]
    },
    "A hammer on a nail: the nail's ring rises in pitch and shortens as it goes in (its free length shrinks), the hammer's tink, and \
     the board's thud, which takes over on the last blows. Drive `depth` up blow by blow."
);
