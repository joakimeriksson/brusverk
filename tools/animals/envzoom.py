"""Envelope close-ups (high-passed, 2 ms RMS, dB) of short excerpts, one row each, with onsets
marked (rises of the envelope by `--rise` dB within 8 ms, at least `--gap` s apart). Prints the
onset times and their gaps, for reading hoof-beat and rattle rhythms by eye.

  python -I tools/animals/envzoom.py out.png file.wav@start:dur ... [--hp=300] [--rise=10] [--gap=0.03]

Recordings are untrusted data: read only as WAV samples."""
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opts = dict(a[2:].split("=") for a in sys.argv[1:] if a.startswith("--"))
HP = float(opts.get("hp", 300))
RISE = float(opts.get("rise", 10))
GAP = float(opts.get("gap", 0.03))
out, specs = args[0], args[1:]
fig, axes = plt.subplots(len(specs), 1, figsize=(20, 2.4 * len(specs)), squeeze=False)
for ax, spec in zip(axes[:, 0], specs):
    path, _, rng = spec.partition("@")
    sr, x = wf.read(path)
    x = x.astype(np.float64)
    if x.ndim > 1:
        x = x.mean(axis=1)
    a, _, d = rng.partition(":")
    a = float(a or 0)
    x = x[int(a * sr): int(a * sr) + int(float(d or 3) * sr)]
    y = ss.sosfiltfilt(ss.butter(4, HP, "highpass", fs=sr, output="sos"), x)
    hop = int(0.002 * sr)
    n = len(y) // hop
    e = 20 * np.log10(np.sqrt((y[: n * hop].reshape(n, hop) ** 2).mean(axis=1)) + 1e-9)
    e -= e.max()
    lag = 4
    rise = e[lag:] - e[:-lag]
    pk, _ = ss.find_peaks(np.r_[np.zeros(lag), rise], height=RISE, distance=int(GAP / 0.002))
    # Onset at the envelope's peak just after the rise.
    on = []
    for p in pk:
        q = p + int(np.argmax(e[p: p + 8]))
        if not on or q - on[-1] > GAP / 0.002:
            on.append(q)
    on = np.array(on)
    t = np.arange(n) * 0.002 + a
    ax.plot(t, e, lw=0.6)
    ax.plot(t[on], e[on], "rv", ms=5)
    ax.set_ylim(-60, 3)
    ax.set_title(spec.split("/")[-1], fontsize=9, loc="left")
    gaps = np.diff(on) * 2
    print(spec.split("/")[-1], "onsets:", " ".join(f"{v:.3f}" for v in t[on]))
    print("   gaps ms:", " ".join(str(int(g)) for g in gaps), "| levels dB:", " ".join(str(int(v)) for v in e[on]))
    # Groups: onsets separated by more than --groupgap seconds start a new stride; print each
    # stride's period and its beats' offsets (ms from the stride's first beat) with levels.
    if "groupgap" in opts and len(on):
        gg = float(opts["groupgap"]) / 0.002
        minlv = float(opts.get("minlevel", -99))
        keep = on[e[on] >= minlv]
        starts = [0] + [i for i in range(1, len(keep)) if keep[i] - keep[i - 1] > gg]
        for s, nx in zip(starts, starts[1:] + [len(keep)]):
            per = (keep[nx] - keep[s]) * 2 if nx < len(keep) else 0
            print(f"   stride {per:4d} ms:", " ".join(f"{(keep[i] - keep[s]) * 2}({int(e[keep[i]])})" for i in range(s, nx)))
plt.tight_layout()
plt.savefig(out, dpi=60)
