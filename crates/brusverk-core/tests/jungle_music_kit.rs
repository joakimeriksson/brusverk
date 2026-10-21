//! The jungle music kit: its instruments measured the way the CC0 references were
//! (`target/refs/jungle_kit`, see `generators::instruments`), and `treasure`, `jungle_sting` and
//! `jungle_ui` in key, on the scale, the right length and loudness.
//!
//! * Marimba: overtones at 4.0x and 9.9-10.1x at the recordings' levels, each shorter-lived than
//!   the one below.
//! * Kalimba: a long, nearly pure fundamental and the tine's inharmonic overtone near 6.3x.
//! * Slit drum: two tongues, two pitches; the short tongue mode at 1.69x.
//! * Shaker: bright (the recordings: 78-99 % above 2.5 kHz, centroid 7.7-8.5 kHz).
//! * Flute / ocarina: a 15-60 ms build; the ocarina nearly pure, the bamboo flute with harmonics.
//! * Stings end on the tonic chord of `music/key`, move exactly with it, last 1.5-4 s.
//! * Everything: bounded, click-free, real time, ends silent, transposes with pitch_ratio, and sits
//!   at its loudness (BS.1770 momentary, as the rest of the kit is levelled).
use brusverk_core::generators::{self, instruments::*, jungle_kit};
use brusverk_core::Model;

const SR: f32 = 48000.0;
const GENS: [&str; 3] = ["treasure", "jungle_sting", "jungle_ui"];

fn run(secs: f32, mut tick: impl FnMut() -> f32, mut end: impl FnMut()) -> Vec<f32> {
    let mut x = vec![0.0; (secs * SR) as usize];
    for c in x.chunks_mut(32) {
        for s in c.iter_mut() {
            *s = tick();
        }
        end();
    }
    x
}

fn marimba(hz: f32, hardness: f32) -> Vec<f32> {
    let m = std::cell::RefCell::new(Marimba::new(SR, 1));
    m.borrow_mut().strike(hz, 1.0, hardness);
    run(3.0, || m.borrow_mut().tick(), || m.borrow_mut().end_block())
}

fn kalimba(hz: f32) -> Vec<f32> {
    let k = std::cell::RefCell::new(Kalimba::new(SR, 2));
    k.borrow_mut().pluck(hz, 1.0, 0.5);
    run(4.0, || k.borrow_mut().tick(), || k.borrow_mut().end_block())
}

/// Hann-windowed DTFT magnitude of `x[t .. t + secs]` at `hz`.
fn mag(x: &[f32], t: f32, secs: f32, hz: f32) -> f32 {
    let s = (t * SR) as usize;
    let w = &x[s..(s + (secs * SR) as usize).min(x.len())];
    let n = w.len() as f64;
    let a = core::f64::consts::TAU * hz as f64 / SR as f64;
    let (c, sn) = (a.cos(), a.sin());
    let (mut zr, mut zi, mut re, mut im) = (1.0f64, 0.0f64, 0.0f64, 0.0f64);
    for (i, v) in w.iter().enumerate() {
        let v = *v as f64 * (0.5 - 0.5 * (core::f64::consts::TAU * i as f64 / n).cos());
        re += v * zr;
        im += v * zi;
        (zr, zi) = (zr * c - zi * sn, zr * sn + zi * c);
    }
    (re * re + im * im).sqrt() as f32
}

/// The strongest partial within ±`spread` (a ratio, e.g. 0.04) of `guess`: (Hz, magnitude).
fn partial(x: &[f32], t: f32, secs: f32, guess: f32, spread: f32) -> (f32, f32) {
    let steps = 400;
    (0..=steps)
        .map(|i| {
            let hz = guess * (1.0 - spread + 2.0 * spread * i as f32 / steps as f32);
            (hz, mag(x, t, secs, hz))
        })
        .fold((guess, 0.0), |a, b| if b.1 > a.1 { b } else { a })
}

fn db(a: f32, b: f32) -> f32 {
    20.0 * (a / b).log10()
}

/// Ring time (60 dB) of the partial at `hz`, from its level 50 ms and 350 ms in.
fn t60(x: &[f32], hz: f32) -> f32 {
    let a = mag(x, 0.05, 0.1, hz);
    let b = mag(x, 0.35, 0.1, hz);
    60.0 * 0.3 / db(a, b)
}

#[test]
fn marimba_overtones_sit_at_4x_and_10x_like_the_recordings() {
    for hz in [98.0, 195.2, 262.0, 523.25] {
        let x = marimba(hz, 0.5);
        let (f1, a1) = partial(&x, 0.005, 0.3, hz, 0.02);
        let (f4, a4) = partial(&x, 0.005, 0.3, 4.0 * hz, 0.04);
        let (f10, a10) = partial(&x, 0.005, 0.3, 10.0 * hz, 0.04);
        let (r4, r10) = (f4 / f1, f10 / f1);
        let (l4, l10) = (db(a4, a1), db(a10, a1));
        let (t1, t4, t10) = (t60(&x, f1), t60(&x, f4), t60(&x, f10));
        println!("marimba {hz:6.1} Hz: 4x at {r4:.3} {l4:5.1} dB, 10x at {r10:.3} {l10:5.1} dB; T60 {t1:.2} / {t4:.2} / {t10:.2} s");
        assert!((r4 - 4.0).abs() < 0.04, "first overtone at {r4:.3}x");
        assert!((9.9..=10.1).contains(&r10), "second overtone at {r10:.3}x");
        if hz < 300.0 {
            // References (300 ms windows): 4x -16..-20 dB, 10x -8..-17 dB.
            assert!((-23.0..=-13.0).contains(&l4), "{hz} Hz: 4x at {l4:.1} dB");
            assert!((-20.0..=-6.0).contains(&l10), "{hz} Hz: 10x at {l10:.1} dB");
        }
        assert!(t1 > t4 && t4 > t10, "{hz} Hz: each overtone dies faster ({t1:.2} {t4:.2} {t10:.2})");
        if hz < 300.0 {
            assert!((1.2..=4.0).contains(&t1), "{hz} Hz: fundamental rings {t1:.2} s (recordings 1.5-5.4 s)");
            assert!((0.25..=0.7).contains(&t10), "{hz} Hz: 10x rings {t10:.2} s (recordings 0.37-0.41 s)");
        }
    }
}

#[test]
fn a_harder_mallet_is_brighter() {
    let level10 = |h: f32| {
        let x = marimba(262.0, h);
        db(mag(&x, 0.005, 0.2, 2612.0), mag(&x, 0.005, 0.2, 262.0))
    };
    let (soft, hard) = (level10(0.0), level10(1.0));
    println!("10x: soft mallet {soft:.1} dB, hard {hard:.1} dB");
    assert!(hard > soft + 12.0);
}

#[test]
fn kalimba_rings_long_with_an_inharmonic_tine_overtone() {
    for (hz, ring) in [(246.8, 3.5..8.0), (784.6, 1.4..3.0)] {
        let x = kalimba(hz);
        let (f1, a1) = partial(&x, 0.005, 0.3, hz, 0.02);
        let (fo, ao) = partial(&x, 0.005, 0.3, 6.3 * hz, 0.12);
        let (r, l) = (fo / f1, db(ao, a1));
        let (t1, to) = (t60(&x, f1), t60(&x, fo));
        println!("kalimba {hz:.1} Hz: overtone {r:.2}x {l:.1} dB; T60 {t1:.2} s / {to:.2} s");
        assert!((5.0..=7.0).contains(&r), "tine overtone at {r:.2}x");
        assert!(ring.contains(&t1), "fundamental rings {t1:.2} s");
        assert!(to < 0.5 * t1, "overtone dies first");
        if hz < 300.0 {
            // References: -10 .. -28 dB.
            assert!((-28.0..=-10.0).contains(&l), "overtone at {l:.1} dB");
        }
    }
}

#[test]
fn slit_drum_has_two_tongues_with_two_pitches() {
    let mut pitches = Vec::new();
    for tongue in 0..2 {
        let d = std::cell::RefCell::new(SlitDrum::new(SR, 3));
        let want = d.borrow().tongues[tongue];
        d.borrow_mut().hit_tongue(tongue, 1.0, 0.5);
        let x = run(1.5, || d.borrow_mut().tick(), || d.borrow_mut().end_block());
        let (f, a) = partial(&x, 0.005, 0.15, want, 0.03);
        let (_, a2) = partial(&x, 0.005, 0.15, 1.69 * want, 0.03);
        let t = t60(&x, f);
        println!("tongue {tongue}: {f:.1} Hz, tongue mode {:.1} dB, T60 {t:.2} s", db(a2, a));
        assert!((f / want - 1.0).abs() < 0.005);
        // Reference: -6 dB, the strongest overtone; the log rings under a second.
        assert!((-14.0..=0.0).contains(&db(a2, a)));
        assert!((0.4..=1.2).contains(&t));
        pitches.push(f);
    }
    assert!(pitches[1] / pitches[0] > 1.3, "the tongues differ by about a fifth");
}

#[test]
fn shaker_is_a_bright_rattle_that_settles() {
    let s = std::cell::RefCell::new(Shaker::new(SR, 4));
    s.borrow_mut().shake(1.0, 0.12);
    let x = run(1.0, || s.borrow_mut().tick(), || {});
    let (centroid, high) = spectrum_shape(&x[..(0.3 * SR) as usize]);
    println!("shaker: centroid {centroid:.0} Hz, {:.0} % above 2.5 kHz", 100.0 * high);
    assert!(centroid > 5000.0 && high > 0.85);
    assert!(!s.borrow().is_active(), "the seeds settle");
    assert!(x[(0.8 * SR) as usize..].iter().all(|v| *v == 0.0));
}

/// Spectral centroid and the share of energy above 2.5 kHz, from DTFT bins every 100 Hz.
fn spectrum_shape(x: &[f32]) -> (f32, f32) {
    let secs = x.len() as f32 / SR;
    let bins: Vec<(f32, f32)> = (1..200).map(|i| i as f32 * 100.0).map(|hz| (hz, mag(x, 0.0, secs, hz).powi(2))).collect();
    let total: f32 = bins.iter().map(|b| b.1).sum();
    let centroid = bins.iter().map(|b| b.0 * b.1).sum::<f32>() / total;
    let high = bins.iter().filter(|b| b.0 > 2500.0).map(|b| b.1).sum::<f32>() / total;
    (centroid, high)
}

#[test]
fn flute_builds_with_a_chiff_and_the_ocarina_is_pure() {
    for (tone, hz, h2) in [(0.0, 1065.0, -60.0..-28.0), (1.0, 389.0, -24.0..-8.0)] {
        let f = std::cell::RefCell::new(Flute::new(SR, 5));
        f.borrow_mut().tone = tone;
        f.borrow_mut().note(hz, 1.0, 0.8, 0.0, 0.0);
        let x = run(1.2, || f.borrow_mut().tick(), || {});
        // 10-90 % of the 5 ms RMS envelope (in 1 ms steps).
        let env: Vec<f32> = (0..x.len() / 48 - 5).map(|i| (x[i * 48..i * 48 + 240].iter().map(|v| v * v).sum::<f32>() / 240.0).sqrt()).collect();
        let top = env.iter().cloned().fold(0.0, f32::max);
        let a10 = env.iter().position(|e| *e > 0.1 * top).unwrap();
        let a90 = env.iter().position(|e| *e > 0.9 * top).unwrap();
        let attack_ms = (a90 - a10) as f32;
        let l2 = db(mag(&x, 0.3, 0.3, 2.0 * hz), mag(&x, 0.3, 0.3, hz));
        println!("flute tone {tone}: attack {attack_ms} ms, 2nd harmonic {l2:.1} dB");
        assert!((12.0..=60.0).contains(&attack_ms), "attack {attack_ms} ms (references 14-54 ms)");
        assert!(h2.contains(&l2), "2nd harmonic {l2:.1} dB");
        assert!(!f.borrow().is_active() && x[x.len() - 480..].iter().all(|v| v.abs() < 1e-4));
    }
}

// ---------------------------------------------------------------------------------------------
// The generators
// ---------------------------------------------------------------------------------------------

fn create(name: &str, preset: &str, params: &[(&str, f32)]) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap();
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("{name} has no preset {preset}"));
    m.load_preset(i);
    for (k, v) in params {
        assert!(m.set_param_by_name(k, *v), "no param {k}");
    }
    m
}

fn fire(m: &mut dyn Model) -> Vec<f32> {
    m.trigger();
    let mut x = vec![0.0; (m.length_secs().unwrap() * SR) as usize];
    for c in x.chunks_mut(256) {
        m.render_mono(c);
    }
    x
}

/// Strongest equal-tempered note (MIDI) between C3 and C8 in the window.
fn strongest_note(x: &[f32], t: f32, secs: f32) -> i32 {
    (48..=108).map(|n| (n, mag(x, t, secs, 440.0 * ((n as f32 - 69.0) / 12.0).exp2()))).fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a }).0
}

/// The strongest note of each 100 ms of the first `secs`.
fn melody(x: &[f32], secs: f32) -> Vec<i32> {
    (0..(secs * 10.0) as usize).map(|i| strongest_note(x, i as f32 * 0.1, 0.1)).collect()
}

/// Share of windows where melody `b` is melody `a` moved by `by` semitones.
fn moved_by(a: &[i32], b: &[i32], by: i32) -> f32 {
    a.iter().zip(b).filter(|(p, q)| *q - *p == by).count() as f32 / a.len() as f32
}

/// Energy-weighted mean pitch (MIDI) over the equal-tempered notes C2..C8 in the window.
fn pitch_centroid(x: &[f32], t: f32, secs: f32) -> f32 {
    let (mut sum, mut w) = (0.0, 0.0);
    for n in 36..=108 {
        let e = mag(x, t, secs, 440.0 * ((n as f32 - 69.0) / 12.0).exp2()).powi(2);
        sum += n as f32 * e;
        w += e;
    }
    sum / w
}

#[test]
fn scores_stay_on_the_major_scale() {
    for scores in jungle_kit::TREASURE.iter().chain(jungle_kit::STINGS.iter()).chain(jungle_kit::UI.iter()) {
        for s in scores.iter() {
            for h in s.hits.iter().filter(|h| h.pitched()) {
                let pc = jungle_kit::degree_semitones(h.deg).rem_euclid(12);
                assert!(jungle_kit::MAJOR.contains(&pc));
            }
        }
    }
}

#[test]
fn stings_end_on_the_tonic_chord_and_follow_the_key() {
    for (kind, name) in jungle_kit::STING_NAMES.iter().enumerate() {
        let score = &jungle_kit::STINGS[kind][0];
        let last = score.hits.iter().map(|h| h.t).fold(0.0, f32::max) * score.beat;
        let mut melodies: Vec<(i32, Vec<i32>)> = Vec::new();
        for key in [0usize, 2, 9] {
            let mut m = create("jungle_sting", name, &[("music/key", key as f32), ("shape/variation", 0.0), ("space/amount", 0.0)]);
            let x = fire(m.as_mut());
            let n = strongest_note(&x, last + 0.03, 0.35);
            let tonic = 72 + if key >= 7 { key as i32 - 12 } else { key as i32 };
            let degree = (n - tonic).rem_euclid(12);
            println!("{name:<16} key {key}: ends on MIDI {n} ({degree} above the tonic)");
            assert!([0, 4, 7].contains(&degree), "{name} in key {key} ends on {degree} semitones above the tonic");
            melodies.push((tonic, melody(&x, last + 0.3)));
        }
        // Relative to the tonic, the whole sting moves with the key.
        for (tonic, mel) in &melodies[1..] {
            let share = moved_by(&melodies[0].1, mel, tonic - melodies[0].0);
            assert!(share >= 0.7, "{name}: only {share:.2} of the notes moved with the key");
        }
    }
}

/// Onset to the last 5 ms frame above -40 dB re the loudest.
fn audible_secs(x: &[f32]) -> f32 {
    let env: Vec<f32> = x.chunks(240).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / 240.0).sqrt()).collect();
    let top = env.iter().cloned().fold(0.0, f32::max);
    let on = env.iter().position(|e| *e > 0.01 * top).unwrap();
    let off = env.iter().rposition(|e| *e > 0.01 * top).unwrap();
    (off - on + 1) as f32 * 0.005
}

#[test]
fn stings_last_one_and_a_half_to_four_seconds() {
    for name in jungle_kit::STING_NAMES {
        let mut m = create("jungle_sting", name, &[]);
        let x = fire(m.as_mut());
        let secs = audible_secs(&x);
        println!("{name:<16} {secs:.2} s (bound {:.2} s)", m.length_secs().unwrap());
        assert!((1.5..=4.0).contains(&secs), "{name}: {secs:.2} s");
    }
}

#[test]
fn combo_raises_a_pickup_a_scale_step_at_a_time() {
    for kind in jungle_kit::TREASURE_NAMES {
        let mut base = 0.0;
        for c in 0..4 {
            let mut m = create("treasure", kind, &[("shape/variation", 0.0), ("space/amount", 0.0), ("layer/sparkle", 0.0), ("layer/percussion", 0.0)]);
            m.set_input_by_name("combo", c as f32 / 16.0);
            let x = fire(m.as_mut());
            let centre = pitch_centroid(&x, 0.0, (x.len() as f32 / SR).min(2.0));
            if c == 0 {
                base = centre;
            } else {
                // c scale steps up: 1-2 semitones each.
                let up = centre - base;
                println!("{kind} combo {c}: +{up:.2} semitones");
                assert!((0.9 * c as f32..=2.1 * c as f32).contains(&up), "{kind} combo {c}: {up:.2}");
            }
        }
    }
}

#[test]
fn pickups_vary_between_triggers_and_variants() {
    for kind in jungle_kit::TREASURE_NAMES {
        let mut m = create("treasure", kind, &[]);
        let a = fire(m.as_mut());
        let b = fire(m.as_mut());
        assert!(a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 1e-3), "{kind}: each trigger varies");
        let n = jungle_kit::TREASURE[jungle_kit::TREASURE_NAMES.iter().position(|n| *n == kind).unwrap()].len();
        if n > 1 {
            let mut v = create("treasure", kind, &[("shape/variation", 0.0)]);
            let a = fire(v.as_mut());
            let mut w = create("treasure", kind, &[("shape/variation", 0.0)]);
            w.set_input_by_name("variant", 0.99);
            let b = fire(w.as_mut());
            assert!(a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 1e-2), "{kind}: variants differ");
        }
        // No variation is no variation.
        let mut v = create("treasure", kind, &[("shape/variation", 0.0)]);
        let a = fire(v.as_mut());
        let b = fire(v.as_mut());
        assert!(a == b, "{kind}: variation 0 repeats exactly");
    }
}

#[test]
fn pitch_ratio_transposes() {
    let ratio = (3.0f32 / 12.0).exp2();
    for (name, preset) in [("treasure", "Coin"), ("jungle_sting", "Checkpoint"), ("jungle_ui", "Select")] {
        let params = [("shape/variation", 0.0), ("space/amount", 0.0), ("layer/percussion", 0.0), ("layer/sparkle", 0.0)];
        let mut a = create(name, preset, &params);
        let mut b = create(name, preset, &params);
        assert!(b.transposes());
        b.set_pitch_ratio(ratio);
        let (x, y) = (fire(a.as_mut()), fire(b.as_mut()));
        let secs = (x.len() as f32 / SR - 0.5).clamp(0.3, 1.5);
        let share = moved_by(&melody(&x, secs), &melody(&y, secs), 3);
        println!("{name}/{preset}: {:.0} % of the notes 3 semitones up", 100.0 * share);
        assert!(share >= 0.75, "{name}/{preset}: {share:.2}");
    }
}

#[test]
fn everything_is_bounded_click_free_real_time_and_ends_silent() {
    for name in GENS {
        let mut m = generators::create(name, SR).unwrap();
        for preset in 0..m.desc().presets.len() {
            m.load_preset(preset);
            for i in 0..m.desc().inputs.len() {
                m.set_input(i, 0.6);
            }
            m.set_input_by_name("distance", 0.1);
            let label = format!("{name}/{}", m.desc().presets[preset].name);
            let t = std::time::Instant::now();
            let mut x = Vec::new();
            for _ in 0..3 {
                x.extend(fire(m.as_mut()));
            }
            let speed = (x.len() as f32 / SR) / t.elapsed().as_secs_f32();
            let p = x.iter().fold(0.0f32, |a, s| a.max(s.abs()));
            assert!(x.iter().all(|s| s.is_finite()) && p <= 1.0 && p > 0.01, "{label}: peak {p}");
            assert!(m.is_finished(), "{label} still sounding after its length");
            let tail = &x[x.len() - (0.05 * SR) as usize..];
            assert!(tail.iter().all(|v| v.abs() < 1e-3), "{label} ends abruptly");
            let mut quiet = 0usize;
            let mut worst = 0.0f32;
            for w in x.windows(2) {
                if w[0].abs() < 1e-5 {
                    quiet += 1;
                } else {
                    if quiet > 96 {
                        worst = worst.max(w[1].abs() / p);
                    }
                    quiet = 0;
                }
            }
            println!("{label:<30} peak {p:.2} onset step {worst:.4} {speed:.0}x real time");
            assert!(worst < 0.05, "{label}: starts with a step of {worst:.3}");
            assert!(speed > 20.0, "{label}: only {speed:.0}x real time");
        }
    }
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
        let ms = seg.iter().map(|v| v * v).sum::<f64>() / w as f64;
        best = best.max(-0.691 + 10.0 * (ms + 1e-20).log10());
        i += hop;
    }
    best as f32
}

#[test]
fn levels_sit_with_the_ui_kit() {
    // The ui kit's coin and fanfare measure -21 and -19 LUFS (momentary max), its click -31.
    for (name, range) in [("treasure", -20.5..-17.0), ("jungle_sting", -19.5..-16.0)] {
        let kinds = if name == "treasure" { &jungle_kit::TREASURE_NAMES[..] } else { &jungle_kit::STING_NAMES[..] };
        for kind in kinds {
            let mut m = create(name, kind, &[("shape/variation", 0.0)]);
            let l = momentary_max(&fire(m.as_mut()));
            println!("{name}/{kind:<16} {l:.1} LUFS");
            assert!(range.contains(&l), "{name}/{kind}: {l:.1} LUFS");
        }
    }
    for (kind, want) in [("Move", -28.0), ("Select", -24.0), ("Back", -25.0), ("Pause", -22.0)] {
        let mut m = create("jungle_ui", kind, &[("shape/variation", 0.0)]);
        let l = momentary_max(&fire(m.as_mut()));
        println!("jungle_ui/{kind:<8} {l:.1} LUFS");
        assert!((l - want).abs() < 1.5, "jungle_ui/{kind}: {l:.1} LUFS");
    }
}
