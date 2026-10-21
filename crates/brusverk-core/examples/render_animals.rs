//! Render any generator for listening and analysis, driven from the command line (used for the
//! wild-animal sounds: `wolf_*`, `horse*`, `insect_*`, `bat_colony`, `snake`, ...).
//!
//!   cargo run -p brusverk-core --release --example render_animals -- out.wav NAME PRESET SECS [ARGS...]
//!
//! ARGS:
//!   input=0.5                 an input, constant
//!   input=0:0.1,4:0.9         an input moved through (time s : value) keys, linearly
//!   param/name=1.2            a parameter (after the preset)
//!   @0,2.5,6                  trigger() at these times (one-shots, footstep-style events)
//! Writes 16-bit stereo at 48 kHz.
use brusverk_core::generators;

const SR: f32 = 48000.0;
const BLOCK: usize = 256;

fn at(keys: &[(f32, f32)], t: f32) -> f32 {
    if t <= keys[0].0 {
        return keys[0].1;
    }
    for w in keys.windows(2) {
        let ((t0, v0), (t1, v1)) = (w[0], w[1]);
        if t <= t1 {
            return v0 + (v1 - v0) * (t - t0) / (t1 - t0).max(1e-6);
        }
    }
    keys[keys.len() - 1].1
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (out, name, preset, secs) = (&a[0], &a[1], &a[2], a[3].parse::<f32>().expect("secs"));
    let mut m = generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"));
    let pi = m.desc().preset_index(preset).unwrap_or_else(|| panic!("no preset {preset}"));
    m.load_preset(pi);
    let mut inputs: Vec<(usize, Vec<(f32, f32)>)> = Vec::new();
    let mut triggers: Vec<f32> = Vec::new();
    for arg in &a[4..] {
        if let Some(t) = arg.strip_prefix('@') {
            triggers.extend(t.split(',').map(|v| v.parse::<f32>().expect("trigger time")));
            continue;
        }
        let (k, v) = arg.split_once('=').expect("key=value");
        if let Some(i) = m.desc().input_index(k) {
            let keys: Vec<(f32, f32)> = if v.contains(':') {
                v.split(',').map(|kv| kv.split_once(':').map(|(t, x)| (t.parse().unwrap(), x.parse().unwrap())).unwrap()).collect()
            } else {
                vec![(0.0, v.parse().unwrap())]
            };
            inputs.push((i, keys));
        } else {
            assert!(m.set_param_by_name(k, v.parse().unwrap()), "{name} has no input or param {k}");
        }
    }
    for (i, k) in &inputs {
        m.set_input(*i, k[0].1);
    }
    m.snap();
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut next = 0;
    triggers.sort_by(f32::total_cmp);
    let mut pos = 0;
    while pos < n {
        let t = pos as f32 / SR;
        for (i, k) in &inputs {
            m.set_input(*i, at(k, t));
        }
        while next < triggers.len() && triggers[next] <= t + 0.5 * BLOCK as f32 / SR {
            m.trigger();
            next += 1;
        }
        let e = (pos + BLOCK).min(n);
        m.render_stereo(&mut l[pos..e], &mut r[pos..e]);
        pos = e;
    }
    let peak = l.iter().chain(&r).fold(0.0f32, |p, s| p.max(s.abs()));
    let rms = (l.iter().chain(&r).map(|s| s * s).sum::<f32>() / (2 * n) as f32).sqrt();
    println!("{out}: peak {:.1} dBFS, rms {:.1} dBFS", 20.0 * peak.max(1e-9).log10(), 20.0 * rms.max(1e-9).log10());
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(out, spec).expect("create wav");
    for (a, b) in l.iter().zip(&r) {
        w.write_sample((a.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((b.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}
