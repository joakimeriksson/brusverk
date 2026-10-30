#!/bin/sh
# v2 promo films (FILMING.md, 1e): the 45 s YouTube film re-cut to 38 s, and the 1c social cut (720p + square),
# with the frame-drawn signal panel and logo end card (tools/clips/signal_panel.py). Run from the repo root.
# Needs the Dirtrace captures clips_out/dirtrace_{plugger,rig,buggy}.avi (tools/clips/dirtrace_capture.sh) and a
# Python with numpy, scipy and Pillow for signal_panel.py (PY, default target/refs/.venv/bin/python).
# Outputs: clips_out/youtube_v2/v8_youtube_v2_1080p.mp4, clips_out/v8_game_v2/v8_game_v2_{720p,1080sq}.mp4.
set -e
PY=${PY:-target/refs/.venv/bin/python}
mkdir -p clips_out/youtube_v2 clips_out/v8_game_v2
cargo build -q --release -p brusverk-core --example render_timeline
B=target/release/examples/render_timeline
# Panel audio, fresh from this checkout. Preset switches must match the segment times in v8_v2_panel.json.
# ("War rig V8" is the preset's name in code; on screen it is the big diesel rig.)
$B piston clips_out/youtube_v2/v8_v2.wav 15.8 --trace clips_out/youtube_v2/v8_v2.csv \
  0:preset="Muscle V8" 0.45:throttle=0.55/0.08 0.8:throttle=0/0.05 1.25:throttle=0.8/0.08 1.65:throttle=0/0.05 \
  2.0:throttle=1/0.3 3.25:throttle=0/0.05 \
  4.0:preset="Flat-plane V8" 4.35:throttle=1/0.1 6.4:throttle=0/0.05 6.9:throttle=1/0.05 7.35:throttle=0/0.05 \
  7.8:preset="Blown V8" 8.15:throttle=0.6/0.08 8.45:throttle=0/0.05 8.85:throttle=1/0.2 8.85:boost=1/0.3 \
  10.85:throttle=0/0.05 10.85:boost=0/0.2 \
  11.4:preset="War rig V8" 11.85:throttle=1/0.3 14.55:throttle=0/0.05
# End-card sting: the Muscle V8 blipped twice; the logo pops on the first blip, arcs go out on each.
$B piston clips_out/youtube_v2/sting.wav 5.5 --trace clips_out/youtube_v2/sting.csv \
  0:preset="Muscle V8" 0.12:throttle=0.95/0.04 0.42:throttle=0/0.05 1.05:throttle=0.7/0.04 1.3:throttle=0/0.05
for m in hd square; do
  t=$([ $m = hd ] && echo 1080p || echo sq)
  $PY tools/clips/signal_panel.py tools/clips/v8_v2_panel.json $m clips_out/youtube_v2/v8_v2_panel_$t.mov
  $PY tools/clips/signal_panel.py tools/clips/v8_v2_card.json $m clips_out/youtube_v2/v8_v2_card_$t.mov
done
python3 tools/clips/design.py tools/clips/v8_youtube_v2.json hd clips_out/youtube_v2/v8_youtube_v2_1080p.mp4
python3 tools/clips/design.py tools/clips/v8_game_v2.json wide clips_out/v8_game_v2/v8_game_v2_720p.mp4
python3 tools/clips/design.py tools/clips/v8_game_v2.json square clips_out/v8_game_v2/v8_game_v2_1080sq.mp4
