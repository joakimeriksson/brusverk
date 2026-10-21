//! Rainforest sounds: what makes each recognisable, as measured on CC0 recordings (Freesound,
//! listed in `target/refs/jungle/SOURCES.tsv`), checked on our renders with the same analysis:
//! the coqui's two notes, the kookaburra's laugh, the howlers' low roar, the gibbon's
//! accelerating great call, the cicada wall; and that the `jungle` soundscape is bounded,
//! click-free and cheap.

use brusverk_core::generators;
use brusverk_core::render::rms;
use brusverk_core::Model;

const SR: f32 = 48000.0;
const HOP: usize = 96;

fn model(generator: &str, preset: &str, sets: &[(&str, f32)]) -> Box<dyn Model> {
    let mut m = generators::create(generator, SR).unwrap();
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    for (k, v) in sets {
        assert!(m.set_input_by_name(k, *v) || m.set_param_by_name(k, *v), "no input or param {k}");
    }
    m.snap();
    m
}

fn render(m: &mut dyn Model, secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; (secs * SR) as usize];
    for c in out.chunks_mut(512) {
        m.render_mono(c);
    }
    out
}

fn render_stereo(m: &mut dyn Model, secs: f32) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        m.render_stereo(a, b);
    }
    (l, r)
}

// ---- analysis ----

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
    let mut len = 2;
    while len <= n {
        let ang = -core::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Magnitude spectrum (2048 bins over 0..SR/2) of a Hann frame of `win` samples at `pos`.
fn spectrum(x: &[f32], pos: usize, win: usize) -> Vec<f32> {
    let n = 4096;
    let mut re = vec![0.0f32; n];
    let mut im = vec![0.0f32; n];
    for i in 0..win.min(x.len() - pos) {
        let w = 0.5 - 0.5 * (core::f32::consts::TAU * i as f32 / win as f32).cos();
        re[i] = x[pos + i] * w;
    }
    fft(&mut re, &mut im);
    (0..n / 2).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).collect()
}

fn bin_hz(k: usize) -> f32 {
    k as f32 * SR / 4096.0
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    hz: f32,
    db: f32,
}

/// The strongest frequency between `lo` and `hi` (and its level) every `HOP` samples.
fn track(x: &[f32], lo: f32, hi: f32, win: usize) -> Vec<Frame> {
    let (k0, k1) = ((lo * 4096.0 / SR) as usize, (hi * 4096.0 / SR) as usize);
    let mut out = Vec::new();
    let mut pos = 0;
    while pos + win <= x.len() {
        let m = spectrum(x, pos, win);
        let k = (k0.max(1)..=k1).max_by(|a, b| m[*a].total_cmp(&m[*b])).unwrap();
        out.push(Frame { hz: bin_hz(k), db: 20.0 * (m[k] + 1e-9).log10() });
        pos += HOP;
    }
    out
}

/// A note: onset (s), duration (s) and median pitch, from frames within `range` dB of the
/// loudest, bridging gaps under `bridge` seconds.
#[derive(Clone, Copy, Debug)]
struct Note {
    t: f32,
    dur: f32,
    hz: f32,
}

fn notes(frames: &[Frame], range: f32, bridge: f32) -> Vec<Note> {
    let top = frames.iter().map(|f| f.db).fold(f32::MIN, f32::max);
    let dt = HOP as f32 / SR;
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < frames.len() {
        if frames[i].db <= top - range {
            i += 1;
            continue;
        }
        let s = i;
        while i < frames.len() && frames[i].db > top - range {
            i += 1;
        }
        match runs.last_mut() {
            Some(last) if (s - last.1) as f32 * dt < bridge => last.1 = i,
            _ => runs.push((s, i)),
        }
    }
    runs.into_iter()
        .filter(|(a, b)| b - a >= 3)
        .map(|(a, b)| {
            let mut hz: Vec<f32> = frames[a..b].iter().filter(|f| f.db > top - range).map(|f| f.hz).collect();
            hz.sort_by(f32::total_cmp);
            Note { t: a as f32 * dt, dur: (b - a) as f32 * dt, hz: hz[hz.len() / 2] }
        })
        .collect()
}

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// Share of the energy between `lo` and `hi` Hz, over loud frames.
fn band_share(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (mut inside, mut total) = (0.0f64, 0.0f64);
    let win = 4096;
    let mut pos = 0;
    while pos + win <= x.len() {
        let m = spectrum(x, pos, win);
        for (k, v) in m.iter().enumerate().skip(2) {
            let p = (*v as f64).powi(2);
            total += p;
            let hz = bin_hz(k);
            if hz >= lo && hz < hi {
                inside += p;
            }
        }
        pos += win;
    }
    (inside / total.max(1e-20)) as f32
}

/// RMS envelope in frames of `ms` milliseconds.
fn envelope(x: &[f32], ms: f32) -> Vec<f32> {
    x.chunks((SR * ms / 1000.0) as usize).map(rms).collect()
}

// ---- birds ----

#[test]
fn rainforest_species_are_transcribed_presets() {
    use brusverk_core::generators::birdsong::species;
    let m = generators::create("bird", SR).unwrap();
    for name in ["Macaw", "Toucan", "Kookaburra", "Bellbird", "Screaming piha", "Oropendola"] {
        let i = species::index_of(name).unwrap();
        assert!(!species::SPECIES[i].invented, "{name} is transcribed");
        assert!(m.desc().preset_index(name).is_some());
    }
    // The `birds` "Tropical" preset now draws only on transcribed species.
    let mut b = model("birds", "Tropical", &[("activity", 0.8), ("time_of_day", 0.3)]);
    assert!(b.set_param_by_name("species/tropical", 0.0));
    let x = render(b.as_mut(), 20.0);
    assert!(rms(&x) > 1e-3, "the tropical chorus sings");
}

fn bird(species: &str, individual: f32) -> Box<dyn Model> {
    model("bird", species, &[("bird/individual", individual), ("space/reverb", 0.0), ("distance", 0.0), ("activity", 1.0)])
}

#[test]
fn kookaburra_laughs_in_a_fast_regular_run_of_notes() {
    // Measured on 427327: 45-150 ms notes every 0.11-0.22 s, more than 20 in a laugh; the 3rd
    // harmonic (2.4 kHz) is the strongest, on a 650-830 Hz fundamental.
    let mut m = bird("Kookaburra", 0.0);
    m.set_input_by_name("activity", 1.0);
    let x = render(m.as_mut(), 60.0);
    let frames = track(&x, 1500.0, 3200.0, 512);
    let ns = notes(&frames, 25.0, 0.02);
    let ivs: Vec<f32> = ns.windows(2).map(|w| w[1].t - w[0].t).filter(|d| *d < 0.4).collect();
    assert!(ivs.len() >= 20, "a laugh has many notes: {} intervals", ivs.len());
    let med = median(ivs.clone());
    let regular = ivs.iter().filter(|d| (**d - med).abs() < 0.06).count() as f32 / ivs.len() as f32;
    println!("{} notes, interval median {med:.3} s, {:.0} % within 60 ms of it", ns.len(), regular * 100.0);
    assert!((0.11..0.23).contains(&med));
    assert!(regular > 0.6, "the laugh is rhythmic");
    // The strongest partial is near 2.4 kHz, three times the fundamental.
    let hz = median(ns.iter().map(|n| n.hz).collect());
    println!("strongest partial {hz:.0} Hz");
    assert!((1900.0..2700.0).contains(&hz));
}

#[test]
fn screaming_piha_sweeps_up_to_five_kilohertz_and_back() {
    let mut m = bird("Screaming piha", 0.0);
    let x = render(m.as_mut(), 30.0);
    let f = track(&x, 900.0, 7000.0, 512);
    let top = f.iter().map(|f| f.db).fold(f32::MIN, f32::max);
    let loud: Vec<f32> = f.iter().filter(|f| f.db > top - 20.0).map(|f| f.hz).collect();
    let hi = loud.iter().filter(|h| **h > 4300.0).count() as f32 / loud.len() as f32;
    let lo = loud.iter().filter(|h| **h < 1700.0).count() as f32 / loud.len() as f32;
    println!("piha: {:.0} % of loud frames above 4.3 kHz, {:.0} % below 1.7 kHz", hi * 100.0, lo * 100.0);
    assert!(hi > 0.15 && lo > 0.15);
}

#[test]
fn bellbird_tocks_ring_at_1_55_khz_every_0_69_s() {
    let mut m = bird("Bellbird", 1.0);
    let x = render(m.as_mut(), 60.0);
    let f = track(&x, 1200.0, 2000.0, 1024);
    let ns = notes(&f, 15.0, 0.03);
    let hz = median(ns.iter().map(|n| n.hz).collect());
    let ivs: Vec<f32> = ns.windows(2).map(|w| w[1].t - w[0].t).filter(|d| (0.5..0.9).contains(d)).collect();
    println!("bellbird: {} notes at {hz:.0} Hz, {} tocks, median interval {:.3}", ns.len(), ivs.len(), if ivs.is_empty() { 0.0 } else { median(ivs.clone()) });
    assert!((1450.0..1650.0).contains(&hz));
    assert!(ivs.len() >= 5 && (0.64..0.74).contains(&median(ivs)));
}

// ---- frogs ----

#[test]
fn coqui_calls_ko_kee_a_near_octave_apart() {
    // Measured (191524, 858209): "ko" 1.5-1.65 kHz, 0.1-0.3 s; "KEE" 2.6-3.1 kHz (1.75-2.0
    // times higher) starting 0.2-0.35 s after "ko".
    let mut m = model("frogs", "Coqui", &[("activity", 0.9), ("chorus/frogs", 1.0), ("space/distance", 0.0), ("space/reverb", 0.0)]);
    let x = render(m.as_mut(), 40.0);
    let ns = notes(&track(&x, 1000.0, 4000.0, 512), 20.0, 0.01);
    let mut pairs = Vec::new();
    for w in ns.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.hz < 2000.0 && b.hz > 2000.0 && b.t - a.t < 0.5 {
            pairs.push((b.hz / a.hz, b.t - a.t, a.hz));
        }
    }
    println!("{} notes, {} ko-kee pairs", ns.len(), pairs.len());
    assert!(pairs.len() >= 8, "the coqui calls ko-kee");
    let ratio = median(pairs.iter().map(|p| p.0).collect());
    let gap = median(pairs.iter().map(|p| p.1).collect());
    let ko = median(pairs.iter().map(|p| p.2).collect());
    println!("ko {ko:.0} Hz, kee/ko {ratio:.2}, onset to onset {gap:.3} s");
    assert!((1400.0..1750.0).contains(&ko));
    assert!((1.7..2.1).contains(&ratio), "ko-KEE interval {ratio}");
    assert!((0.2..0.35).contains(&gap));
    // "KEE" is the longer note.
    let ko_dur = median(ns.iter().filter(|n| n.hz < 2000.0).map(|n| n.dur).collect());
    let kee_dur = median(ns.iter().filter(|n| n.hz >= 2000.0).map(|n| n.dur).collect());
    println!("ko {ko_dur:.3} s, kee {kee_dur:.3} s");
    assert!(kee_dur > ko_dur);
}

#[test]
fn rainforest_frogs_whistle_near_2_and_3_5_khz() {
    let mut m = model("frogs", "Rainforest", &[("activity", 0.9)]);
    let x = render(m.as_mut(), 30.0);
    let low = band_share(&x, 1800.0, 2300.0);
    let high = band_share(&x, 3000.0, 4200.0);
    println!("1.8-2.3 kHz {:.0} %, 3-4.2 kHz {:.0} %", low * 100.0, high * 100.0);
    assert!(low > 0.1 && high > 0.1 && low + high > 0.45);
}

// ---- primates ----

#[test]
fn howler_roar_is_low_rough_and_long() {
    // Measured (414248, 232748, 332723): roars of 2-5 s on a 95-115 Hz fundamental, the
    // spectrum peaking at 300-800 Hz and 20 dB down by 2.5 kHz.
    let mut m = model("primates", "Howler monkeys", &[("activity", 1.0), ("troop/size", 1.0), ("space/distance", 0.0), ("space/reverb", 0.0)]);
    let x = render(m.as_mut(), 60.0);
    assert!(rms(&x) > 1e-3);
    let below = band_share(&x, 60.0, 2500.0);
    let core = band_share(&x, 250.0, 1000.0);
    println!("howler: {:.0} % below 2.5 kHz, {:.0} % in 250-1000 Hz", below * 100.0, core * 100.0);
    assert!(below > 0.85 && core > 0.45);
    // Fundamental: the spacing of the harmonics (autocorrelation of the band 60-1500 Hz).
    let env = envelope(&x, 100.0);
    let top = env.iter().cloned().fold(0.0, f32::max);
    let mut f0s = Vec::new();
    for (k, e) in env.iter().enumerate() {
        if *e < top * 0.5 {
            continue;
        }
        let s = &x[k * 4800..(k * 4800 + 4096).min(x.len())];
        if s.len() < 4096 {
            continue;
        }
        let ac = |lag: usize| s.iter().zip(&s[lag..]).map(|(a, b)| a * b).sum::<f32>();
        let lag = (SR as usize / 160..SR as usize / 70).max_by(|a, b| ac(*a).total_cmp(&ac(*b))).unwrap();
        f0s.push(SR / lag as f32);
    }
    let f0 = median(f0s);
    println!("f0 {f0:.0} Hz");
    assert!((80.0..130.0).contains(&f0), "roar fundamental {f0}");
    // Roars are long: the longest loud run lasts 2 s or more.
    let mut run = 0;
    let mut longest = 0;
    for e in &env {
        run = if *e > top * 0.25 { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    println!("longest roar {:.1} s", longest as f32 * 0.1);
    assert!(longest >= 20);
}

#[test]
fn howler_troop_roars_together() {
    // A troop joins in: in a troop of five, most roars overlap another's.
    let mut m = model("primates", "Howler monkeys", &[("activity", 0.8), ("space/reverb", 0.0)]);
    let mut solo = model("primates", "Howler monkeys", &[("activity", 0.8), ("space/reverb", 0.0), ("troop/size", 1.0)]);
    let (a, b) = (render(m.as_mut(), 90.0), render(solo.as_mut(), 90.0));
    println!("troop rms {:.4}, one {:.4}", rms(&a), rms(&b));
    assert!(rms(&a) > 1.4 * rms(&b));
}

#[test]
fn gibbon_great_call_accelerates_and_rises() {
    // Measured (67355): whoops start 1.45, 1.1, 0.95, 0.75 s apart, each starting higher
    // (1.0 -> 1.55 kHz).
    let mut m = model("primates", "Gibbons", &[("activity", 1.0), ("troop/size", 1.0), ("space/distance", 0.0), ("space/reverb", 0.0)]);
    let x = render(m.as_mut(), 90.0);
    let ns = notes(&track(&x, 850.0, 3500.0, 1024), 18.0, 0.02);
    // Whoops: notes of 0.3 s or more.
    let whoops: Vec<Note> = ns.into_iter().filter(|n| n.dur > 0.3).collect();
    let mut calls: Vec<Vec<Note>> = Vec::new();
    for w in whoops {
        match calls.last_mut() {
            Some(c) if w.t - c.last().unwrap().t < 2.0 => c.push(w),
            _ => calls.push(vec![w]),
        }
    }
    let calls: Vec<_> = calls.into_iter().filter(|c| c.len() >= 4).collect();
    assert!(!calls.is_empty(), "no great call");
    for c in &calls {
        let ivs: Vec<f32> = c.windows(2).map(|w| w[1].t - w[0].t).collect();
        println!("great call: intervals {:?}, pitches {:?}", ivs.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>(), c.iter().map(|n| n.hz.round()).collect::<Vec<_>>());
        assert!(ivs[0] > 1.25 * ivs[ivs.len() - 1], "the whoops speed up");
        assert!(c[c.len() - 1].hz > c[0].hz, "and rise");
    }
}

#[test]
fn monkeys_scream_when_alarmed() {
    let calm = render(model("primates", "Monkey troop", &[("activity", 0.8), ("excitement", 0.0)]).as_mut(), 30.0);
    let alarm = render(model("primates", "Monkey troop", &[("activity", 0.8), ("excitement", 1.0)]).as_mut(), 30.0);
    // Alarm screams sit higher (the 2nd harmonic at 2.7 kHz is the strongest).
    let (c, a) = (band_share(&calm, 2200.0, 3200.0), band_share(&alarm, 2200.0, 3200.0));
    println!("2.2-3.2 kHz share: calm {:.0} %, alarm {:.0} %", c * 100.0, a * 100.0);
    assert!(rms(&calm) > 1e-3 && a > c);
}

// ---- insects ----

#[test]
fn rainforest_cicadas_are_a_dense_loud_band() {
    // A wall: energy concentrated in 2.5-11 kHz, sounding nearly all the time.
    let mut m = model("insects", "Rainforest day", &[("daylight", 1.0), ("temperature", 0.8), ("density", 0.9)]);
    let x = render(m.as_mut(), 40.0);
    let x = &x[(10.0 * SR) as usize..];
    let share = band_share(x, 2500.0, 11000.0);
    let env = envelope(x, 100.0);
    let top = env.iter().cloned().fold(0.0, f32::max);
    let dense = env.iter().filter(|e| **e > top * 0.1).count() as f32 / env.len() as f32;
    println!("2.5-11 kHz {:.0} %, sounding {:.0} % of the time, rms {:.3}", share * 100.0, dense * 100.0, rms(x));
    assert!(share > 0.8 && dense > 0.9 && rms(x) > 0.01);
    // The wall is the heat of the day: by night only a few crickets are left.
    let night = render(model("insects", "Rainforest day", &[("daylight", 0.0), ("temperature", 0.8), ("density", 0.9)]).as_mut(), 40.0);
    println!("night rms {:.3}", rms(&night[(10.0 * SR) as usize..]));
    assert!(rms(&night[(10.0 * SR) as usize..]) < 0.6 * rms(x));
}

#[test]
fn burst_cicada_repeats_every_1_65_s() {
    let mut m = model(
        "insects",
        "Rainforest day",
        &[("daylight", 1.0), ("temperature", 0.8), ("density", 0.8), ("tropical/pulse", 0.0), ("tropical/count", 1.0), ("tropical/wall", 0.0), ("cricket/level", 0.0), ("chorus/level", 0.0)],
    );
    let x = render(m.as_mut(), 40.0);
    // 50 ms frames (the buzz itself is 145 clicks a second), onsets with hysteresis.
    let env = envelope(&x, 50.0);
    let top = env.iter().cloned().fold(0.0, f32::max);
    let mut onsets = Vec::new();
    let mut on = false;
    for (k, e) in env.iter().enumerate() {
        if !on && *e > top * 0.4 {
            on = true;
            onsets.push(k as f32 * 0.05);
        } else if on && *e < top * 0.1 {
            on = false;
        }
    }
    let ivs: Vec<f32> = onsets.windows(2).map(|w| w[1] - w[0]).filter(|d| *d < 2.5).collect();
    let med = median(ivs.clone());
    println!("{} bursts, median period {med:.2} s", ivs.len() + 1);
    assert!(ivs.len() >= 8 && (1.5..1.8).contains(&med));
}

// ---- the jungle ----

#[test]
fn jungle_follows_the_day() {
    let level = |t: f32, band: (f32, f32)| {
        let mut m = model("jungle", "Amazon", &[("time_of_day", t), ("density", 0.8)]);
        let x = render(m.as_mut(), 25.0);
        let x = &x[(5.0 * SR) as usize..];
        (rms(x), band_share(x, band.0, band.1))
    };
    // Dawn: the howlers' low roar is a large share; noon: the cicada band; night: frogs and
    // katydids, quieter than the day.
    let (dawn, dawn_low) = level(0.22, (150.0, 1000.0));
    let (noon, noon_cic) = level(0.55, (2500.0, 11000.0));
    let (night, night_low) = level(0.0, (150.0, 1000.0));
    println!("dawn rms {dawn:.3} (150-1000 Hz {:.0} %), noon {noon:.3} (cicada band {:.0} %), night {night:.3} ({:.0} % low)", dawn_low * 100.0, noon_cic * 100.0, night_low * 100.0);
    assert!(dawn > 0.005 && noon > 0.005 && night > 0.002);
    assert!(noon_cic > 0.45, "the cicada wall at noon");
    assert!(dawn_low > 0.2 && dawn_low > night_low * 2.0, "howlers at dawn");
}

#[test]
fn rain_patters_and_the_canopy_drips_after() {
    let mut m = model("jungle", "Amazon", &[("time_of_day", 0.0), ("rain", 0.0), ("density", 0.2)]);
    m.set_param_by_name("mix/frogs", 0.0);
    m.set_param_by_name("mix/insects", 0.0);
    let dry = rms(&render(m.as_mut(), 8.0));
    m.set_input_by_name("rain", 0.8);
    let wet = rms(&render(m.as_mut(), 20.0)[(10.0 * SR) as usize..]);
    m.set_input_by_name("rain", 0.0);
    let after = render(m.as_mut(), 12.0);
    let after = rms(&after[(4.0 * SR) as usize..]);
    println!("dry {dry:.4}, raining {wet:.4}, after {after:.4}");
    assert!(wet > 3.0 * dry.max(1e-4));
    assert!(after > dry && after < wet, "the canopy drips on");
}

#[test]
fn jungle_is_bounded_click_free_stereo_and_cheap() {
    for (t, rain) in [(0.22, 0.0), (0.55, 0.0), (0.6, 0.9), (0.77, 0.0), (0.95, 0.3)] {
        let mut m = model("jungle", "Amazon", &[("time_of_day", t), ("rain", rain), ("density", 1.0)]);
        let start = std::time::Instant::now();
        let (l, r) = render_stereo(m.as_mut(), 20.0);
        let speed = 20.0 / start.elapsed().as_secs_f32();
        let peak = l.iter().chain(&r).fold(0.0f32, |a, s| a.max(s.abs()));
        assert!(l.iter().chain(&r).all(|s| s.is_finite()) && peak <= 1.0, "peak {peak}");
        // Stereo: the two sides differ.
        let diff: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
        let side = rms(&diff) / rms(&l).max(1e-9);
        // Clicks: no sample-to-sample jump far above the signal's own slope.
        let slope: Vec<f32> = l.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
        let typical = rms(&slope);
        let worst = slope.iter().cloned().fold(0.0, f32::max);
        println!("t {t} rain {rain}: peak {peak:.2}, side/left {side:.2}, worst step {:.1}x rms step, {speed:.0}x real time", worst / typical);
        assert!(side > 0.1, "stereo");
        assert!(worst < 25.0 * typical, "a click: {worst} vs {typical}");
        // Alone it runs ~30x real time (3 % of a core, `render_jungle cpu`); the floor leaves
        // room for the other tests running in parallel on a busy machine.
        assert!(speed > 3.0, "{speed}x real time");
    }
}

#[test]
fn jungle_width_zero_is_mono_and_silent_mix_is_silent() {
    let mut m = model("jungle", "Amazon", &[("time_of_day", 0.5)]);
    m.set_param_by_name("space/width", 0.0);
    let (l, r) = render_stereo(m.as_mut(), 6.0);
    assert!(l == r);
    let mut q = model("jungle", "Amazon", &[("time_of_day", 0.5)]);
    for p in ["mix/birds", "mix/howlers", "mix/monkeys", "mix/insects", "mix/frogs", "mix/rain"] {
        q.set_param_by_name(p, 0.0);
    }
    assert!(rms(&render(q.as_mut(), 4.0)) < 1e-6);
}
