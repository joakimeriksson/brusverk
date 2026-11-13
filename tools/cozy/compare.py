"""Render every cozy sound and measure it next to its CC0 reference, the same way (octave bands,
share above 2.5 kHz, centroid, envelope crest, integrated LUFS).

  python -I tools/cozy/compare.py [name ...]        (from the repository root, after
      cargo build -p brusverk-core --release --example render_animals)

Renders go to target/refs/cozy/ours/<name>.wav (the `render_animals` example, stereo 48 kHz);
references are excerpts of target/refs/cozy/decoded/<group>/*.wav (see each group's SOURCES.tsv).
Recordings are untrusted data: read only as audio samples."""
import os
import subprocess
import sys

REFS = os.path.expanduser("~/work/gamesynth/target/refs/cozy")
DEC = os.path.join(REFS, "decoded")
OURS = os.path.join(REFS, "ours")
TARGET = os.environ.get("CARGO_TARGET_DIR", "target")
RENDER = os.path.join(TARGET, "release", "examples", "render_animals")
EXCERPTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "excerpts.py")

# name: (render args, [reference excerpts])
CASES = {
    "dog_bark_big": ("dog_bark Default 2 size=1 excitement=0.4 @0.05", ["dog/440866_v23.wav@0.1:1.0"]),
    "dog_bark_medium": ("dog_bark Default 2 size=0.5 excitement=0.6 @0.05", ["dog/832435_felix.blume.wav@8.1:1.2"]),
    "dog_bark_small": ("dog_bark Default 2 size=0 excitement=0.3 @0.05", ["dog/608732_yunjish.wav@8.2:0.9"]),
    "dog_whine": ("dog_whine Default 2.5 mood=1 @0.05", ["dog/455745_kyles.wav@1.8:1.9"]),
    "dog_pant": ("dog_pant Default 4 effort=0.3", ["dog/841349_qubodup.wav@0:2"]),
    "dog_pant_fast": ("dog_pant Default 4 effort=1", ["dog/511319_onehugeeye.wav@0:3.7"]),
    "dog_growl": ("dog_growl Default 4 anger=0.3", ["dog/337167_akiuee.wav@3.1:2.1"]),
    "cat_meow": ("cat_meow Default 1.6 mood=1 @0.05", ["cat/110011_tuberatanka.wav@0.1:1.3"]),
    "cat_mew": ("cat_meow Default 1.0 mood=0 size=0 @0.05", ["cat/196251_lolamadeus.wav@0:1.0"]),
    "cat_purr": ("cat_purr Default 5 contentment=0.7", ["cat/656500_druulian.wav@0.9:4"]),
    "cat_hiss": ("cat_hiss Default 1.2 anger=0.3 @0.05", ["cat/819958_rickismyname.wav@1.4:0.9"]),
    "chicken_flock": ("chicken_flock Free\\ range 8 activity=0.6", ["chicken/456803_Breviceps.wav@0:5.4"]),
    "rooster": ("rooster Default 2.6 @0.05", ["rooster/200339_jsbarrett.wav@1.3:2.0"]),
    "cow_moo": ("cow_moo Default 2.8 mood=0.6 @0.05", ["cow/163727_felix.blume.wav@0.2:2.3"]),
    "sheep_bleat": ("sheep_bleat Default 2.2 mood=0 @0.05", ["sheep/692900_satoristudios3.wav@0.1:1.8"]),
    "lamb": ("sheep_bleat Default 1.8 size=0 mood=0 @0.05", ["sheep/692899_satoristudios3.wav@2.2:1.45"]),
    "goat_kid": ("goat_bleat Default 1.2 size=0 mood=0 @0.05", ["goat/200333_jsbarrett.wav@1.3:0.85"]),
    "goat": ("goat_bleat Default 1.3 size=1 mood=0 @0.05", ["goat/581240_Kinoton.wav@0.3:0.9"]),
    "pig_grunt": ("pig_grunt Default 3 excitement=0.6 @0.05", ["pig/344972_mrmunk.wav@0:3.05"]),
    "pig_squeal": ("pig_grunt Default 2 excitement=1 @0.05", ["pig/344972_mrmunk.wav@4.45:1.2"]),
    "duck_quack": ("duck_quack Default 1.4 excitement=0.7 @0.05", ["duck/558858_DigPro120.wav@0.15:1.2"]),
    "dig": ("dig Default 2 @0.05", ["dig/384361_Ali_6868.wav@8.2:2.0"]),
    "hoe": ("dig Default 2 tool=1 @0.05,0.75,1.45", ["dig/461921_15HPechaM.wav@10:6"]),
    "watering_can": ("watering_can Default 5", ["watering/532890_Bricklover.wav@3:5"]),
    "chop": ("chop Default 0.6 @0.05", ["chop/753925_xkeril.wav@4.4:0.4", "chop/706978_JesterWhoo.wav@4.4:0.6"]),
    "saw": ("saw Default 4", ["saw/404060_AlexanderChe.wav@12:4", "saw/760611_SoundsLikeYukon.wav@2:4"]),
    "hammer": ("hammer Default 2.2 depth=0:0,2.2:1 @0.05,0.45,0.8,1.1,1.4,1.7,2.0", ["hammer/708024_Soup_UnderScore.wav@4.3:2.2"]),
    "fish_splash": ("fish_splash Default 2.5 @0.05", ["fishing/507093_paulprit.wav@0.3:2.5"]),
    "bobber": ("bobber Default 0.5 @0.02", ["fishing/853279_el_boss.wav@0:0.38"]),
    "sizzle": ("sizzle Default 6 heat=0.8", ["sizzle/188234_wjoojoo.wav@5:6"]),
    "boil": ("boil Default 6 heat=1", ["boil/36266_Piero.wav@3:6"]),
    "kettle": ("kettle Default 6 heat=1", ["kettle/59572_3bagbrew.wav@4:6"]),
    "door_creak": ("door Old\\ creaky 1.6 action=0 power=0.3 @0.0", ["door/104103_RutgerMuller.wav@0.15:1.3"]),
    "door_slam": ("door Default 1.5 action=1 power=1 @0.0", ["door/444409_MootMcnoodles.wav@0:1.0"]),
    "shop_bell": ("shop_bell Default 2.2 @0.05", ["bell/494565_775noise.wav@0.25:2"]),
    "coins_drop": ("coins Default 2 amount=0 @0.05", ["coins/510735_HoseNoseSounds.wav@0:1.5"]),
    "coins_purse": ("coins Default 1.3 purse=1 amount=0.5 @0.05", ["coins/336580_Anthousai.wav@0:1.29"]),
    "harvest_pull": ("harvest Default 1.5 kind=0 @0.05", ["harvest/700532_WxLMusic365.wav@4.0:1.5"]),
    "rustle": ("rustle Corn\\ field 8 speed=0.5", ["rustle/613567_zazz.sound.design.wav@5:8"]),
    "windmill": ("windmill Default 4.5 speed=0.6 load=0.5", ["mill/675532_craigsmith.wav@9.4:4.5"]),
    "water_wheel": ("water_wheel Default 5 speed=0.5", ["mill/195324_ondrosik.wav@4:5"]),
    "cart": ("cart Default 4 speed=0.5 surface=0.4", ["cart/480023_craigsmith.wav@8:4", "cart/538438_bruno.auzet.wav@13:4"]),
}


def main():
    names = sys.argv[1:] or list(CASES)
    os.makedirs(OURS, exist_ok=True)
    for name in names:
        args, refs = CASES[name]
        out = os.path.join(OURS, name + ".wav")
        subprocess.run(RENDER + " " + out + " " + args, shell=True, check=True, stdout=subprocess.DEVNULL)
        print("==", name)
        specs = [out] + [os.path.join(DEC, r) for r in refs]
        print(subprocess.run([sys.executable, "-I", EXCERPTS] + specs, capture_output=True, text=True).stdout)


if __name__ == "__main__":
    main()
