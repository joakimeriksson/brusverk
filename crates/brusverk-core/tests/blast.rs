//! `fuel_blast`: deep, ragged, and still rolling long after `explosion` has gone.
use brusverk_core::generators;

const SR: f32 = 48000.0;

fn blow(name: &str, preset: &str, power: f32, distance: f32) -> Vec<f32> {
    let mut m = generators::create(name, SR).unwrap();
    m.load_preset(m.desc().preset_index(preset).unwrap());
    assert!(m.set_input_by_name("power", power) && m.set_input_by_name("distance", distance));
    m.snap();
    m.trigger();
    let mut x = vec![0.0; (m.length_secs().unwrap() * SR) as usize];
    for b in x.chunks_mut(256) {
        m.render_mono(b);
    }
    x
}

fn db(x: &[f32], a: f32, b: f32) -> f32 {
    let s = &x[(a * SR) as usize..(b * SR) as usize];
    10.0 * (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32 + 1e-12).log10()
}

/// Level left above `hz` (two one-poles), relative to the whole.
fn above(x: &[f32], hz: f32) -> f32 {
    let c = 1.0 - (-core::f32::consts::TAU * hz / SR).exp();
    let (mut a, mut b) = (0.0, 0.0);
    let h: Vec<f32> = x
        .iter()
        .map(|v| {
            a += (v - a) * c;
            let y = v - a;
            b += (y - b) * c;
            y - b
        })
        .collect();
    db(&h, 0.0, 1.5) - db(x, 0.0, 1.5)
}

#[test]
fn it_rolls_on_after_a_second() {
    for preset in ["Default", "Tanker", "Canyon"] {
        let x = blow("fuel_blast", preset, 1.0, 0.0);
        let start = db(&x, 0.0, 0.3);
        assert!(db(&x, 1.0, 1.4) > start - 12.0, "{preset} is over too soon");
        assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(db(&x, x.len() as f32 / SR - 0.05, x.len() as f32 / SR - 0.001) < -60.0, "{preset} is cut off");
    }
    let old = blow("explosion", "Ship destroyed", 1.0, 0.0);
    let new = blow("fuel_blast", "Default", 1.0, 0.0);
    assert!(db(&new, 1.2, 1.8) > db(&old, 1.2, 1.8) + 8.0);
}

#[test]
fn it_is_deep_and_distance_leaves_the_boom() {
    let near = blow("fuel_blast", "Default", 1.0, 0.0);
    let far = blow("fuel_blast", "Default", 1.0, 0.8);
    assert!(above(&near, 1000.0) < -9.0, "{}", above(&near, 1000.0));
    assert!(above(&far, 1000.0) < above(&near, 1000.0) - 6.0);
    assert!(db(&far, 0.0, 1.0) < db(&near, 0.0, 1.0) - 3.0);
    assert!(db(&blow("fuel_blast", "Default", 0.3, 0.0), 0.0, 1.0) < db(&near, 0.0, 1.0) - 3.0);
}
