#!/bin/sh
# Record game footage from Dirtrace (~/work/dirtrace, a Godot game whose sound is all Brusverk) with
# Godot's movie maker: rendered offline at a locked 60 fps with the game's own audio mix, no screen
# capture, at the game's native 1920x1080. The player's vehicle is on autopilot and the music is off.
# Run from the repo root. Each take is vehicle:track:frames; TAKES overrides the list.
#   plugger: the Muscle V8 (the race start: countdown, GO, the pack launching)
#   rig:     the big diesel V8 rig (canyon and jump on Rustback)
#   buggy:   the Blown V8 on the snow of Frostbite Pass
# AI races are not deterministic: a new capture differs from the last, so re-pick the cut times.
set -e
mkdir -p clips_out
for v in ${TAKES:-plugger:rustback:1800 rig:rustback:2700 buggy:frostbite:2700}; do
  name=${v%%:*}; rest=${v#*:}; track=${rest%%:*}; frames=${rest#*:}
  DR_AUTOPILOT=1 DR_VEHICLE=$name DR_TRACK=$track DR_NO_MUSIC=1 \
    godot --path "$HOME/work/dirtrace" --write-movie "$PWD/clips_out/dirtrace_$name.avi" \
    --fixed-fps 60 --quit-after "$frames" res://scenes/race.tscn 2>&1 | tee "clips_out/dirtrace_$name.log" \
    | grep -E "SCRIPT ERROR|fallback|frames" || true
done
