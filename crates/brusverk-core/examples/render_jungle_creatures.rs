//! Render every jungle creature call (`crocodile`, `jaguar`, `parrot`, `toucan`, `piranha`) to
//! WAV files for listening and comparison with the references.
//!
//!   cargo run -p brusverk-core --release --example render_jungle_creatures -- OUT_DIR
//!
//! Writes one 16-bit 48 kHz stereo file per call (two triggers each, the second a little
//! different), and `piranha_frenzy.wav` with the frenzy rising from calm to boiling.
use brusverk_core::generators;

const SR: f32 = 48000.0;

fn write(path: &str, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec).expect("create wav");
    for (a, b) in l.iter().zip(r) {
        w.write_sample((a.clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
        w.write_sample((b.clamp(-1.0, 1.0) * 32767.0) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
}

/// Render `secs`, calling `at(t)` before each 256-sample block.
fn run(
    m: &mut dyn brusverk_core::Model,
    secs: f32,
    mut at: impl FnMut(&mut dyn brusverk_core::Model, f32),
) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut pos = 0;
    while pos < n {
        at(m, pos as f32 / SR);
        let e = (pos + 256).min(n);
        m.render_stereo(&mut l[pos..e], &mut r[pos..e]);
        pos = e;
    }
    (l, r)
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["crocodile", "jaguar", "parrot", "toucan"] {
        let presets = generators::create(name, SR).unwrap().desc().presets.clone();
        for (i, p) in presets.iter().enumerate().skip(1) {
            let mut m = generators::create(name, SR).unwrap();
            m.load_preset(i);
            let len = m.length_secs().unwrap().min(7.0);
            let mut fired = 0;
            let (l, r) = run(m.as_mut(), 0.2 + 2.0 * len, |m, t| {
                let due = [0.2, 0.2 + len];
                if fired < 2 && t >= due[fired] {
                    m.trigger();
                    fired += 1;
                }
            });
            let file = format!(
                "{dir}/{name}_{}.wav",
                p.name.to_lowercase().replace([' ', '(', ')'], "_")
            );
            println!("{file}");
            write(&file, &l, &r);
        }
    }
    let mut m = generators::create("piranha", SR).unwrap();
    let f = m.desc().input_index("frenzy").unwrap();
    let (l, r) = run(m.as_mut(), 12.0, |m, t| m.set_input(f, (t / 8.0).min(1.0)));
    write(&format!("{dir}/piranha_frenzy.wav"), &l, &r);
    println!("{dir}/piranha_frenzy.wav");
}
