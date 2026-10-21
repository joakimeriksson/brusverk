//! Render rainforest sounds for comparison with recordings, and the jungle demo.
//!   cargo run -p brusverk-core --release --example render_jungle -- preset <generator> <preset> <out.wav> <secs> [name=value ...]
//!     `name=value` sets an input if one has that name, else a param. Stereo, 16-bit.
//!   cargo run -p brusverk-core --release --example render_jungle -- day <out.wav> [secs=150]
//!     A rainforest day compressed into `secs`: dawn howlers, the day's birds and cicadas, a rain
//!     shower in the afternoon, the dusk cicadas, the night's frogs.
//!   cargo run -p brusverk-core --release --example render_jungle -- cpu
//!     Real-time factor of the jungle at a few times of day.
use brusverk_core::{generators, Model};

const SR: f32 = 48000.0;

fn write_wav(path: &str, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for i in 0..l.len() {
        w.write_sample((l[i].clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((r[i].clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let peak = l.iter().chain(r).fold(0.0f32, |a, s| a.max(s.abs()));
    println!("{path} peak {peak:.2}");
}

fn model(generator: &str, preset: &str, sets: &[String]) -> Box<dyn Model> {
    let mut m = generators::create(generator, SR).unwrap_or_else(|| panic!("no generator {generator}"));
    let i = m.desc().preset_index(preset).unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(i);
    for s in sets {
        let (k, v) = s.split_once('=').expect("name=value");
        let v: f32 = v.parse().unwrap();
        assert!(m.set_input_by_name(k, v) || m.set_param_by_name(k, v), "no input or param {k}");
    }
    m.snap();
    m
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("preset") => {
            let secs: f32 = args[4].parse().unwrap();
            let mut m = model(&args[1], &args[2], &args[5..]);
            let n = (secs * SR) as usize;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                m.render_stereo(a, b);
            }
            write_wav(&args[3], &l, &r);
        }
        Some("day") => {
            let secs: f32 = args.get(2).map_or(150.0, |s| s.parse().unwrap());
            let mut m = model("jungle", "Amazon", &[]);
            // Hour of the day against the clip's time (fractions of the clip), and the rain.
            let hours = [(0.0, 4.6), (0.22, 6.5), (0.35, 10.0), (0.5, 14.0), (0.62, 16.5), (0.75, 18.3), (0.88, 20.5), (1.0, 23.0)];
            let rain = [(0.0, 0.0), (0.47, 0.0), (0.5, 0.75), (0.58, 0.75), (0.62, 0.0), (1.0, 0.0)];
            let lookup = |t: &[(f32, f32)], x: f32| {
                let mut y = t[0].1;
                for w in t.windows(2) {
                    if x >= w[0].0 && x <= w[1].0 {
                        y = w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0);
                    }
                }
                y
            };
            m.set_input_by_name("time_of_day", hours[0].1 / 24.0);
            m.set_input_by_name("density", 0.75);
            m.snap();
            let n = (secs * SR) as usize;
            let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
            for (k, (a, b)) in l.chunks_mut(512).zip(r.chunks_mut(512)).enumerate() {
                let x = (k * 512) as f32 / n as f32;
                m.set_input_by_name("time_of_day", lookup(&hours, x) / 24.0);
                m.set_input_by_name("rain", lookup(&rain, x));
                m.render_stereo(a, b);
            }
            write_wav(&args[1], &l, &r);
        }
        Some("cpu") => {
            for (label, t, rain) in [("dawn", 0.22, 0.0), ("noon", 0.5, 0.0), ("dusk", 0.77, 0.0), ("night", 0.95, 0.0), ("rain", 0.6, 0.8)] {
                let mut m = model("jungle", "Amazon", &[format!("time_of_day={t}"), format!("rain={rain}"), "density=1".into()]);
                let secs = 30.0;
                let n = (secs * SR) as usize;
                let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
                let start = std::time::Instant::now();
                for _ in 0..n / 512 {
                    m.render_stereo(&mut l, &mut r);
                }
                let used = start.elapsed().as_secs_f32();
                println!("{label:6} {:.2} % of one core ({:.0}x real time)", 100.0 * used / secs, secs / used);
            }
        }
        _ => eprintln!("usage: render_jungle preset|day|cpu ..."),
    }
}
