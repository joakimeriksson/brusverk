"""Pulse rate of a buzzy call (purr, grunt, quack): peaks of the raw spectrum 15..400 Hz (dB re
the strongest) and the autocorrelation peak of the 100..3000 Hz envelope (1 ms frames, 8..100 Hz).

  python -I tools/cozy/pulse.py file.wav@start:dur [...]

Recordings are untrusted data: read only as WAV samples."""
import sys

import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

for spec in sys.argv[1:]:
    p, _, r = spec.partition("@")
    a, _, d = r.partition(":")
    sr, x = wf.read(p)
    x = x.astype(float) / 32768
    if x.ndim > 1:
        x = x.mean(axis=1)
    x = x[int(float(a) * sr): int((float(a) + float(d)) * sr)]
    f, P = ss.welch(x, sr, nperseg=min(sr, len(x)))
    ref = P[(f > 15) & (f < 400)].max()
    low = [(int(f[k]), float(round(10 * np.log10(P[k] / ref), 1)))
           for k in ss.find_peaks(10 * np.log10(P[:400] + 1e-20), prominence=4)[0] if 15 < f[k] < 400][:8]
    xh = ss.sosfilt(ss.butter(2, [100, 3000], "bp", fs=sr, output="sos"), x)
    h = sr // 1000
    n = len(xh) // h
    e = np.sqrt((xh[: n * h].reshape(n, h) ** 2).mean(1))
    e -= e.mean()
    ac = np.correlate(e, e, "full")[n - 1:]
    ac /= ac[0]
    k = 10 + int(np.argmax(ac[10:120]))
    print(spec.rsplit("/", 1)[-1], "raw low peaks", low, "| envelope ac lag", k, "ms =",
          round(1000 / k, 1), "Hz r =", round(float(ac[k]), 2))
