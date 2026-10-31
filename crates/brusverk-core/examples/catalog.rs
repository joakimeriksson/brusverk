//! Print the sound catalog (every native generator and every model file in `models/`) as
//! Markdown, straight from the code, so the docs cannot drift from it:
//!   cargo run -p brusverk-core --example catalog --release > docs/sound-catalog.md
//! An optional argument is the models directory (default `models`).
use std::collections::BTreeMap;

use brusverk_core::{generators, GraphModel, Model, ModelDesc};

/// Families in the order the catalog lists them; any family not named here follows, sorted.
const ORDER: &[&str] = &[
    "nature", "landscape", "water", "animals", "creatures", "jungle", "platformer", "foley", "materials", "music",
    "ui", "chip", "voice", "machines", "vehicles", "sport", "ambient", "fx",
];

fn main() {
    let models_dir = std::env::args().nth(1).unwrap_or_else(|| "models".into());
    let native = generators::describe_all();

    let mut families: BTreeMap<String, Vec<&ModelDesc>> = BTreeMap::new();
    for d in &native {
        families.entry(d.category.clone()).or_default().push(d);
    }
    let mut names: Vec<&String> = families.keys().collect();
    names.sort_by_key(|f| (ORDER.iter().position(|o| o == f).unwrap_or(ORDER.len()), f.as_str()));

    let mut files: Vec<(String, Result<GraphModel, String>)> = Vec::new();
    if let Ok(dir) = std::fs::read_dir(&models_dir) {
        let mut paths: Vec<_> = dir.filter_map(|e| e.ok().map(|e| e.path())).collect();
        paths.sort();
        for path in paths {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext != "toml" && ext != "json" {
                continue;
            }
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let model = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|text| GraphModel::from_text(&text, 48000.0).map_err(|e| e.to_string()));
            files.push((file, model));
        }
    }

    let events = native.iter().filter(|d| d.one_shot).count();
    let presets: usize = native.iter().map(|d| d.presets.len()).sum();
    println!("# Sound catalog");
    println!();
    println!("<!-- Generated from the code. Do not edit by hand: change the generators, then run");
    println!("     cargo run -p brusverk-core --example catalog --release > docs/sound-catalog.md -->");
    println!();
    println!(
        "Every sound Brusverk ships, generated from the code. There are **{} native generators** \
         ({} continuous, {} events) in {} families, with {} presets between them (each counts its \
         `Default`), and **{} model files** in [`models/`](../models/).",
        native.len(),
        native.len() - events,
        events,
        names.len(),
        presets,
        files.len()
    );
    println!();
    println!("To regenerate this page after changing a generator, from the repository root:");
    println!();
    println!("```sh");
    println!("cargo run -p brusverk-core --example catalog --release > docs/sound-catalog.md");
    println!("```");
    println!();
    println!("## How to read it");
    println!();
    println!("- Use a generator by its name: `SoundGenerator.create(\"rain\")` in Godot, `generators::create(\"rain\", sample_rate)` in Rust.");
    println!("  Generator and preset names are matched without regard to case.");
    println!("- **Continuous** sounds play until stopped and follow their inputs every frame (`pb.set_input`, `pb.set_inputs`).");
    println!("  Some of them stay silent until you call `pb.trigger()` (`footstep` at each footfall, for example); their descriptions say so.");
    println!("- **Event** sounds are one-shots: `play()` fires one, it rings out and the player emits `finished`.");
    println!("  Set their inputs before `play()` with `set_start_input`. `pb.trigger()` fires a running one again.");
    println!("- **Inputs** are game state, always 0 to 1. The default is in parentheses.");
    println!("- **Params** are the designer's knobs: inspector properties on a `SoundGenerator`, sliders in the");
    println!("  [Sound Lab](https://joakimeriksson.github.io/brusverk/lab.html). Presets are named sets of params.");
    println!();
    println!("## Families");
    println!();
    println!("| Family | Generators | Continuous | Events |");
    println!("|---|---:|---:|---:|");
    for f in &names {
        let g = &families[*f];
        let ev = g.iter().filter(|d| d.one_shot).count();
        println!("| [{f}](#family-{f}) | {} | {} | {} |", g.len(), g.len() - ev, ev);
    }
    println!("| **total** | **{}** | **{}** | **{}** |", native.len(), native.len() - events, events);
    println!("| [model files](#model-files) | {} | | |", files.len());
    println!();

    for f in &names {
        println!("## Family: {f}");
        println!();
        println!("| Generator | Kind | Presets | What it is |");
        println!("|---|---|---:|---|");
        for d in &families[*f] {
            println!("| [`{0}`](#{0}) | {1} | {2} | {3} |", d.name, kind(d), d.presets.len(), cell(&summary(&d.doc)));
        }
        println!();
        for d in &families[*f] {
            detail(d, &format!("`{}`", d.name));
        }
    }

    println!("## Model files");
    println!();
    println!("Graph models in [`models/`](../models/), loaded with `SoundGenerator.from_file(\"res://...\")` or");
    println!("`GraphModel::from_text` in Rust. The format is in [`models/README.md`](../models/README.md).");
    println!("Copy one as a starting point for your own.");
    println!();
    println!("| File | Kind | Presets | What it is |");
    println!("|---|---|---:|---|");
    for (file, model) in &files {
        match model {
            Ok(m) => println!("| [`{file}`](../models/{file}) | {} | {} | {} |", kind(m.desc()), m.desc().presets.len(), cell(&summary(&m.desc().doc))),
            Err(e) => println!("| `{file}` | | | failed to load: {} |", cell(e)),
        }
    }
    println!();
    for (file, model) in &files {
        if let Ok(m) = model {
            detail(m.desc(), &format!("`{file}`"));
        }
    }
}

fn kind(d: &ModelDesc) -> &'static str {
    if d.one_shot {
        "event"
    } else {
        "continuous"
    }
}

fn detail(d: &ModelDesc, title: &str) {
    println!("### {title}");
    println!();
    println!("{} {}", if d.one_shot { "*Event.*" } else { "*Continuous.*" }, one_line(&d.doc));
    println!();
    if d.inputs.is_empty() {
        println!("Inputs: none.");
    } else {
        println!("Inputs:");
        println!();
        for i in &d.inputs {
            let doc = one_line(&i.doc);
            if doc.is_empty() {
                println!("- `{}` ({})", i.name, num(i.default));
            } else {
                println!("- `{}` ({}): {}", i.name, num(i.default), doc);
            }
        }
    }
    println!();
    let presets = d.presets.iter().map(|p| format!("`{}`", p.name)).collect::<Vec<_>>().join(", ");
    println!("Presets ({}): {presets}", d.presets.len());
    println!();
    let params = d.params.iter().map(|p| format!("`{}`", p.name)).collect::<Vec<_>>().join(", ");
    println!("Params ({}): {params}", d.params.len());
    println!();
}

fn one_line(doc: &str) -> String {
    doc.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first sentence of a doc string.
fn summary(doc: &str) -> String {
    let doc = one_line(doc);
    match doc.find(". ") {
        Some(i) => doc[..=i].to_string(),
        None => doc,
    }
}

/// Text safe inside a Markdown table cell.
fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

fn num(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}
