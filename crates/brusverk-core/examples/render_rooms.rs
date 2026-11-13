//! Rooms and occlusion, rendered for listening and measuring.
//!
//!   cargo run -p brusverk-core --release --example render_rooms -- <out_dir> [ir|ab|walk|bench|all]
//!
//! Sources are placed twice the room's critical distance away (2 to 15 m), as measured impulse
//! responses usually are.
//!
//! * `ir`: the impulse response of every room preset (direct sound plus the room) as
//!   `ir_<preset>.wav`, and a table of each preset's Eyring/Sabine RT60 per octave band, critical
//!   distance and mean free path. Measure the files with `tools/room_measure.py`.
//! * `ab`: a few sounds dry, in every room preset and behind every wall type
//!   (`rooms_<sound>_<room>.wav`, `rooms_wall_<sound>_<wall>.wav`).
//! * `walk`: footsteps and a voice-like source while walking from an open field into a stone hall,
//!   then a wooden door closing between them (`rooms_walk.wav`).
//! * `bench`: CPU cost per source.
use brusverk_core::acoustics::{room::early_reflections, wet_ratio, Acoustics, RoomPreset, RoomSettings, SourceParams, Wall};
use brusverk_core::generators;

const SR: f32 = 48000.0;

fn write(path: &str, l: &[f32], r: &[f32]) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR as u32, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for (a, b) in l.iter().zip(r) {
        w.write_sample((a.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((b.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn slug(s: &str) -> String {
    s.to_ascii_lowercase().replace(' ', "_")
}

fn ir(dir: &str) {
    println!("{:14} {:>7} {:>6} {:>5} {:>5} {:>5} | RT60 Eyring 125..4k (Sabine mid) | ER", "preset", "V m3", "mfp", "rc", "dist", "wet");
    for p in RoomPreset::ALL {
        let s = p.settings();
        let a = s.acoustics();
        // Measured impulse responses are taken a few critical distances away; so are these.
        let dist = (2.0 * a.critical_distance).clamp(2.0, 15.0);
        let secs = (a.rt60.iter().fold(0.0f32, |x, &y| x.max(y)) * 1.3 + 0.3).min(12.0);
        let n = (secs * SR) as usize;
        let mut fx = Acoustics::new(SR);
        fx.snap(Some(&s));
        fx.set_params(&SourceParams { room_send: 1.0, distance: dist, ..SourceParams::default() });
        fx.snap(Some(&s));
        let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
        l[0] = 0.5;
        r[0] = 0.5;
        for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
            fx.process(a, b);
        }
        write(&format!("{dir}/ir_{}.wav", slug(p.name())), &l, &r);
        let (er, ne) = early_reflections(&s, dist);
        let rts: Vec<String> = a.rt60.iter().map(|t| format!("{t:5.2}")).collect();
        println!(
            "{:14} {:7.0} {:6.1} {:5.2} {:5.1} {:5.2} | {} ({:5.2}) | {} first {:.1} ms",
            p.name(),
            a.volume,
            a.mean_free_path,
            a.critical_distance,
            dist,
            wet_ratio(&a, dist),
            rts.join(" "),
            0.5 * (a.sabine(2) + a.sabine(3)),
            ne,
            er.first().map(|t| t.delay * 1000.0).unwrap_or(0.0)
        );
    }
}

/// A generator rendered for `secs`, triggered every `every` seconds when it is an event.
fn source(name: &str, preset: &str, inputs: &[(&str, f32)], secs: f32, every: f32) -> (Vec<f32>, Vec<f32>) {
    let mut m = generators::create(name, SR).unwrap();
    if let Some(i) = m.desc().preset_index(preset) {
        m.load_preset(i);
    }
    for (k, v) in inputs {
        m.set_input_by_name(k, *v);
    }
    m.snap();
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    let step = (every * SR) as usize;
    let mut next = 0;
    let mut i = 0;
    let text = b"Welcome, traveller. The hall is cold tonight, come in by the fire.   ";
    let mut letter = 0;
    while i < n {
        let end = (i + 256).min(n);
        if step > 0 && i >= next {
            if name == "babble" {
                m.set_input_by_name("letter", (text[letter % text.len()] % 128) as f32 / 128.0);
                letter += 1;
            }
            m.trigger();
            next += step;
        }
        m.render_stereo(&mut l[i..end], &mut r[i..end]);
        i = end;
    }
    (l, r)
}

fn through(l: &[f32], r: &[f32], room: Option<&RoomSettings>, p: &SourceParams) -> (Vec<f32>, Vec<f32>) {
    let mut fx = Acoustics::new(SR);
    fx.set_params(p);
    if let Some(s) = room {
        fx.snap(Some(s));
    } else {
        fx.snap(None);
    }
    let (mut a, mut b) = (l.to_vec(), r.to_vec());
    for (x, y) in a.chunks_mut(512).zip(b.chunks_mut(512)) {
        fx.process(x, y);
    }
    (a, b)
}

struct Src {
    label: &'static str,
    name: &'static str,
    preset: &'static str,
    inputs: &'static [(&'static str, f32)],
    every: f32,
}

const SOURCES: &[Src] = &[
    Src { label: "footsteps", name: "footstep", preset: "Default", inputs: &[("surface", 0.4), ("speed", 0.35)], every: 0.55 },
    Src { label: "strike", name: "strike", preset: "Wood", inputs: &[("power", 0.8)], every: 1.5 },
    Src { label: "voice", name: "babble", preset: "Default", inputs: &[("power", 0.8)], every: 0.085 },
    Src { label: "music", name: "jungle_music", preset: "Default", inputs: &[], every: 0.0 },
];

fn ab(dir: &str) {
    for s in SOURCES {
        let (l, r) = source(s.name, s.preset, s.inputs, 6.0, s.every);
        write(&format!("{dir}/rooms_{}_dry.wav", s.label), &l, &r);
        for p in RoomPreset::ALL {
            let room = p.settings();
            let dist = (2.0 * room.acoustics().critical_distance).clamp(2.0, 15.0);
            let (a, b) = through(&l, &r, Some(&room), &SourceParams { room_send: 1.0, distance: dist, ..SourceParams::default() });
            write(&format!("{dir}/rooms_{}_{}.wav", s.label, slug(p.name())), &a, &b);
        }
        for w in Wall::ALL {
            let (a, b) = through(&l, &r, None, &SourceParams { occlusion: 1.0, wall: w, ..SourceParams::default() });
            write(&format!("{dir}/rooms_wall_{}_{}.wav", s.label, w.name()), &a, &b);
        }
        let (a, b) = through(&l, &r, None, &SourceParams { obstruction: 1.0, ..SourceParams::default() });
        write(&format!("{dir}/rooms_wall_{}_obstructed_pillar.wav", s.label), &a, &b);
        let (a, b) = through(&l, &r, None, &SourceParams { occlusion: 1.0, wall: Wall::WoodDoor, portal: 0.3, ..SourceParams::default() });
        write(&format!("{dir}/rooms_wall_{}_door_ajar.wav", s.label), &a, &b);
        println!("{}: dry, {} rooms, {} walls", s.label, RoomPreset::ALL.len(), Wall::ALL.len());
    }
}

/// Outside -> into a stone hall -> the listener steps behind a wooden door (closing it).
fn walk(dir: &str) {
    let secs = 18.0;
    let n = (secs * SR) as usize;
    let (fl, fr) = source("footstep", "Default", &[("surface", 0.4), ("speed", 0.35)], secs, 0.55);
    let (bl, br) = source("babble", "Default", &[("power", 0.8)], secs, 0.085);
    let mut l: Vec<f32> = fl.iter().zip(&bl).map(|(a, b)| a + 0.7 * b).collect();
    let mut r: Vec<f32> = fr.iter().zip(&br).map(|(a, b)| a + 0.7 * b).collect();
    let mut fx = Acoustics::new(SR);
    let field = RoomPreset::OpenField.settings();
    let hall = RoomPreset::StoneHall.settings();
    fx.snap(Some(&field));
    fx.set_transition(1.0);
    let mut p = SourceParams { room_send: 1.0, distance: 2.0, wall: Wall::WoodDoor, ..SourceParams::default() };
    let mut i = 0;
    while i < n {
        let t = i as f32 / SR;
        // 0-5 s outside, 5 s step into the hall, 11-13 s the door closes between us.
        if t >= 5.0 {
            fx.set_room(&hall);
        }
        let close = ((t - 11.0) / 2.0).clamp(0.0, 1.0);
        p.occlusion = close;
        p.portal = 0.0;
        fx.set_params(&p);
        let end = (i + 256).min(n);
        fx.process(&mut l[i..end], &mut r[i..end]);
        i = end;
    }
    write(&format!("{dir}/rooms_walk.wav"), &l, &r);
    println!("walk: 0-5 s open field, 5 s into a stone hall, 11-13 s a wooden door closes");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_else(|| "target/rooms".into());
    let what = args.next().unwrap_or_else(|| "all".into());
    std::fs::create_dir_all(&dir).unwrap();
    if what == "ir" || what == "all" {
        ir(&dir);
    }
    if what == "ab" || what == "all" {
        ab(&dir);
    }
    if what == "walk" || what == "all" {
        walk(&dir);
    }
    if what == "bench" || what == "all" {
        bench();
    }
}

/// CPU cost per source: share of one core to process 48 kHz stereo in real time.
#[allow(clippy::type_complexity)]
fn bench() {
    let secs = 20.0;
    let n = (secs * SR) as usize;
    let mut x = 0x1234_5678u32;
    let noise: Vec<f32> = (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x as f32 / u32::MAX as f32 - 0.5) * 0.2
        })
        .collect();
    let run = |label: &str, setup: &dyn Fn(&mut Acoustics), every: Option<&dyn Fn(&mut Acoustics, usize)>| {
        let mut fx = Acoustics::new(SR);
        setup(&mut fx);
        let (mut l, mut r) = (noise.clone(), noise.clone());
        let t = std::time::Instant::now();
        for (k, (a, b)) in l.chunks_mut(512).zip(r.chunks_mut(512)).enumerate() {
            if let Some(f) = every {
                f(&mut fx, k);
            }
            fx.process(a, b);
        }
        let el = t.elapsed().as_secs_f64();
        println!("{label:44} {:6.3} % of a core ({:.0}x real time)", 100.0 * el / secs as f64, secs as f64 / el);
    };
    run("off (dry, bypassed)", &|_| {}, None);
    run("occlusion: behind a brick wall", &|f| f.set_params(&SourceParams { occlusion: 1.0, wall: Wall::Brick, ..SourceParams::default() }), None);
    run("room: stone hall", &|f| {
        f.snap(Some(&RoomPreset::StoneHall.settings()));
        f.set_params(&SourceParams { room_send: 1.0, ..SourceParams::default() });
    }, None);
    run("room + occlusion + obstruction", &|f| {
        f.snap(Some(&RoomPreset::Cathedral.settings()));
        f.set_params(&SourceParams { room_send: 1.0, occlusion: 0.7, obstruction: 0.5, wall: Wall::Concrete, ..SourceParams::default() });
    }, None);
    let rooms = [RoomPreset::StoneHall.settings(), RoomPreset::Cathedral.settings()];
    run("room changing size every 0.5 s (cross-fades)", &|f| {
        f.snap(Some(&rooms[0]));
        f.set_params(&SourceParams { room_send: 1.0, ..SourceParams::default() });
    }, Some(&|f: &mut Acoustics, k: usize| {
        if k.is_multiple_of(47) {
            f.set_room(&rooms[(k / 47) % 2]);
        }
    }));
}
