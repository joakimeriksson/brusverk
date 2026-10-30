#!/bin/sh
# The 45 s YouTube film (1920x1080@60): Dirtrace footage around an 18 s engine panel, the refitted V8s.
# Run from the repo root. Needs the Dirtrace captures from tools/clips/dirtrace_capture.sh
# (clips_out/dirtrace_{plugger,rig,buggy}.avi). Output: clips_out/youtube/v8_youtube_1080p.mp4.
set -e
mkdir -p clips_out/youtube
# Preset switches must match the segment times in tools/clips/v8_hd.json.
cargo run -q -p brusverk-core --example render_timeline --release -- piston clips_out/v8_hd.wav 18 --trace clips_out/v8_hd.csv \
  0:preset="Muscle V8" 1.0:throttle=0.55/0.08 1.35:throttle=0/0.05 2.0:throttle=0.8/0.08 2.4:throttle=0/0.05 \
  2.9:throttle=1/0.3 4.1:throttle=0/0.05 \
  4.5:preset="Flat-plane V8" 5.1:throttle=1/0.1 7.6:throttle=0/0.05 8.2:throttle=1/0.05 8.7:throttle=0/0.05 \
  9.0:preset="Blown V8" 9.6:throttle=0.6/0.08 9.9:throttle=0/0.05 10.4:throttle=1/0.2 10.4:boost=1/0.3 \
  12.6:throttle=0/0.05 12.6:boost=0/0.2 \
  13.5:preset="War rig V8" 14.2:throttle=1/0.3 17.0:throttle=0/0.05
# The panel sits 2.5 dB down, level with the game (-2.5 dB in v8_youtube.json): about -13 LUFS each, -14 overall.
ffmpeg -v error -y -i clips_out/v8_hd.wav -af volume=-2.5dB clips_out/v8_hd_mix.wav
python3 tools/clips/compose.py tools/clips/v8_hd.json hd clips_out/youtube/v8_hd_1080p.mp4
python3 tools/clips/design.py tools/clips/v8_youtube.json hd clips_out/youtube/v8_youtube_1080p.mp4
