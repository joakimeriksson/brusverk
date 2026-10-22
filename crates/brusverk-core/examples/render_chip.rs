//! Render the C64 chip generators to mono WAVs:
//!   cargo run -p brusverk-core --release --example render_chip -- sfx <dir>
//!       every `chip_sfx` preset on both chips: <dir>/sfx_<model>_<preset>.wav (three triggers
//!       each, so the variation shows), and the list with loudness and length
//!   cargo run -p brusverk-core --release --example render_chip -- sid <dir>
//!       `sid` patches played the way a game would drive the chip (PWM pad, sync lead, ring bell,
//!       filter sweep, noise drums): <dir>/sid_<model>_<patch>.wav
//!   cargo run -p brusverk-core --release --example render_chip -- demo <out.wav>
//!       everything in one reel (sfx on the 6581, then the 8580, then the sid patches)
//!   cargo run -p brusverk-core --release --example render_chip -- bench
//!       CPU per instance
use brusverk_core::generators::{self, chip};
use brusverk_core::Model;

const SR: f32 = 48000.0;

fn write(path: &str, x: &[f32]) {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for s in x {
        w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

/// Max momentary loudness (BS.1770 K-weighting, 400 ms) in LUFS.
fn lufs(x: &[f32]) -> f32 {
    let biquad = |x: &[f64], b: [f64; 3], a: [f64; 3]| {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        x.iter()
            .map(|&v| {
                let y = b[0] * v + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2;
                (x2, x1, y2, y1) = (x1, v, y1, y);
                y
            })
            .collect::<Vec<f64>>()
    };
    let x: Vec<f64> = x.iter().map(|v| *v as f64).collect();
    let y = biquad(&x, [1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585]);
    let y = biquad(&y, [1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621]);
    let w = 19200usize;
    let mut best = f64::MIN;
    let mut i = 0;
    while i + w <= y.len().max(w) {
        let seg = &y[i..(i + w).min(y.len())];
        best = best.max(-0.691 + 10.0 * (seg.iter().map(|v| v * v).sum::<f64>() / w as f64 + 1e-20).log10());
        i += 480;
    }
    best as f32
}

fn sfx(preset: &str, model: usize) -> Box<dyn Model> {
    let mut m = generators::create("chip_sfx", SR).unwrap();
    let i = m.desc().preset_index(preset).unwrap();
    m.load_preset(i);
    m.set_param_by_name("chip/model", model as f32);
    m
}

/// Three triggers of a preset, each given its full length.
fn sfx_take(preset: &str, model: usize) -> (Vec<f32>, f32, f32) {
    let mut m = sfx(preset, model);
    let len = m.length_secs().unwrap();
    let mut out = Vec::new();
    let mut first = 0.0;
    for k in 0..3 {
        m.trigger();
        let mut buf = vec![0.0; (len * SR) as usize];
        m.render_mono(&mut buf);
        if k == 0 {
            first = lufs(&buf);
        }
        out.extend_from_slice(&buf);
    }
    (out, first, len)
}

struct Driver {
    m: Box<dyn Model>,
}

impl Driver {
    fn new(preset: &str, model: usize) -> Self {
        let mut m = generators::create("sid", SR).unwrap();
        let i = m.desc().preset_index(preset).unwrap();
        m.load_preset(i);
        m.set_param_by_name("chip/model", model as f32);
        for g in ["v1/gate", "v2/gate", "v3/gate"] {
            m.set_input_by_name(g, 0.0);
        }
        Driver { m }
    }
    fn p(&mut self, name: &str, v: f32) {
        assert!(self.m.set_param_by_name(name, v), "no param {name}");
    }
    fn gate(&mut self, n: usize, on: bool) {
        self.m.set_input_by_name(&format!("v{n}/gate"), on as u8 as f32);
    }
}

/// Play `secs` of a patch, calling `each(driver, t)` every 5 ms (as a game's update would).
fn play(preset: &str, model: usize, secs: f32, mut each: impl FnMut(&mut Driver, f32)) -> Vec<f32> {
    let mut d = Driver::new(preset, model);
    let step = (0.005 * SR) as usize;
    let mut out = vec![0.0; (secs * SR) as usize];
    for (k, chunk) in out.chunks_mut(step).enumerate() {
        each(&mut d, k as f32 * 0.005);
        d.m.render_mono(chunk);
    }
    out
}

fn note(n: f32) -> f32 {
    440.0 * ((n - 69.0) / 12.0).exp2()
}

fn sid_patches(model: usize) -> Vec<(&'static str, Vec<f32>)> {
    let mut v = Vec::new();
    // PWM pad: a chord every 1.5 s, the three pulse widths swept by slow, different LFOs.
    v.push((
        "pwm_pad",
        play("Pulse pad", model, 6.5, |d, t| {
            let chords = [[57.0, 60.0, 64.0], [53.0, 57.0, 60.0], [55.0, 59.0, 62.0], [52.0, 55.0, 59.0]];
            let c = chords[((t / 1.5) as usize).min(3)];
            let on = t < 6.0 && (t % 1.5) < 1.35;
            for n in 0..3 {
                d.p(&format!("v{}/freq", n + 1), note(c[n]));
                d.p(&format!("v{}/pulse_width", n + 1), 0.5 + 0.42 * (t * [0.7, 0.9, 1.13][n] * core::f32::consts::TAU).sin());
                d.gate(n + 1, on);
            }
        }),
    ));
    // Sync lead: a melody on voice 1 (silent master), voice 2's frequency swept for the sync tear.
    v.push((
        "sync_lead",
        play("Sync lead", model, 6.0, |d, t| {
            let mel = [57.0, 60.0, 64.0, 62.0, 60.0, 64.0, 67.0, 69.0];
            let i = ((t / 0.375) as usize) % mel.len();
            let f = note(mel[i] - 12.0);
            d.p("v1/freq", f);
            let sweep = 1.5 + 3.5 * (0.5 - 0.5 * (t * 0.5 * core::f32::consts::TAU).cos());
            d.p("v2/freq", (f * sweep).min(3800.0));
            d.gate(2, t < 5.6 && (t % 0.375) < 0.33);
        }),
    ));
    // Ring bell: struck notes ringing out.
    v.push((
        "ring_bell",
        play("Ring bell", model, 6.0, |d, t| {
            let mel = [81.0, 76.0, 79.0, 72.0, 74.0, 79.0];
            let i = ((t / 0.8) as usize).min(mel.len() - 1);
            d.p("v1/freq", note(mel[i]));
            d.p("v2/freq", note(mel[i] - 12.0));
            d.p("v3/freq", note(mel[i]) * 1.41);
            let on = t < 4.8 && (t % 0.8) < 0.06;
            d.gate(1, on);
            d.gate(2, on);
        }),
    ));
    // Filter sweep: a resonant bass line, the cutoff swept up and down over 6 s.
    v.push((
        "filter_sweep",
        play("Filter bass", model, 6.5, |d, t| {
            let line = [33.0, 33.0, 45.0, 33.0, 36.0, 33.0, 43.0, 31.0];
            let i = ((t / 0.1875) as usize) % line.len();
            d.p("v1/freq", note(line[i]));
            d.p("v2/freq", note(line[i]) * 1.004);
            let u = (t / 6.0).min(1.0);
            d.p("filter/cutoff", 80.0 + 1500.0 * (core::f32::consts::PI * u).sin());
            let on = t < 6.0 && (t % 0.1875) < 0.15;
            d.gate(1, on);
            d.gate(2, on);
        }),
    ));
    // Noise drums: kick (triangle dive) and snare / hat (noise at two rates), 120 BPM.
    v.push((
        "noise_drums",
        play("Noise drum", model, 4.5, |d, t| {
            d.p("master/gain", 1.8);
            let step = (t / 0.125) as usize;
            let local = t % 0.125;
            let kick = step.is_multiple_of(4);
            let snare = step % 8 == 4;
            d.p("v2/freq", if kick { 160.0 * (-local * 30.0).exp() + 45.0 } else { 110.0 });
            d.gate(2, t < 4.0 && kick && local < 0.03);
            d.p("v1/freq", if snare { 1800.0 } else { 3800.0 });
            d.p("v1/decay", if snare { 7.0 } else { 3.0 });
            d.p("v1/sustain", 0.0);
            d.gate(1, t < 4.0 && local < 0.02 && (snare || step % 2 == 1));
        }),
    ));
    v
}

fn gap(out: &mut Vec<f32>, secs: f32) {
    out.extend(std::iter::repeat_n(0.0, (secs * SR) as usize));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("demo");
    match cmd {
        "sfx" => {
            let dir = &args[2];
            std::fs::create_dir_all(dir).unwrap();
            for (mi, model) in chip::MODEL_NAMES.iter().enumerate() {
                for name in chip::SFX_NAMES {
                    let (x, l, len) = sfx_take(name, mi);
                    let tag = name.to_lowercase().replace([' ', '-'], "_");
                    write(&format!("{dir}/sfx_{model}_{tag}.wav"), &x);
                    let peak = x.iter().fold(0.0f32, |a, b| a.max(b.abs()));
                    println!("{model} {name:<12} {l:6.1} LUFS  peak {peak:.2}  length {len:.2} s");
                }
            }
        }
        "sid" => {
            let dir = &args[2];
            std::fs::create_dir_all(dir).unwrap();
            for (mi, model) in chip::MODEL_NAMES.iter().enumerate() {
                for (name, x) in sid_patches(mi) {
                    write(&format!("{dir}/sid_{model}_{name}.wav"), &x);
                    let peak = x.iter().fold(0.0f32, |a, b| a.max(b.abs()));
                    println!("{model} {name:<13} {:6.1} LUFS  peak {peak:.2}", lufs(&x));
                }
            }
        }
        "demo" => {
            let path = args.get(2).map(String::as_str).unwrap_or("sid_demo.wav");
            let mut out = Vec::new();
            // Cue list next to the WAV: "<start secs>\t<label>" per segment, for captions.
            let mut cues = String::new();
            let mut cue = |out: &Vec<f32>, label: String| cues.push_str(&format!("{:.3}\t{label}\n", out.len() as f32 / SR));
            for mi in 0..2 {
                for name in chip::SFX_NAMES {
                    cue(&out, format!("chip_sfx  {name}  ({})", chip::MODEL_NAMES[mi]));
                    let mut m = sfx(name, mi);
                    let len = m.length_secs().unwrap();
                    for _ in 0..2 {
                        m.trigger();
                        let mut buf = vec![0.0; (len.min(2.5) * SR) as usize];
                        m.render_mono(&mut buf);
                        out.extend_from_slice(&buf);
                        gap(&mut out, 0.1);
                    }
                    gap(&mut out, 0.3);
                }
                gap(&mut out, 0.7);
            }
            for mi in 0..2 {
                for (name, x) in sid_patches(mi) {
                    cue(&out, format!("sid  {}  ({})", name.replace('_', " "), chip::MODEL_NAMES[mi]));
                    out.extend_from_slice(&x);
                    gap(&mut out, 0.4);
                }
            }
            write(path, &out);
            std::fs::write(format!("{path}.cues.tsv"), cues).unwrap();
            println!("{path}: {:.1} s", out.len() as f32 / SR);
        }
        "bench" => {
            let secs = 20.0;
            for (label, name, preset) in [("sid (3 voices, filter)", "sid", "Pulse pad"), ("sid default", "sid", "Default"), ("chip_sfx Boom", "chip_sfx", "Boom")] {
                let mut m = generators::create(name, SR).unwrap();
                let i = m.desc().preset_index(preset).unwrap();
                m.load_preset(i);
                let mut buf = vec![0.0; 512];
                let start = std::time::Instant::now();
                let blocks = (secs * SR) as usize / 512;
                for b in 0..blocks {
                    if name == "chip_sfx" && b % 200 == 0 {
                        m.trigger();
                    }
                    m.render_mono(&mut buf);
                }
                let e = start.elapsed().as_secs_f32();
                println!("{label:<24} {:.0}x real time = {:.2} % of one core", secs / e, 100.0 * e / secs);
            }
        }
        _ => panic!("sfx <dir> | sid <dir> | demo <out.wav> | bench"),
    }
}
