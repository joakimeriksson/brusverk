//! A crocodile: jaw snap, hiss, bellow, tail splash.
//!
//! Measured on CC0 recordings (`target/refs/jungle_creatures/crocodile`): alligator bellows
//! (craigsmith "G12-01 Alligator Growl", D.jones "Alligator Growls 02", CaveboyTup "T-Rex
//! Calls", which is an alligator) are swells of 1.6..2.5 s (a 0.4..0.6 s rise, a 0.6..0.8 s
//! fall), a bout's bellows about 7 s apart. The voice pulses at 33..43 Hz (D.jones: 43 Hz
//! falling to 33 Hz over 1.5 s, clarity 0.7..0.8), often with its octave (70..85 Hz) stronger
//! than itself; the spectrum is dark: centroid 160..210 Hz, the 50..400 Hz bands within 5 dB of
//! each other, 400 Hz..1 kHz 12..18 dB down, 1..2.5 kHz 22..28 dB down, above 2.5 kHz 40 dB
//! down. The infrasonic part of a real bellow (near 20 Hz, which makes the water on the back
//! "dance" in sprays of droplets) is not in these recordings (they roll off under 50 Hz); it is
//! added after the literature, with the dancing water as a shimmer of droplets and spray that
//! pulses with it.
//!
//! The jaw snap, the hiss and the tail splash were not recorded: the snap is a bony clack (two
//! clacks, the teeth then the jaws, 15..25 ms apart) over the thump of the head, the hiss is
//! breath through two broad throat resonances, and the splashes are [`Splash`] itself.

use super::{far, instance_seed, Due, Hit, Room, Utter, Voice, SETTLE};
use crate::blocks::{hz_coef, mix_seed, OnePole, SlowNoise};
use crate::dsp::{minnaert_hz, size_scale, Air, Bubbles};
use crate::filter::{FilterMode, Svf};
use crate::generators::voice::Shape;
use crate::generators::water::{Splash, SplashParams};
use crate::math::{Rng, TAU};
use crate::model::{Generator, InputSpec};
use crate::noise::Noise;
use crate::params::{exp, int, lin, GAIN, UNIT};

model_params! {
    /// A crocodile's call: `call/type` 0 jaw snap, 1 hiss, 2 bellow, 3 tail splash.
    CrocParams / CrocParamId {
        call: "call/type" = 0.0, int(0, 3);
        pitch: "voice/pitch_semitones" = 0.0, lin(-12.0, 12.0);
        length: "shape/length" = 1.0, exp(0.5, 2.0);
        dance: "water/dance" = 0.7, UNIT;
        variation: "shape/variation" = 0.5, UNIT;
        room: "space/room" = 0.15, UNIT;
        gain: "master/gain" = 1.0, GAIN;
    }
}

pub const SNAP: u8 = 0;
pub const HISS: u8 = 1;
pub const BELLOW: u8 = 2;
pub const TAIL: u8 = 3;

/// The bellow's voice pulse (Hz) for `size` 0..1: 48 Hz for a young caiman, 32 for a big
/// alligator, 24 for a giant (measured 24, and 33..43).
pub fn bellow_hz(size: f32) -> f32 {
    48.0 * (0.5f32).powf(size.clamp(0.0, 1.0))
}

// Queued events.
const E_CLACK: u8 = 0;
const E_SPLASH: u8 = 1;
const E_SWISH: u8 = 2;

// Output levels, set by LUFS against `elephant_trumpet` and `splash` (see tests/jungle_creatures.rs).
const SNAP_GAIN: f32 = 1.2;
const HISS_GAIN: f32 = 0.45;
const BELLOW_GAIN: f32 = 1.2;
const DANCE_GAIN: f32 = 0.25;
/// The fundamental's sine under the voice, relative to it.
const SUB_LEVEL: f32 = 0.3;

pub struct Crocodile {
    sr: f32,
    rng: Rng,
    noise: Noise,
    due: Due,
    // Snap: clack resonators (teeth, jaw bone), a click, the thump of the head.
    clack: Hit,
    bone: [Svf; 3],
    bone_lv: [f32; 3],
    click: Hit,
    click_hp: OnePole,
    thump: Hit,
    thump_lp: Svf,
    // Hiss.
    hiss_on: f32,
    hiss_t: f32,
    hiss_len: f32,
    hiss_bp: [Svf; 3],
    flutter: SlowNoise,
    // Bellow.
    voice: Voice,
    sub_phase: f32,
    sub_hz: f32,
    sub_amp: f32,
    bellow_t: f32,
    bellow_len: f32,
    drops: Bubbles,
    spray_hp: OnePole,
    spray_lp: OnePole,
    dance: f32,
    // Tail and water.
    swish: Hit,
    swish_bp: Svf,
    swish_hz: f32,
    splash: Splash,
    splash_p: SplashParams,
    splash_buf: [f32; crate::blocks::BLOCK],
    splash_in: [f32; 4],
    air: Air,
    room: Room,
    size: f32,
    distance: f32,
    in_water: f32,
    power: f32,
    active: bool,
    pitch_ratio: f32,
}

impl Crocodile {
    fn bone_tune(&mut self, size: f32, tune: f32) {
        let s = size_scale(0.3 + 0.5 * size);
        let sr = self.sr;
        let jitter = |rng: &mut Rng| rng.range(0.92, 1.08);
        for (k, (hz, q)) in [(820.0, 0.93), (1750.0, 0.94), (3300.0, 0.9)]
            .into_iter()
            .enumerate()
        {
            let f = (hz / s.sqrt() * tune * jitter(&mut self.rng)).min(0.42 * sr);
            self.bone[k].set(FilterMode::BandPass, f, q, sr);
        }
        self.bone_lv = [1.0, 0.7, 0.45];
    }

    fn start_splash(&mut self, power: f32, size: f32, flat: f32, amp: f32) {
        self.splash_in = [power * amp.min(1.0), self.distance, size, flat];
        self.splash_p.pitch = 0.0;
        self.splash_p.gain = amp.clamp(0.0, 2.0);
        let (x, p) = (self.splash_in, self.splash_p);
        Generator::trigger(&mut self.splash, &x, &p);
    }
}

impl Generator for Crocodile {
    type P = CrocParams;
    const NAME: &'static str = "crocodile";
    const CATEGORY: &'static str = "jungle";
    const DOC: &'static str = "A crocodile, one-shot by `call/type`: a jaw snap (a bony double clack over the thump of the head, and a water slap \
        when `in_water`), a breathy hiss, the bellow (a 30..60 Hz pulsing growl swelling for two seconds over an infrasonic hum, the water \
        dancing on its back in sprays of droplets), and a tail splash.";
    const INPUTS: &'static [InputSpec] = &[
        InputSpec {
            name: "power",
            default: 1.0,
            doc: "Soft .. full force",
        },
        InputSpec {
            name: "distance",
            default: 0.0,
            doc: "0 right here .. 1 far off (duller, quieter)",
        },
        InputSpec {
            name: "size",
            default: 0.6,
            doc: "0 a young caiman .. 1 a giant: lower, heavier, longer",
        },
        InputSpec {
            name: "in_water",
            default: 1.0,
            doc:
                "0 on land .. 1 in water: water slaps, splashes and the dancing water of the bellow",
        },
    ];
    const INPUT_SMOOTH_SECS: f32 = 0.0;
    const ONE_SHOT: bool = true;
    const TRANSPOSES: bool = true;

    fn presets() -> Vec<(&'static str, CrocParams)> {
        let d = CrocParams::default();
        vec![
            ("Jaw snap", d),
            ("Hiss", CrocParams { call: 1.0, ..d }),
            ("Bellow", CrocParams { call: 2.0, ..d }),
            ("Tail splash", CrocParams { call: 3.0, ..d }),
            (
                "Swamp bellow",
                CrocParams {
                    call: 2.0,
                    room: 0.5,
                    length: 1.3,
                    dance: 1.0,
                    ..d
                },
            ),
            (
                "Cartoon snap",
                CrocParams {
                    call: 0.0,
                    pitch: 5.0,
                    ..d
                },
            ),
        ]
    }

    fn new(sr: f32) -> Self {
        let seed = instance_seed(0xC20C_0D11);
        Crocodile {
            sr,
            rng: Rng::new(mix_seed(seed ^ 1)),
            noise: Noise::new(mix_seed(seed ^ 2)),
            due: Due::default(),
            clack: Hit::default(),
            bone: [Svf::default(); 3],
            bone_lv: [0.0; 3],
            click: Hit::default(),
            click_hp: OnePole::default(),
            thump: Hit::default(),
            thump_lp: Svf::default(),
            hiss_on: 0.0,
            hiss_t: 0.0,
            hiss_len: 0.0,
            hiss_bp: [Svf::default(); 3],
            flutter: SlowNoise::new(seed ^ 3),
            voice: Voice::new(seed ^ 4, true),
            sub_phase: 0.0,
            sub_hz: 20.0,
            sub_amp: 0.0,
            bellow_t: 0.0,
            bellow_len: 0.0,
            drops: Bubbles::new(),
            spray_hp: OnePole::default(),
            spray_lp: OnePole::default(),
            dance: 0.0,
            swish: Hit::default(),
            swish_bp: Svf::default(),
            swish_hz: 400.0,
            splash: Splash::new(sr),
            splash_p: SplashParams {
                room: 0.0,
                ..Default::default()
            },
            splash_buf: [0.0; crate::blocks::BLOCK],
            splash_in: [0.0; 4],
            air: Air::default(),
            room: Room::new(sr),
            size: 0.6,
            distance: 0.0,
            in_water: 1.0,
            power: 1.0,
            active: false,
            pitch_ratio: 1.0,
        }
    }

    fn set_pitch_ratio(&mut self, ratio: f32) {
        self.pitch_ratio = ratio;
        Generator::set_pitch_ratio(&mut self.splash, ratio);
    }

    fn trigger(&mut self, x: &[f32], p: &CrocParams) {
        let (power, distance, size, in_water) = (x[0].max(0.05), x[1], x[2], x[3]);
        let sr = self.sr;
        let v = p.variation.clamp(0.0, 1.0);
        if !self.active {
            self.due.clear();
            self.room.clear();
            self.air.reset();
        }
        let size = (size + 0.05 * v * self.rng.next_bipolar()).clamp(0.0, 1.0);
        self.size = size;
        self.in_water = in_water;
        self.distance = distance;
        self.power = power;
        let tune =
            (p.pitch / 12.0).exp2() * self.pitch_ratio * (1.0 + 0.03 * v * self.rng.next_bipolar());
        let heavy = 0.5 + size;
        match p.call.round() as u8 {
            SNAP => {
                self.bone_tune(size, tune);
                // Teeth first, then the jaws slam (the louder clack) 15..25 ms later.
                let gap = self.rng.range(0.015, 0.025) * (0.8 + 0.4 * size);
                let a = power.powf(0.7) * SNAP_GAIN;
                self.clack.hit(a * 0.35, 0.0005, 0.02, sr);
                self.click.hit(a * 0.25, 0.0005, 0.004, sr);
                self.due.push(gap, E_CLACK, a, 0.0);
                self.thump_lp.set(
                    FilterMode::LowPass,
                    (160.0 / heavy.sqrt() * tune).min(0.4 * sr),
                    0.3,
                    sr,
                );
                if in_water > 0.05 {
                    // The jaws slap the surface.
                    self.due
                        .push(gap + 0.004, E_SPLASH, in_water * (0.5 + 0.3 * power), -0.95);
                }
            }
            HISS => {
                self.hiss_len = self.rng.range(1.1, 1.8) * p.length * (0.8 + 0.4 * size);
                self.hiss_t = 0.0;
                self.hiss_on = power.powf(0.8) * HISS_GAIN;
                let s = (1.0 - 0.35 * size) * tune;
                for (k, (hz, q)) in [(700.0, 0.45), (1900.0, 0.4), (4200.0, 0.3)]
                    .into_iter()
                    .enumerate()
                {
                    self.hiss_bp[k].set(FilterMode::BandPass, (hz * s).min(0.42 * sr), q, sr);
                }
            }
            BELLOW => {
                let f0 = bellow_hz(size) * tune;
                self.bellow_len = self.rng.range(1.8, 2.4) * p.length * (0.85 + 0.3 * size);
                self.bellow_t = 0.0;
                // The voice falls about 3 semitones over the bellow (43 -> 33 Hz measured).
                let u = Utter {
                    hz: (f0 * 1.06, f0 * 1.1, f0 * 0.85),
                    mid: 0.25,
                    dur: self.bellow_len,
                    attack: 0.45 * p.length.sqrt(),
                    release: 0.7 * p.length.sqrt(),
                    voiced: 1.0,
                    breath: 0.25,
                    shape: Shape {
                        vowel: 4.0,
                        shift: 1.1 / heavy.sqrt(),
                        q: 0.7,
                        sub: 0.3,
                        sub_n: 2,
                        jitter: 0.04,
                        shimmer: 0.2,
                        tilt_hz: 3000.0,
                        wave: crate::osc::Waveform::Saw,
                    },
                    chaos: 0.04,
                    chaos_hz: 9.0,
                    flutter: 0.25,
                    flutter_hz: self.rng.range(5.0, 8.0),
                    gain: power.powf(0.8) * BELLOW_GAIN,
                };
                self.voice.start(u, 1.0, sr);
                // The fundamental itself, infrasonic for a big one: the hum that shakes the water.
                self.sub_hz = f0;
                self.sub_phase = 0.0;
                self.sub_amp = power.powf(0.8) * BELLOW_GAIN * SUB_LEVEL;
                self.dance = p.dance * in_water * power;
                self.drops.pitch = tune.sqrt();
            }
            _ => {
                // The tail swings (a swish), then hits the water (or the mud).
                self.swish_hz = 350.0 * tune / heavy.sqrt();
                self.swish.hit(power * 0.25, 0.08, 0.18, sr);
                let at = self.rng.range(0.09, 0.14);
                self.due.push(at, E_SWISH, 0.0, 0.0);
                if in_water > 0.05 {
                    self.due
                        .push(at + 0.01, E_SPLASH, in_water * (0.7 + 0.5 * power), 0.65);
                    // The water thrown up comes down again a moment later.
                    self.due.push(
                        at + self.rng.range(0.25, 0.4),
                        E_SPLASH,
                        in_water * 0.35 * power,
                        0.9,
                    );
                }
                if in_water < 0.95 {
                    // A thud on the bank.
                    self.thump_lp
                        .set(FilterMode::LowPass, 140.0 * tune, 0.3, sr);
                    self.due
                        .push(at + 0.01, E_CLACK, -(1.0 - in_water) * power, 0.0);
                }
            }
        }
        far(&mut self.air, distance, sr);
        self.active = true;
    }

    fn is_active(&self) -> bool {
        self.active
    }

    fn length(p: &CrocParams) -> Option<f32> {
        let call = match p.call.round() as u8 {
            // The slap: a small flat splash just after the clacks rings out within 1.5 s (measured).
            SNAP => 1.5,
            HISS => 1.8 * p.length * 1.2 * 1.05 + 0.05,
            BELLOW => 2.4 * p.length * 1.15 * 1.05 + 0.2,
            // Both splashes ring out within 3.4 s at full size and power (measured over 80
            // seeds; `Splash`'s own bound is for its biggest objects and far longer).
            _ => 3.8,
        };
        // The room rings 0.8 + 2.6 room seconds after the call.
        Some(call + 0.9 + 2.6 * p.room + SETTLE)
    }

    fn block(&mut self, _x: &[f32], p: &CrocParams, out: &mut [f32]) {
        out.iter_mut().for_each(|s| *s = 0.0);
        if !self.active {
            return;
        }
        let sr = self.sr;
        let n = out.len();
        let dt = n as f32 / sr;
        while let Some((kind, amp, val)) = self.due.pop(dt) {
            match kind {
                E_CLACK if amp > 0.0 => {
                    self.clack.hit(amp, 0.0003, 0.05 + 0.04 * self.size, sr);
                    self.click.hit(amp * 0.5, 0.0002, 0.005, sr);
                    self.thump.hit(
                        amp * 1.2 * (0.5 + self.size),
                        0.002,
                        0.09 + 0.08 * self.size,
                        sr,
                    );
                }
                E_CLACK => self.thump.hit(-amp * 0.9, 0.006, 0.15, sr),
                E_SPLASH => {
                    // A negative `flat` is a jaw's slap: small and flat.
                    let (power, size) = (self.power, self.size);
                    let s = if val < 0.0 {
                        0.15 + 0.15 * size
                    } else {
                        0.3 + 0.45 * size
                    };
                    self.start_splash(power, s, val.abs(), amp);
                }
                _ => {}
            }
        }
        self.due.advance(dt);
        // Clacks and thumps.
        let click_coef = hz_coef(2500.0, sr);
        let busy = !(self.clack.idle() && self.click.idle() && self.thump.idle());
        if busy {
            for o in out.iter_mut() {
                let w = self.noise.white();
                let c = self.clack.tick();
                let ex = w * c;
                let bone = self.bone[0].tick(ex) * self.bone_lv[0]
                    + self.bone[1].tick(ex) * self.bone_lv[1]
                    + self.bone[2].tick(ex) * self.bone_lv[2];
                let click = self.click_hp.hp(w, click_coef) * self.click.tick();
                let thump = self.thump_lp.tick(self.noise.pink()) * self.thump.tick() * 3.0;
                *o += bone * 2.5 + click + thump;
            }
        }
        // Hiss: breath swelling in, a guttural flutter, fading at the end.
        if self.hiss_on > 0.0 {
            let len = self.hiss_len;
            let fl = self.flutter.advance(14.0, dt);
            for o in out.iter_mut() {
                let u = self.hiss_t / len;
                let env = if u < 0.07 {
                    (u / 0.07) * (u / 0.07)
                } else if u < 0.6 {
                    1.0
                } else {
                    ((1.0 - u) / 0.4).max(0.0).powf(1.5)
                };
                let w = self.noise.white();
                let h = self.hiss_bp[0].tick(w) * 0.9
                    + self.hiss_bp[1].tick(w)
                    + self.hiss_bp[2].tick(w) * 0.3;
                *o += h * env * self.hiss_on * (1.0 + 0.25 * fl);
                self.hiss_t += 1.0 / sr;
            }
            if self.hiss_t >= len {
                self.hiss_on = 0.0;
            }
        }
        // Bellow: the voice, the infrasonic hum, the water dancing.
        if self.voice.is_active() {
            self.voice.render(out, sr);
        }
        if self.bellow_t < self.bellow_len {
            let len = self.bellow_len;
            let rate = 2.0 * self.dance;
            let spray_hp = hz_coef(3000.0, sr);
            let spray_lp = hz_coef(9000.0, sr);
            for o in out.iter_mut() {
                let u = self.bellow_t / len;
                // Same swell as the voice (slow rise, longer fall), smooth at both ends.
                let env = if u < 0.22 {
                    let v = u / 0.22;
                    v * v * (3.0 - 2.0 * v)
                } else if u < 0.65 {
                    1.0
                } else {
                    let v = ((1.0 - u) / 0.35).max(0.0);
                    v * v * (3.0 - 2.0 * v)
                };
                self.sub_phase += self.sub_hz / sr;
                if self.sub_phase >= 1.0 {
                    self.sub_phase -= 1.0;
                }
                let s = (TAU * self.sub_phase).sin();
                *o += s * env * self.sub_amp;
                if rate > 0.0 {
                    // Droplets jump on the crest of each infrasonic cycle.
                    let crest = (s.max(0.0) * env).powi(2);
                    if self.rng.next_f32() < rate * crest * 260.0 / sr {
                        let r = self.rng.range(0.6, 2.2);
                        self.drops.spawn(
                            minnaert_hz(r),
                            self.rng.range(0.2, 1.0) * 0.05 * self.dance,
                            0.03,
                            1.0,
                            sr,
                        );
                    }
                    let w = self.noise.white();
                    let spray = self.spray_lp.lp(self.spray_hp.hp(w, spray_hp), spray_lp);
                    *o += (spray * crest * 0.35 + self.drops.tick()) * self.dance * DANCE_GAIN;
                }
                self.bellow_t += 1.0 / sr;
            }
        } else if self.drops.active() > 0 {
            for o in out.iter_mut() {
                *o += self.drops.tick() * self.dance * DANCE_GAIN;
            }
        }
        self.drops.end_block(1e-5);
        // Tail swish.
        if !self.swish.idle() {
            self.swish_bp
                .set(FilterMode::BandPass, self.swish_hz, 0.3, sr);
            for o in out.iter_mut() {
                *o += self.swish_bp.tick(self.noise.pink()) * self.swish.tick();
            }
        }
        // Distance on the creature's own sound; the splash has its own.
        for o in out.iter_mut() {
            *o = self.air.tick(*o);
        }
        if Generator::is_active(&self.splash) {
            let buf = &mut self.splash_buf[..n];
            let (x, sp) = (self.splash_in, self.splash_p);
            Generator::block(&mut self.splash, &x, &sp, buf);
            for (o, s) in out.iter_mut().zip(buf.iter()) {
                *o += *s;
            }
        }
        for o in out.iter_mut() {
            *o *= p.gain;
        }
        for h in [
            &mut self.clack,
            &mut self.click,
            &mut self.thump,
            &mut self.swish,
        ] {
            h.quiet();
        }
        let sounding = busy
            || !self.swish.idle()
            || self.hiss_on > 0.0
            || self.voice.is_active()
            || self.bellow_t < self.bellow_len
            || self.drops.active() > 0
            || self.due.pending()
            || Generator::is_active(&self.splash);
        if !self
            .room
            .process(out, sounding, 0.35 * p.room, 0.8 + 2.6 * p.room, sr)
        {
            self.active = false;
        }
    }
}
