//! Jungle creatures: the defining traits, measured the way the CC0 references were (see the docs
//! of `generators::jungle_creatures` and its submodules for the numbers and their sources).
//!
//! * Crocodile: the bellow pulses at 24..48 Hz (measured 24 and 33..43) with a dark spectrum and
//!   swells for about two seconds, and the water dances (bright spray) only in water; the jaw
//!   snap is two clacks 15..25 ms apart, short on land and with a slap in water; the hiss is
//!   broad breath; the tail splash rings on.
//! * Jaguar: the saw is 5..10 grunts 0.25..0.55 s apart, exhale and inhale in turn (the exhale
//!   louder), more and faster with anger; the growl breathes at about 3 Hz and brightens with
//!   anger.
//! * Parrot: squawks in the macaw's band (centroid 1..3 kHz, little above 6 kHz), screeches
//!   longer, whistles are clean tones at 1.2..3 kHz, chatter has speech's syllable rate.
//! * Toucan: the beak clacks twice, 35..75 ms apart; croaks sit near 1.6 kHz.
//! * Piranha: silent when calm; splashes and bites rise steeply with frenzy.
//! * Everything: bounded, click-free, real time; one-shots end silent, vary, and transpose.
use brusverk_core::generators::{
    self, jungle_creatures::crocodile::bellow_hz, jungle_creatures::jaguar::saw_count,
};
use brusverk_core::Model;

const SR: f32 = 48000.0;

fn create(
    name: &str,
    preset: &str,
    inputs: &[(&str, f32)],
    params: &[(&str, f32)],
) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap();
    let i = m
        .desc()
        .preset_index(preset)
        .unwrap_or_else(|| panic!("{name} has no preset {preset}"));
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

/// Trigger a one-shot and render it, after 20 ms of silence (so onsets at the start show).
fn call(
    name: &str,
    preset: &str,
    inputs: &[(&str, f32)],
    params: &[(&str, f32)],
    secs: f32,
) -> Vec<f32> {
    let mut m = create(name, preset, inputs, params);
    let mut x = render(m.as_mut(), 0.02);
    m.trigger();
    x.extend(render(m.as_mut(), secs));
    x
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |a, s| a.max(s.abs()))
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    if v.is_empty() {
        0.0
    } else {
        v[v.len() / 2]
    }
}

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

fn welch(x: &[f32], n: usize) -> (f32, Vec<f32>) {
    let mut p = vec![0.0f32; n / 2];
    let mut count = 0;
    let w: Vec<f32> = (0..n)
        .map(|i| 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / n as f32).cos())
        .collect();
    let mut s = 0;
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
    for v in p.iter_mut() {
        *v /= count.max(1) as f32;
    }
    (SR / n as f32, p)
}

fn centroid(x: &[f32]) -> f32 {
    let (df, p) = welch(x, 4096);
    let total: f32 = p.iter().sum();
    p.iter()
        .enumerate()
        .map(|(k, v)| k as f32 * df * v)
        .sum::<f32>()
        / total.max(1e-20)
}

fn share(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (df, p) = welch(x, 4096);
    let total: f32 = p.iter().sum();
    p.iter()
        .enumerate()
        .filter(|(k, _)| (*k as f32 * df) >= lo && (*k as f32 * df) < hi)
        .map(|(_, v)| v)
        .sum::<f32>()
        / total.max(1e-20)
}

/// Fundamental (Hz) and clarity of a frame by normalised autocorrelation between `lo` and `hi`.
fn f0(x: &[f32], lo: f32, hi: f32) -> (f32, f32) {
    let (lmin, lmax) = ((SR / hi) as usize, (SR / lo) as usize);
    let n = x.len().saturating_sub(lmax + 2);
    if n < 64 {
        return (0.0, 0.0);
    }
    let e0: f32 = x[..n].iter().map(|v| v * v).sum::<f32>() + 1e-12;
    let mut acf = vec![0.0f32; lmax + 2];
    for (l, a) in acf
        .iter_mut()
        .enumerate()
        .take(lmax + 2)
        .skip(lmin.saturating_sub(1))
    {
        let el: f32 = x[l..l + n].iter().map(|v| v * v).sum::<f32>() + 1e-12;
        *a = x[..n]
            .iter()
            .zip(&x[l..l + n])
            .map(|(a, b)| a * b)
            .sum::<f32>()
            / (e0 * el).sqrt();
    }
    let best = (lmin..=lmax).map(|l| acf[l]).fold(-1.0f32, f32::max);
    for l in lmin..=lmax {
        if acf[l] >= 0.85 * best && acf[l] >= acf[l - 1] && acf[l] >= acf[l + 1] {
            return (SR / l as f32, best);
        }
    }
    (0.0, best)
}

/// Low-pass (two one-poles) at `hz`.
fn lowpass(x: &[f32], hz: f32) -> Vec<f32> {
    let c = 1.0 - (-core::f32::consts::TAU * hz / SR).exp();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    x.iter()
        .map(|s| {
            a += (s - a) * c;
            b += (a - b) * c;
            b
        })
        .collect()
}

/// Median pulse rate (Hz) of the loud frames of `x`, low-passed at `lp`.
fn pulse_hz(x: &[f32], lo: f32, hi: f32, lp: f32) -> (f32, f32) {
    let y = lowpass(x, lp);
    let win = (0.2 * SR) as usize;
    let p = peak(&y);
    let (mut fs, mut cs) = (Vec::new(), Vec::new());
    let mut s = 0;
    while s + win <= y.len() {
        let fr = &y[s..s + win];
        if rms(fr) > 0.15 * p {
            let (f, c) = f0(fr, lo, hi);
            if f > 0.0 {
                fs.push(f);
                cs.push(c);
            }
        }
        s += win / 4;
    }
    (median(fs), median(cs))
}

/// Envelope in dB, `ms` frames.
fn env_db(x: &[f32], ms: f32) -> Vec<f32> {
    let n = (ms / 1000.0 * SR) as usize;
    x.chunks(n)
        .map(|c| 10.0 * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32 + 1e-20).log10())
        .collect()
}

/// Onsets (s): the 1 ms envelope jumping `jump` dB above its level 8 ms before, within `range`
/// dB of the loudest, at least `gap` s apart.
fn onsets(x: &[f32], gap: f32, jump: f32, range: f32) -> Vec<f32> {
    let e = env_db(x, 1.0);
    let top = e.iter().cloned().fold(-200.0f32, f32::max);
    let mut out: Vec<f32> = Vec::new();
    for i in 8..e.len() {
        if e[i] > top - range && e[i] - e[i - 8] > jump {
            let t = i as f32 / 1000.0;
            if out.last().is_none_or(|&l| t - l > gap) {
                out.push(t);
            }
        }
    }
    out
}

/// Seconds the 10 ms envelope stays within `db` of its peak (first to last frame).
fn span(x: &[f32], db: f32) -> f32 {
    let e = env_db(x, 10.0);
    let top = e.iter().cloned().fold(-200.0f32, f32::max);
    let on: Vec<usize> = e
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > top - db)
        .map(|(i, _)| i)
        .collect();
    (on.last().unwrap() - on.first().unwrap()) as f32 * 0.01
}

// ---------------------------------------------------------------------------------------------
// Crocodile
// ---------------------------------------------------------------------------------------------

#[test]
fn the_bellow_pulses_low_and_swells_for_two_seconds() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..3 {
        for size in [0.0, 0.6, 1.0] {
            let x = call(
                "crocodile",
                "Bellow",
                &[("size", size), ("in_water", 0.0)],
                &[("shape/variation", 0.0)],
                4.0,
            );
            let (hz, clarity) = pulse_hz(&x, 15.0, 120.0, 400.0);
            let want = bellow_hz(size);
            println!("bellow size {size}: pulse {hz:.1} Hz (want ~{want:.1}) clarity {clarity:.2}, centroid {:.0} Hz, span {:.2} s", centroid(&x), span(&x, 10.0));
            assert!(
                (20.0..=50.0).contains(&hz),
                "size {size}: the bellow pulses at {hz:.1} Hz"
            );
            assert!(
                (hz / want - 1.0).abs() < 0.15,
                "size {size}: pulse {hz:.1} Hz, want about {want:.1}"
            );
            assert!(
                clarity > 0.55,
                "size {size}: a steady pulse (clarity {clarity:.2})"
            );
            // Dark: the recordings' centroid is 160..210 Hz once the infrasound is gone.
            assert!(
                centroid(&x) < 400.0,
                "size {size}: centroid {:.0} Hz",
                centroid(&x)
            );
            assert!(
                share(&x, 1000.0, 24000.0) < 0.02,
                "size {size}: too bright above 1 kHz"
            );
            let s = span(&x, 10.0);
            assert!((1.0..=3.0).contains(&s), "size {size}: swells for {s:.2} s");
        }
        assert!(
            bellow_hz(1.0) < bellow_hz(0.6) && bellow_hz(0.6) < bellow_hz(0.0),
            "bigger crocodiles bellow lower"
        );
    }
}

#[test]
fn the_water_dances_only_in_water() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let wet = call("crocodile", "Bellow", &[("in_water", 1.0)], &[], 3.5);
        let dry = call("crocodile", "Bellow", &[("in_water", 0.0)], &[], 3.5);
        let (sw, sd) = (share(&wet, 2500.0, 12000.0), share(&dry, 2500.0, 12000.0));
        println!("spray share above 2.5 kHz: in water {sw:.2e}, on land {sd:.2e}");
        assert!(
            sw > 20.0 * sd.max(1e-9),
            "the water dancing adds spray: {sw:.2e} vs {sd:.2e}"
        );
    }
}

#[test]
fn a_jaw_snap_is_two_clacks_and_slaps_the_water() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let land = call(
            "crocodile",
            "Jaw snap",
            &[("in_water", 0.0)],
            &[("space/room", 0.0)],
            1.5,
        );
        let on = onsets(&land, 0.008, 10.0, 30.0);
        println!("snap onsets {on:?}");
        assert!(on.len() >= 2, "teeth, then jaws: {on:?}");
        let gap = on[1] - on[0];
        assert!(
            (0.010..=0.032).contains(&gap),
            "the clacks are {gap:.3} s apart"
        );
        // On land it is over quickly: 99 % of the energy in the first 0.3 s.
        let e: f32 = land.iter().map(|v| v * v).sum();
        let early: f32 = land[..(0.3 * SR) as usize].iter().map(|v| v * v).sum();
        assert!(
            early / e > 0.99,
            "a dry snap is short ({:.3} in 0.3 s)",
            early / e
        );
        // In water the slap rings on.
        let wet = call(
            "crocodile",
            "Jaw snap",
            &[("in_water", 1.0)],
            &[("space/room", 0.0)],
            1.5,
        );
        let tail = |x: &[f32]| rms(&x[(0.3 * SR) as usize..(0.8 * SR) as usize]);
        assert!(
            tail(&wet) > 10.0 * tail(&land),
            "in water the slap follows: {:.2e} vs {:.2e}",
            tail(&wet),
            tail(&land)
        );
    }
}

#[test]
fn the_hiss_is_broad_breath() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let x = call("crocodile", "Hiss", &[], &[], 2.5);
        let c = centroid(&x);
        let s = span(&x, 10.0);
        println!(
            "hiss: centroid {c:.0} Hz, span {s:.2} s, share under 500 Hz {:.3}",
            share(&x, 0.0, 500.0)
        );
        assert!((1500.0..=4500.0).contains(&c), "hiss centroid {c:.0} Hz");
        assert!(share(&x, 0.0, 500.0) < 0.1, "a hiss has no voice under it");
        assert!(s > 0.7, "a held breath ({s:.2} s)");
        // No pitch: noise.
        let (_, clarity) = f0(&x[(0.5 * SR) as usize..(0.56 * SR) as usize], 80.0, 2000.0);
        assert!(clarity < 0.5, "the hiss is unvoiced (clarity {clarity:.2})");
    }
}

#[test]
fn the_tail_splash_throws_water() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let wet = call("crocodile", "Tail splash", &[("in_water", 1.0)], &[], 3.0);
        let dry = call("crocodile", "Tail splash", &[("in_water", 0.0)], &[], 3.0);
        let late = |x: &[f32]| rms(&x[(0.6 * SR) as usize..(1.2 * SR) as usize]);
        println!(
            "tail: late rms in water {:.2e}, on land {:.2e}",
            late(&wet),
            late(&dry)
        );
        assert!(late(&wet) > 5.0 * late(&dry), "water thrown up falls back");
        assert!(peak(&dry) > 0.05, "on land it thuds");
    }
}

// ---------------------------------------------------------------------------------------------
// Jaguar
// ---------------------------------------------------------------------------------------------

/// Grunt onsets (s): a voice at 150..200 Hz needs frames longer than its period, so 10 ms
/// frames, a 12 dB rise over 30 ms, within 18 dB of the loudest (the last breath is not a grunt).
fn grunts(x: &[f32]) -> Vec<f32> {
    let e = env_db(x, 10.0);
    let top = e.iter().cloned().fold(-200.0f32, f32::max);
    let mut out: Vec<f32> = Vec::new();
    for i in 3..e.len() {
        if e[i] > top - 18.0 && e[i] - e[i - 3] > 12.0 {
            let t = (i - 1) as f32 * 0.01;
            if out.last().is_none_or(|&l| t - l > 0.15) {
                out.push(t);
            }
        }
    }
    out
}

fn saw(anger: f32) -> (Vec<f32>, Vec<f32>) {
    let x = call(
        "jaguar",
        "Saw",
        &[("anger", anger)],
        &[("space/room", 0.0)],
        7.0,
    );
    let on = grunts(&x);
    (x, on)
}

#[test]
fn the_saw_is_a_series_of_grunts_exhaled_and_inhaled_in_turn() {
    // Several instances (each has its own seed) at each anger.
    for anger in [0.0, 0.5, 1.0].repeat(8) {
        let (x, on) = saw(anger);
        let iv: Vec<f32> = on.windows(2).map(|w| w[1] - w[0]).collect();
        println!(
            "saw anger {anger}: {} grunts, intervals {:?}",
            on.len(),
            iv.iter()
                .map(|v| (v * 100.0).round() / 100.0)
                .collect::<Vec<_>>()
        );
        assert!(
            (5..=10).contains(&on.len()),
            "anger {anger}: {} grunts",
            on.len()
        );
        assert!(
            iv.iter().all(|v| (0.22..=0.6).contains(v)),
            "anger {anger}: intervals {iv:?}"
        );
        // Exhales (even) louder than inhales (odd).
        let lv = |t: f32| rms(&x[(t * SR) as usize..((t + 0.12) * SR) as usize]);
        let ex: Vec<f32> = on.iter().step_by(2).map(|&t| lv(t)).collect();
        let inh: Vec<f32> = on.iter().skip(1).step_by(2).map(|&t| lv(t)).collect();
        let (e, i) = (median(ex), median(inh));
        assert!(e > 1.3 * i, "anger {anger}: exhale {e:.3} vs inhale {i:.3}");
        // The grunt is a low voice: lion grunts at 160..200 Hz.
        let g = &x[((on[0] + 0.03) * SR) as usize..((on[0] + 0.15) * SR) as usize];
        let (hz, _) = f0(g, 90.0, 400.0);
        assert!(
            (120.0..=260.0).contains(&hz),
            "anger {anger}: grunt at {hz:.0} Hz"
        );
    }
    // Anger: more grunts, faster.
    assert!(saw_count(1.0, 0.5) > saw_count(0.0, 0.5));
    let mean_iv = |on: &[f32]| (on[on.len() - 1] - on[0]) / (on.len() - 1) as f32;
    let (calm, mad) = (saw(0.0).1, saw(1.0).1);
    assert!(
        mean_iv(&mad) < mean_iv(&calm),
        "angry saws are faster: {:.3} vs {:.3}",
        mean_iv(&mad),
        mean_iv(&calm)
    );
}

#[test]
fn the_growl_breathes_and_brightens_with_anger() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let calm = call(
            "jaguar",
            "Growl",
            &[("anger", 0.1)],
            &[("space/room", 0.0)],
            3.5,
        );
        let mad = call(
            "jaguar",
            "Growl",
            &[("anger", 1.0)],
            &[("space/room", 0.0)],
            4.5,
        );
        let (cc, cm) = (centroid(&calm), centroid(&mad));
        println!("growl centroid calm {cc:.0} Hz, angry {cm:.0} Hz (tiger 815)");
        assert!(cm > 1.8 * cc, "anger brightens the growl");
        assert!(
            (500.0..=1400.0).contains(&cm),
            "an angry growl near the tiger's 815 Hz: {cm:.0}"
        );
        // Breathing: the 10 ms envelope swings at 2..4 Hz.
        let e = env_db(&calm[(0.4 * SR) as usize..(1.6 * SR) as usize], 10.0);
        let lin: Vec<f32> = e.iter().map(|d| 10f32.powf(d / 20.0)).collect();
        let m = lin.iter().sum::<f32>() / lin.len() as f32;
        let mut best = (0.0, 0.0);
        for hz10 in 15..60 {
            let hz = hz10 as f32 / 10.0;
            let (mut re, mut im) = (0.0, 0.0);
            for (k, v) in lin.iter().enumerate() {
                let a = core::f32::consts::TAU * hz * k as f32 * 0.01;
                re += (v - m) * a.cos();
                im += (v - m) * a.sin();
            }
            let p = re * re + im * im;
            if p > best.0 {
                best = (p, hz);
            }
        }
        assert!(
            (2.0..=4.0).contains(&best.1),
            "the growl breathes at {:.1} Hz",
            best.1
        );
    }
}

#[test]
fn the_snarl_is_quick_and_rough() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let x = call("jaguar", "Pounce snarl", &[], &[("space/room", 0.0)], 1.5);
        let on = onsets(&x, 0.1, 12.0, 20.0);
        assert!(
            !on.is_empty() && on[0] < 0.05,
            "a pounce starts at once: {on:?}"
        );
        let s = span(&x, 12.0);
        let c = centroid(&x);
        println!("snarl: span {s:.2} s, centroid {c:.0} Hz");
        assert!((0.35..=1.0).contains(&s), "snarl lasts {s:.2} s");
        assert!(c > 350.0, "a snarl is open and rough ({c:.0} Hz)");
    }
}

// ---------------------------------------------------------------------------------------------
// Parrot and toucan
// ---------------------------------------------------------------------------------------------

#[test]
fn squawks_and_screeches_sit_in_the_macaw_band() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        for (preset, lo, hi) in [("Squawk", 0.1, 0.6), ("Screech", 0.4, 1.0)] {
            let x = call(
                "parrot",
                preset,
                &[("excitement", 0.0)],
                &[("space/room", 0.0)],
                2.0,
            );
            let c = centroid(&x);
            let top = share(&x, 6000.0, 24000.0);
            let low = share(&x, 0.0, 400.0);
            let s = span(&x, 12.0);
            println!("{preset}: centroid {c:.0} Hz, above 6 kHz {top:.3}, under 400 Hz {low:.4}, span {s:.2} s");
            assert!(
                (1000.0..=3000.0).contains(&c),
                "{preset}: centroid {c:.0} Hz (macaw 1.2..2.5 kHz)"
            );
            assert!(
                top < 0.03,
                "{preset}: {top:.3} above 6 kHz (macaw: 21..27 dB down)"
            );
            assert!(low < 0.02, "{preset}: {low:.4} under 400 Hz");
            assert!((lo..=hi).contains(&s), "{preset}: lasts {s:.2} s");
        }
    }
}

#[test]
fn whistles_are_clean_gliding_tones() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let x = call("parrot", "Whistle", &[], &[("space/room", 0.0)], 1.5);
        let mut hz = Vec::new();
        let win = (0.03 * SR) as usize;
        let p = peak(&x);
        for s in (0..x.len() - win).step_by(win) {
            let fr = &x[s..s + win];
            if rms(fr) > 0.2 * p {
                let (f, c) = f0(fr, 800.0, 4000.0);
                assert!(c > 0.9, "a whistle is a clean tone (clarity {c:.2})");
                hz.push(f);
            }
        }
        let (lo, hi) = (
            hz.iter().cloned().fold(1e9f32, f32::min),
            hz.iter().cloned().fold(0.0f32, f32::max),
        );
        println!("whistle {lo:.0}..{hi:.0} Hz");
        assert!(lo > 1100.0 && hi < 3200.0, "whistle range {lo:.0}..{hi:.0}");
        assert!(hi / lo > 1.4, "it glides");
    }
}

#[test]
fn chatter_has_the_rhythm_of_speech() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let x = call(
            "parrot",
            "Chatter",
            &[("excitement", 0.5)],
            &[("space/room", 0.0)],
            2.5,
        );
        // A 500 Hz voice needs frames longer than its period: the syllable rate is the
        // strongest modulation of the 5 ms envelope between 3 and 15 Hz, over the voiced span.
        let e: Vec<f32> = env_db(&x, 5.0)
            .iter()
            .map(|d| 10f32.powf(d / 20.0))
            .collect();
        let top = e.iter().cloned().fold(0.0f32, f32::max);
        let on: Vec<usize> = (0..e.len()).filter(|&i| e[i] > 0.05 * top).collect();
        let (a, b) = (on[0], *on.last().unwrap());
        let seg = &e[a..=b];
        let m = seg.iter().sum::<f32>() / seg.len() as f32;
        let mut best = (0.0f32, 0.0f32);
        for hz10 in 30..150 {
            let hz = hz10 as f32 / 10.0;
            let (mut re, mut im) = (0.0, 0.0);
            for (k, v) in seg.iter().enumerate() {
                let ph = core::f32::consts::TAU * hz * k as f32 * 0.005;
                re += (v - m) * ph.cos();
                im += (v - m) * ph.sin();
            }
            if re * re + im * im > best.0 {
                best = (re * re + im * im, hz);
            }
        }
        let (secs, rate) = ((b - a) as f32 * 0.005, best.1);
        println!("chatter: {secs:.2} s of syllables at {rate:.1} a second");
        assert!(secs > 0.8, "chatter lasts {secs:.2} s");
        assert!((5.0..=11.0).contains(&rate), "syllable rate {rate:.1}");
    }
}

#[test]
fn the_toucan_clacks_twice_and_croaks_near_1_6_khz() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..8 {
        let x = call(
            "toucan",
            "Beak clack",
            &[("excitement", 0.0)],
            &[("space/room", 0.0)],
            0.6,
        );
        let on = onsets(&x, 0.02, 15.0, 20.0);
        println!("clack onsets {on:?}");
        assert_eq!(on.len(), 2, "a double clack: {on:?}");
        assert!(
            (0.035..=0.075).contains(&(on[1] - on[0])),
            "clacks {:.3} s apart",
            on[1] - on[0]
        );
        // Woody and short: over within 100 ms of the second clack.
        let e: f32 = x.iter().map(|v| v * v).sum();
        let early: f32 = x[..((on[1] + 0.1) * SR) as usize]
            .iter()
            .map(|v| v * v)
            .sum();
        assert!(early / e > 0.98);
        let c = call("toucan", "Croak", &[], &[("space/room", 0.0)], 3.0);
        let (df, p) = welch(&c, 4096);
        let band = |lo: f32, hi: f32| {
            p.iter()
                .enumerate()
                .filter(|(k, _)| (*k as f32 * df) >= lo && (*k as f32 * df) < hi)
                .map(|(_, v)| v)
                .sum::<f32>()
        };
        let total: f32 = p.iter().sum();
        println!(
            "croak share 1.2..2.2 kHz {:.2}",
            band(1200.0, 2200.0) / total
        );
        assert!(
            band(1200.0, 2200.0) / total > 0.3,
            "the croak's band near 1.6 kHz"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Piranha
// ---------------------------------------------------------------------------------------------

#[test]
fn the_frenzy_rises_steeply_and_calm_water_is_silent() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..4 {
        let level = |f: f32| {
            let mut m = create("piranha", "Frenzy", &[("frenzy", f)], &[]);
            render(m.as_mut(), 0.5);
            let x = render(m.as_mut(), 4.0);
            (rms(&x), x)
        };
        let (r0, _) = level(0.0);
        let (r3, x3) = level(0.3);
        let (r10, x) = level(1.0);
        // Splashes and bites: transients over 1 kHz crossing one fixed level (a third of the
        // frenzy's loudest), counted the same way at both frenzies.
        let hi = |x: &[f32]| -> Vec<f32> {
            x.iter()
                .zip(lowpass(x, 1000.0))
                .map(|(a, b)| a - b)
                .collect()
        };
        let (h3, h10) = (hi(&x3), hi(&x));
        let thr = 0.33 * peak(&h10);
        let count = |h: &[f32]| {
            let (mut n, mut armed, mut last) = (0, true, -1.0f32);
            for (i, c) in h.chunks(96).enumerate() {
                let (p, t) = (peak(c), i as f32 * 0.002);
                if armed && p > thr && t - last > 0.01 {
                    n += 1;
                    armed = false;
                    last = t;
                } else if p < 0.5 * thr {
                    armed = true;
                }
            }
            n as f32 / 4.0
        };
        let (n3, n10) = (count(&h3), count(&h10));
        println!(
            "piranha rms 0: {r0:.2e} 0.3: {r3:.2e} 1: {r10:.2e}; events/s 0.3: {n3:.1} 1: {n10:.1}; centroid {:.0}",
            centroid(&x)
        );
        assert!(r0 < 1e-6, "calm water is silent");
        assert!(r10 > 3.0 * r3, "the frenzy grows steeply");
        assert!(
            n10 > 3.0 * n3.max(0.5) && n10 > 10.0,
            "many more splashes and bites ({n3:.1} -> {n10:.1} a second)"
        );
        // The recorded frenzy is flat from 150 Hz to 6 kHz, centroid 1.8..2.1 kHz.
        let c = centroid(&x);
        assert!((1400.0..=2800.0).contains(&c), "frenzy centroid {c:.0} Hz");
        assert!(share(&x, 0.0, 60.0) < 0.02, "no rumble under the splashing");
    }
}

// ---------------------------------------------------------------------------------------------
// Everything
// ---------------------------------------------------------------------------------------------

const ALL: &[&str] = &["crocodile", "jaguar", "parrot", "toucan", "piranha"];

#[test]
fn every_creature_is_bounded_click_free_and_real_time() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..2 {
        for name in ALL {
            let mut m = generators::create(name, SR).unwrap();
            for preset in 0..m.desc().presets.len() {
                m.load_preset(preset);
                for i in 0..m.desc().inputs.len() {
                    m.set_input(i, 0.6);
                }
                if let Some(i) = m.desc().input_index("distance") {
                    m.set_input(i, 0.1);
                }
                m.snap();
                let t = std::time::Instant::now();
                let mut x = Vec::new();
                for _ in 0..3 {
                    if m.desc().one_shot {
                        m.trigger();
                    }
                    let secs = if m.desc().one_shot {
                        m.length_secs().unwrap().min(12.0)
                    } else {
                        4.0
                    };
                    x.extend(render(m.as_mut(), secs));
                }
                let secs = x.len() as f32 / SR;
                let speed = secs / t.elapsed().as_secs_f32();
                let p = peak(&x);
                let label = format!("{name}/{}", m.desc().presets[preset].name);
                assert!(
                    x.iter().all(|s| s.is_finite()) && p <= 1.0 && p > 0.01,
                    "{label}: peak {p}"
                );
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
                println!("{label:<32} peak {p:.2} onset step {worst:.4} {speed:.0}x real time");
                assert!(
                    worst < 0.05,
                    "{label}: starts with a step of {worst:.3} of the peak"
                );
                assert!(speed > 20.0, "{label}: only {speed:.0}x real time");
            }
        }
    }
}

#[test]
fn one_shots_end_silent_and_vary() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..3 {
        for name in ["crocodile", "jaguar", "parrot", "toucan"] {
            let mut m = generators::create(name, SR).unwrap();
            for preset in 0..m.desc().presets.len() {
                m.load_preset(preset);
                let label = format!("{name}/{}", m.desc().presets[preset].name);
                m.set_input(0, 1.0);
                m.trigger();
                let len = m.length_secs().unwrap();
                let a = render(m.as_mut(), len);
                assert!(m.is_finished(), "{label} still sounding after {len:.1} s");
                let tail = &a[a.len() - (0.05 * SR) as usize..];
                assert!(peak(tail) < 1e-3, "{label} ends abruptly");
                m.trigger();
                let b = render(m.as_mut(), len);
                assert!(
                    a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 1e-3),
                    "{label}: every trigger varies"
                );
            }
        }
    }
}

#[test]
fn pitch_ratio_transposes_one_shots() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..4 {
        let pulse = |ratio: f32| {
            let mut m = create(
                "crocodile",
                "Bellow",
                &[("in_water", 0.0)],
                &[("shape/variation", 0.0)],
            );
            m.set_pitch_ratio(ratio);
            m.trigger();
            pulse_hz(&render(m.as_mut(), 3.0), 15.0, 150.0, 600.0).0
        };
        let (a, b) = (pulse(1.0), pulse(2.0));
        let st = 12.0 * (b / a).log2();
        println!("bellow pulse {a:.1} -> {b:.1} Hz ({st:.2} st)");
        assert!(
            (st - 12.0).abs() < 1.0,
            "an octave up moved the bellow {st:.2} semitones"
        );
        // The whistle: a clean tone, so its median pitch moves the same.
        let whistle = |ratio: f32| {
            let mut m = create("parrot", "Whistle", &[], &[("space/room", 0.0)]);
            m.set_pitch_ratio(ratio);
            m.trigger();
            centroid(&render(m.as_mut(), 1.2))
        };
        let r = whistle(1.5) / whistle(1.0);
        assert!(r > 1.25, "a pitched-up whistle is higher ({r:.2})");
        for name in ALL.iter().filter(|n| **n != "piranha") {
            let mut m = generators::create(name, SR).unwrap();
            assert!(m.transposes(), "{name} transposes");
            m.set_pitch_ratio(f32::NAN);
            m.trigger();
            assert!(
                render(m.as_mut(), 0.5).iter().all(|x| x.is_finite()),
                "{name}: NaN ratio"
            );
        }
    }
}

#[test]
fn lengths_are_honest_and_events_audible_at_full_input() {
    // Every instance has its own seed: the trait must hold for each.
    for _rep in 0..3 {
        // As `tests/generators.rs` judges every generator: inputs at 1, events at point-blank range.
        for name in ALL {
            let mut m = generators::create(name, SR).unwrap();
            for preset in 0..m.desc().presets.len() {
                m.load_preset(preset);
                let label = format!("{name}/{}", m.desc().presets[preset].name);
                for i in 0..m.desc().inputs.len() {
                    m.set_input(i, 1.0);
                }
                if m.desc().one_shot {
                    m.set_input(1, 0.0);
                    assert!(
                        render(m.as_mut(), 0.2).iter().all(|x| *x == 0.0),
                        "{label} must be silent before its trigger"
                    );
                    m.trigger();
                    let length = m.length_secs().unwrap();
                    let out = render(m.as_mut(), length);
                    println!(
                        "{label:<28} length {length:.2} s, peak {:.2}, last two thirds {:.1e}",
                        peak(&out),
                        peak(&out[out.len() / 3..])
                    );
                    assert!(
                        peak(&out) > 0.15 && peak(&out) <= 1.0,
                        "{label} peak {}",
                        peak(&out)
                    );
                    assert!(
                        m.is_finished(),
                        "{label} still sounding after {length:.2} s"
                    );
                    assert!(
                        peak(&out[out.len() / 3..]) > 1e-4,
                        "{label} length {length:.2} s is far too long"
                    );
                } else {
                    m.snap();
                    let out = render(m.as_mut(), 6.0);
                    let r = rms(&out[SR as usize..]);
                    println!("{label:<28} rms {r:.3} at full input (distance 1)");
                    assert!(
                        peak(&out) <= 1.0 && r > 0.02,
                        "{label} too quiet at full input: rms {r}"
                    );
                }
            }
        }
    }
}
