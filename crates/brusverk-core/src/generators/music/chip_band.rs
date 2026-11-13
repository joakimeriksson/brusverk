//! The chiptune band: the SID chip ([`crate::sid`]) driven the way a C64 music player drives
//! it, from a 50 Hz frame interrupt.
//!
//! * Voice 1, the **bass**: a pulse with a plucky envelope, its width breathing slowly.
//! * Voice 2, the **lead**: a pulse whose width sweeps (pulse-width modulation), with a delayed
//!   vibrato and a quick slide between legato notes.
//! * Voice 3, the **chords and drums**: a chord is an arpeggio cycling through its notes every
//!   frame (the C64's way to play a chord on one voice); a drum hit takes the voice for a few
//!   frames from a waveform table (noise for the crack, a falling pulse for the body), then
//!   hands it back to the arpeggio.
//!
//! Notes retrigger with a "hard restart": the gate drops a millisecond before the new note, so
//! every attack is the chip's own.

use super::adaptive::Role;
use super::band::{Ins, Play};
use crate::sid::{ctrl, reg, ChipModel, Sid};

const FRAME_HZ: f32 = 50.0;

/// Drum tables: (waveform bits, frequency Hz) per frame.
const KICK: &[(u8, f32)] = &[
    (ctrl::NOISE, 1800.0),
    (ctrl::PULSE, 180.0),
    (ctrl::PULSE, 120.0),
    (ctrl::PULSE, 85.0),
    (ctrl::PULSE, 62.0),
    (ctrl::TRI, 50.0),
];
const SNARE: &[(u8, f32)] = &[
    (ctrl::PULSE, 260.0),
    (ctrl::NOISE, 3800.0),
    (ctrl::NOISE, 3200.0),
    (ctrl::NOISE, 2800.0),
    (ctrl::NOISE, 2500.0),
    (ctrl::NOISE, 2300.0),
];
const HAT: &[(u8, f32)] = &[(ctrl::NOISE, 9000.0), (ctrl::NOISE, 9500.0)];

#[derive(Clone, Copy, Debug, Default)]
struct VoiceState {
    hz: f32,
    target_hz: f32,
    /// Samples the gate stays on (0 = off).
    hold: u32,
    gate: bool,
    /// Samples until a pending gate-on (hard restart).
    restart: u32,
    wave: u8,
    frames: u32,
    pw: f32,
}

pub struct ChipBand {
    sid: Sid,
    sr: f32,
    v: [VoiceState; 3],
    /// Samples to the next frame tick.
    to_frame: f32,
    frame_len: f32,
    arp: [u8; 4],
    arp_n: usize,
    arp_i: usize,
    arp_hold: u32,
    arp_since: u32,
    drum: Option<(&'static [(u8, f32)], usize)>,
    frame: u32,
    level: f32,
}

fn hz(midi: f32) -> f32 {
    440.0 * ((midi - 69.0) / 12.0).exp2()
}

impl ChipBand {
    pub fn new(sr: f32) -> Self {
        let mut sid = Sid::new(ChipModel::Mos8580, sr);
        // Volume 15, no filter routing.
        sid.write(reg::MODE_VOL, 0x0F);
        // Bass: A0 D9 S4 R9; lead: A0 D8 S10 R9; voice 3: A0 D6 S9 R7.
        let ad_sr = [(0x09, 0x49), (0x08, 0xA9), (0x06, 0x97)];
        for (n, (ad, sr_)) in ad_sr.iter().enumerate() {
            let b = 7 * n as u8;
            sid.write(b + reg::AD, *ad);
            sid.write(b + reg::SR, *sr_);
            sid.write(b + reg::PW_LO, 0x00);
            sid.write(b + reg::PW_HI, 0x08);
        }
        let mut v = [VoiceState::default(); 3];
        v[0].wave = ctrl::PULSE;
        v[1].wave = ctrl::PULSE;
        v[2].wave = ctrl::PULSE;
        v[0].pw = 0.3;
        v[1].pw = 0.25;
        v[2].pw = 0.5;
        ChipBand {
            sid,
            sr,
            v,
            to_frame: 0.0,
            frame_len: sr / FRAME_HZ,
            arp: [0; 4],
            arp_n: 0,
            arp_i: 0,
            arp_hold: 0,
            arp_since: u32::MAX,
            drum: None,
            frame: 0,
            level: 1.0,
        }
    }

    fn ctrl(&mut self, n: usize) {
        let s = self.v[n];
        let gate = if s.gate && s.restart == 0 {
            ctrl::GATE
        } else {
            0
        };
        self.sid.write(7 * n as u8 + reg::CONTROL, s.wave | gate);
    }

    fn set_pw(&mut self, n: usize, pw: f32) {
        let v = (pw.clamp(0.05, 0.95) * 4095.0) as u16;
        let b = 7 * n as u8;
        self.sid.write(b + reg::PW_LO, (v & 0xFF) as u8);
        self.sid.write(b + reg::PW_HI, (v >> 8) as u8);
    }

    /// Start a note on voice `n` (hard restart unless `legato`).
    fn note(&mut self, n: usize, f: f32, hold: u32, legato: bool) {
        let s = &mut self.v[n];
        s.target_hz = f;
        s.hold = hold.max(1);
        if legato && s.gate {
            return;
        }
        s.hz = f;
        s.gate = true;
        s.frames = 0;
        s.restart = (0.0015 * self.sr) as u32;
        self.sid.set_freq_hz(n, f);
        self.ctrl(n);
    }

    pub fn play(&mut self, p: &Play, role: Role, step_len: f32) {
        let f = hz(p.midi as f32);
        self.level = 1.0;
        match p.ins {
            Ins::ChipLead => {
                // Legato when the notes touch (a slide), else a new attack.
                let legato = self.v[1].gate && self.v[1].hold < (0.3 * step_len) as u32;
                self.note(1, f, p.hold, legato && role == Role::Lead);
            }
            Ins::ChipBass => self.note(0, f, p.hold, false),
            Ins::ChipArp => {
                if self.arp_since < (0.004 * self.sr) as u32 && self.arp_n < 4 {
                    if !self.arp[..self.arp_n].contains(&p.midi) {
                        self.arp[self.arp_n] = p.midi;
                        self.arp_n += 1;
                    }
                } else {
                    self.arp[0] = p.midi;
                    self.arp_n = 1;
                    self.arp_i = 0;
                }
                self.arp_since = 0;
                self.arp_hold = p.hold.max((step_len * 1.5) as u32);
                if self.drum.is_none() {
                    self.v[2].wave = ctrl::PULSE;
                    let pw = self.v[2].pw;
                    self.set_pw(2, pw);
                    self.note(2, hz(self.arp[0] as f32), self.arp_hold, self.v[2].gate);
                }
            }
            Ins::ChipKick | Ins::ChipSnare | Ins::ChipHat => {
                let table = match p.ins {
                    Ins::ChipKick => KICK,
                    Ins::ChipSnare => SNARE,
                    _ => HAT,
                };
                self.drum = Some((table, 0));
                let (ad, sr_) = match p.ins {
                    Ins::ChipKick => (0x08, 0x00),
                    Ins::ChipSnare => (0x08, 0x00),
                    _ => (0x03, 0x00),
                };
                self.sid.write(14 + reg::AD, ad);
                self.sid.write(14 + reg::SR, sr_);
                self.v[2].wave = table[0].0;
                self.set_pw(2, 0.5);
                self.note(
                    2,
                    table[0].1,
                    (table.len() as f32 * self.frame_len) as u32,
                    false,
                );
            }
            _ => {}
        }
    }

    /// The 50 Hz player tick.
    fn frame_tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        // Lead: pulse-width sweep and delayed vibrato; slides glide in 3 frames.
        {
            let s = &mut self.v[1];
            s.frames += 1;
            s.hz += (s.target_hz - s.hz) * 0.45;
            let vib = if s.frames > 10 {
                0.006 * ((self.frame as f32) * 0.75).sin()
            } else {
                0.0
            };
            let f = s.hz * (1.0 + vib);
            s.pw = 0.25 + 0.18 * ((self.frame as f32) * 0.045).sin();
            let pw = s.pw;
            self.sid.set_freq_hz(1, f);
            self.set_pw(1, pw);
        }
        {
            let pw = 0.32 + 0.12 * ((self.frame as f32) * 0.02).sin();
            self.set_pw(0, pw);
        }
        // Voice 3: a drum's table, else the arpeggio.
        if let Some((table, i)) = self.drum {
            let i = i + 1;
            if i >= table.len() {
                self.drum = None;
                self.sid.write(14 + reg::AD, 0x06);
                self.sid.write(14 + reg::SR, 0x97);
                self.v[2].wave = ctrl::PULSE;
                self.v[2].gate = false;
                self.ctrl(2);
                if self.arp_n > 0 && self.arp_hold > 0 {
                    let f = hz(self.arp[self.arp_i % self.arp_n] as f32);
                    let hold = self.arp_hold;
                    self.note(2, f, hold, false);
                }
            } else {
                self.drum = Some((table, i));
                self.v[2].wave = table[i].0;
                self.sid.set_freq_hz(2, table[i].1);
                self.ctrl(2);
            }
        } else if self.arp_n > 0 && self.v[2].gate {
            self.arp_i = (self.arp_i + 1) % self.arp_n;
            let f = hz(self.arp[self.arp_i] as f32);
            self.sid.set_freq_hz(2, f);
            self.v[2].pw = 0.5 - 0.15 * ((self.frame as f32) * 0.03).sin();
            let pw = self.v[2].pw;
            self.set_pw(2, pw);
        }
    }

    /// Render `out` (mono); `send` gets nothing (the chip is played dry).
    pub fn render(&mut self, out: &mut [f32], send: &mut [f32]) {
        let n = out.len();
        let mut done = 0;
        while done < n {
            // Next event: a frame tick, a gate change.
            let mut k = (n - done).min(self.to_frame.ceil().max(1.0) as usize);
            for s in self.v.iter() {
                if s.restart > 0 {
                    k = k.min(s.restart as usize);
                }
                if s.gate && s.hold > 0 {
                    k = k.min(s.hold as usize);
                }
            }
            let k = k.max(1);
            self.sid.render(&mut out[done..done + k]);
            done += k;
            self.to_frame -= k as f32;
            self.arp_since = self.arp_since.saturating_add(k as u32);
            self.arp_hold = self.arp_hold.saturating_sub(k as u32);
            for vn in 0..3 {
                let mut changed = false;
                {
                    let s = &mut self.v[vn];
                    if s.restart > 0 {
                        s.restart = s.restart.saturating_sub(k as u32);
                        changed = s.restart == 0;
                    }
                    if s.gate && s.hold > 0 {
                        s.hold = s.hold.saturating_sub(k as u32);
                        if s.hold == 0 {
                            s.gate = false;
                            changed = true;
                        }
                    }
                }
                if changed {
                    self.ctrl(vn);
                }
            }
            if self.to_frame <= 0.0 {
                self.to_frame += self.frame_len;
                self.frame_tick();
            }
        }
        for (o, s) in out.iter_mut().zip(send.iter_mut()) {
            *o *= self.level * 1.6;
            *s = *o * 0.15;
        }
    }
}
