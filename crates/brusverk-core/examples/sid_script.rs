//! Play a SID register-write script through Brusverk's chip core ([`brusverk_core::sid`]) and
//! write a mono 16-bit WAV:
//!   cargo run -p brusverk-core --release --example sid_script -- <script.txt> <out.wav> [env.csv]
//! Script lines: `model 6581|8580`, `<cycle> <reg> <value>` (decimal or 0x hex; cycles of the
//! PAL clock), `end <cycle>`, `#` comments. The same script can be fed to any other SID
//! implementation to compare the two. With `env.csv`, the three envelope counters are written
//! once per 64 cycles.
use brusverk_core::sid::{ChipModel, Sid};
use std::io::Write;

const SR: f32 = 48000.0;

fn num(s: &str) -> i64 {
    if let Some(h) = s.strip_prefix("0x") {
        i64::from_str_radix(h, 16).unwrap()
    } else {
        s.parse().unwrap()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() >= 3, "sid_script <script.txt> <out.wav> [env.csv]");
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let (mut model, mut end, mut writes) = (ChipModel::Mos6581, 0i64, Vec::new());
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.as_slice() {
            [] => {}
            [c, ..] if c.starts_with('#') => {}
            ["model", m] => model = if *m == "8580" { ChipModel::Mos8580 } else { ChipModel::Mos6581 },
            ["end", c] => end = num(c),
            [c, r, v] => writes.push((num(c), num(r) as u8, num(v) as u8)),
            _ => panic!("bad line: {line}"),
        }
    }
    let mut sid = Sid::new(model, SR);
    let cps = sid.cycles_per_sample();
    let total = (end as f64 / cps) as usize;
    let mut out = vec![0.0f32; total];
    let mut env = args.get(3).map(|p| std::io::BufWriter::new(std::fs::File::create(p).unwrap()));
    let mut w = 0;
    let mut pos = 0usize;
    while pos < total {
        let now = (pos as f64 * cps) as i64;
        while w < writes.len() && writes[w].0 <= now {
            sid.write(writes[w].1, writes[w].2);
            w += 1;
        }
        // Up to the next write (or 64 cycles when logging envelopes).
        let mut next = writes.get(w).map(|x| (x.0 as f64 / cps).ceil() as usize).unwrap_or(total).min(total);
        if env.is_some() {
            next = next.min(pos + ((64.0 / cps).ceil() as usize).max(1));
        }
        let next = next.max(pos + 1);
        sid.render(&mut out[pos..next]);
        pos = next;
        if let Some(e) = env.as_mut() {
            writeln!(e, "{},{},{},{}", (pos as f64 * cps) as i64, sid.envelope(0), sid.envelope(1), sid.envelope(2)).unwrap();
        }
    }
    let spec = hound::WavSpec { channels: 1, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut wav = hound::WavWriter::create(&args[2], spec).unwrap();
    for s in out {
        wav.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    wav.finalize().unwrap();
}
