"""Waveform close-ups (and the high-passed 0.5 ms envelope) of short excerpts, one row each,
for counting clicks in a rattle or wingbeats by eye.

  python -I tools/animals/wavezoom.py out.png file.wav@start:dur ... [--hp=1000]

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
HP = float(opts.get("hp", 1000))
out, specs = args[0], args[1:]
fig, axes = plt.subplots(len(specs), 1, figsize=(20, 2.2 * len(specs)), squeeze=False)
for ax, spec in zip(axes[:, 0], specs):
    path, _, rng = spec.partition("@")
    sr, x = wf.read(path)
    x = x.astype(np.float64)
    if x.ndim > 1:
        x = x.mean(axis=1)
    a, _, d = rng.partition(":")
    a = float(a or 0)
    x = x[int(a * sr): int(a * sr) + int(float(d or 0.2) * sr)]
    y = ss.sosfiltfilt(ss.butter(4, HP, "highpass", fs=sr, output="sos"), x) if HP > 0 else x
    t = np.arange(len(y)) / sr * 1000
    ax.plot(t, y / (np.abs(y).max() + 1e-9), lw=0.5)
    ax.set_xticks(np.arange(0, t[-1], 10))
    ax.grid(alpha=0.3)
    ax.set_title(spec.split("/")[-1] + " (ms)", fontsize=9, loc="left")
plt.tight_layout()
plt.savefig(out, dpi=60)
