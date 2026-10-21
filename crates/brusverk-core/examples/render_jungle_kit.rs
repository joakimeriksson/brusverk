//! Render the jungle music kit (`treasure`, `jungle_sting`, `jungle_ui`) and its instruments:
//!   cargo run -p brusverk-core --release --example render_jungle_kit -- notes <dir>
//!       single notes of each instrument, pitched like the CC0 references: <dir>/note_<name>.wav
//!   cargo run -p brusverk-core --release --example render_jungle_kit -- all <dir> [param=v ...]
//!       every sound of every generator: <dir>/<generator>_<preset>.wav, plus a coin chain
//!   cargo run -p brusverk-core --release --example render_jungle_kit -- demo <out.wav>
//!       all pickups, then all stings, then the menu set, with gaps
use brusverk_core::generators::{self, instruments::*};
use brusverk_core::Model;

const SR: f32 = 48000.0;
const GENS: [&str; 3] = ["treasure", "jungle_sting", "jungle_ui"];

fn write(path: &str, x: &[f32]) {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for s in x {
        w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    println!("{path}");
}

/// Render `secs` of an instrument with `tick` and `end_block` closures.
fn run(secs: f32, mut tick: impl FnMut() -> f32, mut end: impl FnMut()) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let mut x = vec![0.0; n];
    for c in x.chunks_mut(32) {
        for s in c.iter_mut() {
            *s = tick();
        }
        end();
    }
    x
}

fn notes(dir: &str) {
    for (name, hz, secs) in [("marimba_g3", 195.2, 4.0), ("marimba_g2", 98.0, 2.5), ("marimba_c5", 523.25, 2.0)] {
        let mut m = Marimba::new(SR, 1);
        m.strike(hz, 1.0, 0.5);
        let x = {
            let mm = std::cell::RefCell::new(m);
            run(secs, || mm.borrow_mut().tick(), || mm.borrow_mut().end_block())
        };
        write(&format!("{dir}/note_{name}.wav"), &x);
    }
    for (name, hz) in [("kalimba_c4", 264.2), ("kalimba_b3", 246.8), ("kalimba_g5", 784.6)] {
        let k = std::cell::RefCell::new(Kalimba::new(SR, 2));
        k.borrow_mut().pluck(hz, 1.0, 0.5);
        let x = run(4.0, || k.borrow_mut().tick(), || k.borrow_mut().end_block());
        write(&format!("{dir}/note_{name}.wav"), &x);
    }
    for (name, hz) in [("slitdrum_low", 107.8), ("slitdrum_high", 187.3)] {
        let d = std::cell::RefCell::new(SlitDrum::new(SR, 3));
        d.borrow_mut().hit(hz, 1.0, 0.5);
        let x = run(1.5, || d.borrow_mut().tick(), || d.borrow_mut().end_block());
        write(&format!("{dir}/note_{name}.wav"), &x);
    }
    {
        let s = std::cell::RefCell::new(Shaker::new(SR, 4));
        let mut t = 0usize;
        let x = run(
            1.5,
            || {
                if t == 0 || t == (0.3 * SR) as usize || t == (0.6 * SR) as usize {
                    s.borrow_mut().shake(1.0, 0.12);
                }
                t += 1;
                s.borrow_mut().tick()
            },
            || {},
        );
        write(&format!("{dir}/note_shaker.wav"), &x);
    }
    for (name, hz, tone, secs) in [("ocarina_c6", 1065.0, 0.0, 1.2), ("flute_g4", 389.1, 1.0, 1.2), ("ocarina_c5", 522.4, 0.0, 2.0)] {
        let f = std::cell::RefCell::new(Flute::new(SR, 5));
        f.borrow_mut().tone = tone;
        f.borrow_mut().note(hz, 1.0, secs, 0.0, 8.0);
        let x = run(secs + 0.5, || f.borrow_mut().tick(), || {});
        write(&format!("{dir}/note_{name}.wav"), &x);
    }
}

fn set_params(m: &mut dyn Model, params: &[String]) {
    for kv in params {
        let (k, v) = kv.split_once('=').unwrap();
        assert!(m.set_param_by_name(k, v.parse().unwrap()), "no param {k}");
    }
}

fn play(name: &str, preset: usize, params: &[String], inputs: &[(&str, f32)]) -> Vec<f32> {
    let mut m = generators::create(name, SR).unwrap();
    m.load_preset(preset);
    set_params(m.as_mut(), params);
    for (k, v) in inputs {
        m.set_input_by_name(k, *v);
    }
    m.trigger();
    let n = (m.length_secs().unwrap() * SR) as usize;
    let mut x = vec![0.0; n];
    m.render_mono(&mut x);
    x
}

fn all(dir: &str, params: &[String]) {
    for name in GENS {
        let m = generators::create(name, SR).unwrap();
        for (i, p) in m.desc().presets.iter().enumerate().skip(1) {
            let x = play(name, i, params, &[]);
            write(&format!("{dir}/{name}_{}.wav", p.name.to_lowercase().replace(' ', "_")), &x);
        }
    }
    // A chain of eight coins on one player, 0.11 s apart, climbing the scale.
    let mut m = generators::create("treasure", SR).unwrap();
    m.load_preset(2);
    set_params(m.as_mut(), params);
    let mut x = vec![0.0; (2.5 * SR) as usize];
    let step = (0.11 * SR) as usize;
    let mut pos = 0;
    for c in 0..8 {
        m.set_input_by_name("combo", c as f32 / 16.0);
        m.set_input_by_name("variant", (c % 3) as f32 / 3.0);
        m.trigger();
        m.render_mono(&mut x[pos..pos + step]);
        pos += step;
    }
    let len = x.len();
    m.render_mono(&mut x[pos..len]);
    write(&format!("{dir}/treasure_coin_chain.wav"), &x);
}

fn demo(out: &str) {
    let mut x: Vec<f32> = Vec::new();
    let gap = |x: &mut Vec<f32>, s: f32| x.extend(std::iter::repeat_n(0.0, (s * SR) as usize));
    for name in GENS {
        let m = generators::create(name, SR).unwrap();
        for i in 1..m.desc().presets.len() {
            x.extend(play(name, i, &[], &[("variant", 0.0)]));
            gap(&mut x, 0.4);
        }
        gap(&mut x, 0.6);
    }
    write(out, &x);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("notes") => notes(&args[1]),
        Some("all") => all(&args[1], &args[2..]),
        Some("demo") => demo(&args[1]),
        _ => eprintln!("usage: notes <dir> | all <dir> [param=v ...] | demo <out.wav>"),
    }
}
