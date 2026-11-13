"""A/B listening videos: each CC0 reference excerpt, then our render of the same sound, through
target/refs/scripts/ab_video.sh (8 s clips normalised to -24 LUFS, labelled spectrogram).

  python -I tools/cozy/ab.py out_dir        (after tools/cozy/compare.py has rendered
                                             target/refs/cozy/ours/*.wav)

Writes out_dir/cozy_ab1_pets.mp4 .. cozy_ab5_mill.mp4."""
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
REFS = os.path.expanduser("~/work/gamesynth/target/refs")
AB = os.path.join(REFS, "scripts", "ab_video.sh")
DEC = os.path.join(REFS, "cozy", "decoded")
OURS = os.path.join(REFS, "cozy", "ours")

GROUPS = {
    "cozy_ab1_pets": ["dog_bark_big", "dog_bark_medium", "dog_bark_small", "dog_whine", "dog_pant", "dog_growl", "cat_meow", "cat_mew", "cat_purr", "cat_hiss"],
    "cozy_ab2_farm": ["chicken_flock", "rooster", "cow_moo", "sheep_bleat", "lamb", "goat_kid", "goat", "pig_grunt", "pig_squeal", "duck_quack"],
    "cozy_ab3_work": ["dig", "hoe", "watering_can", "harvest_pull", "rustle", "chop", "saw", "hammer"],
    "cozy_ab4_home": ["sizzle", "boil", "kettle", "door_creak", "door_slam", "shop_bell", "coins_drop", "coins_purse", "fish_splash", "bobber"],
    "cozy_ab5_mill": ["windmill", "water_wheel", "cart"],
}


def main():
    from compare import CASES

    out_dir = sys.argv[1]
    for group, names in GROUPS.items():
        args = []
        for name in names:
            ref = CASES[name][1][0]
            path, _, span = ref.partition("@")
            start = span.split(":")[0]
            args += [f"real: {name}", os.path.join(DEC, path), start, "--", f"brusverk: {name}", os.path.join(OURS, name + ".wav"), "0", "--"]
        out = os.path.join(out_dir, group + ".mp4")
        subprocess.run(["sh", AB, out] + args[:-1], check=True)
        print(out)


if __name__ == "__main__":
    main()
