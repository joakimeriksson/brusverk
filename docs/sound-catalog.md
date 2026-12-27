# Sound catalog

<!-- Generated from the code. Do not edit by hand: change the generators, then run
     cargo run -p brusverk-core --example catalog --release > docs/sound-catalog.md -->

Every sound Brusverk ships, generated from the code. There are **222 native generators** (99 continuous, 123 events) in 20 families, with 1051 presets between them (each counts its `Default`), and **14 model files** in [`models/`](../models/).

To regenerate this page after changing a generator, from the repository root:

```sh
cargo run -p brusverk-core --example catalog --release > docs/sound-catalog.md
```

## How to read it

- Use a generator by its name: `SoundGenerator.create("rain")` in Godot, `generators::create("rain", sample_rate)` in Rust.
  Generator and preset names are matched without regard to case.
- **Continuous** sounds play until stopped and follow their inputs every frame (`pb.set_input`, `pb.set_inputs`).
  Some of them stay silent until you call `pb.trigger()` (`footstep` at each footfall, for example); their descriptions say so.
- **Event** sounds are one-shots: `play()` fires one, it rings out and the player emits `finished`.
  Set their inputs before `play()` with `set_start_input`. `pb.trigger()` fires a running one again.
- **Inputs** are game state, always 0 to 1. The default is in parentheses.
- **Params** are the designer's knobs: inspector properties on a `SoundGenerator`, sliders in the
  [Sound Lab](https://joakimeriksson.github.io/brusverk/lab.html). Presets are named sets of params.

## Families

| Family | Generators | Continuous | Events |
|---|---:|---:|---:|
| [nature](#family-nature) | 13 | 12 | 1 |
| [landscape](#family-landscape) | 11 | 8 | 3 |
| [water](#family-water) | 6 | 5 | 1 |
| [animals](#family-animals) | 30 | 12 | 18 |
| [creatures](#family-creatures) | 7 | 1 | 6 |
| [jungle](#family-jungle) | 5 | 1 | 4 |
| [platformer](#family-platformer) | 13 | 8 | 5 |
| [foley](#family-foley) | 1 | 1 | 0 |
| [materials](#family-materials) | 2 | 1 | 1 |
| [music](#family-music) | 10 | 7 | 3 |
| [ui](#family-ui) | 19 | 0 | 19 |
| [chip](#family-chip) | 2 | 1 | 1 |
| [voice](#family-voice) | 1 | 0 | 1 |
| [machines](#family-machines) | 10 | 8 | 2 |
| [vehicles](#family-vehicles) | 8 | 8 | 0 |
| [sport](#family-sport) | 1 | 1 | 0 |
| [ambient](#family-ambient) | 5 | 5 | 0 |
| [fx](#family-fx) | 35 | 1 | 34 |
| [cozy](#family-cozy) | 20 | 10 | 10 |
| [fantasy](#family-fantasy) | 23 | 9 | 14 |
| **total** | **222** | **99** | **123** |
| [model files](#model-files) | 14 | | |

## Family: nature

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`wind`](#wind) | continuous | 5 | Wind with gusts: howl, rumble, hiss and a whistle through gaps at high strength. |
| [`rain`](#rain) | continuous | 4 | Rain from drizzle to downpour, in the open or under a roof. |
| [`fire`](#fire) | continuous | 5 | Campfire to inferno: roar, hiss, crackle and pops; wind fans the flames. |
| [`stream`](#stream) | continuous | 4 | Running water: trickle, brook or river, built from a swarm of bubbles, a churning wash and splash ticks. |
| [`ocean`](#ocean) | continuous | 3 | Waves on a shore: crash, wash, the hiss of the backwash and a low rumble. |
| [`bird`](#bird) | continuous | 23 | One bird of a real species (blackbird, robin, chaffinch, cuckoo, crow, tawny owl…; macaw, toucan, kookaburra, bellbird, screaming piha, oropendola), singing songs transcribed from field recordings, never the same twice; alarm calls when excited. |
| [`birds`](#birds) | continuous | 6 | Songbirds: a chorus of real species (blackbird, robin, chaffinch, great tit, cuckoo, doves…) singing transcribed songs with variation and pauses; dawn chorus, day, dusk, and owls and nightingales at night. |
| [`insects`](#insects) | continuous | 8 | Crickets at night and cicadas by day; the cricket chirp rate follows the temperature (Dolbear's law). |
| [`frogs`](#frogs) | continuous | 7 | A pond chorus: tree frogs, bullfrogs, chorus frogs, toads and wood frogs calling in bouts and taking turns; coquis and whistling rainforest frogs. |
| [`leaves`](#leaves) | continuous | 5 | Leaves and grass rustling in the wind, swelling with the gusts. |
| [`thunder`](#thunder) | event | 4 | Thunder: a crack and tearing then a long rumble close by, a low rolling swell far away. |
| [`primates`](#primates) | continuous | 5 | Primates from CC0 recordings: a howler monkey troop roaring together, a gibbon pair duetting (the female's accelerating great call), or a chattering monkey troop; alarm screams when excited. |
| [`jungle`](#jungle) | continuous | 4 | A living rainforest through the day: howler monkeys at dawn, macaws, toucans, the screaming piha and bellbirds, the cicada wall in the heat, frogs and katydids at night, rain on the canopy and drips after it. |

### `wind`

*Continuous.* Wind with gusts: howl, rumble, hiss and a whistle through gaps at high strength.

Inputs:

- `strength` (0.4): Breeze to storm
- `gustiness` (0.5): How much the strength wanders by itself

Presets (5): `Default`, `Blizzard`, `Desert`, `Canyon`, `Drafty corridor`

Params (14): `howl/hz`, `howl/resonance`, `howl/level`, `gusts/rate_hz`, `rumble/level`, `hiss/level`, `whistle/hz`, `whistle/level`, `master/gain`, `buffet/level`, `buffet/rate_hz`, `hiss/hz`, `hiss/top_hz`, `howl/overtone`

### `rain`

*Continuous.* Rain from drizzle to downpour, in the open or under a roof.

Inputs:

- `intensity` (0.5): Drizzle to downpour
- `shelter` (0): 0 = open air, 1 = under a roof

Presets (4): `Default`, `Tin roof`, `Forest drizzle`, `Monsoon`

Params (15): `drops/per_second`, `drops/hz`, `drops/resonance`, `drops/spread_octaves`, `drops/level`, `bed/level`, `bed/hz`, `roof/hz`, `roof/level`, `master/gain`, `drops/size_spread`, `splat/level`, `splat/hz`, `drops/wander`, `roof/per_second`

### `fire`

*Continuous.* Campfire to inferno: roar, hiss, crackle and pops; wind fans the flames.

Inputs:

- `intensity` (0.5): Embers to blaze
- `wind` (0): Fans the fire: brighter, faster flutter

Presets (5): `Default`, `Campfire`, `Torch`, `Inferno`, `Fireplace`

Params (10): `crackle/per_second`, `crackle/level`, `crackle/hz`, `crackle/ms`, `crackle/pops`, `roar/level`, `roar/hz`, `roar/flutter`, `hiss/level`, `master/gain`

### `stream`

*Continuous.* Running water: trickle, brook or river, built from a swarm of bubbles, a churning wash and splash ticks.

Inputs:

- `flow` (0.5): Trickle to torrent
- `size` (0.3): Body of water: bigger means deeper, slower bubbles

Presets (4): `Default`, `Dripping cave`, `River`, `Bubbling potion`

Params (15): `bubbles/per_second`, `bubbles/hz`, `bubbles/spread_octaves`, `bubbles/rise`, `bubbles/decay_ms`, `bubbles/level`, `wash/level`, `wash/hz`, `master/gain`, `bubbles/accent`, `wash/churn`, `splash/level`, `splash/per_second`, `splash/hz`, `bubbles/size_law`

### `ocean`

*Continuous.* Waves on a shore: crash, wash, the hiss of the backwash and a low rumble.

Inputs:

- `size` (0.5): Ripples to breakers: bigger waves are slower and louder
- `distance` (0): 0 = at the waterline, 1 = far off (muffled)

Presets (3): `Default`, `Lake shore`, `Storm surf`

Params (12): `waves/period_s`, `waves/background_wash`, `waves/irregularity`, `crash/level`, `crash/hz`, `foam/level`, `rumble/level`, `master/gain`, `crash/low_cut_hz`, `foam/hz`, `backwash/level`, `backwash/pebbles`

### `bird`

*Continuous.* One bird of a real species (blackbird, robin, chaffinch, cuckoo, crow, tawny owl…; macaw, toucan, kookaburra, bellbird, screaming piha, oropendola), singing songs transcribed from field recordings, never the same twice; alarm calls when excited.

Inputs:

- `activity` (0.6): How often it sings: 0 = silent, 0.6 = as recorded, 1 = eager
- `distance` (0.2): 0 = close by, 1 = far away (quieter, duller, more reverb)
- `excitement` (0): 0 = song; towards 1, alarm or excited calls instead

Presets (23): `Default`, `Blackbird`, `Robin`, `Chaffinch`, `Great tit`, `Cuckoo`, `Wood pigeon`, `Collared dove`, `Crow`, `Tawny owl`, `House sparrow`, `Herring gull`, `Nightingale`, `Skylark`, `Woodpecker`, `Tropical whistler`, `Tropical babbler`, `Macaw`, `Toucan`, `Kookaburra`, `Bellbird`, `Screaming piha`, `Oropendola`

Params (10): `bird/species`, `bird/individual`, `song/pitch`, `song/tempo`, `song/variety`, `space/pan`, `space/reverb`, `space/rt60_s`, `space/width`, `master/gain`

### `birds`

*Continuous.* Songbirds: a chorus of real species (blackbird, robin, chaffinch, great tit, cuckoo, doves…) singing transcribed songs with variation and pauses; dawn chorus, day, dusk, and owls and nightingales at night. "Tropical" is a rainforest of macaws, toucans, pihas, bellbirds and oropendolas.

Inputs:

- `activity` (0.5): How many birds sing and how often: none to a full chorus
- `time_of_day` (0.3): 0 = midnight, 0.25 = 06:00 (dawn chorus), 0.5 = noon, 0.75 = 18:00, 1 = midnight. Night brings owls and nightingales

Presets (6): `Default`, `Dawn chorus`, `Garden`, `Meadow`, `Tropical`, `Night woods`

Params (31): `chorus/voices`, `chorus/gaps`, `song/pitch`, `song/tempo`, `song/variety`, `species/blackbird`, `species/robin`, `species/chaffinch`, `species/great_tit`, `species/cuckoo`, `species/wood_pigeon`, `species/collared_dove`, `species/crow`, `species/house_sparrow`, `species/skylark`, `species/herring_gull`, `species/woodpecker`, `species/tropical`, `night/owl`, `night/nightingale`, `space/distance`, `space/reverb`, `space/rt60_s`, `space/width`, `master/gain`, `species/macaw`, `species/toucan`, `species/kookaburra`, `species/bellbird`, `species/screaming_piha`, `species/oropendola`

### `insects`

*Continuous.* Crickets at night and cicadas by day; the cricket chirp rate follows the temperature (Dolbear's law). `tropical/*` adds the rainforest cicada wall (bursting, pulsing and whining cicadas, by day).

Inputs:

- `temperature` (0.5): 0 = 10 C (slow, faltering) .. 1 = 35 C; Celsius = 10 + 25 x. Chirps per minute = 7.2 C - 32
- `density` (0.6): How many insects: a few to a whole field
- `daylight` (0): 0 = night (crickets), 1 = hot day (cicadas take over)

Presets (8): `Default`, `Tree crickets`, `Katydids`, `Cicada summer`, `Lone cricket`, `Rainforest day`, `Asian rainforest`, `Rainforest night`

Params (21): `cricket/hz`, `cricket/count`, `cricket/pulses`, `cricket/pulse_ms`, `cricket/rate_scale`, `cricket/sync`, `cricket/level`, `chorus/level`, `cicada/level`, `cicada/hz`, `cicada/buzz_hz`, `cicada/swell_s`, `space/distance`, `space/width`, `master/gain`, `tropical/level`, `tropical/count`, `tropical/burst`, `tropical/pulse`, `tropical/whine`, `tropical/wall`

### `frogs`

*Continuous.* A pond chorus: tree frogs, bullfrogs, chorus frogs, toads and wood frogs calling in bouts and taking turns; coquis and whistling rainforest frogs.

Inputs:

- `activity` (0.6): Silent pond to full chorus
- `temperature` (0.5): Cold and slow to warm and fast (calls and pulses speed up)

Presets (7): `Default`, `Tree frogs`, `Bullfrogs`, `Spring marsh`, `Toads`, `Coqui`, `Rainforest`

Params (16): `chorus/frogs`, `species/treefrog`, `species/bullfrog`, `species/chorus_frog`, `species/toad`, `species/woodfrog`, `throat/scale`, `throat/resonance`, `chorus/turn_taking`, `space/distance`, `space/reverb`, `space/width`, `master/gain`, `species/coqui`, `species/tink_frog`, `species/whistle_frog`

### `leaves`

*Continuous.* Leaves and grass rustling in the wind, swelling with the gusts. Same inputs as `wind`, to pair with it.

Inputs:

- `strength` (0.4): Still air to storm (the wind's strength)
- `gustiness` (0.5): How much the strength wanders by itself

Presets (5): `Default`, `Aspen`, `Dry autumn`, `Tall grass`, `Pine forest`

Params (13): `rustle/level`, `rustle/hz`, `rustle/grain_ms`, `rustle/crispness`, `rustle/threshold`, `canopy/level`, `canopy/hz`, `flutter/level`, `flutter/rate_hz`, `grass/level`, `gusts/rate_hz`, `space/width`, `master/gain`

### `thunder`

*Event.* Thunder: a crack and tearing then a long rumble close by, a low rolling swell far away. Every strike differs.

Inputs:

- `power` (1): A small strike to a huge one: level, length and depth
- `distance` (0.3): 0 = overhead (about 300 m: a crack, then rumble), 0.5 = about 2 km, 1 = about 15 km (a low roll, no crack)

Presets (4): `Default`, `Overhead`, `Rolling`, `Heat lightning`

Params (9): `crack/level`, `crack/strokes`, `rumble/level`, `rumble/hz`, `rumble/length_s`, `rumble/roll`, `shape/variation`, `space/width`, `master/gain`

### `primates`

*Continuous.* Primates from CC0 recordings: a howler monkey troop roaring together, a gibbon pair duetting (the female's accelerating great call), or a chattering monkey troop; alarm screams when excited.

Inputs:

- `activity` (0.6): How often they call: 0 = silent, 0.6 = as recorded, 1 = constantly
- `excitement` (0): 0 = calm; towards 1, alarm calls (excited roars, screams)

Presets (5): `Default`, `Howler monkeys`, `Howlers far`, `Gibbons`, `Monkey troop`

Params (11): `troop/kind`, `troop/size`, `troop/contagion`, `song/pitch`, `song/tempo`, `song/variety`, `space/distance`, `space/reverb`, `space/rt60_s`, `space/width`, `master/gain`

### `jungle`

*Continuous.* A living rainforest through the day: howler monkeys at dawn, macaws, toucans, the screaming piha and bellbirds, the cicada wall in the heat, frogs and katydids at night, rain on the canopy and drips after it. Built from the birds, primates, insects, frogs and rain generators.

Inputs:

- `time_of_day` (0.25): 0 = midnight, 0.25 = 06:00 (dawn: howlers, birds), 0.5 = noon (cicadas), 0.77 = 18:30 (dusk cicadas, frogs), 1 = midnight
- `rain` (0): 0 = dry, 1 = downpour; the canopy keeps dripping for `canopy/dry_s` after
- `density` (0.6): How many animals: a thin forest to a teeming one

Presets (4): `Default`, `Amazon`, `Asia-Pacific`, `Island night`

Params (14): `jungle/region`, `mix/birds`, `mix/howlers`, `mix/gibbons`, `mix/monkeys`, `mix/insects`, `mix/frogs`, `frogs/coqui`, `mix/rain`, `canopy/drip`, `canopy/dry_s`, `space/distance`, `space/width`, `master/gain`

## Family: landscape

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`waterfall`](#waterfall) | continuous | 4 | A waterfall from a garden cascade to a huge falls, heard from in the spray to far off: a shaped roar with slow surges, low thumps, splashes and the plunge pool's bubbles. |
| [`cave`](#cave) | continuous | 4 | A cave from a grotto to a cathedral cavern: a deep room tone, drips near and far with long echoes, pebbles falling, the moan of air at the entrance, and a long reverb that grows with the cave. |
| [`lake_ice`](#lake_ice) | continuous | 4 | A frozen lake singing: cracks heard as falling 'pews' (dispersion in the ice sheet), snaps close by and deep booms. |
| [`glacier`](#glacier) | continuous | 3 | A glacier or an iceberg: creaks, deep groans and cracks of ice under strain, the fizz of melting ice, and on trigger() a calving (cracks, collapse, wave). |
| [`icicle`](#icicle) | event | 3 | An icicle snapping off and shattering: a snap, the fall, then glassy ringing shards. |
| [`lava`](#lava) | continuous | 4 | Lava: a gas rush, thick bubbles blooping up and bursting, spatter, the crackle of cooling crust, steam vents and a deep rumble. |
| [`eruption`](#eruption) | event | 3 | A volcanic eruption (Strombolian burst): a blast, the roar of the gas jet dying over seconds, and bombs of lava landing around. |
| [`desert`](#desert) | continuous | 4 | A desert: a gusting hiss of sand grains carried by the wind (pair it with wind's Desert preset), sand sliding down a dune, and the low hum of a singing dune. |
| [`swamp`](#swamp) | continuous | 4 | A swamp or bog: marsh gas bubbling up (blubs in water, slow gloopy bloops in mud), mud squelching and a faint still-air drone. |
| [`geyser`](#geyser) | continuous | 3 | A geyser: the hot pool boiling, and eruptions of surging, chuffing water jets raining back down, with steam. |
| [`rockslide`](#rockslide) | event | 4 | A rockslide or avalanche: impacts of rocks with power-law sizes, the grind of gravel and the rumble of the moving mass, building, running and dying away. |

### `waterfall`

*Continuous.* A waterfall from a garden cascade to a huge falls, heard from in the spray to far off: a shaped roar with slow surges, low thumps, splashes and the plunge pool's bubbles.

Inputs:

- `size` (0.5): 0 a garden cascade (bright, splashy) .. 0.5 a forest falls .. 1 a huge falls (low, dense, thundering)
- `distance` (0.2): 0 in the spray .. 1 far off (a low rumble through the trees)

Presets (4): `Default`, `Garden cascade`, `Plunge falls`, `Rapids cascade`

Params (11): `roar/low_hz`, `roar/level`, `roar/surge`, `thump/level`, `thump/per_second`, `splash/level`, `splash/per_second`, `pool/bubbles`, `spray/level`, `space/width`, `master/gain`

### `cave`

*Continuous.* A cave from a grotto to a cathedral cavern: a deep room tone, drips near and far with long echoes, pebbles falling, the moan of air at the entrance, and a long reverb that grows with the cave. trigger() knocks a stone loose.

Inputs:

- `size` (0.5): 0 a small cave (1.4 s tail) .. 1 a cathedral cavern (7 s tail, distinct echoes)
- `drips` (0.4): 0 dry .. 1 dripping everywhere
- `wind` (0.3): Air moving at the entrance: 0 still .. 1 a moaning draught

Presets (4): `Default`, `Grotto`, `Cathedral cavern`, `Mine shaft`

Params (15): `room/tone`, `room/tone_hz`, `space/reverb`, `space/rt60_small_s`, `space/rt60_big_s`, `space/damping`, `space/echo`, `drips/level`, `drips/bubble_mm`, `pebbles/level`, `pebbles/per_minute`, `entrance/moan`, `entrance/hz`, `space/width`, `master/gain`

### `lake_ice`

*Continuous.* A frozen lake singing: cracks heard as falling 'pews' (dispersion in the ice sheet), snaps close by and deep booms. trigger() cracks the ice once at the current distance (a step on thin ice).

Inputs:

- `activity` (0.4): 0 still (cracks only on trigger) .. 1 the lake sings: bursts of cracks and booms
- `distance` (0.4): Where the cracks are: 0 underfoot (snaps, fast sweeps) .. 1 across the lake (slow, low pews)

Presets (4): `Default`, `Thin ice`, `Thick lake ice`, `Singing lake`

Params (12): `crack/top_hz`, `crack/low_hz`, `crack/sweep_ms`, `crack/dispersion`, `crack/ring`, `crack/echoes`, `crack/cluster`, `snap/level`, `boom/level`, `boom/hz`, `space/width`, `master/gain`

### `glacier`

*Continuous.* A glacier or an iceberg: creaks, deep groans and cracks of ice under strain, the fizz of melting ice, and on trigger() a calving (cracks, collapse, wave).

Inputs:

- `stress` (0.4): 0 at rest .. 1 restless: creaks, groans and cracks come often and loud
- `melt` (0.3): 0 frozen .. 1 melting into water: the fizz of tiny air bubbles bursting free
- `distance` (0.2): 0 on the ice .. 1 far across the fjord

Presets (3): `Default`, `Iceberg`, `Ice cave`

Params (11): `groan/hz`, `groan/level`, `creak/hz`, `creak/level`, `strain/events_per_second`, `crack/level`, `melt/fizz`, `melt/pops_per_second`, `calving/level`, `space/width`, `master/gain`

### `icicle`

*Event.* An icicle snapping off and shattering: a snap, the fall, then glassy ringing shards.

Inputs:

- `power` (1): A small tink .. a big icicle smashing
- `distance` (0): 0 at the listener .. 1 far off (duller, quieter)
- `size` (0.5): 0 a finger of ice (high, short) .. 1 a huge icicle (low, long)

Presets (3): `Default`, `Tinkle`, `Big icicle`

Params (8): `ice/hz`, `ice/ring`, `fall/height_m`, `shatter/pieces`, `shatter/crunch`, `shape/variation`, `space/width`, `master/gain`

### `lava`

*Continuous.* Lava: a gas rush, thick bubbles blooping up and bursting, spatter, the crackle of cooling crust, steam vents and a deep rumble.

Inputs:

- `activity` (0.5): 0 a sluggish crusted flow .. 1 a churning lava lake: more and bigger bloops, spatter, vents
- `crust` (0.3): 0 molten .. 1 a cooling crust: crackles and glassy tinks
- `distance` (0.2): 0 at the edge .. 1 far off (a low rumble)

Presets (4): `Default`, `Lava lake`, `Cooling flow`, `Mud pot`

Params (16): `bed/level`, `bed/hz`, `bloop/level`, `bloop/per_second`, `bloop/hz`, `bloop/time_s`, `bloop/rise`, `spatter/level`, `crust/crackle`, `crust/per_second`, `steam/hiss`, `steam/vents`, `steam/vents_per_second`, `rumble/level`, `space/width`, `master/gain`

### `eruption`

*Event.* A volcanic eruption (Strombolian burst): a blast, the roar of the gas jet dying over seconds, and bombs of lava landing around.

Inputs:

- `power` (1): A puff .. a big burst: level, length, depth and how many bombs
- `distance` (0.3): 0 at the crater rim .. 0.5 at the foot of the cone .. 1 across the valley (a deep rumble)

Presets (3): `Default`, `Small burst`, `Big blast`

Params (10): `blast/level`, `roar/level`, `roar/length_s`, `roar/hz`, `ejecta/level`, `ejecta/count`, `rumble/level`, `shape/variation`, `space/width`, `master/gain`

### `desert`

*Continuous.* A desert: a gusting hiss of sand grains carried by the wind (pair it with wind's Desert preset), sand sliding down a dune, and the low hum of a singing dune.

Inputs:

- `wind` (0.5): The wind over the sand: below ~0.15 no sand moves, then a hiss that swells with every gust
- `slide` (0): Sand sliding down a dune face: 0 none .. 1 an avalanche (a rush and a low rumble)
- `boom` (0): 0 a quiet dune .. 1 a booming (singing) dune: while sand slides it hums near 74 Hz

Presets (4): `Default`, `Sandstorm`, `Dune crest`, `Booming dune`

Params (13): `sand/level`, `sand/low_hz`, `sand/high_hz`, `sand/grains`, `sand/gusts_hz`, `sand/threshold`, `slide/level`, `slide/hz`, `boom/level`, `boom/hz`, `boom/wander`, `space/width`, `master/gain`

### `swamp`

*Continuous.* A swamp or bog: marsh gas bubbling up (blubs in water, slow gloopy bloops in mud), mud squelching and a faint still-air drone. trigger() pulls a foot out of the mud (suck and plop).

Inputs:

- `bubbling` (0.5): 0 still .. 1 seething with gas
- `mud` (0.6): 0 boggy water (blubs) .. 1 thick mud (slow, low, gloopy bloops)
- `distance` (0.1): 0 at your feet .. 1 across the marsh

Presets (4): `Default`, `Peat bog`, `Marsh water`, `Mud flats`

Params (12): `gas/level`, `gas/strings_per_second`, `gas/bubbles_per_string`, `mud/hz`, `mud/time_s`, `mud/rise`, `water/bubble_mm`, `squelch/level`, `squelch/per_second`, `air/drone`, `space/width`, `master/gain`

### `geyser`

*Continuous.* A geyser: the hot pool boiling, and eruptions of surging, chuffing water jets raining back down, with steam. trigger() starts an eruption now.

Inputs:

- `activity` (0.3): 0 a quiet hot pool (eruptions only on trigger) .. 1 erupting again and again
- `distance` (0.2): 0 at the rim .. 1 across the basin

Presets (3): `Default`, `Hot spring`, `Great geyser`

Params (11): `pool/level`, `pool/bubbles_per_second`, `jet/level`, `jet/surges`, `jet/surge_s`, `jet/chuff`, `rain/level`, `steam/level`, `cycle/interval_s`, `space/width`, `master/gain`

### `rockslide`

*Event.* A rockslide or avalanche: impacts of rocks with power-law sizes, the grind of gravel and the rumble of the moving mass, building, running and dying away.

Inputs:

- `power` (1): A trickle of stones .. a whole slope coming down: level, density, length
- `distance` (0.3): 0 right beside it .. 1 across the valley (a dull roar)
- `size` (0.5): 0 gravel and pebbles .. 1 house-sized blocks (lower, longer)

Presets (4): `Default`, `Scree trickle`, `Snow avalanche`, `Landslide`

Params (11): `slide/length_s`, `rocks/per_second`, `rocks/size_skew`, `rocks/hz`, `rocks/level`, `gravel/level`, `rumble/level`, `rumble/hz`, `shape/variation`, `space/width`, `master/gain`

## Family: water

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`splash`](#splash) | event | 5 | Something entering water: a pebble's plip, a stone's plop, a dive, a belly flop, a big object. |
| [`swim`](#swim) | continuous | 5 | A swimmer: hand entries, the pull, drips off the arm and the kick (crawl, breaststroke or dog paddle), or treading water. |
| [`boat`](#boat) | continuous | 5 | A small boat on the water: waves slapping the hull (faster into the waves), the bow wash rising with speed, a wooden hull creaking, and oar strokes. |
| [`underwater`](#underwater) | continuous | 4 | The world under the surface: a dark rumble, your breath bubbling up, the swirl of moving, far clicks. |
| [`drip`](#drip) | continuous | 5 | Drips and leaks, from a slow drip to a fast leak: a click, a bubble's ping into water and the rebound drop. |
| [`pour`](#pour) | continuous | 4 | Pouring into a glass, a bottle or a bucket: the stream's splash and bubbles, and the vessel ringing higher as it fills. |

### `splash`

*Event.* Something entering water: a pebble's plip, a stone's plop, a dive, a belly flop, a big object. An entry crack, the deep bubble of the cavity, the rush of water thrown up and falling back, small bubbles and droplets.

Inputs:

- `power` (1): Entry speed: dropped gently .. thrown or jumped from high up
- `distance` (0): 0 = at the listener, 1 = far off (duller, quieter)
- `size` (0.35): 0 a pebble, 0.35 a stone, 0.6 a person, 1 a huge object: lower, longer, more water thrown up
- `flat` (0.2): How it meets the water: 0 clean (a dive, a pointed stone: a deep bloop) .. 1 flat (a belly flop: a slap)

Presets (5): `Default`, `Bright`, `Deep`, `Indoor pool`, `Cartoon`

Params (11): `crack/level`, `bloop/level`, `body/level`, `bubbles/level`, `droplets/level`, `shape/brightness`, `shape/pitch_semitones`, `shape/variation`, `space/amount`, `space/tail`, `master/gain`

### `swim`

*Continuous.* A swimmer: hand entries, the pull, drips off the arm and the kick (crawl, breaststroke or dog paddle), or treading water. Strokes by themselves at pace, or trigger() one per stroke from the animation.

Inputs:

- `pace` (0): 0: strokes only on trigger(). Above 0 the swimmer strokes by itself, pace x 2 arm strokes per second (0.5 cruising, 1 sprinting)
- `effort` (0.5): 0 gentle and quiet .. 1 thrashing: louder entries, more spray, a harder kick
- `tread` (0): 0 swimming .. 1 treading water in place: slow sculls and lapping instead of strokes

Presets (5): `Default`, `Breaststroke`, `Dog paddle`, `Indoor pool`, `Lake, far`

Params (10): `stroke/style`, `stroke/entry`, `stroke/pull`, `stroke/drips`, `kick/level`, `kick/per_stroke`, `tread/level`, `stroke/variation`, `space/amount`, `master/gain`

### `boat`

*Continuous.* A small boat on the water: waves slapping the hull (faster into the waves), the bow wash rising with speed, a wooden hull creaking, and oar strokes. Layer `combustion` for an outboard.

Inputs:

- `speed` (0): 0 drifting .. 1 full speed: the wash rises, and the boat meets the waves more often and harder
- `waves` (0.4): 0 a flat calm .. 1 choppy: how hard and how many waves slap the hull
- `row` (0): 0 no rowing; above 0 the oars stroke by themselves, harder and quicker as it rises

Presets (5): `Default`, `Canoe`, `Sailboat`, `Motorboat hull`, `Moored`

Params (12): `hull/hz`, `hull/size`, `slap/level`, `slap/waves_per_second`, `wash/level`, `wash/hz`, `lap/level`, `creak/level`, `creak/hz`, `oars/level`, `oars/strokes_per_second`, `master/gain`

### `underwater`

*Continuous.* The world under the surface: a dark rumble, your breath bubbling up, the swirl of moving, far clicks. submerge 0 is the head just above the water (lapping at the ears); crossing 0.5 plunges in or breaks the surface.

Inputs:

- `submerge` (1): 0 head above the surface .. 1 under: drive it from the camera's depth; it darkens through 0.35-0.65
- `breath` (0.3): Breathing out: 0 holding your breath .. 1 bursts of bubbles every breath/period_s, more and bigger
- `motion` (0.3): 0 floating still .. 1 swimming hard: the water rushing past the ears

Presets (4): `Default`, `Sea`, `Pool`, `Deep`

Params (10): `rumble/level`, `rumble/hz`, `breath/level`, `breath/period_s`, `motion/level`, `clicks/per_second`, `clicks/level`, `surface/level`, `plunge/level`, `master/gain`

### `drip`

*Continuous.* Drips and leaks, from a slow drip to a fast leak: a click, a bubble's ping into water and the rebound drop. Leave rate at 0 and trigger() one drop per drip, or set rate.

Inputs:

- `rate` (0.3): 0: drops only on trigger(). Above 0: one every 5 s at 0.01 up to 20 a second at 1 (evenly in octaves)
- `size` (0.5): Drop size: 0 fine (higher, softer) .. 1 fat (lower, louder)
- `pool` (1): Where it lands: 0 a hard wet floor (a tick) .. 1 standing water (a plink)

Presets (5): `Default`, `Leaky tap`, `Cave`, `Bucket`, `Ceiling leak`

Params (9): `drops/bubble_mm`, `drops/regularity`, `drops/ring`, `drops/bubble_chance`, `drops/rebound`, `drops/click`, `space/amount`, `space/tail`, `master/gain`

### `pour`

*Continuous.* Pouring into a glass, a bottle or a bucket: the stream's splash and bubbles, and the vessel ringing higher as it fills.

Inputs:

- `flow` (0.6): 0 stopped .. 1 a thick gush
- `fill` (0): How full the vessel is, 0 empty .. 1 brim: its pitch rises as it fills

Presets (4): `Default`, `Glass`, `Jug`, `Bucket`

Params (9): `vessel/empty_hz`, `vessel/rise`, `vessel/neck`, `vessel/resonance`, `vessel/level`, `stream/splash`, `stream/bubbles`, `stream/bubble_mm`, `master/gain`

## Family: animals

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`wolf_howl`](#wolf_howl) | event | 6 | A wolf's howl, transcribed from CC0 recordings: a lone wolf's 5..9 s howls (a scoop up and a long hold, an early peak and a slow fall, a rise that sinks away) or, excited, a pack voice's short howl with breaks, then yips. |
| [`wolf_yip`](#wolf_yip) | event | 6 | A wolf's yips (quick 0.1 s arches, 4..5 a second, as measured in a pack chorus) or, with `bark`, gruff barks. |
| [`wolf_pack`](#wolf_pack) | continuous | 5 | A wolf pack at night: up to eight wolves a few semitones apart, at their own distances, joining a chorus one by one (the leader's long howl first, then shorter howls that break and yodel). |
| [`horse`](#horse) | continuous | 6 | A horse's hooves, by gait: `speed` picks walk (4-beat), trot (2-beat), canter (3-beat) or gallop (4-beat) and the stride's length, with each gait's measured rhythm; `surface` as `footstep` (gravel, grass, dirt, a wooden bridge, cobblestone, snow, metal, water, mud); `load` for a rider or a pack. |
| [`horse_whinny`](#horse_whinny) | event | 5 | A horse's whinny (neigh), transcribed: a high start falling ~10 semitones over 1.5 s with a deep 8 Hz vibrato, a second pure voice at 1.3..2 kHz in its first third (horses whinny with two fundamentals), and low pulses at the end. |
| [`horse_snort`](#horse_snort) | event | 5 | A horse's snort: a burst of breath through fluttering nostrils (30..40 Hz), mid-range; excited, two. |
| [`horse_blow`](#horse_blow) | event | 5 | A horse blowing out through its lips: a low breathy 'brrr' with the lips buzzing at about 40 Hz. |
| [`insect_buzz`](#insect_buzz) | continuous | 8 | A flying insect: honeybee (235 Hz wingbeat), bumblebee (140), housefly (192), mosquito (a thin 420 Hz whine) or dragonfly (32 Hz wing clatter), with the measured harmonics and pitch wander. |
| [`insect_swarm`](#insect_swarm) | continuous | 5 | A swarm: up to 32 insects of one species (bees by default), each a little detuned (honeybees in a swarm spread over 250..295 Hz), circling a centre at `distance`; `density` sets how many fly, `agitation` raises their wingbeat. |
| [`bat_colony`](#bat_colony) | continuous | 5 | Bats in a cave: the colony's audible social squeaks (20..50 ms sweeps at 7..13 kHz, in bouts of 8..12 a second, each bat its own pitch; many blur into a wash) and wing flutter passing by (10..11 flaps a second, soft and low), in a cave. |
| [`snake`](#snake) | continuous | 5 | A snake: a rattlesnake's rattle (a train of segment-clatter bursts at `rattle/hz`, 50..60 for a warm diamondback, slower and softer as `rattle` falls) and a hiss (breath through two broad resonances near 2.7 and 10 kHz, in held breaths). |
| [`elephant_trumpet`](#elephant_trumpet) | event | 4 | An elephant's trumpet, transcribed: about a second at 650..870 Hz, rising 3..4 semitones and holding, brassy and rough, breaking down at the end; then a low rumble. |
| [`whale_song`](#whale_song) | continuous | 3 | A humpback whale singing, heard underwater: transcribed units (moans that fall at the end, low moans, whoops up ten semitones, cries that drop away, zigzag squeals at 2..3 kHz, pulsed groans) in phrases that repeat as themes, in a long dark reverb. |
| [`hyena_whoop`](#hyena_whoop) | event | 3 | A spotted hyena: a bout of rising whoops ('whoo-OOP', 2..4 s apart) with the timbre of a transcribed moan; excited, the giggle (a run of short noisy arches, 3..5 a second) and a falling moan. |
| [`dog_bark`](#dog_bark) | event | 6 | A dog barking, transcribed from CC0 recordings: barks of 0.2 s with an arched pitch, rough and breathy, in bouts whose length and spacing follow the dog's size (small dogs yap singly, big dogs woof in runs) and excitement. |
| [`dog_whine`](#dog_whine) | event | 6 | A dog whining, transcribed: a nearly pure tone falling 6..10 semitones and swelling with a slow wobble, or a few short whimpering swoops. |
| [`dog_pant`](#dog_pant) | continuous | 5 | A dog panting, measured on recordings: out- and in-breaths alternating, 4.5 strokes a second when calm and heavy up to 10 when hot or after a run; the out-breath ramps up and cuts off, the in-breath decays. |
| [`dog_growl`](#dog_growl) | continuous | 5 | A dog growling, measured on recordings: a soft growl is a rattle of pulses at about 19 a second, no pitch, formants at 200 and 500 Hz, held through each out-breath with short in-breaths; angrier, it gains a voice under the rattle, brighter and louder (a snarl). |
| [`cat_meow`](#cat_meow) | event | 5 | A cat meowing, transcribed: the formants sweep as the mouth opens and closes ("i-a-ow"), the pitch rises and falls with a 6 Hz vibrato; short and falling when polite, long and rising when demanding. |
| [`cat_purr`](#cat_purr) | continuous | 4 | A cat purring, measured on recordings: pulses at 25..27 a second, in alternating breaths (a louder one of 0.4..0.8 s, a softer one of 0.3..0.5 s) split by short dips. |
| [`cat_hiss`](#cat_hiss) | event | 5 | A cat hissing: air through bared teeth, centred near 6 kHz, a slow swell; angry, a spit first. |
| [`rooster`](#rooster) | event | 5 | A rooster's crow, transcribed: "cock", a gap, "a-doo", a held "dle-doooo" that turns rough and chaotic, and a clean falling "ooo", with a wide 5 Hz vibrato. |
| [`cow_moo`](#cow_moo) | event | 5 | A cow mooing, transcribed: a glide up 8 semitones into a held note with vibrato and tremolo, the mouth opening from "mm" to "ooo", a falling end; or a bawl that jumps up an octave. |
| [`sheep_bleat`](#sheep_bleat) | event | 5 | A sheep bleating, transcribed: a steady nasal "baa" with a 6 Hz vibrato and shallow tremolo, falling at the end; lambs quaver more. |
| [`goat_bleat`](#goat_bleat) | event | 5 | A goat bleating, transcribed: the fast, deep tremolo of "meh-eh-eh" (10..13 Hz, ±4..8 dB), the pitch jumping with each pulse. |
| [`pig_grunt`](#pig_grunt) | event | 5 | A pig grunting, transcribed: creaky nasal grunts (pulses at 50..60 Hz, formants 185, 650 and 1050 Hz) about two a second, or a rough squeal. |
| [`duck_quack`](#duck_quack) | event | 5 | A duck quacking, transcribed: short nasal quacks (one strong formant near 1.5 kHz), about four a second in a run that starts loud and fades. |
| [`chicken_flock`](#chicken_flock) | continuous | 5 | Hens in a yard, transcribed: each clucks in runs of three to six (about five a second, the second harmonic ringing), and now and then a run ends in a rising "BAGAWK" (more with `mood`). |
| [`herd`](#herd) | continuous | 7 | A field of farm animals (sheep, goats, cows, ducks or pigs by `herd/kind`), each calling now and then from its own place and distance, with the transcribed calls of the single-animal events. |
| [`animal_call`](#animal_call) | event | 15 | Calls of real animals, one-shot by `call/type`: a howler troop, a macaw's scream, squabbling bats, a big cat's roar, growl, snarl and saw, a boar's grunt, roar and squeal, a snake's hiss and strike, an alligator's bellow. |

### `wolf_howl`

*Event.* A wolf's howl, transcribed from CC0 recordings: a lone wolf's 5..9 s howls (a scoop up and a long hold, an early peak and a slow fall, a rise that sinks away) or, excited, a pack voice's short howl with breaks, then yips. Smooth contours with the measured wobble and harmonics; a valley echo.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `pitch` (0.5): 0 a big low wolf (-6 st) .. 0.5 as the preset .. 1 a pup (+7 st)
- `excitement` (0.3): 0..0.5 a lone wolf's long howl; above 0.5 a short chorus howl with breaks, and above 0.6 yips after it

Presets (6): `Default`, `Lone wolf`, `Close`, `Young wolf`, `Coyote`, `Dire wolf`

Params (7): `voice/pitch_hz`, `voice/brightness`, `voice/wobble`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `wolf_yip`

*Event.* A wolf's yips (quick 0.1 s arches, 4..5 a second, as measured in a pack chorus) or, with `bark`, gruff barks. `excitement` sets how many.

Inputs:

- `power` (1): A soft call .. full voice
- `distance` (0): 0 = right here, 1 = far off
- `pitch` (0.5): 0 a big low wolf .. 1 a pup
- `excitement` (0.5): 0 one call .. 1 a bout of eight
- `bark` (0): 0 yips .. 1 barks

Presets (6): `Default`, `Lone wolf`, `Close`, `Young wolf`, `Coyote`, `Dire wolf`

Params (7): `voice/pitch_hz`, `voice/brightness`, `voice/wobble`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `wolf_pack`

*Continuous.* A wolf pack at night: up to eight wolves a few semitones apart, at their own distances, joining a chorus one by one (the leader's long howl first, then shorter howls that break and yodel). `chorus` sets how many howl, `excitement` adds yips and barks. Stereo.

Inputs:

- `chorus` (0.6): 0 silent .. a lone howl now and then .. 1 the whole pack howling
- `excitement` (0.3): 0 mournful long howls .. 1 short broken howls, yips and barks
- `distance` (0.3): 0 among the pack .. 1 across the valley

Presets (5): `Default`, `Small pack`, `Big pack`, `Coyotes`, `Valley`

Params (9): `pack/size`, `pack/spread_semitones`, `voice/pitch_hz`, `voice/brightness`, `voice/wobble`, `shape/length`, `space/width`, `space/room`, `master/gain`

### `horse`

*Continuous.* A horse's hooves, by gait: `speed` picks walk (4-beat), trot (2-beat), canter (3-beat) or gallop (4-beat) and the stride's length, with each gait's measured rhythm; `surface` as `footstep` (gravel, grass, dirt, a wooden bridge, cobblestone, snow, metal, water, mud); `load` for a rider or a pack. Breath on every canter and gallop stride; a saddle creak with a rider.

Inputs:

- `speed` (0.15): 0 standing, 0.03..0.25 walk, 0.25..0.5 trot, 0.5..0.75 canter, 0.75..1 gallop (and faster strides within each)
- `surface` (0.2): Ground, index / 10 as `footstep`: 0 gravel, 0.1 grass, 0.2 dirt, 0.3 wood (bridge), 0.4 stone (cobbles), 0.5 snow, 0.6 metal, 0.7 water, 0.8 mud
- `load` (0.5): 0 a loose horse, 0.5 with a rider, 1 heavily loaded: heavier, lower hooves
- `gait` (0): 0 automatic from speed; else force a gait: 0.25 walk, 0.5 trot, 0.75 canter, 1 gallop
- `distance` (0): 0 right here, 1 far off

Presets (6): `Default`, `Pony`, `Draft horse`, `Unshod`, `Courtyard`, `Distant`

Params (8): `body/size`, `hoof/shod`, `hoof/brightness`, `hoof/variation`, `breath/level`, `tack/level`, `space/room`, `master/gain`

### `horse_whinny`

*Event.* A horse's whinny (neigh), transcribed: a high start falling ~10 semitones over 1.5 s with a deep 8 Hz vibrato, a second pure voice at 1.3..2 kHz in its first third (horses whinny with two fundamentals), and low pulses at the end.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here, 1 far off
- `excitement` (0.5): 0 calm .. 1 agitated: longer, higher, more

Presets (5): `Default`, `Pony`, `Stallion`, `Stable`, `Donkey-ish`

Params (6): `voice/pitch_semitones`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `horse_snort`

*Event.* A horse's snort: a burst of breath through fluttering nostrils (30..40 Hz), mid-range; excited, two.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here, 1 far off
- `excitement` (0.5): 0 calm .. 1 agitated: longer, higher, more

Presets (5): `Default`, `Pony`, `Stallion`, `Stable`, `Donkey-ish`

Params (6): `voice/pitch_semitones`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `horse_blow`

*Event.* A horse blowing out through its lips: a low breathy 'brrr' with the lips buzzing at about 40 Hz.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here, 1 far off
- `excitement` (0.5): 0 calm .. 1 agitated: longer, higher, more

Presets (5): `Default`, `Pony`, `Stallion`, `Stable`, `Donkey-ish`

Params (6): `voice/pitch_semitones`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `insect_buzz`

*Continuous.* A flying insect: honeybee (235 Hz wingbeat), bumblebee (140), housefly (192), mosquito (a thin 420 Hz whine) or dragonfly (32 Hz wing clatter), with the measured harmonics and pitch wander. It flies a straight fly-by (`path`) or around the listener's head (`orbit`), panned by bearing, 1/distance, with the Doppler shift of its motion. Stereo.

Inputs:

- `flying` (1): 0 landed (silent) .. 1 flying: the wingbeat spins up as it takes off
- `path` (0.5): Position along a straight fly-by, left (0) to right (1), closest in front at 0.5: ramp it for a pass
- `orbit` (0): 0 follow `path`; above 0 circle the listener's head at this speed (a fly darts, a bee circles)
- `distance` (0.3): Closest distance: 0 at the ear (0.1 m) .. 0.3 about 0.25 m .. 1 two metres
- `agitation` (0.2): 0 calm .. 1 angry: a higher, faster wingbeat and wilder flight

Presets (8): `Default`, `Honeybee`, `Bumblebee`, `Housefly`, `Mosquito`, `Dragonfly`, `Hornet`, `Cartoon fly-by`

Params (7): `insect/species`, `wing/pitch_semitones`, `wing/wander`, `motion/doppler`, `motion/flyby_metres`, `space/width`, `master/gain`

### `insect_swarm`

*Continuous.* A swarm: up to 32 insects of one species (bees by default), each a little detuned (honeybees in a swarm spread over 250..295 Hz), circling a centre at `distance`; `density` sets how many fly, `agitation` raises their wingbeat. Stereo.

Inputs:

- `density` (0.7): 0 none .. 1 every insect flying
- `distance` (0.4): Distance to the swarm's centre: 0 around your head .. 1 two metres
- `agitation` (0.3): 0 a calm hive .. 1 an angry swarm: higher, faster, wilder

Presets (5): `Default`, `Beehive`, `Flies`, `Mosquitoes`, `Bumblebees`

Params (8): `insect/species`, `swarm/count`, `swarm/detune_cents`, `swarm/size_metres`, `wing/pitch_semitones`, `motion/doppler`, `space/width`, `master/gain`

### `bat_colony`

*Continuous.* Bats in a cave: the colony's audible social squeaks (20..50 ms sweeps at 7..13 kHz, in bouts of 8..12 a second, each bat its own pitch; many blur into a wash) and wing flutter passing by (10..11 flaps a second, soft and low), in a cave. Stereo.

Inputs:

- `activity` (0.5): 0 a quiet roost .. 1 a disturbed colony: more bats squeaking, faster
- `flutter` (0.3): 0 none .. 1 bats flying past all the time
- `distance` (0.3): 0 under the roost .. 1 far down the cave (duller, wetter)

Presets (5): `Default`, `Small roost`, `Big cave`, `Fruit bats`, `Dry`

Params (6): `squeak/pitch_semitones`, `colony/size`, `wing/flaps_hz`, `space/cave`, `space/width`, `master/gain`

### `snake`

*Continuous.* A snake: a rattlesnake's rattle (a train of segment-clatter bursts at `rattle/hz`, 50..60 for a warm diamondback, slower and softer as `rattle` falls) and a hiss (breath through two broad resonances near 2.7 and 10 kHz, in held breaths).

Inputs:

- `rattle` (0.8): 0 still .. a hesitant slow rattle .. 1 a full warning rattle at full rate
- `hiss` (0): 0 none .. 1 a loud hiss, breath after breath
- `distance` (0): 0 at your feet .. 1 far off (the bright top goes first)

Presets (5): `Default`, `Diamondback`, `Cold morning`, `Timber rattler`, `Cobra (hiss)`

Params (5): `rattle/hz`, `rattle/brightness`, `hiss/hz`, `snake/variation`, `master/gain`

### `elephant_trumpet`

*Event.* An elephant's trumpet, transcribed: about a second at 650..870 Hz, rising 3..4 semitones and holding, brassy and rough, breaking down at the end; then a low rumble. Excited, higher and with a second blast.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here, 1 far off
- `excitement` (0.5): 0 calm .. 1 agitated: higher, longer, more calls

Presets (4): `Default`, `Calf`, `Bull`, `Savanna`

Params (5): `voice/pitch_semitones`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `whale_song`

*Continuous.* A humpback whale singing, heard underwater: transcribed units (moans that fall at the end, low moans, whoops up ten semitones, cries that drop away, zigzag squeals at 2..3 kHz, pulsed groans) in phrases that repeat as themes, in a long dark reverb.

Inputs:

- `singing` (0.8): 0 silent .. 1 singing without pause
- `distance` (0.3): 0 close .. 1 far through the water (darker, quieter)

Presets (3): `Default`, `Deep`, `Calf`

Params (4): `voice/pitch_semitones`, `song/tempo`, `space/water`, `master/gain`

### `hyena_whoop`

*Event.* A spotted hyena: a bout of rising whoops ('whoo-OOP', 2..4 s apart) with the timbre of a transcribed moan; excited, the giggle (a run of short noisy arches, 3..5 a second) and a falling moan.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here, 1 far off
- `excitement` (0.5): 0 calm .. 1 agitated: higher, longer, more calls

Presets (3): `Default`, `Night`, `Young`

Params (5): `voice/pitch_semitones`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `dog_bark`

*Event.* A dog barking, transcribed from CC0 recordings: barks of 0.2 s with an arched pitch, rough and breathy, in bouts whose length and spacing follow the dog's size (small dogs yap singly, big dogs woof in runs) and excitement.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a small dog (high, noisy yaps, singly) .. 0.5 a collie .. 1 a big dog (deep, in runs of two or three)
- `excitement` (0.5): 0 one bark .. 1 an excited run of five or six, higher and quicker

Presets (6): `Default`, `Farm dog`, `Gruff`, `Yappy`, `Indoors`, `Far off`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `dog_whine`

*Event.* A dog whining, transcribed: a nearly pure tone falling 6..10 semitones and swelling with a slow wobble, or a few short whimpering swoops.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a small dog or puppy (higher) .. 1 a big dog
- `mood` (0.5): 0..0.3 a few short whimpers .. 1 a long pleading whine, falling and swelling

Presets (6): `Default`, `Farm dog`, `Gruff`, `Yappy`, `Indoors`, `Far off`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `dog_pant`

*Continuous.* A dog panting, measured on recordings: out- and in-breaths alternating, 4.5 strokes a second when calm and heavy up to 10 when hot or after a run; the out-breath ramps up and cuts off, the in-breath decays. `effort` 0 is silent.

Inputs:

- `effort` (0.5): 0 silent .. 0.3 calm, slow pants .. 1 fast and loud after a run
- `size` (0.5): 0 a small dog (quick, high) .. 1 a big dog (slow, deep)
- `distance` (0): 0 at your side .. 1 across the yard

Presets (5): `Default`, `Close`, `Big dog`, `Small dog`, `Indoors`

Params (5): `voice/pitch_semitones`, `voice/brightness`, `voice/rate`, `space/room`, `master/gain`

### `dog_growl`

*Continuous.* A dog growling, measured on recordings: a soft growl is a rattle of pulses at about 19 a second, no pitch, formants at 200 and 500 Hz, held through each out-breath with short in-breaths; angrier, it gains a voice under the rattle, brighter and louder (a snarl). `anger` 0 is silent.

Inputs:

- `anger` (0.4): 0 silent .. 0.3 a low warning rumble .. 1 a snarl
- `size` (0.6): 0 a small dog .. 1 a big dog: deeper, slower rattle
- `distance` (0): 0 right in front of you .. 1 across the yard

Presets (5): `Default`, `Close`, `Big dog`, `Small dog`, `Indoors`

Params (5): `voice/pitch_semitones`, `voice/brightness`, `voice/rate`, `space/room`, `master/gain`

### `cat_meow`

*Event.* A cat meowing, transcribed: the formants sweep as the mouth opens and closes ("i-a-ow"), the pitch rises and falls with a 6 Hz vibrato; short and falling when polite, long and rising when demanding.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a kitten (high mew) .. 0.5 a cat .. 1 a big tom (lower)
- `mood` (0.5): 0 a short polite mew .. 1 a long demanding meow

Presets (5): `Default`, `House cat`, `Kitten`, `Old tom`, `Indoors`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `cat_purr`

*Continuous.* A cat purring, measured on recordings: pulses at 25..27 a second, in alternating breaths (a louder one of 0.4..0.8 s, a softer one of 0.3..0.5 s) split by short dips. `contentment` 0 is silent.

Inputs:

- `contentment` (0.7): 0 silent .. 1 a loud, contented purr
- `size` (0.5): 0 a kitten .. 1 a big tom: slower, deeper
- `distance` (0): 0 on your lap .. 1 across the room

Presets (4): `Default`, `On your lap`, `Kitten`, `Big cat`

Params (5): `voice/pitch_semitones`, `voice/brightness`, `voice/rate`, `space/room`, `master/gain`

### `cat_hiss`

*Event.* A cat hissing: air through bared teeth, centred near 6 kHz, a slow swell; angry, a spit first.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a kitten .. 1 a big cat
- `anger` (0.5): 0 a short warning hiss .. 1 a spit and a long hiss

Presets (5): `Default`, `House cat`, `Kitten`, `Old tom`, `Indoors`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `rooster`

*Event.* A rooster's crow, transcribed: "cock", a gap, "a-doo", a held "dle-doooo" that turns rough and chaotic, and a clean falling "ooo", with a wide 5 Hz vibrato.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a bantam (higher, shorter) .. 1 a big rooster
- `mood` (0.5): 0 a short crow .. 1 a long drawn-out one

Presets (5): `Default`, `Farmyard`, `In the barn`, `Across the fields`, `Cartoonish`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `cow_moo`

*Event.* A cow mooing, transcribed: a glide up 8 semitones into a held note with vibrato and tremolo, the mouth opening from "mm" to "ooo", a falling end; or a bawl that jumps up an octave.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a calf (higher) .. 1 a bull (lower, bigger)
- `mood` (0.5): 0 a short closed "mmm" .. 0.6 a full moo .. above 0.7 a bawl (low and breathy, then up an octave)

Presets (5): `Default`, `Farmyard`, `In the barn`, `Across the fields`, `Cartoonish`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `sheep_bleat`

*Event.* A sheep bleating, transcribed: a steady nasal "baa" with a 6 Hz vibrato and shallow tremolo, falling at the end; lambs quaver more.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a lamb (wide quavering vibrato) .. 0.5 a ewe .. 1 a ram (lower, rougher)
- `mood` (0.5): 0 one bleat .. 1 a bout of up to three, more urgent

Presets (5): `Default`, `Farmyard`, `In the barn`, `Across the fields`, `Cartoonish`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `goat_bleat`

*Event.* A goat bleating, transcribed: the fast, deep tremolo of "meh-eh-eh" (10..13 Hz, ±4..8 dB), the pitch jumping with each pulse.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a kid (high, bright) .. 1 an adult goat (low, rough)
- `mood` (0.5): 0 one bleat .. 1 a bout of up to three

Presets (5): `Default`, `Farmyard`, `In the barn`, `Across the fields`, `Cartoonish`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `pig_grunt`

*Event.* A pig grunting, transcribed: creaky nasal grunts (pulses at 50..60 Hz, formants 185, 650 and 1050 Hz) about two a second, or a rough squeal.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a piglet .. 1 a big sow or boar
- `excitement` (0.5): 0 one grunt .. 0.8 a run of oinks .. above 0.8 a squeal

Presets (5): `Default`, `Farmyard`, `In the barn`, `Across the fields`, `Cartoonish`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `duck_quack`

*Event.* A duck quacking, transcribed: short nasal quacks (one strong formant near 1.5 kHz), about four a second in a run that starts loud and fades.

Inputs:

- `power` (1): A soft call .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = across the farm (duller, quieter)
- `size` (0.5): 0 a duckling .. 1 a big duck
- `excitement` (0.5): 0 one quack .. 1 a laughing run of six or seven, fading

Presets (5): `Default`, `Farmyard`, `In the barn`, `Across the fields`, `Cartoonish`

Params (7): `voice/pitch_semitones`, `voice/brightness`, `voice/roughness`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `chicken_flock`

*Continuous.* Hens in a yard, transcribed: each clucks in runs of three to six (about five a second, the second harmonic ringing), and now and then a run ends in a rising "BAGAWK" (more with `mood`). Stereo. `activity` 0 is a sleepy henhouse.

Inputs:

- `activity` (0.5): 0 quiet .. 0.5 pecking about .. 1 feeding time
- `mood` (0.2): 0 content clucking .. 1 alarmed: quicker runs, many BAGAWKs
- `distance` (0.2): 0 among the hens .. 1 across the farm

Presets (5): `Default`, `Free range`, `Henhouse`, `A few hens`, `Bantams`

Params (9): `herd/kind`, `herd/count`, `herd/gap_seconds`, `voice/pitch_semitones`, `voice/size`, `space/spread`, `space/width`, `space/room`, `master/gain`

### `herd`

*Continuous.* A field of farm animals (sheep, goats, cows, ducks or pigs by `herd/kind`), each calling now and then from its own place and distance, with the transcribed calls of the single-animal events. Stereo. `activity` 0 is a quiet field.

Inputs:

- `activity` (0.5): 0 quiet .. 0.5 now and then .. 1 all calling (feeding time)
- `mood` (0.3): 0 calm, single calls .. 1 restless: bouts, bawls, squeals
- `distance` (0.3): 0 among them .. 1 a field away

Presets (7): `Default`, `Sheep`, `Lambs and ewes`, `Goats`, `Cows`, `Duck pond`, `Pig pen`

Params (9): `herd/kind`, `herd/count`, `herd/gap_seconds`, `voice/pitch_semitones`, `voice/size`, `space/spread`, `space/width`, `space/room`, `master/gain`

### `animal_call`

*Event.* Calls of real animals, one-shot by `call/type`: a howler troop, a macaw's scream, squabbling bats, a big cat's roar, growl, snarl and saw, a boar's grunt, roar and squeal, a snake's hiss and strike, an alligator's bellow. Sung by a synthetic voice from the pitch, band levels and roughness measured in CC0 recordings; no two calls alike.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here .. 1 far off (duller, quieter)
- `size` (0.5): 0 a small, high-voiced animal .. 0.5 as recorded .. 1 a giant: lower, darker, slower
- `excitement` (0.4): 0 a single call .. 1 more calls, more voices

Presets (15): `Default`, `Howler troop`, `Howler barks`, `Macaw`, `Bats`, `Big cat roar`, `Big cat growl`, `Big cat snarl`, `Jaguar saw`, `Boar grunt`, `Boar roar`, `Boar squeal`, `Snake hiss`, `Snake strike`, `Bellow`

Params (7): `call/type`, `voice/pitch_semitones`, `voice/speed`, `voice/roughness`, `shape/variation`, `space/room`, `master/gain`

## Family: creatures

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`creature_growl`](#creature_growl) | event | 7 | A low, rough growl (vocal fry: pulses grouped into a rattle) about a second long; aggression snarls, excitement pulses it. |
| [`creature_roar`](#creature_roar) | event | 7 | A roar: a swelling, open-mouthed call that peaks and falls about an octave, a lion's at size 0.75, a dragon's at 1. |
| [`creature_hiss`](#creature_hiss) | event | 7 | A hiss: a spat onset into a long breath of noise, with a growl under it as aggression rises. |
| [`creature_squeak`](#creature_squeak) | event | 7 | A squeak: a short tonal arch, a mouse's at size 0 (4..5 kHz); excitement squeaks two or three times. |
| [`creature_chirp`](#creature_chirp) | event | 7 | A bird-like chirp: a fast falling sweep; excitement chirps up to four times. |
| [`creature_chatter`](#creature_chatter) | event | 7 | Small-critter chatter: a quick burst of clicky little syllables (a squirrel, an imp); excitement makes it longer and faster. |
| [`creature_idle`](#creature_idle) | continuous | 7 | A creature at rest: breathing (calm .. |

### `creature_growl`

*Event.* A low, rough growl (vocal fry: pulses grouped into a rattle) about a second long; aggression snarls, excitement pulses it.

Inputs:

- `power` (1): A murmur .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `size` (0.5): 0 a mouse .. 0.25 a cat .. 0.5 a wolf .. 0.75 a lion or bear .. 1 a dragon: lower, longer, bigger throat
- `aggression` (0.5): 0 calm .. 1 furious: rougher, harsher, more breath, louder
- `excitement` (0.5): 0 lazy .. 1 agitated: higher, quicker, more syllables, more pitch movement

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `creature_roar`

*Event.* A roar: a swelling, open-mouthed call that peaks and falls about an octave, a lion's at size 0.75, a dragon's at 1.

Inputs:

- `power` (1): A murmur .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `size` (0.5): 0 a mouse .. 0.25 a cat .. 0.5 a wolf .. 0.75 a lion or bear .. 1 a dragon: lower, longer, bigger throat
- `aggression` (0.5): 0 calm .. 1 furious: rougher, harsher, more breath, louder
- `excitement` (0.5): 0 lazy .. 1 agitated: higher, quicker, more syllables, more pitch movement

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `creature_hiss`

*Event.* A hiss: a spat onset into a long breath of noise, with a growl under it as aggression rises.

Inputs:

- `power` (1): A murmur .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `size` (0.5): 0 a mouse .. 0.25 a cat .. 0.5 a wolf .. 0.75 a lion or bear .. 1 a dragon: lower, longer, bigger throat
- `aggression` (0.5): 0 calm .. 1 furious: rougher, harsher, more breath, louder
- `excitement` (0.5): 0 lazy .. 1 agitated: higher, quicker, more syllables, more pitch movement

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `creature_squeak`

*Event.* A squeak: a short tonal arch, a mouse's at size 0 (4..5 kHz); excitement squeaks two or three times.

Inputs:

- `power` (1): A murmur .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `size` (0.5): 0 a mouse .. 0.25 a cat .. 0.5 a wolf .. 0.75 a lion or bear .. 1 a dragon: lower, longer, bigger throat
- `aggression` (0.5): 0 calm .. 1 furious: rougher, harsher, more breath, louder
- `excitement` (0.5): 0 lazy .. 1 agitated: higher, quicker, more syllables, more pitch movement

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `creature_chirp`

*Event.* A bird-like chirp: a fast falling sweep; excitement chirps up to four times.

Inputs:

- `power` (1): A murmur .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `size` (0.5): 0 a mouse .. 0.25 a cat .. 0.5 a wolf .. 0.75 a lion or bear .. 1 a dragon: lower, longer, bigger throat
- `aggression` (0.5): 0 calm .. 1 furious: rougher, harsher, more breath, louder
- `excitement` (0.5): 0 lazy .. 1 agitated: higher, quicker, more syllables, more pitch movement

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `creature_chatter`

*Event.* Small-critter chatter: a quick burst of clicky little syllables (a squirrel, an imp); excitement makes it longer and faster.

Inputs:

- `power` (1): A murmur .. full voice: level and brightness
- `distance` (0): 0 = right here, 1 = far off (duller, quieter)
- `size` (0.5): 0 a mouse .. 0.25 a cat .. 0.5 a wolf .. 0.75 a lion or bear .. 1 a dragon: lower, longer, bigger throat
- `aggression` (0.5): 0 calm .. 1 furious: rougher, harsher, more breath, louder
- `excitement` (0.5): 0 lazy .. 1 agitated: higher, quicker, more syllables, more pitch movement

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `creature_idle`

*Continuous.* A creature at rest: breathing (calm .. panting with `excitement`) and purring (`purr`), scaled by `size` from a mouse to a dragon. Continuous; use the creature species presets.

Inputs:

- `excitement` (0.2): 0 asleep (slow, soft) .. 1 panting (fast, loud, open-mouthed)
- `purr` (0): 0 breathing only .. 1 a full purr on both breaths
- `size` (0.3): 0 a mouse .. 0.25 a cat .. 1 a dragon: lower and slower

Presets (7): `Default`, `Cat`, `Big cat`, `Bear`, `Dragon`, `Critter`, `Monster`

Params (8): `body/pitch_semitones`, `body/throat`, `voice/roughness`, `voice/breath`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

## Family: jungle

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`crocodile`](#crocodile) | event | 7 | A crocodile, one-shot by `call/type`: a jaw snap (a bony double clack over the thump of the head, and a water slap when `in_water`), a breathy hiss, the bellow (a 30..60 Hz pulsing growl swelling for two seconds over an infrasonic hum, the water dancing on its back in sprays of droplets), and a tail splash. |
| [`jaguar`](#jaguar) | event | 6 | A jaguar, one-shot by `call/type`: the saw (5..10 hoarse grunting coughs 0.3..0.5 s apart, exhaled and inhaled in turn, more and faster with `anger`), a growl that roughens and brightens with `anger`, and a pounce snarl. |
| [`parrot`](#parrot) | event | 7 | A parrot (a macaw), one-shot by `call/type`: a squawk (harsh, chaotic, period-doubled, 0.2..0.45 s), a screech (long and noisy), a learned whistle (a wolf whistle and others), and chatter (mimicked babble: vowel syllables at 6.5..8.5 a second in a parrot's voice). |
| [`toucan`](#toucan) | event | 4 | A toucan, one-shot by `call/type`: the beak clack (a light, hollow, woody knock, twice, the second 40..70 ms later; three times when excited) or its croaking call (frog-like notes with bands near 1.6 and 2.8 kHz, in a run). |
| [`piranha`](#piranha) | continuous | 4 | A piranha feeding frenzy, continuous: small splashes, tail slaps, dry snapping bites and the churning surface, all rising steeply with `frenzy` (0 calm water, 0.3 a few nibbling, 1 the water boils). |

### `crocodile`

*Event.* A crocodile, one-shot by `call/type`: a jaw snap (a bony double clack over the thump of the head, and a water slap when `in_water`), a breathy hiss, the bellow (a 30..60 Hz pulsing growl swelling for two seconds over an infrasonic hum, the water dancing on its back in sprays of droplets), and a tail splash.

Inputs:

- `power` (1): Soft .. full force
- `distance` (0): 0 right here .. 1 far off (duller, quieter)
- `size` (0.6): 0 a young caiman .. 1 a giant: lower, heavier, longer
- `in_water` (1): 0 on land .. 1 in water: water slaps, splashes and the dancing water of the bellow

Presets (7): `Default`, `Jaw snap`, `Hiss`, `Bellow`, `Tail splash`, `Swamp bellow`, `Cartoon snap`

Params (7): `call/type`, `voice/pitch_semitones`, `shape/length`, `water/dance`, `shape/variation`, `space/room`, `master/gain`

### `jaguar`

*Event.* A jaguar, one-shot by `call/type`: the saw (5..10 hoarse grunting coughs 0.3..0.5 s apart, exhaled and inhaled in turn, more and faster with `anger`), a growl that roughens and brightens with `anger`, and a pounce snarl.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 right here .. 1 far off in the forest
- `anger` (0.5): 0 calm .. 1 furious: more, faster grunts; a rougher, brighter, longer growl

Presets (6): `Default`, `Saw`, `Growl`, `Pounce snarl`, `Night saw`, `Cub`

Params (7): `call/type`, `voice/pitch_semitones`, `saw/interval`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `parrot`

*Event.* A parrot (a macaw), one-shot by `call/type`: a squawk (harsh, chaotic, period-doubled, 0.2..0.45 s), a screech (long and noisy), a learned whistle (a wolf whistle and others), and chatter (mimicked babble: vowel syllables at 6.5..8.5 a second in a parrot's voice). `excitement` adds calls to a squawk and speeds the chatter.

Inputs:

- `power` (1): Soft .. full voice
- `distance` (0): 0 on your shoulder .. 1 across the river
- `excitement` (0.5): 0 calm .. 1 wild: more squawks in a row, higher and faster chatter

Presets (7): `Default`, `Squawk`, `Screech`, `Whistle`, `Chatter`, `Little parrot`, `Canopy macaw`

Params (6): `call/type`, `voice/pitch_semitones`, `shape/length`, `shape/variation`, `space/room`, `master/gain`

### `toucan`

*Event.* A toucan, one-shot by `call/type`: the beak clack (a light, hollow, woody knock, twice, the second 40..70 ms later; three times when excited) or its croaking call (frog-like notes with bands near 1.6 and 2.8 kHz, in a run).

Inputs:

- `power` (1): Soft .. hard
- `distance` (0): 0 right here .. 1 high in the canopy
- `excitement` (0.3): 0 calm .. 1 agitated: more clacks, a longer run of croaks

Presets (4): `Default`, `Beak clack`, `Croak`, `Big bill`

Params (6): `call/type`, `voice/pitch_semitones`, `beak/hollow`, `shape/variation`, `space/room`, `master/gain`

### `piranha`

*Continuous.* A piranha feeding frenzy, continuous: small splashes, tail slaps, dry snapping bites and the churning surface, all rising steeply with `frenzy` (0 calm water, 0.3 a few nibbling, 1 the water boils).

Inputs:

- `frenzy` (0.6): 0 calm (silent) .. 1 boiling water
- `distance` (0): 0 at the bank .. 1 far off

Presets (4): `Default`, `Frenzy`, `Nibbling`, `Big fish`

Params (7): `splash/rate`, `bite/rate`, `splash/level`, `bite/level`, `churn/level`, `fish/size`, `master/gain`

## Family: platformer

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`vine`](#vine) | continuous | 4 | A vine (liana) to swing on: a fibrous stick-slip creak whose rate rises with tension, a rush of air that peaks at the bottom of each swing, and leaves rustling on grab and release. |
| [`explorer_voice`](#explorer_voice) | event | 6 | A cartoony, friendly platformer hero's calls: "hup!" (jump), "oof" (hard landing), an effort grunt (climbing), "whoa!" (falling) and a joyful rising vine yodel. |
| [`rope_bridge`](#rope_bridge) | continuous | 3 | A rope bridge: ropes creaking as it sways, and per step a wooden plank knock, a loose plank's rattle and the ropes stretching under the weight. |
| [`boulder`](#boulder) | continuous | 4 | A rolling stone ball: low rumble, a thump each time a flat face comes round (the rate follows the speed), pebbles kicked up and the ground shaking; it grows big and bass-heavy as it comes close. |
| [`stone_door`](#stone_door) | continuous | 3 | A heavy stone door or slab grinding along stone: slow stick-slip judder, grit and a low rumble while `move` is up, and a heavy thud with dust when it stops (or on trigger()). |
| [`pressure_plate`](#pressure_plate) | event | 3 | A stone pressure plate: the click of stone on stone, a heavy clunk as it sinks and bottoms out, and the latch of the mechanism below. |
| [`dart_trap`](#dart_trap) | event | 3 | A dart trap: a blowpipe puff from the wall, the dart's whoosh past, and a thunk into wood with the dart quivering. |
| [`spikes`](#spikes) | event | 3 | Spikes springing out of the floor: the slide and snap of metal (or wood) and the rattle of the spikes settling in their sockets. |
| [`temple_collapse`](#temple_collapse) | continuous | 3 | The temple starting to collapse: a deep surging rumble, stone cracking, blocks falling with a thud, debris (the rockslide's stone pieces) and trickling dust. |
| [`bush`](#bush) | continuous | 3 | Pushing through a bush or ferns: leaves rustling and branches swishing with the player's speed, and a twig snapping now and then. |
| [`quicksand`](#quicksand) | continuous | 2 | Sinking in quicksand or tar: suction slurps as the player struggles (deeper is lower and slower), thick bubbles and a gurgle that grows with depth. |
| [`mushroom`](#mushroom) | event | 3 | A bouncy mushroom or springy leaf: a soft thud and a cartoony rubbery "boing" whose pitch springs up and wobbles as it settles. |
| [`climb`](#climb) | continuous | 2 | Climbing a vine or a ladder: each grab rustles leaves (vine) or knocks a wooden rung (ladder), with a little creak as it takes the weight and the swish of clothes. |

### `vine`

*Continuous.* A vine (liana) to swing on: a fibrous stick-slip creak whose rate rises with tension, a rush of air that peaks at the bottom of each swing, and leaves rustling on grab and release.

Inputs:

- `swing` (0): Angular speed of the swing, 0 hanging still .. 1 flat out
- `angle` (0.5): Swing angle: 0 and 1 the two ends of the arc, 0.5 the bottom
- `tension` (0.5): Load on the vine, 0 slack .. 1 the player's weight at speed (raises the creak's rate)
- `grab` (0): 1 while the player holds the vine: the rise is a grab, the fall a release (leaves rustle); trigger() also rustles

Presets (4): `Default`, `Thick liana`, `Hemp rope`, `Thin vine`

Params (11): `creak/level`, `creak/body_hz`, `creak/slips_per_s`, `creak/ring_s`, `creak/ragged`, `creak/fibre`, `whoosh/level`, `whoosh/hz`, `leaves/level`, `leaves/length_s`, `master/gain`

### `explorer_voice`

*Event.* A cartoony, friendly platformer hero's calls: "hup!" (jump), "oof" (hard landing), an effort grunt (climbing), "whoa!" (falling) and a joyful rising vine yodel. Pick the call with call/kind or a preset.

Inputs:

- `power` (0.7): Effort: a soft call .. a full shout (louder, higher, brighter)
- `distance` (0): 0 = the camera is on the hero, 1 = far off (duller, quieter)
- `size` (0.5): Character size: 0 tiny (higher, smaller head) .. 1 big (lower, bigger head)

Presets (6): `Default`, `Hup`, `Oof`, `Grunt`, `Whoa`, `Yell`

Params (8): `call/kind`, `voice/pitch_hz`, `voice/formant_shift`, `voice/breath`, `voice/brightness`, `call/speed`, `shape/variation`, `master/gain`

### `rope_bridge`

*Continuous.* A rope bridge: ropes creaking as it sways, and per step a wooden plank knock, a loose plank's rattle and the ropes stretching under the weight. Trigger (or raise `step`) on every footfall.

Inputs:

- `step` (0): A footfall on every rise above 0.5 (or call trigger())
- `sway` (0.3): How much the bridge swings, 0 still .. 1 swinging hard
- `load` (0.5): Weight on the bridge, 0 empty .. 1 heavy (deeper planks, faster creak)

Presets (3): `Default`, `Old and loose`, `Sturdy`

Params (11): `creak/level`, `creak/body_hz`, `creak/slips_per_s`, `sway/hz`, `plank/level`, `plank/hz`, `plank/loose`, `rope/stretch`, `shape/variation`, `space/width`, `master/gain`

### `boulder`

*Continuous.* A rolling stone ball: low rumble, a thump each time a flat face comes round (the rate follows the speed), pebbles kicked up and the ground shaking; it grows big and bass-heavy as it comes close.

Inputs:

- `speed` (0): Rolling speed, 0 still .. 1 = roll/top_speed_ms
- `distance` (0.3): 0 on top of the listener .. 1 far down the corridor (dull, quiet)
- `size` (0.5): 0 a small stone ball .. 1 a huge one (lower, slower thumps)

Presets (4): `Default`, `Temple boulder`, `Stone wheel`, `Rock ball`

Params (12): `roll/top_speed_ms`, `roll/diameter_m`, `roll/faces`, `thump/level`, `thump/hz`, `rumble/level`, `rumble/hz`, `crunch/level`, `pebbles/level`, `shake/level`, `space/width`, `master/gain`

### `stone_door`

*Continuous.* A heavy stone door or slab grinding along stone: slow stick-slip judder, grit and a low rumble while `move` is up, and a heavy thud with dust when it stops (or on trigger()).

Inputs:

- `move` (0): Sliding speed, 0 still .. 1 fast; a stop after moving lands the thud
- `size` (0.5): 0 a small slab .. 1 a great door (lower, slower judder)
- `distance` (0.2): 0 right here .. 1 far off

Presets (3): `Default`, `Sliding slab`, `Great door`

Params (9): `grind/level`, `grind/slips_per_s`, `grind/judder`, `grind/judder_hz`, `grind/body_hz`, `grit/level`, `rumble/level`, `thud/level`, `master/gain`

### `pressure_plate`

*Event.* A stone pressure plate: the click of stone on stone, a heavy clunk as it sinks and bottoms out, and the latch of the mechanism below.

Inputs:

- `power` (1): How hard: a light touch .. full force (level, brightness)
- `distance` (0): 0 right here .. 1 far off (duller, quieter)
- `size` (0.5): 0 small .. 1 huge (lower, longer)

Presets (3): `Default`, `Big slab`, `Small tile`

Params (7): `click/level`, `clunk/level`, `clunk/delay_s`, `stone/hz`, `latch/level`, `shape/variation`, `master/gain`

### `dart_trap`

*Event.* A dart trap: a blowpipe puff from the wall, the dart's whoosh past, and a thunk into wood with the dart quivering. darts/count fires a volley.

Inputs:

- `power` (1): How hard it fires: level and speed
- `distance` (0): 0 right here .. 1 far off (duller, quieter)
- `flight` (0.4): Time in the air before it hits: 0 point blank (~0.06 s) .. 1 across the room (~0.5 s)

Presets (3): `Default`, `Volley`, `Into stone`

Params (10): `darts/count`, `darts/spacing_s`, `puff/level`, `puff/hz`, `whoosh/level`, `thunk/level`, `thunk/wood_hz`, `thunk/quiver`, `shape/variation`, `master/gain`

### `spikes`

*Event.* Spikes springing out of the floor: the slide and snap of metal (or wood) and the rattle of the spikes settling in their sockets.

Inputs:

- `power` (1): How hard: a light touch .. full force (level, brightness)
- `distance` (0): 0 right here .. 1 far off (duller, quieter)
- `size` (0.5): 0 small .. 1 huge (lower, longer)

Presets (3): `Default`, `Wooden stakes`, `Iron row`

Params (8): `spikes/material`, `spikes/hz`, `snap/level`, `snap/slide`, `rattle/level`, `rattle/count`, `shape/variation`, `master/gain`

### `temple_collapse`

*Continuous.* The temple starting to collapse: a deep surging rumble, stone cracking, blocks falling with a thud, debris (the rockslide's stone pieces) and trickling dust. Ramp `intensity` up as the escape gets frantic.

Inputs:

- `intensity` (0.5): 0 a first tremor .. 1 everything coming down
- `distance` (0): 0 inside it .. 1 from outside, far off

Presets (3): `Default`, `Tremor`, `Cave-in`

Params (8): `rumble/level`, `rumble/hz`, `cracks/per_second`, `blocks/level`, `debris/per_second`, `dust/level`, `space/width`, `master/gain`

### `bush`

*Continuous.* Pushing through a bush or ferns: leaves rustling and branches swishing with the player's speed, and a twig snapping now and then.

Inputs:

- `speed` (0): How fast the player moves through it, 0 still .. 1 running
- `size` (0.5): 0 fine ferns and small leaves .. 1 a big leafy bush (lower, fuller)

Presets (3): `Default`, `Ferns`, `Dry thicket`

Params (4): `leaves/level`, `swish/level`, `twigs/per_second`, `master/gain`

### `quicksand`

*Continuous.* Sinking in quicksand or tar: suction slurps as the player struggles (deeper is lower and slower), thick bubbles and a gurgle that grows with depth.

Inputs:

- `depth` (0.3): How deep the player is in, 0 ankle .. 1 up to the chest
- `struggle` (0.5): How hard the player fights it, 0 still .. 1 thrashing (more slurps)

Presets (2): `Default`, `Tar pit`

Params (6): `slurp/level`, `slurp/hz`, `bubbles/per_second`, `gurgle/level`, `mud/thickness`, `master/gain`

### `mushroom`

*Event.* A bouncy mushroom or springy leaf: a soft thud and a cartoony rubbery "boing" whose pitch springs up and wobbles as it settles.

Inputs:

- `power` (1): How hard the player lands on it: level, how far the pitch springs
- `distance` (0): 0 right here .. 1 far off
- `size` (0.5): 0 a little cap .. 1 a giant mushroom (lower, longer)

Presets (3): `Default`, `Giant cap`, `Springy leaf`

Params (7): `boing/hz`, `boing/bend`, `boing/wobble`, `boing/ring_s`, `thud/level`, `shape/variation`, `master/gain`

### `climb`

*Continuous.* Climbing a vine or a ladder: each grab rustles leaves (vine) or knocks a wooden rung (ladder), with a little creak as it takes the weight and the swish of clothes.

Inputs:

- `speed` (0): Climbing speed, 0 hanging .. 1 scrambling up
- `surface` (0): 0 a leafy vine .. 1 a wooden ladder

Presets (2): `Default`, `Ladder`

Params (5): `climb/grabs_per_s`, `leaves/level`, `wood/level`, `creak/level`, `master/gain`

## Family: foley

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`footstep`](#footstep) | continuous | 6 | Footsteps on gravel, grass, dirt, wood, stone, snow, metal, shallow water and mud. |

### `footstep`

*Continuous.* Footsteps on gravel, grass, dirt, wood, stone, snow, metal, shallow water and mud. One per walker: trigger() at each footfall (or set pace), surface/speed/weight/shoe per step; land for jumps; cloth swish.

Inputs:

- `pace` (0): 0: steps only on trigger(). Above 0 the walker steps by itself at pace x 4 steps/s (0.45 walk, 0.7 run)
- `speed` (0.3): 0 a slow walk, 0.3 walking, 0.7 running, 1 sprinting: impact force, scuff, heel-to-toe roll
- `surface` (0): Ground under the next step, index / 10: 0 gravel, 0.1 grass, 0.2 dirt, 0.3 wood, 0.4 stone, 0.5 snow, 0.6 metal, 0.7 shallow water, 0.8 mud
- `weight` (0.5): 0 a child or small creature, 0.5 an adult, 1 a heavy walker: louder, lower, longer crunch
- `shoe` (0.5): 0 bare feet or soft sneakers, 0.5 boots, 1 hard leather soles or heels (clicks on hard floors)
- `land` (0): Above 0, steps are landings: both feet at once, with the force of the fall (0.3 a hop, 1 a big drop). Set it before trigger() and back to 0 for the next step

Presets (6): `Default`, `Close up`, `Sneaking`, `Heavy`, `Rain jacket`, `Background`

Params (11): `step/variation`, `step/brightness`, `step/roll`, `body/thump`, `ground/crunch`, `ground/ring`, `ground/splash`, `foot/scuff`, `cloth/level`, `cloth/hz`, `master/gain`

## Family: materials

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`strike`](#strike) | event | 8 | A struck object of wood, metal, glass, stone, plastic, ceramic or rubber (modal synthesis): harder hits are louder and brighter, bigger objects lower and longer, a soft floor dulls the attack. |
| [`roll`](#roll) | continuous | 8 | An object rolling or sliding: a ball, a barrel, a marble, a crate dragged along. |

### `strike`

*Event.* A struck object of wood, metal, glass, stone, plastic, ceramic or rubber (modal synthesis): harder hits are louder and brighter, bigger objects lower and longer, a soft floor dulls the attack. Retrigger on every contact.

Inputs:

- `power` (1): Impact speed: a touch .. a hard throw (level and brightness)
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, quieter)
- `size` (0.5): Object size: 0 tiny (two octaves up, short) .. 1 huge (two octaves down, long)
- `hardness` (0.8): What it hits: 0 soft (carpet, grass, a hand) .. 1 hard (stone floor)

Presets (8): `Default`, `Wood`, `Metal`, `Glass`, `Stone`, `Plastic`, `Ceramic`, `Rubber ball`

Params (7): `material/kind`, `body/pitch_semitones`, `body/ring`, `body/brightness`, `body/click`, `shape/variation`, `master/gain`

### `roll`

*Continuous.* An object rolling or sliding: a ball, a barrel, a marble, a crate dragged along. Contact noise and clacks over the floor's grain, ringing the modes of strike's materials; wobble, and friction when it slides.

Inputs:

- `speed` (0): Rolling speed, 0 still .. 1 = roll/top_speed_ms
- `surface` (0.4): 0 smooth (polished floor) .. 1 rough (gravel, cobbles)
- `size` (0.5): Object size, as for strike: 0 a marble .. 1 a barrel
- `slide` (0): 0 rolling .. 1 sliding (skidding, dragged): friction noise

Presets (8): `Default`, `Wooden ball`, `Steel ball`, `Glass marble`, `Boulder`, `Plastic ball`, `Barrel`, `Bowling ball`

Params (12): `material/kind`, `body/pitch_semitones`, `body/ring`, `body/modes`, `roll/bumps`, `roll/rumble`, `roll/rumble_hz`, `roll/wobble`, `roll/top_speed_ms`, `floor/hardness`, `slide/friction`, `master/gain`

## Family: music

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`treasure`](#treasure) | event | 6 | Jungle treasure pickups on marimba, kalimba and chimes: gem, coin, health, golden idol, key. |
| [`jungle_sting`](#jungle_sting) | event | 7 | Short cheerful adventure music stings (1.5-4 s) on marimba, kalimba, slit drum, shaker and flute: level start, secret found, checkpoint, oops, level complete, extra life. |
| [`jungle_ui`](#jungle_ui) | event | 5 | Menu sounds in the jungle kit's voice: move (a wooden tick), select (a marimba pluck), back, pause (a soft kalimba chord). |
| [`jungle_music`](#jungle_music) | continuous | 7 | Endless, cheerful jungle-adventure music composed live from a seed and played by modelled instruments (marimba, kalimba, log drum, hand drum, shaker, bamboo flute, bass, pad). |
| [`cozy_music`](#cozy_music) | continuous | 8 | Endless cozy village / farming-day music on a nylon guitar, ukulele, accordion, bamboo flute and plucked bass, with cajon, shaker and tambourine. |
| [`explore_music`](#explore_music) | continuous | 7 | Endless calm exploration music: soft pads, a sparse felt-piano melody answered by celesta, a slow harp, strings and a soft choir, a frame-drum pulse at the highest intensity. |
| [`action_music`](#action_music) | continuous | 6 | Endless tension-to-action music: from a drone, tremolo strings and a heartbeat (calm) to a staccato string ostinato, driving low strings, big drums and toms, a soaring string melody and choir (full), with risers into each phrase at the top. |
| [`fantasy_music`](#fantasy_music) | continuous | 7 | Endless fantasy / RPG music. |
| [`title_music`](#title_music) | continuous | 5 | Endless menu / title theme: a felt-piano melody answered by strings, harp arpeggios, celesta sparkle, low strings and soft big drums; the choir joins at the top. |
| [`chip_music`](#chip_music) | continuous | 5 | Endless chiptune on the modelled SID chip (C64 style): a pulse lead with PWM and vibrato, a plucky pulse bass, and one voice for the chords (50 Hz arpeggios) and drums (noise and pulse tables), as a C64 music player drives it. |

### `treasure`

*Event.* Jungle treasure pickups on marimba, kalimba and chimes: gem, coin, health, golden idol, key. In the game's key; `combo` climbs the scale for chains, `variant` picks a version of the figure.

Inputs:

- `power` (1): How hard it is played: level and brightness
- `distance` (0): 0 = foreground, 1 = far off (duller, quieter, roomier)
- `combo` (0): Chain position as n / 16: each 1/16 raises the sound one step of the scale
- `variant` (0): Which version of the figure, 0..1 (randf() per pickup varies repeats)

Presets (6): `Default`, `Gem`, `Coin`, `Health`, `Idol`, `Key`

Params (16): `kit/kind`, `music/key`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/tempo`, `instrument/mallet`, `instrument/ring`, `instrument/resonator`, `instrument/flute_tone`, `layer/sparkle`, `layer/percussion`, `space/amount`, `space/time`, `shape/variation`, `master/gain`

### `jungle_sting`

*Event.* Short cheerful adventure music stings (1.5-4 s) on marimba, kalimba, slit drum, shaker and flute: level start, secret found, checkpoint, oops, level complete, extra life. In the game's key.

Inputs:

- `power` (1): How hard it is played: level and brightness
- `distance` (0): 0 = foreground, 1 = far off (duller, quieter, roomier)

Presets (7): `Default`, `Level start`, `Secret`, `Checkpoint`, `Oops`, `Level complete`, `Extra life`

Params (16): `kit/kind`, `music/key`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/tempo`, `instrument/mallet`, `instrument/ring`, `instrument/resonator`, `instrument/flute_tone`, `layer/sparkle`, `layer/percussion`, `space/amount`, `space/time`, `shape/variation`, `master/gain`

### `jungle_ui`

*Event.* Menu sounds in the jungle kit's voice: move (a wooden tick), select (a marimba pluck), back, pause (a soft kalimba chord). In the game's key.

Inputs:

- `power` (1): How hard it is played: level and brightness
- `distance` (0): 0 = foreground, 1 = far off (duller, quieter, roomier)
- `combo` (0): Chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (5): `Default`, `Move`, `Select`, `Back`, `Pause`

Params (16): `kit/kind`, `music/key`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/tempo`, `instrument/mallet`, `instrument/ring`, `instrument/resonator`, `instrument/flute_tone`, `layer/sparkle`, `layer/percussion`, `space/amount`, `space/time`, `shape/variation`, `master/gain`

### `jungle_music`

*Continuous.* Endless, cheerful jungle-adventure music composed live from a seed and played by modelled instruments (marimba, kalimba, log drum, hand drum, shaker, bamboo flute, bass, pad). It follows the game: intensity from exploring to a chase, danger darkens the harmony, night is sparse and dreamy, caves slow it into a long echo. Changes land on the bar.

Inputs:

- `intensity` (0.2): 0 calm exploring .. 0.5 active (groove, bass, log drums) .. 1 chase (driving, faster)
- `danger` (0): 0 carefree .. 0.5 tense (minor) .. 1 danger (Phrygian, drone, tremolo)
- `time_of_day` (0.5): As the jungle ambience: 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30; night is sparse, soft and dreamy
- `underground` (0): 0 outdoors .. 1 in a cave: slower, minimal, a long echo

Presets (7): `Default`, `Explore`, `Chase`, `Night`, `Temple`, `Cave`, `Title`

Params (19): `music/tempo_bpm`, `music/chase_tempo`, `music/key`, `music/seed`, `music/swing`, `music/humanize`, `mix/perc`, `mix/bass`, `mix/harmony`, `mix/lead`, `mix/pad`, `mix/ambience_friendly`, `scene/intensity`, `scene/danger`, `scene/night`, `scene/underground`, `space/room`, `space/width`, `master/gain`

### `cozy_music`

*Continuous.* Endless cozy village / farming-day music on a nylon guitar, ukulele, accordion, bamboo flute and plucked bass, with cajon, shaker and tambourine. Morning picks and the flute sings, the day strums with the accordion leading, evening is a waltz, night a celesta lullaby. Inputs: intensity (layers), danger, mood, energy, time_of_day, underground (indoors), variation; stings via trigger(). Changes land on the bar.

Inputs:

- `intensity` (0.3): 0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase
- `danger` (0): 0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar
- `mood` (0.6): 0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts
- `energy` (0.5): Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier
- `time_of_day` (0.5): 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it
- `underground` (0): 0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts
- `variation` (0): Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase

Presets (8): `Default`, `Morning`, `Day`, `Market`, `Evening`, `Night`, `Indoors`, `Rainy day`

Params (25): `music/tempo_scale`, `music/key`, `music/seed`, `feel/swing`, `feel/humanize`, `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension`, `scene/intensity`, `scene/danger`, `scene/mood`, `scene/energy`, `scene/daypart`, `scene/underground`, `scene/variation`, `sting/kind`, `sting/level`, `sting/duck`, `space/room`, `space/width`, `master/gain`

### `explore_music`

*Continuous.* Endless calm exploration music: soft pads, a sparse felt-piano melody answered by celesta, a slow harp, strings and a soft choir, a frame-drum pulse at the highest intensity. Mood runs from Lydian wonder to Aeolian; danger brings a drone and tremolo strings; underground is a bare cave with a long echo. Changes land on the bar.

Inputs:

- `intensity` (0.3): 0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase
- `danger` (0): 0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar
- `mood` (0.6): 0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts
- `energy` (0.5): Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier
- `time_of_day` (0.5): 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it
- `underground` (0): 0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts
- `variation` (0): Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase

Presets (7): `Default`, `Meadow`, `Wonder`, `Ruins`, `Night`, `Cave`, `Journey`

Params (25): `music/tempo_scale`, `music/key`, `music/seed`, `feel/swing`, `feel/humanize`, `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension`, `scene/intensity`, `scene/danger`, `scene/mood`, `scene/energy`, `scene/daypart`, `scene/underground`, `scene/variation`, `sting/kind`, `sting/level`, `sting/duck`, `space/room`, `space/width`, `master/gain`

### `action_music`

*Continuous.* Endless tension-to-action music: from a drone, tremolo strings and a heartbeat (calm) to a staccato string ostinato, driving low strings, big drums and toms, a soaring string melody and choir (full), with risers into each phrase at the top. Minor by default (mood brightens it heroic); danger turns it Phrygian. Changes land on the bar.

Inputs:

- `intensity` (0.3): 0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase
- `danger` (0): 0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar
- `mood` (0.6): 0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts
- `energy` (0.5): Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier
- `time_of_day` (0.5): 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it
- `underground` (0): 0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts
- `variation` (0): Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase

Presets (6): `Default`, `Tension`, `Action`, `Boss`, `Heroic`, `Stealth`

Params (25): `music/tempo_scale`, `music/key`, `music/seed`, `feel/swing`, `feel/humanize`, `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension`, `scene/intensity`, `scene/danger`, `scene/mood`, `scene/energy`, `scene/daypart`, `scene/underground`, `scene/variation`, `sting/kind`, `sting/level`, `sting/duck`, `space/room`, `space/width`, `master/gain`

### `fantasy_music`

*Continuous.* Endless fantasy / RPG music. Overworld (6/8): rolling harp, strings, a flute and choir melody, frame drum (bodhran) and low strings. Dungeon (underground: slow 4/4): choir, low harp, celesta drips, a drone and a distant big drum. Intensity adds layers, danger darkens and brings tremolo strings. Changes land on the bar; the dungeon starts at the next phrase.

Inputs:

- `intensity` (0.3): 0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase
- `danger` (0): 0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar
- `mood` (0.6): 0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts
- `energy` (0.5): Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier
- `time_of_day` (0.5): 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it
- `underground` (0): 0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts
- `variation` (0): Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase

Presets (7): `Default`, `Overworld`, `Village`, `Journey`, `Dungeon`, `Deep dungeon`, `Night`

Params (25): `music/tempo_scale`, `music/key`, `music/seed`, `feel/swing`, `feel/humanize`, `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension`, `scene/intensity`, `scene/danger`, `scene/mood`, `scene/energy`, `scene/daypart`, `scene/underground`, `scene/variation`, `sting/kind`, `sting/level`, `sting/duck`, `space/room`, `space/width`, `master/gain`

### `title_music`

*Continuous.* Endless menu / title theme: a felt-piano melody answered by strings, harp arpeggios, celesta sparkle, low strings and soft big drums; the choir joins at the top. Intensity 0 is the quiet pause-menu loop. Changes land on the bar.

Inputs:

- `intensity` (0.3): 0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase
- `danger` (0): 0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar
- `mood` (0.6): 0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts
- `energy` (0.5): Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier
- `time_of_day` (0.5): 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it
- `underground` (0): 0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts
- `variation` (0): Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase

Presets (5): `Default`, `Title`, `Pause`, `Epic title`, `Credits`

Params (25): `music/tempo_scale`, `music/key`, `music/seed`, `feel/swing`, `feel/humanize`, `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension`, `scene/intensity`, `scene/danger`, `scene/mood`, `scene/energy`, `scene/daypart`, `scene/underground`, `scene/variation`, `sting/kind`, `sting/level`, `sting/duck`, `space/room`, `space/width`, `master/gain`

### `chip_music`

*Continuous.* Endless chiptune on the modelled SID chip (C64 style): a pulse lead with PWM and vibrato, a plucky pulse bass, and one voice for the chords (50 Hz arpeggios) and drums (noise and pulse tables), as a C64 music player drives it. Intensity adds the bass and the drums; danger and mood go minor. Changes land on the bar.

Inputs:

- `intensity` (0.3): 0 calm (few layers) .. 0.33 .. 0.66 .. 1 full; rising lands on the next bar, falling on the next phrase
- `danger` (0): 0 safe .. 0.4 tense (darker mode, tension layer) .. 0.7+ danger; lands on the next bar
- `mood` (0.6): 0 dark/minor (Phrygian, Aeolian) .. 0.5 (Dorian, Mixolydian) .. 1 bright/major (Ionian, Lydian); at phrase starts
- `energy` (0.5): Tempo and drive: 0 slower (-12 %) and plainer .. 1 faster (+12 %) and busier
- `time_of_day` (0.5): 0 midnight, 0.25 06:00, 0.5 noon, 0.77 18:30 (as the ambiences); styles change their band with it
- `underground` (0): 0 outdoors .. 1 indoors / a cave / a dungeon (the style decides); at phrase starts
- `variation` (0): Which tune, 0..1 in eight steps (a location's theme); the new tune starts at the next phrase

Presets (5): `Default`, `Overworld`, `Title`, `Boss`, `Underground`

Params (25): `music/tempo_scale`, `music/key`, `music/seed`, `feel/swing`, `feel/humanize`, `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension`, `scene/intensity`, `scene/danger`, `scene/mood`, `scene/energy`, `scene/daypart`, `scene/underground`, `scene/variation`, `sting/kind`, `sting/level`, `sting/duck`, `space/room`, `space/width`, `master/gain`

## Family: ui

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`ui_hover`](#ui_hover) | event | 6 | Pointer over a button: a soft, high, fading-in blip, the quietest of the kit. |
| [`ui_click`](#ui_click) | event | 6 | Click or tap: a short tick and tone on the tonic. |
| [`ui_toggle_on`](#ui_toggle_on) | event | 6 | Switch turned on: two quick notes rising root to fifth. |
| [`ui_toggle_off`](#ui_toggle_off) | event | 6 | Switch turned off: the same two notes falling, a little darker. |
| [`ui_confirm`](#ui_confirm) | event | 6 | Confirm or OK: the fifth resolving up to the tonic. |
| [`ui_cancel`](#ui_cancel) | event | 6 | Cancel or back: the third falling to the tonic, softer than confirm. |
| [`ui_error`](#ui_error) | event | 6 | Error or denied: two low, dark notes falling a scale step (a semitone in major), an octave under the kit. |
| [`ui_notify`](#ui_notify) | event | 6 | Notification: a bright two-note chime that rings a little longer. |
| [`ui_open`](#ui_open) | event | 6 | Panel or menu opening: a rising swish under two soft notes. |
| [`ui_close`](#ui_close) | event | 6 | Panel or menu closing: a falling swish under the notes reversed. |
| [`ui_slider`](#ui_slider) | event | 6 | Slider detent: a short tick whose pitch follows `value` up the scale (`music/slider_steps` steps end to end). |
| [`ui_type`](#ui_type) | event | 6 | Text blip, one per letter: very short, on the scale step `value` picks (up to `music/slider_steps`). |
| [`ui_coin`](#ui_coin) | event | 6 | Coin: the two-note coin; with `count` a burst of coins scattering into a quick arpeggio. |
| [`ui_collect`](#ui_collect) | event | 6 | Collect or pick up: a fast triad run up to the fifth. |
| [`ui_combo`](#ui_combo) | event | 6 | Match or combo hit: a plucked note with its octave; raise `combo` per match and a chain climbs the scale. |
| [`ui_level_up`](#ui_level_up) | event | 6 | Level up or achievement: a two-octave arpeggio landing on a ringing chord with a sparkle on top, about 1.5 s. |
| [`ui_countdown`](#ui_countdown) | event | 6 | Countdown tick (3, 2, 1): a short held beep on the tonic. |
| [`ui_go`](#ui_go) | event | 6 | Countdown go: the tonic an octave up over its fifth, held longer. |
| [`ui_fanfare`](#ui_fanfare) | event | 6 | Reward fanfare: three pickup notes into a full chord over the tonic below, about 2 s. |

### `ui_hover`

*Event.* Pointer over a button: a soft, high, fading-in blip, the quietest of the kit.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_click`

*Event.* Click or tap: a short tick and tone on the tonic.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_toggle_on`

*Event.* Switch turned on: two quick notes rising root to fifth.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_toggle_off`

*Event.* Switch turned off: the same two notes falling, a little darker.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_confirm`

*Event.* Confirm or OK: the fifth resolving up to the tonic.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_cancel`

*Event.* Cancel or back: the third falling to the tonic, softer than confirm.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_error`

*Event.* Error or denied: two low, dark notes falling a scale step (a semitone in major), an octave under the kit.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_notify`

*Event.* Notification: a bright two-note chime that rings a little longer.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_open`

*Event.* Panel or menu opening: a rising swish under two soft notes.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_close`

*Event.* Panel or menu closing: a falling swish under the notes reversed.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_slider`

*Event.* Slider detent: a short tick whose pitch follows `value` up the scale (`music/slider_steps` steps end to end).

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale
- `value` (0.5): Slider position 0..1: the tick's pitch follows it up the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_type`

*Event.* Text blip, one per letter: very short, on the scale step `value` picks (up to `music/slider_steps`).

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale
- `value` (0): Pitch of this blip 0..1, snapped to the scale: randf() per letter babbles, a constant gives a speaker a voice

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_coin`

*Event.* Coin: the two-note coin; with `count` a burst of coins scattering into a quick arpeggio.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale
- `count` (0): Coins in the burst as n / 16 (0 or 1/16 = one coin, 1 = sixteen)

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_collect`

*Event.* Collect or pick up: a fast triad run up to the fifth.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_combo`

*Event.* Match or combo hit: a plucked note with its octave; raise `combo` per match and a chain climbs the scale.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_level_up`

*Event.* Level up or achievement: a two-octave arpeggio landing on a ringing chord with a sparkle on top, about 1.5 s.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_countdown`

*Event.* Countdown tick (3, 2, 1): a short held beep on the tonic.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_go`

*Event.* Countdown go: the tonic an octave up over its fifth, held longer.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `ui_fanfare`

*Event.* Reward fanfare: three pickup notes into a full chord over the tonic below, about 2 s.

Inputs:

- `power` (1): Light touch to a firm press: level and brightness
- `distance` (0): 0 = foreground UI, 1 = far off or behind a dialog (duller, quieter, roomier)
- `combo` (0): Streak or chain position as n / 16: each 1/16 raises the sound one step of the scale

Presets (6): `Default`, `Soft`, `Wooden`, `Glass`, `Retro`, `Sci-fi`

Params (16): `kit/style`, `music/key`, `music/scale`, `music/octave`, `music/tuning_cents`, `music/combo_max_steps`, `music/slider_steps`, `shape/brightness`, `shape/length`, `shape/speed`, `shape/click`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

## Family: chip

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`chip_sfx`](#chip_sfx) | event | 14 | Classic C64 game sound effects on an emulated SID chip, each a 50 Hz register script the way C64 games programmed them: jump, coin, power-up, extra life, zap, boom, hit, hurt, menu blip, select, pickup, game over and level start. |
| [`sid`](#sid) | continuous | 6 | An emulated C64 SID chip (6581 or 8580) played register by register: three voices (triangle, saw, pulse, noise and their combinations, ring modulation, hard sync, ADSR), the multimode resonant filter and the 4-bit volume. |

### `chip_sfx`

*Event.* Classic C64 game sound effects on an emulated SID chip, each a 50 Hz register script the way C64 games programmed them: jump, coin, power-up, extra life, zap, boom, hit, hurt, menu blip, select, pickup, game over and level start. `chip/model` picks the 6581 (dirty filter, thumps) or the 8580 (clean); every trigger varies a little.

Inputs:

- `power` (1): How strongly it plays: level
- `distance` (0): 0 = foreground, 1 = far off (duller and quieter)
- `pitch` (0.5): Transpose: 0.5 = as written, 0 / 1 = an octave down / up (a coin chain can climb with it)

Presets (14): `Default`, `Jump`, `Coin`, `Power-up`, `Extra life`, `Zap`, `Boom`, `Hit`, `Hurt`, `Menu blip`, `Select`, `Pickup`, `Game over`, `Level start`

Params (7): `sfx/kind`, `chip/model`, `chip/frame_rate`, `chip/adsr_bug`, `shape/speed`, `shape/variation`, `master/gain`

### `sid`

*Continuous.* An emulated C64 SID chip (6581 or 8580) played register by register: three voices (triangle, saw, pulse, noise and their combinations, ring modulation, hard sync, ADSR), the multimode resonant filter and the 4-bit volume. Params are the chip's registers in its own units and act at once; the gates are inputs.

Inputs:

- `v1/gate` (1): Key down (>= 0.5) gates the voice: attack, decay to sustain; key up releases
- `v2/gate` (1): Key down (>= 0.5) gates the voice: attack, decay to sustain; key up releases
- `v3/gate` (1): Key down (>= 0.5) gates the voice: attack, decay to sustain; key up releases

Presets (6): `Default`, `Pulse pad`, `Sync lead`, `Ring bell`, `Filter bass`, `Noise drum`

Params (41): `v1/freq`, `v1/pulse_width`, `v1/wave`, `v1/attack`, `v1/decay`, `v1/sustain`, `v1/release`, `v1/ring`, `v1/sync`, `v1/test`, `v2/freq`, `v2/pulse_width`, `v2/wave`, `v2/attack`, `v2/decay`, `v2/sustain`, `v2/release`, `v2/ring`, `v2/sync`, `v2/test`, `v3/freq`, `v3/pulse_width`, `v3/wave`, `v3/attack`, `v3/decay`, `v3/sustain`, `v3/release`, `v3/ring`, `v3/sync`, `v3/test`, `v3/off`, `filter/cutoff`, `filter/resonance`, `filter/mode`, `filter/v1`, `filter/v2`, `filter/v3`, `chip/model`, `chip/adsr_bug`, `master/volume`, `master/gain`

## Family: voice

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`babble`](#babble) | event | 8 | Dialogue babble: trigger once per character as the text types out, with the character in `letter` (its code / 128). |

### `babble`

*Event.* Dialogue babble: trigger once per character as the text types out, with the character in `letter` (its code / 128). Letters speak as themselves, so the same text always sounds the same; the seed, pitch, formants and style make each character's voice. Happy rises, sad falls, angry is harsh; `?` lifts the last syllable.

Inputs:

- `power` (1): Whisper .. shout: level and brightness
- `distance` (0): 0 = the speaker is right here, 1 = far off (duller, quieter)
- `letter` (0.76): The character, as its code / 128 (`ord(c) % 128 / 128.0`): letters speak, space and punctuation shape the melody
- `mood` (0.5): 0 sad (low, falling, slow) .. 0.5 neutral .. 1 happy (high, rising, lively)
- `anger` (0): 0 calm .. 1 angry: harsh, rough, loud, falling

Presets (8): `Default`, `Critter`, `Kid`, `Robot`, `Gruff`, `Elder`, `Ghost`, `Giant`

Params (11): `voice/style`, `voice/pitch_hz`, `voice/formant_shift`, `voice/range_semitones`, `voice/seed`, `voice/speed`, `voice/breath`, `voice/consonants`, `shape/variation`, `space/room`, `master/gain`

## Family: machines

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`train`](#train) | continuous | 5 | Train: the ta-dum ta-dum of every axle over the rail joints (tempo from speed, car length and car count), rolling roar, a diesel or electric drive, curve squeal, brakes with air, and a horn. |
| [`conveyor`](#conveyor) | continuous | 4 | Conveyor belt or roller line: motor hum and gear whine with load, belt rumble, rollers ticking, the splice thumping once a loop, items knocking. |
| [`press`](#press) | continuous | 4 | Stamping, forging or hydraulic press in a steady cycle: clutch, ram, a heavy landing with the die ringing, return and air blast, over a flywheel hum or a labouring pump. |
| [`clock`](#clock) | continuous | 5 | Clock escapement: a steady tick-tock of little click clusters over the ringing case. |
| [`gears`](#gears) | continuous | 5 | Gear train: teeth meshing (separate clicks when slow, a whine when fast, each tooth worn its own way), a ratchet pawl, a governor's whir. |
| [`music_box`](#music_box) | continuous | 5 | Music box: a pinned cylinder plucking a steel comb. |
| [`unlock`](#unlock) | event | 5 | A mechanism unlocking: tumblers clicking into place, gears, the bolt sliding back and its clunk, then a seal's hiss or a chime. |
| [`pneumatic`](#pneumatic) | event | 5 | Pneumatic piston or pressure release: the valve's click, the piston's clack at its stop, and the exhaust's hiss (short for a piston, seconds for a big release). |
| [`hydraulic`](#hydraulic) | continuous | 4 | Hydraulics: a pump whining and labouring under load, oil hiss while it moves, cylinder groan, relief-valve whistle against a stop, valve clunks. |
| [`elevator`](#elevator) | continuous | 4 | Lift ride: motor hum, rumble, a whoosh at every landing and knocks over the rail joints, brake click and clunk, an arrival chime, and a door driven by its position. |

### `train`

*Continuous.* Train: the ta-dum ta-dum of every axle over the rail joints (tempo from speed, car length and car count), rolling roar, a diesel or electric drive, curve squeal, brakes with air, and a horn.

Inputs:

- `speed` (0): Speed, 0 stopped .. 1 = train/max_kmh: clack tempo, roar
- `throttle` (0.3): Traction effort: diesel revs, electric inverter and motor load
- `curve` (0): Curve tightness: wheel squeal and flange noise
- `braking` (0): Brake application: shoe grind, squeal near a stop, air on apply and release
- `horn` (0): Horn or whistle: hold above 0 to sound it (its level)

Presets (5): `Default`, `Freight trackside`, `Electric commuter`, `Metro`, `Heritage line`

Params (28): `listen/view`, `listen/position`, `train/cars`, `train/car_m`, `train/bogie_m`, `train/wheelbase_m`, `train/max_kmh`, `track/joint_m`, `clack/level`, `clack/hz`, `clack/ring`, `clack/thump`, `rolling/level`, `rolling/hz`, `drive/kind`, `drive/level`, `drive/diesel_max_rpm`, `drive/diesel_cylinders`, `drive/electric_max_hz`, `drive/electric_inverter`, `squeal/level`, `squeal/hz`, `brake/level`, `brake/air`, `horn/kind`, `horn/level`, `horn/pitch_semitones`, `master/gain`

### `conveyor`

*Continuous.* Conveyor belt or roller line: motor hum and gear whine with load, belt rumble, rollers ticking, the splice thumping once a loop, items knocking.

Inputs:

- `speed` (0): Belt speed, 0 stopped .. 1 = belt/max_mps; the drive spins up and down
- `load` (0.3): How loaded the belt is: motor strain, rumble, items knocking

Presets (4): `Default`, `Baggage belt`, `Mine conveyor`, `Roller line`

Params (14): `belt/max_mps`, `belt/length_m`, `belt/rumble`, `belt/rumble_hz`, `belt/splice`, `rollers/diameter_m`, `rollers/level`, `rollers/hz`, `motor/rotation_hz`, `motor/level`, `motor/hum_hz`, `motor/gear_whine`, `items/level`, `master/gain`

### `press`

*Continuous.* Stamping, forging or hydraulic press in a steady cycle: clutch, ram, a heavy landing with the die ringing, return and air blast, over a flywheel hum or a labouring pump.

Inputs:

- `rate` (0.5): Strokes per minute, 0 stopped (idling) .. 1 = press/max_strokes_per_minute
- `force` (0.7): How hard it lands: a light stamp .. a full-tonnage blow

Presets (4): `Default`, `Hydraulic press`, `Drop forge`, `Desk stamp`

Params (15): `press/min_strokes_per_minute`, `press/max_strokes_per_minute`, `press/stroke_at`, `impact/level`, `impact/ring_hz`, `impact/ring`, `impact/thud_hz`, `clutch/level`, `slide/level`, `air/level`, `flywheel/level`, `flywheel/hz`, `pump/level`, `pump/hz`, `master/gain`

### `clock`

*Continuous.* Clock escapement: a steady tick-tock of little click clusters over the ringing case. Wall, alarm, mantel, grandfather clock or pocket watch.

Inputs:

- `speed` (0.5): Tempo: 0 stopped, 0.5 its own rate, 1 twice as fast
- `tension` (1): Spring wind: 1 fully wound; running down it ticks softer and less evenly, 0 stops

Presets (5): `Default`, `Alarm clock`, `Mantel clock`, `Grandfather clock`, `Pocket watch`

Params (13): `escapement/beats_per_second`, `escapement/beat_error`, `escapement/clicks`, `escapement/spacing_ms`, `escapement/after`, `escapement/tock_semitones`, `tick/hz`, `tick/ring`, `case/hz`, `case/level`, `case/ring`, `movement/level`, `master/gain`

### `gears`

*Continuous.* Gear train: teeth meshing (separate clicks when slow, a whine when fast, each tooth worn its own way), a ratchet pawl, a governor's whir. Clockwork, iron gates, winches, wind-up toys.

Inputs:

- `speed` (0): Rotation, 0 still .. 1 = gears/max_rev_per_second on the first wheel
- `load` (0.3): Torque: harder, louder tooth contacts

Presets (5): `Default`, `Iron gears`, `Ratchet winch`, `Wind-up toy`, `Wooden mill`

Params (14): `gears/max_rev_per_second`, `gears/teeth`, `gears/stages`, `gears/ratio`, `gears/grouping`, `gears/wear`, `gears/hz`, `gears/ring`, `gears/level`, `ratchet/teeth`, `ratchet/level`, `whir/level`, `whir/hz`, `master/gain`

### `music_box`

*Continuous.* Music box: a pinned cylinder plucking a steel comb. It slows, stumbles and stops as the spring runs down; the lid muffles it. Three original tunes and a generated one.

Inputs:

- `wind` (1): Spring: 1 fully wound .. 0 run down (slower, then stopped)
- `lid` (1): Lid: 0 closed (muffled) .. 1 open

Presets (5): `Default`, `Waltz`, `Carillon`, `Endless`, `Toy`

Params (9): `tune/kind`, `tune/notes_per_second`, `tune/root_hz`, `comb/ring`, `comb/overtone`, `comb/pluck`, `mechanism/level`, `mechanism/unsteady`, `master/gain`

### `unlock`

*Event.* A mechanism unlocking: tumblers clicking into place, gears, the bolt sliding back and its clunk, then a seal's hiss or a chime. Puzzle box, door lock, padlock, vault, stone door.

Inputs:

- `power` (1): How firmly it works: level and weight
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, quieter)
- `size` (0.5): 0 tiny (higher, quicker) .. 1 huge (lower, slower, heavier)

Presets (5): `Default`, `Door lock`, `Padlock`, `Vault door`, `Stone door`

Params (14): `lock/tumblers`, `lock/spacing_ms`, `lock/click_hz`, `mechanism/gears`, `mechanism/gear_ms`, `bolt/slide`, `bolt/slide_ms`, `bolt/clunk`, `bolt/clunk_hz`, `seal/hiss`, `chime/level`, `chime/hz`, `shape/variation`, `master/gain`

### `pneumatic`

*Event.* Pneumatic piston or pressure release: the valve's click, the piston's clack at its stop, and the exhaust's hiss (short for a piston, seconds for a big release).

Inputs:

- `power` (1): Air pressure: level and length of the hiss
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, quieter)
- `size` (0.5): 0 small (higher, quicker) .. 1 big (lower, slower)

Presets (5): `Default`, `Pressure release`, `Air tool`, `Heavy cylinder`, `Bus door`

Params (11): `valve/click`, `piston/clack`, `piston/ms`, `piston/hz`, `exhaust/level`, `exhaust/hz`, `exhaust/secs`, `exhaust/pipe`, `exhaust/pipe_hz`, `shape/variation`, `master/gain`

### `hydraulic`

*Continuous.* Hydraulics: a pump whining and labouring under load, oil hiss while it moves, cylinder groan, relief-valve whistle against a stop, valve clunks. Lifts, presses, robot arms.

Inputs:

- `motion` (0): How fast the cylinder moves (the valve's opening); clunks on start and stop
- `load` (0.3): Pressure: the pump labours and sags, the cylinder groans; high load with no motion opens the relief valve

Presets (4): `Default`, `Scissor lift`, `Robot arm`, `Sci-fi servo`

Params (12): `pump/hz`, `pump/level`, `pump/harmonics`, `pump/sag`, `pump/idle`, `flow/level`, `flow/hz`, `relief/level`, `relief/hz`, `creak/level`, `valve/level`, `master/gain`

### `elevator`

*Continuous.* Lift ride: motor hum, rumble, a whoosh at every landing and knocks over the rail joints, brake click and clunk, an arrival chime, and a door driven by its position.

Inputs:

- `speed` (0): Travel speed, 0 stopped .. 1 = car/max_mps (either direction)
- `door` (0): Door position, 0 shut .. 1 open: moving it runs the door motor

Presets (4): `Default`, `Freight lift`, `Old cage lift`, `Space station`

Params (15): `car/max_mps`, `car/floor_m`, `car/rail_m`, `car/rumble`, `car/floor_whoosh`, `car/rail_knock`, `motor/hz`, `motor/level`, `motor/inverter`, `brake/level`, `door/level`, `door/motor_hz`, `chime/level`, `chime/hz`, `master/gain`

## Family: vehicles

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`jet`](#jet) | continuous | 4 | Turbine engine with spool inertia, afterburner, wind and damage sputter. |
| [`hover`](#hover) | continuous | 3 | Anti-gravity craft field: pulsing hum, sub and sweeping shimmer. |
| [`combustion`](#combustion) | continuous | 9 | Piston engine: cylinders, rev inertia or game-driven RPM, exhaust resonance, backfires, blower, damage. |
| [`piston`](#piston) | continuous | 14 | Piston engine, physical model: firing order into two exhaust banks, pipe resonances, intake, valvetrain. |
| [`motor`](#motor) | continuous | 4 | Electric motor or servo: whine harmonics, inverter tone, gear mesh. |
| [`rotor`](#rotor) | continuous | 4 | Helicopter, propeller or fan: blade slap, blade thump, chopped wash, turbine whine. |
| [`scrape`](#scrape) | continuous | 3 | Hull grinding along a wall: metallic screech, chatter, sparks and rumble. |
| [`tyre`](#tyre) | continuous | 3 | Tyres rolling and sliding: dirt, gravel, sand, mud, rock. |

### `jet`

*Continuous.* Turbine engine with spool inertia, afterburner, wind and damage sputter.

Inputs:

- `throttle` (0): Engine throttle; RPM follows with spool inertia
- `boost` (0): Afterburner amount
- `speed` (0): Airspeed, drives the wind layer
- `damage` (0): Random sputtering drop-outs

Presets (4): `Default`, `Heavy`, `Turbine`, `Scramjet`

Params (25): `spool/up`, `spool/down`, `spool/idle_rpm`, `spool/boost_rpm`, `whine/hz`, `whine/level`, `whine/detune_cents`, `whine/shaft`, `roar/level`, `roar/hz`, `roar/resonance`, `roar/rumble_hz`, `roar/rumble`, `roar/drive`, `tube/ms`, `tube/feedback`, `tube/mix`, `hiss/level`, `hiss/hz`, `burner/level`, `burner/drive`, `burner/thrum_hz`, `wind/level`, `wind/hz`, `master/gain`

### `hover`

*Continuous.* Anti-gravity craft field: pulsing hum, sub and sweeping shimmer.

Inputs:

- `thrust` (0.3): Field power; raises pitch, brightness and pulse rate
- `height` (0.5): 0 = hugging the ground (more sub, faster pulse)
- `strain` (0): Overload growl, e.g. hard cornering or damage

Presets (3): `Default`, `Heavy hauler`, `Scout`

Params (13): `core/hz`, `core/detune_cents`, `core/level`, `core/sub`, `core/response`, `field/pulse_hz`, `field/pulse_depth`, `field/shimmer`, `field/shimmer_hz`, `field/sweep_ms`, `field/sweep_feedback`, `strain/drive`, `master/gain`

### `combustion`

*Continuous.* Piston engine: cylinders, rev inertia or game-driven RPM, exhaust resonance, backfires, blower, damage.

Inputs:

- `throttle` (0): Combustion intensity; also drives the revs (with inertia) unless engine/external_rpm is on
- `load` (0.3): Engine load: louder, fuller, more intake
- `rpm` (0): Revs 0..1 between idle_rpm and max_rpm, used when engine/external_rpm is on (gears, limiter, clutch)
- `damage` (0): Wrecked engine: misfires, a dead cylinder, rattle, exhaust-leak hiss, louder backfires
- `boost` (0): Nitro / blower boost: supercharger whine and extra drive

Presets (9): `Default`, `V8 muscle`, `Motorbike`, `Diesel truck`, `Lawnmower`, `Blown V8`, `Buggy flat-four`, `Dirt bike 2-stroke`, `Rattletrap V8`

Params (37): `engine/cylinders`, `engine/idle_rpm`, `engine/max_rpm`, `engine/rev_up`, `engine/rev_down`, `engine/roughness`, `engine/pulse_sharpness`, `engine/combustion_noise`, `exhaust/hz`, `exhaust/resonance`, `exhaust/drive`, `exhaust/overrun_burble`, `intake/level`, `master/gain`, `engine/external_rpm`, `engine/cycle`, `engine/cam_lope`, `engine/rev_limiter`, `exhaust/backfire`, `blower/level`, `blower/ratio`, `boost/drive`, `damage/wear`, `damage/misfire`, `damage/rattle`, `damage/exhaust_leak`, `engine/fire_spread`, `exhaust/pipe_level`, `exhaust/pipe_hz`, `exhaust/pipe_ring`, `exhaust/tone_hz`, `mechanical/clatter`, `mechanical/clatter_hz`, `mechanical/noise`, `exhaust/low_cut_hz`, `exhaust/muffler`, `exhaust/muffler_secs`

### `piston`

*Continuous.* Piston engine, physical model: firing order into two exhaust banks, pipe resonances, intake, valvetrain. Stereo.

Inputs:

- `throttle` (0): How hard it burns; also drives the revs (with inertia) unless engine/external_rpm is on
- `load` (0.3): Engine load: louder and fuller
- `rpm` (0): Revs 0..1 between idle_rpm and max_rpm, used when engine/external_rpm is on (gears, limiter, clutch)
- `damage` (0): Wrecked engine: misfires, a dead cylinder, rattle, exhaust-leak hiss, louder backfires
- `boost` (0): Nitro / blower boost: supercharger whine and extra drive

Presets (14): `Default`, `Stock V8`, `Muscle V8`, `Blown V8`, `Flat-plane V8`, `Boxer rumble`, `Inline four`, `Diesel six`, `Heavy truck`, `War rig V8`, `Two-stroke diesel V8`, `Tank V12`, `V-twin`, `Thumper`

Params (48): `engine/layout`, `engine/idle_rpm`, `engine/max_rpm`, `engine/rev_up`, `engine/rev_down`, `engine/external_rpm`, `engine/roughness`, `engine/cam_lope`, `engine/rev_limiter`, `pulse/degrees`, `pulse/turbulence`, `pulse/steepening`, `exhaust/header_m`, `exhaust/length_m`, `exhaust/resonance`, `exhaust/muffling`, `exhaust/crossover`, `exhaust/unequal_ms`, `exhaust/interference`, `exhaust/drive`, `exhaust/overrun_burble`, `exhaust/backfire`, `intake/level`, `intake/hz`, `mechanical/valvetrain`, `mechanical/block`, `mechanical/fan`, `blower/level`, `blower/ratio`, `boost/drive`, `damage/wear`, `damage/misfire`, `damage/rattle`, `damage/exhaust_leak`, `engine/cycle`, `engine/jake_brake`, `mechanical/clatter`, `turbo/level`, `turbo/hz`, `turbo/lag_s`, `turbo/blowoff`, `stereo/width`, `master/gain`, `engine/hunt`, `engine/hunt_hz`, `engine/closed_quiet_db`, `exhaust/closed_dark`, `exhaust/bank_pairing`

### `motor`

*Continuous.* Electric motor or servo: whine harmonics, inverter tone, gear mesh.

Inputs:

- `speed` (0): Target speed; the rotor follows with spin inertia
- `load` (0.3): Torque demand: louder, more gear and inverter noise

Presets (4): `Default`, `Servo`, `EV drivetrain`, `Drone prop`

Params (10): `motor/max_hz`, `motor/spin_up`, `motor/spin_down`, `motor/whine`, `motor/harmonics`, `inverter/hz`, `inverter/level`, `gears/ratio`, `gears/level`, `master/gain`

### `rotor`

*Continuous.* Helicopter, propeller or fan: blade slap, blade thump, chopped wash, turbine whine.

Inputs:

- `rpm` (0): Rotor speed target; follows with spin inertia
- `load` (0.5): Blade pitch / lift: heavier slap and thump

Presets (4): `Default`, `Attack chopper`, `Propeller plane`, `Ceiling fan`

Params (17): `rotor/blades`, `rotor/max_blade_hz`, `rotor/spin_up`, `rotor/spin_down`, `rotor/sharpness`, `rotor/thump`, `wash/chop`, `wash/level`, `wash/hz`, `turbine/level`, `turbine/hz`, `master/gain`, `slap/level`, `slap/ms`, `slap/noise`, `slap/hz`, `slap/jitter`

### `scrape`

*Continuous.* Hull grinding along a wall: metallic screech, chatter, sparks and rumble.

Inputs:

- `pressure` (0): How hard the hull is pressed against the wall; 0 is silent
- `speed` (0.6): Sliding speed: pitch, chatter rate and spark count

Presets (3): `Default`, `Heavy hull`, `Wing tip`

Params (9): `metal/hz`, `metal/resonance`, `metal/wander`, `metal/level`, `metal/chatter`, `sparks/per_second`, `sparks/level`, `rumble/level`, `master/gain`

### `tyre`

*Continuous.* Tyres rolling and sliding: dirt, gravel, sand, mud, rock. One per vehicle; sum its wheels into the inputs.

Inputs:

- `speed` (0): Rolling speed 0..1
- `slip` (0): Sliding sideways or spinning 0..1
- `load` (0.5): Weight on the tyres: 0 a bike, 1 a war rig (louder, lower)
- `surface` (0): 0 packed dirt, 0.25 gravel, 0.5 sand, 0.75 mud, 1 rock/tarmac; in-between values blend neighbours
- `snow` (0): 0 bare ground (as `surface` says), 0.33 packed snow, 0.67 powder, 1 ice; in-between values blend neighbours

Presets (3): `Default`, `Knobbly`, `Road tyre`

Params (19): `road/rumble`, `road/roar`, `tread/hum`, `tread/hz`, `gravel/crunch`, `gravel/hz`, `gravel/stones`, `sand/hiss`, `mud/squelch`, `rock/squeal`, `rock/squeal_hz`, `slide/level`, `snow/crunch`, `snow/squeak`, `snow/powder_hush`, `snow/powder_whump`, `ice/hum`, `ice/scrape`, `master/gain`

## Family: sport

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`skate`](#skate) | continuous | 3 | A skater's blades on ice: the cut of each stride, a faint singing glide, a thick spray on the edges. |

### `skate`

*Continuous.* A skater's blades on ice: the cut of each stride, a faint singing glide, a thick spray on the edges. One per skater.

Inputs:

- `speed` (0): 0 standing, 1 flat out
- `push` (1): 1 while striding, 0 gliding
- `edge` (0): Carving hard or stopping: the spray of shaved ice
- `surface` (0): 0 fresh ice, 1 cut-up late-period ice: rougher and grainier

Presets (3): `Default`, `Close up`, `Goalie`

Params (9): `stride/hz`, `stride/cut`, `blade/hz`, `blade/top_hz`, `blade/grain`, `glide/level`, `glide/sing_hz`, `edge/spray`, `master/gain`

## Family: ambient

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`electric`](#electric) | continuous | 4 | Transformer hum, force field or faulty wiring: hum, buzz, flicker and arcs. |
| [`drone`](#drone) | continuous | 3 | Tension bed for horror and suspense: consonant at rest, dissonant and restless under tension. |
| [`crowd`](#crowd) | continuous | 5 | Crowd walla from a few people to a stadium: people talking, laughing, whooping and whistling; excitement adds cheering, clapping and roar. |
| [`radio`](#radio) | continuous | 3 | Radio static and interference; `activity` alone works as a geiger counter. |
| [`siren`](#siren) | continuous | 4 | Emergency siren, klaxon or base alarm; urgency speeds it up. |

### `electric`

*Continuous.* Transformer hum, force field or faulty wiring: hum, buzz, flicker and arcs.

Inputs:

- `power` (0.6): Overall field strength
- `instability` (0.2): Flicker and arcing

Presets (4): `Default`, `Force field`, `Substation`, `Tesla coil`

Params (10): `hum/hz`, `hum/level`, `hum/brightness`, `hum/buzz`, `hum/beat_hz`, `hum/flicker`, `arcs/per_second`, `arcs/level`, `arcs/hz`, `master/gain`

### `drone`

*Continuous.* Tension bed for horror and suspense: consonant at rest, dissonant and restless under tension.

Inputs:

- `tension` (0.2): Brings in dissonant partials, tremolo and air
- `darkness` (0.5): Closes the top end and deepens the sub

Presets (3): `Default`, `Deep space`, `Dread`

Params (9): `drone/root_hz`, `drone/detune_cents`, `drone/dissonance`, `drone/motion_hz`, `drone/sub`, `drone/drive`, `air/level`, `air/hz`, `master/gain`

### `crowd`

*Continuous.* Crowd walla from a few people to a stadium: people talking, laughing, whooping and whistling; excitement adds cheering, clapping and roar. Reactions for sport: groan, boo, a clapping chant, a goal swell.

Inputs:

- `size` (0.5): A few voices to a packed arena
- `excitement` (0.1): Murmur to cheering roar
- `groan` (0): Raise it to make the crowd groan once (a near miss): an 'ooohh' over about a second. Lower it again before the next one
- `boo` (0): Hold it up and the crowd boos
- `chant` (0): Hold it up for a clapping chant: clap, clap, clap-clap-clap, with a shout on the first two
- `goal` (0): Hold it up after a goal: the roar swells for about a second, holds, and dies away after you lower it

Presets (5): `Default`, `Tavern`, `Stadium`, `Arena`, `Festival`

Params (28): `murmur/formant_hz`, `murmur/spread_octaves`, `murmur/syllable_hz`, `murmur/level`, `cheer/level`, `cheer/hz`, `cheer/roar`, `master/gain`, `horns/per_minute`, `horns/level`, `cheer/dark`, `arena/room`, `reactions/level`, `chant/bpm`, `murmur/voiced`, `murmur/pitch_hz`, `murmur/swell`, `cheer/roar_hz`, `master/low_cut_hz`, `master/high_cut_hz`, `calls/per_second`, `calls/level`, `calls/woo_hz`, `calls/laughter`, `whistles/per_minute`, `whistles/level`, `claps/per_second`, `claps/level`

### `radio`

*Continuous.* Radio static and interference; `activity` alone works as a geiger counter.

Inputs:

- `interference` (0.5): Hiss, whistle and hum level
- `activity` (0.2): Click rate (geiger counter, sparks on the line)

Presets (3): `Default`, `Geiger counter`, `Shortwave`

Params (9): `hiss/level`, `hiss/hz`, `clicks/per_second`, `clicks/level`, `whistle/hz`, `whistle/level`, `whistle/drift_hz`, `hum/level`, `master/gain`

### `siren`

*Continuous.* Emergency siren, klaxon or base alarm; urgency speeds it up.

Inputs:

- `active` (1): Gate: 1 = sounding
- `urgency` (0): Speeds up the cycle up to 4x

Presets (4): `Default`, `Police yelp`, `Euro two-tone`, `Reactor alarm`

Params (9): `siren/mode`, `siren/low_hz`, `siren/high_hz`, `siren/rate_hz`, `siren/brightness`, `horn/hz`, `horn/resonance`, `siren/voices`, `master/gain`

## Family: fx

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`beam`](#beam) | continuous | 3 | Held laser or energy beam: hold `firing` while the weapon is on. |
| [`laser`](#laser) | event | 4 | Laser shot: a bright tone diving several octaves in a few hundredths of a second, with a zing on top. |
| [`plasma`](#plasma) | event | 3 | Energy bolt: an FM zap that dives in pitch, sizzle and a thump. |
| [`cannon`](#cannon) | event | 3 | One round of an auto-cannon; retrigger it for bursts. |
| [`rocket`](#rocket) | event | 3 | Missile launch: ignition snap, a whoosh that falls away, thrust and hiss. |
| [`mine_drop`](#mine_drop) | event | 3 | Mine released behind the ship: latch clunk, a short falling whoosh, then three arming beeps. |
| [`mine_blast`](#mine_blast) | event | 3 | Mine going off: a hard crack, a short fat body and a spray of ringing metal shrapnel. |
| [`explosion`](#explosion) | event | 4 | Layered blast: crack, swept body, sub drop, rumble and a debris tail. |
| [`fuel_blast`](#fuel_blast) | event | 4 | A vehicle's fuel tank going up: the shock, two deep thumps as the tank bursts and the vapour catches, a ragged roar of fire, and a long roll coming back off the land. |
| [`impact`](#impact) | event | 3 | Hull collision: thud, crunch and the ring of struck metal (a different object every time). |
| [`shield_hit`](#shield_hit) | event | 2 | Shield absorbing a hit: a blooming FM tone, glassy shimmer and a soft thump. |
| [`shield_up`](#shield_up) | event | 2 | Shield powering up: a rising swell with glassy shimmer and sparkle. |
| [`lock_on`](#lock_on) | event | 2 | Missile lock acquired: three quick pips, then a held tone. |
| [`emp`](#emp) | event | 2 | Electro bolt: crackling discharge over a diving FM tone and a mains buzz. |
| [`quake`](#quake) | event | 2 | Ground-shaking shockwave: a sinking sub, heavy rumble and falling rubble. |
| [`boost`](#boost) | event | 3 | Speed pad: a rising whoosh and tone, with a kick as it hits. |
| [`airbrake`](#airbrake) | event | 1 | Air brake deploying: a burst of hiss, a servo whine and the flap thunking out. |
| [`pickup`](#pickup) | event | 3 | Weapon pad: three rising FM chimes with a sparkle on top. |
| [`beep`](#beep) | event | 4 | Race UI tone: countdown, lock-on, warning. |
| [`bell`](#bell) | event | 3 | Struck bell: a strike, then inharmonic partials that ring for seconds, each pair beating slowly. |
| [`finish`](#finish) | event | 3 | Race finished: four rising chime notes into a held, shimmering chord. |
| [`metal_crash`](#metal_crash) | event | 4 | Vehicle into vehicle or wall: crunch, sheet metal tearing, ringing panels, loose parts rattling after. |
| [`mud_splash`](#mud_splash) | event | 3 | Wheels into a mud pool or a water crossing: slap, a rush of spray, squelch and splatter. |
| [`suspension_thud`](#suspension_thud) | event | 3 | Big landing: springs bottoming out on the bump stops, lower and boomier than impact. |
| [`debris`](#debris) | event | 3 | Bits of metal and glass raining down after an explosion, about 1.5 s. |
| [`rock_hit`](#rock_hit) | event | 3 | Rock or boulder strike: a stony crack, a short dry body and flying chips. |
| [`puck_stick`](#puck_stick) | event | 6 | Stick on puck: the tick of the blade, the knock of the shaft, a little flex. |
| [`puck_boards`](#puck_boards) | event | 3 | Puck into the boards: a hollow thud and the dasher rattling. |
| [`puck_glass`](#puck_glass) | event | 2 | Puck against the glass: a dull boom and the pane shivering. |
| [`puck_post`](#puck_post) | event | 3 | Puck off the post: a short ping of steel tube, not a bell. |
| [`puck_pad`](#puck_pad) | event | 3 | Puck into the goalie: the thump of a leg pad, or the pop of the glove. |
| [`goal_horn`](#goal_horn) | event | 3 | Goal horn: a chord of big air horns that swells, holds about two seconds and rings round the arena, with the building shaking under it. |
| [`buzzer`](#buzzer) | event | 3 | End-of-period buzzer: harsh, flat and steady for a little over a second. |
| [`organ_charge`](#organ_charge) | event | 3 | Arena organ: the six-note "Charge!" call, about two seconds. |
| [`organ_lets_go`](#organ_lets_go) | event | 2 | Arena organ prompt: two chords for "Let's go", then the crowd's two claps. |

### `beam`

*Continuous.* Held laser or energy beam: hold `firing` while the weapon is on.

Inputs:

- `firing` (0): 1 while the beam is on; it snaps on and releases quickly
- `intensity` (0.6): Beam power: pitch, edge and sizzle

Presets (3): `Default`, `Mining laser`, `Tractor beam`

Params (10): `beam/hz`, `beam/edge`, `beam/ring_ratio`, `sizzle/hz`, `sizzle/level`, `sizzle/crackle_per_second`, `beam/sub`, `beam/attack_ms`, `beam/release_ms`, `master/gain`

### `laser`

*Event.* Laser shot: a bright tone diving several octaves in a few hundredths of a second, with a zing on top.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (4): `Default`, `Heavy laser`, `Needle`, `Charged shot`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `plasma`

*Event.* Energy bolt: an FM zap that dives in pitch, sizzle and a thump.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Heavy cannon`, `Pulse rifle`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `cannon`

*Event.* One round of an auto-cannon; retrigger it for bursts.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Heavy`, `Rattle`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `rocket`

*Event.* Missile launch: ignition snap, a whoosh that falls away, thrust and hiss.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Heavy missile`, `Dart`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `mine_drop`

*Event.* Mine released behind the ship: latch clunk, a short falling whoosh, then three arming beeps.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Heavy mine`, `Cluster`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `mine_blast`

*Event.* Mine going off: a hard crack, a short fat body and a spray of ringing metal shrapnel.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Proximity cluster`, `Magnetic mine`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `explosion`

*Event.* Layered blast: crack, swept body, sub drop, rumble and a debris tail.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (4): `Default`, `Ship destroyed`, `Mine`, `Depth charge`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `fuel_blast`

*Event.* A vehicle's fuel tank going up: the shock, two deep thumps as the tank bursts and the vapour catches, a ragged roar of fire, and a long roll coming back off the land. Lower, longer and rougher than `explosion`.

Inputs:

- `power` (1): A jerrycan to a full tank: level, length and depth
- `distance` (0): 0 = right beside you, 1 = far off (the crack goes first, the boom carries)

Presets (4): `Default`, `Tanker`, `Fuel drum`, `Canyon`

Params (9): `blast/size`, `blast/depth`, `blast/punch`, `blast/roar`, `blast/tail`, `blast/echo`, `blast/brightness`, `blast/variation`, `master/gain`

### `impact`

*Event.* Hull collision: thud, crunch and the ring of struck metal (a different object every time).

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Heavy slam`, `Glancing`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `shield_hit`

*Event.* Shield absorbing a hit: a blooming FM tone, glassy shimmer and a soft thump.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Overload`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `shield_up`

*Event.* Shield powering up: a rising swell with glassy shimmer and sparkle.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Autopilot engage`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `lock_on`

*Event.* Missile lock acquired: three quick pips, then a held tone.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Incoming!`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `emp`

*Event.* Electro bolt: crackling discharge over a diving FM tone and a mains buzz.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Short circuit`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `quake`

*Event.* Ground-shaking shockwave: a sinking sub, heavy rumble and falling rubble.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Tremor`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `boost`

*Event.* Speed pad: a rising whoosh and tone, with a kick as it hits.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Turbo`, `Nudge`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `airbrake`

*Event.* Air brake deploying: a burst of hiss, a servo whine and the flap thunking out.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (1): `Default`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `pickup`

*Event.* Weapon pad: three rising FM chimes with a sparkle on top.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Rare item`, `Energy cell`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `beep`

*Event.* Race UI tone: countdown, lock-on, warning. Presets change its pitch and length.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (4): `Default`, `Go`, `Lock-on`, `Warning`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `bell`

*Event.* Struck bell: a strike, then inharmonic partials that ring for seconds, each pair beating slowly.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Large bell`, `Glass chime`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `finish`

*Event.* Race finished: four rising chime notes into a held, shimmering chord.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `New record`, `Lap`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `metal_crash`

*Event.* Vehicle into vehicle or wall: crunch, sheet metal tearing, ringing panels, loose parts rattling after.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (4): `Default`, `Side swipe`, `T-bone`, `Rollover`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `mud_splash`

*Event.* Wheels into a mud pool or a water crossing: slap, a rush of spray, squelch and splatter.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Water crossing`, `Deep mud`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `suspension_thud`

*Event.* Big landing: springs bottoming out on the bump stops, lower and boomier than impact.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `War rig`, `Bike`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `debris`

*Event.* Bits of metal and glass raining down after an explosion, about 1.5 s.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Glass`, `Scrap metal`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `rock_hit`

*Event.* Rock or boulder strike: a stony crack, a short dry body and flying chips.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Boulder`, `Pebble`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `puck_stick`

*Event.* Stick on puck: the tick of the blade, the knock of the shaft, a little flex. Presets from a soft pass to a slap shot.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (6): `Default`, `Pass`, `Receive`, `Wrist`, `Slap`, `Poke`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `puck_boards`

*Event.* Puck into the boards: a hollow thud and the dasher rattling.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Body check`, `Light`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `puck_glass`

*Event.* Puck against the glass: a dull boom and the pane shivering.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Hard`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `puck_post`

*Event.* Puck off the post: a short ping of steel tube, not a bell.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Crossbar`, `Glancing`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `puck_pad`

*Event.* Puck into the goalie: the thump of a leg pad, or the pop of the glove.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Glove`, `Blocker`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `goal_horn`

*Event.* Goal horn: a chord of big air horns that swells, holds about two seconds and rings round the arena, with the building shaking under it.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Ship's horn`, `Short blast`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `buzzer`

*Event.* End-of-period buzzer: harsh, flat and steady for a little over a second.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Shot clock`, `Long`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `organ_charge`

*Event.* Arena organ: the six-note "Charge!" call, about two seconds.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (3): `Default`, `Fast`, `Grand`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

### `organ_lets_go`

*Event.* Arena organ prompt: two chords for "Let's go", then the crowd's two claps. One bar at 120 bpm.

Inputs:

- `power` (1): Glancing hit to full blast: level, size and brightness
- `distance` (0): 0 = on top of the listener, 1 = far off (duller, roomier)

Presets (2): `Default`, `Fast`

Params (9): `shape/size`, `shape/pitch_semitones`, `shape/brightness`, `shape/punch`, `shape/variation`, `space/amount`, `space/tail`, `space/width`, `master/gain`

## Family: cozy

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`chop`](#chop) | event | 5 | An axe into a log: the blade's bite, the log's dull thock and, with `split`, the crack of the fibres and the two halves falling and bouncing. |
| [`saw`](#saw) | continuous | 5 | A hand saw through wood: strokes back and forth (the push cuts louder than the pull), the teeth rasping at a rate that follows the blade's speed, the blade's faint ring and the wood under it. |
| [`hammer`](#hammer) | event | 4 | A hammer on a nail: the nail's ring rises in pitch and shortens as it goes in (its free length shrinks), the hammer's tink, and the board's thud, which takes over on the last blows. |
| [`sizzle`](#sizzle) | continuous | 6 | Food in a hot pan: a dense hiss of tiny bursts that swells and settles, spits of water and fat, and the oil bubbling under it. |
| [`boil`](#boil) | continuous | 5 | A pot on the stove: the hiss of heating water, the first bubbles of a simmer, then a rolling boil of bursting bubbles and churning water; with the lid on it is muffled and the lid rattles. |
| [`kettle`](#kettle) | continuous | 5 | A kettle on the stove: the water's rising roar and ticking as it heats, a lull just before the boil, then the whistle, breathy at first and rising to a full, wavering two-tone shriek. |
| [`door`](#door) | event | 7 | A wooden door opening (the latch, then the hinge creaking through the swing) or closing (a shorter creak and the slam into the frame, the latch catching). |
| [`shop_bell`](#shop_bell) | event | 5 | The bell over a shop door: a small brass bell on a coiled spring, struck again and again as the spring bounces, each strike softer. |
| [`coins`](#coins) | event | 5 | Coins: dropped on a wooden counter (each lands with a tick and a ring, some bounce, and now and then one spins down faster and faster) or jingled in a cloth purse (muffled clinks in bursts and the cloth's rustle). |
| [`dig`](#dig) | event | 5 | Digging garden soil: a spade pushed in (a crunch that builds, the blade's dull tick, a thud) and the spadeful thrown aside, or a hoe's chop and drag. |
| [`watering_can`](#watering_can) | continuous | 5 | A watering can over a bed: a shower of drops from the rose pattering on soil (dull) or leaves (crisp), a puddle plinking as the soil gets wet. |
| [`harvest`](#harvest) | event | 5 | Harvesting: a root crop pulled from the soil (roots tearing in a building crunch with little snaps, the pop as it comes free, crumbs falling, the leaves) or fruit picked (the plant shaking, the stem snapping). |
| [`rustle`](#rustle) | continuous | 5 | Moving through tall grass or a crop field: a swish of leaves with every step, crisper when dry, and stalks knocking in thick crops. |
| [`fishing_cast`](#fishing_cast) | event | 4 | A cast: the rod's whoosh as the tip sweeps past, the line running off the reel in fine fast ticks that slow down, and the lure landing out on the water. |
| [`reel`](#reel) | continuous | 4 | A fishing reel: cranking in (clicks at the crank's rate, the gears' whir) and, when a fish takes line, the drag's fast ratchet screaming. |
| [`bobber`](#bobber) | event | 4 | A fishing float: it lands with a small plop (a slap, the cavity's bubble, droplets falling back), or, with `bite`, twitches in little nibbles and is pulled under with a gulp. |
| [`fish_splash`](#fish_splash) | event | 4 | A hooked fish thrashing at the surface: slaps of its body and tail, each with a gulp of air and a spray of droplets falling back. |
| [`windmill`](#windmill) | continuous | 4 | A wooden windmill turning: a whoosh as each sail sweeps down past you, the cap and shaft creaking once a turn, the wooden gears' teeth knocking and, with `load`, the millstones grinding. |
| [`water_wheel`](#water_wheel) | continuous | 4 | A wooden water wheel: each paddle slapping into the race in a steady rhythm, water pouring off the buckets, drips plinking, a wooden thunk and the axle creaking once a turn. |
| [`cart`](#cart) | continuous | 5 | A wooden cart or wagon on a path: the wheels' rumble, gravel crunching or cobbles knocking under them, the load and boards rattling over bumps and the axle squeaking once a turn. |

### `chop`

*Event.* An axe into a log: the blade's bite, the log's dull thock and, with `split`, the crack of the fibres and the two halves falling and bouncing. Bigger logs are lower; every swing differs.

Inputs:

- `power` (1): A tap .. a full swing: level and brightness
- `distance` (0): 0 = right here, 1 = across the yard (duller, quieter)
- `size` (0.5): 0 kindling .. 1 a thick round: lower, longer
- `split` (0): 0 the axe bites in and sticks .. 1 the log splits: a crack and the halves falling (chance in between)

Presets (5): `Default`, `Firewood`, `Hardwood`, `Soft pine`, `Woodshed`

Params (7): `wood/pitch_semitones`, `wood/hardness`, `chop/bite`, `split/pieces`, `shape/variation`, `space/room`, `master/gain`

### `saw`

*Continuous.* A hand saw through wood: strokes back and forth (the push cuts louder than the pull), the teeth rasping at a rate that follows the blade's speed, the blade's faint ring and the wood under it. `speed` 0 stops.

Inputs:

- `speed` (0.6): 0 stopped .. 1 sawing fast: strokes per second and the rasp's pitch
- `pressure` (0.6): Light .. bearing down: level, grit and a lower rasp
- `size` (0.5): 0 a thin batten .. 1 a thick log: longer strokes, a deeper body
- `distance` (0): 0 right here .. 1 across the yard

Presets (5): `Default`, `Crosscut`, `Rip saw`, `Bow saw on a log`, `Workshop`

Params (7): `stroke/rate_hz`, `stroke/pull`, `teeth/per_cm`, `blade/ring`, `wood/hz`, `space/room`, `master/gain`

### `hammer`

*Event.* A hammer on a nail: the nail's ring rises in pitch and shortens as it goes in (its free length shrinks), the hammer's tink, and the board's thud, which takes over on the last blows. Drive `depth` up blow by blow.

Inputs:

- `power` (1): A tap .. a full blow
- `distance` (0): 0 = right here, 1 = across the yard
- `depth` (0.3): How far the nail is in: 0 just started (rings) .. 1 flush (a dull thud). Raise it blow by blow
- `size` (0.5): 0 a tack .. 1 a big spike

Presets (4): `Default`, `Fence post`, `Workbench`, `Roof shingle`

Params (7): `nail/pitch_semitones`, `nail/ring`, `board/level`, `board/hz`, `shape/variation`, `space/room`, `master/gain`

### `sizzle`

*Continuous.* Food in a hot pan: a dense hiss of tiny bursts that swells and settles, spits of water and fat, and the oil bubbling under it. `heat` 0 is a cold pan.

Inputs:

- `heat` (0.7): 0 a cold pan .. 0.3 gentle .. 1 searing: rate and level of everything
- `amount` (0.5): A little .. a full pan: level and density
- `wetness` (0.4): Dry .. wet food (just dropped in, or water splashed): more spits and a louder burst
- `distance` (0): 0 at the stove .. 1 the next room

Presets (6): `Default`, `Bacon`, `Eggs`, `Steak`, `Stir fry`, `Pancake`

Params (7): `hiss/hz`, `hiss/level`, `spit/per_second`, `spit/level`, `oil/level`, `space/room`, `master/gain`

### `boil`

*Continuous.* A pot on the stove: the hiss of heating water, the first bubbles of a simmer, then a rolling boil of bursting bubbles and churning water; with the lid on it is muffled and the lid rattles.

Inputs:

- `heat` (0.7): 0 still .. 0.3 heating (a faint hiss) .. 0.5 simmering .. 1 a rolling boil
- `size` (0.5): 0 a small saucepan .. 1 a big stock pot: bigger, lower bubbles
- `lid` (0): 0 no lid .. 1 lid on: muffled, and the lid rattles at a hard boil
- `distance` (0): 0 at the stove .. 1 the next room

Presets (5): `Default`, `Saucepan`, `Stock pot`, `Cauldron`, `Porridge`

Params (6): `bubbles/mm`, `bubbles/level`, `churn/level`, `lid/rattle`, `space/room`, `master/gain`

### `kettle`

*Continuous.* A kettle on the stove: the water's rising roar and ticking as it heats, a lull just before the boil, then the whistle, breathy at first and rising to a full, wavering two-tone shriek.

Inputs:

- `heat` (0.5): 0 cold .. 0.6 roaring .. 0.8 the lull .. 0.85 starts to whistle .. 1 full whistle
- `distance` (0): 0 at the stove .. 1 the next room

Presets (5): `Default`, `Stovetop`, `Shrill`, `Old copper`, `Electric`

Params (6): `whistle/hz`, `whistle/level`, `whistle/second`, `roar/level`, `space/room`, `master/gain`

### `door`

*Event.* A wooden door opening (the latch, then the hinge creaking through the swing) or closing (a shorter creak and the slam into the frame, the latch catching). Stick-slip creaks glide with the swing; harder is faster and louder.

Inputs:

- `power` (0.5): How hard: a gentle push (slow, long creak) .. flung or slammed
- `distance` (0): 0 = right here, 1 = down the hall
- `action` (0): 0 open (latch, then the swing) .. 1 close (the swing, then the slam)
- `size` (0.5): 0 a cupboard door .. 0.5 a house door .. 1 a barn door: lower, slower

Presets (7): `Default`, `Cottage door`, `Old creaky`, `Oiled`, `Barn door`, `Cupboard`, `Garden gate`

Params (8): `hinge/creak`, `hinge/creak_hz`, `panel/hz`, `latch/level`, `latch/metal`, `shape/variation`, `space/room`, `master/gain`

### `shop_bell`

*Event.* The bell over a shop door: a small brass bell on a coiled spring, struck again and again as the spring bounces, each strike softer. With `bells/count` above 1, a jingle of several.

Inputs:

- `power` (0.8): How hard the door knocks it: a tinkle .. a long jangle
- `distance` (0): 0 = right here, 1 = from the back room
- `size` (0.5): 0 a tiny bell .. 1 a big one: lower, longer

Presets (5): `Default`, `Shop door`, `Jingle bells`, `Brass bell`, `Tiny`

Params (8): `bell/pitch_semitones`, `bell/ring`, `spring/bounces`, `spring/hz`, `bells/count`, `shape/variation`, `space/room`, `master/gain`

### `coins`

*Event.* Coins: dropped on a wooden counter (each lands with a tick and a ring, some bounce, and now and then one spins down faster and faster) or jingled in a cloth purse (muffled clinks in bursts and the cloth's rustle). `amount` sets how many.

Inputs:

- `power` (0.8): A gentle jingle or drop .. a hard shake or throw
- `distance` (0): 0 = right here, 1 = across the shop
- `amount` (0.4): 0 a single coin .. 1 a handful (15)
- `purse` (0): 0 dropped on a wooden counter (a coin may spin down) .. 1 jingled in a cloth purse (muffled)

Presets (5): `Default`, `Counter`, `Gold coins`, `Small change`, `Stone counter`

Params (7): `coin/pitch_semitones`, `coin/ring`, `counter/hz`, `counter/spin`, `shape/variation`, `space/room`, `master/gain`

### `dig`

*Event.* Digging garden soil: a spade pushed in (a crunch that builds, the blade's dull tick, a thud) and the spadeful thrown aside, or a hoe's chop and drag. Wet soil is darker and squelchier; stones tick.

Inputs:

- `power` (0.8): Effort: a light scoop .. a full push (and a spadeful thrown aside)
- `distance` (0): 0 = right here, 1 = across the field
- `wetness` (0.3): 0 dry, crumbly soil .. 1 wet, heavy mud: darker, squelchier, fewer stones heard
- `tool` (0): 0 a spade (push in, lever, throw) .. 1 a hoe (a chop and a drag)

Presets (5): `Default`, `Garden bed`, `Stony ground`, `Sand`, `Clay`

Params (7): `soil/hz`, `soil/stones`, `throw/level`, `blade/level`, `shape/variation`, `space/room`, `master/gain`

### `watering_can`

*Continuous.* A watering can over a bed: a shower of drops from the rose pattering on soil (dull) or leaves (crisp), a puddle plinking as the soil gets wet. `flow` 0 is off.

Inputs:

- `flow` (0.7): 0 off .. 1 a full can tipped right over
- `target` (0.3): What it lands on: 0 bare soil .. 1 leafy plants
- `wetness` (0.3): 0 dry soil (soaks it up) .. 1 already soaked: puddles plink
- `distance` (0): 0 right here .. 1 across the garden

Presets (5): `Default`, `Garden bed`, `Pot plants`, `Hose spray`, `Greenhouse`

Params (6): `drops/per_second`, `soil/hz`, `leaf/hz`, `puddle/level`, `space/room`, `master/gain`

### `harvest`

*Event.* Harvesting: a root crop pulled from the soil (roots tearing in a building crunch with little snaps, the pop as it comes free, crumbs falling, the leaves) or fruit picked (the plant shaking, the stem snapping).

Inputs:

- `power` (0.8): A gentle pull .. a hard yank
- `distance` (0): 0 = right here, 1 = across the field
- `kind` (0): 0 a root crop pulled out of the soil (carrot, turnip) .. 1 fruit picked off a plant (a stem snaps)
- `size` (0.5): 0 a radish or a berry .. 1 a big turnip or a pumpkin: lower, longer

Presets (5): `Default`, `Carrot`, `Potato`, `Apple`, `Berries`

Params (6): `soil/hz`, `stem/hz`, `leaves/level`, `shape/variation`, `space/room`, `master/gain`

### `rustle`

*Continuous.* Moving through tall grass or a crop field: a swish of leaves with every step, crisper when dry, and stalks knocking in thick crops. `speed` 0 is standing still.

Inputs:

- `speed` (0.5): 0 still .. 0.5 walking .. 1 running through
- `density` (0.5): 0 sparse grass .. 1 a thick crop (wheat, corn): louder, longer, stalks knock
- `dryness` (0.4): 0 green and soft .. 1 dry straw: crisper and brighter
- `distance` (0): 0 right here .. 1 across the field

Presets (5): `Default`, `Tall grass`, `Wheat`, `Corn field`, `Hay`

Params (6): `steps/rate_hz`, `swish/level`, `leaf/hz`, `stalks/level`, `space/room`, `master/gain`

### `fishing_cast`

*Event.* A cast: the rod's whoosh as the tip sweeps past, the line running off the reel in fine fast ticks that slow down, and the lure landing out on the water.

Inputs:

- `power` (0.8): A flick .. a long cast: a faster whoosh, more line run off, the lure lands further out
- `distance` (0): 0 the angler is right here .. 1 across the lake

Presets (4): `Default`, `Spinning rod`, `Fly rod`, `Cane pole`

Params (7): `whoosh/hz`, `whoosh/level`, `line/level`, `plop/level`, `shape/variation`, `space/room`, `master/gain`

### `reel`

*Continuous.* A fishing reel: cranking in (clicks at the crank's rate, the gears' whir) and, when a fish takes line, the drag's fast ratchet screaming. `speed` 0 and `drag` 0 is silent.

Inputs:

- `speed` (0.5): 0 not reeling .. 1 cranking fast
- `drag` (0): 0 no line going out .. 1 a big fish running: the drag ratchets faster and louder
- `distance` (0): 0 in your hands .. 1 another angler down the bank

Presets (4): `Default`, `Spinning reel`, `Baitcaster`, `Fly reel`

Params (7): `crank/clicks_per_turn`, `crank/turns_per_second`, `click/hz`, `gears/level`, `drag/level`, `space/room`, `master/gain`

### `bobber`

*Event.* A fishing float: it lands with a small plop (a slap, the cavity's bubble, droplets falling back), or, with `bite`, twitches in little nibbles and is pulled under with a gulp.

Inputs:

- `power` (0.6): Dropped in gently .. cast in hard
- `distance` (0): 0 at your feet .. 1 far out on the lake
- `size` (0.4): 0 a tiny quill float .. 1 a big cork: a deeper plop
- `bite` (0): 0 the float lands .. 0.5..1 a bite: nibbles (more with a higher value), then pulled under

Presets (4): `Default`, `Float`, `Lure`, `Pebble`

Params (6): `plop/bubble_mm`, `plop/slap`, `plop/drops`, `shape/variation`, `space/room`, `master/gain`

### `fish_splash`

*Event.* A hooked fish thrashing at the surface: slaps of its body and tail, each with a gulp of air and a spray of droplets falling back.

Inputs:

- `power` (0.8): A tired fish .. a fighter: more and harder thrashes
- `distance` (0): 0 at your feet .. 1 far out
- `size` (0.4): 0 a minnow .. 1 a big pike: lower, slower, wetter

Presets (4): `Default`, `Trout`, `Big fish`, `Little fish`

Params (6): `slap/hz`, `spray/level`, `fight/thrashes`, `shape/variation`, `space/room`, `master/gain`

### `windmill`

*Continuous.* A wooden windmill turning: a whoosh as each sail sweeps down past you, the cap and shaft creaking once a turn, the wooden gears' teeth knocking and, with `load`, the millstones grinding. `speed` 0 is becalmed.

Inputs:

- `speed` (0.5): 0 becalmed .. 1 a strong wind: turns, whoosh and creaks
- `load` (0.5): 0 idling .. 1 grinding grain: the millstones' rumble and harder creaks
- `distance` (0): 0 under the sails (or inside) .. 1 across the fields

Presets (4): `Default`, `Outside`, `Inside the mill`, `Small farm mill`

Params (9): `sails/count`, `sails/turns_per_second`, `sails/hz`, `creak/level`, `creak/hz`, `gears/teeth`, `stones/level`, `space/room`, `master/gain`

### `water_wheel`

*Continuous.* A wooden water wheel: each paddle slapping into the race in a steady rhythm, water pouring off the buckets, drips plinking, a wooden thunk and the axle creaking once a turn. `speed` 0 stops the wheel (the water still runs).

Inputs:

- `speed` (0.5): 0 stopped .. 1 turning fast in a full race
- `flow` (0.6): How much water: a trickle .. a torrent
- `distance` (0): 0 beside the wheel .. 1 across the yard

Presets (4): `Default`, `Mill wheel`, `Small wheel`, `Overshot`

Params (7): `wheel/paddles`, `wheel/turns_per_second`, `paddle/slap`, `water/pour`, `axle/creak`, `space/room`, `master/gain`

### `cart`

*Continuous.* A wooden cart or wagon on a path: the wheels' rumble, gravel crunching or cobbles knocking under them, the load and boards rattling over bumps and the axle squeaking once a turn. `speed` 0 stands still.

Inputs:

- `speed` (0.5): 0 standing .. 0.5 walking pace .. 1 a trot
- `surface` (0.3): 0 a soft dirt track .. 0.5 gravel .. 1 cobbles
- `load` (0.5): 0 empty (rattly, light) .. 1 heavy (deeper, steadier)
- `distance` (0): 0 riding on it .. 1 passing far off

Presets (5): `Default`, `Farm cart`, `Wheelbarrow`, `Hay wagon`, `Handcart`

Params (7): `wheel/circumference_m`, `rumble/hz`, `body/rattle`, `axle/squeak`, `body/hz`, `space/room`, `master/gain`

## Family: fantasy

| Generator | Kind | Presets | What it is |
|---|---|---:|---|
| [`swing`](#swing) | event | 4 | A swing through the air: a staff's round whoom, a blade's whistling swish or a cloak's flapping whip. |
| [`blade_clang`](#blade_clang) | event | 4 | Blade meets blade: the hard contact, then both blades ringing (inharmonic steel modes that beat), and on a glancing blow the edge scraping along the other. |
| [`blade_draw`](#blade_draw) | event | 3 | A blade drawn from its scabbard: the edge rubbing along the throat, the steel singing more as it slides, and the "shing" of the tip leaving a metal-mouthed sheath (a leather one is softer). |
| [`staff_knock`](#staff_knock) | event | 3 | A wooden staff knocked down on earth, stone or boards, or clacked against another staff (`strike`'s measured wood and stone, tuned as a long pole). |
| [`shield_block`](#shield_block) | event | 3 | A shield taking a blow: a wooden shield's boom and crack, or a metal one's clang, held (and damped) by the arm. |
| [`bow`](#bow) | continuous | 4 | A bow: drive `draw` from 0 to 1 as the string is pulled (the limbs creak and the string rubs, more as the tension grows), then drop it to 0 to loose the arrow (or call trigger()): the string's thrum, the limbs' thwack, a slap and the arrow whooshing away. |
| [`arrow_hit`](#arrow_hit) | event | 3 | An arrow arriving: into wood (a hard knock and the shaft's buzzing quiver), earth (a dull thud and spray of soil) or a straw target (a soft thump and rustle), optionally after its whoosh flying in (`flyby`, which delays the hit by up to 0.25 s). |
| [`armour`](#armour) | continuous | 4 | Armour and clothing moving with a character, as a continuous layer: a robe's rustle, leather's creak, chainmail's jingle or plate's clank, in bursts with the gait (each footfall and the arm swing between). |
| [`spell_charge`](#spell_charge) | continuous | 4 | A spell charging in the hands, by element: fire roars and crackles, ice frosts and tinkles, lightning sparks and buzzes, water bubbles and swirls, earth rumbles and grinds, arcane shimmers. |
| [`spell_cast`](#spell_cast) | event | 3 | A spell released, by element: fire bursts with a whoosh and roars on, ice crystallises in a rising run and shatters, lightning cracks and sparks with a boom after, water rushes out and splashes, earth heaves with a thud and tumbling stones, arcane swells into a bloom of glassy partials. |
| [`heal`](#heal) | event | 4 | Healing: a rising run of glassy chimes over a warm glow, with sparkle. |
| [`teleport`](#teleport) | event | 4 | Teleport: vanishing is a rising, sucking swell that ends in a pop; arriving a pop that bursts out into a falling whoosh. |
| [`magic_shield`](#magic_shield) | continuous | 3 | A magic barrier: a humming chord with a glassy shimmer while `strength` is up (raising it from 0 is the shield coming up), trigger() for a hit (a glassy ring and a ripple through the hum, as hard as `impact`); `damage` makes it flicker and crackle as it fails. |
| [`enchant`](#enchant) | event | 4 | Enchanting an item, a blessing, a buff: a sparkling, climbing run of glassy pings over a soft glow and an airy shimmer. |
| [`portal`](#portal) | continuous | 3 | A magic portal or rift: a deep drone, a wash of air swirling around it (spinning across the stereo field, faster as it grows), gusts, crackle and sparkle. |
| [`crystal`](#crystal) | continuous | 3 | A humming magic crystal (a singing bowl's partials, each a slowly beating pair) whose hum swells with `glow`; trigger() strikes it (a touch, a hit: a long glassy ring on the same partials). |
| [`potion`](#potion) | event | 3 | A potion bottle: `action` 0 clinks it (glass on glass or a table), 0.5 pulls the cork (a squeak and a ringing pop, lower when emptier), 1 drinks it (a few gulps, each a throat thump and the bottle's glug). |
| [`cauldron`](#cauldron) | continuous | 3 | A bubbling cauldron or boiling pot: a swarm of small bubbles, big ones bursting with a low bloop, the roil of a full boil. |
| [`page`](#page) | event | 3 | Paper: a book's page turned (lifted with a crinkle, an air swish as it swings over, a soft flap as it lands) or a scroll unrolled (a long crackling unfurl, slowing as it opens, and a tap of its rod). |
| [`chest`](#chest) | event | 4 | A treasure chest: the latch clicks, the hinges creak as the lid lifts, the lid knocks back against its stop, and the treasure inside shifts (coins clinking) with a glint. |
| [`torch`](#torch) | continuous | 3 | A burning torch on a wall or in a hand: `fire`'s Torch flame (a fluttering roar with a little crackle), and when it is swung through the air the flame roars and whooshes with the motion. |
| [`lever`](#lever) | event | 3 | A lever pulled: its pawl ratcheting over the teeth (or a rusty pivot squealing), a heavy clunk as it hits the end, and far off, `lever/mechanism`: something in the walls answering with a low thud. |
| [`portcullis`](#portcullis) | continuous | 3 | A portcullis, drawbridge or heavy gate on chains: while `move` is up the chains rattle, the winch's pawl clicks (raising) and the timber and iron groan; when it stops it lands with a deep thud and the bars ring (lowered) or the pawl catches (raised). |

### `swing`

*Event.* A swing through the air: a staff's round whoom, a blade's whistling swish or a cloak's flapping whip. Louder, higher and shorter with speed, lower and longer with size; it sweeps past the head and across the stereo field. trigger() per swing.

Inputs:

- `speed` (0.7): How fast it moves: 0 a lazy wave .. 1 a full-power swing (louder, higher, shorter)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `size` (0.5): 0 small (a dagger, a wand, a buckler) .. 1 huge (a greatsword, a long pole, a tower shield): lower and longer
- `object` (0.5): What swings: 0 a staff or club (round, low whoom), 0.5 a blade (thin, whistling), 1 a cloak or cape (flapping cloth)

Presets (4): `Default`, `Whistling`, `Soft`, `Hall`

Params (8): `whoosh/level`, `whoosh/whistle`, `whoosh/tone`, `whoosh/length`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `blade_clang`

*Event.* Blade meets blade: the hard contact, then both blades ringing (inharmonic steel modes that beat), and on a glancing blow the edge scraping along the other. Force brightens it, size lowers it, `glance` drags it out. trigger() per hit.

Inputs:

- `force` (0.8): How hard the blow is: 0 a tap .. 1 full force (louder, brighter)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `size` (0.5): 0 small (a dagger, a wand, a buckler) .. 1 huge (a greatsword, a long pole, a tower shield): lower and longer
- `glance` (0.2): 0 a square block (a clean clang) .. 1 a glancing blow (the edges scrape: a long shing)
- `target` (0): What the blade hits: 0 another blade (two rings), 1 armour or a metal boss (one duller ring, shorter)

Presets (4): `Default`, `Ringing steel`, `Dull iron`, `Great hall`

Params (10): `blade/ring`, `blade/pitch_semitones`, `blade/brightness`, `blade/other`, `scrape/level`, `hit/click`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `blade_draw`

*Event.* A blade drawn from its scabbard: the edge rubbing along the throat, the steel singing more as it slides, and the "shing" of the tip leaving a metal-mouthed sheath (a leather one is softer). `out` 0 plays it the other way, ending in the hilt's knock. trigger() per draw.

Inputs:

- `speed` (0.7): How fast it moves: 0 a lazy wave .. 1 a full-power swing (louder, higher, shorter)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `size` (0.5): 0 small (a dagger, a wand, a buckler) .. 1 huge (a greatsword, a long pole, a tower shield): lower and longer
- `sheath` (0.7): The scabbard: 0 soft leather (a muted rub) .. 1 metal throat (bright scrape and a ringing shing)
- `out` (1): 1 draw it out (ends ringing) .. 0 put it away (ends with the hilt's knock)

Presets (3): `Default`, `Ringing steel`, `Quiet`

Params (8): `scrape/level`, `blade/ring`, `blade/shing`, `blade/pitch_semitones`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `staff_knock`

*Event.* A wooden staff knocked down on earth, stone or boards, or clacked against another staff (`strike`'s measured wood and stone, tuned as a long pole). trigger() per knock: a wizard's staff thump, a quarterstaff parry.

Inputs:

- `force` (0.8): How hard the blow is: 0 a tap .. 1 full force (louder, brighter)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `size` (0.5): 0 small (a dagger, a wand, a buckler) .. 1 huge (a greatsword, a long pole, a tower shield): lower and longer
- `surface` (0.5): What it hits: 0 earth (a dull thud), 0.5 a stone floor (a hard knock), 1 wood (another staff or the boards: a bright clack)

Presets (3): `Default`, `Wizard staff`, `Bamboo`

Params (8): `staff/ring`, `staff/pitch_semitones`, `ground/level`, `ground/thump`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `shield_block`

*Event.* A shield taking a blow: a wooden shield's boom and crack, or a metal one's clang, held (and damped) by the arm. `edge` adds the striking blade's own ring. trigger() per block.

Inputs:

- `force` (0.8): How hard the blow is: 0 a tap .. 1 full force (louder, brighter)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `material` (0): The shield: 0 wood (planks and leather: a boom and a crack), 1 metal (a clang), between for a wooden shield with an iron rim and boss
- `size` (0.5): 0 small (a dagger, a wand, a buckler) .. 1 huge (a greatsword, a long pole, a tower shield): lower and longer
- `edge` (0.5): What hits it: 0 something blunt (a club, a fist), 1 a blade's edge (a bite and the blade's own ring)

Presets (3): `Default`, `Tower shield`, `Buckler`

Params (8): `shield/ring`, `shield/pitch_semitones`, `shield/boom`, `hit/edge`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `bow`

*Continuous.* A bow: drive `draw` from 0 to 1 as the string is pulled (the limbs creak and the string rubs, more as the tension grows), then drop it to 0 to loose the arrow (or call trigger()): the string's thrum, the limbs' thwack, a slap and the arrow whooshing away. The release is as strong as the draw was.

Inputs:

- `draw` (0): How far the string is drawn, 0 at rest .. 1 full draw. A sudden drop is the release
- `size` (0.5): 0 a short bow (higher, snappier) .. 1 a longbow (lower, deeper thrum)
- `distance` (0): 0 = in your hands, 1 = far off

Presets (4): `Default`, `Longbow`, `Shortbow`, `Composite`

Params (9): `draw/creak`, `draw/string_rub`, `release/thrum`, `release/slap`, `release/arrow_whoosh`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `arrow_hit`

*Event.* An arrow arriving: into wood (a hard knock and the shaft's buzzing quiver), earth (a dull thud and spray of soil) or a straw target (a soft thump and rustle), optionally after its whoosh flying in (`flyby`, which delays the hit by up to 0.25 s). trigger() per arrow.

Inputs:

- `force` (0.8): Arrow speed: 0 a lob .. 1 a full-draw shot
- `distance` (0): 0 = right here, 1 = far off
- `target` (0): What it hits: 0 wood (a post, a door, a tree), 0.5 earth, 1 a straw target or a sack
- `flyby` (0): 0 just the hit .. 1 the arrow's whoosh comes in first (from a shooter far off)

Presets (3): `Default`, `Bolt`, `Long quiver`

Params (8): `hit/knock`, `hit/quiver`, `hit/quiver_hz`, `flyby/level`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `armour`

*Continuous.* Armour and clothing moving with a character, as a continuous layer: a robe's rustle, leather's creak, chainmail's jingle or plate's clank, in bursts with the gait (each footfall and the arm swing between). Drive `speed` from the character's speed; it walks its own gait, or call trigger() on every footstep to sync it to `footstep`.

Inputs:

- `speed` (0): The character's speed: 0 standing still (silent) .. 0.4 walking .. 1 running (more, harder bursts, faster gait)
- `material` (0.33): What they wear: 0 a cloth robe, 0.33 leather, 0.67 chainmail, 1 plate (between blends the two neighbours)
- `weight` (0.5): 0 light and small .. 1 a heavy, armoured giant: lower, harder clanks
- `distance` (0): 0 = the player, 1 = far off
- `gait` (1): 1: walks its own gait at `speed`. 0: no gait of its own, only trigger() (call it from your footsteps)

Presets (4): `Default`, `Knight`, `Rogue`, `Mage`

Params (10): `gait/steps_per_s`, `gait/between_steps`, `layer/cloth`, `layer/leather`, `layer/chainmail`, `layer/plate`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `spell_charge`

*Continuous.* A spell charging in the hands, by element: fire roars and crackles, ice frosts and tinkles, lightning sparks and buzzes, water bubbles and swirls, earth rumbles and grinds, arcane shimmers. A rising hum under all of it. Ramp `charge` while the button is held; silent at 0. Pair it with `spell_cast` on release.

Inputs:

- `charge` (0): 0 nothing .. 1 fully charged: louder, denser, higher
- `element` (0): 0 fire, 0.2 ice, 0.4 lightning, 0.6 water, 0.8 earth, 1 arcane (between two blends them)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (4): `Default`, `Pure tone`, `Raw`, `Temple`

Params (6): `charge/texture`, `charge/hum`, `charge/pitch_semitones`, `space/room`, `space/width`, `master/gain`

### `spell_cast`

*Event.* A spell released, by element: fire bursts with a whoosh and roars on, ice crystallises in a rising run and shatters, lightning cracks and sparks with a boom after, water rushes out and splashes, earth heaves with a thud and tumbling stones, arcane swells into a bloom of glassy partials. trigger() per cast (after `spell_charge`, pass its charge as `power`).

Inputs:

- `power` (0.8): 0 a cantrip .. 1 a mighty spell: louder, bigger, longer
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `element` (0): 0 fire, 0.2 ice, 0.4 lightning, 0.6 water, 0.8 earth, 1 arcane (between two blends them)

Presets (3): `Default`, `Big spell`, `Quick spell`

Params (6): `spell/pitch_semitones`, `spell/size`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `heal`

*Event.* Healing: a rising run of glassy chimes over a warm glow, with sparkle. More `power` (more health restored) is more notes, louder and longer. trigger() per heal.

Inputs:

- `power` (0.8): 0 a cantrip .. 1 a mighty spell: louder, bigger, longer
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (4): `Default`, `Low`, `High`, `Temple`

Params (5): `spell/pitch_semitones`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `teleport`

*Event.* Teleport: vanishing is a rising, sucking swell that ends in a pop; arriving a pop that bursts out into a falling whoosh. trigger() per jump.

Inputs:

- `power` (0.8): 0 a cantrip .. 1 a mighty spell: louder, bigger, longer
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `arrive` (0): 0 vanishing (sucked away into a pop) .. 1 arriving (a pop bursting out)

Presets (4): `Default`, `Low`, `High`, `Temple`

Params (5): `spell/pitch_semitones`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `magic_shield`

*Continuous.* A magic barrier: a humming chord with a glassy shimmer while `strength` is up (raising it from 0 is the shield coming up), trigger() for a hit (a glassy ring and a ripple through the hum, as hard as `impact`); `damage` makes it flicker and crackle as it fails.

Inputs:

- `strength` (0): 0 down (silent) .. 1 full strength: louder and brighter
- `impact` (0.7): Force of the next hit (trigger()): 0 a pebble .. 1 a giant's blow
- `damage` (0): 0 intact .. 1 about to break: flicker, crackle, a wavering pitch
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (3): `Default`, `Ward`, `Bulwark`

Params (8): `hum/hz`, `hum/level`, `hum/shimmer`, `hit/ring`, `hit/ripple`, `space/room`, `space/width`, `master/gain`

### `enchant`

*Event.* Enchanting an item, a blessing, a buff: a sparkling, climbing run of glassy pings over a soft glow and an airy shimmer. trigger() per enchantment.

Inputs:

- `power` (0.8): 0 a cantrip .. 1 a mighty spell: louder, bigger, longer
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `length` (0.3): 0 a quick twinkle (0.4 s) .. 1 a long enchantment (2.4 s)

Presets (4): `Default`, `Low`, `High`, `Temple`

Params (5): `spell/pitch_semitones`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `portal`

*Continuous.* A magic portal or rift: a deep drone, a wash of air swirling around it (spinning across the stereo field, faster as it grows), gusts, crackle and sparkle. `intensity` from a flicker to a roaring gate; silent at 0.

Inputs:

- `intensity` (0.6): 0 closed .. 1 roaring open: louder, faster spin, more crackle
- `size` (0.5): 0 a small rift (higher) .. 1 a great gate (deeper, slower)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (3): `Default`, `Rift`, `Ancient gate`

Params (7): `portal/drone`, `portal/swirl`, `portal/spin_hz`, `portal/sparkle`, `space/room`, `space/width`, `master/gain`

### `crystal`

*Continuous.* A humming magic crystal (a singing bowl's partials, each a slowly beating pair) whose hum swells with `glow`; trigger() strikes it (a touch, a hit: a long glassy ring on the same partials). Crystal caves, glowing gems, a mage tower's focus.

Inputs:

- `glow` (0.5): 0 dormant (silent) .. 1 blazing: the hum's level and brightness
- `size` (0.5): 0 a small shard (higher) .. 1 a great crystal (lower, longer ring)
- `force` (0.6): How hard the next trigger() strikes it
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (3): `Default`, `Deep crystal`, `Shard`

Params (7): `crystal/hz`, `crystal/hum`, `crystal/beat_hz`, `touch/ring`, `space/room`, `space/width`, `master/gain`

### `potion`

*Event.* A potion bottle: `action` 0 clinks it (glass on glass or a table), 0.5 pulls the cork (a squeak and a ringing pop, lower when emptier), 1 drinks it (a few gulps, each a throat thump and the bottle's glug). trigger() per action.

Inputs:

- `force` (0.7): How vigorously: 0 gently (soft clink, slow sips) .. 1 roughly (a hard clink, big gulps)
- `distance` (0): 0 = right here, 1 = far off
- `action` (0): 0 clink (picked up, set down), 0.5 uncork, 1 drink
- `fill` (0.8): How full it is: 0 empty .. 1 full (a fuller bottle clinks higher and pops higher)
- `size` (0.4): 0 a tiny vial .. 1 a big flask (lower)

Presets (3): `Default`, `Vial`, `Big flask`

Params (8): `bottle/glass_hz`, `bottle/neck_hz`, `cork/squeak`, `drink/gulps`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `cauldron`

*Continuous.* A bubbling cauldron or boiling pot: a swarm of small bubbles, big ones bursting with a low bloop, the roil of a full boil. `magic` adds a glassy shimmer to the bursts (a witch's brew). Continuous; `heat` from a simmer to a rolling boil.

Inputs:

- `heat` (0.5): 0 still .. 0.3 simmering .. 1 a rolling boil
- `size` (0.6): 0 a small pot .. 1 a great cauldron (bigger, lower, slower bubbles)
- `magic` (0): 0 a plain brew .. 1 a magic one: bursts shimmer and ring
- `distance` (0): 0 = right here, 1 = far off

Presets (3): `Default`, `Thick brew`, `Kettle`

Params (7): `boil/bubbles`, `boil/bloops`, `boil/roil`, `boil/thickness`, `space/room`, `space/width`, `master/gain`

### `page`

*Event.* Paper: a book's page turned (lifted with a crinkle, an air swish as it swings over, a soft flap as it lands) or a scroll unrolled (a long crackling unfurl, slowing as it opens, and a tap of its rod). trigger() per page.

Inputs:

- `speed` (0.5): 0 a careful turn .. 1 flipped fast
- `distance` (0): 0 = right here, 1 = far off
- `size` (0.5): 0 a small notebook .. 1 a great tome or a long scroll
- `kind` (0): 0 a book's page, 1 a scroll (parchment) unrolling

Presets (3): `Default`, `Old parchment`, `Thin pages`

Params (8): `paper/crinkle`, `paper/swish`, `paper/flap`, `paper/stiffness`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `chest`

*Event.* A treasure chest: the latch clicks, the hinges creak as the lid lifts, the lid knocks back against its stop, and the treasure inside shifts (coins clinking) with a glint. `open` 0 slams it shut instead. trigger() per open or close.

Inputs:

- `speed` (0.5): 0 eased open slowly (a long creak) .. 1 flung open (short creak, a hard knock)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `size` (0.5): 0 a small casket .. 1 a great iron-bound chest (lower, heavier)
- `treasure` (0.7): 0 empty .. 1 full of gold (coins shift and clink, a glint)
- `lock` (0.5): 0 no latch .. 1 a heavy lock clicking open first
- `open` (1): 1 open it .. 0 slam it shut

Presets (4): `Default`, `Old creaky`, `Oiled`, `Cave`

Params (10): `hinge/creak`, `hinge/hz`, `latch/level`, `lid/knock`, `treasure/coins`, `treasure/sparkle`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `torch`

*Continuous.* A burning torch on a wall or in a hand: `fire`'s Torch flame (a fluttering roar with a little crackle), and when it is swung through the air the flame roars and whooshes with the motion. Continuous.

Inputs:

- `intensity` (0.5): 0 guttering .. 1 blazing
- `swing` (0): How fast the torch moves: 0 still on its sconce .. 1 swung hard (the flame roars, a whoosh)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (3): `Default`, `Sconce`, `Brazier`

Params (6): `torch/flame`, `torch/crackle`, `swing/whoosh`, `space/room`, `space/width`, `master/gain`

### `lever`

*Event.* A lever pulled: its pawl ratcheting over the teeth (or a rusty pivot squealing), a heavy clunk as it hits the end, and far off, `lever/mechanism`: something in the walls answering with a low thud. trigger() per pull.

Inputs:

- `force` (0.7): How hard it is pulled: 0 eased over .. 1 yanked (faster, a harder clunk)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)
- `size` (0.5): 0 a small switch .. 1 a great iron lever (lower, slower)
- `material` (1): 0 a wooden lever (knocks), 1 iron (clanks)
- `rust` (0.3): 0 oiled .. 1 rusty (the pivot squeals)

Presets (3): `Default`, `Smooth switch`, `Dungeon lever`

Params (8): `lever/ratchet`, `lever/clicks`, `lever/clunk`, `lever/mechanism`, `shape/variation`, `space/room`, `space/width`, `master/gain`

### `portcullis`

*Continuous.* A portcullis, drawbridge or heavy gate on chains: while `move` is up the chains rattle, the winch's pawl clicks (raising) and the timber and iron groan; when it stops it lands with a deep thud and the bars ring (lowered) or the pawl catches (raised). trigger() for a slam at any time.

Inputs:

- `move` (0): How fast it moves, 0 still .. 1 fast; stopping after a run lands it
- `raise` (1): 1 winched up (pawl clicks), 0 let down (the chain runs free, a slam at the bottom)
- `size` (0.6): 0 a small iron gate .. 1 a castle portcullis or drawbridge (lower, slower, heavier)
- `distance` (0): 0 = right here, 1 = far off (duller, quieter, roomier)

Presets (3): `Default`, `Drawbridge`, `Iron gate`

Params (9): `chain/rattle`, `winch/pawl`, `winch/clicks_per_s`, `gate/groan`, `gate/groan_hz`, `gate/slam`, `space/room`, `space/width`, `master/gain`

## Model files

Graph models in [`models/`](../models/), loaded with `SoundGenerator.from_file("res://...")` or
`GraphModel::from_text` in Rust. The format is in [`models/README.md`](../models/README.md).
Copy one as a starting point for your own.

| File | Kind | Presets | What it is |
|---|---|---:|---|
| [`campfire.toml`](../models/campfire.toml) | continuous | 1 | Crackling campfire: sparks are dust impulses shaped into short noise bursts. |
| [`checkpoint.toml`](../models/checkpoint.toml) | event | 1 | Checkpoint / lap chime: two rising glassy notes with a shimmer tail. |
| [`crackle.toml`](../models/crackle.toml) | continuous | 3 | A crackling texture: embers, a log settling, dry twigs, old vinyl. |
| [`creature_grunt.toml`](../models/creature_grunt.toml) | event | 3 | A creature's grunt: a rough voiced 'oh-ah' whose throat size follows `size`. |
| [`geiger.toml`](../models/geiger.toml) | continuous | 1 | Geiger counter: random clicks whose rate follows radiation. |
| [`jet_lite.toml`](../models/jet_lite.toml) | continuous | 2 | Turbine engine built from graph nodes: spool inertia, whine, roar, tube resonance, afterburner. |
| [`mine_armed.toml`](../models/mine_armed.toml) | continuous | 1 | Armed mine on the track: a ticking beacon that speeds up as a ship gets closer, over a faint hum. |
| [`rain_on_tent.toml`](../models/rain_on_tent.toml) | continuous | 2 | Rain heard from inside a tent: drops on taut fabric, a soft bed outside, canvas flapping in wind. |
| [`recharge.toml`](../models/recharge.toml) | continuous | 1 | Pit-lane energy recharge: a pulsing hum that climbs in pitch and brightness as the ship fills up. |
| [`rocket_flight.toml`](../models/rocket_flight.toml) | continuous | 1 | Rocket in flight: attach to the projectile with an AudioStreamPlayer3D and let Godot's doppler do the fly-by. |
| [`shield.toml`](../models/shield.toml) | continuous | 1 | Energy shield: detuned hum and glassy shimmer through a slow flanger; `hit` flares it. |
| [`songbird.toml`](../models/songbird.toml) | continuous | 3 | One songbird: phrases of warbled whistles, a fast trill now and then, a bright call, at a distance. |
| [`steam_vent.toml`](../models/steam_vent.toml) | continuous | 1 | Pressurised steam escaping through a pipe: resonant hiss that sputters at low pressure. |
| [`wind_chimes.toml`](../models/wind_chimes.toml) | continuous | 3 | Four metal tubes on a porch: the wind knocks the clapper into them in runs, each strike adds to the ring. |

### `campfire.toml`

*Continuous.* Crackling campfire: sparks are dust impulses shaped into short noise bursts.

Inputs:

- `intensity` (0.5): Embers to blaze

Presets (1): `Default`

Params (6): `crackle/crackle_rate`, `crackle/crackle_hz`, `crackle/crackle_ms`, `roar/roar_hz`, `roar/roar_level`, `master/gain`

### `checkpoint.toml`

*Event.* Checkpoint / lap chime: two rising glassy notes with a shimmer tail.

Inputs:

- `power` (1): 1 = lap record flourish, lower = plain checkpoint

Presets (1): `Default`

Params (5): `chime/note_hz`, `chime/interval`, `chime/ring_s`, `master/space`, `master/gain`

### `crackle.toml`

*Continuous.* A crackling texture: embers, a log settling, dry twigs, old vinyl. Mostly tiny ticks with the odd loud snap.

Inputs:

- `intensity` (0.5): A few ticks to a busy crackle

Presets (3): `Default`, `vinyl`, `dry_twigs`

Params (7): `crackle/rate`, `crackle/skew`, `crackle/colour_hz`, `crackle/click_ms`, `pops/pops`, `bed/bed`, `master/gain`

### `creature_grunt.toml`

*Event.* A creature's grunt: a rough voiced 'oh-ah' whose throat size follows `size`. No two grunts the same.

Inputs:

- `power` (1): A grumble to a bark: level, pitch rise and roughness
- `size` (0.5): 0 a small critter (high, short throat) .. 1 a big beast (low, long throat)

Presets (3): `Default`, `critter`, `beast`

Params (5): `voice/pitch_hz`, `voice/length`, `voice/roughness`, `voice/throat`, `master/gain`

### `geiger.toml`

*Continuous.* Geiger counter: random clicks whose rate follows radiation.

Inputs:

- `radiation` (0.2): Background to lethal

Presets (1): `Default`

Params (3): `clicks/max_rate`, `clicks/tick_hz`, `master/gain`

### `jet_lite.toml`

*Continuous.* Turbine engine built from graph nodes: spool inertia, whine, roar, tube resonance, afterburner.

Inputs:

- `throttle` (0): RPM follows with spool inertia
- `boost` (0): Afterburner
- `speed` (0): Airspeed, drives the wind layer

Presets (2): `Default`, `heavy`

Params (16): `spool/spool_up`, `spool/spool_down`, `spool/idle_rpm`, `spool/boost_rpm`, `whine/whine_hz`, `whine/whine_level`, `roar/roar_hz`, `roar/roar_res`, `roar/roar_level`, `roar/rumble`, `tube/tube_ms`, `tube/tube_feedback`, `layers/hiss_level`, `layers/burner_level`, `layers/wind_level`, `master/gain`

### `mine_armed.toml`

*Continuous.* Armed mine on the track: a ticking beacon that speeds up as a ship gets closer, over a faint hum.

Inputs:

- `proximity` (0.2): 0 = nobody near, 1 = about to go off

Presets (1): `Default`

Params (5): `beacon/tick_hz`, `beacon/slow_rate`, `beacon/fast_rate`, `hum/hum_level`, `master/gain`

### `rain_on_tent.toml`

*Continuous.* Rain heard from inside a tent: drops on taut fabric, a soft bed outside, canvas flapping in wind.

Inputs:

- `intensity` (0.5): Drizzle to downpour
- `wind` (0.2): Flaps the canvas

Presets (2): `Default`, `heavy_canvas`

Params (6): `drops/density`, `drops/drop_hz`, `tent/fabric_hz`, `tent/fabric_level`, `bed/bed_level`, `master/gain`

### `recharge.toml`

*Continuous.* Pit-lane energy recharge: a pulsing hum that climbs in pitch and brightness as the ship fills up.

Inputs:

- `active` (0): 1 while the ship is over the recharge strip
- `charge` (0): Ship energy 0..1; drives pitch, pulse rate and shimmer

Presets (1): `Default`

Params (6): `hum/base_hz`, `hum/rise`, `pulse/pulse_hz`, `pulse/pulse_depth`, `shimmer/shimmer`, `master/gain`

### `rocket_flight.toml`

*Continuous.* Rocket in flight: attach to the projectile with an AudioStreamPlayer3D and let Godot's doppler do the fly-by.

Inputs:

- `thrust` (0.8): Motor burn; 0 once it has burnt out
- `proximity` (0.5): Optional: brings up the whistle as it closes on the listener

Presets (1): `Default`

Params (6): `motor/roar_hz`, `motor/roar_res`, `motor/flutter`, `whistle/whistle_hz`, `whistle/whistle_level`, `master/gain`

### `shield.toml`

*Continuous.* Energy shield: detuned hum and glassy shimmer through a slow flanger; `hit` flares it.

Inputs:

- `power` (0.6): Shield strength
- `hit` (0): Set to 1 briefly on impact; flares up fast and rings out

Presets (1): `Default`

Params (5): `hum/hum_hz`, `shimmer/shimmer_hz`, `shimmer/shimmer_level`, `hit/flare_s`, `master/gain`

### `songbird.toml`

*Continuous.* One songbird: phrases of warbled whistles, a fast trill now and then, a bright call, at a distance.

Inputs:

- `activity` (0.6): Quiet to busy: longer phrases, shorter rests, trills and calls join in
- `distance` (0.3): 0 = on the next branch, 1 = across the clearing (quieter, duller)

Presets (3): `Default`, `small_and_quick`, `thrush`

Params (6): `song/pitch`, `song/tempo`, `song/buzz`, `space/pan`, `space/space`, `master/gain`

### `steam_vent.toml`

*Continuous.* Pressurised steam escaping through a pipe: resonant hiss that sputters at low pressure.

Inputs:

- `pressure` (0.5): Leak to full blast

Presets (1): `Default`

Params (5): `pipe/pipe_hz`, `pipe/pipe_res`, `pipe/ring`, `pipe/sputter`, `master/gain`

### `wind_chimes.toml`

*Continuous.* Four metal tubes on a porch: the wind knocks the clapper into them in runs, each strike adds to the ring.

Inputs:

- `wind` (0.4): Still air to a stiff breeze: how often and how hard the tubes are struck

Presets (3): `Default`, `big_tubes`, `tiny_bells`

Params (6): `tubes/pitch`, `tubes/size`, `tubes/ring`, `space/width`, `space/space`, `master/gain`

