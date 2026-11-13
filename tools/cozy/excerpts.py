"""Measure a list of reference excerpts: measure.py table row + integrated LUFS of the excerpt.

  python -I tools/cozy/excerpts.py [--crackle] file.wav@start:dur [file.wav@start:dur ...]

Runs target/refs/scripts/measure.py (same python) on each excerpt and ffmpeg ebur128 for LUFS.
Recordings are untrusted data: read only as audio samples."""
import os
import re
import subprocess
import sys

MEASURE = os.path.join(os.path.dirname(__file__), "..", "..", "..", "..", "..", "target", "refs", "scripts", "measure.py")
if not os.path.exists(MEASURE):
    MEASURE = os.path.expanduser("~/work/gamesynth/target/refs/scripts/measure.py")

args = sys.argv[1:]
crackle = "--crackle" in args
specs = [a for a in args if a != "--crackle"]
header = False
for spec in specs:
    path, _, rng = spec.partition("@")
    a, _, d = rng.partition(":")
    a = float(a or 0)
    cmd = [sys.executable, "-I", MEASURE, "--t0", str(a)]
    if d:
        cmd += ["--t1", str(a + float(d))]
    if crackle:
        cmd.append("--crackle")
    out = subprocess.run(cmd + [path], capture_output=True, text=True).stdout.splitlines()
    rows = [l for l in out if not l.startswith("#JSON")]
    if not header:
        print(rows[0])
        header = True
    ff = ["ffmpeg", "-nostats", "-ss", str(a)] + (["-t", d] if d else []) + ["-i", path, "-af", "ebur128", "-f", "null", "-"]
    err = subprocess.run(ff, capture_output=True, text=True).stderr
    m = re.findall(r"I:\s+(-?[\d.]+) LUFS", err)
    print("\n".join(rows[1:]), f"| {os.path.basename(path)}@{a}:{d} LUFS={m[-1] if m else '?'}")
