//! `animal_call`: the traits that make each transcribed call recognisable.
use brusverk_core::generators;

const SR: f32 = 48000.0;

fn sing(preset: &str, inputs: &[(&str, f32)]) -> Vec<f32> {
    let mut m = generators::create("animal_call", SR).unwrap();
    m.load_preset(m.desc().preset_index(preset).unwrap());
    m.set_param_by_name("space/room", 0.0);
    for (k, v) in inputs {
        assert!(m.set_input_by_name(k, *v));
    }
    m.snap();
    m.trigger();
    let mut x = vec![0.0; (m.length_secs().unwrap() * SR) as usize];
    for b in x.chunks_mut(256) {
        m.render_mono(b);
    }
    x
}

/// Share of the energy between `lo` and `hi` Hz (Goertzel-free: a plain DFT over windows).
fn share(x: &[f32], lo: f32, hi: f32) -> f32 {
    let n = 2048;
    let mut p = vec![0.0f32; 512];
    let step = 23.4375 * 2.0;
    for w in x.chunks_exact(n).filter(|w| w.iter().any(|v| v.abs() > 1e-3)).step_by(3) {
        for (k, p) in p.iter_mut().enumerate().skip(1) {
            let d = core::f32::consts::TAU * k as f32 * step / SR;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in w.iter().enumerate() {
                let h = 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / n as f32).cos();
                let (s, c) = (d * i as f32).sin_cos();
                re += v * h * c;
                im += v * h * s;
            }
            *p += re * re + im * im;
        }
    }
    let sum = |a: f32, b: f32| p.iter().enumerate().filter(|(k, _)| (*k as f32 * step) >= a && (*k as f32 * step) < b).map(|(_, v)| v).sum::<f32>();
    sum(lo, hi) / sum(0.0, 24000.0)
}

#[test]
fn every_call_sits_where_the_animal_does() {
    // (preset, band that holds the call in the recording, least share of the energy in it)
    for (preset, lo, hi, least) in [
        ("Howler troop", 250.0, 1500.0, 0.75),
        ("Howler barks", 250.0, 1500.0, 0.75),
        ("Macaw", 1000.0, 6000.0, 0.75),
        ("Bats", 7000.0, 20000.0, 0.7),
        ("Big cat roar", 200.0, 1800.0, 0.7),
        ("Big cat growl", 50.0, 700.0, 0.7),
        ("Jaguar saw", 80.0, 700.0, 0.8),
        ("Boar squeal", 500.0, 6000.0, 0.75),
        ("Snake hiss", 1800.0, 16000.0, 0.7),
        ("Bellow", 40.0, 500.0, 0.8),
    ] {
        let s = share(&sing(preset, &[]), lo, hi);
        println!("{preset}: {s:.2}");
        assert!(s > least, "{preset}: {s:.2} of the energy in {lo}..{hi} Hz");
    }
}

#[test]
fn no_two_calls_are_the_same_and_all_end() {
    let desc = generators::create("animal_call", SR).unwrap().desc().clone();
    for p in &desc.presets {
        for size in [0.0, 0.5, 1.0] {
            let (a, b) = (sing(&p.name, &[("size", size), ("excitement", 1.0)]), sing(&p.name, &[("size", size), ("excitement", 1.0)]));
            assert!(a != b, "{} repeats itself", p.name);
            let peak = a.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.1 && peak <= 1.0, "{} peaks at {peak}", p.name);
            assert!(a[a.len() - 480..].iter().all(|v| v.abs() < 1e-3), "{} is cut off at size {size}", p.name);
        }
    }
}

#[test]
fn a_giant_is_lower_than_a_small_one() {
    // Some calls pick a random take.
    const CALLS: usize = 16;
    for p in ["Bellow", "Boar grunt", "Macaw"] {
        let low = |s: f32| (0..CALLS).map(|_| share(&sing(p, &[("size", s), ("excitement", 0.0)]), 0.0, if p == "Macaw" { 2000.0 } else if p == "Bellow" { 150.0 } else { 800.0 })).sum::<f32>() / CALLS as f32;
        let (giant, small) = (low(1.0), low(0.0));
        assert!(giant > small, "{p}: {giant} {small}");
    }
}
