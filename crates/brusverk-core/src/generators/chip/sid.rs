//! `sid`: the SID chip, register by register, for a game to play directly.
//!
//! Every register of the chip is a parameter in the chip's own terms (frequencies in Hz, the
//! 12-bit pulse width as 0..1, waveform bits, the 4-bit envelope rates, the 11-bit cutoff, the
//! 4-bit resonance and volume), so a game ports C64 sound code by setting parameters where the
//! C64 wrote registers, and they act at once (no smoothing; per playback via `set_param`). The
//! three gates are inputs, because they are game state: key down (>= 0.5) attacks, key up
//! releases, exactly when the input crosses (to the block, 0.7 ms at 48 kHz).
//!
//! The names are stable API: `v1/…`, `v2/…`, `v3/…` per voice, `filter/…`, `chip/model`,
//! `master/volume` (the chip's 4-bit volume) and `master/gain` (Brusverk's output trim).

use crate::model::{Generator, InputSpec};
use crate::params::{exp, int, lin, ParamKind, GAIN};
use crate::sid::{ChipModel, Sid};

/// The waveform nibble of the control register: index = bits (1 triangle, 2 saw, 4 pulse,
/// 8 noise). Mixed ones are the chip's combined waveforms (quieter, odd timbres); noise mixed
/// with anything locks the noise generator up until the voice's test bit is set.
pub const WAVE_NAMES: [&str; 16] = [
    "Off",
    "Triangle",
    "Saw",
    "Triangle+Saw",
    "Pulse",
    "Triangle+Pulse",
    "Saw+Pulse",
    "Triangle+Saw+Pulse",
    "Noise",
    "Noise+Triangle",
    "Noise+Saw",
    "Noise+Triangle+Saw",
    "Noise+Pulse",
    "Noise+Triangle+Pulse",
    "Noise+Saw+Pulse",
    "Noise+Triangle+Saw+Pulse",
];

/// Filter mode bits (1 low-pass, 2 band-pass, 4 high-pass), as on the chip.
pub const MODE_NAMES: [&str; 8] = ["Off", "Low-pass", "Band-pass", "Low+Band", "High-pass", "Notch (Low+High)", "Band+High", "All"];

model_params! {
    /// The chip's registers in its own units. Envelope rates are the 4-bit register values
    /// (attack 0 = 2 ms .. 15 = 8 s; decay and release 0 = 6 ms .. 15 = 24 s); sustain is the
    /// 4-bit level.
    SidParams / SidParamId {
        v1_freq: "v1/freq" = 220.0, exp(0.1, 3848.0);
        v1_pw: "v1/pulse_width" = 0.5, lin(0.0, 1.0);
        v1_wave: "v1/wave" = 4.0, ParamKind::Enum(&WAVE_NAMES);
        v1_attack: "v1/attack" = 1.0, int(0, 15);
        v1_decay: "v1/decay" = 8.0, int(0, 15);
        v1_sustain: "v1/sustain" = 10.0, int(0, 15);
        v1_release: "v1/release" = 9.0, int(0, 15);
        v1_ring: "v1/ring" = 0.0, int(0, 1);
        v1_sync: "v1/sync" = 0.0, int(0, 1);
        v1_test: "v1/test" = 0.0, int(0, 1);
        v2_freq: "v2/freq" = 277.18, exp(0.1, 3848.0);
        v2_pw: "v2/pulse_width" = 0.5, lin(0.0, 1.0);
        v2_wave: "v2/wave" = 2.0, ParamKind::Enum(&WAVE_NAMES);
        v2_attack: "v2/attack" = 1.0, int(0, 15);
        v2_decay: "v2/decay" = 8.0, int(0, 15);
        v2_sustain: "v2/sustain" = 10.0, int(0, 15);
        v2_release: "v2/release" = 9.0, int(0, 15);
        v2_ring: "v2/ring" = 0.0, int(0, 1);
        v2_sync: "v2/sync" = 0.0, int(0, 1);
        v2_test: "v2/test" = 0.0, int(0, 1);
        v3_freq: "v3/freq" = 329.63, exp(0.1, 3848.0);
        v3_pw: "v3/pulse_width" = 0.5, lin(0.0, 1.0);
        v3_wave: "v3/wave" = 1.0, ParamKind::Enum(&WAVE_NAMES);
        v3_attack: "v3/attack" = 1.0, int(0, 15);
        v3_decay: "v3/decay" = 8.0, int(0, 15);
        v3_sustain: "v3/sustain" = 10.0, int(0, 15);
        v3_release: "v3/release" = 9.0, int(0, 15);
        v3_ring: "v3/ring" = 0.0, int(0, 1);
        v3_sync: "v3/sync" = 0.0, int(0, 1);
        v3_test: "v3/test" = 0.0, int(0, 1);
        v3_off: "v3/off" = 0.0, int(0, 1);
        cutoff: "filter/cutoff" = 1024.0, int(0, 2047);
        resonance: "filter/resonance" = 4.0, int(0, 15);
        mode: "filter/mode" = 1.0, ParamKind::Enum(&MODE_NAMES);
        f_v1: "filter/v1" = 1.0, int(0, 1);
        f_v2: "filter/v2" = 1.0, int(0, 1);
        f_v3: "filter/v3" = 0.0, int(0, 1);
        model: "chip/model" = 0.0, ParamKind::Enum(&ChipModel::NAMES);
        adsr_bug: "chip/adsr_bug" = 0.0, ParamKind::Enum(&super::sfx::OFF_ON);
        volume: "master/volume" = 15.0, int(0, 15);
        gain: "master/gain" = 1.0, GAIN;
    }
}

fn bit(x: f32) -> u8 {
    (x >= 0.5) as u8
}

fn nib(x: f32) -> u8 {
    x.round().clamp(0.0, 15.0) as u8
}

/// The register image for params `p` and gates `g`.
fn registers(p: &SidParams, g: &[f32], clock: f64) -> [u8; 25] {
    let mut r = [0u8; 25];
    let voices = [
        (p.v1_freq, p.v1_pw, p.v1_wave, p.v1_attack, p.v1_decay, p.v1_sustain, p.v1_release, p.v1_ring, p.v1_sync, p.v1_test),
        (p.v2_freq, p.v2_pw, p.v2_wave, p.v2_attack, p.v2_decay, p.v2_sustain, p.v2_release, p.v2_ring, p.v2_sync, p.v2_test),
        (p.v3_freq, p.v3_pw, p.v3_wave, p.v3_attack, p.v3_decay, p.v3_sustain, p.v3_release, p.v3_ring, p.v3_sync, p.v3_test),
    ];
    for (n, &(freq, pw, wave, a, d, s, rel, ring, sync, test)) in voices.iter().enumerate() {
        let b = 7 * n;
        let f = Sid::hz_to_reg(freq, clock);
        let pw = (pw.clamp(0.0, 1.0) * 4095.0).round() as u16;
        r[b] = (f & 0xFF) as u8;
        r[b + 1] = (f >> 8) as u8;
        r[b + 2] = (pw & 0xFF) as u8;
        r[b + 3] = (pw >> 8) as u8;
        let gate = bit(g.get(n).copied().unwrap_or(0.0));
        r[b + 4] = nib(wave) << 4 | bit(test) << 3 | bit(ring) << 2 | bit(sync) << 1 | gate;
        r[b + 5] = nib(a) << 4 | nib(d);
        r[b + 6] = nib(s) << 4 | nib(rel);
    }
    let fc = p.cutoff.round().clamp(0.0, 2047.0) as u16;
    r[0x15] = (fc & 7) as u8;
    r[0x16] = (fc >> 3) as u8;
    r[0x17] = nib(p.resonance) << 4 | bit(p.f_v3) << 2 | bit(p.f_v2) << 1 | bit(p.f_v1);
    r[0x18] = bit(p.v3_off) << 7 | (p.mode.round().clamp(0.0, 7.0) as u8) << 4 | nib(p.volume);
    r
}

/// Puts one voice near -23 LUFS and a full three-voice chord near -15, beside the library.
const OUTPUT_TRIM: f32 = 0.6;

pub struct SidChip {
    sid: Sid,
    /// What the chip was last given (None = not yet).
    written: Option<[u8; 25]>,
}

const GATE_DOC: &str = "Key down (>= 0.5) gates the voice: attack, decay to sustain; key up releases";
const GATES: &[InputSpec] = &[
    InputSpec { name: "v1/gate", default: 1.0, doc: GATE_DOC },
    InputSpec { name: "v2/gate", default: 1.0, doc: GATE_DOC },
    InputSpec { name: "v3/gate", default: 1.0, doc: GATE_DOC },
];

impl Generator for SidChip {
    type P = SidParams;
    const NAME: &'static str = "sid";
    const CATEGORY: &'static str = "chip";
    const DOC: &'static str = "An emulated C64 SID chip (6581 or 8580) played register by register: three voices (triangle, saw, \
        pulse, noise and their combinations, ring modulation, hard sync, ADSR), the multimode resonant filter and the 4-bit volume. \
        Params are the chip's registers in its own units and act at once; the gates are inputs.";
    const INPUTS: &'static [InputSpec] = GATES;
    const INPUT_SMOOTH_SECS: f32 = 0.0;

    fn presets() -> Vec<(&'static str, SidParams)> {
        let d = SidParams::default();
        let silent3 = SidParams { v3_wave: 0.0, ..d };
        vec![
            (
                "Pulse pad",
                SidParams {
                    v1_freq: 220.0,
                    v1_pw: 0.25,
                    v2_freq: 261.63,
                    v2_wave: 4.0,
                    v2_pw: 0.4,
                    v3_freq: 329.63,
                    v3_wave: 4.0,
                    v3_pw: 0.6,
                    v1_attack: 8.0,
                    v2_attack: 8.0,
                    v3_attack: 8.0,
                    v1_sustain: 12.0,
                    v2_sustain: 12.0,
                    v3_sustain: 12.0,
                    v1_release: 10.0,
                    v2_release: 10.0,
                    v3_release: 10.0,
                    cutoff: 900.0,
                    resonance: 6.0,
                    f_v3: 1.0,
                    ..d
                },
            ),
            (
                "Sync lead",
                SidParams {
                    v1_freq: 220.0,
                    v1_wave: 0.0,
                    v2_freq: 594.0,
                    v2_wave: 2.0,
                    v2_sync: 1.0,
                    v2_attack: 0.0,
                    v2_decay: 9.0,
                    v2_sustain: 11.0,
                    v2_release: 8.0,
                    mode: 0.0,
                    f_v1: 0.0,
                    f_v2: 0.0,
                    ..silent3
                },
            ),
            (
                "Ring bell",
                SidParams {
                    v1_freq: 880.0,
                    v1_wave: 1.0,
                    v1_ring: 1.0,
                    v1_attack: 0.0,
                    v1_decay: 10.0,
                    v1_sustain: 4.0,
                    v1_release: 10.0,
                    v2_freq: 440.0,
                    v2_wave: 1.0,
                    v2_attack: 0.0,
                    v2_decay: 9.0,
                    v2_sustain: 3.0,
                    v2_release: 9.0,
                    v3_freq: 1241.0,
                    v3_wave: 1.0,
                    v3_off: 1.0,
                    mode: 0.0,
                    f_v1: 0.0,
                    f_v2: 0.0,
                    ..d
                },
            ),
            (
                "Filter bass",
                SidParams {
                    v1_freq: 55.0,
                    v1_wave: 2.0,
                    v1_attack: 0.0,
                    v1_decay: 6.0,
                    v1_sustain: 12.0,
                    v1_release: 6.0,
                    v2_freq: 55.3,
                    v2_wave: 4.0,
                    v2_pw: 0.3,
                    v2_attack: 0.0,
                    v2_decay: 6.0,
                    v2_sustain: 10.0,
                    v2_release: 6.0,
                    cutoff: 450.0,
                    resonance: 12.0,
                    ..silent3
                },
            ),
            (
                "Noise drum",
                SidParams {
                    v1_freq: 1500.0,
                    v1_wave: 8.0,
                    v1_attack: 0.0,
                    v1_decay: 7.0,
                    v1_sustain: 4.0,
                    v1_release: 7.0,
                    v2_freq: 110.0,
                    v2_wave: 1.0,
                    v2_attack: 0.0,
                    v2_decay: 6.0,
                    v2_sustain: 3.0,
                    v2_release: 6.0,
                    cutoff: 1400.0,
                    resonance: 2.0,
                    f_v2: 0.0,
                    ..silent3
                },
            ),
        ]
    }

    fn new(sr: f32) -> Self {
        let mut sid = Sid::new(ChipModel::Mos6581, sr);
        sid.reset();
        SidChip { sid, written: None }
    }

    fn snap(&mut self, x: &[f32], p: &SidParams) {
        self.sync(x, p);
    }

    fn block(&mut self, x: &[f32], p: &SidParams, out: &mut [f32]) {
        self.sync(x, p);
        self.sid.render(out);
        let g = p.gain * OUTPUT_TRIM;
        for s in out.iter_mut() {
            *s *= g;
        }
    }
}

impl SidChip {
    /// Write whatever changed since the last block.
    fn sync(&mut self, x: &[f32], p: &SidParams) {
        let model = ChipModel::from_index(p.model.round().max(0.0) as usize);
        self.sid.set_model(model);
        self.sid.set_adsr_bug(p.adsr_bug >= 0.5);
        let r = registers(p, x, self.sid.clock_hz());
        let first = self.written.is_none();
        let old = self.written.unwrap_or([0; 25]);
        for (i, (&new, &was)) in r.iter().zip(old.iter()).enumerate() {
            if first || new != was {
                self.sid.write(i as u8, new);
            }
        }
        if first {
            self.sid.settle_dc();
        }
        self.written = Some(r);
    }

    /// The chip, for reading OSC3 / ENV3 or the envelopes.
    pub fn chip(&self) -> &Sid {
        &self.sid
    }
}
