//! Fantasy sounds, each with its main input swept, the way a game drives them:
//!   cargo run -p brusverk-core --example render_fantasy --release -- scenes OUT_DIR
//!   cargo run -p brusverk-core --example render_fantasy --release -- one NAME OUT.wav
//!
//! `scenes` writes one 48 kHz stereo WAV per sound (`fantasy_<name>.wav`) and `fantasy_reel.wav`,
//! all of them in a row with a gap.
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

fn gen(name: &str) -> Box<dyn Model> {
    generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"))
}

fn set(m: &mut dyn Model, k: &str, v: f32) {
    assert!(m.set_input_by_name(k, v), "{}: no input {k}", m.desc().name);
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

fn at(t: f32, when: f32) -> bool {
    when >= t && when < t + FRAME as f32 / SR
}

/// Triggers at `times`, setting the inputs `vals(k)` before trigger `k`.
fn shots(name: &str, times: &[f32], secs: f32, vals: impl Fn(usize) -> Vec<(&'static str, f32)>) -> (Vec<f32>, Vec<f32>) {
    let mut m = gen(name);
    run(m.as_mut(), secs, |t, m| {
        for (k, &w) in times.iter().enumerate() {
            if at(t, w) {
                for (i, v) in vals(k) {
                    set(m, i, v);
                }
                m.trigger();
            }
        }
    })
}

/// `n` triggers `gap` apart with input `input` swept from `lo` to `hi`, other inputs fixed.
fn sweep(name: &str, input: &'static str, lo: f32, hi: f32, n: usize, gap: f32, fixed: &[(&'static str, f32)]) -> (Vec<f32>, Vec<f32>) {
    let times: Vec<f32> = (0..n).map(|k| 0.2 + gap * k as f32).collect();
    let fixed = fixed.to_vec();
    shots(name, &times, 0.2 + gap * n as f32 + 0.8, move |k| {
        let mut v = fixed.clone();
        v.push((input, lo + (hi - lo) * k as f32 / (n - 1).max(1) as f32));
        v
    })
}

fn scene(name: &str) -> (Vec<f32>, Vec<f32>) {
    match name {
        "swing" => {
            // Each object at rising speed.
            let times: Vec<f32> = (0..12).map(|k| 0.2 + 0.55 * k as f32).collect();
            shots("swing", &times, 7.2, |k| vec![("object", [0.0, 0.5, 1.0][k / 4]), ("speed", 0.3 + 0.7 * (k % 4) as f32 / 3.0), ("size", 0.5)])
        }
        "blade_clang" => {
            let times: Vec<f32> = (0..8).map(|k| 0.2 + 0.9 * k as f32).collect();
            shots("blade_clang", &times, 8.5, |k| vec![("force", 0.3 + 0.7 * (k % 4) as f32 / 3.0), ("glance", if k < 4 { 0.1 } else { 0.9 }), ("target", if k == 7 { 1.0 } else { 0.0 })])
        }
        "blade_draw" => shots("blade_draw", &[0.2, 1.6, 3.0, 4.2], 5.5, |k| vec![("speed", [0.3, 0.8, 0.8, 0.6][k]), ("sheath", [1.0, 1.0, 0.0, 1.0][k]), ("out", if k == 3 { 0.0 } else { 1.0 })]),
        "staff_knock" => sweep("staff_knock", "surface", 0.0, 1.0, 6, 0.6, &[("force", 0.8)]),
        "shield_block" => {
            let times: Vec<f32> = (0..6).map(|k| 0.2 + 0.8 * k as f32).collect();
            shots("shield_block", &times, 5.6, |k| vec![("material", if k < 3 { 0.0 } else { 1.0 }), ("force", 0.4 + 0.3 * (k % 3) as f32), ("edge", 0.5)])
        }
        "bow" => {
            let mut m = gen("bow");
            run(m.as_mut(), 6.0, |t, m| {
                // Two draws: slow to full, then a half draw, each released.
                let d = if t < 0.3 { 0.0 } else if t < 1.8 { ((t - 0.3) / 1.2).min(1.0) } else if t < 2.4 { 1.0 } else if t < 3.4 { 0.0 } else if t < 4.0 { ((t - 3.4) / 0.5).min(0.5) } else if t < 4.4 { 0.5 } else { 0.0 };
                set(m, "draw", d);
            })
        }
        "arrow_hit" => {
            let times: Vec<f32> = (0..6).map(|k| 0.2 + 0.8 * k as f32).collect();
            shots("arrow_hit", &times, 5.6, |k| vec![("target", [0.0, 0.0, 0.5, 0.5, 1.0, 1.0][k]), ("flyby", if k % 2 == 1 { 1.0 } else { 0.0 }), ("force", 0.85)])
        }
        "armour" => {
            let mut m = gen("armour");
            run(m.as_mut(), 12.0, |t, m| {
                // Each material: walk, then run.
                let k = (t / 3.0) as usize;
                set(m, "material", [0.0, 0.33, 0.67, 1.0][k.min(3)]);
                set(m, "speed", if t % 3.0 < 1.5 { 0.4 } else { 1.0 });
            })
        }
        "spell_charge" => {
            let mut m = gen("spell_charge");
            run(m.as_mut(), 12.0, |t, m| {
                let k = (t / 2.0) as usize;
                set(m, "element", k.min(5) as f32 / 5.0);
                set(m, "charge", ((t % 2.0) / 1.6).min(1.0));
            })
        }
        "spell_cast" => {
            let times: Vec<f32> = (0..6).map(|k| 0.2 + 1.6 * k as f32).collect();
            shots("spell_cast", &times, 10.5, |k| vec![("element", k as f32 / 5.0), ("power", 0.9)])
        }
        "heal" => sweep("heal", "power", 0.2, 1.0, 3, 1.8, &[]),
        "teleport" => shots("teleport", &[0.2, 1.4, 2.6], 4.0, |k| vec![("arrive", if k == 1 { 1.0 } else { 0.0 }), ("power", [0.9, 0.9, 0.4][k])]),
        "enchant" => shots("enchant", &[0.2, 1.4], 4.8, |k| vec![("length", [0.1, 0.8][k]), ("power", 0.8)]),
        "magic_shield" => {
            let mut m = gen("magic_shield");
            run(m.as_mut(), 7.0, |t, m| {
                set(m, "strength", if t < 0.3 { 0.0 } else { ((t - 0.3) / 0.6).min(1.0) });
                set(m, "damage", ((t - 4.0) / 2.0).clamp(0.0, 1.0));
                for (w, f) in [(1.5, 0.4), (2.4, 0.9), (3.4, 0.7), (5.0, 0.8)] {
                    if at(t, w) {
                        set(m, "impact", f);
                        m.trigger();
                    }
                }
            })
        }
        "portal" => {
            let mut m = gen("portal");
            run(m.as_mut(), 8.0, |t, m| set(m, "intensity", (t / 6.0).min(1.0)))
        }
        "crystal" => {
            let mut m = gen("crystal");
            run(m.as_mut(), 7.0, |t, m| {
                set(m, "glow", (t / 4.0).min(1.0));
                if at(t, 4.5) {
                    m.trigger();
                }
            })
        }
        "potion" => shots("potion", &[0.2, 0.9, 2.0], 4.2, |k| vec![("action", [0.0, 0.5, 1.0][k]), ("fill", 0.8)]),
        "cauldron" => {
            let mut m = gen("cauldron");
            run(m.as_mut(), 10.0, |t, m| {
                set(m, "heat", (t / 6.0).min(1.0));
                set(m, "magic", if t > 7.0 { 1.0 } else { 0.0 });
            })
        }
        "page" => shots("page", &[0.2, 1.0, 1.8], 4.6, |k| vec![("kind", if k == 2 { 1.0 } else { 0.0 }), ("speed", [0.3, 0.9, 0.5][k])]),
        "chest" => shots("chest", &[0.2, 2.6], 4.2, |k| vec![("open", 1.0 - k as f32), ("treasure", 0.9), ("lock", 0.8), ("speed", 0.4)]),
        "torch" => {
            let mut m = gen("torch");
            run(m.as_mut(), 7.0, |t, m| {
                // Burning, then waved about.
                let s = if t > 3.0 { (0.5 + 0.5 * (t * 5.0).sin()).powi(2) } else { 0.0 };
                set(m, "swing", s);
            })
        }
        "lever" => sweep("lever", "force", 0.3, 1.0, 3, 1.4, &[("rust", 0.5)]),
        "portcullis" => {
            let mut m = gen("portcullis");
            run(m.as_mut(), 9.0, |t, m| {
                set(m, "raise", if t < 4.5 { 1.0 } else { 0.0 });
                set(m, "move", if (0.3..3.8).contains(&t) { 0.5 } else if (5.0..6.6).contains(&t) { 1.0 } else { 0.0 });
            })
        }
        _ => panic!("no scene {name}"),
    }
}

pub const SOUNDS: [&str; 23] = [
    "swing", "blade_clang", "blade_draw", "staff_knock", "shield_block", "bow", "arrow_hit", "armour", "spell_charge", "spell_cast", "heal", "teleport",
    "enchant", "magic_shield", "portal", "crystal", "potion", "cauldron", "page", "chest", "torch", "lever", "portcullis",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("plain") => {
            // Any generator at its default inputs (`name=value` pairs override), triggered at 0.2 s.
            let mut m = gen(&args[1]);
            let over: Vec<(String, f32)> = args[3..].iter().filter_map(|a| a.split_once('=').map(|(k, v)| (k.to_string(), v.parse().unwrap()))).collect();
            let (l, r) = run(m.as_mut(), 4.0, |t, m| {
                for (k, v) in &over {
                    m.set_input_by_name(k, *v);
                }
                if at(t, 0.2) {
                    m.trigger();
                }
            });
            write(&args[2], &l, &r);
        }
        Some("bench") => {
            // Seconds to render 10 s of each generator (inputs at 0.8), all of the library.
            for name in generators::NAMES {
                let mut m = gen(name);
                for i in 0..m.desc().inputs.len() {
                    m.set_input(i, 0.8);
                }
                let mut buf = vec![0.0; 512];
                let t = std::time::Instant::now();
                for _ in 0..(10.0 * SR) as usize / 512 {
                    m.render_mono(&mut buf);
                }
                println!("{:8.4} {name}", t.elapsed().as_secs_f32());
            }
        }
        Some("lengths") => {
            // Per one-shot and preset: reported length against the longest actual ring over
            // input corners, and whether the all-ones trigger is still audible after a third.
            for name in SOUNDS {
                let probe = gen(name);
                if !probe.desc().one_shot {
                    continue;
                }
                let n = probe.desc().inputs.len();
                for preset in 0..probe.desc().presets.len() {
                    let mut lm = gen(name);
                    lm.load_preset(preset);
                    let len = lm.length_secs().unwrap();
                    let (mut worst, mut late) = (0.0f32, 0.0f32);
                    for corner in 0..(1u32 << n) {
                        let mut m = gen(name);
                        m.load_preset(preset);
                        for i in 0..n {
                            m.set_input(i, if corner >> i & 1 == 1 { 1.0 } else { 0.0 });
                        }
                        m.set_input(1, 0.0);
                        m.trigger();
                        let mut buf = vec![0.0; 480];
                        let mut t = 0.0;
                        let mut peak_late = 0.0f32;
                        while !m.is_finished() && t < 20.0 {
                            m.render_mono(&mut buf);
                            if t > len / 3.0 {
                                peak_late = peak_late.max(buf.iter().fold(0.0f32, |a, v| a.max(v.abs())));
                            }
                            t += 0.01;
                        }
                        worst = worst.max(t);
                        if corner == (1 << n) - 1 - 2 {
                            late = peak_late;
                        }
                    }
                    let bad = if worst > len || late < 2e-4 { "  <-- BAD" } else { "" };
                    println!("{name:14} {:16} length {len:5.2}  worst {worst:5.2}  late {late:.1e}{bad}", lm.desc().presets[preset].name);
                }
            }
        }
        Some("one") => {
            let (l, r) = scene(&args[1]);
            write(&args[2], &l, &r);
        }
        _ => {
            let dir = args.get(1).cloned().unwrap_or_else(|| ".".into());
            let (mut rl, mut rr) = (Vec::new(), Vec::new());
            for name in SOUNDS {
                let (l, r) = scene(name);
                write(&format!("{dir}/fantasy_{name}.wav"), &l, &r);
                rl.extend_from_slice(&l);
                rr.extend_from_slice(&r);
                rl.extend(std::iter::repeat(0.0).take(SR as usize / 2));
                rr.extend(std::iter::repeat(0.0).take(SR as usize / 2));
            }
            write(&format!("{dir}/fantasy_reel.wav"), &rl, &rr);
        }
    }
}
