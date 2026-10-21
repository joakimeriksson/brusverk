//! Landscape and biome sounds, rendered the way a game drives them:
//!   cargo run -p brusverk-core --example render_landscape --release -- clip out.wav GEN PRESET SECS [stereo] [k=v ...]
//!   cargo run -p brusverk-core --example render_landscape --release -- demo out.wav
//!
//! `clip` renders one generator (48 kHz WAV, mono or stereo). PRESET is a preset name or `-`.
//! Each `k=v` sets an input (`size=0.3`) or a param (`roar/level=0.8`); `k=a>b` ramps an input
//! from a to b over the clip; `trig=t1,t2,..` triggers at those times (seconds).
//!
//! `demo` writes one stereo scene: walking towards a waterfall from far to close; entering a
//! cave; crossing cracking lake ice; a volcano with lava and a small eruption; a desert gust
//! with sand; a bubbling swamp.
use brusverk_core::generators;
use brusverk_core::Model;

const SR: f32 = 48000.0;
const FRAME: usize = 480;

fn write(path: &str, l: &[f32], r: Option<&[f32]>) {
    let channels = if r.is_some() { 2 } else { 1 };
    let spec = hound::WavSpec { channels, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for i in 0..l.len() {
        w.write_sample((l[i].clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
        if let Some(r) = r {
            w.write_sample((r[i].clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
        }
    }
    w.finalize().unwrap();
    println!("{path}");
}

fn gen(name: &str, preset: &str) -> Box<dyn Model> {
    let mut m = generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"));
    if !preset.is_empty() && preset != "-" {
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

fn clip(args: &[String]) {
    let (out, name, preset, secs) = (&args[0], &args[1], &args[2], args[3].parse::<f32>().unwrap());
    let stereo = args.iter().any(|a| a == "stereo");
    let mut m = gen(name, preset);
    let mut ramps = Vec::new();
    let mut trigs = Vec::new();
    for kv in args[4..].iter().filter(|a| a.contains('=')) {
        let (k, v) = kv.split_once('=').unwrap();
        if k == "trig" {
            trigs.extend(v.split(',').map(|t| t.parse::<f32>().unwrap()));
        } else if k.contains('/') {
            assert!(m.set_param_by_name(k, v.parse().unwrap()), "no param {k}");
        } else {
            let (a, b) = v.split_once('>').unwrap_or((v, v));
            let i = m.desc().input_index(k).unwrap_or_else(|| panic!("no input {k}"));
            ramps.push((i, a.parse::<f32>().unwrap(), b.parse::<f32>().unwrap()));
        }
    }
    for &(i, a, _) in &ramps {
        m.set_input(i, a);
    }
    m.snap();
    let (l, r) = run(m.as_mut(), secs, |t, m| {
        for &(i, a, b) in &ramps {
            m.set_input(i, a + (b - a) * t / secs);
        }
        if trigs.iter().any(|&at| at >= t && at < t + FRAME as f32 / SR) {
            m.trigger();
        }
    });
    if stereo {
        write(out, &l, Some(&r));
    } else {
        write(out, &l, None);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("clip") => clip(&args[1..]),
        Some("demo") => demo(&args[1]),
        _ => eprintln!("usage: render_landscape clip|demo ..."),
    }
}

/// One layer of the demo: a generator from `start` to `end` seconds of the scene, faded in and
/// out over `fade` seconds, at `gain`, driven by `plan(t)` (seconds since `start`).
type Plan = Box<dyn FnMut(f32, &mut dyn Model)>;

struct Layer {
    name: &'static str,
    preset: &'static str,
    start: f32,
    end: f32,
    fade: f32,
    gain: f32,
    plan: Plan,
}

fn layer(name: &'static str, preset: &'static str, start: f32, end: f32, gain: f32, plan: impl FnMut(f32, &mut dyn Model) + 'static) -> Layer {
    Layer { name, preset, start, end, fade: 1.5, gain, plan: Box::new(plan) }
}

fn ramp(t: f32, t0: f32, t1: f32, a: f32, b: f32) -> f32 {
    a + (b - a) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
}

/// Trigger when `t` (10 ms frames) passes any of `at`.
fn at(t: f32, times: &[f32]) -> bool {
    times.iter().any(|&a| a >= t && a < t + FRAME as f32 / SR)
}

fn inputs(m: &mut dyn Model, kv: &[(&str, f32)]) {
    for (k, v) in kv {
        assert!(m.set_input_by_name(k, *v), "{} has no input {k}", m.desc().name);
    }
}

fn demo(out: &str) {
    const SECS: f32 = 76.0;
    let layers = vec![
        // 0-15 s: walking towards a waterfall, from far through the trees into the spray.
        layer("waterfall", "", 0.0, 16.0, 1.0, |t, m| inputs(m, &[("size", 0.75), ("distance", ramp(t, 0.5, 13.0, 1.0, 0.02))])),
        // 15-28 s: into a cave; the entrance moans, then deeper the cavern opens up.
        layer("cave", "", 14.5, 29.0, 1.1, |t, m| {
            inputs(m, &[("size", ramp(t, 1.0, 10.0, 0.15, 1.0)), ("drips", 0.6), ("wind", ramp(t, 0.0, 6.0, 0.8, 0.1))]);
            if at(t, &[5.0, 10.5]) {
                m.trigger();
            }
        }),
        // 28-40 s: crossing a frozen lake that sings; a step cracks the ice now and then.
        layer("wind", "Blizzard", 27.5, 41.0, 0.25, |_, m| inputs(m, &[("strength", 0.3), ("gustiness", 0.6)])),
        layer("lake_ice", "Singing lake", 27.5, 41.0, 1.0, |t, m| {
            inputs(m, &[("activity", ramp(t, 0.0, 8.0, 0.45, 0.8)), ("distance", 0.45)]);
            if at(t, &[2.0, 4.5, 7.0, 9.5]) {
                m.set_input_by_name("distance", 0.05);
                m.trigger();
            }
        }),
        // 40-54 s: a volcano: a lava lake blooping and crackling, then a small eruption.
        layer("lava", "Lava lake", 40.0, 55.0, 1.0, |_, m| inputs(m, &[("activity", 0.75), ("crust", 0.5), ("distance", 0.2)])),
        layer("eruption", "Small burst", 40.0, 55.0, 1.6, |t, m| {
            inputs(m, &[("power", 1.0), ("distance", 0.25)]);
            if at(t, &[5.5]) {
                m.trigger();
            }
        }),
        // 54-65 s: a desert gust drives the sand; then a dune face slides and sings.
        layer("wind", "Desert", 54.0, 66.0, 0.6, |t, m| inputs(m, &[("strength", ramp(t, 0.0, 3.0, 0.3, 0.75) - ramp(t, 5.0, 9.0, 0.0, 0.4)), ("gustiness", 0.6)])),
        layer("desert", "", 54.0, 66.0, 1.0, |t, m| {
            let gust = ramp(t, 0.0, 3.0, 0.25, 0.85) - ramp(t, 5.0, 9.0, 0.0, 0.5);
            let slide = ramp(t, 5.0, 6.0, 0.0, 0.9) - ramp(t, 10.0, 11.0, 0.0, 0.9);
            inputs(m, &[("wind", gust), ("slide", slide), ("boom", 0.9)]);
        }),
        // 65-76 s: a bubbling swamp; footsteps squelch out of the mud.
        layer("swamp", "", 65.0, SECS, 1.0, |t, m| {
            inputs(m, &[("bubbling", 0.8), ("mud", 0.7), ("distance", 0.1)]);
            if at(t, &[2.0, 4.2, 6.5]) {
                m.trigger();
            }
        }),
    ];
    let n = (SECS * SR) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    for mut ly in layers {
        let mut m = gen(ly.name, ly.preset);
        (ly.plan)(0.0, m.as_mut());
        m.snap();
        let (a, b) = ((ly.start * SR) as usize, ((ly.end * SR) as usize).min(n));
        let (mut bl, mut br) = (vec![0.0f32; FRAME], vec![0.0f32; FRAME]);
        let mut i = a;
        while i < b {
            let k = FRAME.min(b - i);
            let t = (i - a) as f32 / SR;
            (ly.plan)(t, m.as_mut());
            m.render_stereo(&mut bl[..k], &mut br[..k]);
            for j in 0..k {
                let tt = (i + j) as f32 / SR;
                let g = ly.gain * ((tt - ly.start) / ly.fade).clamp(0.0, 1.0) * ((ly.end - tt) / ly.fade).clamp(0.0, 1.0);
                l[i + j] += bl[j] * g;
                r[i + j] += br[j] * g;
            }
            i += k;
        }
    }
    write(out, &l, Some(&r));
}
