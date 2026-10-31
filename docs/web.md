# The web site, the Sound Lab and WebAssembly

The site is live at **https://joakimeriksson.github.io/brusverk/**, and the Sound Lab at
[`/lab.html`](https://joakimeriksson.github.io/brusverk/lab.html). `web/` is a static site
with no build step of its own apart from the engine.

## Sound Lab

The Sound Lab runs the *same* Rust engine, compiled to WebAssembly, inside an AudioWorklet.
It has four tabs:

| Tab | What it does | Godot counterpart |
|---|---|---|
| **Engines** | Jet engine dyno: throttle, boost, speed and damage, RPM gauge, spectrum, presets, tuning | `JetEngineStream` + `pb.set_state(...)` |
| **Generators** | The whole generator library with input sliders, presets and tuning; for model files a live editor (edit, Ctrl+Enter, hear it) with a node reference | `SoundGenerator` + `pb.set_input(...)` |
| **Sound FX** | sfxr-style presets fired with a seed, mutate, waveform preview, recent list, WAV download | `SynthStream.from_preset(name, seed)` |
| **Instrument** | Playable keyboard (mouse, touch or computer keys), pitch bend, Lead, Bass, Pad and Pluck patches | `SynthStream` with `one_shot = false` |

Every tab has a tuning section generated from the engine's own parameter table and a copy
button for the parameters as JSON, which `JetEnginePatch.from_json()`,
`SynthPatch.from_json()` and `SoundGenerator.set_params_json()` accept unchanged.

Links can open a tab or a sound directly:

- `lab.html?tab=sfx` opens a tab (`engines`, `models`, `sfx` or `inst`).
- `lab.html?gen=piston&preset=Heavy%20truck` opens a generator with a preset.
- `lab.html?model=campfire` opens a model file.

## The landing page

The landing page (`web/index.html`) plays short demos. Each one is a script in
`web/demos.js`: which generators to run and how their inputs move over time. The page runs the
script through the wasm engine faster than real time, paints the spectrogram and plays the
result, so adding a demo is adding an entry to that list.

## Building and serving it locally

```sh
rustup target add wasm32-unknown-unknown     # once
./web/build.sh                               # -> web/pkg/brusverk_wasm.wasm (about 1 MB)
python3 -m http.server -d web 8000           # open http://localhost:8000 (the lab is /lab.html)
```

The page must be served over http; opened as a local file it cannot load the engine module.

If your day-to-day `cargo` is Homebrew's (no wasm target) and rustup is the keg-only formula:
`CARGO=/opt/homebrew/opt/rustup/bin/cargo ./web/build.sh`. The script runs `wasm-opt -Os` on
the module when `wasm-opt` is installed.

## The wasm module

`crates/brusverk-wasm` exposes a plain C ABI, with no bindgen glue, and the module has zero
imports. It covers the whole engine:

- `jet_*`: the jet engine (controls, presets, params, JSON, render, rpm).
- `synth_*`: the synth (SFX presets, mutate, notes, params, JSON, render, preview).
- `model_*`: generators and model files (library listing, create from a name or from model
  text, description, inputs, params, presets, trigger, mono and stereo render, pitch ratio).
- `gs_meta_json` (version and parameter tables) and small allocation and string helpers
  (`gs_alloc_f32`, `gs_str_ptr`...).

`web/jet-worklet.js` instantiates it on the audio thread, one node per tab.

## GitHub Pages

`.github/workflows/pages.yml` builds the wasm and deploys `web/` on every push to `main` (it
enables Pages itself on the first run).

## The Godot extension on the web

This page is about the site's own wasm build. Running the Godot extension inside a Godot web
export is a separate, experimental build; see
[Getting started](getting-started.md#web-export).
