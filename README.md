<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="web/assets/brusverk-logo-dark.png">
    <img src="web/assets/brusverk-logo-light.png" alt="Brusverk: procedural audio for games" width="320">
  </picture>
</p>

<p align="center"><b>Procedural audio for games.</b> Every sound is synthesized live from your game state. No audio files.</p>

<p align="center">
  <a href="https://joakimeriksson.github.io/brusverk/">
    <img src="docs/media/jungle-vine-swing.webp" width="720" alt="A jungle platformer: an explorer swings on a vine over a river and lands on the grass">
  </a>
  <br>
  <sub>A jungle scene where every sound comes from Brusverk: the creaking vine, the rush of air, the explorer's yell and the landing on grass.
  <a href="https://joakimeriksson.github.io/brusverk/">Hear it on the site.</a></sub>
</p>

<p align="center">
  <a href="https://joakimeriksson.github.io/brusverk/lab.html">Try it in the browser</a> ·
  <a href="docs/getting-started.md">Getting started</a> ·
  <a href="docs/sound-catalog.md">Sound catalog</a> ·
  <a href="docs/godot-api.md">Godot API</a>
</p>

# Brusverk

*Brus* is Swedish for noise, a *verk* is a works, as in a mill.

Brusverk is a sound engine for games that makes every sound in real time instead of playing
recordings. Rain, wind, birdsong, footsteps, a frog pond, a horse at a gallop, adaptive jungle
music, menu clicks and car engines are all synthesized as the game runs. Each sound follows
your game continuously: footsteps change with the surface, an engine with its revs, rain with
the weather, a waterfall with your distance from it. No two steps or bird calls are exactly
alike, because each one is generated fresh. Each sound has named parameters you tune in the Godot
inspector, and presets to start from.

It is written in Rust, ships as a Godot 4 GDExtension, and also runs in the browser through
WebAssembly. The core has no engine dependencies, so you can use it from Rust directly.

## Quick start (Godot 4.7)

Prebuilt binaries are coming. For now you build the extension yourself, which takes a few
minutes with a [Rust toolchain](https://rustup.rs) installed:

```sh
git clone https://github.com/joakimeriksson/brusverk
cd brusverk
cargo build -p brusverk-godot --release
```

This makes `target/release/libbrusverk_godot.dylib` on macOS, `libbrusverk_godot.so` on
Linux or `brusverk_godot.dll` on Windows. Copy it into your project's
`addons/brusverk/bin/` folder, add a small `addons/brusverk/brusverk.gdextension` file, and
reopen the project in the editor. [Getting started](docs/getting-started.md) has the file
to copy and the details. To try the bundled demo project instead, run `godot --path godot`.

Then, in any script:

```gdscript
func _ready() -> void:
    var rain := SoundGenerator.create("rain")
    rain.set_preset("Forest drizzle")
    $Rain.stream = rain                                # an AudioStreamPlayer
    $Rain.play()
    $Feet.stream = SoundGenerator.create("footstep")   # an AudioStreamPlayer3D on the character
    $Feet.play()                                       # silent until a foot lands

func on_footfall() -> void:                            # call it from your walk animation
    var pb := $Feet.get_stream_playback() as SoundGeneratorPlayback
    pb.set_inputs({"surface": 0.1, "speed": 0.3})      # 0.1 is grass, 0.3 is walking
    pb.trigger()
```

Every sound works the same way. **Inputs** are your game state as numbers from 0 to 1
(`speed`, `surface`, `intensity`, `distance`), set every frame or at the moment of an event.
**Params** are the designer's knobs, shown in the inspector with presets. The
[sound catalog](docs/sound-catalog.md) lists the inputs and presets of every sound.

The extension is built for macOS, Linux (x86_64 and arm64) and Windows (x86_64), on the
machine you build it on. A web build of the extension is experimental
([details](docs/getting-started.md#web-export)).

## What's in the box

220 native generators in 20 families, plus 14 example model files. The full list, with every
input and preset, is in the [sound catalog](docs/sound-catalog.md).

| Family | Some of its generators | What it does |
|---|---|---|
| nature | `rain`, `wind`, `birds`, `bird`, `insects`, `frogs`, `jungle`, `primates`, `thunder` | Weather and living soundscapes; `bird` sings real species from transcribed songs |
| landscape | `waterfall`, `cave`, `lava`, `desert`, `swamp`, `geyser`, `lake_ice` | Places that sound like themselves, near or far |
| water | `splash`, `swim`, `boat`, `underwater`, `drip`, `pour` | Things in, on and under water |
| animals, creatures | `horse`, `wolf_howl`, `whale_song`, `bat_colony`, `creature_idle`, `creature_growl` | Animals by species, and creature calls from a mouse to a dragon |
| jungle | `parrot`, `toucan`, `jaguar`, `crocodile`, `piranha` | Rainforest creature calls |
| platformer | `vine`, `rope_bridge`, `boulder`, `stone_door`, `quicksand`, `climb` | Movement and temple traps for adventure games |
| fantasy | `swing`, `blade_clang`, `bow`, `armour`, `spell_charge`, `spell_cast`, `potion`, `chest`, `portcullis` | Blades, bows, armour, spells by element, potions and dungeon furniture for RPGs |
| cozy, farm animals | `dog_bark`, `cat_purr`, `rooster`, `chicken_flock`, `herd`, `chop`, `kettle`, `door`, `reel` | Pets and farm animals transcribed from recordings; garden, kitchen, fishing, house and mill sounds for cozy games |
| foley, materials | `footstep`, `strike`, `roll` | Footsteps on nine surfaces; struck and rolling wood, metal, glass, stone |
| music | `jungle_music`, `cozy_music`, `fantasy_music`, `action_music`, `explore_music`, `title_music`, `chip_music`, `jungle_sting` | Endless adaptive music in seven styles on modelled instruments (and the SID chip), with stings in key and on the beat; see [docs/music.md](docs/music.md) |
| ui, chip | `ui_click`, `ui_coin`, `ui_level_up`, `chip_sfx`, `sid` | Menu and game feedback in several styles; an emulated C64 SID chip |
| voice | `babble` | Dialogue babble that types out with the text |
| machines | `train`, `clock`, `music_box`, `gears`, `elevator`, `conveyor` | Mechanisms and machinery |
| vehicles | `piston`, `combustion`, `tyre`, `jet`, `hover`, `rotor`, `motor` | Engines driven by throttle and revs; tyres on gravel, sand, mud, snow and ice |
| sport, ambient | `skate`, `crowd`, `electric`, `drone`, `radio`, `siren` | Ice hockey skating, crowds that react, hums and alarms |
| fx | `pickup`, `bell`, `explosion`, `puck_stick`, `goal_horn`, `organ_charge` | Layered stereo one-shot effects with built-in variation |
| rooms | `BrusverkRoom3D`, `BrusverkOcclusion3D`, `AudioEffectBrusverkRoom` | Any sound in a room and behind walls: physical reverb, occlusion, doors ([rooms](docs/rooms.md)) |

Beyond the generators:

- **Model files.** Define your own sound as a TOML or JSON graph of nodes and formulas, no
  Rust needed. See [`models/README.md`](models/README.md) and the examples in [`models/`](models/).
- **`SynthStream`.** sfxr-style one-shot effects from a preset and a seed, and a playable
  polyphonic synth for music.
- **`JetEngineStream`.** A dedicated turbine engine with its own inspector resource.

## Documentation

- [Getting started](docs/getting-started.md): build, install into your own Godot project, first
  sounds, troubleshooting.
- [Godot API](docs/godot-api.md): `SoundGenerator`, events, Doppler, engines, `SynthStream`,
  `JetEngineStream`, and the class reference.
- [Sound catalog](docs/sound-catalog.md): every generator, its inputs, params and presets.
  Generated from the code.
- [Model files](models/README.md): write your own sounds as TOML or JSON.
- [Rust](docs/rust.md): use `brusverk-core` directly, and render any sound to WAV from the
  command line.
- [Web and WebAssembly](docs/web.md): the site, the Sound Lab and the wasm build.
- [Testing](docs/testing.md): the test bench with its sound review, and the test suites.

## Try it in the browser

The [Sound Lab](https://joakimeriksson.github.io/brusverk/lab.html) runs the same Rust engine,
compiled to WebAssembly, in your browser. Pick any generator, move its inputs, try the presets,
edit a model file and hear it at once, then copy the parameters as JSON for your game.

## Repository

```
crates/brusverk-core    the engine: synth, generator library, graph models (pure Rust, no unsafe code)
crates/brusverk-godot   the Godot 4 GDExtension
crates/brusverk-wasm    the WebAssembly build used by the site
godot/                  demo project and headless tests
models/                 example model files (format: models/README.md)
web/                    the site and the Sound Lab (GitHub Pages)
docs/                   documentation
tools/                  test bench, analysis and fitting scripts
```

## How it was made

Brusverk is built with Claude, Anthropic's AI coding assistant. Much of the code, the tests and
the documentation were written by Claude under the author's direction and review. Every sound is
synthesized by Brusverk's own code: realistic sounds are tuned by measuring them against
public-domain (CC0) recordings, and no recorded audio ships in the library.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Sounds you generate with Brusverk are yours; the licence covers the code.

The reference recording in `tools/reference/` is in the public domain (see the README there).
