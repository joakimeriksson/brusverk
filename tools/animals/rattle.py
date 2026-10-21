"""Pulse rate of fast click trains (a rattlesnake's rattle, a dragonfly's wings, wing flutter):
the 0.5 ms envelope of the band above `--hp` Hz, its autocorrelation between 8 and 60 ms per
window, and the spectral centroid and band shares. Prints one row per window.

  python -I tools/animals/rattle.py file.wav@start:dur ... [--win=0.5] [--hp=1000]

Recordings are untrusted data: read only as WAV samples."""
import sys

import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opts = dict(a[2:].split("=") for a in sys.argv[1:] if a.startswith("--"))
WIN = float(opts.get("win", 0.5))
HP = float(opts.get("hp", 1000))
LO, HI = float(opts.get("lo", 0.008)), float(opts.get("hi", 0.06))
for spec in args:
    path, _, rng = spec.partition("@")
    sr, x = wf.read(path)
    x = x.astype(np.float64)
    if x.ndim > 1:
        x = x.mean(axis=1)
    a, _, d = rng.partition(":")
    x = x[int(float(a or 0) * sr):]
    if d:
        x = x[: int(float(d) * sr)]
    y = ss.sosfiltfilt(ss.butter(4, HP, "highpass", fs=sr, output="sos"), x)
    hop = int(0.0005 * sr)
    rates = []
    for w0 in np.arange(0, len(y) / sr - WIN + 1e-9, WIN):
        seg = y[int(w0 * sr): int((w0 + WIN) * sr)]
        n = len(seg) // hop
        env = np.sqrt((seg[: n * hop].reshape(n, hop) ** 2).mean(axis=1))
        if env.mean() < 1e-6 * (np.abs(y).max() + 1e-9):
            continue
        e = env / env.mean() - 1
        ac = np.correlate(e, e, "full")[n - 1:] / (e @ e + 1e-12)
        lags = np.arange(n) * 0.0005
        m = (lags >= LO) & (lags <= HI)
        # The strongest local maximum of the autocorrelation in range (not the range's edge).
        pk, _ = ss.find_peaks(np.where(m, ac, -9))
        k = pk[np.argmax(ac[pk])] if len(pk) else int(np.argmax(np.where(m, ac, -9)))
        X = np.abs(np.fft.rfft(x[int(w0 * sr): int((w0 + WIN) * sr)])) ** 2
        f = np.fft.rfftfreq(int(WIN * sr), 1 / sr)[: len(X)]
        cen = (f * X).sum() / X.sum()
        hi = X[f > 2500].sum() / X.sum()
        lo = X[f < 500].sum() / X.sum()
        rates.append(1 / lags[k])
        print(f"{spec.split('/')[-1][:28]:<28} t={float(a or 0) + w0:5.2f}  rate {1 / lags[k]:6.1f} Hz (ac {ac[k]:.2f})  centroid {cen:6.0f} Hz  >2.5k {hi:.2f}  <500 {lo:.2f}")
    if rates:
        print(f"   median rate {np.median(rates):.1f} Hz")
