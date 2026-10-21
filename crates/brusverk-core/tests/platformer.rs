//! Platformer movement and temple traps: what each sound must keep from the recordings it was
//! measured against, and how a game drives it.
//!
//! References (CC0, Freesound; listed in target/refs/platformer/*/SOURCES.tsv): a creaky
//! playground swing's rope (Valerie-Vivegnis 862995), hemp rope (6polnic 231438), swing ropes
//! (oskaralegria 455559); a large rock rolling down a hill (craigsmith 438687), bowling balls
//! (driftworks 128969, ZusIsKing 766870); a heavy stone door (PostProdDog 578491), heavy stone
//! dragged (CheatinSloth 738784); a blowpipe (loudernoises 334168), a dart trap (jacobo1304
//! 866990).
use brusverk_core::generators;
use brusverk_core::render::{peak, rms};
use brusverk_core::Model;

const SR: f32 = 48000.0;
const NAMES: [&str; 13] = [
    "vine", "explorer_voice", "rope_bridge", "boulder", "stone_door", "pressure_plate", "dart_trap", "spikes", "temple_collapse", "bush", "quicksand", "mushroom", "climb",
];
const ONE_SHOTS: [&str; 5] = ["explorer_voice", "pressure_plate", "dart_trap", "spikes", "mushroom"];

fn render(m: &mut dyn Model, secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; (secs * SR) as usize];
    m.render_mono(&mut out);
    out
}

fn gen(name: &str, preset: &str) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap();
    if !preset.is_empty() {
        let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("{name}: no preset {preset}"));
        m.load_preset(i);
    }
    m
}

fn input(m: &mut dyn Model, name: &str, v: f32) {
    assert!(m.set_input_by_name(name, v), "{} has no input {name}", m.desc().name);
}

fn set(m: &mut dyn Model, param: &str, v: f32) {
    assert!(m.set_param_by_name(param, v), "{} has no param {param}", m.desc().name);
}

/// A one-pole band (high-pass at `lo`, low-pass at `hi`, each twice).
fn band(x: &[f32], lo: f32, hi: f32) -> Vec<f32> {
    let (a, b) = (1.0 - (-std::f32::consts::TAU * lo / SR).exp(), 1.0 - (-std::f32::consts::TAU * hi / SR).exp());
    let mut s = [0.0f32; 4];
    x.iter()
        .map(|&v| {
            s[0] += (v - s[0]) * a;
            s[1] += (v - s[0] - s[1]) * a;
            let h = v - s[0] - s[1];
            s[2] += (h - s[2]) * b;
            s[3] += (s[2] - s[3]) * b;
            s[3]
        })
        .collect()
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// RMS envelope in frames of `ms`.
fn envelope(x: &[f32], ms: f32) -> Vec<f32> {
    x.chunks((ms * 0.001 * SR) as usize).map(rms).collect()
}

/// The repetition rate (Hz) of an envelope sampled at `fs`, between `lo` and `hi` Hz, and its
/// normalised autocorrelation. A steady rhythm also correlates at two and three periods; the
/// rate is the shortest lag whose peak comes within 85 % of the best one.
fn repetition_hz(env: &[f32], fs: f32, lo: f32, hi: f32) -> (f32, f32) {
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let e: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let e0: f32 = e.iter().map(|v| v * v).sum();
    let (a, b) = (((fs / hi) as usize).max(1), ((fs / lo) as usize).min(e.len() / 2));
    let ac: Vec<f32> = (0..=b + 1).map(|lag| e.iter().zip(&e[lag..]).map(|(x, y)| x * y).sum::<f32>() / e0.max(1e-20)).collect();
    let best = (a..=b).map(|k| ac[k]).fold(f32::MIN, f32::max);
    let k = (a..=b).find(|&k| ac[k] >= 0.85 * best && ac[k] >= ac[k - 1] && ac[k] >= ac[k + 1]).unwrap_or(a);
    (fs / k as f32, ac[k])
}

/// Energy-weighted mean of log2(frequency) above 30 Hz (a crude DFT over 2048-sample frames).
fn log_centroid(x: &[f32]) -> f32 {
    let n = 2048;
    let (mut num, mut den) = (0.0f64, 0.0f64);
    for frame in x.chunks(n).filter(|c| c.len() == n) {
        for k in (2..n / 2).step_by(3) {
            let f = k as f32 * SR / n as f32;
            if f < 30.0 {
                continue;
            }
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, v) in frame.iter().enumerate() {
                let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
                let a = std::f32::consts::TAU * k as f32 * i as f32 / n as f32;
                re += v * w * a.cos();
                im += v * w * a.sin();
            }
            let p = (re * re + im * im) as f64;
            num += f.log2() as f64 * p;
            den += p;
        }
    }
    ((num / den.max(1e-30)) as f32).exp2()
}

/// Pitch track of a voice (YIN): (seconds, Hz) every 10 ms where a 40 ms frame is clearly
/// periodic.
fn pitch_track(x: &[f32]) -> Vec<(f32, f32)> {
    let (n, hop) = ((0.03 * SR) as usize, (0.01 * SR) as usize);
    let (lo, hi) = ((SR / 1400.0) as usize, (SR / 90.0) as usize);
    let p = peak(x);
    let mut out = Vec::new();
    let mut s = 0;
    while s + n + hi < x.len() {
        let f = &x[s..s + n];
        if rms(f) > p * 0.05 {
            // Cumulative-mean-normalised difference; the first dip under 0.2 is the period.
            let mut d = vec![1.0f32; hi + 1];
            let mut sum = 0.0;
            for (tau, dv) in d.iter_mut().enumerate().skip(1) {
                let g = &x[s + tau..s + tau + n];
                let v: f32 = f.iter().zip(g).map(|(a, b)| (a - b) * (a - b)).sum();
                sum += v;
                *dv = v * tau as f32 / sum.max(1e-20);
            }
            // The deepest dip; a shorter lag wins only if it is nearly as deep (no octave errors
            // either way).
            let dips: Vec<usize> = (lo..hi).filter(|&k| d[k] < 0.3 && d[k] <= d[k - 1] && d[k] <= d[k + 1]).collect();
            let best = dips.iter().map(|&k| d[k]).fold(f32::MAX, f32::min);
            let k = dips.into_iter().find(|&k| d[k] < best + 0.04);
            if let Some(k) = k {
                out.push((s as f32 / SR, SR / k as f32));
            }
        }
        s += hop;
    }
    out
}

fn semis(a: f32, b: f32) -> f32 {
    12.0 * (b / a).log2()
}

// ---- vine ----

fn vine_steady(swing: f32, angle: f32, tension: f32, whoosh: f32) -> Vec<f32> {
    let mut m = gen("vine", "");
    set(m.as_mut(), "whoosh/level", whoosh);
    input(m.as_mut(), "swing", swing);
    input(m.as_mut(), "angle", angle);
    input(m.as_mut(), "tension", tension);
    m.snap();
    render(m.as_mut(), 0.5);
    render(m.as_mut(), 4.0)
}

#[test]
fn the_vine_creak_is_stick_slip_clicks_that_speed_up_with_tension() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..6 {
        // Measured: a swing rope's creak is a train of 15-40 clicks a second; tension raises the rate.
        let rate = |t: f32| {
            let x = vine_steady(0.8, 0.5, t, 0.0);
            let env = envelope(&band(&x, 600.0, 4000.0), 4.0);
            repetition_hz(&env, 250.0, 5.0, 60.0)
        };
        let ((slack, cs), (taut, ct)) = (rate(0.15), rate(1.0));
        println!("vine slips: {slack:.1}/s at tension 0.15 (periodicity {cs:.2}), {taut:.1}/s at 1.0 ({ct:.2})");
        assert!(slack > 6.0 && taut < 60.0, "slip rates {slack:.1} and {taut:.1} outside the measured range");
        assert!(taut > slack * 1.5, "tension should speed the slips up: {slack:.1} -> {taut:.1}");
        assert!(ct > 0.2, "the clicks should repeat, not be noise: periodicity {ct:.2}");
    }
}

#[test]
fn the_vine_creak_sits_where_the_rope_does() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..6 {
        // Measured: the creak's modes lie 1-3 kHz (log-centroid 1.2 kHz) with nothing under 400 Hz.
        let x = vine_steady(0.8, 0.5, 0.8, 0.0);
        let c = log_centroid(&x);
        let (low, mid) = (rms(&band(&band(&x, 30.0, 200.0), 30.0, 200.0)), rms(&band(&band(&x, 800.0, 3000.0), 800.0, 3000.0)));
        println!("vine creak: log-centroid {c:.0} Hz, <200 Hz {:.1} dB re 0.8-3 kHz", db(low / mid));
        assert!(c > 600.0 && c < 2200.0, "creak centred at {c:.0} Hz");
        assert!(db(low / mid) < -12.0, "a creak has no low end: {:.1} dB", db(low / mid));
    }
}

#[test]
fn the_vine_creaks_through_the_bottom_and_whooshes_there() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..4 {
        // A pendulum: the creak comes in bursts as the swing passes the bottom (measured ~0.35 s per
        // pass, near silence between); the whoosh also peaks there.
        let mut m = gen("vine", "");
        input(m.as_mut(), "grab", 1.0);
        m.snap();
        let (period, frame) = (2.6, 0.01);
        let mut bottom = Vec::new();
        let mut ends = Vec::new();
        for k in 0..800 {
            let t = k as f32 * frame;
            let w = std::f32::consts::TAU / period;
            let theta = 0.9 * (w * t).cos();
            let speed = 0.9 * (w * t).sin().abs();
            input(m.as_mut(), "swing", speed / 0.9);
            input(m.as_mut(), "angle", 0.5 + 0.5 * theta / 0.9);
            input(m.as_mut(), "tension", 0.45 + 0.55 * (speed / 0.9).powi(2));
            let x = render(m.as_mut(), frame);
            if t < 2.0 {
                continue;
            }
            let creak = rms(&band(&x, 800.0, 4000.0));
            if theta.abs() < 0.15 {
                bottom.push(creak);
            } else if theta.abs() > 0.75 {
                ends.push(creak);
            }
        }
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let d = db(mean(&bottom) / mean(&ends));
        println!("vine: creak through the bottom {d:+.1} dB re the ends of the arc");
        assert!(d > 15.0, "the creak should burst at the bottom of the swing: {d:+.1} dB");
    }
}

#[test]
fn grabbing_the_vine_rustles_leaves() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..6 {
        let leaves = |grab: bool| {
            let mut m = gen("vine", "");
            m.snap();
            render(m.as_mut(), 0.2);
            input(m.as_mut(), "grab", if grab { 1.0 } else { 0.0 });
            let x = render(m.as_mut(), 0.6);
            rms(&band(&x, 2500.0, 9000.0))
        };
        let (still, grab) = (leaves(false), leaves(true));
        println!("vine: leaves on grab rms {grab:.4} ({:+.1} dB re untouched)", db(grab / still.max(1e-9)));
        assert!(grab > 0.01 && grab > still * 10.0, "a grab should rustle the canopy: {grab:.4} vs {still:.4}");
        // Releasing rustles too.
        let mut m = gen("vine", "");
        input(m.as_mut(), "grab", 1.0);
        m.snap();
        render(m.as_mut(), 2.0);
        let before = rms(&band(&render(m.as_mut(), 0.3), 2500.0, 9000.0));
        input(m.as_mut(), "grab", 0.0);
        let after = rms(&band(&render(m.as_mut(), 0.4), 2500.0, 9000.0));
        println!("vine: release {after:.5} vs held {before:.5}");
        assert!(after > before * 4.0, "letting go should rustle: {after:.4} vs {before:.4}");
    }
}

// ---- explorer voice ----

fn call(kind: &str, size: f32) -> Vec<f32> {
    let mut m = gen("explorer_voice", kind);
    set(m.as_mut(), "shape/variation", 0.0);
    input(m.as_mut(), "size", size);
    input(m.as_mut(), "power", 0.8);
    m.trigger();
    let len = m.length_secs().unwrap();
    render(m.as_mut(), len)
}

#[test]
fn every_call_has_its_own_pitch_contour() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..8 {
        let track = |kind: &str| {
            let t = pitch_track(&call(kind, 0.5));
            assert!(t.len() >= 4, "{kind}: too few voiced frames ({})", t.len());
            t
        };
        // Hup: short, up then down.
        let hup = track("Hup");
        let hup_len = hup.last().unwrap().0 - hup[0].0;
        let hup_max = hup.iter().map(|p| p.1).fold(0.0, f32::max);
        println!("hup: {:.0} -> max {hup_max:.0} -> {:.0} Hz over {hup_len:.2} s", hup[0].1, hup.last().unwrap().1);
        assert!(hup_len < 0.2, "hup is a short bark");
        // Oof: falls.
        let oof = track("Oof");
        let fall = semis(oof[0].1, oof.last().unwrap().1);
        println!("oof: falls {fall:.1} semitones");
        assert!(fall < -3.0, "oof should fall: {fall:.1}");
        // Whoa: rises then falls well below its top.
        let whoa = track("Whoa");
        let top = whoa.iter().map(|p| p.1).fold(0.0, f32::max);
        let (up, down) = (semis(whoa[0].1, top), semis(top, whoa.last().unwrap().1));
        println!("whoa: up {up:.1}, then down {down:.1} semitones");
        assert!(up > 3.0 && down < -6.0, "whoa should rise and fall: +{up:.1} / {down:.1}");
        // Yell: a yodel; the register breaks jump >= 5 semitones within 30 ms, and it climbs.
        let yell = track("Yell");
        let jumps = yell.windows(3).filter(|w| semis(w[0].1, w[2].1) > 5.0).count();
        let climb = semis(yell[0].1, yell[yell.len() * 3 / 4].1);
        println!("yell: {jumps} register-break frames, climbs {climb:.1} semitones");
        assert!(jumps >= 1, "the yell should break between registers");
        assert!(climb > 9.0, "the yell should climb: {climb:.1}");
        // The grunt stays low and level.
        let grunt = track("Grunt");
        let grunt = grunt[grunt.len() / 5..grunt.len() * 4 / 5].to_vec();
        let gmax = grunt.iter().map(|p| p.1).fold(0.0, f32::max);
        let gmin = grunt.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        println!("grunt: {gmin:.0}-{gmax:.0} Hz");
        assert!(semis(gmin, gmax) < 6.0, "a grunt is a level effort");
        assert!(gmax < top, "a grunt is lower than a whoa");
    }
}

#[test]
fn the_voice_is_cute_and_size_moves_it() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..6 {
        // Cute, not creepy: a high, clear voice; a small character is higher, a big one lower.
        let median = |t: Vec<(f32, f32)>| {
            let mut v: Vec<f32> = t.iter().map(|p| p.1).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v[v.len() / 2]
        };
        let (small, mid, big) = (median(pitch_track(&call("Hup", 0.0))), median(pitch_track(&call("Hup", 0.5))), median(pitch_track(&call("Hup", 1.0))));
        println!("hup pitch: small {small:.0} Hz, default {mid:.0} Hz, big {big:.0} Hz");
        assert!(mid > 220.0 && mid < 480.0, "default voice at {mid:.0} Hz");
        assert!(semis(big, small) > 10.0, "size should move the voice by an octave or more");
    }
}

#[test]
fn every_call_has_its_vowel() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..8 {
        // Formants per call: "hup" is an open "uh" (F1 high, energy around 700-1200 Hz), "oof" is
        // a rounded "oo" (F1 and F2 low), the whoa ends on "ah" and the yell on "ee" (F2 high).
        let ratio = |x: &[f32]| rms(&band(x, 1800.0, 3500.0)) / rms(&band(x, 150.0, 600.0));
        let part = |x: &[f32], a: f32, b: f32| x[(a * x.len() as f32) as usize..(b * x.len() as f32) as usize].to_vec();
        let hup = call("Hup", 0.5);
        let oof = call("Oof", 0.5);
        let yell = call("Yell", 0.5);
        let open = |x: &[f32]| rms(&band(x, 600.0, 1400.0)) / rms(&band(x, 120.0, 500.0));
        let (h, o) = (open(&part(&hup, 0.3, 0.6)), open(&part(&oof, 0.1, 0.45)));
        println!("open-vowel ratio: hup {:.1} dB, oof {:.1} dB", db(h), db(o));
        assert!(h > o * 2.0, "hup's vowel should be more open than oof's");
        let (ee, oo) = (ratio(&part(&yell, 0.7, 0.88)), ratio(&part(&yell, 0.3, 0.42)));
        println!("yell F2 band: 'ee' {:.1} dB, 'oo' {:.1} dB", db(ee), db(oo));
        assert!(ee > oo * 2.0, "the yell's 'ee' should be brighter than its 'oo'");
    }
}

// ---- rope bridge ----

#[test]
fn every_step_knocks_a_plank_and_sways_the_bridge() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..6 {
        let mut m = gen("rope_bridge", "");
        input(m.as_mut(), "sway", 0.0);
        input(m.as_mut(), "load", 0.6);
        m.snap();
        let quiet = rms(&render(m.as_mut(), 1.0));
        input(m.as_mut(), "step", 1.0);
        let knock = render(m.as_mut(), 0.08);
        input(m.as_mut(), "step", 0.0);
        let after = render(m.as_mut(), 0.6);
        let k = rms(&band(&knock, 300.0, 3000.0));
        println!("bridge: knock {:.1} dB over the still bridge; after-sway rms {:.4}", db(k / quiet.max(1e-6)), rms(&after));
        assert!(k > 0.02 && k > quiet * 5.0, "a step should knock: {k:.4} vs {quiet:.4}");
        // The step sets the ropes creaking (they were still).
        assert!(rms(&band(&after[(0.1 * SR) as usize..], 600.0, 4000.0)) > quiet * 2.0, "a step should stretch the ropes");
        // Planks differ: two steps are not identical.
        let mut m = gen("rope_bridge", "");
        m.trigger();
        let a = render(m.as_mut(), 0.3);
        m.trigger();
        let b = render(m.as_mut(), 0.3);
        assert!(a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 1e-3));
    }
}

// ---- boulder ----

fn boulder(speed: f32, distance: f32) -> Vec<f32> {
    let mut m = gen("boulder", "");
    input(m.as_mut(), "speed", speed);
    input(m.as_mut(), "distance", distance);
    m.snap();
    render(m.as_mut(), 1.0);
    render(m.as_mut(), 8.0)
}

#[test]
fn the_boulder_thumps_keep_time_with_its_speed() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..4 {
        // One thump per flat face: faces x turns a second; doubling the speed doubles the rate.
        // Default: 3 faces, a 2 m ball, 7 m/s top speed: speed x 7 / (pi x 2) x 3 thumps a second.
        let expected = |s: f32| s * 7.0 / (std::f32::consts::PI * 2.0) * 3.0;
        let rate = |s: f32| {
            let x = boulder(s, 0.1);
            let env = envelope(&band(&x, 30.0, 200.0), 10.0);
            let f = expected(s);
            repetition_hz(&env, 100.0, 0.75 * f, 1.35 * f)
        };
        let ((slow, ps), (fast, pf)) = (rate(0.4), rate(0.8));
        println!("boulder thumps: {slow:.2}/s at speed 0.4 (periodicity {ps:.2}), {fast:.2}/s at 0.8 ({pf:.2})");
        for (got, s, per) in [(slow, 0.4, ps), (fast, 0.8, pf)] {
            assert!((got / expected(s) - 1.0).abs() < 0.12, "speed {s}: {got:.2} thumps a second, expected {:.2}", expected(s));
            assert!(per > 0.25, "speed {s}: the thumps should be periodic: {per:.2}");
        }
        assert!((fast / slow - 2.0).abs() < 0.3, "the thump rate should follow the speed: {slow:.2} -> {fast:.2}");
    }
}

#[test]
fn the_boulder_is_low_and_grows_as_it_comes_close() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..4 {
        // Measured: rolling stone balls sit at 63-250 Hz (log-centroid 125-170 Hz for a bowling ball,
        // ~620 Hz for a rock rolling down a hill with its crunch).
        let (near, far) = (boulder(0.8, 0.05), boulder(0.8, 0.85));
        let c = log_centroid(&near);
        let sub = |x: &[f32]| rms(&band(x, 20.0, 80.0));
        println!("boulder: log-centroid {c:.0} Hz; near/far {:+.1} dB overall, {:+.1} dB under 80 Hz", db(rms(&near) / rms(&far)), db(sub(&near) / sub(&far)));
        assert!(c > 60.0 && c < 450.0, "the boulder centres at {c:.0} Hz");
        assert!(rms(&near) > rms(&far) * 2.0);
        assert!(sub(&near) / sub(&far) > rms(&near) / rms(&far), "up close the ground shake should grow most");
        let hi = |x: &[f32]| rms(&band(x, 2000.0, 8000.0)) / rms(x);
        assert!(hi(&far) < hi(&near) * 0.5, "distance should take the crunch off first");
    }
}

// ---- stone door ----

#[test]
fn the_stone_door_grinds_low_judders_and_lands() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..6 {
        let mut m = gen("stone_door", "");
        input(m.as_mut(), "move", 0.7);
        m.snap();
        render(m.as_mut(), 0.5);
        let x = render(m.as_mut(), 4.0);
        // Measured: log-centroid 160-270 Hz, loudest at 125 Hz.
        let c = log_centroid(&x);
        let (j, pj) = repetition_hz(&envelope(&x, 10.0), 100.0, 2.0, 30.0);
        println!("stone door: log-centroid {c:.0} Hz, judder {j:.1}/s (periodicity {pj:.2})");
        assert!(c > 90.0 && c < 400.0, "the door grinds at {c:.0} Hz");
        assert!(j > 5.0 && j < 20.0, "judder at {j:.1}/s");
        // Stopping lands the thud.
        let grind = rms(&x);
        input(m.as_mut(), "move", 0.0);
        let stop = render(m.as_mut(), 0.5);
        println!("stone door: thud peak {:.2} vs grinding rms {grind:.3}", peak(&stop));
        assert!(peak(&stop) > grind * 3.0, "the door should land with a thud");
        let tail = render(m.as_mut(), 2.0);
        assert!(rms(&tail[SR as usize..]) < grind * 0.05, "then silence");
    }
}

// ---- traps ----

#[test]
fn the_dart_flies_before_it_thunks() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..8 {
        let land = |flight: f32| {
            let mut m = gen("dart_trap", "");
            set(m.as_mut(), "shape/variation", 0.0);
            input(m.as_mut(), "flight", flight);
            m.trigger();
            let x = render(m.as_mut(), 1.0);
            let env = envelope(&band(&x, 1500.0, 8000.0), 2.0);
            let k = env.iter().enumerate().skip(10).max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
            (k as f32 * 0.002, x)
        };
        let ((near, x), (far, _)) = (land(0.0), land(1.0));
        println!("dart thunk at {near:.3} s (point blank) and {far:.3} s (across the room)");
        assert!(near > 0.03 && near < 0.12, "point blank lands at {near:.3}");
        assert!(far > near + 0.25, "a longer flight lands later");
        // The puff is low (measured on a blowpipe: loudest at 125-250 Hz).
        let puff = &x[..(0.03 * SR) as usize];
        let (lo, hi) = (rms(&band(puff, 80.0, 400.0)), rms(&band(puff, 2000.0, 8000.0)));
        println!("dart puff: 80-400 Hz {:+.1} dB re 2-8 kHz", db(lo / hi));
        assert!(lo > 2.0 * hi, "the puff is a low 'pff', not a hiss: {lo:.4} vs {hi:.4}");
    }
}

#[test]
fn the_pressure_plate_clicks_then_clunks_lower() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..8 {
        let mut m = gen("pressure_plate", "");
        set(m.as_mut(), "shape/variation", 0.0);
        m.trigger();
        let x = render(m.as_mut(), 0.4);
        let (click, clunk) = (&x[..(0.03 * SR) as usize], &x[(0.05 * SR) as usize..(0.12 * SR) as usize]);
        let lowness = |x: &[f32]| rms(&band(x, 40.0, 250.0)) / rms(&band(x, 800.0, 6000.0));
        println!("plate: low/high click {:.1} dB, clunk {:.1} dB", db(lowness(click)), db(lowness(clunk)));
        assert!(lowness(clunk) > lowness(click) * 3.0, "the clunk should be much lower than the click");
    }
}

#[test]
fn spikes_snap_then_rattle_and_settle() {
    // Every instance, every trigger: the snap first, then at least two rattles.
    for _instance in 0..8 {
        let mut m = gen("spikes", "");
        for _ in 0..2 {
            m.trigger();
            let x = render(m.as_mut(), 1.0);
            let env = envelope(&band(&x, 1500.0, 9000.0), 3.0);
            let k = env.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
            assert!(k < 6, "the snap comes first");
            let later = &env[8..100];
            let bumps = later.windows(3).filter(|w| w[1] > w[0] * 1.2 && w[1] > w[2]).count();
            println!("spikes: {bumps} rattle bumps after the snap");
            assert!(bumps >= 2, "the spikes should rattle: {bumps} bumps");
        }
    }
}

#[test]
fn the_collapse_builds_with_intensity() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..3 {
        let level = |i: f32| {
            let mut m = gen("temple_collapse", "");
            input(m.as_mut(), "intensity", i);
            m.snap();
            render(m.as_mut(), 1.0);
            render(m.as_mut(), 6.0)
        };
        let (tremor, full) = (level(0.2), level(1.0));
        let c = log_centroid(&full);
        println!("collapse: full {:+.1} dB re tremor, log-centroid {c:.0} Hz", db(rms(&full) / rms(&tremor)));
        assert!(rms(&full) > rms(&tremor) * 2.0);
        assert!(c < 400.0, "a collapse is a deep rumble first: {c:.0} Hz");
        // Debris: many separate impacts up high.
        let hi = envelope(&band(&full, 2000.0, 8000.0), 5.0);
        let hits = hi.windows(3).filter(|w| w[1] > w[0] * 1.5 && w[1] > w[2]).count();
        assert!(hits > 20, "falling debris should patter: {hits} hits in 6 s");
    }
}

#[test]
fn small_sounds_follow_their_inputs() {
    // Every instance has its own random streams: the trait must hold for each of them.
    for _instance in 0..4 {
        for (name, inp) in [("bush", "speed"), ("climb", "speed"), ("quicksand", "struggle")] {
            let level = |v: f32| {
                let mut m = gen(name, "");
                input(m.as_mut(), inp, v);
                m.snap();
                render(m.as_mut(), 0.5);
                rms(&render(m.as_mut(), 4.0))
            };
            let (lo, hi) = (level(0.05), level(1.0));
            println!("{name}: {inp} 1.0 is {:+.1} dB re 0.05", db(hi / lo.max(1e-9)));
            assert!(hi > lo * 2.0, "{name}: {inp} should drive it");
        }
        // The mushroom's boing springs up in pitch and settles back.
        let mut m = gen("mushroom", "");
        m.trigger();
        let x = render(m.as_mut(), 0.4);
        let t = pitch_track(&x);
        assert!(t.len() > 5);
        let early = t[0].1;
        let late = t[t.len() - 1].1;
        assert!(early > late * 1.2, "the boing should spring down from a flick: {early:.0} -> {late:.0}");
    }
}

// ---- the engine ----

#[test]
fn every_platformer_sound_is_bounded_click_free_and_real_time() {
    for name in NAMES {
        let mut m = gen(name, "");
        let d = m.desc().clone();
        assert_eq!(d.category, "platformer");
        for preset in 0..d.presets.len() {
            m.load_preset(preset);
            let label = format!("{name}/{}", d.presets[preset].name);
            for corner in [0.0, 1.0] {
                for i in 0..d.inputs.len() {
                    m.set_input(i, corner);
                }
                m.snap();
                m.trigger();
                let x = render(m.as_mut(), 3.0);
                assert!(x.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{label} at {corner}: peak {}", peak(&x));
            }
            let mut rng = brusverk_core::math::Rng::new(7);
            for _ in 0..60 {
                for i in 0..d.inputs.len() {
                    m.set_input(i, rng.next_f32());
                }
                if rng.next_f32() < 0.3 {
                    m.trigger();
                }
                let x = render(m.as_mut(), 0.03);
                assert!(x.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{label} thrashed");
            }
        }
        // Real time: 20 s at busy inputs, at least 30x faster than real time.
        let mut m = gen(name, "");
        for i in 0..d.inputs.len() {
            m.set_input(i, 0.7);
        }
        if let Some(i) = d.input_index("distance") {
            m.set_input(i, 0.1);
        }
        m.snap();
        let t = std::time::Instant::now();
        let mut x = Vec::new();
        for _ in 0..4 {
            m.trigger();
            x.extend(render(m.as_mut(), 5.0));
        }
        let speed = 20.0 / t.elapsed().as_secs_f32();
        let p = peak(&x).max(1e-6);
        let (mut quiet, mut worst) = (0usize, 0.0f32);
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
        println!("{name:<16} {speed:6.0}x real time, peak {p:.2}, rms {:.3}, onset step {worst:.4}", rms(&x));
        assert!(speed > 30.0, "{name} renders at only {speed:.0}x real time");
        // Struck things (plates, darts, spikes, planks) start with a click, as they do for real;
        // voices, creaks and rumbles swell in.
        if ["explorer_voice", "vine", "boulder", "temple_collapse", "quicksand", "bush"].contains(&name) {
            assert!(worst < 0.02, "{name}: a sound starts with a step of {worst:.3} of the peak");
        }
    }
}

#[test]
fn one_shots_end_silent_vary_and_transpose() {
    for name in ONE_SHOTS {
        // Every instance ends silent within its reported length and varies between triggers.
        for _instance in 0..4 {
            let mut m = gen(name, "");
            m.set_input(0, 1.0);
            m.trigger();
            let len = m.length_secs().unwrap();
            let a = render(m.as_mut(), len);
            assert!(m.is_finished(), "{name} still sounding after {len:.1} s");
            let tail = &a[a.len() - (0.05 * SR) as usize..];
            assert!(peak(tail) < 1e-3, "{name} ends abruptly");
            m.trigger();
            let b = render(m.as_mut(), len);
            assert!(a.iter().zip(&b).any(|(p, q)| (p - q).abs() > 1e-3), "{name}: every trigger varies");
            assert!(m.transposes(), "{name} should transpose itself");
        }
        // pitch_ratio transposes: an octave up moves the sound's centre up by most of an octave
        // (noise layers that are not pitched, like a contact's crunch, keep it from a full one).
        for _instance in 0..4 {
            let centre = |ratio: f32| {
                let mut m = gen(name, "");
                if m.desc().param_index("shape/variation").is_some() {
                    set(m.as_mut(), "shape/variation", 0.0);
                }
                m.set_pitch_ratio(ratio);
                m.trigger();
                log_centroid(&render(m.as_mut(), 0.4))
            };
            let (base, up) = (centre(1.0), centre(2.0));
            println!("{name}: log-centroid {base:.0} -> {up:.0} Hz an octave up");
            assert!(up / base > 1.4, "{name}: pitch_ratio 2 should transpose up ({base:.0} -> {up:.0} Hz)");
        }
    }
    // The voice's pitch exactly doubles (median of the track, for every instance).
    let f0 = |ratio: f32| {
        let mut m = gen("explorer_voice", "Grunt");
        set(m.as_mut(), "shape/variation", 0.0);
        m.set_pitch_ratio(ratio);
        m.trigger();
        let mut v: Vec<f32> = pitch_track(&render(m.as_mut(), 0.3)).iter().map(|p| p.1).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        v[v.len() / 2]
    };
    for _instance in 0..6 {
        let (a, b) = (f0(1.0), f0(2.0));
        assert!((b / a - 2.0).abs() < 0.12, "voice an octave up: {a:.0} -> {b:.0} Hz");
    }
}

#[test]
fn levels_sit_together() {
    // At the inputs a game would use, the continuous sounds sit within 14 dB of the stream (about
    // -16.5 LUFS) and never pin the limiter, whatever the instance's random streams.
    let mut s = gen("stream", "");
    s.snap();
    let rs = rms(&render(s.as_mut(), 6.0));
    for (name, inp, v) in [("vine", "swing", 0.8), ("boulder", "speed", 0.7), ("stone_door", "move", 0.7), ("temple_collapse", "intensity", 0.7), ("bush", "speed", 0.7), ("quicksand", "struggle", 0.6), ("climb", "speed", 0.7)] {
        for _instance in 0..4 {
            let mut m = gen(name, "");
            input(m.as_mut(), inp, v);
            if name == "vine" {
                input(m.as_mut(), "tension", 0.8);
            }
            m.snap();
            let x = render(m.as_mut(), 8.0);
            let d = db(rms(&x) / rs);
            println!("{name:<16} {d:+.1} dB re stream, peak {:.2}", peak(&x));
            assert!(d.abs() < 14.0, "{name} sits {d:+.1} dB from the stream");
            assert!(peak(&x) < 0.99, "{name} pins the limiter: peak {:.3}", peak(&x));
        }
    }
    // A bridge is its steps: walking over it at a steady pace.
    for _instance in 0..4 {
        let mut m = gen("rope_bridge", "");
        input(m.as_mut(), "sway", 0.4);
        m.snap();
        let mut x = Vec::new();
        for _ in 0..16 {
            m.trigger();
            x.extend(render(m.as_mut(), 0.45));
        }
        let d = db(rms(&x) / rs);
        println!("rope_bridge (walking) {d:+.1} dB re stream, peak {:.2}", peak(&x));
        assert!(d.abs() < 14.0 && peak(&x) < 0.99, "rope bridge sits {d:+.1} dB from the stream, peak {:.3}", peak(&x));
    }
}
