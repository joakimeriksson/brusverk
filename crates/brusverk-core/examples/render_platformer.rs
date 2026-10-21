//! Platformer movement and temple-trap sounds, rendered the way a game drives them:
//!   cargo run -p brusverk-core --example render_platformer --release -- scenes OUT_DIR
//!   cargo run -p brusverk-core --example render_platformer --release -- demo out.wav
//!
//! `scenes` writes one 48 kHz stereo WAV per sound (a vine swing, the explorer's calls, a walk
//! over a rope bridge, a boulder rolling past, a stone door, the traps, the collapse, bushes,
//! quicksand, a mushroom, climbing). `demo` writes the little story of the demo film: a jump, a
//! vine swing, a rope bridge, a pressure plate, darts, the boulder rolling in, the temple rumble.
use brusverk_core::generators;
use brusverk_core::Model;

const SR: f32 = 48000.0;
const FRAME: usize = 480;

fn write(path: &str, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for (a, b) in l.iter().zip(r) {
        w.write_sample((a.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
        w.write_sample((b.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
    }
    w.finalize().unwrap();
    println!("{path}");
}

fn gen(name: &str, preset: &str) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"));
    if !preset.is_empty() {
        let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("{name}: no preset {preset}"));
        m.load_preset(i);
    }
    m
}

/// Renders `secs` of stereo in 10 ms frames; `plan(t, m)` drives the model before each frame.
fn run(m: &mut dyn Model, secs: f32, mut plan: impl FnMut(f32, &mut dyn Model)) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    for (i, (a, b)) in l.chunks_mut(FRAME).zip(r.chunks_mut(FRAME)).enumerate() {
        plan(i as f32 * FRAME as f32 / SR, m);
        m.render_stereo(a, b);
    }
    (l, r)
}

fn set(m: &mut dyn Model, k: &str, v: f32) {
    assert!(m.set_input_by_name(k, v), "{}: no input {k}", m.desc().name);
}

/// Fires `m` at each time in `at` (within the 10 ms frame).
fn fire_at(t: f32, at: &[f32]) -> bool {
    at.iter().any(|&a| a >= t && a < t + FRAME as f32 / SR)
}

/// A pendulum swing: (swing speed 0..1, angle 0..1, tension 0..1) at time `t`, period `period`.
pub fn pendulum(t: f32, period: f32, amp: f32) -> (f32, f32, f32) {
    let w = std::f32::consts::TAU / period;
    let theta = amp * (w * t).cos();
    let speed = amp * (w * t).sin().abs();
    let swing = (speed / 0.9).min(1.0);
    // Tension: weight plus the centripetal pull, highest at the bottom.
    (swing, 0.5 + 0.5 * theta / 0.9, (0.45 + 0.55 * swing * swing).min(1.0))
}

fn vine(preset: &str, secs: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen("vine", preset);
    run(m.as_mut(), secs, |t, m| {
        let held = (0.5..secs - 1.5).contains(&t);
        let amp = if held { 0.9 * (1.0 - (-(t - 0.5) / 0.6).exp()) } else { 0.0 };
        let (s, a, ten) = pendulum(t - 0.5, 2.6, amp);
        set(m, "swing", if held { s } else { 0.0 });
        set(m, "angle", a);
        set(m, "tension", if held { ten } else { 0.1 });
        set(m, "grab", if held { 1.0 } else { 0.0 });
    })
}

fn voice(size: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen("explorer_voice", "");
    let plan = [(0.2, 0.0), (1.0, 1.0), (1.9, 2.0), (2.7, 3.0), (3.8, 4.0), (5.4, 0.0), (5.9, 0.0)];
    run(m.as_mut(), 6.6, |t, m| {
        for &(at, kind) in plan.iter() {
            if fire_at(t, &[at]) {
                m.set_param_by_name("call/kind", kind);
                set(m, "size", size);
                set(m, "power", 0.8);
                m.trigger();
            }
        }
    })
}

fn bridge(secs: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen("rope_bridge", "Old and loose");
    let steps: Vec<f32> = (0..20).map(|k| 0.6 + k as f32 * 0.42 + if k % 2 == 1 { 0.03 } else { 0.0 }).filter(|&t| t < secs - 1.0).collect();
    run(m.as_mut(), secs, |t, m| {
        set(m, "sway", (0.2 + 0.05 * t).min(0.6));
        set(m, "load", 0.6);
        if fire_at(t, &steps) {
            m.trigger();
        }
    })
}

fn boulder(secs: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen("boulder", "Temple boulder");
    run(m.as_mut(), secs, |t, m| {
        let u = t / secs;
        set(m, "speed", (0.25 + 0.75 * (t / 2.0).min(1.0)) * if u > 0.92 { 0.0 } else { 1.0 });
        // Rolls in from far, passes close at 70 % of the clip, then away.
        set(m, "distance", ((u - 0.7).abs() * 2.2).min(1.0));
    })
}

fn door() -> (Vec<f32>, Vec<f32>) {
    let mut m = gen("stone_door", "Great door");
    run(m.as_mut(), 6.0, |t, m| set(m, "move", if (0.3..4.3).contains(&t) { 0.6 + 0.2 * (t * 1.3).sin() } else { 0.0 }))
}

fn events(name: &str, preset: &str, at: &[f32], secs: f32, inputs: &[(&str, f32)]) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen(name, preset);
    run(m.as_mut(), secs, |t, m| {
        if fire_at(t, at) {
            for &(k, v) in inputs {
                set(m, k, v);
            }
            m.trigger();
        }
    })
}

fn collapse(secs: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen("temple_collapse", "");
    run(m.as_mut(), secs, |t, m| set(m, "intensity", (t / secs * 1.3).min(1.0)))
}

fn scenes(dir: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let p = |n: &str| format!("{dir}/{n}.wav");
    let (l, r) = vine("", 12.0);
    write(&p("vine"), &l, &r);
    let (l, r) = vine("Hemp rope", 12.0);
    write(&p("vine_hemp"), &l, &r);
    let (l, r) = voice(0.5);
    write(&p("explorer_voice"), &l, &r);
    let (l, r) = voice(0.15);
    write(&p("explorer_voice_small"), &l, &r);
    let (l, r) = bridge(9.0);
    write(&p("rope_bridge"), &l, &r);
    let (l, r) = boulder(12.0);
    write(&p("boulder"), &l, &r);
    let mut m = gen("boulder", "Temple boulder");
    let (l, r) = run(m.as_mut(), 10.0, |_, m| {
        set(m, "speed", 0.7);
        set(m, "distance", 0.15);
    });
    write(&p("boulder_steady"), &l, &r);
    let (l, r) = door();
    write(&p("stone_door"), &l, &r);
    let (l, r) = events("pressure_plate", "", &[0.2, 1.4, 2.6], 3.6, &[("power", 0.9)]);
    write(&p("pressure_plate"), &l, &r);
    let (l, r) = events("dart_trap", "", &[0.2, 1.6], 3.0, &[("flight", 0.4)]);
    write(&p("dart_trap"), &l, &r);
    let (l, r) = events("dart_trap", "Volley", &[0.2], 2.0, &[("flight", 0.5)]);
    write(&p("dart_volley"), &l, &r);
    let (l, r) = events("spikes", "", &[0.2, 1.5], 3.0, &[]);
    write(&p("spikes"), &l, &r);
    let (l, r) = collapse(14.0);
    write(&p("temple_collapse"), &l, &r);
    let mut m = gen("bush", "");
    let (l, r) = run(m.as_mut(), 6.0, |t, m| set(m, "speed", if (0.5..4.5).contains(&t) { 0.8 } else { 0.0 }));
    write(&p("bush"), &l, &r);
    let mut m = gen("quicksand", "");
    let (l, r) = run(m.as_mut(), 8.0, |t, m| {
        set(m, "depth", (t / 8.0).min(1.0));
        set(m, "struggle", 0.7);
    });
    write(&p("quicksand"), &l, &r);
    let (l, r) = events("mushroom", "", &[0.2, 1.2, 2.2], 3.4, &[]);
    write(&p("mushroom"), &l, &r);
    let mut m = gen("climb", "");
    let (l, r) = run(m.as_mut(), 6.0, |t, m| set(m, "speed", if (0.3..5.0).contains(&t) { 0.7 } else { 0.0 }));
    write(&p("climb"), &l, &r);
}

/// Adds `src` into `dst` from `at` seconds, times `g`.
fn mix(dst: &mut (Vec<f32>, Vec<f32>), src: &(Vec<f32>, Vec<f32>), at: f32, g: f32) {
    let o = (at * SR) as usize;
    for i in 0..src.0.len() {
        if o + i < dst.0.len() {
            dst.0[o + i] += src.0[i] * g;
            dst.1[o + i] += src.1[i] * g;
        }
    }
}

/// The story of the demo film (seconds): jump at 0.5, grab the vine at 1.0 and yell, swing,
/// let go at 6.5 and land on the rope bridge, cross it, step on a pressure plate at 11.5, darts
/// at 11.9 and 12.5, a boulder rolls in from 13, the temple starts to rumble from 16.
fn demo(out: &str) {
    let secs = 24.0;
    let n = (secs * SR) as usize;
    let mut mixbus = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut v = gen("explorer_voice", "");
    let calls = [(0.5, 0.0, 0.7), (1.05, 4.0, 0.9), (6.55, 0.0, 0.6), (7.25, 1.0, 0.6), (12.05, 3.0, 0.9), (14.6, 3.0, 1.0)];
    let voice = run(v.as_mut(), secs, |t, m| {
        for &(at, kind, power) in calls.iter() {
            if fire_at(t, &[at]) {
                m.set_param_by_name("call/kind", kind);
                set(m, "power", power);
                m.trigger();
            }
        }
    });
    mix(&mut mixbus, &voice, 0.0, 0.9);
    let mut vn = gen("vine", "Thick liana");
    let vine = run(vn.as_mut(), 8.0, |t, m| {
        let held = (1.0..6.5).contains(&t);
        let amp = if held { 0.95 * (1.0 - (-(t - 1.0) / 0.5).exp()) } else { 0.0 };
        let (s, a, ten) = pendulum(t - 1.0 + 0.65, 2.6, amp);
        set(m, "swing", if held { s } else { 0.0 });
        set(m, "angle", a);
        set(m, "tension", if held { ten } else { 0.1 });
        set(m, "grab", if held { 1.0 } else { 0.0 });
    });
    mix(&mut mixbus, &vine, 0.0, 1.0);
    let mut b = gen("rope_bridge", "Old and loose");
    let steps: Vec<f32> = (0..9).map(|k| 0.0 + k as f32 * 0.38).collect();
    let bridge = run(b.as_mut(), 5.0, |t, m| {
        set(m, "sway", 0.35);
        set(m, "load", 0.6);
        if fire_at(t, &steps) {
            m.trigger();
        }
    });
    mix(&mut mixbus, &bridge, 7.2, 0.9);
    let plate = events("pressure_plate", "Big slab", &[0.0], 1.5, &[("power", 1.0)]);
    mix(&mut mixbus, &plate, 11.5, 1.0);
    let darts = events("dart_trap", "", &[0.0, 0.6], 2.0, &[("flight", 0.35)]);
    mix(&mut mixbus, &darts, 11.9, 0.9);
    let mut bo = gen("boulder", "Temple boulder");
    let boulder = run(bo.as_mut(), 11.0, |t, m| {
        set(m, "speed", (0.3 + 0.7 * (t / 1.5)).min(1.0));
        set(m, "distance", (1.0 - t / 4.0).max(0.1));
    });
    mix(&mut mixbus, &boulder, 13.0, 1.0);
    let mut c = gen("temple_collapse", "");
    let col = run(c.as_mut(), 8.0, |t, m| set(m, "intensity", (t / 5.0).min(1.0)));
    mix(&mut mixbus, &col, 16.0, 0.9);
    // Fades at the ends.
    for i in 0..n {
        let t = i as f32 / SR;
        let g = (t / 0.05).min(1.0) * ((secs - t) / 1.0).clamp(0.0, 1.0);
        mixbus.0[i] = (mixbus.0[i] * g).tanh();
        mixbus.1[i] = (mixbus.1[i] * g).tanh();
    }
    write(out, &mixbus.0, &mixbus.1);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("scenes") => scenes(&args[1]),
        Some("demo") => demo(&args[1]),
        _ => eprintln!("usage: render_platformer scenes OUT_DIR | demo out.wav"),
    }
}
