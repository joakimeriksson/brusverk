# Rooms, reverb and occlusion

Any Brusverk sound (and, through a bus effect, any Godot sound) can be heard **in a room** and
**through walls**, driven by game state with physical quantities: how big the room is, what it
is made of, how open it is, how far away the source is, what wall stands in the way and how
thick it is, how far a door is open.

What this adds to Godot's own bus reverb and `Area3D` bus overrides:

- **Rooms described physically.** A room is a size, a material (wood, stone, tile, rock,
  foliage...), furnishing and openness. Its reverberation time per octave band, its early
  reflections and the balance between direct and reverberant sound follow from that, the way
  they do in a real room. Ten presets (small room to cathedral, forest, open field) were checked
  against measured impulse responses.
- **Per-source occlusion with real walls.** A wall's transmission loss per octave band comes from
  its material and thickness (6 dB more per doubling, the mass law). Obstruction (a pillar: the
  direct sound is dulled, the room is still heard) is a different thing from occlusion (a wall:
  the source is in another room), and a door ajar lets part of the sound through unfiltered.
- **Controllable from game state, every frame, without clicks.** Moving between rooms of
  different sizes cross-fades; occlusion values glide.
- **A raycasting helper** that finds the walls between the listener and a source by itself and
  reads what they are made of from metadata.
- The same model in Rust and WebAssembly.

- [Godot: rooms in three steps](#godot-rooms-in-three-steps)
- [Walls and the occlusion helper](#walls-and-the-occlusion-helper)
- [Setting it by hand](#setting-it-by-hand)
- [Any Godot audio: the bus effect](#any-godot-audio-the-bus-effect)
- [2D](#2d)
- [Presets, materials and walls](#presets-materials-and-walls)
- [How it works](#how-it-works)
- [How it was tuned](#how-it-was-tuned)
- [Rust](#rust) and [WebAssembly](#webassembly)
- [Cost and real-time rules](#cost-and-real-time-rules)
- [Class reference](#class-reference)

The demo scene `godot/rooms_demo.tscn` has all of it: a walk from an open field into a stone
hall up to a door with music behind it, and a fire behind a pillar. Run it with
`godot --path godot rooms_demo.tscn`; `godot --headless --path godot -s tests/rooms.gd` is its
test (and runs every example on this page).

## Godot: rooms in three steps

1. **Put a `BrusverkRoom3D` where the room is.** It is a box (`size`, centred on the node, moved
   and rotated with it). While the listener is inside, it is the *listener room*. The listener
   is the current `AudioListener3D`, else the current camera, else the node in `listener`.

   ```gdscript
   var hall := BrusverkRoom3D.new()
   hall.set("preset", "Stone hall")
   hall.size = Vector3(18, 9, 28)        # the zone, and (size_is_room) the room's size
   add_child(hall)
   ```

   In the inspector: `preset`, `material` (keep "from preset" or pick one), `size`,
   `size_is_room` (use the box as the room's dimensions, on by default), `furnishing` and
   `openness` (-1 keeps the preset's), `priority` (nested rooms: the higher wins, then the
   smaller), `transition_time` (seconds to cross into it, default 0.6) and `enabled`.

   For the outdoors, put one big `BrusverkRoom3D` with the `Open field` or `Forest` preset and
   `priority = -1` around the level. Outside every room, sounds are dry.

2. **Let the sounds hear the room.** Set `room_send` on the `SoundGenerator` (inspector or code):
   0 is dry (the default), 1 is the physical level, up to 4.

   ```gdscript
   var steps := SoundGenerator.create("footstep")
   steps.set("room_send", 1.0)          # every playback of this stream is heard in rooms
   ```

   UI sounds and music that is not "in the world" stay at 0.

3. **Tell it the distance** (optional). The balance between direct and reverberant sound depends
   on how far away the source is. The occlusion helper below sets it every frame; by hand it is
   `pb.set_source_distance(metres)` (default 3 m). The direct sound is not attenuated by it:
   Godot's 3D players already do that.

## Walls and the occlusion helper

Put a `BrusverkOcclusion3D` under an `AudioStreamPlayer3D`. Every physics frame it casts rays
from the listener to the player against `collision_mask` and sets the player's occlusion,
obstruction, portal and distance:

- **All rays blocked** (with the default `rays = 5`: the line of sight and four around it,
  `spread` metres apart at the source): the source is behind a wall. Occlusion 1.
- **Some blocked**: something stands in the way (a pillar, a corner). Obstruction = the share
  blocked. The direct sound is dulled, the room's sound is not.
- **What the wall is** comes from the collider (or its parent): metadata `brusverk_wall` with a
  wall name, or a group `brusverk_wall_<name>`. Without either it is `default_wall` (drywall).
- **Thickness** is measured along the ray (entry to exit), or set with `brusverk_thickness`
  metadata (metres).
- **Doors**: `brusverk_open` metadata (0 closed .. 1 open) on the door's collider is the open
  share of the path, the *portal*. Animate it with the door.
- Several walls on the path add up: the strongest wall made as thick as all of them together.

```gdscript
var music := AudioStreamPlayer3D.new()
music.stream = SoundGenerator.create("jungle_music")
music.stream.set("room_send", 1.0)
music.add_child(BrusverkOcclusion3D.new())   # collision_mask 1, five rays
add_child(music)
music.play()

# A wall: any collider, tagged with what it is made of.
var wall := StaticBody3D.new()
wall.set_meta("brusverk_wall", "brick")      # or wall.add_to_group("brusverk_wall_brick")
add_child(wall)                              # with its CollisionShape3D
# A door: open it 40 %.
door.set_meta("brusverk_wall", "wood_door")
door.set_meta("brusverk_open", 0.4)
```

`get_occlusion()`, `get_obstruction()`, `get_portal()`, `get_wall()`, `get_thickness()` and
`get_distance()` on the helper show what it found. Properties: `collision_mask`, `rays` (1 or
5), `spread`, `smoothing` (seconds, default 0.08), `listener`, `target` (default: the parent),
`default_wall`, `set_distance`, and `affect_other_streams`: players with a stream that is not a
`SoundGenerator` get Godot's own `attenuation_filter_cutoff_hz` and `volume_db` from the same
wall model instead (a coarser low-pass, but it works for samples too).

## Setting it by hand

Everything the helper does, a game can do itself on the playback, every frame if it likes:

```gdscript
var pb := player.get_stream_playback() as SoundGeneratorPlayback
pb.set_room_send(1.0)              # 0 dry .. 1 physical .. 4
pb.set_wall("concrete", 0.2)       # wall and thickness in metres (0 = typical)
pb.set_occlusion(1.0)              # 0 clear .. 1 fully behind the wall
pb.set_portal(0.5)                 # half the path open: a door ajar
pb.set_obstruction(0.6)            # a pillar in the way
pb.set_bass_leak(0.5)              # loud bass comes through more (default 0.5)
pb.set_source_distance(8.0)        # metres, for the room's balance
pb.set_room("Bathroom")            # this player's own room; "" follows the listener again
```

The listener's room can also be set without zones:

```gdscript
BrusverkAcoustics.set_listener_room("Cathedral")
BrusverkAcoustics.set_listener_room_ex("Stone hall", "wood", Vector3(12, 6, 20), 0.5, 0.0, 1, 1.0)
#                                     preset, material, size, furnishing, openness, priority, transition
print(BrusverkAcoustics.get_listener_room())     # {} outside, else size, material, rt60...
BrusverkAcoustics.clear_listener_room()
```

A manual room is a zone like the others: it wins over zones of a lower `priority` (zones and the
manual room default to 0, and the smaller room wins a tie).

Nothing is allocated, and a playback renders exactly as it did before, until one of these is
first set. A playback that starts behind a wall starts muffled (no glide from clear).

## Any Godot audio: the bus effect

`AudioEffectBrusverkRoom` puts the same room (and optionally a wall) on a bus, for samples,
music and anything else:

```gdscript
var fx := AudioEffectBrusverkRoom.new()     # follows the listener's room by default
fx.distance = 6.0                           # typical distance of the bus's sounds, metres
AudioServer.add_bus_effect(AudioServer.get_bus_index("World"), fx)
```

Properties: `follow_listener` (default on; off uses `preset`), `preset`, `distance`, `wet`
(1 = physical), `dry`, `transition_time`, and `occlusion`, `wall`, `portal` for a whole bus
behind a wall (the party next door). With `follow_listener` the bus is dry outside every room.

Per-source occlusion of samples on one shared bus is not possible (a bus has no sources); use
`BrusverkOcclusion3D` with `affect_other_streams`, or a `SoundGenerator`.

## 2D

`BrusverkRoom2D` is a rectangle (`size` in pixels, centred on the node); `pixels_per_meter`
(default 32) and `height` (metres, default 3) turn it into a room. `BrusverkOcclusion2D` goes
under an `AudioStreamPlayer2D`; it casts 1, 3 or 5 rays against 2D colliders, measures thickness
in metres through `pixels_per_meter`, and reads the same metadata and groups.

```gdscript
var cave := BrusverkRoom2D.new()
cave.set("preset", "Cave")
cave.size = Vector2(640, 320)                # 20 x 10 m at 32 px/m
add_child(cave)
var occ := BrusverkOcclusion2D.new()
$Waterfall.add_child(occ)                    # an AudioStreamPlayer2D
```

## Presets, materials and walls

| Preset | Size (m) | Material | RT60 500 Hz-1 kHz (Eyring) | Rendered T20 | Measured in similar real spaces |
|---|---|---|---:|---:|---|
| `Small room` | 4 x 2.5 x 3.5, furnished | plaster | 0.48 s | 0.51 s | living rooms 0.35, 0.47 s |
| `Wooden cabin` | 5 x 2.6 x 6 | wood | 0.63 s | 0.61 s | |
| `Stone hall` | 18 x 9 x 28 | stone | 2.09 s | 2.04 s | stairwell 2.11 s, parking garage 2.53 s |
| `Cathedral` | 26 x 24 x 65, pews | stone | 4.65 s | 4.53 s | churches and cathedrals 2.86-5.64 s |
| `Cave` | 16 x 8 x 40 | rock | 5.16 s | 4.59 s | caves 4.99, 5.53 s |
| `Forest` | 60 x 20 x 60, 30 % open | foliage | 1.65 s | 1.35 s | forest at 40 m: 1.91 s |
| `Open field` | open | grass | | | only the ground reflects |
| `Corridor` | 2.2 x 2.8 x 25 | plaster | 1.02 s | 0.89 s | office 0.94 s |
| `Bathroom` | 2.5 x 2.4 x 3, towels | tile | 0.59 s | 0.60 s | bathrooms 0.53, 0.61 s |
| `Metal tank` | 3.5 x 3.5 x 8, a hatch | metal | 3.55 s | 3.18 s | |

`BrusverkAcoustics.describe_room(name)` returns these figures (per band too) for a preset.

**Materials** (`BrusverkAcoustics.get_material_names()`): `plaster`, `wood`, `stone`,
`concrete`, `brick`, `tile`, `glass`, `metal`, `carpet`, `cloth`, `rock`, `foliage`, `grass`.
Each has absorption coefficients at 125 Hz-4 kHz from the standard tables and a scattering
coefficient (how diffuse its reflections are).

**Walls** (`BrusverkAcoustics.get_wall_names()`, `get_wall_loss(name, thickness)`), loss in dB:

| Wall | Reference thickness | 125 Hz | 500 Hz | 2 kHz | 4 kHz |
|---|---|---:|---:|---:|---:|
| `cloth` (heavy curtain, tent) | 5 mm | 1 | 3 | 6 | 8 |
| `foliage` (a hedge; grows with depth) | 1 m | 1 | 2 | 5 | 7 |
| `glass` (window pane) | 4 mm | 18 | 26 | 33 | 26 |
| `wood_door` (hollow interior door) | 40 mm | 12 | 18 | 22 | 24 |
| `wood` (timber or log wall) | 100 mm | 24 | 32 | 40 | 42 |
| `drywall` (stud partition) | 100 mm | 17 | 37 | 40 | 42 |
| `brick` (half brick, plastered) | 110 mm | 35 | 42 | 54 | 58 |
| `concrete` | 150 mm | 38 | 50 | 62 | 66 |
| `stone` (castle wall) | 0.5 m | 45 | 56 | 68 | 70 |
| `metal` (steel plate) | 1.5 mm | 16 | 28 | 40 | 44 |

These are typical laboratory transmission losses. A thicker wall loses 6 dB more per doubling
(clamped to a quarter .. 8 times the reference); a hedge's loss grows in proportion to its depth.
Names are forgiving: `door`, `window`, `hedge`, `curtain`, `plasterboard`, `steel`, `rock` work,
and so do `Stone hall`, `stone_hall` and `hall` for presets.

## How it works

**The room** ([`acoustics/room.rs`](../crates/brusverk-core/src/acoustics/room.rs)): for a
shoebox of the room's size, the mean absorption per octave band is the material's (plus
furnishing, and open area absorbing everything), and the reverberation time is Eyring's formula
with air absorption, `T = 0.161 V / (-S ln(1 - a) + 4 m V)`. Eyring rather than Sabine because it
stays right in absorbent rooms and goes to zero outdoors. The critical distance
`rc = 0.057 sqrt(V / T)` is where direct and reverberant sound are equally loud.

**The reverb** ([`acoustics/reverb.rs`](../crates/brusverk-core/src/acoustics/reverb.rs)):

- *Early reflections*: first and second order image sources of the shoebox, for a listener and
  source at head height, each with its delay, its level (spreading and the walls' reflection) and
  its side. An open ceiling or wall reflects nothing; outdoors only the ground does.
- *The tail*: an 8-line feedback delay network (Jot) with a Hadamard mix and an allpass diffuser
  in front. Each line has a three-band gain, `10^(-3 d / T60)` for a line `d` seconds long, so
  bass, mids and treble each decay at the room's reverberation time for that band. Line lengths
  follow the room's mean free path (25 to 60 ms on average), and each is slowly modulated by
  0.6 ms: a static delay network has far fewer resonances than a real room, and they ring as
  pitches; the modulation keeps the tail's spectrum as smooth as a real one (see below).
- *Level*: the reverberant energy relative to the direct sound is `(distance / rc)^2` (diffuse
  field theory), shared between the early reflections and the tail. It is capped so that the
  room adds at most about 5 dB (`MAX_WET_RATIO`); `room_send` scales the whole room.
- *Changing rooms*: a change that keeps the room's size (material, openness, furnishing,
  distance) morphs the network in place. A new size starts a second network that takes the input
  while the first rings out and fades over the transition time. Footsteps you take into the hall
  sound in the hall; the field's last echo dies on its own.

**Walls** ([`acoustics/occlusion.rs`](../crates/brusverk-core/src/acoustics/occlusion.rs)):
the target loss per octave band is the wall's loss times `occlusion` (in dB), combined with the
portal by energy (`open + (1 - open) * through_the_wall`), plus obstruction (3 dB at 125 Hz to
13.5 dB at 4 kHz, the shape of diffraction round an edge). The filter is a gain and six
first-order shelves, one per octave, designed in closed form from the table. It is within 3 dB
of every mass-law wall at every octave centre (5 dB for drywall's steep rise and glass's
coincidence dip). Loud bass gets through more (`bass_leak`: up to 10 dB on the band below
160 Hz as the bass gets loud), which is the "music next door" thump.

The order: the wall is between the source and the listener's room, so the room hears the sound
after the wall; obstruction stands inside the room and shadows only the direct sound.

```
source ──> wall + portal ──┬──> obstruction ──> direct ──┐
                           └──> room (send) ──> reverb ──┴──> out
```

## How it was tuned

Against 16 measured impulse responses released as CC0 on Freesound (bathrooms, living rooms,
an office, a basement, a stairwell, a parking garage, three churches, two cathedrals, two caves
and a forest), measured with `tools/room_measure.py` (ISO 3382 style: octave bands, Schroeder
integration, T20, EDT, C50; downloads are kept out of the repository):

- **Reverberation time.** The presets' sizes, furnishing and materials were set so their Eyring
  RT60 lands in the range measured in real spaces of their kind (table above). Stone, tile and
  rock carry a little bass absorption for the doors, windows and fixtures real rooms have:
  with the bare table values a stone hall booms for 6 s at 125 Hz. The rendered tail decays at
  the room's RT60: T20 of the rendered impulse responses is within 20 % of Eyring at mid
  frequencies for every preset, within 5 % for six of them (the tests in
  `crates/brusverk-core/tests/rooms.rs` hold it to 25 % at 125 Hz and 1 kHz).
- **Clarity.** C50 (early-to-late energy) of the rendered responses at twice the critical
  distance: 5 to 6.5 dB in the bathroom, small room and cabin (measured 4.2 to 8.9 dB), 3.5 to
  4.5 dB in the stone hall, cave and cathedral (measured -3.3 to 6.5 dB).
- **Texture.** A real tail's fine spectrum scatters about 5.6 dB around its smoothed spectrum
  (measured 5.4 to 6.0 dB in the CC0 responses). The first version of the network, unmodulated
  with short lines, measured 11 to 20 dB: it rang. The modulation and the line-length floor
  brought it to 5.8 to 7.1 dB. Echo density 200 ms in is 0.9 to 1.3 (1 is Gaussian), as
  measured (0.8 to 1.1).
- **Walls** were compared with recordings of music through walls (CC0): those fall 8 to 15 dB
  per octave above 250 Hz, steeper than the walls' laboratory loss (4 to 6 dB per octave),
  because loud bass dominates and the receiving room adds its own absorption. Brusverk keeps the
  laboratory loss and raises loud bass (`bass_leak`), rather than invent a steeper wall.
- **Loudness**, in LUFS: a voice gains 4.3 to 5.8 LU in the indoor presets at twice the critical
  distance, 3.4 LU in the forest, and the open field changes it by under 1 LU.

`cargo run -p brusverk-core --release --example render_rooms -- <dir>` renders the impulse
responses, A/B files (four sounds dry, in every preset and behind every wall), a walk from a
field into a stone hall and behind a closing door, and a CPU benchmark.

## Rust

```rust
use brusverk_core::acoustics::{Acoustics, Placed, RoomPreset, SourceParams, Wall};
use brusverk_core::{generators, Model};

// Any model, heard in a room and through a wall.
let mut steps = Placed::new(generators::create("footstep", 48000.0).unwrap());
steps.acoustics_mut().snap(Some(&RoomPreset::StoneHall.settings()));
steps.acoustics_mut().set_params(&SourceParams { room_send: 1.0, distance: 4.0, ..Default::default() });
let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
steps.trigger();
steps.render_stereo(&mut l, &mut r);    // is_finished() waits for the room's tail

// Or process any stereo signal.
let mut fx = Acoustics::new(48000.0);
fx.set_room(&RoomPreset::Cathedral.settings());       // cross-fades from the current room
fx.set_params(&SourceParams { occlusion: 1.0, wall: Wall::Brick, thickness: 0.22, ..Default::default() });
fx.process(&mut l, &mut r);
```

`RoomSettings { size, material, furnishing, openness }` describes any room;
`settings.acoustics()` gives its RT60 per band, critical distance and mean free path. `Room` is
the reverb alone (for a bus: feed it the dry signal, it adds the room); `Occluder` the wall
filter alone. Everything is in `brusverk_core::acoustics`.

## WebAssembly

`acoustics_new(sr)`, `acoustics_set_room_preset(h, index, snap)`,
`acoustics_set_room(h, w, h, d, material, furnishing, openness)`,
`acoustics_set_source(h, occlusion, wall, thickness, portal, obstruction, room_send, distance)`,
`acoustics_set_transition(h, secs)`, `acoustics_process(h, left, right, frames)`,
`acoustics_is_ringing(h)`, `acoustics_free(h)`, and `acoustics_meta_json()` for the preset,
material and wall lists. `tools/wasm_check.mjs` exercises them.

## Cost and real-time rules

- Processing never allocates, locks or blocks (a test counts allocations on the audio path).
  Every parameter is smoothed: occlusion in about 20 ms, room gains in about 80 ms, room sizes
  by cross-fade.
- With rooms and occlusion off, a sound is bit-identical to before: the processor passes the
  samples through untouched. `cargo run -p brusverk-core --release --example hash_all -- models
  --placed` hashes the whole library through it; the hashes equal a plain run.
- Per source on one core (Apple M-series, release build): occlusion 0.1 %, a room 0.35 %,
  room plus occlusion plus obstruction 0.55 %, a room changing size every half second 0.5 %.
- Memory: about 0.5 MB per source with a room (two delay networks for cross-fades), a few
  hundred bytes for occlusion only. In Godot nothing is allocated until a playback first uses
  it. With many sources in the same room, a bus with `AudioEffectBrusverkRoom` is cheaper: one
  room for all of them.

## Class reference

| Class | Base | Purpose |
|---|---|---|
| `BrusverkRoom3D` | `Node3D` | A room zone (box). Properties `preset`, `material`, `size`, `size_is_room`, `furnishing`, `openness`, `priority`, `transition_time`, `listener`, `enabled`. Methods `is_listener_inside()`, `get_room()` |
| `BrusverkRoom2D` | `Node2D` | The same in 2D, plus `pixels_per_meter`, `height` |
| `BrusverkOcclusion3D` | `Node3D` | Raycasting occlusion for its parent player. Properties `collision_mask`, `rays`, `spread`, `smoothing`, `listener`, `target`, `default_wall`, `set_distance`, `affect_other_streams`. Methods `get_occlusion`, `get_obstruction`, `get_portal`, `get_wall`, `get_thickness`, `get_distance` |
| `BrusverkOcclusion2D` | `Node2D` | The same in 2D, plus `pixels_per_meter` |
| `BrusverkAcoustics` | `Object` | Static: `set_listener_room(preset)`, `set_listener_room_ex(...)`, `clear_listener_room()`, `get_listener_room()`, `describe_room(preset)`, `get_room_preset_names()`, `get_material_names()`, `get_wall_names()`, `get_wall_loss(wall, thickness)` |
| `AudioEffectBrusverkRoom` | `AudioEffect` | A room (and wall) on a bus. Properties `follow_listener`, `preset`, `distance`, `wet`, `dry`, `transition_time`, `occlusion`, `wall`, `portal` |
| `SoundGenerator` | `AudioStream` | Property `room_send` |
| `SoundGeneratorPlayback` | `AudioStreamPlayback` | `set_room_send`, `set_occlusion`, `set_obstruction`, `set_portal`, `set_wall(name, thickness)`, `set_bass_leak`, `set_source_distance`, `set_room(preset)`, and getters |
