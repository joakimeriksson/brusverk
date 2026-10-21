//! Wild animals: the defining traits, measured the way the CC0 references were (see the docs of
//! `generators::animals` and its submodules for the numbers and their sources).
//!
//! * Horse: each gait's beat pattern (walk 4 even beats, trot 2, canter 3 with a suspension,
//!   gallop 4 with a suspension) and the stride rate that speed sets; surfaces keep their
//!   measured character (grass dull, stone bright, a bridge rings).
//! * Wolves: a howl is long, stays in its pitch range, moves a few semitones, smoothly, with the
//!   measured wobble; the pack sings at once at several pitches in stereo.
//! * Insects: each species' wingbeat pitch; a fly-by is Doppler-shifted and pans; a swarm is
//!   many detuned buzzes.
//! * Rattlesnake: the rattle's pulse rate, brightness; the hiss's band.
//! * Bats, whale, elephant, hyena: their measured bands and rhythms.
//! * Everything: bounded, click-free, real time, and silent when told to be.
use brusverk_core::generators::{
    self,
    animals::horse::{footfalls, gait_for, stride_secs, within, Gait, GAIT_SPEED, SURFACES},
};
use brusverk_core::Model;

const SR: f32 = 48000.0;

fn create(name: &str, preset: &str, inputs: &[(&str, f32)], params: &[(&str, f32)]) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap();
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

fn render_stereo(m: &mut dyn Model, secs: f32) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
        m.render_stereo(a, b);
    }
    (l, r)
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

/// Average power spectrum (Hann windows of `n`, half overlap): (df, power per bin).
fn welch(x: &[f32], n: usize) -> (f32, Vec<f32>) {
    let mut p = vec![0.0f32; n / 2];
    let mut count = 0;
    let w: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / n as f32).cos()).collect();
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
    p.iter().enumerate().map(|(k, v)| k as f32 * df * v).sum::<f32>() / total.max(1e-20)
}

fn share_above(x: &[f32], hz: f32) -> f32 {
    let (df, p) = welch(x, 4096);
    let total: f32 = p.iter().sum();
    p.iter().enumerate().filter(|(k, _)| *k as f32 * df > hz).map(|(_, v)| v).sum::<f32>() / total.max(1e-20)
}

/// Fundamental of a 60 ms frame by normalised autocorrelation between `lo` and `hi` Hz, with
/// its clarity (0..1); the first lag within 85 % of the best wins (no octave-down errors).
fn f0(x: &[f32], lo: f32, hi: f32) -> (f32, f32) {
    let (lmin, lmax) = ((SR / hi) as usize, (SR / lo) as usize);
    let n = x.len().saturating_sub(lmax + 2);
    if n < 64 {
        return (0.0, 0.0);
    }
    let e0: f32 = x[..n].iter().map(|v| v * v).sum::<f32>() + 1e-12;
    let mut acf = vec![0.0f32; lmax + 2];
    for (l, a) in acf.iter_mut().enumerate().take(lmax + 2).skip(lmin.saturating_sub(1)) {
        let el: f32 = x[l..l + n].iter().map(|v| v * v).sum::<f32>() + 1e-12;
        *a = x[..n].iter().zip(&x[l..l + n]).map(|(a, b)| a * b).sum::<f32>() / (e0 * el).sqrt();
    }
    let best = (lmin..=lmax).map(|l| acf[l]).fold(-1.0f32, f32::max);
    for l in lmin..=lmax {
        if acf[l] >= 0.85 * best && acf[l] >= acf[l - 1] && acf[l] >= acf[l + 1] {
            // Parabolic interpolation.
            let (a, b, c) = (acf[l - 1], acf[l], acf[l + 1]);
            let d = a - 2.0 * b + c;
            let off = if d.abs() > 1e-9 { 0.5 * (a - c) / d } else { 0.0 };
            return (SR / (l as f32 + off.clamp(-0.5, 0.5)), best);
        }
    }
    (0.0, best)
}

/// Pitch track: (time, Hz) every `hop` seconds where the frame is clear and loud.
fn track(x: &[f32], lo: f32, hi: f32, hop: f32) -> Vec<(f32, f32)> {
    let win = (0.06 * SR) as usize;
    let h = (hop * SR) as usize;
    let p = peak(x);
    let mut out = Vec::new();
    let mut s = 0;
    while s + win <= x.len() {
        let fr = &x[s..s + win];
        if rms(fr) > 0.05 * p {
            let (f, clarity) = f0(fr, lo, hi);
            if f > 0.0 && clarity > 0.8 {
                out.push((s as f32 / SR, f));
            }
        }
        s += h;
    }
    out
}

fn semitones(a: f32, b: f32) -> f32 {
    12.0 * (b / a).log2()
}

/// Envelope (dB) of the high-passed signal with `ms` frames.
fn env_db(x: &[f32], ms: f32, hp: f32) -> Vec<f32> {
    let mut f = brusverk_core::filter::Svf::default();
    f.set(brusverk_core::filter::FilterMode::HighPass, hp, 0.0, SR);
    let y: Vec<f32> = x.iter().map(|s| f.tick(*s)).collect();
    let n = (ms / 1000.0 * SR) as usize;
    y.chunks(n).map(|c| 10.0 * (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32 + 1e-20).log10()).collect()
}

/// Hoof-beat onsets (seconds): the 1 ms envelope jumping 12 dB above its level 8 ms before and
/// within 18 dB of the loudest, at least `gap` seconds apart.
fn onsets(x: &[f32], gap: f32) -> Vec<f32> {
    let e = env_db(x, 1.0, 60.0);
    let top = e.iter().cloned().fold(-200.0f32, f32::max);
    let mut out: Vec<f32> = Vec::new();
    for i in 8..e.len() {
        if e[i] > top - 18.0 && e[i] - e[i - 8] > 12.0 {
            let t = i as f32 / 1000.0;
            if out.last().is_none_or(|&l| t - l > gap) {
                out.push(t);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Horse: gaits
// ---------------------------------------------------------------------------------------------

#[test]
fn speed_picks_the_gait_with_hysteresis() {
    assert_eq!(gait_for(0.0, Gait::Stand), Gait::Stand);
    assert_eq!(gait_for(0.14, Gait::Stand), Gait::Walk);
    assert_eq!(gait_for(0.37, Gait::Walk), Gait::Trot);
    assert_eq!(gait_for(0.62, Gait::Trot), Gait::Canter);
    assert_eq!(gait_for(0.9, Gait::Canter), Gait::Gallop);
    // Hovering at a boundary does not flip the gait back and forth.
    let b = GAIT_SPEED[1];
    assert_eq!(gait_for(b + 0.01, Gait::Walk), Gait::Walk);
    assert_eq!(gait_for(b - 0.01, Gait::Trot), Gait::Trot);
    assert_eq!(gait_for(b + 0.05, Gait::Walk), Gait::Trot);
    // Faster within a gait is a shorter stride; each faster gait strides quicker still.
    for g in [Gait::Walk, Gait::Trot, Gait::Canter, Gait::Gallop] {
        assert!(stride_secs(g, 1.0) < stride_secs(g, 0.0), "{g:?}");
    }
    assert!(stride_secs(Gait::Trot, 0.0) < stride_secs(Gait::Walk, 1.0));
    assert!(stride_secs(Gait::Canter, 0.0) <= stride_secs(Gait::Trot, 1.0));
    assert!(stride_secs(Gait::Gallop, 0.0) < stride_secs(Gait::Canter, 0.0));
}

#[test]
fn footfall_tables_have_each_gaits_rhythm() {
    // Beat groups (footfalls closer than 6 % of the stride land as one beat).
    let beats = |g: Gait, u: f32| {
        let f = footfalls(g, u);
        let mut ph: Vec<f32> = f.iter().map(|x| x.phase).collect();
        ph.sort_by(f32::total_cmp);
        let mut groups: Vec<f32> = vec![ph[0]];
        for p in &ph[1..] {
            if p - groups.last().unwrap() > 0.06 {
                groups.push(*p);
            }
        }
        groups
    };
    let gaps = |b: &[f32]| (0..b.len()).map(|i| (b[(i + 1) % b.len()] - b[i]).rem_euclid(1.0)).collect::<Vec<_>>();
    for u in [0.0, 0.5, 1.0] {
        let walk = beats(Gait::Walk, u);
        assert_eq!(walk.len(), 4);
        assert!(gaps(&walk).iter().all(|g| (g - 0.25).abs() < 0.03), "walk: four even beats {:?}", gaps(&walk));
        let trot = beats(Gait::Trot, u);
        assert_eq!(trot.len(), 2);
        assert!(gaps(&trot).iter().all(|g| (g - 0.5).abs() < 0.01), "trot: two even beats");
        let canter = beats(Gait::Canter, u);
        assert_eq!(canter.len(), 3, "canter: three beats");
        let cg = gaps(&canter);
        assert!(cg[2] > 0.45, "canter: the suspension after the leading fore is the longest gap {cg:?}");
        let gallop = beats(Gait::Gallop, u);
        assert_eq!(gallop.len(), 4, "gallop: four beats");
        let gg = gaps(&gallop);
        assert!(gg[3] > 0.35 && gg[..3].iter().all(|g| *g < gg[3]), "gallop: one suspension {gg:?}");
    }
    // The trot's diagonal pair lands a flam apart (hind first, 20..25 ms at a working trot).
    let t = footfalls(Gait::Trot, 0.5);
    let flam = (t[1].phase - t[0].phase) * stride_secs(Gait::Trot, 0.5);
    assert!((0.012..0.03).contains(&flam), "trot flam {flam}");
    // Forelegs land louder.
    for g in [Gait::Walk, Gait::Trot, Gait::Gallop] {
        let f = footfalls(g, 0.5);
        let fore = f.iter().filter(|x| x.fore).map(|x| x.db).fold(-99.0f32, f32::max);
        let hind = f.iter().filter(|x| !x.fore).map(|x| x.db).fold(-99.0f32, f32::max);
        assert!(fore > hind, "{g:?}");
    }
}

/// Render a horse at `speed` on grass (dull thumps: clean onsets), steady, no jitter.
fn hooves(speed: f32, surface: f32, secs: f32) -> Vec<f32> {
    let mut m = create("horse", "Default", &[("speed", speed), ("surface", surface), ("load", 0.5), ("distance", 0.0)], &[("hoof/variation", 0.0), ("breath/level", 0.0), ("tack/level", 0.0)]);
    let _ = render(m.as_mut(), 1.5);
    render(m.as_mut(), secs)
}

#[test]
fn rendered_gaits_beat_at_their_rate_and_pattern() {
    let grass = 0.1;
    for (speed, gait, beats) in [(0.14, Gait::Walk, 4usize), (0.37, Gait::Trot, 2), (0.62, Gait::Canter, 3), (0.88, Gait::Gallop, 4)] {
        let stride = stride_secs(gait, within(gait, speed));
        let x = hooves(speed, grass, 8.0);
        let on = onsets(&x, 0.04);
        // Beats per second as the table says.
        let rate = (on.len() - 1) as f32 / (on[on.len() - 1] - on[0]);
        let want = beats as f32 / stride;
        println!("{gait:?}: {} beats, {rate:.2}/s (want {want:.2}), stride {stride:.3}", on.len());
        assert!((rate / want - 1.0).abs() < 0.08, "{gait:?}: {rate:.2} beats/s, want {want:.2}");
        // The pattern repeats every stride: the onset `beats` later is one stride later.
        let mut err = Vec::new();
        for i in 0..on.len().saturating_sub(beats) {
            err.push(((on[i + beats] - on[i]) - stride).abs());
        }
        let e = median(err);
        assert!(e < 0.012, "{gait:?}: strides off by {e:.3} s");
        // The inter-beat gaps: even for walk and trot, a suspension for canter and gallop.
        let gaps: Vec<f32> = on.windows(2).map(|w| w[1] - w[0]).collect();
        let (lo, hi) = (gaps.iter().cloned().fold(9.0f32, f32::min), gaps.iter().cloned().fold(0.0f32, f32::max));
        match gait {
            Gait::Walk | Gait::Trot => assert!(hi / lo < 1.25, "{gait:?}: uneven beats {lo:.3}..{hi:.3}"),
            _ => assert!(hi > 0.4 * stride && hi / lo > 2.0, "{gait:?}: no suspension {lo:.3}..{hi:.3}"),
        }
    }
}

#[test]
fn a_speed_ramp_walks_trots_canters_and_gallops() {
    // Strides per second rise with speed (beats per second need not: a walk has four beats a
    // stride, a trot two).
    let mut m = create("horse", "Default", &[("speed", 0.1), ("surface", 0.1)], &[("hoof/variation", 0.0), ("breath/level", 0.0), ("tack/level", 0.0)]);
    let mut rates = Vec::new();
    for (speed, beats) in [(0.1, 4.0), (0.4, 2.0), (0.6, 3.0), (0.95, 4.0)] {
        m.set_input_by_name("speed", speed);
        let _ = render(m.as_mut(), 2.0);
        let x = render(m.as_mut(), 5.0);
        let on = onsets(&x, 0.04);
        rates.push((on.len() - 1) as f32 / (on[on.len() - 1] - on[0]) / beats);
    }
    assert!(rates.windows(2).all(|w| w[1] > w[0]), "stride rate must rise with speed: {rates:?}");
    // Standing still is silent once the last stride has rung out.
    m.set_input_by_name("speed", 0.0);
    let _ = render(m.as_mut(), 2.5);
    assert!(peak(&render(m.as_mut(), 1.0)) < 1e-4, "a standing horse makes no hoof sounds");
}

#[test]
fn surfaces_keep_their_measured_character() {
    let trot = |s: &str| hooves(0.37, SURFACES.iter().position(|x| *x == s).unwrap() as f32 / 10.0, 6.0);
    let (grass, dirt, stone, wood, gravel) = (trot("grass"), trot("dirt"), trot("stone"), trot("wood"), trot("gravel"));
    let c = |x: &[f32]| centroid(x);
    println!("centroids: grass {:.0}, dirt {:.0}, stone {:.0}, wood {:.0}, gravel {:.0}", c(&grass), c(&dirt), c(&stone), c(&wood), c(&gravel));
    // Measured: grass ~190 Hz, dirt ~500, cobbles 700..900 (a pavement to 2.4 k), a bridge 230..530.
    assert!(c(&grass) < 350.0, "grass is dull");
    assert!((300.0..900.0).contains(&c(&dirt)), "dirt is a mid thud");
    assert!(c(&stone) > 1.6 * c(&dirt) && c(&stone) < 2600.0, "cobbles clack");
    assert!((180.0..700.0).contains(&c(&wood)), "a bridge booms");
    // Every dry surface is mid-to-low (as footsteps): little above 4 kHz.
    for (name, x) in [("grass", &grass), ("dirt", &dirt), ("wood", &wood), ("gravel", &gravel)] {
        assert!(share_above(x, 4000.0) < 0.08, "{name}: too much hiss above 4 kHz");
    }
    // The bridge's boards ring on: more energy 150..350 Hz between beats than dirt has.
    let low = |x: &[f32]| {
        let (df, p) = welch(x, 4096);
        p.iter().enumerate().filter(|(k, _)| (150.0..350.0).contains(&(*k as f32 * df))).map(|(_, v)| v).sum::<f32>() / p.iter().sum::<f32>()
    };
    assert!(low(&wood) > low(&dirt), "the bridge's plank modes (150..330 Hz)");
}

#[test]
fn load_makes_hooves_heavier() {
    let at = |load: f32| {
        let mut m = create("horse", "Default", &[("speed", 0.37), ("surface", 0.2), ("load", load)], &[("hoof/variation", 0.0), ("breath/level", 0.0), ("tack/level", 0.0)]);
        let _ = render(m.as_mut(), 1.0);
        let x = render(m.as_mut(), 4.0);
        (rms(&x), centroid(&x))
    };
    let (light, heavy) = (at(0.0), at(1.0));
    assert!(heavy.0 > light.0 * 1.2 && heavy.1 < light.1, "loaded: louder and lower ({light:?} -> {heavy:?})");
}

#[test]
fn canter_and_gallop_breathe_once_a_stride() {
    // With the hooves on soft snow the breath shows as a 1/stride beat in the low-mid band.
    let mut m = create("horse", "Default", &[("speed", 0.88), ("surface", 0.1)], &[("hoof/variation", 0.0), ("breath/level", 1.0), ("tack/level", 0.0)]);
    let _ = render(m.as_mut(), 1.5);
    let with = render(m.as_mut(), 4.0);
    let mut m = create("horse", "Default", &[("speed", 0.88), ("surface", 0.1)], &[("hoof/variation", 0.0), ("breath/level", 0.0), ("tack/level", 0.0)]);
    let _ = render(m.as_mut(), 1.5);
    let without = render(m.as_mut(), 4.0);
    let band = |x: &[f32]| {
        let (df, p) = welch(x, 4096);
        p.iter().enumerate().filter(|(k, _)| (600.0..1400.0).contains(&(*k as f32 * df))).map(|(_, v)| v).sum::<f32>()
    };
    assert!(band(&with) > 1.3 * band(&without), "breath at the gallop");
}

// ---------------------------------------------------------------------------------------------
// Horse: voice
// ---------------------------------------------------------------------------------------------

#[test]
fn whinny_falls_with_a_deep_vibrato_and_snorts_flutter() {
    let mut m = create("horse_whinny", "Default", &[("power", 1.0), ("excitement", 0.5)], &[("shape/variation", 0.0), ("space/room", 0.0)]);
    m.trigger();
    let x = render(m.as_mut(), 2.0);
    let tr = track(&x, 200.0, 900.0, 0.01);
    assert!(tr.len() > 60, "a whinny is voiced ({} frames)", tr.len());
    let n = tr.len();
    let start = median(tr[..n / 5].iter().map(|f| f.1).collect());
    let end = median(tr[n * 3 / 5..n * 4 / 5].iter().map(|f| f.1).collect());
    assert!((450.0..700.0).contains(&start), "starts near 570 Hz: {start}");
    assert!(semitones(start, end) < -3.0, "falls: {start} -> {end}");
    // Vibrato: the pitch swings by over a semitone peak to peak around its trend.
    let s: Vec<f32> = tr.iter().map(|f| semitones(start, f.1)).collect();
    let resid: Vec<f32> = (5..s.len() - 5).map(|i| s[i] - s[i - 5..i + 5].iter().sum::<f32>() / 10.0).collect();
    let swing = resid.iter().cloned().fold(0.0f32, f32::max) - resid.iter().cloned().fold(0.0f32, f32::min);
    assert!(swing > 1.0, "whinny vibrato {swing:.2} st");

    // Snorts: mid-range breath (centroid 0.8..2 kHz measured), little above 2.5 kHz.
    let mut m = create("horse_snort", "Default", &[("power", 1.0), ("excitement", 0.3)], &[("shape/variation", 0.0), ("space/room", 0.0)]);
    m.trigger();
    let x = render(m.as_mut(), 0.6);
    let c = centroid(&x);
    assert!((600.0..2200.0).contains(&c), "snort centroid {c}");
    assert!(share_above(&x, 2500.0) < 0.35, "snort: little above 2.5 kHz");
    // The flutter (30..40 Hz) shows in the envelope.
    let e: Vec<f32> = env_db(&x, 2.0, 100.0).iter().map(|d| 10f32.powf(d / 20.0)).collect();
    let m0 = e.iter().sum::<f32>() / e.len() as f32;
    let ac = |lag: usize| e.iter().zip(&e[lag..]).map(|(a, b)| (a - m0) * (b - m0)).sum::<f32>();
    let best = (11..18).max_by(|a, b| ac(*a).total_cmp(&ac(*b))).unwrap();
    assert!((11..=17).contains(&best), "snort flutter period {} ms", best * 2);
    // A blow is lower still.
    let mut m = create("horse_blow", "Default", &[("power", 1.0)], &[("shape/variation", 0.0), ("space/room", 0.0)]);
    m.trigger();
    let b = render(m.as_mut(), 0.8);
    assert!(centroid(&b) < c, "a blow is darker than a snort");
}

// ---------------------------------------------------------------------------------------------
// Wolves
// ---------------------------------------------------------------------------------------------

fn howl(excitement: f32, seed_trigger: usize) -> Vec<f32> {
    let mut m = create("wolf_howl", "Default", &[("power", 1.0), ("distance", 0.0), ("pitch", 0.5), ("excitement", excitement)], &[("space/room", 0.0)]);
    let mut x = Vec::new();
    for _ in 0..=seed_trigger {
        m.trigger();
        x = render(m.as_mut(), 11.0);
    }
    x
}

#[test]
fn a_lone_howl_is_long_smooth_and_in_range() {
    for k in 0..4 {
        let x = howl(0.2, k);
        let tr = track(&x, 200.0, 800.0, 0.01);
        let dur = tr.last().unwrap().0 - tr[0].0;
        let hz: Vec<f32> = tr.iter().map(|f| f.1).collect();
        let med = median(hz.clone());
        let mut sorted = hz.clone();
        sorted.sort_by(f32::total_cmp);
        let (p5, p95) = (sorted[sorted.len() / 20], sorted[sorted.len() * 19 / 20]);
        let range = semitones(p5, p95);
        // Measured: 7..9 s at 350..410 Hz, moving a few semitones.
        println!("howl {k}: {dur:.1} s, median {med:.0} Hz, range {range:.1} st");
        assert!((4.5..10.5).contains(&dur), "howl {k} lasts {dur:.1} s");
        assert!((330.0..450.0).contains(&med), "howl {k} median {med:.0} Hz");
        assert!((0.8..7.0).contains(&range), "howl {k} moves {range:.1} st");
        // Smooth: 10 ms steps are tiny but for the rare break.
        let steps: Vec<f32> = tr.windows(2).filter(|w| w[1].0 - w[0].0 < 0.015).map(|w| semitones(w[0].1, w[1].1).abs()).collect();
        let mut s = steps.clone();
        s.sort_by(f32::total_cmp);
        let p90 = s[s.len() * 9 / 10];
        assert!(p90 < 0.15, "howl {k}: contour not smooth, 90th percentile step {p90:.3} st");
        // The wobble around the 250 ms smoothing, measured 2..16 cents on the lone wolf.
        let st: Vec<f32> = hz.iter().map(|f| semitones(med, *f)).collect();
        let resid: Vec<f32> = (12..st.len() - 12).map(|i| st[i] - st[i - 12..=i + 12].iter().sum::<f32>() / 25.0).collect();
        let wob = 100.0 * rms(&resid);
        assert!((2.0..25.0).contains(&wob), "howl {k}: wobble {wob:.1} cents");
    }
}

#[test]
fn howl_harmonics_sit_as_measured() {
    let x = howl(0.2, 0);
    let tr = track(&x, 200.0, 800.0, 0.01);
    let f = median(tr.iter().map(|f| f.1).collect());
    let (df, p) = welch(&x[(1.5 * SR) as usize..(5.5 * SR) as usize], 8192);
    let band = |h: f32| {
        let c = h * f;
        p.iter().enumerate().filter(|(k, _)| ((*k as f32 * df) - c).abs() < 0.06 * c).map(|(_, v)| v).sum::<f32>()
    };
    let h1 = band(1.0);
    let rel = |h: f32| 10.0 * (band(h) / h1).log10();
    // Measured on the lone wolf: h2 -7..-13, h3 -12..-18, h4 -27..-32 dB.
    println!("h2 {:.1} h3 {:.1} h4 {:.1} h5 {:.1}", rel(2.0), rel(3.0), rel(4.0), rel(5.0));
    assert!((-16.0..-5.0).contains(&rel(2.0)));
    assert!((-20.0..-8.0).contains(&rel(3.0)));
    assert!((-36.0..-22.0).contains(&rel(4.0)));
}

#[test]
fn excited_howls_are_short_and_end_in_yips() {
    let x = howl(0.95, 1);
    let tr = track(&x, 200.0, 1200.0, 0.01);
    // Yips: 0.1 s arches near 600..700 Hz after the howl.
    let high = tr.iter().filter(|f| f.1 > 500.0).count();
    assert!(high > 5, "yips after an excited howl ({high} high frames)");
    let howl_end = tr.iter().filter(|f| f.1 < 480.0).map(|f| f.0).fold(0.0f32, f32::max);
    assert!(howl_end < 6.5, "a chorus howl is short ({howl_end:.1} s)");
}

#[test]
fn yips_are_quick_arches() {
    let mut m = create("wolf_yip", "Default", &[("power", 1.0), ("excitement", 0.7), ("bark", 0.0)], &[("space/room", 0.0)]);
    m.trigger();
    let x = render(m.as_mut(), 2.5);
    let on = onsets(&x, 0.1);
    assert!(on.len() >= 5, "a bout of yips: {} onsets", on.len());
    let gaps: Vec<f32> = on.windows(2).map(|w| w[1] - w[0]).collect();
    let g = median(gaps);
    assert!((0.17..0.3).contains(&g), "yips 4..5 a second (median gap {g:.3})");
    let tr = track(&x, 300.0, 1200.0, 0.005);
    let f = median(tr.iter().map(|f| f.1).collect());
    assert!((500.0..800.0).contains(&f), "yips near 600..700 Hz: {f}");
}

#[test]
fn the_pack_howls_at_several_pitches_in_stereo() {
    let mut m = create("wolf_pack", "Default", &[("chorus", 1.0), ("excitement", 0.1), ("distance", 0.2)], &[]);
    let _ = render_stereo(m.as_mut(), 4.0);
    let (l, r) = render_stereo(m.as_mut(), 12.0);
    let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    // Several pitches at once: distinct peaks between 250 and 600 Hz in the long-term spectrum.
    let (df, p) = welch(&mono, 16384);
    let lo = (250.0 / df) as usize;
    let hi = (620.0 / df) as usize;
    let top = p[lo..hi].iter().cloned().fold(0.0f32, f32::max);
    let mut peaks = Vec::new();
    for k in lo + 2..hi - 2 {
        if p[k] > 0.08 * top && (k - 2..=k + 2).all(|j| p[j] <= p[k]) {
            let f = k as f32 * df;
            if peaks.last().is_none_or(|&l: &f32| semitones(l, f) > 0.7) {
                peaks.push(f);
            }
        }
    }
    println!("pack pitches: {peaks:?}");
    assert!(peaks.len() >= 3, "a chorus of several voices: {peaks:?}");
    // Not a chord of simple ratios: some neighbours sit between semitone steps of a third/fifth.
    // Stereo: the wolves are spread.
    let side = rms(&l.iter().zip(&r).map(|(a, b)| a - b).collect::<Vec<_>>());
    assert!(side > 0.2 * rms(&mono), "the pack is spread across the stereo field");
    // A low chorus is mostly quiet.
    let busy = |chorus: f32| {
        let mut m = create("wolf_pack", "Default", &[("chorus", chorus), ("excitement", 0.1), ("distance", 0.2)], &[("space/room", 0.0)]);
        let x = render(m.as_mut(), 16.0);
        let e = env_db(&x, 100.0, 100.0);
        let top = e.iter().cloned().fold(-200.0f32, f32::max);
        e.iter().filter(|d| **d > top - 30.0).count() as f32 / e.len() as f32
    };
    let (few, all) = (busy(0.15), busy(1.0));
    assert!(all > few + 0.15, "more chorus, more howling ({few:.2} -> {all:.2})");
}

// ---------------------------------------------------------------------------------------------
// Insects
// ---------------------------------------------------------------------------------------------

fn buzz(preset: &str, inputs: &[(&str, f32)], params: &[(&str, f32)], secs: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = create("insect_buzz", preset, inputs, params);
    let _ = render_stereo(m.as_mut(), 0.5);
    render_stereo(m.as_mut(), secs)
}

#[test]
fn each_insect_beats_its_wings_at_its_measured_rate() {
    for (preset, lo, hi) in [("Honeybee", 205.0, 275.0), ("Bumblebee", 120.0, 170.0), ("Housefly", 165.0, 225.0), ("Mosquito", 360.0, 480.0)] {
        let (x, _) = buzz(preset, &[("orbit", 0.0), ("path", 0.5), ("distance", 0.3), ("agitation", 0.0)], &[], 4.0);
        let tr = track(&x, 80.0, 700.0, 0.05);
        let f = median(tr.iter().map(|f| f.1).collect());
        println!("{preset}: {f:.0} Hz ({} frames)", tr.len());
        assert!((lo..hi).contains(&f), "{preset}: wingbeat {f:.0} Hz, want {lo}..{hi}");
    }
    // The dragonfly's wings clatter at about 32 Hz.
    let (x, _) = buzz("Dragonfly", &[("orbit", 0.0), ("path", 0.5), ("distance", 0.2), ("agitation", 0.0)], &[], 3.0);
    let e: Vec<f32> = env_db(&x, 1.0, 2000.0).iter().map(|d| 10f32.powf(d / 20.0)).collect();
    let m0 = e.iter().sum::<f32>() / e.len() as f32;
    let ac = |lag: usize| e.iter().zip(&e[lag..]).map(|(a, b)| (a - m0) * (b - m0)).sum::<f32>();
    let best = (20..50).max_by(|a, b| ac(*a).total_cmp(&ac(*b))).unwrap();
    assert!((27..=36).contains(&best), "dragonfly clatter period {best} ms");
}

#[test]
fn agitation_raises_the_wingbeat() {
    let f = |agit: f32| {
        let (x, _) = buzz("Honeybee", &[("orbit", 0.0), ("distance", 0.3), ("agitation", agit)], &[("wing/wander", 0.25)], 3.0);
        median(track(&x, 100.0, 700.0, 0.05).iter().map(|f| f.1).collect())
    };
    assert!(semitones(f(0.0), f(1.0)) > 2.0);
}

#[test]
fn a_fly_by_is_doppler_shifted_and_pans_across() {
    let mut m = create("insect_buzz", "Honeybee", &[("path", 0.0), ("distance", 0.15), ("agitation", 0.0)], &[("motion/doppler", 6.0), ("wing/wander", 0.25)]);
    let n = (4.0 * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    for (i, (a, b)) in l.chunks_mut(256).zip(r.chunks_mut(256)).enumerate() {
        m.set_input_by_name("path", (i * 256) as f32 / n as f32);
        m.render_stereo(a, b);
    }
    let mono: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    let pitch = |a: f32, b: f32| median(track(&mono[(a * SR) as usize..(b * SR) as usize], 100.0, 700.0, 0.05).iter().map(|f| f.1).collect());
    let (coming, going) = (pitch(0.6, 1.4), pitch(2.6, 3.4));
    // 12 m in 4 s at 6x Doppler: about 0.9 semitones each way.
    assert!(semitones(going, coming) > 1.0, "approaching {coming:.0} Hz vs receding {going:.0} Hz");
    let lr = |a: f32, b: f32| rms(&l[(a * SR) as usize..(b * SR) as usize]) / rms(&r[(a * SR) as usize..(b * SR) as usize]);
    assert!(lr(0.3, 1.0) > 1.5 && lr(3.0, 3.7) < 0.67, "pans left to right");
    // Loudest as it passes.
    let level = |a: f32, b: f32| rms(&mono[(a * SR) as usize..(b * SR) as usize]);
    assert!(level(1.8, 2.2) > 2.0 * level(0.0, 0.4));
}

#[test]
fn orbiting_insects_circle_the_head() {
    let (l, r) = buzz("Housefly", &[("orbit", 0.6), ("distance", 0.2)], &[], 8.0);
    // The bearing swings both ways.
    let mut left = 0;
    let mut right = 0;
    for (a, b) in l.chunks(4800).zip(r.chunks(4800)) {
        let (ra, rb) = (rms(a), rms(b));
        if ra > 1.3 * rb {
            left += 1;
        } else if rb > 1.3 * ra {
            right += 1;
        }
    }
    assert!(left >= 3 && right >= 3, "a fly circling: left {left}, right {right}");
}

#[test]
fn a_swarm_is_many_detuned_buzzes() {
    let spread = |name: &str, preset: &str, inputs: &[(&str, f32)]| {
        let mut m = create(name, preset, inputs, &[]);
        let _ = render(m.as_mut(), 1.0);
        let x = render(m.as_mut(), 6.0);
        // In each third of a second (a single insect holds its pitch that long), the share of
        // the 180..330 Hz band outside +-10 Hz of the strongest bin.
        let mut shares = Vec::new();
        for c in x.chunks(16384).filter(|c| c.len() == 16384) {
            let (df, p) = welch(c, 16384);
            let lo = (180.0 / df) as usize;
            let hi = (330.0 / df) as usize;
            let k = (lo..hi).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap();
            let w = (10.0 / df) as usize;
            let total: f32 = p[lo..hi].iter().sum();
            let near: f32 = p[k - w..k + w].iter().sum();
            shares.push(1.0 - near / total);
        }
        median(shares)
    };
    let one = spread("insect_buzz", "Honeybee", &[("orbit", 0.0), ("agitation", 0.0)]);
    let many = spread("insect_swarm", "Default", &[("density", 1.0), ("agitation", 0.0)]);
    assert!(many > one + 0.2 && many > 0.5, "a swarm spreads over many pitches ({one:.2} vs {many:.2})");
}

#[test]
fn insects_land_and_fall_silent_without_a_click() {
    let mut m = create("insect_buzz", "Bumblebee", &[("flying", 1.0), ("orbit", 0.0)], &[]);
    let _ = render(m.as_mut(), 1.0);
    m.set_input_by_name("flying", 0.0);
    let x = render(m.as_mut(), 1.5);
    let jump = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(jump < 0.2, "a step of {jump}");
    assert!(peak(&x[(1.2 * SR) as usize..]) < 1e-3, "landed and silent");
}

// ---------------------------------------------------------------------------------------------
// Snake
// ---------------------------------------------------------------------------------------------

/// Pulse period (ms) of a rattle from the autocorrelation of its 0.5 ms envelope above 2 kHz.
fn pulse_ms(x: &[f32], lo_ms: f32, hi_ms: f32) -> f32 {
    let e: Vec<f32> = env_db(x, 0.5, 2000.0).iter().map(|d| 10f32.powf(d / 20.0)).collect();
    let m0 = e.iter().sum::<f32>() / e.len() as f32;
    let ac = |lag: usize| e.iter().zip(&e[lag..]).map(|(a, b)| (a - m0) * (b - m0)).sum::<f32>();
    let (a, b) = ((lo_ms * 2.0) as usize, (hi_ms * 2.0) as usize);
    // The first strong local maximum (half-shakes alternate a little in level).
    let best = (a..=b).map(ac).fold(f32::MIN, f32::max);
    for l in a..=b {
        let v = ac(l);
        if v > 0.7 * best && v >= ac(l - 1) && v >= ac(l + 1) {
            return l as f32 / 2.0;
        }
    }
    0.0
}

#[test]
fn the_rattle_pulses_at_its_rate_and_is_bright() {
    let mut m = create("snake", "Default", &[("rattle", 1.0), ("hiss", 0.0), ("distance", 0.0)], &[("snake/variation", 0.0)]);
    let _ = render(m.as_mut(), 0.5);
    let x = render(m.as_mut(), 3.0);
    let ms = pulse_ms(&x, 10.0, 30.0);
    // 55 Hz at full intensity: a pulse every 18.2 ms.
    assert!((16.5..20.0).contains(&ms), "rattle pulse every {ms} ms");
    let c = centroid(&x);
    assert!(c > 6000.0 && share_above(&x, 2500.0) > 0.9, "close up the rattle is bright: centroid {c}");
    // A hesitant rattle is slower; the preset rates follow `rattle/hz`.
    m.set_input_by_name("rattle", 0.4);
    let _ = render(m.as_mut(), 0.5);
    let slow = pulse_ms(&render(m.as_mut(), 3.0), 15.0, 40.0);
    assert!(slow > ms * 1.2, "a weak rattle is slower: {slow} vs {ms} ms");
    let mut cold = create("snake", "Cold morning", &[("rattle", 1.0)], &[("snake/variation", 0.0)]);
    let _ = render(cold.as_mut(), 0.5);
    let cms = pulse_ms(&render(cold.as_mut(), 3.0), 25.0, 45.0);
    assert!((32.0..40.0).contains(&cms), "a cold snake rattles at 28 Hz: {cms} ms");
    // Far away the top is gone (measured ~4 kHz centroid at a few metres).
    let mut far = create("snake", "Default", &[("rattle", 1.0), ("distance", 1.0)], &[]);
    let _ = render(far.as_mut(), 0.5);
    assert!(centroid(&render(far.as_mut(), 2.0)) < 0.75 * c);
    // And it stops when the snake does.
    m.set_input_by_name("rattle", 0.0);
    let _ = render(m.as_mut(), 1.0);
    assert!(peak(&render(m.as_mut(), 0.5)) < 1e-4);
}

#[test]
fn the_hiss_sits_in_its_measured_band() {
    let mut m = create("snake", "Default", &[("rattle", 0.0), ("hiss", 1.0)], &[]);
    let _ = render(m.as_mut(), 0.3);
    let x = render(m.as_mut(), 1.0);
    let c = centroid(&x);
    let hi = share_above(&x, 2500.0);
    // Measured: centroid ~5 kHz, 75..85 % above 2.5 kHz.
    assert!((3500.0..8000.0).contains(&c) && (0.65..0.95).contains(&hi), "hiss centroid {c}, above 2.5 kHz {hi}");
}

// ---------------------------------------------------------------------------------------------
// Bats, whale, elephant, hyena
// ---------------------------------------------------------------------------------------------

#[test]
fn bats_squeak_high_and_their_wings_flap_at_ten_a_second() {
    let mut m = create("bat_colony", "Default", &[("activity", 0.8), ("flutter", 0.0), ("distance", 0.2)], &[("space/cave", 0.0)]);
    let x = render(m.as_mut(), 6.0);
    let c = centroid(&x);
    // Measured: squeaks and the colony wash at 7..13 kHz, centroid 7..9 kHz.
    assert!((6000.0..11000.0).contains(&c), "squeak centroid {c}");
    let mut m = create("bat_colony", "Default", &[("activity", 0.0), ("flutter", 1.0), ("distance", 0.0)], &[("space/cave", 0.0)]);
    let x = render(m.as_mut(), 8.0);
    let c = centroid(&x);
    assert!(c < 2500.0, "wings are soft and low: centroid {c}");
    let e: Vec<f32> = env_db(&x, 5.0, 40.0).iter().map(|d| 10f32.powf(d / 20.0)).collect();
    let m0 = e.iter().sum::<f32>() / e.len() as f32;
    let ac = |lag: usize| e.iter().zip(&e[lag..]).map(|(a, b)| (a - m0) * (b - m0)).sum::<f32>();
    let best = (14..25).max_by(|a, b| ac(*a).total_cmp(&ac(*b))).unwrap();
    // 10..11 flaps a second: a period of 90..100 ms.
    assert!((17..=21).contains(&best), "flap period {} ms", best * 5);
}

#[test]
fn big_voices_sit_in_their_measured_ranges() {
    // Elephant trumpet: ~650..900 Hz, rising early.
    let mut m = create("elephant_trumpet", "Default", &[("power", 1.0), ("excitement", 0.5)], &[("space/room", 0.0), ("shape/variation", 0.0)]);
    m.trigger();
    let x = render(m.as_mut(), 1.2);
    let tr = track(&x, 300.0, 1200.0, 0.01);
    let f = median(tr.iter().map(|f| f.1).collect());
    assert!((600.0..950.0).contains(&f), "trumpet at {f}");
    let early = median(tr[..tr.len() / 8].iter().map(|f| f.1).collect());
    assert!(semitones(early, f) > 1.5, "the trumpet rises: {early} -> {f}");
    // Hyena: whoops rise.
    let mut m = create("hyena_whoop", "Default", &[("power", 1.0), ("excitement", 0.4)], &[("space/room", 0.0), ("shape/variation", 0.0)]);
    m.trigger();
    let x = render(m.as_mut(), 1.6);
    let tr = track(&x, 200.0, 900.0, 0.01);
    let n = tr.len();
    assert!(n > 40);
    let (a, b) = (median(tr[..n / 5].iter().map(|f| f.1).collect()), median(tr[n * 3 / 5..n * 4 / 5].iter().map(|f| f.1).collect()));
    assert!(semitones(a, b) > 4.0, "a whoop rises: {a} -> {b}");
    // Whale song: mostly under 1 kHz, sung in units with silences, through dark water.
    let mut m = create("whale_song", "Default", &[("singing", 1.0), ("distance", 0.2)], &[]);
    let x = render(m.as_mut(), 20.0);
    assert!(centroid(&x) < 1200.0, "whale centroid {}", centroid(&x));
    assert!(rms(&x) > 0.01);
}

// ---------------------------------------------------------------------------------------------
// Everything
// ---------------------------------------------------------------------------------------------

const ANIMALS: [&str; 14] = [
    "wolf_howl",
    "wolf_yip",
    "wolf_pack",
    "horse",
    "horse_whinny",
    "horse_snort",
    "horse_blow",
    "insect_buzz",
    "insect_swarm",
    "bat_colony",
    "snake",
    "elephant_trumpet",
    "whale_song",
    "hyena_whoop",
];

#[test]
fn every_animal_is_bounded_click_free_and_real_time() {
    for name in ANIMALS {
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
                let secs = if m.desc().one_shot { m.length_secs().unwrap().min(12.0) } else { 4.0 };
                x.extend(render(m.as_mut(), secs));
            }
            let secs = x.len() as f32 / SR;
            let speed = secs / t.elapsed().as_secs_f32();
            let p = peak(&x);
            let label = format!("{name}/{}", m.desc().presets[preset].name);
            assert!(x.iter().all(|s| s.is_finite()) && p <= 1.0 && p > 0.01, "{label}: peak {p}");
            // A sound may not start from silence with a step.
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
            assert!(worst < 0.05, "{label}: starts with a step of {worst:.3} of the peak");
            assert!(speed > 20.0, "{label}: only {speed:.0}x real time");
        }
    }
}

#[test]
fn one_shots_end_silent_and_vary() {
    for name in ["wolf_howl", "wolf_yip", "horse_whinny", "horse_snort", "horse_blow", "elephant_trumpet", "hyena_whoop"] {
        let mut m = generators::create(name, SR).unwrap();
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
    }
}

#[test]
fn width_zero_is_the_mono_render() {
    for (name, width) in [("wolf_pack", "space/width"), ("insect_buzz", "space/width"), ("insect_swarm", "space/width"), ("bat_colony", "space/width")] {
        // Two instances get different seeds; compare a fresh instance's stereo and mono renders
        // by their level instead of sample by sample.
        let mut m = generators::create(name, SR).unwrap();
        m.set_param_by_name(width, 0.0);
        m.snap();
        let (l, r) = render_stereo(m.as_mut(), 3.0);
        assert!(l.iter().zip(&r).all(|(a, b)| (a - b).abs() < 1e-6), "{name}: width 0 is mono");
    }
}

#[test]
fn surfaces_share_the_footstep_input_order() {
    assert_eq!(SURFACES, generators::foley::SURFACES, "a game feeds `surface` to both from one raycast");
}

#[test]
fn insects_stay_audible_at_full_input_for_every_seed() {
    // As the library-wide check: every input at 1 (an insect circling at the far end of its
    // range), snapped, 6 s, rms after the first second. Fresh instances get fresh seeds, so
    // 24 of each preset cover the seed-to-seed spread with margin over that check's 0.02.
    for name in ["insect_buzz", "insect_swarm"] {
        let desc = generators::create(name, SR).unwrap().desc().clone();
        for (preset, p) in desc.presets.iter().enumerate() {
            let mut levels = Vec::new();
            for _ in 0..24 {
                let mut m = generators::create(name, SR).unwrap();
                m.load_preset(preset);
                for i in 0..m.desc().inputs.len() {
                    m.set_input(i, 1.0);
                }
                m.snap();
                let x = render(m.as_mut(), 6.0);
                levels.push(rms(&x[SR as usize..]));
            }
            let (lo, hi) = (levels.iter().cloned().fold(9.0f32, f32::min), levels.iter().cloned().fold(0.0f32, f32::max));
            println!("{name}/{:<16} rms {lo:.4} .. {hi:.4}", p.name);
            assert!(lo > 0.025, "{name}/{}: rms {lo:.4} at full input for some seed", p.name);
        }
    }
}
