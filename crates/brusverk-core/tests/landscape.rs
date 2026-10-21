//! Landscapes and biomes: what each sound must keep from the recordings it was measured against.
//!
//! References (CC0, Freesound; listed with titles in target/refs/landscape/*/SOURCES.tsv):
//! * waterfalls: willstepp 188295, Masou 250943, Alayan 395377, VKProduktion 215712 (small and
//!   close), Nox_Sound 690224 (Skogafoss), felix.blume 674672, Yoyodaman234 348827 and jemtman
//!   172997 (distant);
//! * caves: CHallSmith 870748, Sclolex 177958, fonografico 636125, marc.om 804853, Selector
//!   402929, szegvari 514500, pointlessperson1 740041;
//! * lake ice: Vrymaa 737896, toban 613571, aerror 847807, mannhawks 141284/141285, kyles 452261;
//!   glaciers and icebergs: CCCanary 271008, felix.blume 133754; icicles: AugustSandberg
//!   677716/677719, RMSound 264420, GodofPH 114253;
//! * volcanoes: e__ 172936 (Kilauea lava lake), felix.blume 663040 (Yasur eruptions), and mud
//!   pots: RTB45 415608/415609, Breviceps 456806, qubodup 783118, CHallSmith 870749;
//! * desert: Vrymaa 825860 (sand on a dune), Johnnie_Holiday 653126 (singing dune);
//! * geysers: mariethompson 516934, tammarpokk 414762; rockslides: betchkal 500638,
//!   craigsmith 438683.
use brusverk_core::generators::{self, landscape};
use brusverk_core::render::{peak, rms};
use brusverk_core::Model;

const SR: f32 = 48000.0;
const NAMES: [&str; 11] = ["waterfall", "cave", "lake_ice", "glacier", "icicle", "lava", "eruption", "desert", "swamp", "geyser", "rockslide"];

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

fn set(m: &mut dyn Model, param: &str, v: f32) {
    assert!(m.set_param_by_name(param, v), "{} has no param {param}", m.desc().name);
}

fn input(m: &mut dyn Model, name: &str, v: f32) {
    assert!(m.set_input_by_name(name, v), "{} has no input {name}", m.desc().name);
}

/// Power spectrum (radix-2 FFT of a Hann-windowed, zero-padded frame) and its bin width.
fn spectrum(x: &[f32]) -> (Vec<f32>, f32) {
    let n = x.len().next_power_of_two().max(1024);
    let mut re: Vec<f32> = (0..n)
        .map(|i| if i < x.len() { x[i] * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len() as f32).cos()) } else { 0.0 })
        .collect();
    let mut im = vec![0.0f32; n];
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
        let w = -std::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = ((w * k as f32).cos(), (w * k as f32).sin());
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
    ((0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect(), SR / n as f32)
}

/// The strongest frequency between `lo` and `hi` Hz.
fn dominant(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (p, df) = spectrum(x);
    let (a, b) = ((lo / df) as usize, ((hi / df) as usize).min(p.len() - 1));
    let k = (a..=b).max_by(|&i, &j| p[i].total_cmp(&p[j])).unwrap();
    k as f32 * df
}

/// Energy-weighted mean of log2(frequency) above 30 Hz: where a sound sits, in octaves.
fn log_centroid(x: &[f32]) -> f32 {
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for frame in x.chunks(8192).filter(|c| c.len() == 8192) {
        let (p, df) = spectrum(frame);
        for (k, &v) in p.iter().enumerate().skip((30.0 / df) as usize) {
            num += ((k as f32 * df).log2() * v) as f64;
            den += v as f64;
        }
    }
    ((num / den.max(1e-30)) as f32).exp2()
}

/// RMS of 10 ms frames, in dB.
fn envelope_db(x: &[f32], ms: f32) -> Vec<f32> {
    x.chunks((ms * 0.001 * SR) as usize).map(|c| 20.0 * rms(c).max(1e-9).log10()).collect()
}

fn percentile(mut v: Vec<f32>, q: f32) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f32 * q) as usize]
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

// ---- waterfall ----

fn waterfall(size: f32, distance: f32) -> Vec<f32> {
    let mut m = gen("waterfall", "");
    input(m.as_mut(), "size", size);
    input(m.as_mut(), "distance", distance);
    m.snap();
    render(m.as_mut(), 1.0);
    render(m.as_mut(), 12.0)
}

#[test]
fn a_bigger_waterfall_is_lower_and_denser() {
    // Measured: a small cascade close up centres near 2-2.8 kHz (log-centroid), a huge falls near
    // 850 Hz; in the mid band (600-2500 Hz) both are steady noise, but the small one's splashes
    // stand out more.
    let (small, big) = (waterfall(0.05, 0.1), waterfall(1.0, 0.1));
    let (cs, cb) = (log_centroid(&small), log_centroid(&big));
    println!("waterfall log-centroid: small {cs:.0} Hz, huge {cb:.0} Hz");
    assert!(cs > 1800.0 && cs < 4500.0, "a small cascade sits at {cs:.0} Hz");
    assert!(cb > 500.0 && cb < 1300.0, "a huge falls sits at {cb:.0} Hz");
    assert!((cs / cb).log2() > 1.0, "a bigger falls should be at least an octave lower");
    // Denser: the low band of a big falls is a Gaussian roar of countless overlapping impacts
    // (measured kurtosis 2.8-3.1); a small cascade's separate splashes make it peaky (3.4-7.8).
    let kurtosis = |x: &[f32]| {
        let y = band(x, 30.0, 150.0);
        let m2 = y.iter().map(|v| (v * v) as f64).sum::<f64>() / y.len() as f64;
        let m4 = y.iter().map(|v| (v * v * v * v) as f64).sum::<f64>() / y.len() as f64;
        (m4 / (m2 * m2)) as f32
    };
    let (ks, kb) = (kurtosis(&small), kurtosis(&big));
    println!("30-150 Hz kurtosis: small {ks:.1}, huge {kb:.1}");
    assert!(kb < 3.6 && ks > kb + 0.5, "a bigger falls should be denser: kurtosis {kb:.1} vs {ks:.1}");
}

#[test]
fn a_far_waterfall_is_a_dull_rumble() {
    // Measured from a lookout: 4 kHz is 7 dB and 8 kHz 14 dB under the 1 kHz band.
    let (near, far) = (waterfall(0.6, 0.0), waterfall(0.6, 0.9));
    let hi = |x: &[f32]| rms(&band(x, 4000.0, 20000.0)) / rms(&band(x, 500.0, 2000.0));
    let (hn, hf) = (20.0 * hi(&near).log10(), 20.0 * hi(&far).log10());
    println!("waterfall >4 kHz re 0.5-2 kHz: near {hn:.1} dB, far {hf:.1} dB");
    assert!(hf < hn - 6.0, "distance should take the top off");
    assert!(rms(&far) < rms(&near) * 0.7, "and the level");
    assert!(log_centroid(&far) < log_centroid(&near));
}

#[test]
fn waterfalls_surge_like_recordings() {
    // Measured: the 100 ms level of the lowest band (30-150 Hz) spreads 3-6 dB (p90-p10), the
    // 150-600 Hz band 2-3 dB, 600-2500 Hz 1-1.6 dB: not flat white noise.
    let x = waterfall(0.5, 0.15);
    for (lo, hi, min, max) in [(30.0, 150.0, 2.0, 9.0), (150.0, 600.0, 0.9, 4.5), (600.0, 2500.0, 0.6, 2.5)] {
        let e = envelope_db(&band(&x, lo, hi), 100.0);
        let spread = percentile(e.clone(), 0.9) - percentile(e, 0.1);
        println!("waterfall {lo}-{hi} Hz: 100 ms spread {spread:.1} dB");
        assert!(spread > min && spread < max, "{lo}-{hi} Hz spreads {spread:.1} dB, measured {min}-{max}");
    }
}

// ---- ice ----

/// The pitch of a lone crack every 2 ms from its onset: the strongest frequency in 512-sample
/// windows.
fn crack_track(distance: f32) -> Vec<f32> {
    let mut m = gen("lake_ice", "");
    set(m.as_mut(), "snap/level", 0.0);
    set(m.as_mut(), "crack/echoes", 0.0);
    set(m.as_mut(), "boom/level", 0.0);
    input(m.as_mut(), "activity", 0.0);
    input(m.as_mut(), "distance", distance);
    m.snap();
    m.trigger();
    let x = render(m.as_mut(), 0.5);
    let start = x.iter().position(|s| s.abs() > 0.02 * peak(&x)).unwrap();
    (0..80).map(|k| fine_dominant(&x[start + k * 96..start + k * 96 + 512], 60.0, 8000.0)).collect()
}

/// [`dominant`] of a short frame, Hann-windowed and zero-padded to 8192 (5.9 Hz bins).
fn fine_dominant(x: &[f32], lo: f32, hi: f32) -> f32 {
    let mut buf = vec![0.0f32; 8192];
    let off = 4096 - x.len() / 2;
    for (i, v) in x.iter().enumerate() {
        buf[off + i] = v * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len() as f32).cos());
    }
    dominant(&buf, lo, hi)
}

#[test]
fn an_ice_crack_sweeps_down_with_dispersion() {
    // Measured (Vrymaa 737896): 1.5-2 kHz falling through 500 Hz after 25-40 ms and 250 Hz after
    // 55-75 ms to a 140-200 Hz tail: fast at first, then slower and slower (bending waves are
    // dispersive: the treble arrives first).
    let f = crack_track(0.3);
    println!("crack pitch every 2 ms: {:?}", f.iter().map(|v| *v as i32).collect::<Vec<_>>());
    assert!(f[0] > 1000.0, "the sweep starts at {:.0} Hz", f[0]);
    for w in f.windows(2) {
        assert!(w[1] <= w[0] * 1.05, "the pitch must only fall: {:.0} -> {:.0} Hz", w[0], w[1]);
    }
    // It settles on the low tail.
    let tail = f[70..].iter().sum::<f32>() / 10.0;
    assert!((100.0..300.0).contains(&tail), "tail at {tail:.0} Hz");
    // Above the tail, each halving takes longer than the one before (the sweep decelerates as
    // bending waves disperse), unlike a linear or exponential glide.
    let when = |k: f32| f.iter().position(|&v| v - tail < (f[0] - tail) / k).unwrap_or(f.len()) as f32 * 2.0;
    let (t2, t4, t8) = (when(2.0), when(4.0), when(8.0));
    println!("above the {tail:.0} Hz tail: halved after {t2} ms, quartered after {t4}, an eighth after {t8}");
    assert!(t2 < t4 && t4 < t8, "the pitch must keep falling");
    assert!(t4 - t2 > t2 && t8 - t4 > t4 - t2, "octave times {t2}, {}, {} ms must grow", t4 - t2, t8 - t4);
    let below = |hz: f32| f.iter().position(|&v| v < hz).unwrap_or(f.len()) as f32 * 2.0;
    let (t500, t250) = (below(500.0), below(250.0));
    println!("below 500 Hz after {t500} ms, below 250 Hz after {t250} ms");
    assert!((10.0..70.0).contains(&t500), "below 500 Hz after {t500} ms (measured 25-40)");
}

#[test]
fn a_far_crack_sweeps_slower() {
    // Averaged over a few cracks (each varies): the time to fall below 250 Hz.
    let when = |d: f32| (0..6).map(|_| crack_track(d).iter().position(|&v| v < 250.0).unwrap_or(80) as f32 * 2.0).sum::<f32>() / 6.0;
    let (near, far) = (when(0.0), when(1.0));
    println!("below 250 Hz after {near:.0} ms near, {far:.0} ms far");
    assert!(far > near * 1.3, "a far crack should take longer to fall to 250 Hz");
}

#[test]
fn dispersion_formula() {
    let f = |tau: f32| landscape::dispersion_hz(2000.0, 150.0, 0.01, 1.0, tau);
    assert_eq!(f(0.0), 2000.0);
    assert!((f(0.01) - (150.0 + 925.0)).abs() < 1e-3);
    assert!(f(10.0) < 152.0);
}

#[test]
fn icicles_shatter_bright_and_clattering() {
    // Measured (AugustSandberg 677716): centroid 2-3 kHz, 60 % of the energy above 2.5 kHz,
    // the crash spread over most of a second.
    let mut m = gen("icicle", "");
    input(m.as_mut(), "power", 1.0);
    input(m.as_mut(), "distance", 0.0);
    m.trigger();
    let len = m.length_secs().unwrap();
    let x = render(m.as_mut(), len);
    let c = log_centroid(&x);
    assert!((1500.0..6000.0).contains(&c), "icicle centroid {c:.0} Hz");
    let e = envelope_db(&x, 10.0);
    let top = e.iter().cloned().fold(-200.0, f32::max);
    let loud = e.iter().filter(|v| **v > top - 30.0).count() as f32 * 0.01;
    assert!(loud > 0.3, "the clatter lasts only {loud:.2} s within 30 dB");
}

// ---- volcano and swamp: bloops ----

/// (median length s, median dominant Hz of the first half, of the second half) of the
/// bloops in `x`, found as 5 ms level peaks of 30-1500 Hz 8 dB over the 400 ms median.
fn bloops(x: &[f32]) -> (f32, f32, f32) {
    let low = band(x, 30.0, 1500.0);
    let e = envelope_db(&low, 5.0);
    let mut rows = Vec::new();
    for k in 40..e.len().saturating_sub(40) {
        let mut win: Vec<f32> = e[k - 40..k + 40].to_vec();
        win.sort_by(|a, b| a.total_cmp(b));
        let med = win[40];
        if e[k] < med + 8.0 || e[k] < e[k - 1] || e[k] < e[k + 1] {
            continue;
        }
        let (mut a, mut b) = (k, k);
        while a > 0 && e[a] > e[k] - 20.0 && k - a < 100 {
            a -= 1;
        }
        while b + 1 < e.len() && e[b] > e[k] - 20.0 && b - k < 200 {
            b += 1;
        }
        let seg = &x[a * 240..b * 240];
        if seg.len() < 1200 {
            continue;
        }
        let h = seg.len() / 2;
        rows.push(((b - a) as f32 * 0.005, dominant(&seg[..h], 30.0, 1500.0), dominant(&seg[h..], 30.0, 1500.0)));
    }
    assert!(rows.len() > 5, "only {} bloops found", rows.len());
    let med = |f: &dyn Fn(&(f32, f32, f32)) -> f32| percentile(rows.iter().map(f).collect(), 0.5);
    (med(&|r| r.0), med(&|r| r.1), med(&|r| r.2))
}

#[test]
fn lava_bloops_are_slow_and_low() {
    // Thick lava: bubbles of 0.15-0.8 s at 40-110 Hz, rising as they burst.
    let mut m = gen("lava", "");
    for p in ["bed/level", "spatter/level", "crust/crackle", "steam/hiss", "steam/vents", "rumble/level"] {
        set(m.as_mut(), p, 0.0);
    }
    set(m.as_mut(), "bloop/per_second", 2.0);
    input(m.as_mut(), "activity", 0.8);
    m.snap();
    let (len, f1, f2) = bloops(&render(m.as_mut(), 30.0));
    println!("lava bloops: {:.0} ms, {f1:.0} Hz -> {f2:.0} Hz", len * 1000.0);
    assert!(len > 0.15, "lava bloops last {:.0} ms", len * 1000.0);
    assert!(f1 < 150.0, "lava bloops start at {f1:.0} Hz");
    assert!(f2 > f1 * 1.15, "the cavity tone rises as the bubble opens: {f1:.0} -> {f2:.0} Hz");
    // A mud pot is quicker and higher, as measured (RTB45: 115 ms, 105 -> 160 Hz).
    let mut mud = gen("lava", "Mud pot");
    for p in ["bed/level", "spatter/level", "steam/hiss", "steam/vents", "rumble/level"] {
        set(mud.as_mut(), p, 0.0);
    }
    input(mud.as_mut(), "activity", 0.8);
    mud.snap();
    let (ml, mf1, mf2) = bloops(&render(mud.as_mut(), 30.0));
    println!("mud bloops: {:.0} ms, {mf1:.0} Hz -> {mf2:.0} Hz", ml * 1000.0);
    assert!(ml < len, "mud bloops ({:.0} ms) should be quicker than lava's", ml * 1000.0);
    assert!(mf2 > mf1 * 1.15);
}

#[test]
fn swamp_mud_bloops_rise_like_mud_pots() {
    let mut m = gen("swamp", "");
    set(m.as_mut(), "air/drone", 0.0);
    input(m.as_mut(), "bubbling", 1.0);
    input(m.as_mut(), "mud", 1.0);
    m.snap();
    let (len, f1, f2) = bloops(&render(m.as_mut(), 40.0));
    println!("swamp bloops: {:.0} ms, {f1:.0} Hz -> {f2:.0} Hz", len * 1000.0);
    assert!((0.06..0.6).contains(&len));
    assert!(f2 / f1 > 1.2 && f2 / f1 < 4.0, "glide {:.2} (measured 1.4-1.5)", f2 / f1);
}

#[test]
fn an_eruption_is_deep_and_swells_and_dies() {
    // Yasur from the foot of the cone: nearly all below 250 Hz, onset within 0.15-2 s, 20 dB down
    // within 1.5-6 s of the peak.
    let mut m = gen("eruption", "");
    set(m.as_mut(), "ejecta/count", 0.0);
    input(m.as_mut(), "power", 1.0);
    input(m.as_mut(), "distance", 0.5);
    m.trigger();
    let x = render(m.as_mut(), 12.0);
    let c = log_centroid(&x);
    assert!(c < 250.0, "an eruption from the foot sits at {c:.0} Hz");
    let e = envelope_db(&x, 50.0);
    let (k, top) = e.iter().enumerate().fold((0, -200.0f32), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
    let fall = e[k..].iter().position(|v| *v < top - 20.0).unwrap() as f32 * 0.05;
    println!("eruption: peak at {:.2} s, 20 dB down {fall:.1} s later, centroid {c:.0} Hz", k as f32 * 0.05);
    assert!(k as f32 * 0.05 < 2.0 && (1.0..8.0).contains(&fall));
}

// ---- cave ----

/// The cave's decay time: Schroeder's backward-integrated energy of a stone knocked loose,
/// from -5 to -25 dB, extrapolated to 60 dB.
fn tail_secs(size: f32) -> f32 {
    let mut m = gen("cave", "");
    set(m.as_mut(), "room/tone", 0.0);
    set(m.as_mut(), "entrance/moan", 0.0);
    set(m.as_mut(), "pebbles/per_minute", 0.1);
    input(m.as_mut(), "size", size);
    input(m.as_mut(), "drips", 0.0);
    input(m.as_mut(), "wind", 0.0);
    m.snap();
    m.trigger();
    let x = render(m.as_mut(), 16.0);
    let e: Vec<f64> = x.chunks(960).map(|c| c.iter().map(|v| (v * v) as f64).sum::<f64>()).collect();
    let mut edc = vec![0.0f64; e.len()];
    let mut acc = 0.0;
    for k in (0..e.len()).rev() {
        acc += e[k];
        edc[k] = acc;
    }
    let db: Vec<f32> = edc.iter().map(|v| (10.0 * (v / edc[0]).log10()) as f32).collect();
    let at = |d: f32| db.iter().position(|v| *v < d).unwrap() as f32 * 0.02;
    3.0 * (at(-25.0) - at(-5.0))
}

#[test]
fn a_bigger_cave_has_a_longer_tail() {
    let (small, big) = (tail_secs(0.0), tail_secs(1.0));
    println!("cave decay (T20 x 3): small {small:.2} s, cathedral {big:.2} s");
    assert!(big > small * 2.0, "a cathedral cavern rings {big:.2} s, a small cave {small:.2} s");
    assert!(small > 0.5, "even a small cave echoes");
}

#[test]
fn the_cavern_reverb_decays_at_its_rt60() {
    for (scale, rt) in [(1.0, 1.5), (4.0, 6.0)] {
        let mut c = landscape::Cavern::new(SR);
        c.set(scale, rt, 0.0, 0.0, 0.1);
        let n = (rt * 1.6 * SR) as usize;
        let y: Vec<f32> = (0..n).map(|i| c.tick(if i == 0 { 1.0 } else { 0.0 }).0).collect();
        // Level 0.3-0.5 s after the onset against the level one rt60/2 later: 30 dB.
        let lvl = |t: f32| 20.0 * rms(&y[(t * SR) as usize..((t + 0.2) * SR) as usize]).log10();
        let drop = lvl(0.3) - lvl(0.3 + rt * 0.5);
        println!("cavern scale {scale} rt60 {rt}: {drop:.1} dB in rt60/2");
        assert!((20.0..40.0).contains(&drop), "scale {scale}: fell {drop:.1} dB in half its rt60");
        assert!(y.iter().all(|v| v.is_finite() && v.abs() < 1.0));
    }
}

// ---- desert ----

fn desert(boom: f32) -> Vec<f32> {
    let mut m = gen("desert", "");
    input(m.as_mut(), "wind", 0.0);
    input(m.as_mut(), "slide", 1.0);
    input(m.as_mut(), "boom", boom);
    m.snap();
    render(m.as_mut(), 1.0);
    render(m.as_mut(), 4.0)
}

#[test]
fn a_singing_dune_hums_low() {
    // Measured: a tone 40 dB over the band around it; its strongest partial at 148 Hz over a
    // 74 Hz fundamental (published: 70-105 Hz booms).
    let prominence = |x: &[f32]| {
        let (p, df) = spectrum(&x[..65536]);
        let (a, b) = ((50.0 / df) as usize, (200.0 / df) as usize);
        let k = (a..b).max_by(|&i, &j| p[i].total_cmp(&p[j])).unwrap();
        let mut around: Vec<f32> = p[(40.0 / df) as usize..(400.0 / df) as usize].to_vec();
        around.sort_by(|a, b| a.total_cmp(b));
        (k as f32 * df, 10.0 * (p[k] / around[around.len() / 2]).log10())
    };
    let ((f, sing), (_, quiet)) = (prominence(&desert(1.0)), prominence(&desert(0.0)));
    println!("dune hum at {f:.0} Hz, {sing:.0} dB over its band; without boom {quiet:.0} dB");
    assert!((60.0..200.0).contains(&f), "the hum is at {f:.0} Hz");
    assert!(sing > 25.0, "a singing dune is a tone: only {sing:.0} dB over the band");
    assert!(quiet < 15.0, "a quiet dune has no hum ({quiet:.0} dB)");
}

#[test]
fn sand_needs_wind() {
    let level = |wind: f32| {
        let mut m = gen("desert", "");
        input(m.as_mut(), "wind", wind);
        input(m.as_mut(), "slide", 0.0);
        m.snap();
        rms(&render(m.as_mut(), 4.0))
    };
    let (calm, gale) = (level(0.1), level(0.9));
    assert!(gale > calm * 10.0, "sand only moves in a wind: {calm:.4} vs {gale:.4}");
    // The hiss is high-mid, mostly above 500 Hz.
    let mut m = gen("desert", "");
    input(m.as_mut(), "wind", 0.8);
    m.snap();
    let c = log_centroid(&render(m.as_mut(), 4.0));
    assert!((800.0..5000.0).contains(&c), "sand hiss centroid {c:.0} Hz");
}

// ---- the engine ----

#[test]
fn every_landscape_is_bounded_click_free_and_real_time() {
    for name in NAMES {
        let mut m = gen(name, "");
        let d = m.desc().clone();
        assert_eq!(d.category, "landscape");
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
            let mut rng = brusverk_core::math::Rng::new(9);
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
        // Real time: 20 s at busy inputs, at least 30x faster than real time on its own.
        let mut m = gen(name, "");
        for i in 0..d.inputs.len() {
            m.set_input(i, 0.8);
        }
        m.snap();
        let t = std::time::Instant::now();
        let mut x = Vec::new();
        for k in 0..4 {
            m.trigger();
            if k == 0 || !d.one_shot {
                x.extend(render(m.as_mut(), 5.0));
            } else {
                render(m.as_mut(), 5.0);
            }
        }
        let speed = 20.0 / t.elapsed().as_secs_f32();
        // Clicks: nothing may start from silence with a jump.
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
        println!("{name:<10} {speed:6.0}x real time, peak {p:.2}, rms {:.3}, onset step {worst:.4}", rms(&x));
        assert!(speed > 30.0, "{name} renders at only {speed:.0}x real time");
        // Impacts (an icicle snapping, rocks, the shards of a calving glacier and the pops of its
        // melting ice) start with a click, as they do for real; every other sound must swell in.
        if !["icicle", "rockslide", "glacier"].contains(&name) {
            assert!(worst < 0.02, "{name}: a sound starts with a step of {worst:.3} of the peak");
        }
    }
}

#[test]
fn stereo_width_zero_is_centred() {
    for name in NAMES {
        let mut m = gen(name, "");
        let w = m.desc().param_index("space/width").unwrap_or_else(|| panic!("{name} has no width"));
        m.set_param(w, 0.0);
        for i in 0..m.desc().inputs.len() {
            m.set_input(i, 0.7);
        }
        m.snap();
        m.trigger();
        let n = (6.0 * SR) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        m.render_stereo(&mut l, &mut r);
        assert!(l == r, "{name}: width 0 must be the same in both channels");
        // At the designed width the ambiences are wide but not out of phase.
        let mut m = gen(name, "");
        for i in 0..m.desc().inputs.len() {
            m.set_input(i, 0.7);
        }
        m.snap();
        m.trigger();
        m.render_stereo(&mut l, &mut r);
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| (x * y) as f64).sum::<f64>();
        let c = dot(&l, &r) / (dot(&l, &l) * dot(&r, &r)).sqrt().max(1e-12);
        println!("{name}: L/R correlation {c:.2}");
        assert!(c > 0.0 && c < 0.999, "{name}: correlation {c:.3}");
    }
}

#[test]
fn every_ambience_is_audible_at_full_input_whatever_its_seed() {
    // The library-wide check wants rms > 0.02 at full input; ambiences built from random events
    // must clear it with a margin for every instance (each has its own random stream).
    for name in NAMES {
        let d = gen(name, "").desc().clone();
        if d.one_shot {
            continue;
        }
        for preset in 0..d.presets.len() {
            let mut worst = f32::MAX;
            for _ in 0..4 {
                let mut m = gen(name, "");
                m.load_preset(preset);
                for i in 0..d.inputs.len() {
                    m.set_input(i, 1.0);
                }
                m.snap();
                let x = render(m.as_mut(), 6.0);
                worst = worst.min(rms(&x[SR as usize..]));
            }
            println!("{name}/{}: quietest rms {worst:.3} at full input", d.presets[preset].name);
            assert!(worst > 0.03, "{name}/{} is too quiet at full input: {worst:.3}", d.presets[preset].name);
        }
    }
}

#[test]
fn levels_sit_together() {
    // At their defaults the beds sit within 14 dB of the stream (about -16.5 LUFS); lake ice and
    // the glacier are single events in near silence, so they are judged by their peaks. None is
    // pinned on the limiter.
    let mut s = gen("stream", "");
    s.snap();
    let rs = rms(&render(s.as_mut(), 8.0));
    for name in ["waterfall", "cave", "lava", "desert", "swamp", "geyser", "glacier", "lake_ice"] {
        let mut m = gen(name, "");
        m.snap();
        let x = render(m.as_mut(), 20.0);
        let db = 20.0 * (rms(&x) / rs).log10();
        println!("{name:<10} {db:+.1} dB re stream, peak {:.2}", peak(&x));
        if name == "lake_ice" || name == "glacier" {
            assert!(peak(&x) > 0.15, "{name} peaks at only {:.2}", peak(&x));
            continue;
        }
        assert!(db.abs() < 14.0, "{name} sits {db:+.1} dB from the stream");
        assert!(peak(&x) < 0.99);
    }
}
