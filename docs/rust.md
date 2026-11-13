# Using brusverk-core from Rust

`crates/brusverk-core` is the whole engine: the synth, the generator library and the graph
models. It has no engine dependencies and no unsafe code (`#![forbid(unsafe_code)]`), so you can
use it from any Rust audio callback, another game engine, or a command-line tool.

It is not on crates.io yet. Use it as a git dependency:

```toml
[dependencies]
brusverk-core = { git = "https://github.com/joakimeriksson/brusverk" }
```

Features: `serde` (JSON for patches and params) and `graph` (TOML and JSON model files) are on
by default.

## Generators

Native generators and model files are both a `Box<dyn Model>`:

```rust
use brusverk_core::{generators, GraphModel, Model};

let mut rain = generators::create("rain", 48000.0).expect("known generator");
if let Some(i) = rain.desc().preset_index("Monsoon") {
    rain.load_preset(i);
}
rain.set_input_by_name("intensity", 0.8);   // inputs are 0..1
rain.snap();                                 // start at the current inputs

let (mut left, mut right) = (vec![0.0f32; 512], vec![0.0f32; 512]);
rain.render_stereo(&mut left, &mut right);   // call from your audio callback

// A model file compiles to the same interface:
let text = std::fs::read_to_string("models/campfire.toml").unwrap();
let mut fire = GraphModel::from_text(&text, 48000.0).unwrap();
```

`generators::NAMES` lists every native generator and `generators::describe_all()` returns
their descriptions (`ModelDesc`: name, category, doc, inputs, params, presets, whether it is an
event). For events, call `trigger()` and render until `is_finished()`. `set_input` and
`set_param` take an index into `desc().inputs` and `desc().params`; the `_by_name` variants
look the name up for you.

Rendering never allocates, locks or blocks; allocation happens when a model is created.

Adding a native generator is one `model_params!` table plus a `Generator::block` function,
and a line in the `registry!` list in `crates/brusverk-core/src/generators/mod.rs`. Then
regenerate the [sound catalog](sound-catalog.md).

## Rooms and walls

`brusverk_core::acoustics` puts any sound in a room and behind walls: `Placed::new(model)` wraps
a model, `Acoustics` processes any stereo signal, both driven by `SourceParams` (occlusion, wall,
thickness, portal, obstruction, room send, distance) and a `RoomSettings` (size, material,
furnishing, openness) or one of ten `RoomPreset`s. See [Rooms, reverb and occlusion](rooms.md#rust).

## The synth

```rust
use brusverk_core::*;
let seed = 1234;                       // same seed, same sound
let mut synth = Synth::with_patch(48000.0, SfxPreset::Jump.generate(seed));
synth.trigger();                       // or synth.note_on(60.0, 1.0)
let mut out = vec![StereoFrame::default(); 512];
synth.render(&mut out);                // call from your audio callback
```

Real-time guarantees: `Synth::render` never allocates, locks or blocks. `Patch` and `Command`
are `Copy` plain data, so they cross to the audio thread through a lock-free queue.
Allocation only happens in `Synth::new` (and `Synth::set_sample_rate`).

Every parameter has a stable name (`"filter/cutoff_hz"`, `"osc1/wave"`...) with a range and
kind (`ParamId`), which drives both the Godot inspector and the `set_param` APIs.

## Rendering to WAV from the command line

The examples in `crates/brusverk-core/examples/` render sounds to WAV files, so you can
audition and bake sounds without Godot. Each one documents its arguments at the top of its
file. The most useful:

```sh
# every SFX preset for a few seeds
cargo run -p brusverk-core --example render_sfx --release -- sfx_out 5

# every generator (or the named ones), inputs swept 0 -> 1 -> 0, events fired four times
cargo run -p brusverk-core --example render_models --release -- models_out [name...]

# the model files in models/, with the same sweep
cargo run -p brusverk-core --example render_graphs --release -- graphs_out

# one generator at fixed inputs and params, or with inputs scripted from a CSV
cargo run -p brusverk-core --release --example render_params -- piston out.wav 4 \
    "preset=Muscle V8" @throttle=0.2 @rpm=0.4 engine/external_rpm=1 exhaust/muffling=0.3

# a model on a timeline: t:name=value[/glide] moves, t:preset=Name switches preset
cargo run -p brusverk-core --example render_timeline --release -- rain out.wav 20 \
    0:intensity=0.2 8:intensity=1/4 16:preset=Tin\ roof

# a jet engine: idle, full, boost and a damaged spool-down, per preset
cargo run -p brusverk-core --example render_jet --release -- jet_out
```

`render_params` arguments: `@name=value` sets an input, `group/name=value` a parameter,
`preset=Name` loads a preset first, and `script=file.csv` drives inputs over time (a header
row `t,<input>,<input>...`, then rows of seconds and values, linearly interpolated). Event
generators are triggered once at the start. `render_timeline --trace out.csv` also writes the
inputs and engine revs at 60 Hz, for on-screen gauges.

Scenes and per-family renders, each rendered the way a game drives the sounds:

| Example | What it renders |
|---|---|
| `render_footsteps` | Walks and runs on every surface, a demo walker, landings |
| `render_wildlife` | A day in the woods: `birds`, `insects`, `frogs`, `leaves`, `thunder` with `wind` and `rain` |
| `render_birds` | Each `bird` species, alarm calls, scenes |
| `render_jungle` | Rainforest presets, and a rainforest day compressed into a few minutes |
| `render_jungle_creatures` | `crocodile`, `jaguar`, `parrot`, `toucan`, `piranha` |
| `render_animals` | Any generator driven from the command line (used for the wild animals) |
| `render_landscape` | One landscape generator, or a walk past a waterfall, a cave, lake ice, a volcano, a desert and a swamp |
| `render_water` | Splashes, swimming, a rowing boat, under water, drips and pouring |
| `render_platformer` | Each platformer sound, and the demo film's little story |
| `render_materials` | `strike` and `roll` per material, and physics demos |
| `render_music` | `jungle_music` presets, the demo film's tour, the notes it plays |
| `render_jungle_kit` | `treasure`, `jungle_sting`, `jungle_ui` and their instruments |
| `render_ui` | The `ui_*` kit in every style, or any timeline of UI events |
| `render_voice` | `babble` dialogue lines and creature calls |
| `render_chip` | `chip_sfx` and `sid` on both SID chip models |
| `render_machines` | Train, factory, clockwork and elevator scenes |
| `render_tyre_surfaces` | The tyre rolling and sliding on each surface |
| `render_stereo` | Every event at width 0 and at its designed width, with cost |
| `sid_script` | A SID register-write script through the chip core |
| `hash_all` | A hash of every preset's output, to check that a change is bit-identical |
| `catalog` | The [sound catalog](sound-catalog.md) as Markdown |

## Looking at sounds

To review sounds by eye, `tools/spectrograms.py models_out sheet.png wind_default rain_default ...`
renders log-frequency spectrograms with an RMS trace (needs matplotlib and scipy). Fixed
horizontal stripes mean a tonal, chime-like sound; black vertical gaps mean dropouts; a
saturated bottom edge means too much sub. `tools/sound_views.py` has more views, including
rhythm and periodicity.
