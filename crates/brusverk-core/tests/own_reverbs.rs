//! `blocks::set_own_reverbs(false)`: the generators' own reverbs are left out (a dry sound, no delay
//! lines), and `Reverb::new_shared` still rings. Its own test binary: the switch is process-wide.
use brusverk_core::blocks::{own_reverbs, set_own_reverbs, Reverb};
use brusverk_core::generators::cozy::farm::CowMoo;
use brusverk_core::{Model, Native};

const SR: f32 = 44100.0;

/// A moo in the barn (`space/room` 0.5), then 1.5 s more: the mono output.
fn moo(m: &mut Native<CowMoo>) -> Vec<f32> {
    let room = m.desc().params.iter().position(|p| p.name == "space/room").expect("space/room");
    m.set_param(room, 0.5);
    m.trigger();
    let mut out = vec![0.0; (SR * 4.0) as usize];
    for c in out.chunks_mut(256) {
        m.render_mono(c);
    }
    out
}

#[test]
fn own_reverbs_left_out() {
    assert!(own_reverbs(), "on by default");
    let mut wet = Native::<CowMoo>::new(SR);
    set_own_reverbs(false);
    let mut dry = Native::<CowMoo>::new(SR);
    let shared = Reverb::new_shared(SR);
    let left_out = Reverb::new(SR);
    set_own_reverbs(true);
    assert!(shared.is_on() && !left_out.is_on() && Reverb::new(SR).is_on());

    let (w, d) = (moo(&mut wet), moo(&mut dry));
    assert!(w.iter().chain(&d).all(|x| x.is_finite()));
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    assert!(energy(&d) > 0.1 * energy(&w), "the dry moo still sounds");
    assert!(w.iter().zip(&d).any(|(a, b)| (a - b).abs() > 1e-4), "the reverb was left out");
    // after the moo has stopped, the room rings in the wet one and not in the dry one
    let end = |x: &[f32]| x.iter().rposition(|v| v.abs() > 1e-3).unwrap_or(0);
    assert!(end(&d) < end(&w), "the dry one ends first: {} vs {}", end(&d), end(&w));

    set_own_reverbs(false);
    let mut r = Reverb::new(SR);
    set_own_reverbs(true);
    assert_eq!(r.tick(1.0, 1.0, 0.5), 0.0);
    assert_eq!(r.tick_stereo(1.0, 1.0, 0.5), (0.0, 0.0));
}
