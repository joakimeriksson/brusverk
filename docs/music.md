# Adaptive music

Brusverk composes endless game music live, from a seed, and plays it on modelled instruments.
Nothing is a recording and nothing loops: the music follows the game, and every change lands
on the beat.

There are seven styles. Each one is a generator:

| Generator | The band | Presets |
|---|---|---|
| `cozy_music` | Nylon guitar, ukulele, accordion, bamboo flute and plucked bass, with cajon, shaker and tambourine. Morning picks the guitar while the flute sings; the day strums the ukulele with the accordion leading; evening is a waltz; night is a celesta lullaby. | Morning, Day, Market, Evening, Night, Indoors, Rainy day |
| `explore_music` | Soft pads and a sparse felt piano answered by celesta. A slow harp, strings and choir join, then a frame-drum pulse. Caves are bare with a long echo. | Meadow, Wonder, Ruins, Night, Cave, Journey |
| `action_music` | Tension rising to action. At the bottom: a drone, tremolo strings and a heartbeat. Then a staccato string ostinato, driving low strings, big drums and toms, a string melody, choir and risers. | Tension, Action, Boss, Heroic, Stealth |
| `fantasy_music` | Overworld in 6/8: rolling harp, strings, flute and choir, frame drum (bodhran). Dungeon in slow 4/4: choir, low harp, celesta drips, a drone and a distant big drum. | Overworld, Village, Journey, Dungeon, Deep dungeon, Night |
| `title_music` | A menu or title theme: felt piano answered by strings, with harp, celesta, low strings and soft big drums. At intensity 0 it is a quiet pause-menu loop. | Title, Pause, Epic title, Credits |
| `chip_music` | The modelled SID chip, played as a C64 music player plays it. A pulse lead with PWM and vibrato, a plucky bass, and a third voice that plays 50 Hz chord arpeggios and the drums. | Overworld, Title, Boss, Underground |
| `jungle_music` | The jungle adventure band (marimba, kalimba, log drums, flute). It has its own inputs; see the [sound catalog](sound-catalog.md). | Explore, Chase, Night, Temple, Cave, Title |

**Why one generator per style.** A style is a band. A ukulele cannot turn into a SID chip on
the beat, so changing style means crossfading two players. Everything inside a style
(intensity, danger, mood, time of day, place, tune) is an input, and it lands on the next bar
or phrase. All six new styles share the same inputs and params, so your game code stays the
same when you change style. This follows the pattern of `jungle_music` (a band per generator,
scenes as presets) and of the kits (one engine, one generator per family).

## Inputs

All inputs run from 0 to 1. Set them every frame if you like: the composer reads them only at
the start of a bar.

| Input | What it does | When it lands |
|---|---|---|
| `intensity` | Layers in and out, in four tiers. 0: the tune over a bed. 0.25: the groove (bass, comping, light percussion). 0.5: full (counter-line, more drums). 0.75: peak (busier lines, risers). | Rising: the next bar. Falling: the next phrase (4 bars), so the music never deflates mid-phrase. |
| `danger` | Darkens the mode (at least Dorian, then Aeolian) and brings in the style's tension layer: drone, tremolo strings, a heartbeat. | The next bar |
| `mood` | 0 dark/minor (Phrygian, Aeolian), 0.5 (Dorian, Mixolydian), 1 bright/major (Ionian, and Lydian for exploration). The default is 0.6. | The next phrase |
| `energy` | Tempo (-12 % .. +12 %, gliding) and how busy the lines are | Tempo glides; busyness at the bar |
| `time_of_day` | 0 midnight, 0.25 morning, 0.5 noon, 0.77 evening (the same value the ambiences take). Cozy changes its whole band with it; the other styles get sparser and darker at night. | The next phrase |
| `underground` | Indoors (cozy), a cave (explore), a dungeon (fantasy): a different band, room and mode | The next phrase |
| `variation` | Which tune, in eight steps: give each location its own theme | The next phrase |

The music is written in 4-bar phrases and 16-bar sections that run A A' B A'. Within a
section the chords follow written progressions with cadences. The A theme comes back every
A phrase, and the B theme is new in each section. The same seed and the same inputs always
give the same music.

## Params

| Param | Use |
|---|---|
| `music/key` | The key, C..B (index 0..11). Use the same index for `treasure`, `jungle_sting` and `jungle_ui` (`music/key`) so pickups and UI play in the music's key. |
| `music/seed` | The level's tune: the same seed gives the same music |
| `music/tempo_scale` | 0.5..2 times the style's tempo |
| `feel/swing`, `feel/humanize` | Scale the style's swing and its human timing and velocity |
| `mix/lead`, `mix/counter`, `mix/comp`, `mix/bass`, `mix/pad`, `mix/perc`, `mix/tension` | The level of each part (0 mutes it) |
| `scene/intensity`, `scene/danger`, `scene/underground` | A preset's floor. The input and the scene combine, so either one alone can reach 1. |
| `scene/mood`, `scene/energy` | -1..1, added to the inputs |
| `scene/daypart` | Override `time_of_day`: Night, Morning, Day or Evening (0 follows the input) |
| `scene/variation` | 0..7, added to the `variation` input |
| `sting/kind` | What `trigger()` plays: Victory, Discovery, Failure, Level up (0..3) |
| `sting/level`, `sting/duck` | The sting's level, and how far the bed ducks under it |
| `space/room`, `space/width`, `master/gain` | Room, stereo width, output |

The presets set `scene/*`, the key and the seed. A scene floor stays in force: the Overworld
preset of `chip_music` never drops below intensity 0.55. To drive everything from the game,
start from `Default` (or set the `scene/*` params back to 0) and set `music/key` and
`music/seed` yourself.

## Stings

Victory, discovery, failure and level up are short phrases (1-2 bars) written in scale
degrees and played by the style's own instruments. They use the key and mode in force. Failure
borrows the parallel minor when the music is bright, and discovery borrows Lydian in the
exploration style. Every sting starts on the next beat, on the music's grid, so it is in time
as well as in key. The lead and comping rest under it, the bass and drums duck, and the
melody ends on the tonic.

```gdscript
func on_quest_complete() -> void:
    _pb.set_param("sting/kind", 0)   # 0 Victory, 1 Discovery, 2 Failure, 3 Level up
    _pb.trigger()
```

`set_param` and `trigger` are queued in order and applied together in the next audio
callback.

## Godot

One `AudioStreamPlayer` on your music bus:

```gdscript
@onready var music: AudioStreamPlayer = $Music
var _pb: SoundGeneratorPlayback

func _ready() -> void:
    var gen := SoundGenerator.create("cozy_music")
    gen.set_param("music/key", 7)        # G
    gen.set_param("music/seed", 11)      # this village's tune
    music.stream = gen
    music.play()
    _pb = music.get_stream_playback() as SoundGeneratorPlayback

func _process(_delta: float) -> void:
    _pb.set_inputs({
        "intensity": village.activity(),         # 0 quiet .. 1 market day
        "danger": 0.8 if storm.raging else 0.0,
        "time_of_day": world.time_of_day,        # the same value the ambiences get
        "underground": 1.0 if player.indoors else 0.0,
    })
```

**Changing style** (overworld to a battle, say): run two players and crossfade them over about
a bar. The new one starts on its own downbeat.

```gdscript
func crossfade_to(next: AudioStreamPlayer, secs := 2.0) -> void:
    next.volume_db = -40.0
    next.play()
    var t := create_tween().set_parallel()
    t.tween_property(current, "volume_db", -40.0, secs)
    t.tween_property(next, "volume_db", 0.0, secs)
    t.chain().tween_callback(current.stop)
    current = next
```

**Sharing the key** with pickups and UI: set `music/key` to the same index on the
`treasure`, `jungle_sting` and `jungle_ui` generators.

These calls (create, `set_param` on the resource and on the playback, `set_inputs`,
`set_input`, `trigger`, `load_preset`) are checked for every style by a headless Godot test:

```
godot --headless --path godot -s tests/music.gd
```

## Two demo games

**A cozy farming game** (`cozy_music`, key G or D, one seed per village):

| Input | Driven by |
|---|---|
| `time_of_day` | The day clock: morning picking, day strumming, the evening waltz, the night lullaby |
| `intensity` | How busy the scene is: 0.1 alone in the fields, 0.5 in the village, 0.9 market day or a festival |
| `energy` | Running or riding (0.8), walking (0.5), fishing or resting (0.2) |
| `mood` | The weather and the season: 0.7 sunny, 0.45 rain (Mixolydian or Dorian), 0.3 a winter night |
| `danger` | A storm, or wolves at the fence (0.5-0.8): the tension layer and minor harmony; 0 when safe |
| `underground` | Inside a house, the shop or the barn: closer and drier, no tambourine |
| `variation` | Each village or farm area gets its own tune |
| stings | Level up (skill up), Discovery (a new crop or recipe), Victory (a festival win or a finished order), Failure (a crop lost) |

**A fantasy RPG** (`fantasy_music` for the world, `action_music` for fights, `title_music`
for the menu, all in the same key so a crossfade does not clash):

| Input | Driven by |
|---|---|
| `underground` | The overworld (0) or a dungeon (1). The dungeon switches to 4/4 with choir, drone and celesta at the next phrase. |
| `intensity` | Exploring (0.2), travelling or a quest active (0.5), nearing a boss (0.8) |
| `danger` | Enemies that have seen you: 0.4 when spotted, 0.8 when chasing. Crossfade to `action_music` when a fight starts. |
| `mood` | The region: 0.75 a sunny shire, 0.5 a forest, 0.3 a cursed swamp |
| `time_of_day` | Night thins the overworld and darkens it |
| `variation` | Each region or dungeon gets its own theme |
| `action_music` `intensity` | The fight: 0.3 one weak enemy, 0.6 a group, 1.0 the boss's last phase; `danger` 1 when the player is low on health |
| stings | Victory (fight won), Level up, Discovery (a chest or secret), Failure (party defeated) |

## How it is made

* Harmony comes from banks of written periods per mode
  (`crates/brusverk-core/src/generators/music/theory.rs`). Each period has an antecedent with
  a half cadence, a consequent that closes on the tonic, and a contrasting B phrase.
* Melodies are realised from a motif. The motif plays over the phrase's first two bars, its
  first bar is sequenced onto the third bar's chord, and a cadence figure steps into the
  goal. Notes on the beat are chord tones. The line moves mostly by step, and a leap is
  answered by a step back. Calm tiers thin the line to its beats; busy tiers add passing
  notes.
* Pads, string chords and guide tones are voice-led: each voice moves to the nearest note of
  the next chord, and common tones are held through.
* Timing and velocity are humanised. The bass and drums are tighter than the melody, strums
  roll across the strings, simple metres swing their off-beat eighths a little, and accents
  follow the metre and the phrase's arch.
* The instruments are tuned against CC0 recordings (Freesound). Their measurements are in
  `tests/adaptive_music.rs`: harmonic levels, centroid and ring time of a nylon guitar,
  ukulele, accordion, string section, choir, upright piano and glockenspiel.
* The loudness sits with `jungle_music` (about -16 LUFS calm, -14 at full). The spectral
  balance was compared with CC0 game-music tracks (orchestral, acoustic, tense and chiptune).

To render a listening tour of any style with captions:

```
cargo run -p brusverk-core --release --example render_adaptive -- timeline cozy_music cozy.wav
```
