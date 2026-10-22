//! The SID chip core (`brusverk_core::sid`) and the `chip_sfx` / `sid` generators: what the
//! chip's documented behaviour requires (data-sheet envelope times, the noise register's period,
//! ring modulation, hard sync, the filter), that the output is clean (bounded, no aliasing), and
//! how a game drives it. Every check runs over several instances and triggers.
use brusverk_core::generators;
use brusverk_core::render::{peak, rms};
use brusverk_core::sid::{ctrl, mode, reg, ChipModel, EnvState, Lfsr, Sid, ATTACK_SECS, DECAY_SECS};
use brusverk_core::{Model, Rng};

const SR: f32 = 48000.0;
const MODELS: [ChipModel; 2] = [ChipModel::Mos6581, ChipModel::Mos8580];

fn render_sid(sid: &mut Sid, secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; (secs * SR) as usize];
    sid.render(&mut out);
    out
}

fn render(m: &mut dyn Model, secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; (secs * SR) as usize];
    m.render_mono(&mut out);
    out
}

/// A chip with voice 1 set up: frequency, waveform/control bits (gate included), AD, SR; volume 15.
fn voice1(model: ChipModel, hz: f32, control: u8, ad: u8, sr: u8) -> Sid {
    let mut s = Sid::new(model, SR);
    s.write(reg::MODE_VOL, 0x0F);
    s.set_freq_hz(0, hz);
    s.write(reg::PW_LO, 0x00);
    s.write(reg::PW_HI, 0x08);
    s.write(reg::AD, ad);
    s.write(reg::SR, sr);
    s.write(reg::CONTROL, control);
    s
}

/// In-place radix-2 FFT power spectrum of a Hann-windowed frame (length a power of two).
fn power_spectrum(x: &[f32]) -> Vec<f64> {
    let n = x.len();
    assert!(n.is_power_of_two());
    let mut re: Vec<f64> = x.iter().enumerate().map(|(i, v)| *v as f64 * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())).collect();
    let mut im = vec![0.0f64; n];
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f64::consts::TAU / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((ang * k as f64).cos(), (ang * k as f64).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
    (0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

fn bin_hz(k: usize, n: usize) -> f32 {
    k as f32 * SR / n as f32
}

/// Energy between `lo` and `hi` Hz.
fn band(p: &[f64], lo: f32, hi: f32) -> f64 {
    let n = p.len() * 2;
    p.iter().enumerate().filter(|(k, _)| (lo..hi).contains(&bin_hz(*k, n))).map(|(_, v)| v).sum()
}

fn centroid(x: &[f32]) -> f32 {
    let p = power_spectrum(&x[..32768]);
    let n = 32768;
    let (num, den) = p.iter().enumerate().fold((0.0, 0.0), |(a, b), (k, v)| (a + bin_hz(k, n) as f64 * v, b + v));
    (num / den.max(1e-30)) as f32
}

/// Max momentary loudness (BS.1770 K-weighting, 400 ms, 10 ms hop) in LUFS.
fn momentary_max(x: &[f32]) -> f32 {
    let biquad = |x: &[f64], b: [f64; 3], a: [f64; 3]| {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        x.iter()
            .map(|&v| {
                let y = b[0] * v + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2;
                (x2, x1, y2, y1) = (x1, v, y1, y);
                y
            })
            .collect::<Vec<f64>>()
    };
    let x: Vec<f64> = x.iter().map(|v| *v as f64).collect();
    let y = biquad(&x, [1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585]);
    let y = biquad(&y, [1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621]);
    let (w, hop) = (19200usize, 480usize);
    let mut best = f64::MIN;
    let mut i = 0;
    while i + w <= y.len().max(w) {
        let seg = &y[i..(i + w).min(y.len())];
        best = best.max(-0.691 + 10.0 * (seg.iter().map(|v| v * v).sum::<f64>() / w as f64 + 1e-20).log10());
        i += hop;
    }
    best as f32
}

// ---------------------------------------------------------------------------------------------
// Chip core: bit-level behaviour
// ---------------------------------------------------------------------------------------------

#[test]
fn noise_register_has_the_full_23_bit_period() {
    let mut r = Lfsr(Lfsr::SEED);
    for i in 1..Lfsr::PERIOD {
        r.clock();
        assert_ne!(r.0, Lfsr::SEED, "the noise register repeats after only {i} clocks");
        assert_ne!(r.0, 0, "the noise register fell into the all-zero state");
    }
    r.clock();
    assert_eq!(r.0, Lfsr::SEED, "period is not 2^23 - 1");
    assert_eq!(Lfsr(Lfsr::SEED).output(), 0xFF0, "all eight taps set, four low bits clear");
}

#[test]
fn noise_clocks_from_accumulator_bit_19() {
    // 16 noise clocks per oscillator cycle: at 1 kHz, 16000 shifts a second.
    let mut s = voice1(ChipModel::Mos8580, 1000.0, ctrl::NOISE | ctrl::GATE, 0x00, 0xF0);
    let mut r = Lfsr(Lfsr::SEED);
    render_sid(&mut s, 0.5);
    let want = 0.5 * 16.0 * Sid::reg_to_hz(Sid::hz_to_reg(1000.0, s.clock_hz()), s.clock_hz());
    let mut shifts = 0;
    while r.0 != s.noise_register(0) && shifts < 20_000 {
        r.clock();
        shifts += 1;
    }
    assert!((shifts as f32 - want).abs() < 3.0, "{shifts} noise clocks in 0.5 s, want {want:.0}");
}

/// Seconds from a gate edge until `done(level)`, rendering in steps of `step` samples.
fn time_until(s: &mut Sid, step: usize, limit: f32, done: impl Fn(u8, EnvState) -> bool) -> f32 {
    let mut buf = vec![0.0; step];
    let mut n = 0usize;
    while !done(s.envelope(0), s.envelope_state(0)) {
        s.render(&mut buf);
        n += step;
        assert!((n as f32) < limit * SR, "envelope did not finish within {limit} s (level {})", s.envelope(0));
    }
    n as f32 / SR
}

#[test]
fn envelope_times_match_the_data_sheet() {
    for model in MODELS {
        for rate in 0..16u8 {
            let step = if rate < 3 { 1 } else { 16 };
            // Attack: 0 -> 255.
            let mut s = voice1(model, 440.0, ctrl::TRI, rate << 4, 0xF0);
            s.write(reg::CONTROL, ctrl::TRI | ctrl::GATE);
            let t = time_until(&mut s, step, 10.0, |l, _| l == 255);
            let want = ATTACK_SECS[rate as usize];
            assert!((t / want - 1.0).abs() < 0.2, "{model:?} attack {rate}: {:.1} ms, data sheet {:.1} ms", t * 1e3, want * 1e3);
            // Release: 255 -> 0 (and decay to sustain 0 takes the same time).
            if rate % 3 == 0 || rate == 15 {
                for decay in [false, true] {
                    let mut s = voice1(model, 440.0, ctrl::TRI, if decay { rate } else { 0 }, if decay { 0x00 } else { 0xF0 | rate });
                    s.write(reg::CONTROL, ctrl::TRI | ctrl::GATE);
                    time_until(&mut s, 1, 1.0, |l, _| l == 255);
                    if !decay {
                        s.write(reg::CONTROL, ctrl::TRI);
                    }
                    let t = time_until(&mut s, step, 30.0, |l, _| l == 0);
                    let want = DECAY_SECS[rate as usize];
                    assert!((t / want - 1.0).abs() < 0.2, "{model:?} {} {rate}: {:.1} ms, data sheet {:.1} ms", if decay { "decay" } else { "release" }, t * 1e3, want * 1e3);
                }
            }
        }
    }
}

#[test]
fn decay_stops_at_the_sustain_nibble() {
    for sustain in [0u8, 5, 10, 15] {
        let mut s = voice1(ChipModel::Mos8580, 440.0, ctrl::TRI | ctrl::GATE, 0x00, sustain << 4);
        render_sid(&mut s, 0.2);
        assert_eq!(s.envelope(0), sustain * 0x11, "sustain {sustain}");
        assert_eq!(s.read(reg::ENV3), 0, "ENV3 reads voice 3");
    }
}

#[test]
fn envelope_decay_is_piecewise_exponential() {
    // Release 6 (204 ms in all): the top half goes fast, the last sixteenth crawls.
    let mut s = voice1(ChipModel::Mos8580, 440.0, ctrl::TRI | ctrl::GATE, 0x00, 0xF6);
    render_sid(&mut s, 0.05);
    s.write(reg::CONTROL, ctrl::TRI);
    let half = time_until(&mut s, 4, 1.0, |l, _| l <= 128);
    let rest = time_until(&mut s, 4, 1.0, |l, _| l == 0);
    assert!(rest > 3.0 * half, "release: 255 -> 128 in {:.1} ms, 128 -> 0 in {:.1} ms", half * 1e3, rest * 1e3);
}

#[test]
fn adsr_delay_bug_postpones_an_attack() {
    // A long release leaves the 15-bit rate counter high; switching to attack rate 0 makes it
    // run round 32768 cycles before the first step (up to ~33 ms), as on the real chip.
    let mut s = voice1(ChipModel::Mos6581, 440.0, ctrl::TRI, 0x00, 0x0F);
    assert!(s.adsr_bug(), "the chip has the bug unless told otherwise");
    render_sid(&mut s, 0.02); // about 19700 cycles into a 31251-cycle release period
    s.write(reg::CONTROL, ctrl::TRI | ctrl::GATE);
    let t = time_until(&mut s, 1, 0.1, |l, _| l > 0);
    assert!(t > 0.008, "the attack started after {:.2} ms", t * 1e3);
    // With the bug off (a hard restart), the same attack starts at once.
    let mut s = voice1(ChipModel::Mos6581, 440.0, ctrl::TRI, 0x00, 0x0F);
    s.set_adsr_bug(false);
    render_sid(&mut s, 0.02);
    s.write(reg::CONTROL, ctrl::TRI | ctrl::GATE);
    let t = time_until(&mut s, 1, 0.1, |l, _| l > 0);
    assert!(t < 0.001, "without the bug the attack started after {:.2} ms", t * 1e3);
    // Without the long rate the attack starts at once.
    let mut s = voice1(ChipModel::Mos6581, 440.0, ctrl::TRI, 0x00, 0x00);
    render_sid(&mut s, 0.02);
    s.write(reg::CONTROL, ctrl::TRI | ctrl::GATE);
    let t = time_until(&mut s, 1, 0.1, |l, _| l > 0);
    assert!(t < 0.001, "a plain attack started after {:.2} ms", t * 1e3);
}

#[test]
fn test_bit_holds_the_oscillator_and_refills_the_noise() {
    let mut s = voice1(ChipModel::Mos8580, 440.0, ctrl::NOISE | ctrl::PULSE | ctrl::GATE, 0x00, 0xF0);
    render_sid(&mut s, 1.0);
    // Noise combined with another waveform writes zeros back into the shift register: it locks up.
    let locked = s.noise_register(0);
    assert!(locked.count_ones() < 12, "noise+pulse should drain the shift register: {locked:06X}");
    s.write(reg::CONTROL, ctrl::TEST);
    render_sid(&mut s, 0.01);
    assert_eq!(s.accumulator(0), 0);
    assert_eq!(s.noise_register(0), Lfsr::SEED);
}

#[test]
fn osc3_reads_the_third_oscillator() {
    let mut s = Sid::new(ChipModel::Mos8580, SR);
    s.write(0x0E, 0x00);
    s.write(0x0F, 0x10); // slow saw on voice 3
    s.write(0x12, ctrl::SAW);
    let mut last = 0;
    let mut rises = 0;
    let mut buf = [0.0f32; 48];
    for _ in 0..1000 {
        s.render(&mut buf);
        let v = s.read(reg::OSC3);
        rises += (v > last) as u32;
        last = v;
    }
    assert!(rises > 500, "OSC3 should follow voice 3's saw upward: {rises} rises");
}

// ---------------------------------------------------------------------------------------------
// Chip core: sound
// ---------------------------------------------------------------------------------------------

/// Energy off the harmonics of `f0` (more than 20 Hz from any), relative to all, in dB.
fn inharmonic_db(x: &[f32], f0: f32) -> f32 {
    let n = 32768;
    let p = power_spectrum(&x[x.len() - n..]);
    let (mut off, mut all) = (0.0, 0.0);
    for (k, v) in p.iter().enumerate() {
        let f = bin_hz(k, n);
        if !(30.0..20000.0).contains(&f) {
            continue;
        }
        all += v;
        if (f / f0 - (f / f0).round()).abs() * f0 > 20.0 {
            off += v;
        }
    }
    10.0 * (off / all).log10() as f32
}

#[test]
fn high_saws_and_pulses_do_not_alias() {
    for model in MODELS {
        for (wave, hz) in [(ctrl::SAW, 3000.0), (ctrl::PULSE, 3000.0), (ctrl::SAW, 1234.5), (ctrl::PULSE, 3700.0), (ctrl::SAW, 220.0)] {
            let mut s = voice1(model, hz, wave | ctrl::GATE, 0x00, 0xF0);
            let x = render_sid(&mut s, 1.0);
            let f0 = Sid::reg_to_hz(Sid::hz_to_reg(hz, s.clock_hz()), s.clock_hz());
            let db = inharmonic_db(&x, f0);
            println!("{model:?} wave {wave:02X} {hz} Hz: {db:.1} dB off-harmonic");
            assert!(db < -50.0, "{model:?} wave {wave:02X} at {hz} Hz: aliasing at {db:.1} dB");
        }
    }
}

#[test]
fn ring_modulation_adds_sum_and_difference_tones() {
    for model in MODELS {
        let tone = |ring: bool| {
            let mut s = voice1(model, 440.0, ctrl::TRI | ctrl::GATE | if ring { ctrl::RING } else { 0 }, 0x00, 0xF0);
            s.set_freq_hz(2, 587.0);
            s.write(reg::MODE_VOL, 0x0F | mode::OFF3);
            power_spectrum(&render_sid(&mut s, 1.2)[16384..49152])
        };
        let (plain, ring) = (tone(false), tone(true));
        // 587 - 440 = 147 Hz and 587 + 440 = 1027 Hz appear only with ring modulation.
        for f in [147.0, 1027.0] {
            let gain = band(&ring, f - 8.0, f + 8.0) / band(&plain, f - 8.0, f + 8.0).max(1e-30);
            assert!(gain > 1000.0, "{model:?}: {f} Hz only {:.0} dB up with ring mod", 10.0 * gain.log10());
        }
        assert!(band(&plain, 430.0, 450.0) > 10.0 * band(&ring, 430.0, 450.0), "{model:?}: ring mod keeps the carrier");
    }
}

#[test]
fn hard_sync_locks_voice_2_to_voice_1() {
    for model in MODELS {
        let tone = |sync: bool| {
            let mut s = Sid::new(model, SR);
            s.write(reg::MODE_VOL, 0x0F);
            s.set_freq_hz(0, 110.0); // master, silent
            s.set_freq_hz(1, 397.0);
            s.write(7 + reg::SR, 0xF0);
            s.write(7 + reg::CONTROL, ctrl::SAW | ctrl::GATE | if sync { ctrl::SYNC } else { 0 });
            power_spectrum(&render_sid(&mut s, 1.2)[16384..49152])
        };
        let (free, synced) = (tone(false), tone(true));
        // Synced, the voice repeats at the master's 110 Hz; free, at its own 397 Hz.
        let at = |p: &[f64], f: f32| band(p, f - 6.0, f + 6.0) / p.iter().sum::<f64>();
        assert!(at(&synced, 110.0) > 1e-3 && at(&free, 110.0) < 1e-5, "{model:?}: no 110 Hz from sync");
        assert!(at(&free, 397.0) > 0.1 && at(&synced, 397.0) < 0.05, "{model:?}: sync should take over the pitch");
    }
}

#[test]
fn filter_cutoff_moves_the_spectral_centroid() {
    for model in MODELS {
        let mut last = 0.0;
        for fc in [100u32, 400, 800, 1200, 1600, 2047] {
            let mut s = voice1(model, 3500.0, ctrl::NOISE | ctrl::GATE, 0x00, 0xF0);
            s.write(reg::RES_FILT, 0x01);
            s.write(reg::FC_LO, (fc & 7) as u8);
            s.write(reg::FC_HI, (fc >> 3) as u8);
            s.write(reg::MODE_VOL, 0x0F | mode::LP);
            let c = centroid(&render_sid(&mut s, 1.0)[8000..]);
            println!("{model:?} cutoff {fc}: centroid {c:.0} Hz ({:.0} Hz nominal)", s.cutoff_hz(fc));
            assert!(c > last * 1.05, "{model:?}: cutoff {fc} centroid {c:.0} Hz not above {last:.0}");
            last = c;
        }
        // High-pass is the mirror image.
        let hp = |fc: u32| {
            let mut s = voice1(model, 3500.0, ctrl::NOISE | ctrl::GATE, 0x00, 0xF0);
            s.write(reg::RES_FILT, 0x01);
            s.write(reg::FC_HI, (fc >> 3) as u8);
            s.write(reg::MODE_VOL, 0x0F | mode::HP);
            centroid(&render_sid(&mut s, 1.0)[8000..])
        };
        assert!(hp(1600) > hp(200) * 1.3);
    }
}

#[test]
fn resonance_raises_a_peak_at_the_cutoff() {
    for model in MODELS {
        let peak_db = |res: u8| {
            let mut s = voice1(model, 3500.0, ctrl::NOISE | ctrl::GATE, 0x00, 0xF0);
            s.write(reg::RES_FILT, res << 4 | 1);
            let fc: u32 = if model == ChipModel::Mos8580 { 340 } else { 900 };
            s.write(reg::FC_LO, (fc & 7) as u8);
            s.write(reg::FC_HI, (fc >> 3) as u8);
            s.write(reg::MODE_VOL, 0x0F | mode::BP);
            let hz = s.cutoff_hz(fc);
            let p = power_spectrum(&render_sid(&mut s, 1.0)[8000..40768]);
            10.0 * (band(&p, hz * 0.9, hz * 1.1) / band(&p, hz * 0.4, hz * 0.6)).log10()
        };
        let (lo, hi) = (peak_db(0), peak_db(15));
        assert!(hi > lo + 8.0, "{model:?}: resonance 15 peak {hi:.1} dB vs resonance 0 {lo:.1} dB");
    }
}

#[test]
fn the_two_chips_sound_different() {
    let take = |model| {
        let mut s = voice1(model, 3500.0, ctrl::NOISE | ctrl::GATE, 0x00, 0xF0);
        s.write(reg::RES_FILT, 0xA1);
        s.write(reg::FC_HI, (600u32 >> 3) as u8);
        s.write(reg::MODE_VOL, 0x0F | mode::LP);
        render_sid(&mut s, 1.0)
    };
    let (a, b) = (take(ChipModel::Mos6581), take(ChipModel::Mos8580));
    let (ca, cb) = (centroid(&a[8000..]), centroid(&b[8000..]));
    // The 6581 at register 600 is far darker (its curve bunches at the bottom).
    assert!(cb > 1.5 * ca, "same registers: 6581 centroid {ca:.0} Hz, 8580 {cb:.0} Hz");
    let diff = a.iter().zip(&b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt() / a.iter().map(|x| x * x).sum::<f32>().sqrt();
    assert!(diff > 0.3, "relative difference {diff:.2}");
}

#[test]
fn volume_writes_play_digis_on_the_6581_and_barely_on_the_8580() {
    let digi = |model| {
        let mut s = Sid::new(model, SR);
        let mut out = vec![0.0f32; 48000];
        for (k, chunk) in out.chunks_mut(6).enumerate() {
            let v = 7.5 + 7.5 * (core::f32::consts::TAU * 440.0 * k as f32 / 8000.0).sin();
            s.write(reg::MODE_VOL, v as u8);
            s.render(chunk);
        }
        let p = power_spectrum(&out[8000..40768]);
        band(&p, 430.0, 450.0)
    };
    let (a, b) = (digi(ChipModel::Mos6581), digi(ChipModel::Mos8580));
    let ratio_db = 10.0 * (a / b).log10();
    assert!(a > 0.0 && ratio_db > 12.0, "6581 digi only {ratio_db:.1} dB above the 8580's");
}

#[test]
fn random_register_writes_stay_bounded() {
    for model in MODELS {
        for seed in 1..=12u32 {
            let mut rng = Rng::new(seed * 7919);
            let mut s = Sid::new(model, SR);
            let mut buf = [0.0f32; 64];
            let mut worst = 0.0f32;
            for _ in 0..1500 {
                for _ in 0..3 {
                    let r = (rng.next_u32() % 25) as u8;
                    s.write(r, rng.next_u32() as u8);
                }
                s.render(&mut buf);
                assert!(buf.iter().all(|x| x.is_finite()), "{model:?} seed {seed}: NaN/inf");
                worst = worst.max(peak(&buf));
            }
            assert!(worst < 2.0, "{model:?} seed {seed}: peak {worst}");
        }
    }
}

#[test]
fn other_sample_rates_work() {
    for sr in [22050.0f32, 44100.0, 96000.0] {
        let mut s = Sid::new(ChipModel::Mos6581, sr);
        s.write(reg::MODE_VOL, 0x1F);
        s.write(reg::RES_FILT, 0xF1);
        s.write(reg::FC_HI, 0xFF);
        s.set_freq_hz(0, 3000.0);
        s.write(reg::SR, 0xF0);
        s.write(reg::CONTROL, ctrl::SAW | ctrl::GATE);
        let mut x = vec![0.0; sr as usize];
        s.render(&mut x);
        assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 1.5 && rms(&x[sr as usize / 2..]) > 0.05, "at {sr} Hz");
    }
}

// ---------------------------------------------------------------------------------------------
// chip_sfx
// ---------------------------------------------------------------------------------------------

fn sfx(preset: &str, model: usize) -> Box<dyn Model> {
    let mut m = generators::create("chip_sfx", SR).unwrap();
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    assert!(m.set_param_by_name("chip/model", model as f32));
    m
}

fn fire(m: &mut dyn Model) -> Vec<f32> {
    m.trigger();
    let len = m.length_secs().unwrap();
    render(m, len)
}

#[test]
fn every_effect_on_both_chips_is_clean_and_ends_in_time() {
    for name in brusverk_core::generators::chip::SFX_NAMES {
        for model in 0..2 {
            // Several instances, several triggers each (each trigger draws new variation).
            for _instance in 0..3 {
                let mut m = sfx(name, model);
                for k in 0..4 {
                    let x = fire(m.as_mut());
                    let label = format!("{name}/{model} trigger {k}");
                    assert!(x.iter().all(|v| v.is_finite()), "{label}: NaN");
                    assert!(peak(&x) > 0.1 && peak(&x) <= 1.0, "{label}: peak {}", peak(&x));
                    assert!(m.is_finished(), "{label}: still sounding after its length");
                    assert!(peak(&x[x.len() / 3..]) > 1e-4, "{label}: length far too long");
                }
            }
        }
    }
}

#[test]
fn effects_sit_with_the_ui_kit_in_loudness() {
    // ui_coin measures about -21 LUFS (momentary max), the click about -31.
    let mut coin = generators::create("ui_coin", SR).unwrap();
    let ui = momentary_max(&{
        coin.trigger();
        render(coin.as_mut(), 1.5)
    });
    for name in brusverk_core::generators::chip::SFX_NAMES {
        let quiet = matches!(name, "Menu blip" | "Select");
        for model in 0..2 {
            let mut m = sfx(name, model);
            for _ in 0..3 {
                let l = momentary_max(&fire(m.as_mut()));
                let (lo, hi) = if quiet { (ui - 9.0, ui) } else { (ui - 3.0, ui + 3.0) };
                println!("{name:<12} {model}: {l:.1} LUFS (ui_coin {ui:.1})");
                assert!((lo..hi).contains(&l), "{name}/{model}: {l:.1} LUFS, want {lo:.1}..{hi:.1}");
            }
        }
    }
}

/// Dominant frequency (Hz) between `lo` and `hi`.
fn dominant(x: &[f32], lo: f32, hi: f32) -> f32 {
    let n = 8192;
    let p = power_spectrum(&x[..n]);
    let k = (0..p.len()).filter(|&k| (lo..hi).contains(&bin_hz(k, n))).max_by(|&a, &b| p[a].total_cmp(&p[b])).unwrap();
    bin_hz(k, n)
}

/// 10 ms RMS envelope.
fn envelope(x: &[f32]) -> Vec<f32> {
    x.chunks(480).map(rms).collect()
}

fn corr(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let (ma, mb) = (a.iter().sum::<f32>() / n as f32, b.iter().sum::<f32>() / n as f32);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        ab += (x - ma) * (y - mb);
        aa += (x - ma) * (x - ma);
        bb += (y - mb) * (y - mb);
    }
    ab / (aa * bb).sqrt().max(1e-12)
}

#[test]
fn triggers_vary_but_stay_recognisable() {
    for name in brusverk_core::generators::chip::SFX_NAMES {
        for model in 0..2 {
            let mut m = sfx(name, model);
            let first = fire(m.as_mut());
            for k in 0..4 {
                let again = fire(m.as_mut());
                let diff = first.iter().zip(&again).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
                assert!(diff > 0.01, "{name}/{model} trigger {k}: identical to the first");
                let c = corr(&envelope(&first), &envelope(&again));
                assert!(c > 0.75, "{name}/{model} trigger {k}: envelope correlation {c:.2} with the first");
            }
        }
    }
}

#[test]
fn variation_zero_repeats_exactly() {
    for name in ["Coin", "Boom", "Zap"] {
        let mut m = sfx(name, 0);
        m.set_param_by_name("shape/variation", 0.0);
        let a = fire(m.as_mut());
        let b = fire(m.as_mut());
        let diff = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        assert!(diff < 1e-6, "{name}: {diff}");
    }
}

#[test]
fn pitch_input_and_pitch_ratio_transpose() {
    let f = |pitch: f32, ratio: f32| {
        let mut m = sfx("Menu blip", 1);
        m.set_param_by_name("shape/variation", 0.0);
        m.set_input_by_name("pitch", pitch);
        m.set_pitch_ratio(ratio);
        let x = fire(m.as_mut());
        dominant(&x[480..], 300.0, 6000.0)
    };
    let base = f(0.5, 1.0);
    assert!((base / 1318.5 - 1.0).abs() < 0.03, "menu blip at {base} Hz");
    assert!((f(0.0, 1.0) / base - 0.5).abs() < 0.03, "pitch 0 = an octave down");
    assert!((f(0.5, 1.5) / base - 1.5).abs() < 0.04, "pitch ratio 1.5");
}

#[test]
fn ntsc_frame_rate_plays_the_script_faster() {
    let len = |rate: f32| {
        let mut m = sfx("Game over", 0);
        m.set_param_by_name("chip/frame_rate", rate);
        m.set_param_by_name("shape/variation", 0.0);
        let x = fire(m.as_mut());
        // Time of the last loud moment.
        let env = envelope(&x);
        let top = env.iter().cloned().fold(0.0, f32::max);
        env.iter().rposition(|v| *v > top * 0.3).unwrap() as f32 * 0.01
    };
    let (pal, ntsc) = (len(0.0), len(1.0));
    assert!((ntsc / pal - 50.0 / 60.0).abs() < 0.06, "PAL {pal:.2} s, NTSC {ntsc:.2} s");
}

// ---------------------------------------------------------------------------------------------
// sid generator
// ---------------------------------------------------------------------------------------------

fn sid_gen(preset: &str) -> Box<dyn Model> {
    let mut m = generators::create("sid", SR).unwrap();
    let i = m.desc().preset_index(preset).unwrap();
    m.load_preset(i);
    m
}

#[test]
fn sid_names_are_stable() {
    let m = generators::create("sid", SR).unwrap();
    let d = m.desc();
    let inputs: Vec<&str> = d.inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(inputs, ["v1/gate", "v2/gate", "v3/gate"]);
    for v in 1..=3 {
        for p in ["freq", "pulse_width", "wave", "attack", "decay", "sustain", "release", "ring", "sync", "test"] {
            assert!(d.param_index(&format!("v{v}/{p}")).is_some(), "v{v}/{p}");
        }
    }
    for p in ["v3/off", "filter/cutoff", "filter/resonance", "filter/mode", "filter/v1", "filter/v2", "filter/v3", "chip/model", "master/volume", "master/gain"] {
        assert!(d.param_index(p).is_some(), "{p}");
    }
    assert!(d.params.len() <= 64, "the Godot binding carries at most 64 params");
    for p in ["Pulse pad", "Sync lead", "Ring bell", "Filter bass", "Noise drum"] {
        assert!(d.preset_index(p).is_some(), "preset {p}");
    }
}

#[test]
fn sid_gates_attack_and_release() {
    for preset in ["Default", "Pulse pad", "Filter bass"] {
        let mut m = sid_gen(preset);
        for g in 0..3 {
            m.set_input(g, 0.0);
        }
        let silent = render(m.as_mut(), 0.3);
        assert!(peak(&silent) < 1e-3, "{preset}: sounds before any gate ({})", peak(&silent));
        for g in 0..3 {
            m.set_input(g, 1.0);
        }
        let on = render(m.as_mut(), 1.0);
        assert!(rms(&on[24000..]) > 0.03, "{preset}: gated rms {}", rms(&on[24000..]));
        for g in 0..3 {
            m.set_input(g, 0.0);
        }
        // Longest release in these presets is 10 (1.5 s).
        let off = render(m.as_mut(), 2.5);
        assert!(peak(&off[off.len() - 4800..]) < 2e-3, "{preset}: still sounding after release");
    }
}

#[test]
fn sid_params_act_at_once() {
    let mut m = sid_gen("Sync lead");
    m.set_input(1, 1.0);
    render(m.as_mut(), 0.3);
    let mut seen = Vec::new();
    for hz in [220.0f32, 330.0, 165.0] {
        m.set_param_by_name("v1/freq", hz);
        let x = render(m.as_mut(), 0.25);
        seen.push(dominant(&x[2400..], 100.0, 2000.0));
    }
    // Synced to voice 1, the voice repeats at voice 1's frequency (its harmonics dominate the
    // spectrum, so look at the fundamental's spacing instead: the period).
    let period = |x: &[f32]| -> f32 {
        let n = 4096;
        let x = &x[..n];
        let ac = |lag: usize| x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f32>();
        let (lo, hi) = ((SR / 400.0) as usize, (SR / 120.0) as usize);
        let k = (lo..hi).max_by(|&a, &b| ac(a).total_cmp(&ac(b))).unwrap();
        SR / k as f32
    };
    let mut m = sid_gen("Sync lead");
    m.set_param_by_name("v1/freq", 150.0);
    render(m.as_mut(), 0.3);
    let f = period(&render(m.as_mut(), 0.2));
    assert!((f / 150.0 - 1.0).abs() < 0.03, "synced lead repeats at {f:.1} Hz, want 150 ({seen:?})");
}

#[test]
fn chip_generators_cost_well_under_two_percent_of_a_core() {
    for (name, preset) in [("sid", "Pulse pad"), ("chip_sfx", "Boom")] {
        let mut m = generators::create(name, SR).unwrap();
        let i = m.desc().preset_index(preset).unwrap();
        m.load_preset(i);
        let mut buf = vec![0.0; 512];
        let secs = 1.0;
        // The fastest of five runs, so other tests running in parallel do not count against it.
        let share = (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                for b in 0..(secs * SR) as usize / 512 {
                    if b % 90 == 0 {
                        m.trigger();
                    }
                    m.render_mono(&mut buf);
                }
                start.elapsed().as_secs_f32() / secs
            })
            .fold(f32::MAX, f32::min);
        println!("{name}: {:.2} % of one core", 100.0 * share);
        assert!(share < 0.02, "{name}: {:.2} % of one core", 100.0 * share);
    }
}
