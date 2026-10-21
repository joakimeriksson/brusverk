//! `jungle_music`: the music itself (scale, tempo, form, how it follows the game) checked on its
//! note log and its audio, its instruments checked against the CC0 recordings they were tuned
//! to (`target/refs/jungle_music/SOURCES.tsv`), and the usual: bounded, click-free, stereo,
//! cheap. Run with `cargo test --release`.

use brusverk_core::generators::music::composer::{Inst, Layer, MODES};
use brusverk_core::generators::music::instruments::render_note;
use brusverk_core::generators::music::{JungleMusic, NoteRec};
use brusverk_core::render::rms;
use brusverk_core::{Model, Native};

const SR: f32 = 48000.0;

fn model(preset: &str, sets: &[(&str, f32)]) -> Native<JungleMusic> {
    let mut m = Native::<JungleMusic>::new(SR);
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    for (k, v) in sets {
        assert!(m.set_input_by_name(k, *v) || m.set_param_by_name(k, *v), "no input or param {k}");
    }
    m.snap();
    m
}

fn render_stereo(m: &mut dyn Model, secs: f32) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        m.render_stereo(a, b);
    }
    (l, r)
}

fn render(m: &mut dyn Model, secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; (secs * SR) as usize];
    for c in out.chunks_mut(512) {
        m.render_mono(c);
    }
    out
}

/// Render `secs` in 1 s pieces and return every note logged (the log is a ring).
fn notes_over(m: &mut Native<JungleMusic>, secs: f32) -> Vec<NoteRec> {
    let mut all: Vec<NoteRec> = Vec::new();
    let mut seen = m.generator().note_count();
    for _ in 0..secs.ceil() as usize {
        render_stereo(m, 1.0);
        let total = m.generator().note_count();
        let log = m.generator().notes();
        let new = (total - seen) as usize;
        all.extend_from_slice(&log[log.len() - new..]);
        seen = total;
    }
    all
}

fn pitched(n: &[NoteRec]) -> impl Iterator<Item = &NoteRec> {
    n.iter().filter(|n| n.inst.pitched())
}

/// Notes per second that a listener hears as separate events (no pad or drone).
fn note_rate(n: &[NoteRec], secs: f32) -> f32 {
    n.iter().filter(|n| !matches!(n.inst, Inst::Pad | Inst::Drone)).count() as f32 / secs
}

// ---- analysis ----

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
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
        let ang = -core::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Magnitude spectrum (n/2 bins over 0..SR/2) of a Hann frame of `win` samples at `pos`.
fn spectrum(x: &[f32], pos: usize, win: usize, n: usize) -> Vec<f32> {
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    for i in 0..win.min(x.len() - pos) {
        let w = 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / win as f32).cos();
        re[i] = x[pos + i] * w;
    }
    fft(&mut re, &mut im);
    (0..n / 2).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).collect()
}

/// The strongest peak between `lo` and `hi` Hz (parabolic interpolation), and its level.
fn peak_hz(m: &[f32], n: usize, lo: f32, hi: f32) -> (f32, f32) {
    let bin = SR / n as f32;
    let (k0, k1) = ((lo / bin) as usize, (hi / bin) as usize);
    let k = (k0.max(1)..=k1.min(m.len() - 2)).max_by(|a, b| m[*a].total_cmp(&m[*b])).unwrap();
    let (a, b, c) = (m[k - 1].max(1e-12).ln(), m[k].max(1e-12).ln(), m[k + 1].max(1e-12).ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    ((k as f32 + d) * bin, m[k])
}

/// Onset strength (positive spectral flux, 512-sample hops).
fn onset_envelope(x: &[f32]) -> Vec<f32> {
    let (hop, win, n) = (512, 1024, 1024);
    let mut prev = vec![0.0f32; n / 2];
    let mut out = Vec::new();
    let mut pos = 0;
    while pos + win <= x.len() {
        let m: Vec<f32> = spectrum(x, pos, win, n).iter().map(|v| (1.0 + 1000.0 * v).ln()).collect();
        out.push(m.iter().zip(&prev).map(|(a, b)| (a - b).max(0.0)).sum());
        prev = m;
        pos += hop;
    }
    let mean = out.iter().sum::<f32>() / out.len() as f32;
    out.iter().map(|v| v - mean).collect()
}

/// The beat period (s) from the onsets' autocorrelation: the strongest lag between 0.35 and
/// 0.85 s (a beat at 70-170 BPM), refined between lags.
fn beat_period(x: &[f32]) -> f32 {
    let e = onset_envelope(x);
    let dt = 512.0 / SR;
    let ac = |lag: usize| -> f32 { e.iter().zip(&e[lag..]).map(|(a, b)| a * b).sum::<f32>() / (e.len() - lag) as f32 };
    let (l0, l1) = ((0.35 / dt) as usize, (0.85 / dt) as usize);
    let best = (l0..=l1).max_by(|a, b| ac(*a).total_cmp(&ac(*b))).unwrap();
    let (a, b, c) = (ac(best - 1), ac(best), ac(best + 1));
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (best as f32 + d) * dt
}

/// Integrated loudness (ITU-R BS.1770: K-weighting, 400 ms blocks, gated) of a stereo signal.
fn lufs(l: &[f32], r: &[f32]) -> f32 {
    fn k_weight(x: &[f32]) -> Vec<f64> {
        let stages: [([f64; 3], [f64; 3]); 2] = [
            ([1.535_124_859_586_97, -2.691_696_189_406_38, 1.198_392_810_852_85], [1.0, -1.690_659_293_182_41, 0.732_480_774_215_85]),
            ([1.0, -2.0, 1.0], [1.0, -1.990_047_454_833_98, 0.990_072_250_366_21]),
        ];
        let mut y: Vec<f64> = x.iter().map(|v| *v as f64).collect();
        for (b, a) in stages {
            let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
            for v in y.iter_mut() {
                let x0 = *v;
                let y0 = b[0] * x0 + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2;
                (x2, x1, y2, y1) = (x1, x0, y1, y0);
                *v = y0;
            }
        }
        y
    }
    let (kl, kr) = (k_weight(l), k_weight(r));
    let (block, hop) = ((0.4 * SR) as usize, (0.1 * SR) as usize);
    let mut z = Vec::new();
    let mut pos = 0;
    while pos + block <= kl.len() {
        let ms = |k: &[f64]| k[pos..pos + block].iter().map(|v| v * v).sum::<f64>() / block as f64;
        z.push(ms(&kl) + ms(&kr));
        pos += hop;
    }
    let loud = |z: f64| -0.691 + 10.0 * z.log10();
    let abs: Vec<f64> = z.iter().copied().filter(|v| loud(*v) > -70.0).collect();
    let rel = loud(abs.iter().sum::<f64>() / abs.len() as f64) - 10.0;
    let gated: Vec<f64> = abs.into_iter().filter(|v| loud(*v) > rel).collect();
    loud(gated.iter().sum::<f64>() / gated.len() as f64) as f32
}

// ---- the music ----

#[test]
fn notes_stay_in_the_scale_and_key() {
    let cases: [(&str, &[(&str, f32)]); 7] = [
        ("Explore", &[]),
        ("Chase", &[]),
        ("Night", &[]),
        ("Temple", &[]),
        ("Cave", &[]),
        ("Title", &[]),
        ("Explore", &[("music/key", 2.0), ("music/seed", 42.0), ("intensity", 0.6), ("danger", 0.45)]),
    ];
    for (preset, sets) in cases {
        let mut m = model(preset, sets);
        let key = m.param(m.desc().param_index("music/key").unwrap()) as u8;
        let notes = notes_over(&mut m, 40.0);
        let mut n = 0;
        for note in pitched(&notes) {
            assert_eq!(note.key, key, "{preset}: key");
            let pc = (note.midi as i32 - note.key as i32).rem_euclid(12) as u8;
            assert!(MODES[note.mode as usize].contains(&pc), "{preset}: {:?} {} is outside mode {}", note.inst, note.midi, note.mode);
            n += 1;
        }
        println!("{preset} {sets:?}: {n} pitched notes, all in the scale");
        // Caves are minimal on purpose.
        assert!(n > if preset == "Cave" { 50 } else { 100 }, "{preset}: only {n} notes");
    }
}

#[test]
fn the_same_seed_gives_the_same_music() {
    let run = |seed: f32| {
        let mut m = model("Explore", &[("music/seed", seed), ("intensity", 0.5)]);
        let notes = notes_over(&mut m, 30.0);
        let audio = render(&mut m, 2.0);
        (notes, audio)
    };
    let (a, x) = run(5.0);
    let (b, y) = run(5.0);
    assert_eq!(a, b, "same seed, same notes");
    assert!(x == y, "same seed, same audio");
    let (c, _) = run(6.0);
    let lead = |n: &[NoteRec]| n.iter().filter(|n| n.layer == Layer::Lead).map(|n| (n.step, n.midi)).collect::<Vec<_>>();
    assert_ne!(lead(&a), lead(&c), "another seed, another tune");
}

#[test]
fn tempo_follows_the_tempo_param() {
    let mut periods = Vec::new();
    for bpm in [92.0, 120.0] {
        let mut m = model("Explore", &[("music/tempo_bpm", bpm), ("intensity", 0.5)]);
        let x = render(&mut m, 30.0);
        let p = beat_period(&x);
        let heard = 60.0 / p;
        println!("tempo {bpm}: beat heard every {p:.3} s = {heard:.1} BPM");
        assert!((heard / bpm - 1.0).abs() < 0.03, "set {bpm} BPM, heard {heard:.1}");
        periods.push(p);
    }
    // And a chase pushes it up by `music/chase_tempo`, gliding there.
    let mut m = model("Chase", &[("intensity", 1.0)]);
    render(&mut m, 8.0);
    let bpm = m.generator().tempo_bpm();
    println!("chase: {bpm:.1} BPM");
    assert!(bpm > 104.0 * 1.25 && bpm <= 104.0 * 1.3 + 0.1, "{bpm}");
}

#[test]
fn intensity_raises_onset_density_and_low_end() {
    let measure = |intensity: f32| {
        let mut m = model("Explore", &[("intensity", intensity)]);
        let notes = notes_over(&mut m, 30.0);
        let x = render(&mut m, 20.0);
        // Low band: below 150 Hz, as a share of the whole.
        let n = 8192;
        let (mut low, mut all) = (0.0f32, 0.0f32);
        let mut pos = 0;
        while pos + n <= x.len() {
            let s = spectrum(&x, pos, n, n);
            for (k, v) in s.iter().enumerate() {
                let e = v * v;
                all += e;
                if (k as f32 * SR / n as f32) < 150.0 {
                    low += e;
                }
            }
            pos += n;
        }
        (note_rate(&notes, 30.0), low / all)
    };
    let (calm_rate, calm_low) = measure(0.1);
    let (active_rate, active_low) = measure(0.5);
    let (chase_rate, chase_low) = measure(0.95);
    println!("notes/s: calm {calm_rate:.1}, active {active_rate:.1}, chase {chase_rate:.1}; low share {calm_low:.3} {active_low:.3} {chase_low:.3}");
    assert!(active_rate > 1.5 * calm_rate && chase_rate > 1.3 * active_rate);
    // The bass, log drums and hand drum come in with the groove (a chase adds as much on top).
    assert!(active_low > 0.08 && active_low > 10.0 * calm_low && chase_low > 10.0 * calm_low);
}

#[test]
fn danger_turns_the_harmony_minor() {
    // Minor colour: the flat second, third and sixth above the tonic.
    let share = |danger: f32| {
        let mut m = model("Explore", &[("intensity", 0.5), ("danger", danger)]);
        let notes = notes_over(&mut m, 40.0);
        let p: Vec<_> = pitched(&notes).collect();
        let minor = p.iter().filter(|n| matches!((n.midi as i32 - n.key as i32).rem_euclid(12), 1 | 3 | 8)).count();
        minor as f32 / p.len() as f32
    };
    let (safe, tense, danger) = (share(0.0), share(0.5), share(1.0));
    println!("minor-colour notes: safe {safe:.2}, tense {tense:.2}, danger {danger:.2}");
    // Day modes have none; tense is Dorian (only its third is minor); danger is Phrygian.
    assert!(safe < 0.02);
    assert!(tense > 0.04);
    assert!(danger > 0.25 && danger > 2.0 * tense);
    // And the drone comes in.
    let mut m = model("Explore", &[("danger", 1.0)]);
    assert!(notes_over(&mut m, 10.0).iter().any(|n| n.inst == Inst::Drone));
}

#[test]
fn night_is_quieter_and_sparser() {
    let measure = |t: f32| {
        let mut m = model("Explore", &[("time_of_day", t)]);
        let notes = notes_over(&mut m, 30.0);
        let (l, r) = render_stereo(&mut m, 30.0);
        (note_rate(&notes, 30.0), lufs(&l, &r))
    };
    let (day_rate, day_lufs) = measure(0.5);
    let (night_rate, night_lufs) = measure(0.02);
    println!("day {day_rate:.1} notes/s {day_lufs:.1} LUFS; night {night_rate:.1} notes/s {night_lufs:.1} LUFS");
    assert!(night_rate < 0.75 * day_rate);
    assert!(night_lufs < day_lufs - 2.0);
}

#[test]
fn explore_sits_under_the_sound_effects() {
    let mut m = model("Explore", &[]);
    let (l, r) = render_stereo(&mut m, 40.0);
    let loud = lufs(&l, &r);
    println!("Explore: {loud:.1} LUFS");
    assert!((loud + 16.0).abs() < 1.5, "{loud} LUFS");
}

#[test]
fn changes_land_on_bar_boundaries() {
    // A fresh instance starts on a downbeat.
    let mut m = model("Explore", &[("intensity", 0.1)]);
    let x = render(&mut m, 0.02);
    assert!(x.iter().take(480).any(|s| s.abs() > 1e-4), "sound from the first downbeat");
    let first = m.generator().notes()[0];
    assert_eq!((first.sample, first.step), (0, 0));

    // The game jumps mid-bar: intensity up, danger, then intensity down.
    let mut notes = notes_over(&mut m, 7.0);
    render(&mut m, 0.37);
    m.set_input_by_name("intensity", 1.0);
    let t_up = (7.37 * SR) as u64;
    notes.extend(notes_over(&mut m, 12.0));
    m.set_input_by_name("danger", 1.0);
    notes.extend(notes_over(&mut m, 9.0));
    m.set_input_by_name("intensity", 0.0);
    m.set_input_by_name("danger", 0.0);
    notes.extend(notes_over(&mut m, 25.0));
    let changes = m.generator().changes();
    assert!(changes.len() >= 3, "{changes:?}");
    // Each change takes effect at the start of a bar: its first notes are its downbeat.
    let bar_samples: Vec<u64> = {
        let mut v: Vec<u64> = notes.iter().filter(|n| n.step % 16 == 0 && n.inst == Inst::Pad).map(|n| n.sample).collect();
        v.dedup();
        v
    };
    for c in &changes {
        assert_eq!(c.step % 16, 0, "change mid-bar: {c:?}");
        assert!(bar_samples.contains(&c.sample), "change not on a downbeat: {c:?}");
        println!("change at {:.2} s, bar {} -> tier {} danger {}", c.sample as f32 / SR, c.step / 16, c.arrangement.tier, c.arrangement.danger);
    }
    // The chase came on the first bar after the inputs settled (within two bars), the bass
    // with it and not before.
    let up = changes.iter().find(|c| c.arrangement.tier == 2).unwrap();
    let bar = 60.0 / 104.0 * 4.0 * SR;
    assert!(up.sample > t_up && (up.sample - t_up) as f32 <= 2.0 * bar, "chase at {}", up.sample);
    let first_bass = notes.iter().find(|n| n.inst == Inst::Bass).unwrap();
    assert!(first_bass.sample >= up.sample || notes.iter().any(|n| n.inst == Inst::Bass && n.sample < t_up), "bass before its bar");
    // Calming down waits for the phrase (4 bars).
    let down = changes.iter().rev().find(|c| c.arrangement.tier == 0).unwrap();
    assert_eq!(down.step % 64, 0, "calming mid-phrase: {down:?}");
    // No note jumps: every note starts at or after its own step's grid time.
    for w in notes.windows(2) {
        assert!(w[1].sample >= w[0].sample);
    }
}

#[test]
fn motifs_recur() {
    let mut m = model("Explore", &[("intensity", 0.5)]);
    let notes = notes_over(&mut m, 150.0);
    // The melody as one pitch per 16th step (0 = rest).
    let steps = notes.iter().map(|n| n.step).max().unwrap() as usize + 1;
    let mut seq = vec![0u8; steps];
    for n in notes.iter().filter(|n| n.layer == Layer::Lead) {
        seq[n.step as usize] = n.midi;
    }
    // Share of melody notes that come back at the same place `lag` steps later.
    let recur = |lag: usize| {
        let (mut hit, mut total) = (0, 0);
        for i in 0..steps - lag {
            if seq[i] > 0 {
                total += 1;
                if seq[i + lag] == seq[i] {
                    hit += 1;
                }
            }
        }
        hit as f32 / total as f32
    };
    let phrase = recur(64);
    let section = recur(256);
    let off = [24, 40, 88, 100, 136].iter().map(|l| recur(*l)).fold(0.0f32, f32::max);
    println!("melody recurs: {phrase:.2} a phrase later, {section:.2} a section later; at other lags at most {off:.2}");
    // A phrase later the theme comes back (A A B A), a section later too unless the chords
    // moved on (every other section); at lags that are not phrases nothing does.
    assert!(phrase > 0.35 && section > 0.35, "too little repetition: {phrase} {section}");
    assert!(phrase > 4.0 * off && section > 4.0 * off, "repetition is not structural: {off}");
    // Call and response: marimba and flute take turns.
    let lead: Vec<_> = notes.iter().filter(|n| n.layer == Layer::Lead).collect();
    let calls = lead.iter().filter(|n| n.inst == Inst::Marimba && (n.step / 16) % 4 < 2).count();
    let answers = lead.iter().filter(|n| n.inst == Inst::Flute && (n.step / 16) % 4 >= 2).count();
    assert_eq!(calls + answers, lead.len());
    assert!(calls > 20 && answers > 20);
}

// ---- the instruments ----

/// Partials of a struck note: the strongest peak in each band, as ratios to the first.
fn partial_ratios(inst: Inst, midi: f32, bands: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let x = render_note(inst, midi, 0.9, 2.0, SR);
    let n = 16384;
    let m = spectrum(&x, 0, 8192, n);
    let (f0, a0) = peak_hz(&m, n, bands[0].0, bands[0].1);
    bands[1..]
        .iter()
        .map(|&(lo, hi)| {
            let (f, a) = peak_hz(&m, n, lo, hi);
            (f / f0, 20.0 * (a / a0).log10())
        })
        .collect()
}

#[test]
fn marimba_kalimba_and_log_drum_overtones() {
    // Marimba G3 (sgossner's G3: 1 : 4.02 : 10.14): a tuned bar.
    let hz = 196.0;
    let r = partial_ratios(Inst::Marimba, 55.0, &[(150.0, 250.0), (3.5 * hz, 4.5 * hz), (9.0 * hz, 11.0 * hz)]);
    println!("marimba: {r:?}");
    assert!((r[0].0 - 4.0).abs() < 0.08 && (r[1].0 - 10.1).abs() < 0.2, "{r:?}");
    assert!(r[0].1 > -25.0 && r[1].1 > -35.0, "overtones too weak {r:?}");
    // Kalimba G5 (hollandm 6.82, nemaavla 6.44): the tine's inharmonic second mode.
    let hz = 784.0;
    let r = partial_ratios(Inst::Kalimba, 79.0, &[(700.0, 900.0), (5.5 * hz, 7.5 * hz)]);
    println!("kalimba: {r:?}");
    assert!(r[0].0 > 6.3 && r[0].0 < 6.9 && (r[0].0 - r[0].0.round()).abs() > 0.3, "{r:?}");
    assert!(r[0].1 > -35.0 && r[0].1 < 0.0, "{r:?}");
    // Log drum: hollow wood with a mode at 3.2x (the temple block's 3.21x), on two tongues a
    // fifth apart.
    let r = partial_ratios(Inst::LogLow, 55.0, &[(150.0, 250.0), (2.8 * 196.0, 3.6 * 196.0)]);
    println!("log drum: {r:?}");
    assert!((r[0].0 - 3.2).abs() < 0.08 && r[0].1 > -25.0, "{r:?}");
    let mut m = model("Chase", &[]);
    let notes = notes_over(&mut m, 20.0);
    let low: Vec<u8> = notes.iter().filter(|n| n.inst == Inst::LogLow).map(|n| n.midi).collect();
    let high: Vec<u8> = notes.iter().filter(|n| n.inst == Inst::LogHigh).map(|n| n.midi).collect();
    assert!(!low.is_empty() && !high.is_empty());
    assert!(low.iter().all(|m| *m == low[0]) && high.iter().all(|m| *m == high[0]), "two fixed pitches");
    assert_eq!(high[0] - low[0], 7, "a fifth apart");
}

#[test]
fn flute_is_nearly_pure_and_breathy() {
    // The low bamboo flute (PanPiper5): 2nd harmonic -9 dB, 3rd -23, 4th -36.
    let x = render_note(Inst::Flute, 55.0, 0.7, 3.0, SR);
    let n = 16384;
    let m = spectrum(&x, (1.0 * SR) as usize, 8192, n);
    let (f0, a0) = peak_hz(&m, n, 150.0, 250.0);
    let db = |k: f32| 20.0 * (peak_hz(&m, n, k * f0 - 20.0, k * f0 + 20.0).1 / a0).log10();
    let (h2, h3, h4) = (db(2.0), db(3.0), db(4.0));
    println!("flute: h2 {h2:.1} h3 {h3:.1} h4 {h4:.1} dB");
    assert!((h2 + 9.0).abs() < 3.0 && (h3 + 23.0).abs() < 4.0 && (h4 + 36.0).abs() < 5.0);
    // Breath: noise between the harmonics, well below the tone.
    let (gap, _) = (0..20).map(|i| m[((1.5 * f0 + i as f32) * n as f32 / SR) as usize]).fold((0.0f32, 0), |(s, c), v| (s + v, c + 1));
    let breath = 20.0 * (gap / 20.0 / a0).log10();
    println!("breath between harmonics: {breath:.1} dB");
    assert!(breath > -75.0 && breath < -30.0);
}

// ---- bounded, click-free, stereo, cheap ----

#[test]
fn bounded_click_free_stereo_and_real_time() {
    let presets = ["Explore", "Chase", "Night", "Temple", "Cave", "Title"];
    for p in presets {
        for corner in [0.0, 1.0] {
            let mut m = model(p, &[]);
            for i in 0..4 {
                m.set_input(i, corner);
            }
            m.snap();
            let (l, r) = render_stereo(&mut m, 12.0);
            let peak = l.iter().chain(&r).fold(0.0f32, |a, s| a.max(s.abs()));
            assert!(l.iter().chain(&r).all(|s| s.is_finite()) && peak <= 1.0, "{p} {corner}: peak {peak}");
            let diff: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
            let side = rms(&diff) / rms(&l).max(1e-9);
            let slope: Vec<f32> = l.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            let typical = rms(&slope);
            let worst = slope.iter().cloned().fold(0.0, f32::max);
            println!("{p} at {corner}: peak {peak:.2}, side/left {side:.2}, worst step {:.1}x rms step", worst / typical);
            assert!(side > 0.05, "{p}: stereo");
            assert!(worst < 25.0 * typical, "{p} {corner}: a click: {worst} vs {typical}");
        }
    }
    // Inputs thrown around at random, every 30 ms: still bounded.
    let mut m = model("Explore", &[]);
    let mut rng = brusverk_core::math::Rng::new(3);
    for _ in 0..400 {
        for i in 0..4 {
            m.set_input(i, rng.next_f32());
        }
        let (l, r) = render_stereo(&mut m, 0.03);
        assert!(l.iter().chain(&r).all(|s| s.is_finite() && s.abs() <= 1.0));
    }
    // Peak load: a chase, in danger, underground.
    let mut m = model("Chase", &[("intensity", 1.0), ("danger", 1.0), ("underground", 1.0)]);
    let start = std::time::Instant::now();
    render_stereo(&mut m, 20.0);
    let speed = 20.0 / start.elapsed().as_secs_f32();
    println!("peak load: {speed:.0}x real time");
    assert!(speed > 20.0, "{speed}x real time");
}

#[test]
fn width_zero_is_mono() {
    let mut m = model("Chase", &[("space/width", 0.0), ("danger", 0.6), ("underground", 1.0)]);
    let (l, r) = render_stereo(&mut m, 8.0);
    assert!(l == r);
    let mut q = model("Chase", &[("space/width", 0.0), ("danger", 0.6), ("underground", 1.0)]);
    assert!(render(&mut q, 8.0) == l, "mono render = stereo at width 0");
    let mut silent = model("Explore", &[]);
    for p in ["mix/perc", "mix/bass", "mix/harmony", "mix/lead", "mix/pad"] {
        silent.set_param_by_name(p, 0.0);
    }
    assert!(rms(&render(&mut silent, 6.0)) < 1e-6);
}
