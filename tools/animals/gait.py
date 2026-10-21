"""Measure hoof-beat rhythms: onsets, the stride period (autocorrelation of the onset envelope
between `lo` and `hi` seconds), and where in the stride each beat falls (onsets folded by the
stride, as phase 0..1 from the stride's first beat), with their relative levels.

  python -I tools/animals/gait.py out.png file.wav@start:dur[@lo:hi] ...  [--hp=400] [--thr=8]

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
HP = float(opts.get("hp", 400))
THR = float(opts.get("thr", 8))
MINGAP = float(opts.get("mingap", 0.035))
out, specs = args[0], args[1:]


def load(spec):
    parts = spec.split("@")
    path = parts[0]
    sr, x = wf.read(path)
    x = x.astype(np.float64)
    if x.ndim > 1:
        x = x.mean(axis=1)
    a, _, d = parts[1].partition(":") if len(parts) > 1 else ("0", "", "")
    x = x[int(float(a) * sr):]
    if d:
        x = x[: int(float(d) * sr)]
    lo, hi = (float(v) for v in parts[2].split(":")) if len(parts) > 2 else (0.3, 1.6)
    return sr, x / (np.abs(x).max() + 1e-9), float(a), lo, hi


fig, axes = plt.subplots(len(specs), 3, figsize=(20, 3 * len(specs)), squeeze=False, gridspec_kw={"width_ratios": [3, 1, 1]})
for (ax, axa, axf), spec in zip(axes, specs):
    sr, x, t0, lo, hi = load(spec)
    sos = ss.butter(4, HP, "highpass", fs=sr, output="sos")
    y = ss.sosfiltfilt(sos, x)
    hop = int(0.002 * sr)
    n = len(y) // hop
    env = np.sqrt((y[: n * hop].reshape(n, hop) ** 2).mean(axis=1) + 1e-12)
    edb = 20 * np.log10(env)
    fs = 1 / 0.002
    # Onset strength: rise of the smoothed log envelope.
    sm = np.convolve(edb, np.ones(3) / 3, mode="same")
    flux = np.maximum(0, np.diff(sm, prepend=sm[0]))
    floor = np.percentile(edb, 30)
    pk, _ = ss.find_peaks(edb, height=floor + THR, distance=int(MINGAP * fs), prominence=THR * 0.6)
    on = pk / fs
    lv = edb[pk]
    # Stride period from the autocorrelation of the envelope (linear, mean removed).
    e = env / env.mean() - 1
    ac = np.correlate(e, e, "full")[len(e) - 1:]
    ac /= ac[0]
    lags = np.arange(len(ac)) / fs
    band = (lags >= lo) & (lags <= hi)
    k = np.argmax(np.where(band, ac, -9))
    period = lags[k]
    # Fold onsets by the stride.
    ph = (on / period) % 1.0
    # Rotate so the largest gap in phase ends at 0 (stride starts after the suspension / longest gap).
    sp = np.sort(ph)
    gaps = np.diff(np.r_[sp, sp[0] + 1])
    start = sp[(np.argmax(gaps) + 1) % len(sp)] if len(sp) else 0
    ph = (ph - start) % 1.0
    ioi = np.diff(on)
    print(f"{spec.split('/')[-1]}: onsets {len(on)}, stride {period:.3f} s ({1 / period:.2f} Hz, ac {ac[k]:.2f}), "
          f"beats/stride {len(on) * period / (on[-1] - on[0] + 1e-9):.2f}, IOI median {np.median(ioi) if len(ioi) else 0:.3f}")
    hist, edges = np.histogram(ph, bins=40, range=(0, 1))
    # Cluster the phases: peaks of the histogram.
    hs = np.convolve(np.r_[hist[-2:], hist, hist[:2]], [1, 2, 3, 2, 1], "same")[2:-2]
    pks, _ = ss.find_peaks(np.r_[0, hs, 0], height=max(2, hs.max() * 0.3), distance=3)
    pks -= 1
    cl = []
    for p in pks:
        c = (edges[p] + edges[p + 1]) / 2
        m = np.abs(((ph - c + 0.5) % 1) - 0.5) < 0.06
        if m.sum():
            cl.append((float(np.median(ph[m])), float(np.median(lv[m])), int(m.sum()), float(np.std(((ph[m] - c + 0.5) % 1) - 0.5) * period * 1000)))
    cl.sort()
    if cl:
        l0 = max(c[1] for c in cl)
        print("   beats (phase, dB re loudest, n, jitter ms):", [(round(c[0], 3), round(c[1] - l0, 1), c[2], round(c[3], 1)) for c in cl])
        print("   beat-to-beat (ms):", [round(((cl[(i + 1) % len(cl)][0] - cl[i][0]) % 1) * period * 1000) for i in range(len(cl))])
    t = np.arange(n) / fs + t0
    ax.plot(t, edb, lw=0.5)
    ax.plot(on + t0, lv, "rx", ms=4)
    ax.set_title(spec.split("/")[-1], fontsize=9, loc="left")
    axa.plot(lags[: int(2.5 * fs)], ac[: int(2.5 * fs)])
    axa.axvline(period, color="r")
    axf.hist(ph, bins=40, range=(0, 1))
    axf.set_title(f"stride {period * 1000:.0f} ms", fontsize=9)
plt.tight_layout()
plt.savefig(out, dpi=60)
