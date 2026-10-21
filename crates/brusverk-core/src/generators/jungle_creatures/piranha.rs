//! Piranhas: a feeding frenzy, continuous, by `frenzy`.
//!
//! There is no CC0 recording of piranhas feeding; the nearest is a frenzy of carp at the
//! surface (martialway47 "Seagulls, Ducks and Carp Fish Feeding Frenzy", in
//! `target/refs/jungle_creatures/piranha`): a dense, boiling patter of small splashes (tens a
//! second), slaps of tails and the surface churning, centred near 1..2 kHz. Piranhas add their
//! bites: short, dry, high snaps of the teeth.
//!
//! Layers: the churning surface (filtered noise that surges), small splashes (a crack and a few
//! [`Bubbles`]), tail slaps (low and short), bites (a tick and a tiny bony ring at 1.8..4 kHz).
//! Their rates rise steeply with `frenzy`: at 0.2 a few fish nibble, at 1 the water boils.

use super::{instance_seed, Hit};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise};
use crate::dsp::{minnaert_hz, Air, Bubbles};
use crate::filter::{FilterMode, Svf};
use crate::math::Rng;
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, GAIN, UNIT};

model_params! {
    /// A piranha frenzy: rates at full frenzy and the layers' levels.
    PiranhaParams / PiranhaParamId {
        splash_rate: "splash/rate" = 40.0, exp(5.0, 120.0);
        bite_rate: "bite/rate" = 18.0, exp(2.0, 60.0);
        splashes: "splash/level" = 1.0, GAIN;
        bites: "bite/level" = 1.0, GAIN;
        churn: "churn/level" = 1.0, GAIN;
        size: "fish/size" = 0.4, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

/// Output level, set by LUFS against `stream` and `swim` (see tests/jungle_creatures.rs).
const LEVEL: f32 = 2.8;

/// How busy the water is for `frenzy` 0..1 (0..1, steep: a frenzy is a threshold).
pub fn busy(frenzy: f32) -> f32 {
    let f = frenzy.clamp(0.0, 1.0);
    f * f * (0.4 + 0.6 * f)
}

pub struct Piranha {
    sr: f32,
    rng: Rng,
    noise: Noise,
    surge: SlowNoise,
    churn_bp: Svf,
    churn_lp: OnePole,
    crack: Hit,
    crack_lp: Svf,
    slap: Hit,
    slap_lp: Svf,
    bite: Hit,
    bite_bp: [Svf; 2],
    bite_ring: Hit,
    bite_k: usize,
    tick_hp: OnePole,
    pool: Bubbles,
    low_cut: Svf,
    air: Air,
}

impl Generator for Piranha {
    type P = PiranhaParams;
    const NAME: &'static str = "piranha";
    const CATEGORY: &'static str = "jungle";
    const DOC: &'static str = "A piranha feeding frenzy, continuous: small splashes, tail slaps, dry snapping bites and the churning surface, \
        all rising steeply with `frenzy` (0 calm water, 0.3 a few nibbling, 1 the water boils).";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec {
            name: "frenzy",
            default: 0.6,
            doc: "0 calm (silent) .. 1 boiling water",
        },
        InputSpec {
            name: "distance",
            default: 0.0,
            doc: "0 at the bank .. 1 far off",
        },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.3;

    fn presets() -> Vec<(&'static str, PiranhaParams)> {
        let d = PiranhaParams::default();
        vec![
            ("Frenzy", d),
            (
                "Nibbling",
                PiranhaParams {
                    splash_rate: 20.0,
                    bite_rate: 10.0,
                    churn: 0.6,
                    gain: 1.4,
                    ..d
                },
            ),
            (
                "Big fish",
                PiranhaParams {
                    size: 0.8,
                    splash_rate: 25.0,
                    bites: 0.7,
                    ..d
                },
            ),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xB12A_4A00);
        Piranha {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            surge: SlowNoise::new(seed ^ 3),
            churn_bp: Svf::default(),
            churn_lp: OnePole::default(),
            crack: Hit::default(),
            crack_lp: Svf::default(),
            slap: Hit::default(),
            slap_lp: Svf::default(),
            bite: Hit::default(),
            bite_bp: [Svf::default(); 2],
            bite_ring: Hit::default(),
            bite_k: 0,
            tick_hp: OnePole::default(),
            pool: Bubbles::new(),
            low_cut: Svf::default(),
            air: Air::default(),
        }
    }

    fn block(&mut self, x: &[f32], p: &PiranhaParams, out: &mut [f32]) {
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        let (frenzy, distance) = (x[0], x[1]);
        let b = busy(frenzy);
        let size = p.size;
        // Distance takes the top off, but splashes stay splashes (down to 2.5 kHz).
        self.air
            .set(distance, 18000.0, 3000.0, 1.0 - 0.5 * distance, sr);
        // The surface surges as the school turns.
        let surge = 0.6 + 0.4 * self.surge.advance(2.5, dt);
        self.churn_bp
            .set(FilterMode::BandPass, 900.0 * (1.0 - 0.3 * size), 0.15, sr);
        self.crack_lp
            .set(FilterMode::LowPass, 3500.0 * (1.0 - 0.4 * size), 0.1, sr);
        self.slap_lp
            .set(FilterMode::LowPass, 700.0 * (1.0 - 0.4 * size), 0.2, sr);
        let splash_p = p.splash_rate * b * (0.5 + 0.8 * surge) / sr;
        let bite_p = p.bite_rate * b * (0.6 + 0.6 * surge) / sr;
        let slap_p = p.splash_rate * 0.3 * b / sr;
        let churn_lv = 0.3 * p.churn * b.sqrt() * surge;
        let churn_coef = hz_coef(4000.0, sr);
        let tick_coef = hz_coef(2000.0, sr);
        // Splashing water has little under 100 Hz (the recording: 0..50 Hz 18..21 dB down).
        self.low_cut.set(FilterMode::HighPass, 110.0, 0.1, sr);
        let (rlo, rhi) = (1.0 + 1.5 * size, 3.0 + 4.0 * size);
        for o in out.iter_mut() {
            if b > 0.0 {
                let u = self.rng.next_f32();
                if u < splash_p {
                    let a = p.splashes * self.rng.range(0.25, 1.0).powi(2);
                    self.crack.hit(a * 0.5, 0.0005, 0.012 + 0.02 * size, sr);
                    for _ in 0..1 + (self.rng.next_f32() * 2.5) as usize {
                        let r = rlo * (rhi / rlo).powf(self.rng.next_f32());
                        self.pool.spawn(
                            minnaert_hz(r),
                            a * self.rng.range(0.05, 0.15),
                            0.04,
                            1.0,
                            sr,
                        );
                    }
                } else if u < splash_p + slap_p {
                    self.slap.hit(
                        p.splashes * self.rng.range(0.4, 1.0) * 0.8,
                        0.002,
                        0.05 + 0.05 * size,
                        sr,
                    );
                }
                if self.rng.next_f32() < bite_p {
                    let a = p.bites * self.rng.range(0.4, 1.0);
                    self.bite.hit(a * 0.7, 0.0002, 0.003, sr);
                    self.bite_ring.hit(a, 0.0003, 0.015, sr);
                    self.bite_k ^= 1;
                    let hz = self.rng.range(1800.0, 4000.0) * (1.0 - 0.3 * size);
                    self.bite_bp[self.bite_k].set(FilterMode::BandPass, hz, 0.9, sr);
                }
            }
            let w = self.noise.white();
            let pink = self.noise.pink();
            let churn = self.churn_lp.lp(self.churn_bp.tick(pink), churn_coef) * churn_lv;
            let crack = self.crack_lp.tick(w) * self.crack.tick();
            let slap = self.slap_lp.tick(pink) * self.slap.tick() * 2.0;
            let bk = self.bite.tick();
            let ring = self.bite_ring.tick();
            let ex = w * ring;
            let (e0, e1) = if self.bite_k == 0 {
                (ex, 0.0)
            } else {
                (0.0, ex)
            };
            let bite = self.tick_hp.hp(w, tick_coef) * bk
                + (self.bite_bp[0].tick(e0) + self.bite_bp[1].tick(e1)) * 0.25;
            let y = self
                .low_cut
                .tick(churn + crack + slap + bite + self.pool.tick());
            *o = self.air.tick(y) * LEVEL * p.gain;
        }
        self.pool.end_block(1e-5);
        for h in [
            &mut self.crack,
            &mut self.slap,
            &mut self.bite,
            &mut self.bite_ring,
        ] {
            h.quiet();
        }
    }
}
