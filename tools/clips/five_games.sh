#!/bin/sh
# Brusverk five-games montage, round 2 (spec: tools/clips/five_games.json). Run from the repo root.
# Logo open; Hearthvale, the jungle, Dirtrace, Deepkeep and Neon Velocity, ~15 s each; 15 s in the Sound Lab;
# end card over the Lab. About 98 s.
# Needs: ~/work/hearthvale/out/hearthvale.mp4 (its tools/capture.sh), ~/work/deepkeep/out/deepkeep.mp4,
# clips_out/jungle_trailer/shots/*, and the captures in clips_out/five_games/raw (CAPTURE=1 remakes them).
# Output: clips_out/five_games/five_games_{1080p,1080sq}.mp4, normalised to -16 LUFS, plus copies in
# ~/Movies/brusverk-clips/brusverk_five_games_{YouTube_1080p,1080sq}.mp4.
set -e
O=clips_out/five_games
R=$PWD/$O/raw
mkdir -p $O/audio $O/raw $O/lab ~/Movies/brusverk-clips

# ---- Game captures (CAPTURE=1). Each game runs with its own autopilot and its music off (the music in
# Dirtrace and Neon Velocity is not Brusverk). The games' own settings files set the mix, through a private
# HOME so the player's real settings are untouched:
#   Dirtrace: engines 0.45, effects 0.30. At the player's 0.9/0.65 the Engines bus drove the master hard limiter
#     (-1 dB) about 30 % of the time (-9 LUFS, crushed); with these faders it never limits, and the engines sit
#     further over the crowd, wind and SFX.
#   Neon Velocity: engines 0.75, effects 0.35: the jets about 5 dB further over the rain and SFX.
if [ -n "$CAPTURE" ]; then
  H=$PWD/$O/home
  D="$H/Library/Application Support/Godot/app_userdata"
  mkdir -p "$D/Dirtrace" "$D/Neon Velocity"
  printf '[audio]\n\nmaster=1.0\nmusic=0.6\neffects=0.3\nengines=0.45\ndoppler=1.5\n' > "$D/Dirtrace/settings.cfg"
  printf '[audio]\n\nmaster=1.0\nmusic=0.9\neffects=0.35\nengines=0.75\n' > "$D/Neon Velocity/settings.cfg"
  for v in plugger rig; do
    (cd ~/work/dirtrace && HOME=$H DR_AUTOPILOT=1 DR_VEHICLE=$v DR_TRACK=rustback DR_NO_MUSIC=1 godot --path . \
      --write-movie $R/dt_${v}3.avi --fixed-fps 60 --quit-after 2700 res://scenes/race.tscn > $R/dt_${v}3.log 2>&1)
  done
  (cd ~/work/godotgame && HOME=$H AG_TRACK=0 AG_AUTOPILOT=1 AG_NO_MUSIC=1 godot --path . --always-on-top \
    --write-movie $R/neon3.avi --fixed-fps 60 --quit-after 2700 scenes/main.tscn > $R/neon3.log 2>&1)
  # Keep compact sources (H.264 crf 14, PCM audio) and drop the AVIs. AI races differ per run: re-pick cut times.
  for f in dt_plugger3 dt_rig3 neon3; do
    ffmpeg -v error -y -i $R/$f.avi -c:v libx264 -preset slow -crf 14 -pix_fmt yuv420p -c:a pcm_s16le $R/$f.mov
    rm -f $R/$f.avi
  done
fi

# ---- Brusverk builds from a clean export of HEAD (the checkout may hold someone's uncommitted work), plus an
# optional PATCH, in a private target dir that is deleted at the end.
S=$PWD/$O/src_head
T=$PWD/$O/target_tmp
rm -rf $S && mkdir -p $S && git archive HEAD | tar -x -C $S
[ -n "$PATCH" ] && (cd $S && git apply "$PATCH")
RUSTUP=/opt/homebrew/opt/rustup/bin
(cd $S && CARGO_TARGET_DIR=$T RUSTC=$($RUSTUP/rustup which rustc) $RUSTUP/cargo build -q -p brusverk-wasm --profile wasm --target wasm32-unknown-unknown)
(cd $S && CARGO_TARGET_DIR=$T cargo build -q --release -p brusverk-core --example render_timeline --example render_ui)
B=$T/release/examples/render_ui

# Logo open and end-card sounds: Brusverk's UI kit (Glass).
$B seq $O/audio/open_glass.wav 3.4 preset=Glass 0.30:ui_open 0.95:ui_level_up
$B seq $O/audio/end_glass.wav 4 preset=Glass 0.1:ui_fanfare
python3 tools/clips/five_games_open.py hd $O/audio/open_glass.wav $O/open_1080p.mov 3
python3 tools/clips/five_games_open.py square $O/audio/open_glass.wav $O/open_sq.mov 3

# ---- Sound Lab finale: a copy of web/ with the fresh wasm, served locally, driven and filmed in headless Chrome
# (tools/clips/five_games_lab.py); its sound is the same timeline rendered offline.
rm -rf $O/lab_site && cp -R $S/web $O/lab_site && mkdir -p $O/lab_site/pkg
cp $T/wasm32-unknown-unknown/wasm/brusverk_wasm.wasm $O/lab_site/pkg/
python3 -m http.server -d $O/lab_site 8765 >/dev/null 2>&1 &
SERVER=$!
sleep 1
export TMPDIR=$PWD/$O/lab
uv run -q tools/clips/five_games_lab.py audio $T/release/examples/render_timeline $O/lab/lab_audio.wav
URL="http://localhost:8765/lab.html?gen=piston&preset=Muscle%20V8"
uv run -q tools/clips/five_games_lab.py film "$URL" hd $O/lab/lab_audio.wav $O/lab/lab_1080p.mov
uv run -q tools/clips/five_games_lab.py film "$URL" square $O/lab/lab_audio.wav $O/lab/lab_sq.mov
kill $SERVER
unset TMPDIR
rm -rf $T $S

# ---- The cut.
python3 tools/clips/five_games_design.py tools/clips/five_games.json hd $O/raw_1080p.mp4
python3 tools/clips/five_games_design.py tools/clips/five_games.json square $O/raw_1080sq.mp4

# Final loudness: a static gain to -16 LUFS integrated (measured), then check true peak <= -1 dBTP.
for m in 1080p 1080sq; do
  I=$(ffmpeg -nostats -i $O/raw_$m.mp4 -af ebur128=framelog=quiet -f null - 2>&1 | sed -n '/Summary/,$p' | awk '/I:/{print $2; exit}')
  G=$(python3 -c "print(round(-16.0 - ($I), 2))")
  echo "$m: $I LUFS -> gain $G dB"
  ffmpeg -v error -y -i $O/raw_$m.mp4 -c:v copy -af "volume=${G}dB" -c:a aac -b:a 192k -ar 48000 -movflags +faststart $O/five_games_$m.mp4
  rm -f $O/raw_$m.mp4
  ffmpeg -nostats -i $O/five_games_$m.mp4 -af ebur128=peak=true:framelog=quiet -f null - 2>&1 | sed -n '/Summary/,$p' | grep -E "I:|LRA:|Peak:" | tee $O/loudness_$m.txt
done
cp $O/five_games_1080p.mp4 ~/Movies/brusverk-clips/brusverk_five_games_YouTube_1080p.mp4
cp $O/five_games_1080sq.mp4 ~/Movies/brusverk-clips/brusverk_five_games_1080sq.mp4
