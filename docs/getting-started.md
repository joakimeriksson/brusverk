# Getting started

This page takes you from a fresh clone to Brusverk sounds playing in your own Godot project.

Prebuilt binaries are coming. Until then you build the extension yourself.

## What you need

- Godot 4.7 or newer. The extension declares `compatibility_minimum = 4.7` and is built
  against the Godot 4.7 API.
- A Rust toolchain from [rustup.rs](https://rustup.rs) (stable).
- macOS, Linux (x86_64 or arm64) or Windows (x86_64). You build on the platform you want
  the library for.

## Build the extension

```sh
git clone https://github.com/joakimeriksson/brusverk
cd brusverk
cargo build -p brusverk-godot --release
```

The library lands in `target/release/`:

| Platform | File |
|---|---|
| macOS | `libbrusverk_godot.dylib` |
| Linux | `libbrusverk_godot.so` |
| Windows | `brusverk_godot.dll` |

A debug build (`cargo build -p brusverk-godot`, into `target/debug/`) also works. The
workspace compiles even debug builds with optimisation, because audio DSP is unusable without
it. Use the release build for anything you ship.

## Try the demo project

The repository has a small demo project in `godot/`. Its `godot/brusverk.gdextension` points
at `target/debug` and `target/release` relative to the project, so after building:

```sh
godot --path godot                          # or open godot/ in the editor
```

Godot registers the extension when it first imports the project. Opening it in the editor
does that. Headless, run `godot --headless --path godot --import` once.

The demo has buttons for sound effect presets, a keyboard-playable instrument (keys A W S E D
F T G Y H U J K), a jet engine driven by sliders (Up is throttle, Shift is boost), and any
`SoundGenerator` with input sliders built from its own description.

## Install into your own project

1. Make a folder `addons/brusverk/bin/` in your Godot project.
2. Copy the library you built into it.
3. Create `addons/brusverk/brusverk.gdextension` with this content (keep only the lines for
   the platforms you have built):

```ini
[configuration]
entry_symbol = "gdext_rust_init"
compatibility_minimum = 4.7
reloadable = true

[libraries]
macos.debug = "res://addons/brusverk/bin/libbrusverk_godot.dylib"
macos.release = "res://addons/brusverk/bin/libbrusverk_godot.dylib"
linux.debug.x86_64 = "res://addons/brusverk/bin/libbrusverk_godot.so"
linux.release.x86_64 = "res://addons/brusverk/bin/libbrusverk_godot.so"
linux.debug.arm64 = "res://addons/brusverk/bin/libbrusverk_godot.so"
linux.release.arm64 = "res://addons/brusverk/bin/libbrusverk_godot.so"
windows.debug.x86_64 = "res://addons/brusverk/bin/brusverk_godot.dll"
windows.release.x86_64 = "res://addons/brusverk/bin/brusverk_godot.dll"
```

4. Open (or reopen) the project in the editor. The new classes (`SoundGenerator`,
   `SynthStream`, `JetEngineStream` and their resources) now appear in the inspector's
   resource pickers and can be used from GDScript.

If you would rather not copy files while you develop, point the paths at your Brusverk
checkout instead, as the demo project does with `res://../target/release/...`.

## First sounds

### A continuous sound

Most sounds are continuous: they play until stopped and follow their inputs every frame.

```gdscript
@onready var player: AudioStreamPlayer3D = $Waterfall

func _ready() -> void:
    var gen := SoundGenerator.create("waterfall")
    gen.set_preset("Plunge falls")
    player.stream = gen
    player.play()

func _process(_delta: float) -> void:
    var metres := player.global_position.distance_to(get_viewport().get_camera_3d().global_position)
    var pb := player.get_stream_playback() as SoundGeneratorPlayback
    pb.set_input("distance", clampf(metres / 100.0, 0.0, 1.0))   # 0 in the spray, 1 far off
```

`distance` changes the sound itself (far off, a waterfall is a low rumble through the
trees), on top of the level and filtering Godot's 3D player already applies.

You can do the same without code: add an `AudioStreamPlayer`, set its stream to a new
`SoundGenerator`, pick a `generator` and a `preset` in the inspector, and turn on
`autoplay`. Every param of the generator is an inspector property, and changes reach
playing sounds live.

### Footsteps

`footstep` is one generator per walker. It stays silent until a foot lands. Call `trigger()`
at each footfall, from an animation event or your own stride timer, and set what the step
is made of first:

```gdscript
func on_footfall(surface: float) -> void:
    var pb := $Feet.get_stream_playback() as SoundGeneratorPlayback
    pb.set_inputs({"surface": surface, "speed": velocity.length() / 8.0})
    pb.trigger()
```

`surface` is an index divided by 10: 0 gravel, 0.1 grass, 0.2 dirt, 0.3 wood, 0.4 stone,
0.5 snow, 0.6 metal, 0.7 shallow water, 0.8 mud. Without animation events, set `pace` above
0 and the walker steps by itself. For a jump, set `land` (0.3 a hop, 1 a big drop) before
`trigger()` and back to 0 afterwards.

### An event

Event sounds are one-shots. `play()` fires one, it rings out and the player emits
`finished`. Pass the inputs before `play()`:

```gdscript
var splash := SoundGenerator.create("splash")

func drop_in_water(power: float, distance: float) -> void:
    splash.set_start_input("power", power)
    splash.set_start_input("distance", distance)
    $SplashPlayer.stream = splash
    $SplashPlayer.play()
```

One player plays one copy at a time. For overlapping copies, share the `SoundGenerator`
between a few pooled players.

### Find out what a sound wants

```gdscript
var gen := SoundGenerator.create("horse")
print(gen.get_description())
print(gen.get_input_names())    # ["speed", "surface", "load", "gait", "distance"]
print(gen.get_preset_names())
print(gen.get_param_names())
print(SoundGenerator.get_generator_names())
```

The [sound catalog](sound-catalog.md) has the same information for every sound, and the
[Sound Lab](https://joakimeriksson.github.io/brusverk/lab.html) lets you hear them all in the
browser before you write any code.

## Web export

A web build of the extension exists but is experimental. `tools/build-wasm.sh` builds it for
`wasm32-unknown-emscripten`, single-threaded, to match Godot's "nothreads" web template. It
needs emsdk 4.0.20 (the version Godot 4.7.2's web template was built with) in `~/emsdk` and a
pinned Rust nightly; the script installs the nightly if it is missing. The result is
`target/wasm32-unknown-emscripten/release/brusverk_godot.wasm`. Add it to the
`.gdextension` file:

```ini
web.debug.wasm32 = "res://addons/brusverk/bin/brusverk_godot.wasm"
web.release.wasm32 = "res://addons/brusverk/bin/brusverk_godot.wasm"
```

The jungle demo game sets each player's `playback_type` to `AudioServer.PLAYBACK_TYPE_STREAM`,
because on the web Godot can play audio as samples, which bypasses a generated stream.

## Troubleshooting

**"Identifier SoundGenerator not declared" or similar parse errors.** Godot has not loaded the
extension. Check that the `.gdextension` paths match where the library is, that the library is
built for your platform and architecture, and that the project has been opened in the editor
once (or imported headless with `godot --headless --path . --import`).

**A generator is silent.** Call `gen.get_error()`: it is empty when the model loaded, and
otherwise says why not (an unknown generator name, a model file that does not exist or does
not parse). Names of generators and presets are not case-sensitive, but they must exist.
`set_preset` returns false and prints a warning for an unknown preset; `set_input` returns
false for an unknown input.

**An event never fires.** Events play on `play()`. Inputs set with `pb.set_input` after
`play()` still shape the first trigger, because the playback fires on its first mix. To fire
it again on a running player, call `pb.trigger()`; that cuts the previous tail.

**"1 ObjectDB instance was leaked at exit".** If a non-one-shot `SynthStream` is still playing
when the game quits, Godot prints this harmless warning: the engine unregisters extension
classes before the audio server drops still-playing playbacks. Stop the player before
quitting if you want a clean exit log.

**"command queue full, dropped an update".** Each playback queues up to 1024 changes between
two audio mixes. Setting inputs once per frame is far below that; setting hundreds per frame
is not. Use `set_inputs` or `set_input_index` once per frame.
