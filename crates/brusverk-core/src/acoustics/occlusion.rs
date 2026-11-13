//! What a wall, an obstacle or an open door does to one source's sound.
//!
//! * **Occlusion** (the source is behind a wall): the wall's transmission loss per octave band,
//!   scaled by `occlusion` 0..1 in dB, so it moves smoothly from nothing to the full wall.
//! * **Portal** (an open door or window in that wall): `portal` 0..1 is the open share of the
//!   path. Energy adds: `open + (1 - open) * through_the_wall`, the rule that makes a 1 % gap
//!   limit any wall to 20 dB.
//! * **Obstruction** (a pillar or a corner between source and listener, the room still shared):
//!   the direct sound diffracts around it, losing 3 dB of bass and 13.5 dB at 4 kHz.
//! * **Bass leakage**: loud sound behind a wall comes through as thumping bass (the wall moves
//!   as a whole). When the sound is loud the low band gets up to `bass_leak` x 10 dB more: what
//!   makes music next door "bass thumps" (recordings of music through walls fall 8 to 15 dB per
//!   octave above 250 Hz, steeper than the walls' laboratory loss alone).
//!
//! The filter is a gain and six first-order shelves, one per octave: a falling shelf has its
//! pole at the octave's centre and its zero where the loss of that octave is reached (6 dB per
//! octave, the mass law's slope); a rising one (glass above its coincidence dip) ends at the
//! next centre. Everything is smoothed per sample, so values may change every frame without
//! clicks.

#![allow(clippy::needless_range_loop)] // per-band and per-channel DSP state, indexed in step

use super::material::{band_value, Wall};
use super::on;
use super::BANDS;
use crate::blocks::hz_coef;

/// Obstruction losses (dB) at [`BANDS`] for a fully hidden source: what diffraction around an
/// edge does to the direct sound (Maekawa's barrier curves at small Fresnel numbers).
pub const OBSTRUCTION_DB: [f32; 6] = [3.0, 4.5, 6.5, 8.5, 11.0, 13.5];
const SMOOTH_SECS: f32 = 0.02;
/// Shelves in the filter, one per octave band.
pub const SHELVES: usize = 6;

/// Per-source occlusion settings. Plain `Copy` data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OcclusionParams {
    /// 0..1: how much of the wall's loss applies (0 = clear path, 1 = fully behind the wall).
    pub occlusion: f32,
    /// What the wall is.
    pub wall: Wall,
    /// Wall thickness in metres; 0 means the wall's reference thickness.
    pub thickness: f32,
    /// 0..1: open share of the path through the wall (a door ajar, an open window).
    pub portal: f32,
    /// 0..1: something in the way inside the same room (a pillar, a corner).
    pub obstruction: f32,
    /// 0..1: how much loud bass leaks through more than the rest. Default 0.5.
    pub bass_leak: f32,
}

impl Default for OcclusionParams {
    fn default() -> Self {
        OcclusionParams { occlusion: 0.0, wall: Wall::WoodDoor, thickness: 0.0, portal: 0.0, obstruction: 0.0, bass_leak: 0.5 }
    }
}

impl OcclusionParams {
    /// True when the filter does nothing (the sound passes bit for bit).
    pub fn is_clear(&self) -> bool {
        !on(self.occlusion) && !on(self.obstruction)
    }

    pub fn sanitized(&self) -> OcclusionParams {
        let f = |x: f32| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
        OcclusionParams {
            occlusion: f(self.occlusion),
            wall: self.wall,
            thickness: if self.thickness.is_finite() { self.thickness.max(0.0) } else { 0.0 },
            portal: f(self.portal),
            obstruction: f(self.obstruction),
            bass_leak: f(self.bass_leak),
        }
    }

    /// Loss in dB at `hz` of the path through the wall and portal (obstruction excluded).
    pub fn wall_loss_db(&self, hz: f32) -> f32 {
        let p = self.sanitized();
        let tl = band_value(&p.wall.loss(p.thickness), hz) * p.occlusion;
        let through = 10f32.powf(-tl / 10.0);
        let e = p.portal + (1.0 - p.portal) * through;
        -10.0 * e.max(1e-9).log10()
    }

    /// Target loss in dB at `hz`, wall and obstruction together.
    pub fn loss_db(&self, hz: f32) -> f32 {
        let p = self.sanitized();
        band_value(&OBSTRUCTION_DB, hz) * p.obstruction + self.wall_loss_db(hz)
    }
}

/// A gain and one shelf per octave band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShelfDesign {
    pub gain: f32,
    /// High-frequency gain of each shelf relative to its low-frequency gain.
    pub ratio: [f32; SHELVES],
    /// Each shelf's pole.
    pub pole_hz: [f32; SHELVES],
}

/// The filter for losses `loss_db` at [`BANDS`]. Closed form, no iteration: at every octave
/// centre the response is within 3 dB of the table for walls that follow the mass law, and
/// within about 5 dB where the table is steeper than 6 dB per octave (a drywall's
/// mass-spring-mass rise, glass's coincidence dip).
pub fn design(loss_db: &[f32; 6]) -> ShelfDesign {
    let next = loss_db[5] + 0.5 * (loss_db[5] - loss_db[4]);
    let mut d = ShelfDesign { gain: 10f32.powf(-loss_db[0] / 20.0), ratio: [1.0; SHELVES], pole_hz: BANDS };
    for k in 0..SHELVES {
        let to = if k + 1 < 6 { loss_db[k + 1] } else { next };
        let step = to - loss_db[k];
        d.ratio[k] = 10f32.powf(-step / 20.0);
        // A rising shelf completes at its pole, a falling one starts there.
        d.pole_hz[k] = if step < 0.0 { 2.0 * BANDS[k] } else { BANDS[k] };
    }
    // Centre the remaining error (each pole's corner rounds the ramps).
    let bias: f32 = (0..6).map(|b| -20.0 * design_response(&d, BANDS[b]).max(1e-12).log10() - loss_db[b]).sum::<f32>() / 6.0;
    d.gain *= 10f32.powf(bias / 20.0);
    d
}

/// Magnitude of a [`ShelfDesign`] at `hz` (analog prototype).
pub fn design_response(d: &ShelfDesign, hz: f32) -> f32 {
    let mut m = d.gain;
    for k in 0..SHELVES {
        let x = hz / d.pole_hz[k];
        let r = d.ratio[k];
        m *= ((1.0 + (r * x) * (r * x)) / (1.0 + x * x)).sqrt();
    }
    m
}

/// The per-source occlusion filter (stereo).
pub struct Occluder {
    sr: f32,
    params: OcclusionParams,
    /// Overall gain, shelf ratios and pole coefficients: current (smoothed per sample) and target.
    gain: f32,
    ratio: [f32; SHELVES],
    coef: [f32; SHELVES],
    t_gain: f32,
    t_ratio: [f32; SHELVES],
    t_coef: [f32; SHELVES],
    /// One-pole low-pass states per shelf and channel.
    lp: [[f32; SHELVES]; 2],
    k: f32,
    /// Low-band level follower for bass leakage.
    env: f32,
    env_lp: f32,
    env_a: f32,
    env_k: f32,
    loud: f32,
    leak: f32,
    leak_target_max: f32,
    leak_gain: f32,
    phase: u32,
    clear: bool,
}

impl Occluder {
    pub fn new(sample_rate: f32) -> Occluder {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 { sample_rate } else { 48000.0 };
        let coef: [f32; SHELVES] = core::array::from_fn(|k| hz_coef(BANDS[k], sr));
        Occluder {
            sr,
            params: OcclusionParams::default(),
            gain: 1.0,
            ratio: [1.0; SHELVES],
            coef,
            t_gain: 1.0,
            t_ratio: [1.0; SHELVES],
            t_coef: coef,
            lp: [[0.0; SHELVES]; 2],
            k: 1.0 - (-3.0 / (SMOOTH_SECS * sr)).exp(),
            env: 0.0,
            env_lp: 0.0,
            env_a: hz_coef(160.0, sr),
            env_k: 1.0 - (-1.0 / (0.05 * sr)).exp(),
            loud: 0.0,
            leak: 0.0,
            leak_target_max: 0.0,
            leak_gain: 0.0,
            phase: 0,
            clear: true,
        }
    }

    pub fn params(&self) -> &OcclusionParams {
        &self.params
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    /// Set the targets; the filter glides there in about 20 ms.
    pub fn set(&mut self, p: &OcclusionParams) {
        let p = p.sanitized();
        if p == self.params {
            return;
        }
        self.params = p;
        let loss: [f32; 6] = core::array::from_fn(|b| p.loss_db(BANDS[b]));
        let d = design(&loss);
        self.t_gain = d.gain;
        self.t_ratio = d.ratio;
        self.t_coef = core::array::from_fn(|k| hz_coef(d.pole_hz[k], self.sr));
        // Leakage only matters with a wall in the way.
        let wall_db = p.wall_loss_db(125.0);
        self.leak_target_max = p.bass_leak * (wall_db / 20.0).min(1.0);
        // Stay bypassed when a clear path is set on a filter that is already clear.
        self.clear = self.clear && p.is_clear();
    }

    /// Jump to the targets (no glide), e.g. when a source spawns behind a wall.
    pub fn snap(&mut self) {
        self.gain = self.t_gain;
        self.ratio = self.t_ratio;
        self.coef = self.t_coef;
    }

    pub fn reset(&mut self) {
        self.lp = [[0.0; SHELVES]; 2];
        self.env = 0.0;
        self.env_lp = 0.0;
    }

    /// True when the filter is (and has settled at) a clear path: it then passes samples
    /// through untouched.
    pub fn is_bypassed(&self) -> bool {
        self.clear
    }

    fn settled_clear(&self) -> bool {
        self.params.is_clear()
            && (self.gain - 1.0).abs() < 1e-5
            && self.ratio.iter().all(|r| (r - 1.0).abs() < 1e-5)
            && self.leak < 1e-5
    }

    /// Filter in place. Never allocates, locks or blocks.
    pub fn process(&mut self, left: &mut [f32], right: &mut [f32]) {
        if self.clear {
            return;
        }
        let n = left.len().min(right.len());
        let k = self.k;
        for i in 0..n {
            self.gain += (self.t_gain - self.gain) * k;
            for s in 0..SHELVES {
                self.ratio[s] += (self.t_ratio[s] - self.ratio[s]) * k;
                self.coef[s] += (self.t_coef[s] - self.coef[s]) * k;
            }
            // Bass leakage: a low-band level follower drives a boost of the low band.
            let mid = 0.5 * (left[i] + right[i]);
            self.env_lp += self.env_a * ((if mid.is_finite() { mid } else { 0.0 }) - self.env_lp);
            self.env += (self.env_lp * self.env_lp - self.env) * self.env_k;
            if self.phase == 0 {
                // -36 dB .. -6 dB (full scale) of bass maps to none .. full leakage.
                let level_db = 10.0 * (self.env + 1e-12).log10();
                let x = ((level_db + 36.0) / 30.0).clamp(0.0, 1.0);
                self.loud = x * x * (3.0 - 2.0 * x);
                // Up to +10 dB on the band below ~160 Hz, as a parallel path.
                self.leak_gain = 10f32.powf(0.5 * self.leak) - 1.0;
            }
            self.phase = (self.phase + 1) % 16;
            self.leak += (self.leak_target_max * self.loud - self.leak) * self.env_k;
            let boost = self.leak_gain * self.gain * self.env_lp;
            for (c, s) in [&mut left[i], &mut right[i]].into_iter().enumerate() {
                let x = if s.is_finite() { *s } else { 0.0 };
                let mut y = self.gain * x;
                let st = &mut self.lp[c];
                for sh in 0..SHELVES {
                    st[sh] += self.coef[sh] * (y - st[sh]);
                    y = st[sh] + self.ratio[sh] * (y - st[sh]);
                }
                *s = y + boost;
            }
            if self.settled_clear() {
                // Back at a clear path: stop filtering.
                self.gain = 1.0;
                self.ratio = [1.0; SHELVES];
                self.coef = self.t_coef;
                self.clear = true;
                self.reset();
                return;
            }
        }
    }
}
