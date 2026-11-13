# Godot API

The GDExtension adds three kinds of `AudioStream` to Godot. Each one plays through any
`AudioStreamPlayer`, `AudioStreamPlayer2D` or `AudioStreamPlayer3D`, so buses, 2D and 3D
spatialization and Godot's Doppler tracking work as they do for samples.

| Stream | Use it for |
|---|---|
| `SoundGenerator` | The generator library (rain, footsteps, birds, engines, music, UI...) and your own model files |
| `SynthStream` | sfxr-style one-shot effects from a preset and a seed, and a playable polyphonic synth |
| `JetEngineStream` | A turbine engine driven by throttle, boost, speed and damage |

Rooms, reverb and occlusion (zones, raycast walls, a bus effect) are in [Rooms](rooms.md).
Install and first steps are in [Getting started](getting-started.md). The names of every
generator, input, param and preset are in the [sound catalog](sound-catalog.md).

- [SoundGenerator](#soundgenerator)
  - [Continuous sounds](#continuous-sounds)
  - [Event sounds](#event-sounds)
  - [Stereo](#stereo)
  - [Doppler and pitch_scale](#doppler-and-pitch_scale)
  - [Native generators and model files](#native-generators-and-model-files)
  - [Rooms, reverb and occlusion](#rooms-reverb-and-occlusion)
- [Vehicles](#vehicles)
- [Ice hockey, crowds and weather](#ice-hockey-crowds-and-weather)
- [SynthStream: sound effects and instruments](#synthstream-sound-effects-and-instruments)
- [JetEngineStream](#jetenginestream)
- [Class reference](#class-reference)

## SoundGenerator

Every generator shares one shape:

- **Inputs** are game state, numbers from 0 to 1, that your game sets (`speed`, `surface`,
  `intensity`, `distance`). You set them on the playback.
- **Params** are what a designer tunes: ranges, presets, inspector sliders. You set them on the
  `SoundGenerator` resource (they reach every playing copy live) or on one playback.

Make one with `SoundGenerator.create("name")`, with `SoundGenerator.from_file("res://...")`
for a model file, or in the inspector: create a `SoundGenerator` resource and pick its
`generator` (or `config_file`) and `preset`. Every param then shows up as an inspector
property under its group (`howl/hz`, `master/gain`...).

### Continuous sounds

```gdscript
var gen := SoundGenerator.create("combustion")   # or SoundGenerator.from_file("res://sounds/shield.toml")
gen.set_preset("V8 muscle")
player.stream = gen                               # AudioStreamPlayer / 2D / 3D
player.play()

func _physics_process(_dt):
    var pb := player.get_stream_playback() as SoundGeneratorPlayback
    pb.set_inputs({"throttle": throttle, "load": load})
```

`set_input(name, value)` sets one input. With many instances, look the index up once with
`get_input_index(name)` and call `set_input_index(index, value)` per frame. Most inputs are
smoothed, so stepping them each frame does not click. When a playback starts it jumps to its
current inputs (`start_snapped`, on by default), so an engine that starts at speed does not
spool up from idle first; `pb.snap()` does the same at any time.

`gen.set_start_input(name, value)` sets the value an input has when a playback starts. Use it
for anything that should be right from the first sample.

Some continuous generators also respond to `pb.trigger()`. `footstep` is the main one: it is
silent until a foot lands, so it can keep one random stream per walker and every step
differs. `cave` knocks a stone loose on `trigger()`. The input and generator descriptions in the
[catalog](sound-catalog.md) say when a generator does this.

### Event sounds

Event sounds (the `fx` family, `ui_*`, `strike`, `splash`, the animal calls and others marked
*event* in the catalog, or a model file with `one_shot = true`) are layered stereo one-shots.
`play()` fires one, and the player emits `finished` when its tail has rung out. **Every
trigger is slightly different** (`shape/variation` on most of them), which keeps the tenth
hit from sounding canned. The game passes `power` and `distance` at the moment it happens:

```gdscript
var thud := SoundGenerator.create("rock_hit")   # once; share it between pooled players
thud.set_preset("Boulder")

func rock_lands(power: float, distance: float) -> void:
    thud.set_start_input("power", power)        # a nudge .. a full drop
    thud.set_start_input("distance", distance)  # 0 = right here, 1 = far off
    free_player().play()                        # your pool: one player per overlapping copy
```

`pb.trigger()` fires a running one again with its current inputs, for rapid repeats. It cuts
the previous tail, so overlapping copies need one player each.

In the `fx` family, macro params bend a recipe without rewriting it: `shape/size`,
`shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `space/amount`, `space/tail`,
`space/width`. Their sounds are built from layers: `explosion`, for example, is a crack, a
swept body, a sub drop, a rumble and a debris tail into a small reverb. A new native effect is
a table of `Layer`s in `generators/fx.rs`, not new DSP.

Events end like samples: when the tail has rung out, the playback returns no more frames,
Godot drops it and the player emits `finished`. `get_length()` reports an upper bound on one
trigger, tail included (measured by an offline render for model files). `is_one_shot()` tells
you whether a generator is an event.

### Stereo

Events are stereo. In the `fx` family, cracks and subs stay centred, noise bodies, debris
and the reverb tail are decorrelated, and chime partials are placed across the image.
`space/width` 0 is mono and sample-identical to the mono render, 0.5 is each effect's designed
width (wide for `explosion` and `shield_up`, nearly centred for `beep` and `pickup`), and 1.0
doubles it. Stereo costs 30-50% more than mono, about 0.3% of a desktop core per sounding
event.

Several continuous generators have their own stereo image too (`piston` puts its exhaust banks
left and right with `stereo/width`; `jungle` has `space/width`). Width 0 is the mono sound.

### Doppler and pitch_scale

The player's `pitch_scale` arrives in the stream as a resampling ratio, so games can set it
every frame from the source's and listener's velocities, or switch on Godot's own Doppler
tracking, which arrives the same way.

- Continuous generators, model files and `JetEngineStream` play faster or slower: every
  frequency moves together, resonances and noise colour included. It is a cubic resampler that
  ramps the ratio across each block, costs nothing until the ratio first leaves 1, and accepts
  0.25 to 4.
- Events that are built to transpose shift their pitch instead, as `SynthStream` does: the
  `fx` events, the `ui_*` kit, `strike`, `splash`, `thunder`, `babble`, the `creature_*` calls,
  `unlock`, `pneumatic`, and `treasure`, `jungle_sting` and `jungle_ui`. Other events are
  resampled like continuous sounds.

### Native generators and model files

There are two tiers behind the same `SoundGenerator` class:

| Tier | What | Cost |
|---|---|---|
| **Native** | The generator library in Rust, 220 generators listed in the [catalog](sound-catalog.md), each with presets | Every continuous generator at once uses a fraction of one core; idle events cost nothing |
| **Model files** | Your own, as TOML or JSON: a graph of nodes plus control formulas. See [`models/README.md`](../models/README.md) and the examples in [`models/`](../models/) | About 2.5x a native generator |

`gen.get_input_names()` tells you what a model wants; params appear in the inspector under
their groups and reach running playbacks live. Start from a native generator. Move to a model
file when you need something the library does not have, and ask for a native port if a file
model ends up on many simultaneous emitters.

### Rooms, reverb and occlusion

Any generator can sound like it is in a room and behind a wall. Put a `BrusverkRoom3D` (or
`BrusverkRoom2D`) zone with a preset where a room is, set `room_send = 1` on the sounds that are
in the world, and add a `BrusverkOcclusion3D` under a player to have it raycast for walls:

```gdscript
var hall := BrusverkRoom3D.new()
hall.set("preset", "Stone hall")
hall.size = Vector3(18, 9, 28)
add_child(hall)
$Music.stream.set("room_send", 1.0)
$Music.add_child(BrusverkOcclusion3D.new())   # walls tagged with brusverk_wall metadata
```

`SoundGeneratorPlayback` takes `set_occlusion`, `set_obstruction`, `set_portal`, `set_wall`,
`set_room_send` and `set_source_distance` by hand, and `AudioEffectBrusverkRoom` puts the same
rooms on a bus for samples and music. Everything, with the physics and the tuning, is in
[Rooms, reverb and occlusion](rooms.md).

A model file can also be given inline as text in the `config` property (TOML or JSON); it is
ignored while `config_file` is set. `get_error()` says why a model failed to load.

`get_params_json()` returns all params as a JSON object, the same format as the Sound Lab's
copy button, and `set_params_json(json)` applies one.

## Vehicles

### Wheeled vehicles: combustion

`combustion` normally revs with its own inertia from `throttle`. A geared vehicle knows its
RPM, so turn on `engine/external_rpm` and feed `rpm` (0..1 between idle and max RPM) every
frame: upshifts drop the revs, `engine/rev_limiter` bounces off the redline, clutch-in falls
to idle. `throttle` then only sets how hard it burns (lift-off backfires with
`exhaust/backfire`). Further inputs: `damage` (misfires, a dead cylinder, rattle, exhaust-leak
hiss; `damage/wear` sets a baseline) and `boost` (blower whine at `blower/ratio` x crank, more
drive). `engine/cycle` switches to two-stroke, `engine/cam_lope` gives a lumpy idle. Presets
`Blown V8`, `Buggy flat-four`, `Dirt bike 2-stroke`, `Rattletrap V8`. `pb.get_rpm()` reads
the revs back. At their defaults all of this is off and the engine sounds as it always did.

### A physical piston engine: piston

`piston` takes the same inputs as `combustion` (and the same `engine/*` names, external rpm,
limiter, backfire, damage and blower), so switching is a change of generator name, but it is
built the way an engine makes sound. `engine/layout` picks the firing order and which exhaust
bank each cylinder fires into: a cross-plane V8 (L R R L R L L R) gets its rumble from the
uneven pulses per bank, a flat-plane V8 fires each bank evenly and screams; also inline four
and six, boxer four, V-twin, single and V12. Each firing is a blowdown pulse
(`pulse/degrees`, `pulse/turbulence`, `pulse/steepening`) sent down a header and an exhaust
pipe that are real quarter-wave resonators: `exhaust/header_m` and `exhaust/length_m` are
metres, and their formants stay put while the revs sweep through them. `exhaust/muffling` goes
from open headers to a quiet saloon, `exhaust/crossover` is the H/X-pipe, `exhaust/unequal_ms`
and `exhaust/interference` set how much of the bank rumble reaches the tailpipe (unequal
headers are the boxer burble), `exhaust/overrun_burble` pops on a closed throttle. Around the
exhaust: `intake/level` and `intake/hz`, `mechanical/valvetrain`, `mechanical/block`,
`mechanical/fan`. The banks go left and right (`stereo/width`; 0 is the mono sound).

The defaults were fitted to a recording of a real 3.5 litre Rover V8
([`tools/reference`](../tools/reference)) at idle and at 3000 rpm: third-octave levels within
about 4 dB on average, and the share of half-order "rumble" harmonics 0.19 and 0.92 against
0.21 and 0.92 measured. To fit your own recording, `tools/engine_analysis.py` measures it and
`tools/fit_engine.py recording.wav 0.3:1.9:835:0 10:13.5:2992:0.25` searches the parameters.
With `--preset` it starts from a preset and keeps what it does not search (layout, turbo,
blower); each stretch can come from its own recording (`file.wav@t0:t1:rpm:throttle`), the rpm
can be a range to search, and it also matches the idle's rhythm, not only its spectrum.
`render_params` renders any generator from the command line, with inputs scripted over time:

```sh
cargo run -p brusverk-core --release --example render_params -- piston drive.wav 20 \
    "preset=Muscle V8" engine/external_rpm=1 script=tools/reference/drive_script.csv
```

**Heavy engines.** For trucks and anything bigger, `piston` has what makes a big diesel sound
big. `turbo/level` adds a turbocharger: the whistle (`turbo/hz` at full speed) spools with
throttle and revs, lags behind by `turbo/lag_s`, and a lift-off dumps the boost
(`turbo/blowoff`). `engine/jake_brake` is the compression-release brake: 0.3 s after the
throttle closes (so not on a gear change) every cylinder barks into the pipe until the revs
are back near idle; the game switches it by setting the parameter. `mechanical/clatter` is
injection knock, most obvious at idle, and `engine/cycle` = two-stroke runs the firing order
every turn. All are off by default.

**A big cam's lope.** `engine/hunt` makes the idle surge: a few strong fires that speed the
crank up, then a sag, `engine/hunt_hz` times a second, each surge a little longer or shorter
than the last. It is the "potato" of a big-cam V8 (the level swings 10 to 20 dB at 2 to 5 Hz
in recordings), where `engine/cam_lope` only sets a pattern that repeats every cycle. It fades
out by a quarter of the way up the rev range, and is off by default.

**Off the throttle.** A real engine is far quieter and darker coasting than pulling: a Mustang
GT500 drops about 20 dB from flat out to a closed throttle, where the model by itself drops
about 12. `engine/closed_quiet_db` takes that much more off at a closed throttle, and
`exhaust/closed_dark` closes a lowpass with it. `exhaust/bank_pairing` makes the second of two
firings in a row into the same bank weaker (it blows down into the first one's pressure),
which gives the even orders that lead a cross-plane V8 heard from behind; `exhaust/unequal_ms`
makes the odd ones. All three are off by default. `tools/fit_engine_clip.py` fits the engine
to a whole recording, revs and all, given the clip's measured rpm and an input script that
drives the engine through it (`tools/reference/engines/gt500_revs_*.csv` is the worked
example).

**Presets.** `Stock V8`, `Muscle V8`, `Blown V8`, `Flat-plane V8`, `Boxer rumble`,
`Inline four`, `Diesel six`, `V-twin`, `Thumper`, and heavy ones such as `Heavy truck` (a
big-rig turbo six with an engine brake) and `Two-stroke diesel V8` (blown, fires every turn),
plus a huge diesel V8 on open stacks and a V12; the [catalog](sound-catalog.md#piston) has
every preset name. `Muscle V8`, `Blown V8`, `Flat-plane V8`, `Heavy truck` and `Diesel six`
are fitted to recordings of real ones (a big-cam Corvette, a 2000 hp drag car, Ferraris, semi
trucks, a Cummins; excerpts and sources in [`tools/reference`](../tools/reference)), with their
loudness kept as it was, so a game's mix does not move. `piston` costs a few times what
`combustion` does (two pipes, per-sample filters), still a small fraction of a core.

### Tyres: tyre

`tyre` is one per vehicle (sum its wheels into the inputs): `speed`, `slip`, `load` and
`surface` (0 packed dirt, 0.25 gravel, 0.5 sand, 0.75 mud, 1 rock/tarmac; values in between
blend neighbours). A fifth input, `snow`, lays snow and ice over it: 0 is the bare ground
`surface` describes, 0.33 packed snow (a dense low crunch that squeaks when cold,
`snow/squeak`), 0.67 powder (a soft deep hush and the whump of ploughing through), 1 ice (a
smooth glassy hum; sliding, the studs scrape, kept under 3 kHz). Under every surface are the
road rumble, the tyre's own mid-range roar (`road/roar`) and the hum of knobbly tread. On top:
gravel crunches and knocks stones against the underside, sand is a soft rush, mud squelches,
slaps and sucks, and rock or tarmac squeals when the tyre slides. The `Knobbly` preset has no
gravel crunch, stones or snow squeak.

It was tuned against recordings ([`tools/reference/tyres`](../tools/reference/tyres)), which
show that a tyre is a mid-range sound: on gravel it is loudest between 500 Hz and 1 kHz and
has only 3 to 5 % of its energy above 2.5 kHz. An earlier version had its gravel and sand
layers up at 2.5 to 5 kHz and read as hiss or rain in a race; if you carried overrides for
that (`gravel/hz`, `gravel/crunch`, `gravel/stones`, a low-pass on the bus), try without them.

## Ice hockey, crowds and weather

`skate` is one skater's blades: `speed`, `push` (1 while striding), `edge` (carving or
stopping) and `surface` (fresh to cut-up ice). Each stride is its own "shhk", gliding is
nearly silent, a stop is a thick dull spray. The default keeps its top down so that several
skaters for a whole match do not add up to hiss; the `Close up` preset is what a microphone at
the boards records. The events: `puck_stick` (presets `Pass`, `Receive`, `Wrist`, `Slap`,
`Poke`), `puck_boards` (`Body check`, `Light`), `puck_glass`, `puck_post` (`Crossbar`,
`Glancing`), `puck_pad` (`Glove`, `Blocker`), `goal_horn` (`Ship's horn`, `Short blast`),
`buzzer` (`Shot clock`, `Long`), and two arena-organ stings: `organ_charge` (the six-note
"Charge!" call) and `organ_lets_go` (two chords, then two claps).

`crowd` has an indoor `Arena` preset (the cheer near 1 kHz, a short slap of room) and four
inputs for sport: raise `groan` for one "ooohh" of about a second, hold `boo`, hold `chant`
for clap, clap, clap-clap-clap at `chant/bpm`, and hold `goal` for a roar that swells for a
second, holds and takes a few seconds to settle. At 0 they do nothing, and the older presets
are unchanged. All of these were tuned against recordings in
[`tools/reference/hockey`](../tools/reference/hockey).

`wind`'s `Blizzard` is a low storm: its howl sits near 330 Hz and it comes in shoves
(`buffet/level`, `buffet/rate_hz`; 0 on the other presets, which are unchanged), so it stays
full with `hiss/level` at 0. Snow, ice and the Blizzard were tuned against recordings in
[`tools/reference/snow`](../tools/reference/snow).

## SynthStream: sound effects and instruments

### Sound effects

```gdscript
var player := AudioStreamPlayer2D.new()   # 2D/3D spatialization and buses just work
add_child(player)
player.stream = SynthStream.from_preset("Jump", 1234)   # same seed = same sound
player.play()                              # one_shot: fires and finishes like a sample
```

SFX presets: `Pickup`, `Laser`, `Explosion`, `PowerUp`, `Hit`, `Jump`, `Blip`, `Arrow`,
`Shoot`, `Throw`, `Random`.

Or make a `SynthStream` in the inspector, give it a `SynthPatch`, pick `sfx/preset` and
`sfx/seed`, press **Generate from preset + seed** (or **Randomize seed and generate**), and
tweak any parameter. Save the patch as `.tres`.

### Instruments

```gdscript
var stream := SynthStream.new()
stream.patch = load("res://sounds/lead.tres")
stream.one_shot = false                   # stay alive, wait for notes
player.stream = stream
player.play()

var pb := player.get_stream_playback() as SynthStreamPlayback
pb.note_on(60, 0.8)                        # MIDI note, velocity 0..1
pb.note_off(60)
pb.play_note(67, 1.0, 0.25)                # auto-releases after 0.25 s
pb.set_pitch_bend(0.5)                     # -1..1 x patch pitch/bend_range
pb.set_param("filter/cutoff_hz", 2000)     # this playback only
```

Editing a `SynthPatch` resource (inspector or `set_param`) updates every playing stream that
uses it, live. `AudioStreamPlayer.pitch_scale` transposes the synth instead of resampling.

### The synth engine

Per voice: 3 oscillators (sine, triangle, PolyBLEP saw, square and pulse, white and pink
noise) into a state-variable filter (LP, HP, BP, notch) into an amp. Two ADSRs (amp, filter),
one LFO (pitch, cutoff, tremolo, PWM), and sfxr-style modulators: pitch slide and
acceleration, arp jump, vibrato, pulse-width sweep, cutoff sweep. Master FX: drive, bit
crusher, delay, plus a soft limiter so output never exceeds ±1.0. Up to 32 voices, and a
legato mono mode with glide.

Every parameter has a stable name (`"filter/cutoff_hz"`, `"osc1/wave"`...) with a range and
kind, which drives both the inspector and the `set_param` APIs. `SynthPatch.get_param_names()`
lists them.

## JetEngineStream

A continuous, procedural turbine engine, driven from your ship's physics every frame. Whine,
roar, tube resonance, intake hiss, afterburner, wind and damage layers all follow an internal
RPM model with separate spool-up and spool-down inertia.

```gdscript
var engine := AudioStreamPlayer3D.new()               # per ship; distance, and Doppler via pitch_scale
engine.stream = JetEngineStream.from_preset("Racer")  # Racer, Heavy, Turbine, Scramjet
add_child(engine)
engine.play()

func _physics_process(_dt):
    var pb := engine.get_stream_playback() as JetEnginePlayback
    pb.set_state(throttle, boost, speed / max_speed, damage)   # all 0..1
    rpm_gauge.value = pb.get_rpm()                             # idle_rpm .. boost_rpm
```

`JetEnginePatch` exposes 25 parameters (`whine/hz`, `roar/hz`, `tube/feedback`, `spool/up`...)
in the inspector with an **Apply preset** button; save it as `.tres` per ship class. The
`jet` generator in the library is the same engine as a `SoundGenerator`. Audition offline:
`cargo run -p brusverk-core --example render_jet --release -- jet_out` renders an idle, full,
boost and damaged spool-down sequence per preset.

## Class reference

| Class | Base | Purpose |
|---|---|---|
| `SoundGenerator` | `AudioStream` | Properties `generator`, `config_file`, `config`, `preset`, `start_snapped`, and every param of the model. Static: `create(name)`, `from_file(path)`, `get_generator_names()`. Methods: `set_preset`, `get_preset`, `is_one_shot`, `is_native`, `set_start_input`, `get_description`, `get_input_names`, `get_input_default`, `get_param_names`, `get_preset_names`, `set_param`/`get_param`, `get_params_json`/`set_params_json`, `get_error` |
| `SoundGeneratorPlayback` | `AudioStreamPlayback` | `set_input`, `set_inputs`, `get_input_index`, `set_input_index`, `get_input_names`, `set_param`, `load_preset`, `trigger`, `snap`, `get_peak`, `get_rpm`; rooms and walls: `set_room_send`, `set_occlusion`, `set_obstruction`, `set_portal`, `set_wall`, `set_bass_leak`, `set_source_distance`, `set_room` ([rooms](rooms.md)) |
| `SynthPatch` | `Resource` | All synth parameters; properties `sfx/preset`, `sfx/seed`. Static: `from_preset(name, seed)`, `from_json_string(json)`, `get_preset_names()`, `get_param_names()`. Methods: `set_param`/`get_param`, `to_json`, `from_json`, `generate_sfx`, `randomize_sfx`, `mutate(amount, seed)`, `get_length`, `reset` |
| `SynthStream` | `AudioStream` | Properties `patch`, `one_shot`. Static: `from_preset(name, seed)` |
| `SynthStreamPlayback` | `AudioStreamPlayback` | `note_on`, `note_off`, `play_note`, `trigger`, `all_notes_off`, `panic`, `set_pitch_bend`, `set_master_gain`, `set_param`, `set_patch`, `get_active_voices`, `get_peak` |
| `JetEnginePatch` | `Resource` | Engine parameters; property `preset/name`. Static: `from_preset(name)`, `get_preset_names()`, `get_param_names()`. Methods: `apply_preset`, `set_param`/`get_param`, `to_json`, `from_json` |
| `JetEngineStream` | `AudioStream` | Properties `patch`, `initial_throttle`, `start_spooled`. Static: `from_preset(name)` |
| `JetEnginePlayback` | `AudioStreamPlayback` | `set_throttle`, `set_boost`, `set_speed`, `set_damage`, `set_state`, `snap_rpm`, `set_param`, `set_patch`, `set_master_gain`, `get_rpm`, `get_peak` |
| `BrusverkRoom3D`, `BrusverkRoom2D` | `Node3D`, `Node2D` | A room zone: while the listener is inside, sounds with a `room_send` are heard in it ([rooms](rooms.md#class-reference)) |
| `BrusverkOcclusion3D`, `BrusverkOcclusion2D` | `Node3D`, `Node2D` | Raycasts from the listener to its player and sets occlusion, obstruction, portal and distance from the walls it finds |
| `BrusverkAcoustics` | `Object` | Static helpers: set the listener's room by hand, list presets, materials and walls |
| `AudioEffectBrusverkRoom` | `AudioEffect` | The same rooms (and walls) on a bus, for any Godot audio |

Notes:

- `SoundGenerator.set_param` and `set_preset` change the resource and reach every playing copy
  live. `SoundGeneratorPlayback.set_param` and `load_preset` change one playback only.
  Changing `generator`, `config_file` or `config` affects playbacks started afterwards.
- `get_rpm()` on a generator playback is the engine's revs from 0 to 1 (`combustion` and
  `piston`: between idle and max RPM, the scale of the `rpm` input; `jet`: spool fraction;
  model files: their `rpm` signal), or -1 for sounds without revs.
- `get_peak()` is the recent output peak, 0..1, decaying over about 250 ms; handy for meters
  and for lighting effects in time with a sound.
- All playback methods are safe to call from the main thread while audio renders. Changes
  travel to the audio thread through a lock-free queue.

## Using it from Rust

In Rust both tiers are a `Box<dyn Model>`: `generators::create("rain", sr)` or
`GraphModel::from_text(toml, sr)`, then `set_input` and `render_mono` (or `render_stereo`).
Adding a native generator is one `model_params!` table plus a `Generator::block` function.
See [Rust](rust.md).
