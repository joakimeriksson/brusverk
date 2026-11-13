"""Demo reel of every cozy sound with its main input swept, as a WAV and a labelled MP4 (scrolling
spectrogram), at the sounds' own levels (not normalised: relative loudness is part of the demo).

  python -I tools/cozy/reel.py out_basename        (from the repository root, after
      cargo build -p brusverk-core --release --example render_animals)

Writes out_basename.wav and out_basename.mp4."""
import os
import subprocess
import sys
import tempfile

TARGET = os.environ.get("CARGO_TARGET_DIR", "target")
RENDER = os.path.join(TARGET, "release", "examples", "render_animals")
FONT = os.path.expanduser("~/work/gamesynth/target/clip-fonts/SairaCondensed-Bold.ttf")

STEP5 = "@0.1,1.6,3.1,4.6,6.1"
# (label, render args): events are triggered five times while their main input steps 0 -> 1;
# continuous sounds have their main input swept over the clip.
CASES = [
    ("dog_bark  size 0 -> 1 (excitement 0.4)", f"dog_bark Default 7.5 size=0:0,6.1:1 excitement=0.4 {STEP5}"),
    ("dog_bark  excitement 0 -> 1", f"dog_bark Default 8 size=0.6 excitement=0:0,6.1:1 {STEP5}"),
    ("dog_whine  mood 0 -> 1", f"dog_whine Default 8.5 mood=0:0,6.1:1 {STEP5}"),
    ("dog_pant  effort 0 -> 1", "dog_pant Default 7 effort=0:0,6:1"),
    ("dog_growl  anger 0 -> 1", "dog_growl Default 8 anger=0:0,7:1"),
    ("cat_meow  mood 0 -> 1", f"cat_meow Default 7.6 mood=0:0,6.1:1 {STEP5}"),
    ("cat_meow  size 0 -> 1 (kitten .. tom)", f"cat_meow Default 7.6 size=0:0,6.1:1 mood=0.6 {STEP5}"),
    ("cat_purr  contentment 0 -> 1", "cat_purr Default 7 contentment=0:0,6:1"),
    ("cat_hiss  anger 0 -> 1", f"cat_hiss Default 7.6 anger=0:0,6.1:1 {STEP5}"),
    ("chicken_flock  activity 0 -> 1, then alarmed", "chicken_flock Free\\ range 10 activity=0:0,6:1 mood=0:0,6:0.1,9:1"),
    ("rooster  size 0 -> 1", "rooster Default 9 size=0:0,6:1 @0.1,3.1,6.1"),
    ("cow_moo  mood 0 -> 1 (bawl at the end)", "cow_moo Default 12 mood=0:0,9:1 @0.1,3.1,6.1,9.1"),
    ("sheep_bleat  size 0 -> 1 (lamb .. ram)", "sheep_bleat Default 9 size=0:0,6:1 mood=0.2 @0.1,3.1,6.1"),
    ("goat_bleat  size 0 -> 1 (kid .. goat)", "goat_bleat Default 7 size=0:0,4:1 mood=0.2 @0.1,2.1,4.1"),
    ("pig_grunt  excitement 0 -> 1 (squeal)", f"pig_grunt Default 8.5 excitement=0:0,6.1:1 {STEP5}"),
    ("duck_quack  excitement 0 -> 1", f"duck_quack Default 7.5 excitement=0:0,6.1:1 {STEP5}"),
    ("herd  Sheep, activity 0 -> 1", "herd Sheep 10 activity=0:0,8:1"),
    ("herd  Cows", "herd Cows 10 activity=0.8"),
    ("herd  Duck pond", "herd Duck\\ pond 8 activity=0.7"),
    ("herd  Pig pen", "herd Pig\\ pen 8 activity=0.7 mood=0.5"),
    ("dig  wetness 0 -> 1 (spade)", f"dig Default 7.5 wetness=0:0,6.1:1 {STEP5}"),
    ("dig  hoe", "dig Default 4 tool=1 @0.1,0.8,1.5,2.2,2.9"),
    ("watering_can  flow 0 -> 1, soil -> leaves", "watering_can Default 8 flow=0:0,3:1 target=0:0,4:0,7:1"),
    ("harvest  root crop, then fruit", "harvest Default 6 kind=0:0,2.9:0,3:1 @0.1,1.5,3.1,4.5"),
    ("rustle  Corn field, speed 0 -> 1", "rustle Corn\\ field 8 speed=0:0,7:1"),
    ("chop  split 0 -> 1", f"chop Default 7.5 split=0:0,6.1:1 {STEP5}"),
    ("saw  speed 0 -> 1", "saw Default 8 speed=0:0,7:1"),
    ("hammer  depth 0 -> 1 (driving a nail)", "hammer Default 4.4 depth=0:0,3.4:1 @0.1,0.5,0.9,1.25,1.6,1.9,2.2,2.5,2.8,3.1,3.4"),
    ("fishing_cast  power 0.3 -> 1", "fishing_cast Default 7 power=0:0.3,4:1 @0.1,2.1,4.1"),
    ("reel  speed 0 -> 1, then a fish runs (drag)", "reel Default 9 speed=0:0,4:1,5:0 drag=0:0,5:0,5.5:1,8:0.4"),
    ("bobber  lands, then bites", "bobber Default 7 bite=0:0,2:0,2.1:0.6,4:1 @0.1,1.1,2.2,4.3"),
    ("fish_splash  size 0 -> 1", "fish_splash Default 7 size=0:0,4:1 @0.1,2.1,4.1"),
    ("sizzle  heat 0 -> 1", "sizzle Default 8 heat=0:0,7:1"),
    ("boil  heat 0 -> 1, then the lid on", "boil Default 12 heat=0:0,8:1 lid=0:0,8:0,9:1"),
    ("kettle  heat 0 -> 1", "kettle Default 14 heat=0:0,12:1"),
    ("door  open, open, close, slam", "door Default 8 action=0:0,3.9:0,4:1 power=0:0.3,3.9:0.8,4:0.3,6:1 @0.1,2.0,4.1,6.1"),
    ("door  Old creaky, open slowly", "door Old\\ creaky 4 power=0.2 action=0 @0.1"),
    ("shop_bell  power 0.2 -> 1", "shop_bell Default 7 power=0:0.2,4.6:1 @0.1,2.1,4.6"),
    ("shop_bell  Jingle bells", "shop_bell Jingle\\ bells 3 @0.1"),
    ("coins  amount 0 -> 1 (counter)", "coins Default 7 amount=0:0,4.6:1 @0.1,2.1,4.6"),
    ("coins  purse, amount 0 -> 1", "coins Default 5 purse=1 amount=0:0,3:1 @0.1,1.6,3.1"),
    ("windmill  speed 0 -> 1", "windmill Default 12 speed=0:0,10:1 load=0.5"),
    ("water_wheel  speed 0 -> 1", "water_wheel Default 10 speed=0:0,8:1"),
    ("cart  speed 0 -> 1, dirt -> cobbles", "cart Default 12 speed=0:0,4:0.7 surface=0:0,5:0,11:1"),
]


def main():
    base = sys.argv[1]
    tmp = tempfile.mkdtemp()
    wavs, draw, t = [], "", 0.0
    for i, (label, args) in enumerate(CASES):
        w = os.path.join(tmp, f"c{i}.wav")
        subprocess.run(f"{RENDER} {w} {args}", shell=True, check=True, stdout=subprocess.DEVNULL)
        dur = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", w], capture_output=True, text=True).stdout)
        lf = os.path.join(tmp, f"l{i}.txt")
        open(lf, "w").write(label)
        end = t + dur + 0.6
        draw += f",drawtext=fontfile={FONT}:fontsize=44:fontcolor=white:x=40:y=28:textfile={lf}:enable='between(t,{t:.2f},{end:.2f})'"
        wavs.append(w)
        t = end
    gap = os.path.join(tmp, "gap.wav")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-t", "0.6", "-i", "anullsrc=r=48000:cl=stereo", gap], check=True)
    lst = os.path.join(tmp, "list.txt")
    with open(lst, "w") as f:
        for w in wavs:
            f.write(f"file '{w}'\nfile '{gap}'\n")
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", lst, "-c", "pcm_s16le", base + ".wav"], check=True)
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-i", base + ".wav", "-filter_complex",
         f"[0:a]asplit[a1][out];[a1]showspectrum=s=1280x620:slide=scroll:fscale=log:scale=log:color=magma:legend=0:fps=30,pad=1280:720:0:100:color=0x0F141B{draw}[v]",
         "-map", "[v]", "-map", "[out]", "-c:v", "libx264", "-crf", "22", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", base + ".mp4"],
        check=True,
    )
    print(base + ".wav", base + ".mp4", f"{t:.0f} s")


if __name__ == "__main__":
    main()
