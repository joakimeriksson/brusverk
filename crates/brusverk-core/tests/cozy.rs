//! Cozy and farming sounds: the defining traits, measured the way the CC0 references were (see the
//! docs of `generators::cozy` and its submodules for the numbers and their sources).
//!
//! * Animals: a big dog barks lower than a small one and excitement adds barks; a meow's formants
//!   fall through the call; a purr pulses at ~26 Hz; a goat's tremolo is fast and deep, a sheep's
//!   shallow; a moo sits near 180 Hz; ducks quack about 4.5 times a second; a crow is long.
//! * Work: a nail rings higher as it goes in; a saw strokes at its rate and stops at speed 0; a
//!   split log goes on crackling after the hit; coins add clinks with `amount`.
//! * Kitchen: a kettle whistles near 2.5 kHz only when hot; frying is bright, digging, chopping,
//!   carts and water wheels are not.
//! * A door creaks in a buzz of ~40 Hz stick-slip pulses.
//! * Every continuous sound with an "off" input is silent there; flocks and herds are stereo.
use brusverk_core::generators::{self, cozy};
use brusverk_core::Model;

const SR: f32 = 48000.0;

fn create(name: &str, preset: &str, inputs: &[(&str, f32)], params: &[(&str, f32)]) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"));
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("{name} has no preset {preset}"));
    m.load_preset(i);
    for (k, v) in params {
        assert!(m.set_param_by_name(k, *v), "{name}: no param {k}");
    }
    for (k, v) in inputs {
        assert!(m.set_input_by_name(k, *v), "{name}: no input {k}");
    }
    m.snap();
    m
}

fn render(m: &mut dyn Model, secs: f32) -> Vec<f32> {
    let mut x = vec![0.0; (secs * SR) as usize];
    for c in x.chunks_mut(256) {
        m.render_mono(c);
    }
    x
}

fn event(name: &str, preset: &str, inputs: &[(&str, f32)], params: &[(&str, f32)], secs: f32) -> Vec<f32> {
    let mut m = create(name, preset, inputs, params);
    m.trigger();
    render(m.as_mut(), secs)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |a, s| a.max(s.abs()))
}

/// In-place radix-2 FFT of a power-of-two length.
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
    let mut size = 2;
    while size <= n {
        let ang = -core::f32::consts::TAU / size as f32;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let (wr, wi) = ((ang * k as f32).cos(), (ang * k as f32).sin());
                let (a, b) = (start + k, start + k + size / 2);
                let (tr, ti) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        size *= 2;
    }
}

/// Average power spectrum (Hann windows of `n`, half overlap) of a signal at `sr`: (df, power).
fn welch_at(x: &[f32], n: usize, sr: f32) -> (f32, Vec<f32>) {
    let mut p = vec![0.0f32; n / 2];
    let w: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
    let mut s = 0;
    let mut count = 0;
    while s + n <= x.len() {
        let mut re: Vec<f32> = x[s..s + n].iter().zip(&w).map(|(a, b)| a * b).collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        for k in 0..n / 2 {
            p[k] += re[k] * re[k] + im[k] * im[k];
        }
        count += 1;
        s += n / 2;
    }
    p.iter_mut().for_each(|v| *v /= count.max(1) as f32);
    (sr / n as f32, p)
}

fn welch(x: &[f32], n: usize) -> (f32, Vec<f32>) {
    welch_at(x, n, SR)
}

fn centroid(x: &[f32]) -> f32 {
    let (df, p) = welch(x, 2048);
    let total: f32 = p.iter().sum();
    p.iter().enumerate().map(|(k, v)| k as f32 * df * v).sum::<f32>() / total.max(1e-20)
}

fn share_above(x: &[f32], hz: f32) -> f32 {
    let (df, p) = welch(x, 4096);
    let total: f32 = p.iter().sum();
    p.iter().enumerate().filter(|(k, _)| *k as f32 * df > hz).map(|(_, v)| v).sum::<f32>() / total.max(1e-20)
}

/// Strongest frequency between `lo` and `hi`.
fn dominant(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (df, p) = welch(x, 8192);
    let (mut best, mut at) = (0.0, 0.0);
    for (k, v) in p.iter().enumerate() {
        let f = k as f32 * df;
        if f >= lo && f <= hi && *v > best {
            best = *v;
            at = f;
        }
    }
    at
}

/// RMS envelope in `ms` frames.
fn envelope(x: &[f32], ms: f32) -> Vec<f32> {
    let hop = (SR * ms / 1000.0) as usize;
    x.chunks(hop).map(rms).collect()
}

/// Strongest envelope modulation rate between `lo` and `hi` Hz, with its share of the
/// modulation power in 1..80 Hz.
fn modulation(x: &[f32], lo: f32, hi: f32) -> (f32, f32) {
    let ms = 2.0;
    let env = envelope(x, ms);
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let e: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let n = 1 << ((e.len() as f32).log2().floor() as u32).min(12);
    let (df, p) = welch_at(&e, n.min(1024), 1000.0 / ms);
    let (mut best, mut at, mut total) = (0.0, 0.0, 0.0);
    for (k, v) in p.iter().enumerate() {
        let f = k as f32 * df;
        if (1.0..80.0).contains(&f) {
            total += v;
        }
        if f >= lo && f <= hi && *v > best {
            best = *v;
            at = f;
        }
    }
    (at, best / total.max(1e-20))
}

/// The envelope's strongest periodicity between `lo` and `hi` Hz by autocorrelation of the
/// 1 ms envelope (its mean removed): (rate, normalised correlation at that lag).
fn periodicity(x: &[f32], lo: f32, hi: f32) -> (f32, f32) {
    let env = envelope(x, 1.0);
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let e: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let r0: f32 = e.iter().map(|v| v * v).sum::<f32>().max(1e-20);
    let (mut best, mut at) = (-1.0, 0.0);
    for lag in (1000.0 / hi) as usize..=(1000.0 / lo) as usize {
        let r: f32 = e.iter().zip(&e[lag..]).map(|(a, b)| a * b).sum::<f32>() / r0;
        if r > best {
            best = r;
            at = 1000.0 / lag as f32;
        }
    }
    (at, best)
}

/// Onsets: rises of the 5 ms envelope above `db` below its peak, at least `gap` s apart.
fn onsets(x: &[f32], db: f32, gap: f32) -> Vec<f32> {
    let env = envelope(x, 5.0);
    let top = env.iter().fold(0.0f32, |a, v| a.max(*v));
    let th = top * 10f32.powf(-db / 20.0);
    let mut out = Vec::new();
    let mut last = -1.0;
    let mut above = false;
    for (i, v) in env.iter().enumerate() {
        let t = i as f32 * 0.005;
        if *v > th && !above && t - last > gap {
            out.push(t);
            last = t;
        }
        above = *v > th;
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The family
// ---------------------------------------------------------------------------------------------

const ANIMALS: [&str; 15] = ["dog_bark", "dog_whine", "dog_pant", "dog_growl", "cat_meow", "cat_purr", "cat_hiss", "rooster", "cow_moo", "sheep_bleat", "goat_bleat", "pig_grunt", "duck_quack", "chicken_flock", "herd"];
const WORK: [&str; 21] = [
    "chop", "saw", "hammer", "sizzle", "boil", "kettle", "door", "shop_bell", "coins", "dig", "watering_can", "harvest", "rustle", "fishing_cast", "reel", "bobber", "fish_splash", "windmill", "water_wheel", "cart", "chop",
];

#[test]
fn the_cozy_family_is_registered() {
    let descs = generators::describe_all();
    for name in ANIMALS {
        let d = descs.iter().find(|d| d.name == name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(d.category, "animals", "{name}");
    }
    for name in WORK {
        let d = descs.iter().find(|d| d.name == name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(d.category, "cozy", "{name}");
        assert!(d.presets.len() >= 3, "{name} needs presets");
    }
    // Every cozy event starts with power and distance, like every other event.
    for d in descs.iter().filter(|d| d.one_shot && (d.category == "cozy" || ANIMALS.contains(&d.name.as_str()))) {
        assert_eq!(d.inputs[0].name, "power", "{}", d.name);
        assert_eq!(d.inputs[1].name, "distance", "{}", d.name);
    }
    assert_eq!(cozy::farm::HERD_KINDS.len(), 5);
}

// ---------------------------------------------------------------------------------------------
// Animals
// ---------------------------------------------------------------------------------------------

#[test]
fn a_big_dog_barks_lower_and_excitement_adds_barks() {
    let bark = |size: f32, exc: f32| event("dog_bark", "Default", &[("size", size), ("excitement", exc)], &[("shape/variation", 0.0)], 3.0);
    let (small, big) = (bark(0.0, 0.0), bark(1.0, 0.0));
    let (fs, fb) = (dominant(&small, 250.0, 1500.0), dominant(&big, 250.0, 1500.0));
    assert!(fb < fs * 0.8, "big dog {fb} Hz should be well below a small one {fs} Hz");
    let calm = onsets(&bark(0.5, 0.0), 20.0, 0.12).len();
    let excited = onsets(&bark(0.5, 1.0), 20.0, 0.12).len();
    assert!(calm <= 2 && excited >= 4, "one bark calm ({calm}), a run excited ({excited})");
    // A bark lasts about 0.2 s.
    let one = bark(1.0, 0.0);
    let env = envelope(&one, 5.0);
    let top = env.iter().fold(0.0f32, |a, v| a.max(*v));
    let long = env.iter().filter(|v| **v > top * 0.1).count() as f32 * 0.005;
    assert!((0.1..0.35).contains(&long), "bark length {long}");
}

#[test]
fn a_meow_closes_its_mouth() {
    let x = event("cat_meow", "Default", &[("mood", 1.0)], &[("shape/variation", 0.0), ("space/room", 0.0)], 1.5);
    let env = envelope(&x, 10.0);
    let n = env.iter().rposition(|v| *v > 1e-3).unwrap_or(env.len()) * (SR as usize / 100);
    let (a, b) = (&x[n / 10..n * 4 / 10], &x[n * 6 / 10..n * 9 / 10]);
    let (ca, cb) = (centroid(a), centroid(b));
    assert!(cb < ca * 0.8, "centroid should fall through the meow: {ca} -> {cb}");
}

#[test]
fn a_purr_pulses_about_26_times_a_second() {
    let mut m = create("cat_purr", "Default", &[("contentment", 0.8)], &[]);
    let x = render(m.as_mut(), 4.0);
    let (rate, share) = modulation(&x[SR as usize..], 15.0, 60.0);
    assert!((22.0..31.0).contains(&rate) || (44.0..60.0).contains(&rate), "purr pulse rate {rate}");
    assert!(share > 0.05, "purr pulses too weak: {share}");
    assert!(centroid(&x) < 800.0, "a purr is low: {}", centroid(&x));
}

#[test]
fn a_goat_trembles_fast_and_deep_and_a_sheep_does_not() {
    let goat = event("goat_bleat", "Default", &[("size", 0.0), ("mood", 0.0)], &[("shape/variation", 0.0), ("space/room", 0.0)], 1.0);
    let sheep = event("sheep_bleat", "Default", &[("size", 0.5), ("mood", 0.0)], &[("shape/variation", 0.0), ("space/room", 0.0)], 1.8);
    let (gr, gs) = periodicity(&goat[2400..(0.55 * SR) as usize], 6.0, 16.0);
    let (_, ss) = periodicity(&sheep[(0.3 * SR) as usize..(1.2 * SR) as usize], 6.0, 16.0);
    assert!((8.0..14.0).contains(&gr), "goat tremolo {gr} Hz (recorded 9.5..13)");
    assert!(gs > ss + 0.2 && gs > 0.4, "goat tremolo ({gs}) should be far more regular and deep than the sheep's ({ss})");
    // Bleats are bright and buzzy, not a pure tone.
    assert!(share_above(&sheep, 1500.0) > 0.3, "a bleat is bright: {}", share_above(&sheep, 1500.0));
}

#[test]
fn a_moo_is_low_and_long() {
    let x = event("cow_moo", "Default", &[("mood", 0.6), ("size", 0.5)], &[("shape/variation", 0.0)], 3.0);
    let f = dominant(&x, 100.0, 400.0);
    assert!((140.0..400.0).contains(&f), "moo strongest component {f}");
    let env = envelope(&x, 10.0);
    let top = env.iter().fold(0.0f32, |a, v| a.max(*v));
    let long = env.iter().filter(|v| **v > top * 0.1).count() as f32 * 0.01;
    assert!(long > 1.4, "a moo lasts about 2 s: {long}");
    assert!(centroid(&x) < 1000.0);
}

#[test]
fn ducks_quack_about_four_times_a_second() {
    let x = event("duck_quack", "Default", &[("excitement", 1.0)], &[("shape/variation", 0.0), ("space/room", 0.0)], 2.0);
    let on = onsets(&x, 30.0, 0.12);
    assert!(on.len() >= 4, "a run of quacks: {on:?}");
    let gaps: Vec<f32> = on.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
    assert!((0.17..0.28).contains(&mean), "quack spacing {mean}");
}

#[test]
fn a_rooster_crows_for_about_two_seconds() {
    let x = event("rooster", "Default", &[("mood", 0.5)], &[("shape/variation", 0.0), ("space/room", 0.0)], 3.0);
    let env = envelope(&x, 10.0);
    let first = env.iter().position(|v| *v > 1e-3).unwrap() as f32 * 0.01;
    let last = env.iter().rposition(|v| *v > 1e-3).unwrap() as f32 * 0.01;
    assert!((1.4..2.6).contains(&(last - first)), "crow length {}", last - first);
    let f = dominant(&x, 400.0, 1200.0);
    assert!((550.0..900.0).contains(&f), "crow pitch {f}");
}

#[test]
fn hens_cluck_and_herds_are_stereo() {
    for (name, preset) in [("chicken_flock", "Free range"), ("herd", "Sheep"), ("herd", "Duck pond")] {
        let mut m = create(name, preset, &[("activity", 1.0), ("distance", 0.1)], &[]);
        let n = (6.0 * SR) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            m.render_stereo(a, b);
        }
        assert!(rms(&l) > 0.003 && rms(&r) > 0.003, "{name}/{preset} too quiet");
        assert!(l != r, "{name}/{preset} should be stereo");
        let mut quiet = create(name, preset, &[("activity", 0.0)], &[]);
        let x = render(quiet.as_mut(), 4.0);
        assert!(rms(&x[SR as usize * 2..]) < 1e-4, "{name}: activity 0 is a quiet field");
    }
}

// ---------------------------------------------------------------------------------------------
// Work
// ---------------------------------------------------------------------------------------------

#[test]
fn a_nail_rings_higher_as_it_goes_in() {
    let ring = |depth: f32| {
        let x = event("hammer", "Default", &[("depth", depth)], &[("shape/variation", 0.0), ("space/room", 0.0), ("board/level", 0.0)], 0.4);
        dominant(&x, 1000.0, 2500.0)
    };
    let (a, b) = (ring(0.0), ring(1.0));
    assert!(b > a * 1.1 && b < a * 1.35, "nail ring {a} -> {b} Hz (recorded: up 10..20 %)");
    assert!((cozy::wood::nail_hz(0.0, 0.5) - 1320.0).abs() < 1.0);
}

#[test]
fn a_saw_strokes_at_its_rate_and_stops() {
    let mut m = create("saw", "Default", &[("speed", 1.0), ("pressure", 0.7), ("size", 0.5)], &[]);
    let x = render(m.as_mut(), 6.0);
    // Two strokes (push, pull) per cycle: stroke/rate_hz 2 at full speed is 4 strokes a second.
    let (rate, _) = modulation(&x[SR as usize..], 1.5, 8.0);
    assert!((2.5..5.5).contains(&rate), "saw strokes {rate}/s");
    m.set_input_by_name("speed", 0.0);
    let _ = render(m.as_mut(), 1.5);
    let rest = render(m.as_mut(), 1.0);
    assert!(rms(&rest) < 1e-4, "speed 0 stops the saw: {}", rms(&rest));
}

#[test]
fn a_split_log_crackles_after_the_hit() {
    let after = |split: f32| {
        let x = event("chop", "Default", &[("split", split), ("size", 0.5)], &[("shape/variation", 0.0), ("space/room", 0.0)], 1.5);
        rms(&x[(0.2 * SR) as usize..(1.2 * SR) as usize]) / rms(&x[..(0.05 * SR) as usize])
    };
    let (stuck, split) = (after(0.0), after(1.0));
    assert!(split > stuck * 3.0, "a split goes on after the hit: {stuck} vs {split}");
}

#[test]
fn coins_add_clinks_with_amount() {
    // Clinking time: 5 ms frames within 30 dB of the loudest.
    let clinks = |amount: f32, purse: f32| {
        let x = event("coins", "Default", &[("amount", amount), ("purse", purse)], &[("shape/variation", 0.0), ("space/room", 0.0), ("counter/spin", 0.0)], 2.0);
        let env = envelope(&x, 5.0);
        let top = env.iter().fold(0.0f32, |a, v| a.max(*v));
        env.iter().filter(|v| **v > top * 0.03).count()
    };
    for purse in [0.0, 1.0] {
        let (one, many) = (clinks(0.0, purse), clinks(1.0, purse));
        assert!(many as f32 > one as f32 * 1.4, "purse {purse}: a handful clinks longer than one coin: {one} vs {many} frames");
    }
}

#[test]
fn a_kettle_whistles_only_when_hot() {
    let mut cold = create("kettle", "Default", &[("heat", 0.5)], &[]);
    let mut hot = create("kettle", "Default", &[("heat", 1.0)], &[]);
    let (c, h) = (render(cold.as_mut(), 3.0), render(hot.as_mut(), 3.0));
    let f = dominant(&h[SR as usize..], 1000.0, 6000.0);
    assert!((2300.0..2900.0).contains(&f), "whistle at {f} Hz (recorded 2.5..2.6 kHz)");
    assert!(share_above(&c, 2200.0) < 0.6, "no whistle at heat 0.5");
    assert!(rms(&h) > rms(&c) * 2.0);
}

#[test]
fn a_door_creaks_in_stick_slip_pulses() {
    let x = event("door", "Old creaky", &[("power", 0.3), ("action", 0.0)], &[("shape/variation", 0.0), ("space/room", 0.0), ("latch/level", 0.0)], 2.0);
    let (rate, share) = modulation(&x[(0.3 * SR) as usize..(1.5 * SR) as usize], 20.0, 80.0);
    assert!((25.0..70.0).contains(&rate), "creak pulse rate {rate}");
    assert!(share > 0.1, "creak pulses too weak: {share}");
}

#[test]
fn frying_is_bright_and_soil_wood_and_wheels_are_not() {
    let mut s = create("sizzle", "Default", &[("heat", 0.9)], &[]);
    let sz = render(s.as_mut(), 3.0);
    assert!(share_above(&sz, 2500.0) > 0.6, "frying is bright: {}", share_above(&sz, 2500.0));
    let dull = [
        ("dig", event("dig", "Default", &[], &[], 2.0)),
        ("chop", event("chop", "Default", &[], &[], 1.0)),
        ("cart", render(create("cart", "Default", &[("speed", 0.6), ("surface", 0.3)], &[]).as_mut(), 3.0)),
        ("water_wheel", render(create("water_wheel", "Default", &[("speed", 0.6)], &[]).as_mut(), 4.0)),
        ("boil", render(create("boil", "Default", &[("heat", 1.0)], &[]).as_mut(), 3.0)),
    ];
    for (name, x) in dull {
        assert!(share_above(&x, 2500.0) < 0.2, "{name} should not hiss: {}", share_above(&x, 2500.0));
    }
}

#[test]
fn continuous_sounds_fall_silent_when_off() {
    for (name, input) in [("dog_pant", "effort"), ("dog_growl", "anger"), ("cat_purr", "contentment"), ("saw", "speed"), ("sizzle", "heat"), ("watering_can", "flow"), ("windmill", "speed"), ("cart", "speed")] {
        let mut m = create(name, "Default", &[(input, 0.0)], &[]);
        let x = render(m.as_mut(), 3.0);
        assert!(rms(&x[2 * SR as usize..]) < 1e-3, "{name}: {input} 0 should be silent, rms {}", rms(&x[2 * SR as usize..]));
        let mut on = create(name, "Default", &[(input, 1.0)], &[]);
        let y = render(on.as_mut(), 3.0);
        assert!(rms(&y[SR as usize..]) > 0.005 && peak(&y) <= 1.0, "{name}: {input} 1 should sound, rms {}", rms(&y[SR as usize..]));
    }
}

#[test]
fn rustle_and_reel_follow_movement() {
    let level = |name: &str, input: &str, v: f32| {
        let mut m = create(name, "Default", &[(input, v)], &[]);
        rms(&render(m.as_mut(), 3.0)[SR as usize..])
    };
    assert!(level("rustle", "speed", 1.0) > level("rustle", "speed", 0.2) * 1.5);
    assert!(level("reel", "speed", 1.0) > level("reel", "speed", 0.2) * 1.3);
    assert!(level("reel", "speed", 0.0) < 1e-3);
}

#[test]
fn cozy_sounds_render_cheaply() {
    // Each sound at full inputs (events retriggered), timed alone; the family together must
    // take a small part of real time.
    let mut total = 0.0;
    let mut report = Vec::new();
    for name in ANIMALS.iter().chain(WORK.iter()) {
        let mut m = generators::create(name, SR).unwrap();
        for i in 0..m.desc().inputs.len() {
            m.set_input(i, 0.8);
        }
        m.snap();
        let mut buf = vec![0.0; 512];
        let start = std::time::Instant::now();
        for k in 0..(2.0 * SR) as usize / 512 {
            if k % 40 == 0 {
                m.trigger();
            }
            m.render_mono(&mut buf);
        }
        let t = start.elapsed().as_secs_f32();
        total += t;
        report.push((t, *name));
    }
    report.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("cozy family: {:.1}x real time together; slowest {:?}", 2.0 / total, &report[..5]);
    // Loose: a loaded machine slows it down (about 0.25 s when idle).
    assert!(total < 0.6, "the cozy family took {total} s for 2 s");
}
