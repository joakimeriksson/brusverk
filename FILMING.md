# Filming Brusverk demo clips

Working notes for 15-30 s social clips (X, LinkedIn). If a session dies, resume from here.
The brief came from a Claude session on Joakim's other Mac on 2026-10-06. Work is done on this
Mac (macOS 26.6, arm64).

## Deliverable

- MP4, H.264 + AAC 192k, 48 kHz stereo, 1280x720 @ 60 fps, 15-30 s.
- Plus a 1080x1080 square variant for the LinkedIn feed.
- Feeds autoplay muted, so the sound must be visible (spectrum/waveform) and the clip
  must show a "SOUND ON" cue.
- Pitch: "Game sound without sound files". Show a value change, then the different
  sound that comes out.

## This machine (checked 2026-10-06)

| Thing | Finding |
|---|---|
| ffmpeg | 7.1 (Homebrew), **has libfreetype → drawtext works**; showspectrum/showwaves/showcqt present |
| OBS | 27.2.4, too old for per-application audio capture (needs OBS 30+); browser audio would need BlackHole |
| Loopback | BlackHole2ch installed |
| Repo | ~/work/gamesynth |

## Route: B, offline render + ffmpeg compositing (chosen)

No screen capture and no OBS. Everything is scripted and repeatable:

1. `crates/brusverk-core/examples/render_timeline.rs` renders a model (TOML file or
   native generator) to a stereo WAV while moving inputs/params on a timeline:
   `t:name=value[/glide]`. Moves happen on one running instance, so nothing clicks.
2. `tools/clips/compose.py <clip.json> <wide|square> <out.mp4>` builds the video:
   - a code panel with the model's values; changed lines are highlighted per segment;
   - a live scrolling log-frequency spectrogram (5 s window) and a waveform;
   - captions, an orange SOUND ON pill, the wordmark, and an end card;
   - site colours (`web/lab.html`) and fonts (IBM Plex Mono, Saira Condensed, OFL,
     fetched once into `target/clip-fonts`).
3. One script per clip, e.g. `sh tools/clips/campfire.sh` (run from the repo root, ~30 s).
   Output goes to `clips_out/`.

The audio is the engine's own render, bit-exact and not re-recorded, which fits the
"no audio files" pitch. The timeline in the `.sh` file must match the segment times in the
`.json` file.

Why not route A: OBS 27 can't capture one app's audio, so it would need BlackHole plus a
Multi-Output Device, and a hand-performed or JS-driven take. The lab UI would look nice, but
route B already shows the claim (the value change) more legibly.

## Scripts

### 1. V8: "This muscle V8 isn't a recording" (built, 24 s, the lead clip)

Joakim's call (2026-10-06): the V8 is the lead and the Muscle V8 opens. The `piston` generator
is fitted to a real Rover V8 recording and Joakim has approved it by ear. `sh tools/clips/v8.sh`.
The code panel shows `SoundGenerator.create("piston")`, a live throttle bar with the engine's
RPM (from the render's `--trace`), and the params that each preset changes.

| t | Engine (preset) | Throttle | Caption |
|---|---|---|---|
| 0 | Muscle V8 | idle, blips at 1.2 and 2.6, pull at 4.0, lift at 5.6 (burble) | This muscle V8 isn't a recording. / Firing order, two exhaust banks, pipes in metres. |
| 7 | Flat-plane V8 | to the 8500 limiter, lift, stab | Swap the crankshaft. / Flat-plane: it screams to the limiter. |
| 13 | big diesel rig (preset `War rig V8` in code) | pull 13.8-16.8, lift (engine brake, blow-off) | Or build a big diesel rig. / 3.4 m stacks, a turbo, an engine brake. |
| 19.5 | end card over the rig idling | | Game sound without sound files. / repo URL / Rust · Godot 4 · WebAssembly |

Preset switches are fresh instances crossfaded over 50 ms. Loudness is −13.0 LUFS and the peak
is 0.955.

### 1b. V8 + Dirtrace: the lead clip now (built, 25.4 s)

Game footage around a shorter engine panel, so the clip is not only an engine
(`tools/clips/v8_game.json`, joined by `tools/clips/assemble.py`):

| t | Piece | Caption |
|---|---|---|
| 0-3.4 | Dirtrace race start (plugger, Muscle V8): countdown, GO!, the pack launches | Every engine you hear is synthesized live. |
| 3.4-16.9 | Engine panel, `tools/clips/v8_mid.json` (Muscle → flat-plane → big diesel rig, 13.5 s) | as before |
| 16.9-21.9 | Dirtrace rig: canyon, then a jump | Same big diesel rig, in the game. |
| 21.9-25.4 | End card over the rig | Game sound without sound files. |

- Footage comes from `sh tools/clips/dirtrace_capture.sh`: Godot's movie maker records it
  offline at a locked 60 fps with the game's own audio. It runs with `DR_AUTOPILOT`, `DR_NO_MUSIC`
  (the music is .ogg; every other sound is a Brusverk generator, and the logs show no fallback)
  and the Rustback track.
- AI races are not deterministic, so a new capture differs from this one; keep the `.avi` files
  in `clips_out/` (gitignored), or re-pick the timestamps after a new capture.
- Game audio is turned down 2 dB to sit with the panel; the whole clip is −13 LUFS.
- Outputs: `clips_out/v8_game_720p.mp4` and `v8_game_1080sq.mp4`, both also in
  ~/Movies/brusverk-clips.

### 1c. V8 + Dirtrace, motion-designed (built 2026-10-08, same cut and audio as 1b)

`CLIPS=clips_out sh tools/clips/v8_game_design.sh` writes `clips_out/design/v8_game_720p.mp4`,
`v8_game_1080sq.mp4` and a before/after sheet `compare.png` (about 2 minutes).
Direction, "live signal": sound is shown as a signal everywhere, and every motion is something a
scope or a telemetry readout would do. The orange trace that draws the waveform also does the cuts.

- Cuts: a scope-trace sweep (xfade custom + a glowing orange line), 0.2 s, starting on the sound cut.
- Brand: a badge (symbol, wordmark, SOUND ON with a live mini waveform of the game audio) top-centre
  on game footage from frame 0, between the position list and the minimap. The end card has the full
  logo: the symbol pops in and sends three sound arcs out, then the wordmark, the claim, the typed URL.
- Game footage: a slow push-in (a 3 % settle on the cut back, none on frame 0, so the thumbnail
  HUD is whole), a grade towards the panel's navy, a vignette. The lower third has the panel's orange
  "changed line" marker, slides in and types its sub line.
- Panel (`compose.py --motion`, spec `v8_mid_design.json`): captions slide and type in; changed
  values flash and roll in, cascading down the lines; a segmented rev meter with peak hold and the
  redline at `engine/max_rpm` (it moves with the preset; the number turns red at the limiter);
  a glow on the spectrogram and waveform, its empty start in panel colour instead of black.
- Audio: design.py runs assemble.py's audio graph, so the AAC stream is bit-identical to 1b's
  (checked by md5 of the copied stream); −13.0 LUFS, peak −0.4 dBFS.

### 1d. YouTube film, 45 s at 1920x1080 (built 2026-10-29)

`sh tools/clips/v8_youtube.sh` (about 5 minutes) writes `clips_out/youtube/v8_youtube_1080p.mp4`, also
copied to ~/Movies/brusverk-clips. Same pipeline as 1c with a new `hd` mode in `compose.py` (the wide
layout scaled 1.5x, native 1920x1080, nothing upscaled), and the refitted V8s of a90ef38 in both the
panel and the game. Dirtrace's addon binary was rebuilt from this checkout for the captures, so the
game footage has the refitted Muscle V8 and Blown V8 too (`addons/gamesynth/bin` is gitignored there).

| t | Piece | Caption |
|---|---|---|
| 0-5 | Race start, Muscle V8 (plugger, Rustback) | Every engine you hear is synthesized live. |
| 5-23 | Engine panel, `tools/clips/v8_hd.json`: Muscle V8 (big-cam lope) → Flat-plane to the 8500 limiter → Blown V8 with the blower on a pull → big diesel rig with the engine brake | Not a recording. A physical model. / Swap the crankshaft. / Bolt on a blower. / Or build a big diesel rig. |
| 23-30 | The rig's canyon run (Rustback) | Same big diesel rig, in the game. |
| 30-36 | Buggy (Blown V8) on Frostbite Pass: a rival ATV passes, a jump | Powder snow, a blizzard, rivals flying past. |
| 36-41 | same take, runs on | Six vehicles. Six engines. Zero audio files. |
| 41-45 | End card over the snow | Game sound without sound files. |

- Captures: `sh tools/clips/dirtrace_capture.sh` (plugger 30 s, rig 45 s, buggy on Frostbite 45 s,
  about 6 minutes; 1.5 GB of .avi in `clips_out/`, gitignored). Races differ per capture, so re-pick
  the `start` times in `v8_youtube.json` from a contact sheet after a new capture.
- The panel's render is -10.6 LUFS; `v8_youtube.sh` takes it 2.5 dB down and the game 2.5 dB down
  (`game_gain_db`), so both sit near -13 LUFS; the film is -12.9 LUFS integrated.
- No "war" anywhere on screen: the rig is "a big diesel rig" (the preset keeps its name in code).

### 1e. v2 films: 38 s YouTube film and the 1c re-cut (built 2026-10-30)

`sh tools/clips/v8_v2.sh` (about 25 minutes) renders everything fresh and writes
`clips_out/youtube_v2/v8_youtube_v2_1080p.mp4` and `clips_out/v8_game_v2/v8_game_v2_{720p,1080sq}.mp4`
(copied to ~/Movies/brusverk-clips with a `_v2` suffix). The v1 files are untouched.

What changed against 1d, and why:
- **Hook**: the film opens on "GO!" (plugger, capture 4.0 s) and the car moves within 0.2 s, instead of a countdown at 0 km/h.
- **Panel**: replaced by `tools/clips/signal_panel.py`, drawn frame by frame with numpy + Pillow (run with
  `target/refs/.venv/bin/python`). A full-bleed scrolling spectrogram is the hero; a glowing oscilloscope
  trace of the actual output; a big rev counter with a segmented LED bar, peak hold and the redline at each
  preset's `engine/max_rpm`; chips read from the render's trace (LIMITER, BOOST, ENGINE BRAKE). Each preset
  switch is a beat: a flash, the orange scope sweep, a camera punch and the preset name slammed full-frame,
  then flown into the top-left label ("01 MUSCLE V8" ... "04 BIG DIESEL RIG"). Revs drive the motion (grid
  speed, the glow behind the counter, a shake on the limiter). The code card is smaller and only the changed
  values roll in. Panel 15.8 s instead of 18 (tighter timeline, same four presets).
- **Pacing**: 38 s instead of 45. A montage of three hard cuts (`"cut": "hard"`) with the lower third held
  across them (`"hold": true`) for "Six vehicles. Six engines. Zero audio files."
- **HUD**: a navy gradient scrim from the left edge and the bottom (`"scrim"` in the cut) calms the standings
  list and gives the lower third a bed; the controls strip under it is blurred (`"hud_dim"`).
- **End card**: its own frame-drawn card (signal_panel.py, kind "card"): the symbol (300 px) pops in on an
  engine blip and sends arcs out on each blip, the big wordmark rises, then the claim, the typed repo URL in a
  pill and the stack line, over a faint live spectrogram and scope trace of the same sound.

| t | Piece | Caption |
|---|---|---|
| 0-3 | Plugger launch, Muscle V8 (Rustback) | Every engine you hear is synthesized live. |
| 3-18.8 | Signal panel (`v8_v2_panel.json`): Muscle V8 → Flat-plane V8 → Blown V8 → big diesel rig | Not a recording. A physical model. / Swap the crankshaft. / Bolt on a blower. / Or build a big diesel rig. |
| 18.8-23.8 | Rig, canyon run | Same big diesel rig, in the game. |
| 23.8-29.1 | Buggy on Frostbite: a jump, an ATV and a rig fly past | Powder snow, a blizzard, rivals flying past. |
| 29.1-33.1 | Montage, hard cuts: rig launch, bike passes the buggy, bike passes the plugger | Six vehicles. Six engines. Zero audio files. |
| 33.1-38.1 | End card with the Muscle V8 sting | Game sound without sound files. / repo URL |

The 1c re-cut (`v8_game_v2.json`, 720p and 1080x1080, 28.8 s) is the same opening, panel, rig shot and
end card. Square mode has its own panel and card layouts.

Audio, all Brusverk, nothing reused from older clips:
- panel: `piston` presets Muscle V8, Flat-plane V8, Blown V8 and `War rig V8` (shown as "big diesel rig"),
  rendered by `render_timeline` (release build of this checkout) into `clips_out/youtube_v2/v8_v2.wav`, -2.5 dB;
- end-card sting: `piston`, preset Muscle V8, two throttle blips (`clips_out/youtube_v2/sting.wav`), +2 dB, faded out;
- game shots: the 2026-10-29 Dirtrace captures (addon built from this checkout), -2.5 dB;
- no music and no other sound; `"master_limit"` puts an oversampled limiter on the final mix.

Loudness (ebur128): YouTube film 38.1 s, -13.2 LUFS integrated, true peak -1.5 dBTP; the 1c re-cut (28.8 s, 720p and
1080x1080) -13.7 LUFS, -1.5 dBTP. Contact sheets: `clips_out/youtube_v2/sheet_film_v2.png`,
`clips_out/v8_game_v2/sheet_720p.png`, `sheet_1080sq.png`. The panel/card .mov intermediates are deleted after a build;
`v8_v2.sh` remakes them. The 2026-10-30 renders used the piston generator as committed in 62cfe6c (an uncommitted
diesel-clatter change to piston.rs landed later that morning; a rebuild would pick it up for the rig).
Older specs (v8.json, v8_mid*.json, v8_game*.json) now say "big diesel rig" too, but their rendered v1 mp4s
still have the old caption, and v8_game_design.json's start times point at the old captures: use v8_game_v2.

### 2. Campfire: parked

A 22 s campfire clip was built (`sh tools/clips/campfire.sh`, spec `tools/clips/campfire.json`)
and rejected: "The campfire is crap compared to the V8". It only comes back after the campfire
has been **tuned against a real campfire recording**. Reference recordings for it and other
realistic sounds are being collected into `target/refs/` (REPORT.md there).

### 4. Jungle commercial (in progress, 2026-10-15)

A friendly clip with no engines. The footage comes from `~/work/jungle`, a small Godot 2D jungle game
built for it and meant to grow into a platformer. Every sound in it is Brusverk running live, music
included (`jungle_music`). It is filmed with the movie maker (`JG_SCENE=commercial tools/capture.sh`):
a 1280x720 take and a separate native 1080x1080 take, plus `out/commercial_events.csv` for timing.
The branded cut is `design.py` with `{mode}` footage and `"continuous_audio": true`, so one unbroken
take keeps its sound across caption changes.

| t | Scene | Lower third (caption / code line) |
|---|---|---|
| 0-3 | Dawn jungle, howlers, the explorer sets off | Every sound here is synthesized live. / `SoundGenerator.create("jungle")` |
| 3-7 | Vine swing: yell, creak, whoosh | `vine.set_input("swing", speed)` |
| 7-11 | Gem chain climbing the scale, a macaw | `treasure.set_input("combo", n)` |
| 11-15 | Crocodile pond: hop the heads, jaws snap, bellow | `crocodile.trigger()` |
| 15-21 | Boulder chase, the music rises to Chase | Even the music. / `music.set_input("intensity", 1.0)` |
| 21-24 | Night pond: the music calms, frogs, fireflies | |
| 24-28 | End card | Game sound without sound files. |

Framing rule: the explorer walks above the lower third (feet at about y 480 wide, y 720 square).

### 3. Seed roulette (proposed, not built)

SFX presets: same preset, seeds 0..N, about 2 s each, with the seed number large on screen.
render_timeline does not do SFX patches yet.

**Tyre round, 2026-10-30.** The tyre read as "cracking nuts" in the film: discrete gravel crunch
bursts (vertical stripes on a spectrogram, which the gravel recording never has) and, on packed
snow, a 1.2 kHz squeak tone about twice a second. The `Knobbly` preset now has `gravel/crunch`,
`gravel/stones` and `snow/squeak` at 0 and the gravel roar weight raised so gravel sits within
1 dB of dirt. All three takes were re-captured with the rebuilt extension and the film re-cut.
Before/after renders of the tyre alone: `~/Movies/brusverk-clips/debug_tyres/tyre_alone/`.

## Checklist

- [x] Route chosen (B)
- [x] V8 clip, 1280x720@60 and 1080x1080@60 (`clips_out/`, copied to ~/Movies/brusverk-clips)
- [x] Joakim has watched the V8 + Dirtrace clip; the motion-designed cut (1c) approved 2026-10-08: "much cooler"
- [ ] Joakim watches the 45 s YouTube film (1d), re-cut 2026-10-30 with the crunch-free tyre
- [ ] Joakim watches the v2 films (1e), 2026-10-30
- [ ] Campfire tuned against a recording (then maybe re-cut its clip)
- [x] Reported back to the other session (first report was about the campfire draft; delivery unconfirmed)
- [x] Commit render_timeline + tools/clips
