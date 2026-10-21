//! Render `jungle_music`.
//!   cargo run -p brusverk-core --release --example render_music -- preset <preset> <out.wav> <secs> [name=value ...]
//!     `name=value` sets an input if one has that name, else a param. Stereo, 16-bit.
//!   cargo run -p brusverk-core --release --example render_music -- demo <out.wav>
//!     The demo film's tour (~80 s): Title, Explore by day, intensity rising to a Chase, Danger
//!     in a temple, a Cave, Night. Prints the sections (start, end, caption) as TSV.
//!   cargo run -p brusverk-core --release --example render_music -- notes <preset> <secs> [name=value ...]
//!     Print the notes as they start (time, bar.step, instrument, note, velocity, mode).
//!   cargo run -p brusverk-core --release --example render_music -- instruments <out_dir>
//!     One dry note of each instrument (at the reference recordings' pitches) as WAVs.
//!   cargo run -p brusverk-core --release --example render_music -- cpu
//!     Real-time factor per preset and at peak intensity.
use brusverk_core::generators::music::composer::{Inst, MODE_NAMES};
use brusverk_core::generators::music::instruments::render_note;
use brusverk_core::generators::music::JungleMusic;
use brusverk_core::{Model, Native};

const SR: f32 = 48000.0;

fn write_wav(path: &str, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for i in 0..l.len() {
        w.write_sample((l[i].clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((r[i].clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let peak = l.iter().chain(r).fold(0.0f32, |a, s| a.max(s.abs()));
    eprintln!("{path} peak {peak:.2}");
}

fn model(preset: &str, sets: &[String]) -> Native<JungleMusic> {
    let mut m = Native::<JungleMusic>::new(SR);
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    for s in sets {
        let (k, v) = s.split_once('=').expect("name=value");
        let v: f32 = v.parse().unwrap();
        assert!(m.set_input_by_name(k, v) || m.set_param_by_name(k, v), "no input or param {k}");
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("preset") => {
            let secs: f32 = args[3].parse().unwrap();
            let mut m = model(&args[1], &args[4..]);
            let (mut l, mut r) = (Vec::new(), Vec::new());
            render(&mut m, secs, &mut l, &mut r);
            write_wav(&args[2], &l, &r);
        }
        Some("demo") => demo(&args[1]),
        Some("notes") => {
            let secs: f32 = args[2].parse().unwrap();
            let mut m = model(&args[1], &args[3..]);
            let (mut l, mut r) = (Vec::new(), Vec::new());
            render(&mut m, secs, &mut l, &mut r);
            for n in m.generator().notes() {
                println!(
                    "{:7.3}s {:3}.{:02} {:<15} {:3} {:.2} {}",
                    n.sample as f32 / SR,
                    n.step / 16,
                    n.step % 16,
                    n.inst.name(),
                    n.midi,
                    n.vel,
                    MODE_NAMES[n.mode as usize]
                );
            }
            for c in m.generator().changes() {
                println!("change at {:.3}s bar {}: {:?}", c.sample as f32 / SR, c.step / 16, c.arrangement);
            }
        }
        Some("instruments") => {
            let dir = &args[1];
            // The reference recordings' pitches: marimba G3, kalimba G4, log drum ~ temple block,
            // hand drum, flute G3 (low bamboo flute), shaker.
            let notes = [
                (Inst::Marimba, "marimba", 55.0, 0.9, 3.0),
                (Inst::Kalimba, "kalimba", 79.0, 0.8, 2.5),
                (Inst::LogHigh, "logdrum", 58.0, 0.9, 1.2),
                (Inst::HandBass, "handdrum", 40.0, 0.9, 1.2),
                (Inst::Flute, "flute", 55.0, 0.7, 3.5),
                (Inst::Bass, "bass", 43.0, 0.8, 2.0),
                (Inst::Shaker, "shaker", 0.0, 0.9, 0.6),
                (Inst::Cabasa, "cabasa", 0.0, 0.9, 0.6),
                (Inst::Pad, "pad", 60.0, 1.0, 4.0),
            ];
            for (inst, name, midi, vel, secs) in notes {
                let x = render_note(inst, midi, vel, secs, SR);
                write_wav(&format!("{dir}/{name}.wav"), &x, &x);
            }
        }
        Some("cpu") => {
            let presets = ["Explore", "Chase", "Night", "Temple", "Cave", "Title"];
            for p in presets {
                cpu(p, &[]);
            }
            cpu("Chase", &["intensity=1".into(), "danger=1".into(), "underground=1".into()]);
            cpu("Chase", &["intensity=1".into()]);
        }
        _ => eprintln!("usage: see the top of examples/render_music.rs"),
    }
}

fn cpu(preset: &str, sets: &[String]) {
    let mut m = model(preset, sets);
    let secs = 30.0;
    let n = (secs * SR) as usize;
    let (mut a, mut b) = (vec![0.0; 512], vec![0.0; 512]);
    let t = std::time::Instant::now();
    for _ in 0..n / 512 {
        m.render_stereo(&mut a, &mut b);
    }
    println!("{preset} {sets:?}: {:.0}x real time", secs / t.elapsed().as_secs_f32());
}

/// The demo film's tour. Inputs move as a game would move them.
fn demo(path: &str) {
    let mut m = model("Title", &[]);
    let (mut l, mut r) = (Vec::new(), Vec::new());
    let mut sections: Vec<(f32, f32, &str)> = Vec::new();
    let mut t = 0.0;
    let mut section = |m: &mut Native<JungleMusic>, l: &mut Vec<f32>, r: &mut Vec<f32>, secs: f32, caption: &'static str, f: &dyn Fn(&mut Native<JungleMusic>, f32)| {
        let start = t;
        let steps = (secs / 0.25) as usize;
        for k in 0..steps {
            f(m, k as f32 / steps as f32);
            render(m, 0.25, l, r);
        }
        t += secs;
        sections.push((start, t, caption));
    };
    let set = |m: &mut Native<JungleMusic>, name: &str, v: f32| {
        assert!(m.set_input_by_name(name, v) || m.set_param_by_name(name, v), "{name}");
    };
    section(&mut m, &mut l, &mut r, 12.0, "Title", &|_, _| {});
    // Into the game: the Explore preset's params, the game drives the inputs.
    let explore = m.desc().preset_index("Explore").unwrap();
    m.load_preset(explore);
    set(&mut m, "music/seed", 11.0);
    set(&mut m, "music/key", 5.0);
    set(&mut m, "intensity", 0.15);
    set(&mut m, "time_of_day", 0.45);
    section(&mut m, &mut l, &mut r, 16.0, "Explore - day", &|_, _| {});
    section(&mut m, &mut l, &mut r, 8.0, "Intensity rising", &|m, x| {
        m.set_input_by_name("intensity", 0.15 + 0.5 * x);
    });
    section(&mut m, &mut l, &mut r, 14.0, "Chase", &|m, _| {
        m.set_input_by_name("intensity", 0.95);
    });
    section(&mut m, &mut l, &mut r, 14.0, "Danger - temple", &|m, _| {
        m.set_input_by_name("intensity", 0.4);
        m.set_input_by_name("danger", 0.9);
    });
    section(&mut m, &mut l, &mut r, 12.0, "Cave", &|m, _| {
        m.set_input_by_name("danger", 0.0);
        m.set_input_by_name("intensity", 0.2);
        m.set_input_by_name("underground", 1.0);
    });
    section(&mut m, &mut l, &mut r, 16.0, "Night", &|m, _| {
        m.set_input_by_name("underground", 0.0);
        m.set_input_by_name("time_of_day", 0.95);
        m.set_input_by_name("intensity", 0.1);
    });
    write_wav(path, &l, &r);
    for (a, b, c) in sections {
        println!("{a:.1}\t{b:.1}\t{c}");
    }
}
