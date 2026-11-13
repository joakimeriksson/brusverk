# Testing

## Test suites

```sh
cargo test -p brusverk-core
```

The core's tests live in `crates/brusverk-core/tests/`, one file per family or subsystem
(`synth`, `jet`, `generators`, `graph`, `foley`, `wildlife`, `jungle`, `animals`, `ui`,
`chip` and more). Many of them check a sound against what was measured in reference
recordings, not only that the code runs.

The Godot extension has two headless tests, run against the demo project after building the
extension (see [Getting started](getting-started.md)):

```sh
godot --headless --path godot -s tests/smoke.gd      # resource API and the mix path via mix_audio()
godot --headless --path godot -s tests/finished.gd   # one-shots really end: real players, await finished
godot --headless --path godot -s tests/rooms.gd      # rooms, occlusion, the demo scene, the bus effect, docs/rooms.md's examples
```

`finished.gd` matters because Godot ends a playback only when `mix()` returns fewer frames than
it asked for. It catches a playback that goes quiet but keeps returning full buffers.

To check that a change leaves every sound bit-identical, hash all of them before and after:

```sh
cargo run -p brusverk-core --release --example hash_all -- models > before.txt
```

`-- models --placed` renders them all through the room and occlusion processor switched off; the
hashes must equal a plain run. Room presets are measured with `tools/room_measure.py` (RT60 per
octave band, EDT, C50) against reference impulse responses; see [Rooms](rooms.md#how-it-was-tuned).

## Test bench

```sh
tools/test_dashboard.py            # everything -> dashboard/index.html (open it in a browser)
tools/test_dashboard.py --quick    # skip the release benchmarks
tools/test_dashboard.py --sounds   # only re-render and re-review the sounds
tools/test_dashboard.py --restyle  # re-apply the page template to the last results
```

It writes one page with every test surface:

- the core test suites and clippy;
- the wasm build, exercised the way the web lab uses it;
- the web lab itself in headless Chrome, with the sound of every tab **measured**
  (`tools/web_audio_check.mjs [url]`, which also works against the deployed site);
- the headless Godot smoke test, and a scene-tree test that plays one-shots through real
  `AudioStreamPlayer`s and awaits `finished`;
- release-build speed figures;
- a **sound review**: each generator and model file rendered with a standard 10 s input
  sweep, shown as a spectrogram with a play button, and scored by detectors for faults found
  by reading spectrograms.

Continuous sounds are checked for *Bounded*, *Follows input*, *No dropouts*, *Not a chime*
(noise-like sounds ringing at fixed pitches; calibrated at 0.9 dB for the shipped rain against
6.6 dB for rain forced to one pitch), *Audible* and *Presets in range*. Event sounds are fired
four times (full power twice, weak, distant) and checked for *Fires*, *Rings out*, *Varies*
between identical triggers, *Responds to power*, *Distance dulls* and *Stereo* (a real image,
not out of phase). A **Stereo: before and after** section plays the same triggers at width 0
and at the designed width, with the measured L/R correlation and CPU cost.

Sounds that legitimately break a rule are marked exempt with the reason. The script exits
non-zero when anything needs attention, so it can gate CI. It needs numpy, scipy and
matplotlib; it uses node, godot, ffmpeg and the wasm toolchain when present and reports them as
skipped when not.
