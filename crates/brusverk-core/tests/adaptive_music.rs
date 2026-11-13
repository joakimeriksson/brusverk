//! The adaptive music styles (`cozy_music`, `explore_music`, `action_music`, `fantasy_music`,
//! `title_music`, `chip_music`): the music checked on its note log (key and mode, form, motifs
//! that return, voice leading, changes on bar and phrase boundaries, stings on the beat and in
//! key), the loudness against `jungle_music`'s, and the new instruments against the CC0
//! recordings they were tuned to (`target/refs/music/SOURCES.tsv`; numbers in the comments).
//! Run with `cargo test --release`.

use brusverk_core::generators::music::adaptive::{Music, NoteRec, Role, Style};
use brusverk_core::generators::music::band::{render_note, Ins};
use brusverk_core::generators::music::styles::{Action, Chip, Cozy, Explore, Fantasy, Title};
use brusverk_core::generators::music::theory::{degree_semis, MODES};
use brusverk_core::{Model, Native};

const SR: f32 = 48000.0;

fn model<S: Style>(preset: &str, sets: &[(&str, f32)]) -> Native<Music<S>> {
    let mut m = Native::<Music<S>>::new(SR);
    let i = m
        .desc()
        .preset_index(preset)
        .unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    for (k, v) in sets {
        assert!(
            m.set_input_by_name(k, *v) || m.set_param_by_name(k, *v),
            "no input or param {k}"
        );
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

/// Render `secs` in 1 s pieces and return every note logged.
fn notes_over<S: Style>(m: &mut Native<Music<S>>, secs: f32) -> Vec<NoteRec> {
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

fn lufs(l: &[f32], r: &[f32]) -> f32 {
    fn k_weight(x: &[f32]) -> Vec<f64> {
        let stages: [([f64; 3], [f64; 3]); 2] = [
            (
                [
                    1.535_124_859_586_97,
                    -2.691_696_189_406_38,
                    1.198_392_810_852_85,
                ],
                [1.0, -1.690_659_293_182_41, 0.732_480_774_215_85],
            ),
            (
                [1.0, -2.0, 1.0],
                [1.0, -1.990_047_454_833_98, 0.990_072_250_366_21],
            ),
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

fn pitched(n: &[NoteRec]) -> impl Iterator<Item = &NoteRec> {
    n.iter().filter(|n| n.ins.pitched() && n.ins != Ins::Drone)
}

fn in_mode(n: &NoteRec) -> bool {
    let pc = (n.midi as i32 - n.key as i32).rem_euclid(12) as u8;
    MODES[n.mode as usize].contains(&pc)
}

// ---- the music ----

fn check_key<S: Style>(preset: &str, sets: &[(&str, f32)], secs: f32) {
    let mut m = model::<S>(preset, sets);
    let key = m.param(m.desc().param_index("music/key").unwrap()) as u8;
    let notes = notes_over(&mut m, secs);
    let mut n = 0;
    for note in pitched(&notes) {
        assert_eq!(note.key, key, "{} {preset}: key", S::NAME);
        assert!(
            in_mode(note),
            "{} {preset} {sets:?}: {:?} {} is outside mode {}",
            S::NAME,
            note.ins,
            note.midi,
            note.mode
        );
        n += 1;
    }
    println!(
        "{} {preset} {sets:?}: {n} pitched notes, all in the key and mode",
        S::NAME
    );
    assert!(n > 60, "{} {preset}: only {n} notes", S::NAME);
}

#[test]
fn every_style_stays_in_its_key_and_mode() {
    for (p, s) in [
        ("Morning", &[][..]),
        ("Day", &[]),
        ("Evening", &[("danger", 0.8)]),
        ("Night", &[("mood", 0.1)]),
        ("Indoors", &[("intensity", 1.0)]),
    ] {
        check_key::<Cozy>(p, s, 30.0);
    }
    for (p, s) in [
        ("Meadow", &[][..]),
        ("Wonder", &[("mood", 1.0)]),
        ("Cave", &[("danger", 1.0)]),
    ] {
        check_key::<Explore>(p, s, 30.0);
    }
    for (p, s) in [
        ("Tension", &[][..]),
        ("Boss", &[]),
        ("Heroic", &[("intensity", 0.4)]),
    ] {
        check_key::<Action>(p, s, 30.0);
    }
    for (p, s) in [
        ("Overworld", &[][..]),
        ("Dungeon", &[]),
        ("Journey", &[("danger", 0.9)]),
    ] {
        check_key::<Fantasy>(p, s, 30.0);
    }
    for (p, s) in [("Title", &[][..]), ("Epic title", &[])] {
        check_key::<Title>(p, s, 30.0);
    }
    for (p, s) in [("Overworld", &[][..]), ("Boss", &[])] {
        check_key::<Chip>(p, s, 30.0);
    }
}

#[test]
fn the_same_seed_gives_the_same_music_and_variation_another_tune() {
    let run = |sets: &[(&str, f32)]| {
        let mut m = model::<Cozy>("Day", sets);
        let notes = notes_over(&mut m, 25.0);
        let (l, _) = render_stereo(&mut m, 2.0);
        (notes, l)
    };
    let (a, x) = run(&[("music/seed", 5.0)]);
    let (b, y) = run(&[("music/seed", 5.0)]);
    assert_eq!(a, b, "same seed, same notes");
    assert!(x == y, "same seed, same audio");
    let lead = |n: &[NoteRec]| {
        n.iter()
            .filter(|n| n.role == Role::Lead)
            .map(|n| (n.step, n.midi))
            .collect::<Vec<_>>()
    };
    let (c, _) = run(&[("music/seed", 5.0), ("variation", 0.5)]);
    assert_ne!(lead(&a), lead(&c), "another variation, another tune");
}

/// The melody as one pitch per step (0 = rest).
fn melody(notes: &[NoteRec]) -> Vec<u8> {
    let steps = notes.iter().map(|n| n.step).max().unwrap_or(0) as usize + 1;
    let mut seq = vec![0u8; steps];
    for n in notes.iter().filter(|n| n.role == Role::Lead) {
        seq[n.step as usize] = n.midi;
    }
    seq
}

#[test]
fn themes_return_with_the_phrase_and_the_line_moves_by_step() {
    fn check<S: Style>(preset: &str, bar: usize) {
        let mut m = model::<S>(preset, &[("energy", 0.5)]);
        let notes = notes_over(&mut m, 120.0);
        let seq = melody(&notes);
        // A phrase is 4 bars: the A theme's first two bars come back in the next A phrase.
        let recur = |lag: usize| {
            let (mut hit, mut total) = (0, 0);
            for i in 0..seq.len().saturating_sub(lag) {
                if seq[i] > 0 {
                    total += 1;
                    if seq[i + lag] == seq[i] {
                        hit += 1;
                    }
                }
            }
            hit as f32 / total.max(1) as f32
        };
        let phrase = recur(4 * bar);
        let section = recur(16 * bar);
        let off = [3, 5, 7]
            .iter()
            .map(|b| recur(b * bar + bar / 4))
            .fold(0.0f32, f32::max);
        // Steps between consecutive lead notes, in semitones.
        let lead: Vec<i32> = notes
            .iter()
            .filter(|n| n.role == Role::Lead)
            .map(|n| n.midi as i32)
            .collect();
        let ints: Vec<i32> = lead.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        let steps = ints.iter().filter(|i| **i <= 2).count() as f32 / ints.len() as f32;
        let near = ints.iter().filter(|i| **i <= 4).count() as f32 / ints.len() as f32;
        let leaps = ints.iter().filter(|i| **i > 12).count();
        println!("{} {preset}: recurs {phrase:.2} a phrase on, {section:.2} a section on (off-grid at most {off:.2}); {:.0} % steps, {leaps} leaps over an octave", S::NAME, 100.0 * steps);
        // A A' B A': the A theme's opening returns a phrase on in half the phrases, the whole
        // section returns a section on.
        assert!(
            phrase > 0.2 && section > 0.5,
            "{}: too little repetition",
            S::NAME
        );
        assert!(
            phrase > 1.8 * off && section > 3.0 * off,
            "{}: repetition is not structural",
            S::NAME
        );
        // Mostly steps and thirds (a calm line moves through chord tones more).
        assert!(
            steps > 0.35 && near > 0.7,
            "{}: the line jumps around ({near})",
            S::NAME
        );
        assert_eq!(leaps, 0, "{}: leaps over an octave", S::NAME);
    }
    check::<Cozy>("Day", 16);
    check::<Explore>("Meadow", 16);
    check::<Fantasy>("Overworld", 12);
    check::<Title>("Title", 16);
    check::<Chip>("Overworld", 16);
}

#[test]
fn melody_on_the_beat_agrees_with_the_bass() {
    // The lead on a downbeat sounds a chord tone over the bass: a unison, third, fifth or sixth
    // above it (or a fourth, the fifth of a chord in inversion), almost never a second or a
    // tritone.
    fn check<S: Style>(preset: &str) {
        let mut m = model::<S>(preset, &[("intensity", 0.6)]);
        let notes = notes_over(&mut m, 60.0);
        let (mut ok, mut total) = (0, 0);
        for n in notes
            .iter()
            .filter(|n| n.role == Role::Lead && n.in_bar == 0)
        {
            if let Some(b) = notes
                .iter()
                .filter(|b| b.role == Role::Bass && b.bar == n.bar && b.in_bar == 0)
                .last()
            {
                let iv = (n.midi as i32 - b.midi as i32).rem_euclid(12);
                total += 1;
                if matches!(iv, 0 | 3 | 4 | 5 | 7 | 8 | 9) {
                    ok += 1;
                }
            }
        }
        let share = ok as f32 / total.max(1) as f32;
        println!(
            "{} {preset}: {ok}/{total} downbeat melody notes consonant with the bass",
            S::NAME
        );
        assert!(total > 8 && share > 0.85, "{}: {share}", S::NAME);
    }
    check::<Cozy>("Day");
    check::<Fantasy>("Overworld");
    check::<Action>("Action");
    check::<Title>("Title");
}

#[test]
fn intensity_brings_layers_in_and_danger_darkens() {
    fn measure<S: Style>(sets: &[(&str, f32)]) -> (f32, usize, f32) {
        let mut m = model::<S>("Default", sets);
        let notes = notes_over(&mut m, 30.0);
        let rate = notes.iter().filter(|n| n.role != Role::Pad).count() as f32 / 30.0;
        let mut kinds: Vec<Ins> = notes.iter().map(|n| n.ins).collect();
        kinds.sort_by_key(|i| *i as u8);
        kinds.dedup();
        let p: Vec<_> = pitched(&notes).collect();
        // Minor colour: the flat third, sixth and second above the tonic.
        let minor = p
            .iter()
            .filter(|n| matches!((n.midi as i32 - n.key as i32).rem_euclid(12), 1 | 3 | 8))
            .count() as f32
            / p.len() as f32;
        (rate, kinds.len(), minor)
    }
    fn check<S: Style>() {
        let (r0, k0, m0) = measure::<S>(&[("intensity", 0.05)]);
        let (r1, k1, _) = measure::<S>(&[("intensity", 0.4)]);
        let (r3, k3, _) = measure::<S>(&[("intensity", 0.95)]);
        let (_, _, md) = measure::<S>(&[("intensity", 0.4), ("danger", 0.9)]);
        println!("{}: notes/s {r0:.1} {r1:.1} {r3:.1}, instruments {k0} {k1} {k3}; minor colour {m0:.2} safe, {md:.2} in danger", S::NAME);
        assert!(r1 > 1.2 * r0 && r3 > 1.3 * r1, "{}: density", S::NAME);
        assert!(k3 > k0, "{}: layers", S::NAME);
        assert!(md > m0 + 0.1, "{}: danger is not darker", S::NAME);
    }
    check::<Cozy>();
    check::<Explore>();
    check::<Fantasy>();
    check::<Title>();
    check::<Chip>();
    // Action is minor by default: danger goes Phrygian (the flat second).
    let mut m = model::<Action>("Default", &[("intensity", 0.5), ("danger", 1.0)]);
    let notes = notes_over(&mut m, 30.0);
    assert!(
        notes.iter().all(|n| n.mode >= 4),
        "danger is Aeolian or darker"
    );
}

#[test]
fn changes_land_on_bars_and_calming_waits_for_the_phrase() {
    let mut m = model::<Cozy>("Day", &[("intensity", 0.0), ("scene/intensity", 0.0)]);
    let first = {
        render_stereo(&mut m, 0.02);
        m.generator().notes()[0]
    };
    assert_eq!((first.sample, first.step), (0, 0), "starts on a downbeat");
    let mut notes = notes_over(&mut m, 6.0);
    render_stereo(&mut m, 0.37);
    m.set_input_by_name("intensity", 1.0);
    notes.extend(notes_over(&mut m, 10.0));
    m.set_input_by_name("danger", 1.0);
    notes.extend(notes_over(&mut m, 8.0));
    m.set_input_by_name("intensity", 0.0);
    m.set_input_by_name("danger", 0.0);
    notes.extend(notes_over(&mut m, 20.0));
    let changes = m.generator().changes();
    assert!(changes.len() >= 3, "{changes:?}");
    for c in &changes {
        // A change takes effect on a bar's first step, and the notes of that step follow it.
        assert!(
            notes.iter().any(|n| n.bar == c.bar && n.in_bar == 0),
            "change not on a downbeat: {c:?}"
        );
        println!(
            "change at {:.2} s, bar {} -> tier {} danger {} mode {}",
            c.sample as f32 / SR,
            c.bar,
            c.arr.tier,
            c.arr.danger,
            c.arr.mode
        );
    }
    let up = changes
        .iter()
        .find(|c| c.arr.tier == 3)
        .expect("rose to the top tier");
    let t_up = (6.37 * SR) as u64;
    let bar_len = 60.0 / 100.0 * 4.0 * SR * 1.15;
    assert!(
        up.sample > t_up && ((up.sample - t_up) as f32) < 1.05 * bar_len,
        "rising lands on the next bar"
    );
    let down = changes
        .iter()
        .rev()
        .find(|c| c.arr.tier == 0)
        .expect("calmed down");
    assert_eq!(down.bar % 4, 0, "calming waits for the phrase: {down:?}");
}

#[test]
fn time_of_day_and_place_change_the_band_and_the_metre() {
    let bar_len = |notes: &[NoteRec]| {
        if notes.iter().map(|n| n.in_bar).max().unwrap() >= 12 {
            16
        } else {
            12
        }
    };
    let kinds = |notes: &[NoteRec]| {
        let mut k: Vec<u8> = notes.iter().map(|n| n.ins as u8).collect();
        k.sort();
        k.dedup();
        k
    };
    let mut day = model::<Cozy>("Day", &[]);
    let d = notes_over(&mut day, 15.0);
    let mut eve = model::<Cozy>("Evening", &[]);
    let e = notes_over(&mut eve, 15.0);
    assert_eq!(bar_len(&d), 16, "day in 4/4");
    assert_eq!(bar_len(&e), 12, "evening a waltz");
    assert!(d.iter().any(|n| n.ins == Ins::Ukulele) && !e.iter().any(|n| n.ins == Ins::Ukulele));
    let mut over = model::<Fantasy>("Overworld", &[]);
    let o = notes_over(&mut over, 15.0);
    let mut dun = model::<Fantasy>("Dungeon", &[]);
    let u = notes_over(&mut dun, 15.0);
    assert_eq!(bar_len(&o), 12, "overworld in 6/8");
    assert_eq!(bar_len(&u), 16, "dungeon in 4/4");
    assert_ne!(kinds(&o), kinds(&u));
    assert!(u.iter().any(|n| n.ins == Ins::Drone || n.ins == Ins::Choir));
}

#[test]
fn stings_start_on_a_beat_in_key_and_end_on_the_tonic() {
    fn check<S: Style>(preset: &str) {
        for kind in 0..4 {
            let mut m = model::<S>(preset, &[]);
            render_stereo(&mut m, 3.17 + 0.41 * kind as f32);
            m.set_param_by_name("sting/kind", kind as f32);
            let t = m.generator().note_count();
            m.trigger();
            let mut notes = notes_over(&mut m, 6.0);
            notes.retain(|n| n.role == Role::Sting);
            let _ = t;
            assert!(!notes.is_empty(), "{} sting {kind}", S::NAME);
            let beat = if S::metre(m.generator().arrangement()).beat == 6 {
                6
            } else {
                4
            };
            let first = notes[0];
            assert_eq!(
                first.in_bar % beat,
                0,
                "{} sting {kind} starts off the beat",
                S::NAME
            );
            for n in notes.iter().filter(|n| n.ins.pitched()) {
                assert!(
                    in_mode(n),
                    "{} sting {kind}: {} outside its mode",
                    S::NAME,
                    n.midi
                );
            }
            // The melody ends on the tonic.
            let last = notes
                .iter()
                .filter(|n| n.ins.pitched() && n.ins != Ins::Drone)
                .max_by_key(|n| n.step)
                .unwrap();
            let tonic_pc = (last.midi as i32 - last.key as i32).rem_euclid(12);
            let ok = notes
                .iter()
                .filter(|n| n.step == last.step && n.ins.pitched())
                .any(|n| (n.midi as i32 - n.key as i32).rem_euclid(12) == 0);
            assert!(ok, "{} sting {kind} ends on {tonic_pc}", S::NAME);
            if kind == 2 {
                assert!(notes.iter().all(|n| n.mode >= 3), "failure is minor");
            }
        }
        println!(
            "{} {preset}: four stings on the beat, in key, home on the tonic",
            S::NAME
        );
    }
    check::<Cozy>("Day");
    check::<Cozy>("Evening");
    check::<Fantasy>("Overworld");
    check::<Action>("Action");
    check::<Chip>("Overworld");
    check::<Explore>("Meadow");
    check::<Title>("Title");
}

#[test]
fn degrees_map_into_the_mode() {
    assert_eq!(degree_semis(1, 7), 12);
    assert_eq!(degree_semis(4, 2), 3);
    assert_eq!(degree_semis(0, 3), 6);
}

#[test]
fn loudness_sits_with_jungle_music() {
    // jungle_music's Explore is -16 LUFS; the calm and full presets of every style stay within
    // a few LU of it, never above -12.
    fn check<S: Style>(preset: &str) -> f32 {
        let mut m = model::<S>(preset, &[]);
        let (l, r) = render_stereo(&mut m, 30.0);
        let loud = lufs(&l, &r);
        println!("{} {preset}: {loud:.1} LUFS", S::NAME);
        assert!(
            (-19.5..=-12.5).contains(&loud),
            "{} {preset}: {loud}",
            S::NAME
        );
        loud
    }
    check::<Cozy>("Morning");
    check::<Cozy>("Market");
    check::<Explore>("Meadow");
    check::<Action>("Tension");
    check::<Action>("Boss");
    check::<Fantasy>("Overworld");
    check::<Fantasy>("Dungeon");
    check::<Title>("Title");
    check::<Chip>("Overworld");
}

#[test]
fn bounded_click_free_and_real_time() {
    fn check<S: Style>() {
        for corner in [0.0, 1.0] {
            let mut m = model::<S>("Default", &[]);
            for i in 0..7 {
                m.set_input(i, corner);
            }
            let (l, r) = render_stereo(&mut m, 10.0);
            let peak = l.iter().chain(&r).fold(0.0f32, |a, s| a.max(s.abs()));
            assert!(
                l.iter().chain(&r).all(|s| s.is_finite()) && peak <= 1.0,
                "{} {corner}: {peak}",
                S::NAME
            );
            let slope: Vec<f32> = l.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            let typical = (slope.iter().map(|s| s * s).sum::<f32>() / slope.len() as f32).sqrt();
            let worst = slope.iter().cloned().fold(0.0, f32::max);
            println!(
                "{} at {corner}: peak {peak:.2}, worst step {:.1}x rms step",
                S::NAME,
                worst / typical
            );
            assert!(worst < 30.0 * typical, "{} {corner}: a click", S::NAME);
        }
        // Inputs thrown around every 30 ms, stings fired: still bounded.
        let mut m = model::<S>("Default", &[]);
        let mut rng = brusverk_core::math::Rng::new(3);
        for k in 0..300 {
            for i in 0..7 {
                m.set_input(i, rng.next_f32());
            }
            if k % 40 == 0 {
                m.trigger();
            }
            let (l, r) = render_stereo(&mut m, 0.03);
            assert!(l.iter().chain(&r).all(|s| s.is_finite() && s.abs() <= 1.0));
        }
        let mut m = model::<S>("Default", &[("intensity", 1.0), ("danger", 1.0)]);
        let start = std::time::Instant::now();
        render_stereo(&mut m, 10.0);
        let speed = 10.0 / start.elapsed().as_secs_f32();
        println!("{} at peak: {speed:.0}x real time", S::NAME);
        assert!(speed > 15.0, "{}: {speed}x", S::NAME);
    }
    check::<Cozy>();
    check::<Explore>();
    check::<Action>();
    check::<Fantasy>();
    check::<Title>();
    check::<Chip>();
}

// ---- the instruments, against the CC0 recordings ----

fn spectrum(x: &[f32], pos: usize, win: usize) -> (Vec<f32>, f32) {
    let n = win.next_power_of_two() * 4;
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    for i in 0..win.min(x.len() - pos) {
        let w = 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / win as f32).cos();
        re[i] = x[pos + i] * w;
    }
    // Radix-2 FFT.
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
    (
        (0..n / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
            .collect(),
        SR / n as f32,
    )
}

fn harmonic_db(x: &[f32], f0: f32, t0: f32, t1: f32, h: f32) -> f32 {
    let (m, bin) = spectrum(x, (t0 * SR) as usize, ((t1 - t0) * SR) as usize);
    let peak = |f: f32| {
        let (a, b) = (((f * 0.97) / bin) as usize, ((f * 1.03) / bin) as usize);
        m[a..=b].iter().cloned().fold(0.0f32, f32::max)
    };
    20.0 * (peak(h * f0) / peak(f0)).log10()
}

fn centroid(x: &[f32], t0: f32, t1: f32) -> f32 {
    let (m, bin) = spectrum(x, (t0 * SR) as usize, ((t1 - t0) * SR) as usize);
    let p: f32 = m.iter().map(|v| v * v).sum();
    m.iter()
        .enumerate()
        .map(|(k, v)| k as f32 * bin * v * v)
        .sum::<f32>()
        / p
}

#[test]
fn plucked_strings_match_their_recordings() {
    // Nylon G string (SpeedY 8403): harmonics -16..-39 dB, centroid 229 Hz, rings ~4 s.
    let g = render_note(Ins::Guitar, 55, 0.8, 4.0, SR);
    let gc = centroid(&g, 0.1, 0.4);
    let g5 = harmonic_db(&g, 196.0, 0.1, 0.4, 5.0);
    // Ukulele open E (zhankster 723353): brighter, centroid 658 Hz, rings ~1.5 s.
    let u = render_note(Ins::Ukulele, 64, 0.8, 3.0, SR);
    let uc = centroid(&u, 0.1, 0.4);
    println!("guitar: centroid {gc:.0} Hz, H5 {g5:.1} dB; ukulele: centroid {uc:.0} Hz");
    assert!(
        (150.0..450.0).contains(&gc) && g5 < -15.0,
        "nylon guitar too bright"
    );
    assert!(
        (450.0..1100.0).contains(&uc) && uc > 1.8 * gc,
        "ukulele brighter than the guitar"
    );
    // The guitar still rings after 2 s, the ukulele has died by then.
    let rms = |x: &[f32], a: f32, b: f32| {
        (x[(a * SR) as usize..(b * SR) as usize]
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            / ((b - a) * SR))
            .sqrt()
    };
    let g_ring = 20.0 * (rms(&g, 2.0, 2.3) / rms(&g, 0.05, 0.35)).log10();
    let u_ring = 20.0 * (rms(&u, 2.0, 2.3) / rms(&u, 0.05, 0.35)).log10();
    println!("level at 2 s: guitar {g_ring:.1} dB, ukulele {u_ring:.1} dB");
    assert!(g_ring > -30.0 && u_ring < g_ring - 8.0);
}

#[test]
fn bowed_reed_and_voice_timbres() {
    // String section G4 (sgossner 374597): H2 +1, H3 -3, H4 -11 dB, centroid ~980 Hz.
    let s = render_note(Ins::Strings, 67, 0.8, 3.0, SR);
    let sc = centroid(&s, 0.8, 1.6);
    let s3 = harmonic_db(&s, 392.0, 0.8, 1.6, 3.0);
    // Accordion Db5 (Miles_Thompson 560859): H3-H4 -25 dB, H5-H6 -17..-13 dB (the reed formant).
    let a = render_note(Ins::Accordion, 73, 0.8, 3.0, SR);
    let a3 = harmonic_db(&a, 554.4, 0.5, 1.0, 3.0);
    let a6 = harmonic_db(&a, 554.4, 0.5, 1.0, 6.0);
    // Choir pad C3 (elektrokult 150413): centroid ~310 Hz, upper harmonics below -20 dB.
    let c = render_note(Ins::Choir, 48, 0.8, 3.0, SR);
    let cc = centroid(&c, 0.8, 1.6);
    println!("strings: centroid {sc:.0} Hz, H3 {s3:.1} dB; accordion H3 {a3:.1} H6 {a6:.1} dB; choir centroid {cc:.0} Hz");
    assert!((700.0..1600.0).contains(&sc) && s3 > -16.0);
    assert!(
        a6 > a3,
        "the accordion's reed formant lifts its upper harmonics"
    );
    assert!((200.0..500.0).contains(&cc));
}

#[test]
fn metal_bars_ring_at_their_measured_partials() {
    // Glockenspiel (sgossner 373367): a partial at 3.03x, -11 dB.
    let g = render_note(Ins::Glock, 79, 0.8, 3.0, SR);
    let p3 = harmonic_db(&g, 784.0, 0.1, 0.4, 3.03);
    println!("glockenspiel: 3.03x partial at {p3:.1} dB");
    assert!((-24.0..-6.0).contains(&p3));
    // Felt piano G4 (Sadiquecat 794463): H2 -2, H3 -10 dB, harmonic within 1 %.
    let p = render_note(Ins::Piano, 67, 0.7, 3.0, SR);
    let h2 = harmonic_db(&p, 392.0, 0.1, 0.4, 2.0);
    let h6 = harmonic_db(&p, 392.0, 0.1, 0.4, 6.0);
    println!("piano: H2 {h2:.1} H6 {h6:.1} dB");
    assert!(h2 > -10.0 && h6 < -15.0);
}
