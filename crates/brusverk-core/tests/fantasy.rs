//! Fantasy / RPG sounds: what each must keep from the recordings it was measured against, and
//! how a game drives it.
//!
//! References (CC0, Freesound; in target/refs/fantasy/*/SOURCES.tsv): sword clashes (Amaiguri
//! 518992, spycrah 471095, marchelonia 588278), sword swings (hello_flowers 37605), sticks
//! hitting sticks (worthahep88 319217), sword draws (SamsterBirdies 581594, lucabia 276872,
//! Qat 107589), clothing rustles (trettfilms 128233, WhiteFire43 641387), chainmail
//! (itinerantmonk108 740037), fire whooshes (LookIMadeAThing 260555, hnhnh 244926), ice
//! (j_p_higgins 262635, timbreknight 342546), page turns (chungus43A 705384, qubodup 442857).
use brusverk_core::generators;
use brusverk_core::Model;

const SR: f32 = 48000.0;

const NAMES: [&str; 23] = [
    "swing", "blade_clang", "blade_draw", "staff_knock", "shield_block", "bow", "arrow_hit", "armour", "spell_charge", "spell_cast", "heal", "teleport",
    "enchant", "magic_shield", "portal", "crystal", "potion", "cauldron", "page", "chest", "torch", "lever", "portcullis",
];

fn gen(name: &str) -> Box<dyn Model> {
    generators::create(name, SR).unwrap_or_else(|| panic!("no generator {name}"))
}

fn input(m: &mut dyn Model, name: &str, v: f32) {
    assert!(m.set_input_by_name(name, v), "{} has no input {name}", m.desc().name);
}

fn render(m: &mut dyn Model, secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; (secs * SR) as usize];
    for c in out.chunks_mut(512) {
        m.render_mono(c);
    }
    out
}

/// Trigger once with `inputs` and render `secs`.
fn shot(name: &str, inputs: &[(&str, f32)], secs: f32) -> Vec<f32> {
    let mut m = gen(name);
    for &(k, v) in inputs {
        input(m.as_mut(), k, v);
    }
    m.trigger();
    render(m.as_mut(), secs)
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// A biquad (BS.1770's K-weighting stages at 48 kHz).
fn biquad(x: &[f32], b: [f64; 3], a: [f64; 3]) -> Vec<f32> {
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    x.iter()
        .map(|&v| {
            let v = v as f64;
            let y = b[0] * v + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2;
            (x2, x1, y2, y1) = (x1, v, y1, y);
            y as f32
        })
        .collect()
}

/// Loudest 400 ms window of the K-weighted signal, dB: momentary loudness (LUFS + 0.691).
fn loudest(x: &[f32]) -> f32 {
    let k = biquad(x, [1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585]);
    let x = &biquad(&k, [1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621])[..];
    let w = (0.4 * SR) as usize;
    let h = (0.01 * SR) as usize;
    let mut best = 0.0f32;
    let mut i = 0;
    while i + w <= x.len().max(w) {
        let s = &x[i..(i + w).min(x.len())];
        best = best.max((s.iter().map(|v| v * v).sum::<f32>() / w as f32).sqrt());
        i += h;
    }
    db(best)
}

/// Power spectrum (radix-2 FFT of the signal zero-padded to a power of two), bin width SR / n.
fn power(x: &[f32]) -> Vec<f32> {
    let n = x.len().next_power_of_two();
    let mut re: Vec<f32> = x.iter().copied().chain(std::iter::repeat(0.0)).take(n).collect();
    let mut im = vec![0.0f32; n];
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -std::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
    (0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

/// Share of energy above `hz`, as the recordings were measured.
fn share_above(x: &[f32], hz: f32) -> f32 {
    let p = power(x);
    let k = (hz / SR * 2.0 * p.len() as f32) as usize;
    p[k..].iter().sum::<f32>() / p.iter().sum::<f32>().max(1e-20)
}

/// Mean frequency of zero crossings: a cheap brightness measure.
fn crossings_hz(x: &[f32]) -> f32 {
    let n = x.windows(2).filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0) && (w[0].abs() + w[1].abs()) > 1e-6).count();
    n as f32 * 0.5 * SR / x.len() as f32
}

#[test]
fn every_fantasy_sound_is_registered_and_sounds() {
    for name in NAMES {
        let mut m = gen(name);
        let d = m.desc().clone();
        assert_eq!(d.category, "fantasy", "{name}");
        assert!(d.presets.len() >= 2, "{name}: needs presets");
        for i in 0..d.inputs.len() {
            m.set_input(i, 0.7);
        }
        m.snap();
        m.trigger();
        let x = render(m.as_mut(), 3.0);
        assert!(x.iter().all(|v| v.is_finite()), "{name}: non-finite output");
        let peak = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        assert!(peak > 0.01, "{name}: silent ({peak})");
        assert!(peak <= 1.0, "{name}: over full scale ({peak})");
    }
}

#[test]
fn one_shots_ring_out_within_their_length() {
    for name in NAMES {
        let mut m = gen(name);
        if !m.desc().one_shot {
            continue;
        }
        let len = m.length_secs().expect("one-shots know their length");
        m.trigger();
        let mut out = vec![0.0; 512];
        let mut t = 0.0;
        while !m.is_finished() && t < len + 1.0 {
            m.render_mono(&mut out);
            t += 512.0 / SR;
        }
        assert!(m.is_finished(), "{name}: still sounding after {t:.1} s (length {len:.1} s)");
        assert!(t <= len + 0.05, "{name}: rang {t:.2} s, longer than its length {len:.2} s");
    }
}

#[test]
fn nothing_is_named_for_war() {
    let banned = ["war", "battle", "soldier", "army", "weapon", "military"];
    for name in NAMES {
        let d = gen(name).desc().clone();
        let mut text = vec![d.name.clone(), d.doc.clone()];
        text.extend(d.presets.iter().map(|p| p.name.clone()));
        text.extend(d.inputs.iter().map(|i| i.doc.clone()));
        for t in text {
            for word in t.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
                assert!(!banned.contains(&word), "{name}: \"{word}\" in \"{t}\"");
            }
        }
    }
}

#[test]
fn every_trigger_differs() {
    for name in ["swing", "blade_clang", "staff_knock", "arrow_hit", "spell_cast", "potion"] {
        let mut m = gen(name);
        m.trigger();
        let a = render(m.as_mut(), 1.0);
        m.trigger();
        let b = render(m.as_mut(), 1.0);
        let diff: f32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum();
        assert!(diff > 1.0, "{name}: two triggers sound the same");
    }
}

#[test]
fn a_blade_rings_bright_like_steel() {
    // Sword clashes measured 84-96 % of their energy above 2.5 kHz.
    let x = shot("blade_clang", &[("force", 0.9), ("glance", 0.0)], 1.0);
    let hi = share_above(&x, 2500.0);
    assert!(hi > 0.6, "only {:.0} % above 2.5 kHz", hi * 100.0);
    // Harder is louder; armour rings shorter than another blade.
    let soft = loudest(&shot("blade_clang", &[("force", 0.3)], 1.0));
    let hard = loudest(&shot("blade_clang", &[("force", 1.0)], 1.0));
    assert!(hard > soft + 6.0, "force: {soft:.1} -> {hard:.1} dB");
    let tail = |target: f32| {
        let x = shot("blade_clang", &[("force", 0.9), ("glance", 0.0), ("target", target)], 1.2);
        loudest(&x[(0.6 * SR) as usize..])
    };
    assert!(tail(1.0) < tail(0.0) - 4.0, "armour should damp the ring");
}

#[test]
fn a_swing_is_louder_and_higher_when_faster_and_a_blade_whistles_above_a_staff() {
    let s = |speed: f32, object: f32| shot("swing", &[("speed", speed), ("object", object), ("size", 0.5)], 0.8);
    let (slow, fast) = (s(0.3, 0.5), s(1.0, 0.5));
    assert!(loudest(&fast) > loudest(&slow) + 8.0);
    assert!(crossings_hz(&fast) > crossings_hz(&slow) * 1.3);
    // A sword's swish is bright (recorded: 96 % above 2.5 kHz); a staff's whoom is low.
    let (blade, staff) = (s(1.0, 0.5), s(1.0, 0.0));
    assert!(share_above(&blade, 2500.0) > 0.4, "blade swish {:.2}", share_above(&blade, 2500.0));
    assert!(share_above(&staff, 2500.0) < 0.05);
}

#[test]
fn wood_knocks_sit_in_the_midrange() {
    // Sticks hitting sticks: centroid 1.2-1.6 kHz, 35-70 ms. Earth is a dull thud below that.
    let wood = shot("staff_knock", &[("surface", 1.0), ("force", 0.8)], 0.5);
    let earth = shot("staff_knock", &[("surface", 0.0), ("force", 0.8)], 0.5);
    assert!(crossings_hz(&wood) > 2.0 * crossings_hz(&earth));
    let lvl = wood.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    let ms = wood.iter().rposition(|v| v.abs() > lvl * 0.03).unwrap() as f32 / SR * 1000.0;
    assert!(ms < 250.0, "a knock, not a ring: {ms:.0} ms");
}

#[test]
fn every_element_casts_about_as_loud() {
    // Each element's level averaged over four casts (sparks and shards are random).
    let lv: Vec<f32> = (0..6).map(|k| (0..4).map(|_| loudest(&shot("spell_cast", &[("element", k as f32 / 5.0), ("power", 0.8)], 2.5))).sum::<f32>() / 4.0).collect();
    let (lo, hi) = lv.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(hi - lo < 6.0, "element loudness {lv:?}");
    // Ice shatters bright, fire whooshes low (recorded fire whooshes: centroid 90-350 Hz).
    let ice = shot("spell_cast", &[("element", 0.2)], 2.0);
    let fire = shot("spell_cast", &[("element", 0.0)], 2.0);
    assert!(share_above(&ice, 2500.0) > 0.5);
    assert!(share_above(&fire, 2500.0) < 0.05);
    // A mightier spell is louder.
    assert!(loudest(&shot("spell_cast", &[("power", 1.0)], 2.0)) > loudest(&shot("spell_cast", &[("power", 0.2)], 2.0)) + 6.0);
}

#[test]
fn a_charge_grows_with_the_charge_and_is_silent_at_rest() {
    for e in [0.0, 0.2, 0.4, 0.6, 0.8, 1.0] {
        let level = |c: f32| {
            let mut m = gen("spell_charge");
            input(m.as_mut(), "element", e);
            input(m.as_mut(), "charge", c);
            m.snap();
            let x = render(m.as_mut(), 1.5);
            loudest(&x[(0.5 * SR) as usize..])
        };
        let (zero, low, full) = (level(0.0), level(0.3), level(1.0));
        assert!(zero < -80.0, "element {e}: {zero:.1} dB at rest");
        assert!(full > low + 3.0, "element {e}: {low:.1} -> {full:.1} dB");
    }
}

#[test]
fn armour_follows_the_gait_and_cloth_is_dull() {
    let walk = |material: f32, speed: f32| {
        let mut m = gen("armour");
        input(m.as_mut(), "material", material);
        input(m.as_mut(), "speed", speed);
        m.snap();
        render(m.as_mut(), 3.0)
    };
    assert!(loudest(&walk(0.67, 0.0)) < -80.0, "standing still is silent");
    assert!(loudest(&walk(0.67, 1.0)) > loudest(&walk(0.67, 0.3)) + 3.0);
    // Clothing rustles measure 80-120 Hz centroid; chainmail is bright (13 kHz centroid).
    let (robe, mail) = (walk(0.0, 0.6), walk(0.67, 0.6));
    assert!(share_above(&robe, 2500.0) < 0.15, "robe {:.2}", share_above(&robe, 2500.0));
    assert!(share_above(&mail, 2500.0) > 0.6, "mail {:.2}", share_above(&mail, 2500.0));
}

#[test]
fn a_bow_looses_when_the_draw_drops() {
    let mut m = gen("bow");
    let mut out = vec![0.0; 480];
    let mut peak_draw = 0.0f32;
    let mut peak_release = 0.0f32;
    for i in 0..300 {
        let t = i as f32 * 0.01;
        input(m.as_mut(), "draw", if t < 1.5 { t / 1.2 } else { 0.0 });
        m.render_mono(&mut out);
        // 10 ms RMS: creak clicks are spiky, the release is a burst of energy.
        let p = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
        if t < 1.5 {
            peak_draw = peak_draw.max(p);
        } else if t < 1.8 {
            peak_release = peak_release.max(p);
        }
    }
    assert!(peak_draw > 0.0005, "the draw creaks");
    assert!(peak_release > 3.0 * peak_draw, "release {peak_release} vs draw {peak_draw}");
}

#[test]
fn a_portcullis_slams_when_it_lands() {
    let mut m = gen("portcullis");
    input(m.as_mut(), "raise", 0.0);
    let mut out = vec![0.0; 480];
    let (mut moving, mut slam) = (0.0f32, 0.0f32);
    for i in 0..300 {
        let t = i as f32 * 0.01;
        input(m.as_mut(), "move", if t < 1.5 { 0.8 } else { 0.0 });
        m.render_mono(&mut out);
        let r = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
        if (0.5..1.4).contains(&t) {
            moving = moving.max(r);
        } else if (1.5..1.9).contains(&t) {
            slam = slam.max(r);
        }
    }
    assert!(moving > 0.0, "it rattles while moving");
    assert!(slam > 2.0 * moving, "slam {slam} vs moving {moving}");
}

#[test]
fn a_page_is_paper_not_leaves() {
    // Page turns measure 0.4-1.2 kHz centroid; the leaf rustle it borrows is far brighter.
    let x = shot("page", &[("kind", 0.0)], 1.0);
    assert!(share_above(&x, 2500.0) < 0.6, "page {:.2}", share_above(&x, 2500.0));
}
