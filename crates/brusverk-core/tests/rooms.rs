//! Rooms, reverb and occlusion (`brusverk_core::acoustics`).
//!
//! The reverberation times are checked against the rooms' Eyring estimates (which the presets
//! were fitted to from measured impulse responses, see docs/rooms.md), the occlusion filter
//! against the walls' transmission loss tables, and the real-time rules (no allocation, no
//! clicks, bit-identical when off) directly.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use brusverk_core::acoustics::occlusion::{design, design_response, OBSTRUCTION_DB};
use brusverk_core::acoustics::room::early_reflections;
use brusverk_core::acoustics::reverb::MAX_WET_RATIO;
use brusverk_core::acoustics::{wet_energies, wet_ratio, Acoustics, Material, OcclusionParams, Occluder, Placed, Room, RoomPreset, RoomSettings, SourceParams, Wall, BANDS};
use brusverk_core::{generators, Model};

const SR: f32 = 48000.0;

// ---- allocation counter --------------------------------------------------------------------

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    // Per thread: the other tests run in parallel and allocate freely.
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if COUNTING.with(Cell::get) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

// ---- helpers ---------------------------------------------------------------------------------

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Second-order band-pass (RBJ, constant peak gain) at `hz`, one octave wide.
fn bandpass(x: &[f32], hz: f32) -> Vec<f32> {
    let w = std::f64::consts::TAU * hz as f64 / SR as f64;
    let q = 1.414f64;
    let alpha = w.sin() / (2.0 * q);
    let (b0, b2, a0, a1, a2) = (alpha, -alpha, 1.0 + alpha, -2.0 * w.cos(), 1.0 - alpha);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f64, 0.0, 0.0, 0.0);
    x.iter()
        .map(|&s| {
            let s = s as f64;
            let y = (b0 * s + b2 * x2 - a1 * y1 - a2 * y2) / a0;
            x2 = x1;
            x1 = s;
            y2 = y1;
            y1 = y;
            y as f32
        })
        .collect()
}

fn energy(x: &[f32]) -> f64 {
    x.iter().map(|&s| (s as f64) * (s as f64)).sum()
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-30).log10()
}

/// The room for a mono input, left channel. (Not the mono sum: the two channels decorrelate as
/// the tail goes on, so a sum would lose up to 3 dB over time.)
fn left(room: &mut Room, input: &[f32]) -> Vec<f32> {
    let mut l = vec![0.0f32; input.len()];
    let mut r = vec![0.0f32; input.len()];
    room.process(input, input, &mut l, &mut r);
    l
}

/// The room's sound alone (no direct), left channel, for an impulse.
fn wet_ir(settings: &RoomSettings, distance: f32, secs: f32) -> Vec<f32> {
    let mut room = Room::new(SR);
    room.snap_to(settings);
    room.set_distance(distance);
    room.snap_to(settings);
    let n = (secs * SR) as usize;
    let mut input = vec![0.0f32; n];
    input[0] = 1.0;
    left(&mut room, &input)
}

/// T20 of a decay (Schroeder backward integration, -5 to -25 dB, extrapolated to 60 dB).
fn t20(x: &[f32]) -> f32 {
    let e: Vec<f64> = x.iter().map(|&s| (s as f64) * (s as f64)).collect();
    let mut sch = vec![0.0f64; e.len()];
    let mut acc = 0.0;
    for i in (0..e.len()).rev() {
        acc += e[i];
        sch[i] = acc;
    }
    let peak = sch[0];
    let (mut t5, mut t25) = (None, None);
    for (i, &s) in sch.iter().enumerate() {
        let d = db(s / peak);
        if t5.is_none() && d <= -5.0 {
            t5 = Some(i);
        }
        if t25.is_none() && d <= -25.0 {
            t25 = Some(i);
            break;
        }
    }
    let (a, b) = (t5.unwrap(), t25.unwrap());
    3.0 * (b - a) as f32 / SR
}

// ---- rooms -------------------------------------------------------------------------------

#[test]
fn preset_names_round_trip() {
    for p in RoomPreset::ALL {
        assert_eq!(RoomPreset::from_name(p.name()), Some(p));
        assert_eq!(RoomPreset::from_name(&p.name().to_ascii_uppercase().replace(' ', "_")), Some(p));
    }
    assert_eq!(RoomPreset::from_name("tiled"), Some(RoomPreset::Bathroom));
    assert_eq!(RoomPreset::from_name("church"), Some(RoomPreset::Cathedral));
    for m in Material::ALL {
        assert_eq!(Material::from_name(m.name()), Some(m));
    }
    assert_eq!(Material::from_name("cave"), Some(Material::Rock));
    for w in Wall::ALL {
        assert_eq!(Wall::from_name(w.name()), Some(w));
    }
    assert_eq!(Wall::from_name("Wood door"), Some(Wall::WoodDoor));
    assert_eq!(Wall::from_name("window"), Some(Wall::Glass));
    assert_eq!(Wall::from_name("nonsense"), None);
}

/// The presets land on reverberation times measured in real spaces of their kind (mid-band
/// T20 of the CC0 impulse responses listed in docs/rooms.md).
#[test]
fn preset_reverberation_times_match_measured_rooms() {
    let expect = [
        (RoomPreset::SmallRoom, 0.35, 0.6),   // living rooms 0.36-0.47 s
        (RoomPreset::WoodenCabin, 0.45, 0.75),
        (RoomPreset::StoneHall, 1.8, 2.7),    // stairwell 2.1 s, parking garage 2.5 s
        (RoomPreset::Cathedral, 3.4, 5.6),    // churches and cathedrals 3.4-5.6 s
        (RoomPreset::Cave, 4.0, 6.0),         // caves 5.0-5.5 s
        (RoomPreset::Forest, 1.2, 2.0),       // forest at 40 m: 1.9 s
        (RoomPreset::OpenField, 0.0, 0.4),
        (RoomPreset::Corridor, 0.8, 1.3),
        (RoomPreset::Bathroom, 0.5, 0.7),     // bathrooms 0.53-0.61 s
        (RoomPreset::MetalTank, 2.5, 5.0),
    ];
    for (p, lo, hi) in expect {
        let a = p.settings().acoustics();
        let t = a.rt60_mid();
        assert!(t >= lo && t <= hi, "{}: RT60 {t:.2} s outside {lo}..{hi}", p.name());
        // Eyring is never longer than Sabine (they agree for live rooms).
        for b in 0..6 {
            assert!(a.rt60[b] <= a.sabine(b) * 1.0001, "{} band {b}: Eyring {} > Sabine {}", p.name(), a.rt60[b], a.sabine(b));
        }
        if t > 1.0 {
            assert!(a.rt60[5] < a.rt60[2], "{}: highs should die first (air absorption)", p.name());
        }
    }
}

/// The rendered tail decays at the room's RT60 (T20 in the 1 kHz and 125 Hz octaves).
#[test]
fn rendered_decay_matches_rt60() {
    for p in RoomPreset::ALL {
        let s = p.settings();
        let a = s.acoustics();
        if a.rt60_mid() < 0.3 {
            continue;
        }
        let ir = wet_ir(&s, 4.0, (a.rt60.iter().cloned().fold(0.0, f32::max) * 1.1).max(1.0));
        for (hz, band) in [(1000.0, 3usize), (125.0, 0)] {
            let want = if band == 3 { a.rt60_mid() } else { 0.5 * (a.rt60[0] + a.rt60[1]) };
            let got = t20(&bandpass(&ir, hz));
            let err = got / want;
            assert!((0.75..1.25).contains(&err), "{} at {hz} Hz: T20 {got:.2} s, Eyring {want:.2} s", p.name());
        }
    }
}

/// Changing only the absorption (same size) morphs the decay in place.
#[test]
fn material_changes_decay() {
    let mut hard = RoomPreset::StoneHall.settings();
    hard.furnishing = 0.0;
    let mut soft = hard;
    soft.material = Material::Cloth;
    let th = t20(&bandpass(&wet_ir(&hard, 4.0, 6.0), 1000.0));
    let ts = t20(&bandpass(&wet_ir(&soft, 4.0, 6.0), 1000.0));
    assert!(th > 3.0 * ts, "stone {th:.2} s vs curtains {ts:.2} s");
}

/// The reverberant level follows diffuse field theory: (distance / critical distance)^2 in
/// energy relative to the direct sound, for a steady sound in the 1 kHz band.
#[test]
fn reverberant_level_is_physical() {
    for (p, dist) in [(RoomPreset::StoneHall, 2.0), (RoomPreset::StoneHall, 4.0), (RoomPreset::Cathedral, 8.0), (RoomPreset::Cave, 3.0), (RoomPreset::Forest, 10.0)] {
        let s = p.settings();
        let a = s.acoustics();
        let mut room = Room::new(SR);
        room.snap_to(&s);
        room.set_distance(dist);
        room.snap_to(&s);
        let n = (a.rt60_mid() * 2.0 + 4.0) as usize * SR as usize;
        let mut rng = Rng(7);
        let x: Vec<f32> = (0..n).map(|_| rng.next() * 0.1).collect();
        let y = left(&mut room, &x);
        let start = (a.rt60_mid() * 1.5 * SR) as usize;
        let ratio_db = db(energy(&bandpass(&y[start..], 1000.0)) / energy(&bandpass(&x[start..], 1000.0)));
        let (er, ne) = early_reflections(&s, dist);
        let er_e: f32 = er[..ne].iter().map(|t| t.gain * t.gain).sum();
        let r = wet_ratio(&a, dist);
        let (tail, k) = wet_energies(r, er_e);
        // Diffuse theory, until the cap: the room never gets louder than MAX_WET_RATIO.
        assert!(tail + er_e * k <= MAX_WET_RATIO * MAX_WET_RATIO * 1.001);
        let want = db((tail + er_e * k) as f64);
        assert!((ratio_db - want).abs() < 3.0, "{} at {dist} m: reverb {ratio_db:.1} dB, theory {want:.1} dB", p.name());
    }
}

#[test]
fn reverb_is_further_away_relative_to_direct() {
    let a = RoomPreset::Cathedral.settings().acoustics();
    assert!(wet_ratio(&a, 20.0) > 3.0 * wet_ratio(&a, 5.0));
    let field = RoomPreset::OpenField.settings().acoustics();
    assert!(wet_ratio(&field, 10.0) < 0.2, "an open field has almost no reverberant field");
}

#[test]
fn open_field_has_only_the_ground() {
    let (taps, n) = early_reflections(&RoomPreset::OpenField.settings(), 5.0);
    assert_eq!(n, 1, "one ground reflection");
    assert!(taps[0].gain > 0.3 && taps[0].gain < 1.0);
    let (_, n_hall) = early_reflections(&RoomPreset::StoneHall.settings(), 5.0);
    assert!(n_hall > 12);
}

/// Moving between rooms never clicks: a steady sine through the room while it jumps between
/// presets every 0.3 s (geometry changes, cross-fades, pending transitions).
#[test]
fn room_changes_are_click_free() {
    let mut room = Room::new(SR);
    room.snap_to(&RoomPreset::SmallRoom.settings());
    room.set_transition(0.25);
    let n = (8.0 * SR) as usize;
    let x: Vec<f32> = (0..n).map(|i| 0.3 * (i as f32 * 440.0 * std::f32::consts::TAU / SR).sin()).collect();
    let mut y = vec![0.0f32; n];
    let order = [RoomPreset::Cathedral, RoomPreset::Bathroom, RoomPreset::Cave, RoomPreset::Forest, RoomPreset::MetalTank, RoomPreset::SmallRoom, RoomPreset::StoneHall];
    let step = (0.3 * SR) as usize;
    let mut k = 0;
    for (i, (xi, yi)) in x.chunks(step).zip(y.chunks_mut(step)).enumerate() {
        if i > 0 {
            room.set_room(&order[k % order.len()].settings());
            room.set_distance(1.0 + (k % 5) as f32 * 3.0);
            k += 1;
        }
        let mut l = vec![0.0f32; xi.len()];
        let mut r = vec![0.0f32; xi.len()];
        room.process(xi, xi, &mut l, &mut r);
        yi.copy_from_slice(&l);
    }
    assert!(y.iter().all(|s| s.is_finite()));
    // A 440 Hz sine at amplitude A moves at most A * 2 pi 440 / sr per sample; a reverb of it is
    // a sum of such sines. A click is a step far above that.
    let peak = y.iter().fold(0.0f32, |a, &b| a.max(b.abs()));
    let max_step = y.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let sine_step = peak * std::f32::consts::TAU * 440.0 / SR;
    assert!(max_step < 2.0 * sine_step, "step {max_step:.4} vs sine slope {sine_step:.4} (peak {peak:.3})");
}

#[test]
fn room_stays_stable_and_goes_idle() {
    for p in RoomPreset::ALL {
        let mut room = Room::new(SR);
        room.snap_to(&p.settings());
        let mut rng = Rng(3);
        let n = SR as usize;
        let x: Vec<f32> = (0..n).map(|_| rng.next()).collect();
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        room.process(&x, &x, &mut l, &mut r);
        assert!(l.iter().chain(&r).all(|s| s.is_finite() && s.abs() < 20.0), "{}", p.name());
        assert!(!room.is_silent());
        // Silence until the tail has died.
        let quiet = vec![0.0f32; 4800];
        let mut t = 0.0;
        while !room.is_silent() {
            l.truncate(4800);
            r.truncate(4800);
            l.iter_mut().chain(r.iter_mut()).for_each(|s| *s = 0.0);
            room.process(&quiet, &quiet, &mut l, &mut r);
            t += 0.1;
            assert!(t < 30.0, "{} never went idle", p.name());
        }
        let rt = p.settings().acoustics().rt60.iter().cloned().fold(0.0, f32::max);
        assert!(t <= rt * 1.3 + 0.6, "{} idle after {t:.1} s (RT60 max {rt:.1})", p.name());
    }
}

#[test]
fn bad_input_is_harmless() {
    let mut fx = Acoustics::new(SR);
    fx.set_params(&SourceParams { room_send: f32::NAN, occlusion: f32::INFINITY, distance: -4.0, thickness: f32::NAN, ..SourceParams::default() });
    fx.set_room(&RoomSettings { size: [f32::NAN, 0.0, 1e9], furnishing: -3.0, openness: 7.0, material: Material::Metal });
    let mut l = vec![f32::NAN, f32::INFINITY, 1.0, -1.0];
    let mut r = vec![0.5; 4];
    fx.process(&mut l, &mut r);
    let mut l = vec![0.1f32; 4800];
    let mut r = vec![0.1f32; 4800];
    fx.process(&mut l, &mut r);
    assert!(l.iter().chain(&r).all(|s| s.is_finite()));
}

// ---- occlusion -----------------------------------------------------------------------------

/// The shelf filter matches every wall's transmission loss at the octave centres: within 3 dB
/// for walls that follow the mass law, within 6 dB where the table is steeper than 6 dB per
/// octave (drywall's mass-spring-mass rise, glass's coincidence dip), and on average within
/// 2 dB (3 dB for those two).
#[test]
fn occlusion_filter_fits_wall_tables() {
    for w in Wall::ALL {
        for thickness in [0.0, w.reference_thickness() * 2.0] {
            let p = OcclusionParams { occlusion: 1.0, wall: w, thickness, ..OcclusionParams::default() };
            let loss: [f32; 6] = BANDS.map(|f| p.loss_db(f));
            let d = design(&loss);
            let tl = w.loss(thickness);
            let steep = matches!(w, Wall::Drywall | Wall::Glass);
            let mut sum = 0.0;
            for (b, &hz) in BANDS.iter().enumerate() {
                let got = -20.0 * design_response(&d, hz).log10();
                let err = (got - tl[b]).abs();
                sum += err;
                assert!(err < if steep { 6.0 } else { 3.0 }, "{} {thickness} m at {hz} Hz: filter {got:.1} dB, wall {:.1} dB", w.name(), tl[b]);
            }
            assert!(sum / 6.0 < if steep { 3.0 } else { 2.0 }, "{}: mean error {:.1} dB", w.name(), sum / 6.0);
        }
    }
    let o = OcclusionParams { obstruction: 1.0, ..OcclusionParams::default() };
    let d = design(&BANDS.map(|f| o.loss_db(f)));
    for (b, &hz) in BANDS.iter().enumerate() {
        let got = -20.0 * design_response(&d, hz).log10();
        assert!((got - OBSTRUCTION_DB[b]).abs() < 2.0, "obstruction at {hz}: {got:.1}");
    }
}

/// Tone bursts through the real filter lose what the wall table says.
#[test]
fn occluder_attenuates_like_the_wall() {
    for (w, hz) in [(Wall::Brick, 250.0), (Wall::Brick, 2000.0), (Wall::WoodDoor, 1000.0), (Wall::Glass, 500.0), (Wall::Concrete, 125.0)] {
        let mut o = Occluder::new(SR);
        o.set(&OcclusionParams { occlusion: 1.0, wall: w, bass_leak: 0.0, ..OcclusionParams::default() });
        o.snap();
        let n = SR as usize;
        let x: Vec<f32> = (0..n).map(|i| 0.01 * (i as f32 * hz * std::f32::consts::TAU / SR).sin()).collect();
        let (mut l, mut r) = (x.clone(), x.clone());
        o.process(&mut l, &mut r);
        let got = -db(energy(&l[n / 2..]) / energy(&x[n / 2..]));
        let want = w.loss(0.0)[brusverk_core::acoustics::room::band_index(hz)];
        assert!((got as f32 - want).abs() < 3.0, "{} at {hz} Hz: {got:.1} dB, table {want:.1} dB", w.name());
    }
}

#[test]
fn thicker_walls_block_more_and_portals_let_sound_through() {
    let p = |thickness, portal| OcclusionParams { occlusion: 1.0, wall: Wall::Brick, thickness, portal, ..OcclusionParams::default() };
    assert!((p(0.22, 0.0).loss_db(500.0) - p(0.11, 0.0).loss_db(500.0) - 6.0).abs() < 0.1, "mass law: +6 dB per doubling");
    // Half the path open: about 3 dB, whatever the wall.
    assert!((p(0.0, 0.5).loss_db(500.0) - 3.0).abs() < 0.2);
    // A 1 % gap limits the wall to 20 dB.
    assert!((p(0.0, 0.01).loss_db(2000.0) - 20.0).abs() < 0.5);
    let o = OcclusionParams { obstruction: 1.0, ..OcclusionParams::default() };
    assert!(o.loss_db(125.0) < 4.0 && o.loss_db(4000.0) > 10.0, "obstruction dulls, it does not block");
    let hedge = |t| OcclusionParams { occlusion: 1.0, wall: Wall::Foliage, thickness: t, ..OcclusionParams::default() };
    assert!((hedge(4.0).loss_db(4000.0) - 4.0 * hedge(1.0).loss_db(4000.0)).abs() < 0.5, "a hedge's loss grows with its depth");
}

/// Occlusion changing every 10 ms, even from nothing to a concrete wall, never steps.
#[test]
fn occlusion_changes_are_click_free() {
    let mut fx = Acoustics::new(SR);
    let n = (3.0 * SR) as usize;
    let x: Vec<f32> = (0..n).map(|i| 0.5 * (i as f32 * 220.0 * std::f32::consts::TAU / SR).sin()).collect();
    let (mut l, mut r) = (x.clone(), x.clone());
    let step = 480;
    let mut rng = Rng(11);
    for (i, (a, b)) in l.chunks_mut(step).zip(r.chunks_mut(step)).enumerate() {
        let on = (i / 7) % 2 == 1;
        fx.set_params(&SourceParams {
            occlusion: if on { 1.0 } else { 0.0 },
            wall: Wall::Concrete,
            obstruction: (rng.next() * 0.5 + 0.5).clamp(0.0, 1.0) * if i % 3 == 0 { 1.0 } else { 0.0 },
            portal: if i % 5 == 0 { 0.5 } else { 0.0 },
            ..SourceParams::default()
        });
        fx.process(a, b);
    }
    let max_step = l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let sine_step = 0.5 * std::f32::consts::TAU * 220.0 / SR;
    assert!(max_step < 1.2 * sine_step, "step {max_step:.4} vs the sine's own {sine_step:.4}");
}

/// Loud music through a wall keeps more of its bass than quiet music.
#[test]
fn loud_bass_leaks_through_walls() {
    let measure = |amp: f32| {
        let mut o = Occluder::new(SR);
        o.set(&OcclusionParams { occlusion: 1.0, wall: Wall::Brick, bass_leak: 1.0, ..OcclusionParams::default() });
        o.snap();
        let n = SR as usize;
        let x: Vec<f32> = (0..n).map(|i| amp * (i as f32 * 80.0 * std::f32::consts::TAU / SR).sin()).collect();
        let (mut l, mut r) = (x.clone(), x.clone());
        o.process(&mut l, &mut r);
        db(energy(&l[n / 2..]) / energy(&x[n / 2..]))
    };
    let (quiet, loud) = (measure(0.003), measure(0.9));
    assert!(loud - quiet > 6.0 && loud - quiet < 11.0, "loud {loud:.1} dB vs quiet {quiet:.1} dB");
}

// ---- real-time rules -----------------------------------------------------------------------

/// Off means off: with no occlusion and no room the processor returns the input bit for bit.
#[test]
fn off_is_bit_identical() {
    let mut fx = Acoustics::new(SR);
    let mut rng = Rng(5);
    let x: Vec<f32> = (0..9000).map(|_| rng.next()).collect();
    let (mut l, mut r) = (x.clone(), x.clone());
    fx.process(&mut l, &mut r);
    assert!(l.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));
    // On, then off again: once the tail and the glide have settled it is bit-identical again.
    fx.set_params(&SourceParams { occlusion: 0.8, room_send: 1.0, ..SourceParams::default() });
    fx.set_room(&RoomPreset::Bathroom.settings());
    for _ in 0..10 {
        let (mut a, mut b) = (x.clone(), x.clone());
        fx.process(&mut a, &mut b);
    }
    fx.set_params(&SourceParams::default());
    let silent = vec![0.0f32; 4800];
    for _ in 0..40 {
        let (mut a, mut b) = (silent.clone(), silent.clone());
        fx.process(&mut a, &mut b);
    }
    assert!(fx.is_bypassed(), "settles back to a bypass");
    let (mut l, mut r) = (x.clone(), x.clone());
    fx.process(&mut l, &mut r);
    assert!(l.iter().zip(&x).all(|(a, b)| a.to_bits() == b.to_bits()));
}

/// Every native generator (every preset): its output through an [`Acoustics`] that is off is
/// sample-identical. (Some generators seed themselves from an instance counter, so two
/// instances differ; the same rendered audio is compared before and after the processor.
/// `examples/hash_all --placed` checks the whole library through `Placed`.)
#[test]
fn acoustics_off_passes_every_generator_bit_for_bit() {
    for name in generators::NAMES {
        let presets = generators::create(name, SR).unwrap().desc().presets.len();
        for p in 0..presets {
            let mut m = generators::create(name, SR).unwrap();
            m.load_preset(p);
            for i in 0..m.desc().inputs.len() {
                m.set_input(i, 0.7);
            }
            m.snap();
            m.trigger();
            let (mut l, mut r) = (vec![0.0f32; 4800], vec![0.0f32; 4800]);
            for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                m.render_stereo(a, b);
            }
            let (mut a, mut b) = (l.clone(), r.clone());
            let mut fx = Acoustics::new(SR);
            fx.set_params(&SourceParams::default());
            fx.set_room(&RoomPreset::Cathedral.settings());
            for (x, y) in a.chunks_mut(512).zip(b.chunks_mut(512)) {
                fx.process(x, y);
            }
            let same = |u: &[f32], v: &[f32]| u.iter().zip(v).all(|(s, t)| s.to_bits() == t.to_bits());
            assert!(same(&a, &l) && same(&b, &r), "{name} preset {p}");
        }
    }
}

/// Processing, room changes, occlusion changes and transitions never allocate.
#[test]
fn processing_never_allocates() {
    let mut fx = Acoustics::new(SR);
    let mut placed = Placed::new(generators::create("rain", SR).unwrap());
    placed.acoustics_mut().set_params(&SourceParams { room_send: 1.0, occlusion: 0.5, wall: Wall::Brick, ..SourceParams::default() });
    let mut rng = Rng(9);
    let x: Vec<f32> = (0..4096).map(|_| rng.next() * 0.2).collect();
    let (mut l, mut r) = (x.clone(), x.clone());
    let (mut pl, mut pr) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    let mut mono = vec![0.0f32; 512];
    let room_settings: Vec<RoomSettings> = RoomPreset::ALL.iter().map(|p| p.settings()).collect();
    ALLOCS.store(0, Ordering::SeqCst);
    COUNTING.with(|c| c.set(true));
    for k in 0..40 {
        fx.set_room(&room_settings[k % room_settings.len()]);
        fx.set_params(&SourceParams {
            occlusion: (k % 3) as f32 * 0.5,
            wall: Wall::from_index(k),
            portal: (k % 4) as f32 * 0.25,
            obstruction: (k % 2) as f32,
            room_send: 1.0,
            distance: 1.0 + k as f32,
            ..SourceParams::default()
        });
        fx.process(&mut l, &mut r);
        placed.acoustics_mut().set_room(&room_settings[(k + 3) % room_settings.len()]);
        placed.render_stereo(&mut pl, &mut pr);
        placed.render_mono(&mut mono);
    }
    COUNTING.with(|c| c.set(false));
    assert_eq!(ALLOCS.load(Ordering::SeqCst), 0, "allocations on the audio path");
}

/// An event in a room keeps sounding until the room's tail has died, then finishes.
#[test]
fn events_finish_after_the_tail() {
    let render = |send: f32| {
        let mut m = Placed::new(generators::create("ui_click", SR).unwrap());
        m.acoustics_mut().set_params(&SourceParams { room_send: send, distance: 3.0, ..SourceParams::default() });
        m.acoustics_mut().snap(Some(&RoomPreset::StoneHall.settings()));
        m.trigger();
        let (mut l, mut r) = (vec![0.0f32; 480], vec![0.0f32; 480]);
        let mut t = 0usize;
        while !m.is_finished() && t < 20 * SR as usize {
            m.render_stereo(&mut l, &mut r);
            t += 480;
        }
        t as f32 / SR
    };
    let (dry, wet) = (render(0.0), render(1.0));
    assert!(dry < 1.0, "dry click lasts {dry:.2} s");
    let rt = RoomPreset::StoneHall.settings().acoustics().rt60.iter().cloned().fold(0.0, f32::max);
    assert!(wet > 1.5 && wet < rt * 1.3 + 1.0, "click in a stone hall lasts {wet:.2} s (RT60 max {rt:.1})");
}

/// The Rust example in docs/rooms.md, as written there.
#[test]
fn docs_rust_example() {
    use brusverk_core::acoustics::{Acoustics, Placed, RoomPreset, SourceParams, Wall};
    use brusverk_core::{generators, Model};

    // Any model, heard in a room and through a wall.
    let mut steps = Placed::new(generators::create("footstep", 48000.0).unwrap());
    steps.acoustics_mut().snap(Some(&RoomPreset::StoneHall.settings()));
    steps.acoustics_mut().set_params(&SourceParams { room_send: 1.0, distance: 4.0, ..Default::default() });
    let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    steps.trigger();
    steps.render_stereo(&mut l, &mut r); // is_finished() waits for the room's tail

    // Or process any stereo signal.
    let mut fx = Acoustics::new(48000.0);
    fx.set_room(&RoomPreset::Cathedral.settings()); // cross-fades from the current room
    fx.set_params(&SourceParams { occlusion: 1.0, wall: Wall::Brick, thickness: 0.22, ..Default::default() });
    fx.process(&mut l, &mut r);
    assert!(l.iter().chain(&r).all(|s| s.is_finite()));
}

/// Occlusion only (no room memory), then a room installed later: it starts in the current room.
#[test]
fn room_installed_later_starts_in_place() {
    let mut fx = Acoustics::without_room(SR);
    assert!(!fx.has_room());
    fx.set_room(&RoomPreset::Cave.settings());
    fx.set_params(&SourceParams { room_send: 1.0, occlusion: 0.5, wall: Wall::Wood, ..SourceParams::default() });
    let (mut l, mut r) = (vec![0.0f32; 4800], vec![0.0f32; 4800]);
    l[0] = 1.0;
    r[0] = 1.0;
    fx.process(&mut l, &mut r);
    assert!(!fx.is_ringing(), "no room yet: room_send does nothing");
    fx.install_room(Box::new(Room::new(SR)));
    assert!(fx.has_room());
    assert_eq!(fx.room().unwrap().settings(), RoomPreset::Cave.settings());
    let (mut l, mut r) = (vec![0.0f32; 4800], vec![0.0f32; 4800]);
    l[0] = 1.0;
    r[0] = 1.0;
    fx.process(&mut l, &mut r);
    assert!(fx.is_ringing());
}
