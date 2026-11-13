//! Render the adaptive music styles (`cozy_music`, `explore_music`, `action_music`,
//! `fantasy_music`, `title_music`, `chip_music`).
//!   cargo run -p brusverk-core --release --example render_adaptive -- preset <generator> <preset> <out.wav> <secs> [name=value ...]
//!     `name=value` sets an input if one has that name, else a param. Stereo, 16-bit. Prints LUFS.
//!   cargo run -p brusverk-core --release --example render_adaptive -- timeline <generator> <out.wav>
//!     A 70-90 s listening tour with the inputs changing as a game would change them, and
//!     stings; prints the captions (start, end, text) as TSV to stdout.
//!   cargo run -p brusverk-core --release --example render_adaptive -- notes <generator> <preset> <secs> [name=value ...]
//!   cargo run -p brusverk-core --release --example render_adaptive -- instruments <out_dir>
//!     One dry note of each new instrument, at the reference recordings' pitches.
//!   cargo run -p brusverk-core --release --example render_adaptive -- lufs
//!     Loudness of every preset (30 s), and real-time factor.
use brusverk_core::generators::music::adaptive::MODE_NAMES;
use brusverk_core::generators::music::band::{render_note, Ins};
use brusverk_core::generators::music::styles::*;
use brusverk_core::{generators, Model, Native};

const SR: f32 = 48000.0;

fn write_wav(path: &str, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for i in 0..l.len() {
        w.write_sample((l[i].clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
        w.write_sample((r[i].clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
}

fn model(name: &str, preset: &str, sets: &[String]) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"));
    let i = m
        .desc()
        .preset_index(preset)
        .unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    for s in sets {
        let (k, v) = s.split_once('=').expect("name=value");
        let v: f32 = v.parse().unwrap();
        assert!(
            m.set_input_by_name(k, v) || m.set_param_by_name(k, v),
            "no input or param {k}"
        );
    }
    m.snap();
    m
}

fn render(m: &mut dyn Model, secs: f32, l: &mut Vec<f32>, r: &mut Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
    for (x, y) in a.chunks_mut(512).zip(b.chunks_mut(512)) {
        m.render_stereo(x, y);
    }
    l.extend(a);
    r.extend(b);
}

/// Integrated loudness (BS.1770, gated).
pub fn lufs(l: &[f32], r: &[f32]) -> f32 {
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
    if abs.is_empty() {
        return -100.0;
    }
    let rel = loud(abs.iter().sum::<f64>() / abs.len() as f64) - 10.0;
    let gated: Vec<f64> = abs.into_iter().filter(|v| loud(*v) > rel).collect();
    loud(gated.iter().sum::<f64>() / gated.len() as f64) as f32
}

/// A timeline: (seconds, caption, settings, sting kind or -1).
type Seg = (f32, &'static str, &'static [(&'static str, f32)], i32);

fn timeline_of(name: &str) -> (&'static str, Vec<Seg>) {
    match name {
        "cozy_music" => (
            "cozy",
            vec![
                (
                    12.0,
                    "Morning, calm: flute over picked guitar",
                    &[("intensity", 0.1), ("time_of_day", 0.3)],
                    -1,
                ),
                (
                    12.0,
                    "Morning, the day starts: bass, shaker, cajon",
                    &[("intensity", 0.6)],
                    -1,
                ),
                (
                    14.0,
                    "Day: ukulele strums, accordion leads, flute answers",
                    &[("time_of_day", 0.5), ("intensity", 0.6)],
                    1,
                ),
                (
                    12.0,
                    "Day, busy market (intensity 0.9, energy 0.8)",
                    &[("intensity", 0.9), ("energy", 0.8)],
                    -1,
                ),
                (
                    12.0,
                    "A storm, wolves near: danger 0.8",
                    &[("danger", 0.8), ("intensity", 0.5), ("energy", 0.5)],
                    -1,
                ),
                (
                    8.0,
                    "Safe again: victory sting",
                    &[("danger", 0.0), ("intensity", 0.4)],
                    0,
                ),
                (
                    14.0,
                    "Evening: a waltz",
                    &[("time_of_day", 0.78), ("intensity", 0.5)],
                    -1,
                ),
                (
                    10.0,
                    "Night: lullaby",
                    &[("time_of_day", 0.95), ("intensity", 0.1)],
                    -1,
                ),
            ],
        ),
        "explore_music" => (
            "explore",
            vec![
                (
                    14.0,
                    "Exploring, calm: pad and sparse felt piano",
                    &[("intensity", 0.1)],
                    -1,
                ),
                (
                    14.0,
                    "Intensity 0.45: harp and low strings",
                    &[("intensity", 0.45)],
                    -1,
                ),
                (
                    12.0,
                    "Intensity 0.7 + bright mood: Lydian wonder, choir, celesta",
                    &[("intensity", 0.7), ("mood", 0.95)],
                    1,
                ),
                (
                    12.0,
                    "Danger 0.7: drone, tremolo strings, heartbeat",
                    &[("danger", 0.75), ("mood", 0.5)],
                    -1,
                ),
                (
                    8.0,
                    "Danger passes",
                    &[("danger", 0.0), ("intensity", 0.3)],
                    -1,
                ),
                (
                    14.0,
                    "Into a cave (underground 1)",
                    &[("underground", 1.0)],
                    1,
                ),
                (
                    10.0,
                    "Out, evening calm",
                    &[("underground", 0.0), ("intensity", 0.1), ("mood", 0.6)],
                    -1,
                ),
            ],
        ),
        "action_music" => (
            "action",
            vec![
                (
                    12.0,
                    "Tension: drone, tremolo, heartbeat",
                    &[("intensity", 0.1), ("danger", 0.4)],
                    -1,
                ),
                (
                    12.0,
                    "Intensity 0.4: string ostinato, low strings, drums",
                    &[("intensity", 0.4), ("danger", 0.2)],
                    -1,
                ),
                (
                    14.0,
                    "Intensity 0.65: melody, choir, toms",
                    &[("intensity", 0.65)],
                    -1,
                ),
                (
                    14.0,
                    "Intensity 1, energy 0.9: full, risers",
                    &[("intensity", 1.0), ("energy", 0.9)],
                    -1,
                ),
                (
                    10.0,
                    "Danger 1: Phrygian, tremolo high",
                    &[("danger", 1.0)],
                    -1,
                ),
                (
                    10.0,
                    "Enemy beaten: victory sting, calm down",
                    &[("danger", 0.0), ("intensity", 0.2), ("energy", 0.5)],
                    0,
                ),
                (8.0, "Failure sting over the calm", &[("intensity", 0.1)], 2),
            ],
        ),
        "fantasy_music" => (
            "fantasy",
            vec![
                (
                    14.0,
                    "Overworld, calm (6/8): harp, strings, flute",
                    &[("intensity", 0.15)],
                    -1,
                ),
                (
                    14.0,
                    "Intensity 0.6: bodhran, low strings, choir",
                    &[("intensity", 0.6)],
                    -1,
                ),
                (
                    12.0,
                    "Intensity 0.9: full, level-up sting",
                    &[("intensity", 0.9), ("energy", 0.7)],
                    3,
                ),
                (
                    10.0,
                    "Danger 0.8 on the road",
                    &[("danger", 0.8), ("intensity", 0.6), ("energy", 0.5)],
                    -1,
                ),
                (
                    16.0,
                    "Into the dungeon (4/4, choir, drone, celesta)",
                    &[("danger", 0.0), ("underground", 1.0), ("intensity", 0.3)],
                    -1,
                ),
                (
                    12.0,
                    "Dungeon: discovery sting, intensity up",
                    &[("intensity", 0.7)],
                    1,
                ),
            ],
        ),
        "title_music" => (
            "title",
            vec![
                (14.0, "Pause menu: intensity 0", &[("intensity", 0.0)], -1),
                (
                    16.0,
                    "Title: piano and strings, harp",
                    &[("intensity", 0.4)],
                    -1,
                ),
                (
                    16.0,
                    "Intensity 0.65: low strings, drums, celesta thirds",
                    &[("intensity", 0.65)],
                    -1,
                ),
                (
                    14.0,
                    "Intensity 0.9: choir, risers",
                    &[("intensity", 0.95)],
                    0,
                ),
                (
                    10.0,
                    "Mood darker (0.3)",
                    &[("mood", 0.3), ("intensity", 0.5)],
                    -1,
                ),
            ],
        ),
        _ => (
            "chip",
            vec![
                (10.0, "Calm: lead and arpeggio", &[("intensity", 0.1)], -1),
                (12.0, "Intensity 0.4: bass, hats", &[("intensity", 0.4)], -1),
                (12.0, "Intensity 0.65: drums", &[("intensity", 0.65)], 3),
                (
                    12.0,
                    "Intensity 1, energy 0.9",
                    &[("intensity", 1.0), ("energy", 0.9)],
                    -1,
                ),
                (12.0, "Danger 0.9: minor", &[("danger", 0.9)], -1),
                (
                    10.0,
                    "Victory",
                    &[("danger", 0.0), ("intensity", 0.3), ("energy", 0.5)],
                    0,
                ),
                (8.0, "Failure", &[("intensity", 0.1)], 2),
            ],
        ),
    }
}

fn timeline(name: &str, path: &str) {
    // From the Default preset (no scene floors), in a key and tune that suit the style.
    let (style, segs) = timeline_of(name);
    let (key, seed) = match style {
        "cozy" => (7, 3),
        "explore" => (2, 2),
        "action" => (2, 3),
        "fantasy" => (2, 4),
        "title" => (3, 11),
        _ => (0, 8),
    };
    let mut m = model(
        name,
        "Default",
        &[format!("music/key={key}"), format!("music/seed={seed}")],
    );
    let (mut l, mut r) = (Vec::new(), Vec::new());
    let mut t = 0.0;
    for (secs, caption, sets, sting) in segs {
        for (k, v) in sets {
            assert!(m.set_input_by_name(k, *v), "{k}");
        }
        let start = t;
        // The sting a few seconds in.
        if sting >= 0 {
            render(m.as_mut(), 3.0, &mut l, &mut r);
            m.set_param_by_name("sting/kind", sting as f32);
            m.trigger();
            render(m.as_mut(), secs - 3.0, &mut l, &mut r);
        } else {
            render(m.as_mut(), secs, &mut l, &mut r);
        }
        t += secs;
        let st = if sting >= 0 {
            format!(
                " [sting: {} at {:.0} s]",
                ["victory", "discovery", "failure", "level up"][sting as usize],
                start + 3.0
            )
        } else {
            String::new()
        };
        println!("{start:.1}\t{t:.1}\t{caption}{st}");
    }
    write_wav(path, &l, &r);
    let peak = l.iter().chain(&r).fold(0.0f32, |a, s| a.max(s.abs()));
    eprintln!(
        "{path}: {:.1} s, {:.1} LUFS, peak {peak:.2}",
        l.len() as f32 / SR,
        lufs(&l, &r)
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("preset") => {
            let secs: f32 = args[4].parse().unwrap();
            let mut m = model(&args[1], &args[2], &args[5..]);
            let (mut l, mut r) = (Vec::new(), Vec::new());
            render(m.as_mut(), secs, &mut l, &mut r);
            write_wav(&args[3], &l, &r);
            eprintln!("{}: {:.1} LUFS", args[3], lufs(&l, &r));
        }
        Some("timeline") => timeline(&args[1], &args[2]),
        Some("notes") => notes(&args[1], &args[2], args[3].parse().unwrap(), &args[4..]),
        Some("instruments") => {
            let dir = &args[1];
            let notes = [
                (Ins::Guitar, "guitar_G3", 55u8, 0.8, 4.0),
                (Ins::Ukulele, "ukulele_E4", 64, 0.8, 3.0),
                (Ins::Ukulele, "ukulele_A4", 69, 0.8, 3.0),
                (Ins::Harp, "harp_C4", 60, 0.8, 4.0),
                (Ins::Accordion, "accordion_Db5", 73, 0.8, 3.0),
                (Ins::Strings, "strings_G4", 67, 0.8, 4.0),
                (Ins::LowStrings, "cello_G3", 55, 0.8, 4.0),
                (Ins::StringsShort, "spiccato_G4", 67, 0.8, 1.0),
                (Ins::Choir, "choir_C3", 48, 0.8, 4.0),
                (Ins::Piano, "piano_G4", 67, 0.7, 5.0),
                (Ins::Celesta, "celesta_G#5", 80, 0.8, 3.0),
                (Ins::Glock, "glock_G5", 79, 0.8, 3.0),
                (Ins::Kick, "cajon_bass", 0, 0.9, 1.0),
                (Ins::Slap, "cajon_slap", 0, 0.9, 1.0),
                (Ins::FrameLow, "frame_low", 0, 0.9, 1.0),
                (Ins::BigDrum, "big_drum", 0, 0.9, 2.0),
                (Ins::Tambourine, "tambourine", 0, 0.9, 1.0),
            ];
            for (ins, file, midi, vel, secs) in notes {
                let x = render_note(ins, midi, vel, secs, SR);
                write_wav(&format!("{dir}/{file}.wav"), &x, &x);
            }
        }
        Some("lufs") => {
            for name in [
                "cozy_music",
                "explore_music",
                "action_music",
                "fantasy_music",
                "title_music",
                "chip_music",
            ] {
                let presets: Vec<String> = generators::create(name, SR)
                    .unwrap()
                    .desc()
                    .presets
                    .iter()
                    .map(|p| p.name.clone())
                    .collect();
                for p in presets {
                    let mut m = model(name, &p, &[]);
                    let (mut l, mut r) = (Vec::new(), Vec::new());
                    let t = std::time::Instant::now();
                    render(m.as_mut(), 30.0, &mut l, &mut r);
                    let speed = 30.0 / t.elapsed().as_secs_f32();
                    let peak = l.iter().chain(&r).fold(0.0f32, |a, s| a.max(s.abs()));
                    println!(
                        "{name:<14} {p:<14} {:6.1} LUFS  peak {peak:.2}  {speed:5.0}x",
                        lufs(&l, &r)
                    );
                }
            }
        }
        _ => eprintln!("usage: see the top of examples/render_adaptive.rs"),
    }
}

fn notes(name: &str, preset: &str, secs: f32, sets: &[String]) {
    macro_rules! dump {
        ($t:ty) => {{
            let mut m = Native::<$t>::new(SR);
            let i = m.desc().preset_index(preset).unwrap();
            m.load_preset(i);
            for s in sets {
                let (k, v) = s.split_once('=').unwrap();
                let v: f32 = v.parse().unwrap();
                assert!(m.set_input_by_name(k, v) || m.set_param_by_name(k, v));
            }
            let (mut l, mut r) = (Vec::new(), Vec::new());
            let mut all = Vec::new();
            let mut seen = 0;
            for _ in 0..secs as usize {
                render(&mut m, 1.0, &mut l, &mut r);
                let total = m.generator().note_count();
                let log = m.generator().notes();
                all.extend_from_slice(&log[log.len() - (total - seen) as usize..]);
                seen = total;
            }
            for n in all {
                println!(
                    "{:7.3}s {:3}.{:02} {:<16} {:3} {:.2} {:?} {}",
                    n.sample as f32 / SR,
                    n.bar,
                    n.in_bar,
                    n.ins.name(),
                    n.midi,
                    n.vel,
                    n.role,
                    MODE_NAMES[n.mode as usize]
                );
            }
        }};
    }
    match name {
        "cozy_music" => dump!(CozyMusic),
        "explore_music" => dump!(ExploreMusic),
        "action_music" => dump!(ActionMusic),
        "fantasy_music" => dump!(FantasyMusic),
        "title_music" => dump!(TitleMusic),
        _ => dump!(ChipMusic),
    }
}
