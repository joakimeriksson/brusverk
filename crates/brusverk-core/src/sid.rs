//! A MOS 6581 / 8580 SID sound chip, driven by register writes, for C64-style game audio. There
//! is no 6502 and no `.sid` playback: a game (or [`crate::generators::chip`]) writes the 29
//! registers the way a C64 program would, and [`Sid::render`] turns them into audio at the host
//! rate.
//!
//! Written for Brusverk (MIT OR Apache-2.0) from public descriptions of the chip's behaviour,
//! not from any emulator's code or sampled tables:
//!
//! * the MOS 6581 SID data sheet (register map, waveform and envelope descriptions, the attack
//!   2 ms..8 s and decay/release 6 ms..24 s tables, filter 30 Hz..12 kHz, 3OFF, OSC3/ENV3);
//! * Bob Yannes' interview (Andreas Varga, 1996): 24-bit accumulators, the 23-bit noise shift
//!   register clocked from accumulator bit 19, combined waveforms as wired-AND of the waveform
//!   outputs, ring modulation as the triangle's MSB XOR'd with another oscillator's, a two-
//!   integrator-loop state-variable filter, the envelope's piecewise exponential decay;
//! * codebase64.org and C64 programmers' notes: the noise output taps, voice order for sync and
//!   ring (3->1, 1->2, 2->3), the envelope rate-counter periods and exponential thresholds
//!   (255/93/54/26/14/6), the ADSR "delay bug" of the 15-bit rate counter, the test bit, noise
//!   lock-up with combined waveforms, and the 6581's volume-register click used for digis;
//! * published die / circuit analyses describing the 6581's DACs as R-2R ladders with a 2R/R
//!   ratio near 2.2 and no termination (the 8580's are near ideal), which [`ladder`] models
//!   from the circuit rather than from measured tables.
//!
//! What is exact and what is approximate:
//!
//! * **Exact (bit level):** the 24-bit phase accumulator and 16-bit frequency register, the
//!   12-bit sawtooth, triangle and pulse comparator, the 23-bit noise LFSR and its taps, ring
//!   modulation and hard sync with the documented voice order, the 8-bit envelope counter, its
//!   rate periods, exponential divider and sustain nibble, the 15-bit rate counter (so the
//!   delay bug happens by itself; [`Sid::set_adsr_bug`] can turn it off), the test bit, OSC3 / ENV3.
//! * **Approximate (character, not bits):** combined waveforms (wired-AND plus a pull-down rule
//!   of our own, see [`combine`]); the 6581's DAC nonlinearity (a circuit model); the filter (a
//!   2-pole state-variable filter with a fitted cutoff curve per model, and for the 6581 an
//!   asymmetric soft overdrive of its input and output stages, for its dirty sound); DC offsets; the C64's
//!   output RC filters.
//!
//! The chip is run at twice the host rate in fixed point (a fractional number of chip cycles
//! per step, so the output is sampled on a uniform grid), the sawtooth, pulse, sync, ring and
//! noise steps are band-limited with polyBLEP at the exact sub-step time they happen, and a
//! half-band FIR decimates to the host rate. That keeps high pulses and saws free of aliasing
//! at 48 kHz for a fraction of the cost of clocking every chip cycle.

/// PAL C64 system clock in Hz.
pub const PAL_CLOCK: f64 = 985_248.0;
/// NTSC C64 system clock in Hz.
pub const NTSC_CLOCK: f64 = 1_022_727.0;
/// Internal steps per host sample.
pub const OVERSAMPLE: usize = 2;

/// Register offsets (voice `n`'s registers are at `7 * n` plus these).
pub mod reg {
    pub const FREQ_LO: u8 = 0x00;
    pub const FREQ_HI: u8 = 0x01;
    pub const PW_LO: u8 = 0x02;
    pub const PW_HI: u8 = 0x03;
    pub const CONTROL: u8 = 0x04;
    pub const AD: u8 = 0x05;
    pub const SR: u8 = 0x06;
    pub const FC_LO: u8 = 0x15;
    pub const FC_HI: u8 = 0x16;
    pub const RES_FILT: u8 = 0x17;
    pub const MODE_VOL: u8 = 0x18;
    pub const OSC3: u8 = 0x1B;
    pub const ENV3: u8 = 0x1C;
}

/// Control register bits.
pub mod ctrl {
    pub const GATE: u8 = 0x01;
    pub const SYNC: u8 = 0x02;
    pub const RING: u8 = 0x04;
    pub const TEST: u8 = 0x08;
    pub const TRI: u8 = 0x10;
    pub const SAW: u8 = 0x20;
    pub const PULSE: u8 = 0x40;
    pub const NOISE: u8 = 0x80;
}

/// Filter mode bits of register 0x18.
pub mod mode {
    pub const LP: u8 = 0x10;
    pub const BP: u8 = 0x20;
    pub const HP: u8 = 0x40;
    pub const OFF3: u8 = 0x80;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipModel {
    /// The original SID (C64 "breadbin"): nonlinear DACs and filter, a dirty, warm filter with a
    /// cutoff curve that bunches up at the bottom, large DC offsets (envelope thumps, loud digis).
    Mos6581,
    /// The later SID (C64C): near-linear DACs and cutoff, a clean filter, small offsets.
    Mos8580,
}

impl ChipModel {
    pub const NAMES: [&'static str; 2] = ["6581", "8580"];
    pub fn from_index(i: usize) -> Self {
        if i == 1 {
            ChipModel::Mos8580
        } else {
            ChipModel::Mos6581
        }
    }
}

/// Envelope rate-counter periods in chip cycles, one per 4-bit rate. One envelope step per
/// period: 255 steps of attack take 2 ms at rate 0 and 8 s at rate 15, as in the data sheet
/// (each period is the data-sheet attack time / 255 steps).
pub const RATE_PERIOD: [u32; 16] = [9, 32, 63, 95, 149, 220, 267, 313, 392, 977, 1954, 3126, 3907, 11720, 19532, 31251];

/// Data-sheet attack times (s) per rate; decay and release take three times as long (the
/// exponential divider adds steps), see [`RATE_PERIOD`].
pub const ATTACK_SECS: [f32; 16] = [0.002, 0.008, 0.016, 0.024, 0.038, 0.056, 0.068, 0.080, 0.100, 0.250, 0.500, 0.800, 1.0, 3.0, 5.0, 8.0];
pub const DECAY_SECS: [f32; 16] = [0.006, 0.024, 0.048, 0.072, 0.114, 0.168, 0.204, 0.240, 0.300, 0.750, 1.5, 2.4, 3.0, 9.0, 15.0, 24.0];

/// Rate ticks per envelope step while decaying or releasing from `level`: the counter slows at
/// 93, 54, 26, 14 and 6, approximating an exponential decay.
#[inline]
pub fn exp_period(level: u8) -> u8 {
    match level {
        94..=255 => 1,
        55..=93 => 2,
        27..=54 => 4,
        15..=26 => 8,
        7..=14 => 16,
        1..=6 => 30,
        0 => 1,
    }
}

// ---------------------------------------------------------------------------------------------
// Noise
// ---------------------------------------------------------------------------------------------

/// The 23-bit noise shift register: shifted left, bit 0 = bit 22 XOR bit 17 (a maximal-length
/// sequence, period 2^23 - 1). The noise waveform's eight bits are taps 22, 20, 16, 13, 11, 7,
/// 4 and 2 (waveform bits 11..4; the four low bits are zero).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lfsr(pub u32);

impl Lfsr {
    pub const SEED: u32 = 0x7F_FFFF;
    pub const PERIOD: u32 = (1 << 23) - 1;
    const TAPS: [u32; 8] = [22, 20, 16, 13, 11, 7, 4, 2];

    #[inline]
    pub fn clock(&mut self) {
        let r = self.0;
        let bit = ((r >> 22) ^ (r >> 17)) & 1;
        self.0 = ((r << 1) | bit) & 0x7F_FFFF;
    }

    /// The 12-bit noise waveform.
    #[inline]
    pub fn output(self) -> u32 {
        let r = self.0;
        let mut w = 0;
        for (k, &t) in Self::TAPS.iter().enumerate() {
            w |= ((r >> t) & 1) << (11 - k);
        }
        w
    }

    /// Combined waveforms pull the noise outputs low, and the chip writes those zeros back into
    /// the shift register (noise "lock-up": with enough clocks it fills with zeros and goes quiet
    /// until the test bit refills it).
    #[inline]
    fn write_back(&mut self, wave: u32) {
        for (k, &t) in Self::TAPS.iter().enumerate() {
            if (wave >> (11 - k)) & 1 == 0 {
                self.0 &= !(1 << t);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// DACs
// ---------------------------------------------------------------------------------------------

/// Bit weights of an `bits`-bit R-2R ladder DAC with the given 2R/R ratio, normalised so all
/// bits set gives 1. Superposition: each bit's output with the others at ground, by Thevenin
/// reduction from the LSB end. `terminated` adds the 2R to ground at the LSB end that an ideal
/// ladder has (the 6581 lacks it, so its LSBs weigh too much). With ratio 2 and termination the
/// weights are exactly binary.
pub fn ladder(bits: usize, ratio: f64, terminated: bool) -> Vec<f32> {
    let (r, r2) = (1.0f64, ratio);
    let mut w = vec![0.0f64; bits];
    for (b, wb) in w.iter_mut().enumerate() {
        // (Thevenin voltage, resistance) of everything below the current node; None = open.
        let mut th: Option<(f64, f64)> = if terminated { Some((0.0, r2)) } else { None };
        for i in 0..bits {
            let v_src = if i == b { 1.0 } else { 0.0 };
            // Node i: the bit's 2R leg in parallel with what is below.
            let (v, rr) = match th {
                None => (v_src, r2),
                Some((vt, rt)) => {
                    let g = 1.0 / rt + 1.0 / r2;
                    ((vt / rt + v_src / r2) / g, 1.0 / g)
                }
            };
            th = if i + 1 < bits { Some((v, rr + r)) } else { Some((v, rr)) };
        }
        *wb = th.map(|t| t.0).unwrap_or(0.0);
    }
    let total: f64 = w.iter().sum();
    w.iter().map(|x| (x / total) as f32).collect()
}

/// A 12-bit DAC as two 64-entry tables (low and high six bits; superposition makes them add).
#[derive(Clone)]
struct Dac12 {
    lo: [f32; 64],
    hi: [f32; 64],
}

impl Dac12 {
    fn new(ratio: f64, terminated: bool) -> Self {
        let w = ladder(12, ratio, terminated);
        let sum = |bits: u32, off: usize| (0..6).filter(|k| bits >> k & 1 == 1).map(|k| w[k + off]).sum::<f32>();
        Dac12 { lo: core::array::from_fn(|i| sum(i as u32, 0)), hi: core::array::from_fn(|i| sum(i as u32, 6)) }
    }

    #[inline]
    fn get(&self, w: u32) -> f32 {
        self.lo[(w & 63) as usize] + self.hi[((w >> 6) & 63) as usize]
    }
}

// ---------------------------------------------------------------------------------------------
// Waveforms
// ---------------------------------------------------------------------------------------------

/// Combined waveforms. On the chip, selecting several waveforms ties their output bits
/// together, and a 0 on any of them wins (wired-AND). The real result is weaker still, because
/// the bits load one another: a 1 survives only with enough 1s around it. Our own approximation
/// of that: keep the AND, then drop each 1 that has no neighbouring 1 in it; on the 8580 the
/// top bit is driven hard enough to stay. Not bit-exact; it gives the right family of sounds: quiet, bright,
/// strongest near the top of each ramp.
#[inline]
pub fn combine(and: u32, model: ChipModel) -> u32 {
    let up = (and << 1) & 0xFFF;
    let down = and >> 1;
    match model {
        ChipModel::Mos8580 => and & (up | down | 0x800),
        ChipModel::Mos6581 => and & (up | down),
    }
}

/// The 12-bit output of a voice's selected waveforms. `acc` is the 24-bit accumulator,
/// `ring_msb` the MSB of the ring source (already zero without ring modulation), `test` the
/// test bit, `pw` the 12-bit pulse width, `noise` the noise waveform.
#[inline]
pub fn waveform(sel: u8, acc: u32, ring_msb: u32, test: bool, pw: u32, noise: u32, model: ChipModel) -> u32 {
    let tri = || {
        let msb = ((acc >> 23) ^ ring_msb) & 1;
        let t = (acc >> 11) & 0xFFF;
        if msb == 1 {
            t ^ 0xFFF
        } else {
            t
        }
    };
    let saw = || acc >> 12;
    let pulse = || if test || (acc >> 12) >= pw { 0xFFF } else { 0 };
    match sel & 0xF {
        0 => 0,
        1 => tri(),
        2 => saw(),
        4 => pulse(),
        8 => noise,
        s => {
            let mut a = 0xFFF;
            if s & 1 != 0 {
                a &= tri();
            }
            if s & 2 != 0 {
                a &= saw();
            }
            if s & 4 != 0 {
                a &= pulse();
            }
            if s & 8 != 0 {
                a &= noise;
            }
            combine(a, model)
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Envelope
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvState {
    Attack,
    DecaySustain,
    Release,
}

/// One voice's ADSR: an 8-bit counter stepped by a 15-bit rate counter.
#[derive(Clone, Copy, Debug)]
pub struct Envelope {
    pub level: u8,
    pub state: EnvState,
    /// Rate counter in chip cycles, 16.16 fixed point.
    rate_counter: u32,
    exp_counter: u8,
    attack: u8,
    decay: u8,
    sustain: u8,
    release: u8,
    gate: bool,
    /// Emulate the delay bug (see [`Sid::set_adsr_bug`]).
    bug: bool,
}

const FX: u32 = 16;
const WRAP15: u32 = 0x8000 << FX;

impl Envelope {
    fn new() -> Self {
        Envelope { level: 0, state: EnvState::Release, rate_counter: 0, exp_counter: 0, attack: 0, decay: 0, sustain: 0, release: 0, gate: false, bug: true }
    }

    fn set_gate(&mut self, gate: bool) {
        if gate && !self.gate {
            // A new note attacks from wherever the level is; the rate counter keeps counting.
            self.state = EnvState::Attack;
        } else if !gate && self.gate {
            self.state = EnvState::Release;
        }
        self.gate = gate;
    }

    #[inline]
    fn rate(&self) -> u8 {
        match self.state {
            EnvState::Attack => self.attack,
            EnvState::DecaySustain => self.decay,
            EnvState::Release => self.release,
        }
    }

    #[inline]
    fn tick(&mut self) {
        match self.state {
            EnvState::Attack => {
                // No exponential divider in attack.
                self.exp_counter = 0;
                self.level = self.level.wrapping_add(1);
                if self.level == 0xFF {
                    self.state = EnvState::DecaySustain;
                }
            }
            EnvState::DecaySustain | EnvState::Release => {
                self.exp_counter += 1;
                if self.exp_counter < exp_period(self.level) {
                    return;
                }
                self.exp_counter = 0;
                let target = if self.state == EnvState::DecaySustain { self.sustain * 0x11 } else { 0 };
                // Decay stops at the sustain level; the counter stays at zero once there.
                if self.level > target {
                    self.level -= 1;
                }
            }
        }
    }

    /// Advance by `cycles` (16.16 chip cycles).
    #[inline]
    fn clock(&mut self, cycles: u32) {
        let period = RATE_PERIOD[self.rate() as usize] << FX;
        let mut c = self.rate_counter + cycles;
        if self.rate_counter >= period {
            if !self.bug {
                // A driver's "hard restart": the new rate starts counting from here.
                c = period + cycles.min(period - 1);
            } else if c < WRAP15 {
                // The period was lowered under the counter: it has to run round the 15-bit
                // counter before it matches again (the ADSR delay bug).
                self.rate_counter = c;
                return;
            } else {
                c -= WRAP15;
            }
        }
        while c >= period {
            c -= period;
            self.tick();
        }
        self.rate_counter = c;
    }
}

// ---------------------------------------------------------------------------------------------
// Voice
// ---------------------------------------------------------------------------------------------

/// The accumulator in 24.16 fixed point.
const ACC_FULL: u64 = 1 << (24 + FX);
const ACC_HALF: u64 = 1 << (23 + FX);
const NOISE_BIT: u64 = 1 << (19 + FX);
const NOISE_PERIOD_SHIFT: u32 = 20 + FX;

#[derive(Clone, Copy, Debug)]
struct Voice {
    freq: u32,
    pw: u32,
    control: u8,
    acc: u64,
    inc: u64,
    /// Accumulator before this step (for edge timing).
    old: u64,
    lfsr: Lfsr,
    noise: u32,
    env: Envelope,
    /// Sub-step time (fraction of a step since the event, 0..1) of this step's MSB rise and
    /// MSB fall (wrap), or negative.
    rose: f32,
    fell: f32,
    /// This step's sync reset (time since it, accumulator just before it), if any.
    synced: f32,
    synced_from: u32,
    /// Latest noise clock this step (time since it, noise waveform before it).
    noised: f32,
    noise_before: u32,
    /// Output (12 bits) after this step, for OSC3.
    out12: u32,
}

impl Voice {
    fn new() -> Self {
        Voice {
            freq: 0,
            pw: 0,
            control: 0,
            acc: 0,
            inc: 0,
            old: 0,
            lfsr: Lfsr(Lfsr::SEED),
            noise: Lfsr(Lfsr::SEED).output(),
            env: Envelope::new(),
            rose: -1.0,
            fell: -1.0,
            synced: -1.0,
            synced_from: 0,
            noised: -1.0,
            noise_before: 0,
            out12: 0,
        }
    }

    #[inline]
    fn test(&self) -> bool {
        self.control & ctrl::TEST != 0
    }
}

// ---------------------------------------------------------------------------------------------
// Filter and model constants
// ---------------------------------------------------------------------------------------------

/// Per-model analog behaviour (fitted constants, see the module docs).
#[derive(Clone)]
struct Analog {
    wave: Dac12,
    /// Whether the waveform DAC is far from linear, and its step at each multiple of 0x80
    /// beyond an even ramp (`jump[c / 0x80]`; index 0 unused).
    kinked: bool,
    jump: [f32; 32],
    env: [f32; 256],
    /// Waveform DAC output that counts as silence (the voice's DC is (wave - zero) * env).
    zero: f32,
    /// DC at the mixer, scaled by the volume register (what makes 6581 digis loud).
    mixer_dc: f32,
    /// Cutoff curve: Hz for each 11-bit register value.
    cutoff: fn(u32) -> f32,
    /// Q at resonance 0 and 15.
    q_min: f32,
    q_max: f32,
    /// Saturation of the filter's integrators (0 = linear) and the bias that makes it
    /// asymmetric (even harmonics).
    drive: f32,
    bias: f32,
    /// Level of the filter path relative to the direct path.
    filter_gain: f32,
}

/// 8580: close to linear, 30 Hz..12 kHz as in its data sheet.
fn cutoff_8580(fc: u32) -> f32 {
    30.0 + fc as f32 * (12_000.0 - 30.0) / 2047.0
}

/// 6581: a curve that sits near 220 Hz for the bottom of the register, then bends upward
/// (roughly quadratic above ~300) toward 18 kHz. Chips vary widely; this is a typical shape, not
/// any one chip.
fn cutoff_6581(fc: u32) -> f32 {
    let x = fc as f32 / 2047.0;
    // Softplus knee at 15 % of the range.
    let u = ((((x - 0.15) * 12.0).exp()).ln_1p() / 12.0 / 0.85).min(1.0);
    220.0 + 17_800.0 * u * u
}

impl Analog {
    fn new(model: ChipModel) -> Self {
        let (ratio, term) = match model {
            ChipModel::Mos6581 => (2.20, false),
            ChipModel::Mos8580 => (2.00, true),
        };
        let wave = Dac12::new(ratio, term);
        let slope = (wave.get(0xFFF) - wave.get(0)) / 4095.0;
        let jump: [f32; 32] = core::array::from_fn(|j| if j == 0 { 0.0 } else { wave.get(j as u32 * 0x80) - wave.get(j as u32 * 0x80 - 1) - slope });
        let kinked = jump.iter().any(|j| j.abs() > 1e-5);
        let ew = ladder(8, ratio, term);
        let env = core::array::from_fn(|i| (0..8).filter(|k| i >> k & 1 == 1).map(|k| ew[k]).sum());
        match model {
            ChipModel::Mos6581 => Analog {
                zero: wave.get(0x380),
                kinked,
                jump,
                wave,
                env,
                mixer_dc: -0.9,
                cutoff: cutoff_6581,
                q_min: 0.707,
                q_max: 4.2,
                drive: 0.55,
                bias: 0.25,
                filter_gain: 1.0,
            },
            ChipModel::Mos8580 => Analog {
                zero: wave.get(0x800),
                kinked,
                jump,
                wave,
                env,
                mixer_dc: -0.06,
                cutoff: cutoff_8580,
                q_min: 0.707,
                q_max: 5.0,
                drive: 0.0,
                bias: 0.0,
                filter_gain: 1.0,
            },
        }
    }
}

/// x / (1 + |x|)-shaped soft saturation, cheap and smooth, slope 1 at 0.
#[inline]
fn sat(x: f32, drive: f32) -> f32 {
    if drive <= 0.0 {
        return x;
    }
    let y = x * drive;
    (y / (1.0 + y.abs() + 0.28 * y * y).sqrt()) / drive
}

// ---------------------------------------------------------------------------------------------
// Decimation
// ---------------------------------------------------------------------------------------------

/// A 2:1 half-band FIR decimator (Kaiser-windowed sinc; every other tap is zero).
#[derive(Clone)]
struct HalfBand {
    /// Taps at odd offsets 1, 3, 5, … from the centre (symmetric).
    taps: Vec<f32>,
    /// History, doubled so the newest `len` samples are always contiguous.
    hist: Vec<f32>,
    pos: usize,
    len: usize,
}

fn bessel_i0(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
    while term > 1e-12 * sum {
        term *= (x / (2.0 * k)) * (x / (2.0 * k));
        sum += term;
        k += 1.0;
    }
    sum
}

impl HalfBand {
    /// `half` nonzero side taps (filter length 4 * half - 1), Kaiser beta `beta`.
    fn new(half: usize, beta: f64) -> Self {
        let m = 2 * half - 1; // largest odd offset
        let taps = (0..half)
            .map(|k| {
                let n = (2 * k + 1) as f64;
                let sinc = (core::f64::consts::PI * n / 2.0).sin() / (core::f64::consts::PI * n);
                let r = n / (m as f64 + 1.0);
                let w = bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / bessel_i0(beta);
                (sinc * w) as f32
            })
            .collect::<Vec<_>>();
        // Exact unity gain at DC: centre 0.5 plus both sides must sum to 1.
        let s: f32 = taps.iter().sum::<f32>() * 2.0;
        let taps = taps.iter().map(|t| t * 0.5 / s).collect();
        let len = 2 * m + 1;
        HalfBand { taps, hist: vec![0.0; 2 * len], pos: 0, len }
    }

    fn clear(&mut self) {
        self.hist.iter_mut().for_each(|x| *x = 0.0);
    }

    #[inline]
    fn push(&mut self, x: f32) {
        self.pos = if self.pos == 0 { self.len - 1 } else { self.pos - 1 };
        self.hist[self.pos] = x;
        self.hist[self.pos + self.len] = x;
    }

    /// Two input samples in, one out.
    #[inline]
    fn run(&mut self, a: f32, b: f32) -> f32 {
        self.push(a);
        self.push(b);
        let h = &self.hist[self.pos..self.pos + self.len];
        let c = self.len / 2;
        let mut y = 0.5 * h[c];
        for (k, t) in self.taps.iter().enumerate() {
            let o = 2 * k + 1;
            y += t * (h[c - o] + h[c + o]);
        }
        y
    }
}

// ---------------------------------------------------------------------------------------------
// The chip
// ---------------------------------------------------------------------------------------------

/// The output's DC-blocking high-pass (the coupling capacitor after the chip).
pub const DC_HZ: f32 = 8.0;

/// Output scale: one voice at full envelope and volume swings about +-0.25.
const OUT_SCALE: f32 = 0.5;

/// A SID chip. Allocates only in [`Sid::new`]; [`Sid::write`] and [`Sid::render`] are
/// real-time safe.
#[derive(Clone)]
pub struct Sid {
    model: ChipModel,
    analog: Analog,
    regs: [u8; 32],
    v: [Voice; 3],
    /// Chip cycles per internal step, 16.16.
    cps: u32,
    cps_f: f64,
    clock: f64,
    sr: f32,
    /// Filter registers and state.
    fc: u32,
    res: u32,
    filt: u8,
    mode_vol: u8,
    f_a1: f32,
    f_a2: f32,
    f_a3: f32,
    f_k: f32,
    lp: f32,
    bp: f32,
    /// polyBLEP: the previous step's filtered and direct inputs, still open for corrections.
    prev: [f32; 2],
    /// C64 output stage: a low-pass at the internal rate and a DC-blocking high-pass at the
    /// host rate.
    out_lp: f32,
    out_lp_k: f32,
    dc_hp: f32,
    dc_k: f32,
    hb: HalfBand,
}

impl Sid {
    pub fn new(model: ChipModel, sample_rate: f32) -> Self {
        Self::with_clock(model, sample_rate, PAL_CLOCK)
    }

    pub fn with_clock(model: ChipModel, sample_rate: f32, clock: f64) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 { sample_rate } else { 48000.0 };
        let fs = sr as f64 * OVERSAMPLE as f64;
        let cps_f = clock / fs;
        let mut sid = Sid {
            model,
            analog: Analog::new(model),
            regs: [0; 32],
            v: [Voice::new(); 3],
            cps: (cps_f * 65536.0).round() as u32,
            cps_f,
            clock,
            sr,
            fc: 0,
            res: 0,
            filt: 0,
            mode_vol: 0,
            f_a1: 0.0,
            f_a2: 0.0,
            f_a3: 0.0,
            f_k: 1.414,
            lp: 0.0,
            bp: 0.0,
            prev: [0.0; 2],
            out_lp: 0.0,
            out_lp_k: 1.0 - (-core::f64::consts::TAU * 16_000.0 / fs).exp() as f32,
            dc_hp: 0.0,
            dc_k: 1.0 - (-core::f32::consts::TAU * DC_HZ / sr).exp(),
            // 2x -> 1x: flat to 0.42 fs, 80+ dB down from 0.58 fs.
            hb: HalfBand::new(18, 8.0),
        };
        sid.update_filter();
        sid.settle_dc();
        sid
    }

    pub fn model(&self) -> ChipModel {
        self.model
    }

    pub fn sample_rate(&self) -> f32 {
        self.sr
    }

    pub fn clock_hz(&self) -> f64 {
        self.clock
    }

    /// Chip cycles per host sample.
    pub fn cycles_per_sample(&self) -> f64 {
        self.cps_f * OVERSAMPLE as f64
    }

    /// Switch chip model (keeps registers and voice state; the analog part changes).
    pub fn set_model(&mut self, model: ChipModel) {
        if model != self.model {
            self.model = model;
            self.analog = Analog::new(model);
            self.update_filter();
        }
    }

    /// Power-on state: all registers zero, envelopes at zero, noise seeded, filters cleared.
    pub fn reset(&mut self) {
        let bug = self.adsr_bug();
        self.regs = [0; 32];
        self.v = [Voice::new(); 3];
        self.set_adsr_bug(bug);
        self.fc = 0;
        self.res = 0;
        self.filt = 0;
        self.mode_vol = 0;
        self.lp = 0.0;
        self.bp = 0.0;
        self.prev = [0.0; 2];
        self.out_lp = 0.0;
        self.hb.clear();
        self.update_filter();
        self.settle_dc();
    }

    /// Jump the output DC blocker to the current resting level, so a fresh chip (or one whose
    /// volume a sound sets before it starts) begins silent instead of with a thump.
    pub fn settle_dc(&mut self) {
        let vol = (self.mode_vol & 0xF) as f32 / 15.0;
        self.dc_hp = self.analog.mixer_dc * vol * OUT_SCALE;
        self.out_lp = self.analog.mixer_dc * vol;
        let rest = self.out_lp * OUT_SCALE;
        self.hb.hist.iter_mut().for_each(|x| *x = rest);
    }

    /// Last value written to register `r` (the chip's write-only registers read back from here).
    pub fn reg(&self, r: u8) -> u8 {
        self.regs[(r & 0x1F) as usize]
    }

    /// Read a register as the chip does: OSC3 and ENV3 are live, the rest return what was
    /// written (a real chip returns bus noise for those).
    pub fn read(&self, r: u8) -> u8 {
        match r & 0x1F {
            reg::OSC3 => (self.v[2].out12 >> 4) as u8,
            reg::ENV3 => self.v[2].env.level,
            r => self.regs[r as usize],
        }
    }

    /// Whether a rate change can stall the envelope for up to ~33 ms (the real chip's ADSR
    /// delay bug: the 15-bit rate counter must wrap when the new period is below its count).
    /// On by default, as on the chip; off behaves as if the sound driver did a hard restart,
    /// so even very short gates always sound.
    pub fn set_adsr_bug(&mut self, on: bool) {
        for v in self.v.iter_mut() {
            v.env.bug = on;
        }
    }

    pub fn adsr_bug(&self) -> bool {
        self.v[0].env.bug
    }

    /// Envelope counter (0..255) of voice `n` (0..2).
    pub fn envelope(&self, n: usize) -> u8 {
        self.v[n.min(2)].env.level
    }

    pub fn envelope_state(&self, n: usize) -> EnvState {
        self.v[n.min(2)].env.state
    }

    /// Accumulator (24 bits) of voice `n`.
    pub fn accumulator(&self, n: usize) -> u32 {
        (self.v[n.min(2)].acc >> FX) as u32
    }

    /// Noise shift register of voice `n`.
    pub fn noise_register(&self, n: usize) -> u32 {
        self.v[n.min(2)].lfsr.0
    }

    pub fn write(&mut self, r: u8, value: u8) {
        let r = r & 0x1F;
        if r > 0x18 {
            return;
        }
        self.regs[r as usize] = value;
        if r < 0x15 {
            let n = (r / 7) as usize;
            let voice = &mut self.v[n];
            match r % 7 {
                reg::FREQ_LO | reg::FREQ_HI => {
                    let base = 7 * n;
                    voice.freq = self.regs[base] as u32 | (self.regs[base + 1] as u32) << 8;
                    voice.inc = voice.freq as u64 * self.cps as u64;
                }
                reg::PW_LO | reg::PW_HI => {
                    let base = 7 * n;
                    voice.pw = self.regs[base + 2] as u32 | ((self.regs[base + 3] & 0xF) as u32) << 8;
                }
                reg::CONTROL => {
                    let was_test = voice.test();
                    voice.control = value;
                    if value & ctrl::TEST != 0 {
                        voice.acc = 0;
                        voice.lfsr = Lfsr(Lfsr::SEED);
                        voice.noise = voice.lfsr.output();
                    } else if was_test {
                        // Leaving test mode clocks the shift register once.
                        voice.lfsr.clock();
                        voice.noise = voice.lfsr.output();
                    }
                    voice.env.set_gate(value & ctrl::GATE != 0);
                }
                reg::AD => {
                    voice.env.attack = value >> 4;
                    voice.env.decay = value & 0xF;
                }
                _ => {
                    voice.env.sustain = value >> 4;
                    voice.env.release = value & 0xF;
                }
            }
            return;
        }
        match r {
            reg::FC_LO | reg::FC_HI => self.fc = (self.regs[0x15] & 7) as u32 | (self.regs[0x16] as u32) << 3,
            reg::RES_FILT => {
                self.res = (value >> 4) as u32;
                self.filt = value & 0xF;
            }
            _ => self.mode_vol = value,
        }
        self.update_filter();
    }

    /// Set a voice's frequency in Hz (writes the 16-bit register, rounded; 0..~3.9 kHz PAL).
    pub fn set_freq_hz(&mut self, n: usize, hz: f32) {
        let f = Self::hz_to_reg(hz, self.clock);
        let base = 7 * n.min(2) as u8;
        self.write(base, (f & 0xFF) as u8);
        self.write(base + 1, (f >> 8) as u8);
    }

    /// The frequency register value for `hz` at chip clock `clock` (Hz = reg * clock / 2^24).
    pub fn hz_to_reg(hz: f32, clock: f64) -> u16 {
        ((hz.max(0.0) as f64) * 16_777_216.0 / clock).round().min(65535.0) as u16
    }

    pub fn reg_to_hz(f: u16, clock: f64) -> f32 {
        (f as f64 * clock / 16_777_216.0) as f32
    }

    /// Cutoff in Hz for the current model and 11-bit register value.
    pub fn cutoff_hz(&self, fc: u32) -> f32 {
        (self.analog.cutoff)(fc.min(2047))
    }

    fn update_filter(&mut self) {
        let fs = self.sr * OVERSAMPLE as f32;
        let hz = self.cutoff_hz(self.fc).min(fs * 0.45);
        let g = (core::f32::consts::PI * hz / fs).tan();
        let a = &self.analog;
        // Resonance rises evenly in dB over the 16 register steps.
        let q = a.q_min * (a.q_max / a.q_min).powf(self.res as f32 / 15.0);
        let k = 1.0 / q;
        self.f_k = k;
        self.f_a1 = 1.0 / (1.0 + g * (g + k));
        self.f_a2 = g * self.f_a1;
        self.f_a3 = g * self.f_a2;
    }

    /// One internal step: (filter input, direct input), both one step late (polyBLEP).
    #[inline]
    fn step(&mut self) -> [f32; 2] {
        let model = self.model;
        // 1. Oscillators.
        for v in self.v.iter_mut() {
            v.rose = -1.0;
            v.fell = -1.0;
            v.synced = -1.0;
            v.noised = -1.0;
            v.env.clock(self.cps);
            if v.test() {
                v.old = 0;
                continue;
            }
            let old = v.acc;
            let mut new = old + v.inc;
            let inv = if v.inc > 0 { 1.0 / v.inc as f32 } else { 0.0 };
            if old < ACC_HALF && new >= ACC_HALF {
                v.rose = (new - ACC_HALF) as f32 * inv;
            }
            // Noise clocks on each rise of accumulator bit 19.
            let k = |x: u64| (x + (1u64 << NOISE_PERIOD_SHIFT) - NOISE_BIT) >> NOISE_PERIOD_SHIFT;
            let (k0, k1) = (k(old), k(new));
            if k1 > k0 {
                v.noise_before = v.noise;
                for _ in k0..k1 {
                    v.lfsr.clock();
                }
                v.noise = v.lfsr.output();
                let edge = (k1 << NOISE_PERIOD_SHIFT) + NOISE_BIT - (1u64 << NOISE_PERIOD_SHIFT);
                v.noised = (new - edge) as f32 * inv;
            }
            if new >= ACC_FULL {
                new -= ACC_FULL;
                v.fell = new as f32 * inv;
            }
            v.old = old;
            v.acc = new;
        }
        // 2. Hard sync: voice n restarts when its source's MSB rises (3->1, 1->2, 2->3).
        for n in 0..3 {
            let s = (n + 2) % 3;
            let d = self.v[s].rose;
            let v = &mut self.v[n];
            if d < 0.0 || v.control & ctrl::SYNC == 0 || v.test() {
                continue;
            }
            let at = ((v.old as f64 + v.inc as f64 * (1.0 - d as f64)) as u64) % ACC_FULL;
            v.synced = d;
            v.synced_from = (at >> FX) as u32;
            v.acc = (v.inc as f64 * d as f64) as u64;
            // Own edges after the reset never happened.
            if v.rose >= 0.0 && v.rose < d {
                v.rose = -1.0;
            }
            if v.fell >= 0.0 && v.fell < d {
                v.fell = -1.0;
            }
        }
        // 3. Outputs, with band-limited steps.
        let a = &self.analog;
        let mut now = [0.0f32; 2];
        let mut prev = self.prev;
        let msbs = [(self.v[0].acc >> (23 + FX)) as u32 & 1, (self.v[1].acc >> (23 + FX)) as u32 & 1, (self.v[2].acc >> (23 + FX)) as u32 & 1];
        let off3 = self.mode_vol & mode::OFF3 != 0;
        for n in 0..3 {
            let s = (n + 2) % 3;
            let src = &self.v[s];
            let (src_rose, src_fell) = (src.rose, src.fell);
            let v = &mut self.v[n];
            let sel = v.control >> 4;
            let ring = v.control & ctrl::RING != 0 && sel & 1 != 0;
            let rmsb = if ring { msbs[s] } else { 0 };
            let test = v.test();
            let acc = (v.acc >> FX) as u32;
            let w = waveform(sel, acc, rmsb, test, v.pw, v.noise, model);
            if sel & 8 != 0 && sel != 8 {
                v.lfsr.write_back(w);
                v.noise = v.lfsr.output();
            }
            v.out12 = w;
            let bus = if self.filt >> n & 1 == 1 {
                0
            } else if n == 2 && off3 {
                continue;
            } else {
                1
            };
            let env = a.env[v.env.level as usize];
            if env == 0.0 {
                continue;
            }
            // A plain saw or triangle reads the DAC between its two nearest codes, by the
            // accumulator bits below the 12 it shows: the same curve, without the staircase
            // (whose steps would otherwise alias into the audio band at our sample rate).
            let level = match sel {
                2 => {
                    let frac = (v.acc & ((1 << (12 + FX)) - 1)) as f32 * (1.0 / (1u64 << (12 + FX)) as f32);
                    let lo = a.wave.get(w);
                    lo + frac * (a.wave.get((w + 1).min(0xFFF)) - lo)
                }
                1 if !ring => {
                    let frac = (v.acc & ((1 << (11 + FX)) - 1)) as f32 * (1.0 / (1u64 << (11 + FX)) as f32);
                    let lo = a.wave.get(w);
                    let next = if acc >> 23 == 1 { w.saturating_sub(1) } else { (w + 1).min(0xFFF) };
                    lo + frac * (a.wave.get(next) - lo)
                }
                _ => a.wave.get(w),
            };
            now[bus] += (level - a.zero) * env;
            if sel == 0 {
                continue;
            }
            // The 6581's ladder DAC jumps at its major carries (0x80, 0x100, … 0x800): real
            // steps in the ramp, band-limited like the edges below.
            if a.kinked && v.synced < 0.0 && (sel == 2 || (sel == 1 && !ring)) {
                let shift = if sel == 2 { 12 + 7 + FX } else { 11 + 7 + FX };
                let (o, nw) = (v.old, v.old + v.inc);
                let inv = 1.0 / v.inc.max(1) as f32;
                for k in (o >> shift) + 1..=(nw >> shift) {
                    let d = (nw - (k << shift)) as f32 * inv;
                    let h = if sel == 2 {
                        a.jump[(k & 31) as usize]
                    } else {
                        let u = (k & 31) as usize;
                        if k & 32 == 0 {
                            a.jump[u]
                        } else if u > 0 {
                            -a.jump[32 - u]
                        } else {
                            0.0
                        }
                    } * env;
                    prev[bus] += h * 0.5 * d * d;
                    now[bus] -= h * 0.5 * (1.0 - d) * (1.0 - d);
                }
            }
            // polyBLEP: a step of height h, d of a step ago.
            let mut blep = |d: f32, before: u32, after: u32| {
                let h = (a.wave.get(after) - a.wave.get(before)) * env;
                prev[bus] += h * 0.5 * d * d;
                now[bus] -= h * 0.5 * (1.0 - d) * (1.0 - d);
            };
            let wave_at = |acc: u32, rmsb: u32, noise: u32| waveform(sel, acc, rmsb, test, v.pw, noise, model);
            if v.fell >= 0.0 && sel & 6 != 0 {
                blep(v.fell, wave_at(0xFF_FFFF, rmsb, v.noise), wave_at(0, rmsb, v.noise));
            }
            if sel & 4 != 0 && v.pw > 0 && v.pw <= 0xFFF && v.synced < 0.0 {
                let t = (v.pw as u64) << (12 + FX);
                let (old, new) = (v.old, v.old + v.inc);
                let crossed = (old < t && new >= t) || (new >= ACC_FULL && new - ACC_FULL >= t);
                if crossed {
                    let tt = if old < t { t } else { t + ACC_FULL };
                    let d = (new - tt) as f32 / v.inc.max(1) as f32;
                    let pt = (t >> FX) as u32;
                    blep(d.clamp(0.0, 1.0), wave_at(pt - 1, rmsb, v.noise), wave_at(pt, rmsb, v.noise));
                }
            }
            if v.synced >= 0.0 {
                blep(v.synced, wave_at(v.synced_from, rmsb, v.noise), wave_at(0, rmsb, v.noise));
            }
            if ring {
                for d in [src_rose, src_fell] {
                    if d >= 0.0 {
                        let other = rmsb ^ 1;
                        blep(d, wave_at(acc, other, v.noise), w);
                    }
                }
            }
            if v.noised >= 0.0 && sel & 8 != 0 {
                blep(v.noised, wave_at(acc, rmsb, v.noise_before), w);
            }
        }
        self.prev = now;
        prev
    }

    /// Render `out.len()` host-rate samples with the current registers.
    pub fn render(&mut self, out: &mut [f32]) {
        let a_drive = self.analog.drive;
        let a_bias = self.analog.bias;
        let fgain = self.analog.filter_gain;
        let dc = self.analog.mixer_dc;
        let lp_k = self.out_lp_k;
        // Saturation offset and slope at the bias point, to keep small signals linear.
        let s0 = sat(a_bias, a_drive);
        let ds = if a_drive > 0.0 { 2e-3 / (sat(a_bias + 1e-3, a_drive) - sat(a_bias - 1e-3, a_drive)) } else { 1.0 };
        for o in out.iter_mut() {
            let vol = (self.mode_vol & 0xF) as f32 / 15.0;
            let (lp_on, bp_on, hp_on) = (self.mode_vol & mode::LP != 0, self.mode_vol & mode::BP != 0, self.mode_vol & mode::HP != 0);
            let mut x = [0.0f32; OVERSAMPLE];
            for xi in x.iter_mut() {
                let [fin, direct] = self.step();
                // The 6581 overdrives the filter's input stage (asymmetric, so even harmonics too).
                let fin = if a_drive > 0.0 { (sat(fin + a_bias, a_drive) - s0) * ds } else { fin };
                // State-variable filter (two integrators in a loop, as on the chip), in the
                // trapezoidal "topology-preserving" form, which stays stable at any cutoff.
                let (a1, a2, a3, k) = (self.f_a1, self.f_a2, self.f_a3, self.f_k);
                let v3 = fin - self.lp;
                let v1 = a1 * self.bp + a2 * v3;
                let v2 = self.lp + a2 * self.bp + a3 * v3;
                self.bp = 2.0 * v1 - self.bp;
                self.lp = 2.0 * v2 - self.lp;
                let (lp, bp) = (v2, v1);
                let hp = fin - k * bp - lp;
                let mut f = 0.0;
                if lp_on {
                    f += lp;
                }
                if bp_on {
                    f += bp;
                }
                if hp_on {
                    f += hp;
                }
                // ... and its output buffer compresses resonant peaks.
                if a_drive > 0.0 {
                    f = (sat(f + a_bias, a_drive) - s0) * ds;
                }
                let mix = (f * fgain + direct + dc) * vol;
                self.out_lp += (mix - self.out_lp) * lp_k;
                *xi = self.out_lp * OUT_SCALE;
            }
            let y = self.hb.run(x[0], x[1]);
            self.dc_hp += (y - self.dc_hp) * self.dc_k;
            *o = y - self.dc_hp;
        }
        if self.lp.abs() < 1e-20 {
            self.lp = 0.0;
        }
        if self.bp.abs() < 1e-20 {
            self.bp = 0.0;
        }
    }
}
