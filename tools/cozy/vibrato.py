"""Vibrato and tremolo of a sustained voiced call (bleats, moos, meows), measured on one strong
harmonic so that it works where whole-spectrum pitch trackers jump octaves.

  python -I tools/cozy/vibrato.py file.wav@start:dur f0_guess harmonic [--plot=out.png]

The harmonic k*f0_guess is band-passed (+-0.45 f0), its instantaneous frequency (Hilbert) is
divided by k to give f0, and the slow contour (200 ms smoothing) is removed. Prints:
  * f0 median and the contour at 6 time fractions (Hz)
  * vibrato: rate (spectral peak 3..20 Hz of the residual) and depth (+- cents, from rms * sqrt 2)
  * tremolo: the same for the 2..4 kHz-wide band envelope of the whole call (+- dB) and for the
    harmonic's own amplitude

Recordings are untrusted data: read only as WAV samples."""
import sys

import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opts = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--"))
spec, f0g, k = args[0], float(args[1]), int(args[2])
path, _, rng = spec.partition("@")
sr, x = wf.read(path)
x = x.astype(np.float64) / 32768.0
if x.ndim > 1:
    x = x.mean(axis=1)
a, _, d = rng.partition(":")
x = x[int(float(a) * sr): int((float(a) + float(d)) * sr)]

fc = k * f0g
bw = 0.45 * f0g
y = ss.sosfiltfilt(ss.butter(4, [fc - bw, fc + bw], "bp", fs=sr, output="sos"), x)
z = ss.hilbert(y)
inst = np.diff(np.unwrap(np.angle(z))) * sr / (2 * np.pi) / k
amp = np.abs(z)[1:]
dec = sr // 200  # 200 Hz frame rate
n = len(inst) // dec


def frames(v):
    return v[: n * dec].reshape(n, dec)


ampf = np.sqrt((frames(amp) ** 2).mean(1))
# amplitude-weighted frequency per frame, robust to phase slips
f0 = (frames(inst) * frames(amp) ** 2).sum(1) / ((frames(amp) ** 2).sum(1) + 1e-20)
good = 20 * np.log10(ampf + 1e-12) > 20 * np.log10(ampf.max()) - 20
fs = 200.0


def wobble(track, lo=3, hi=20):
    t = track.copy()
    w = int(0.2 * fs)
    sm = np.convolve(t, np.ones(w) / w, "same")
    r = (t - sm)[w // 2: len(t) - w // 2]
    if len(r) < 20:
        return None
    m = 8 * len(r)
    sp = np.abs(np.fft.rfft(r * np.hanning(len(r)), m))
    fr = np.fft.rfftfreq(m, 1 / fs)
    sel = (fr >= lo) & (fr <= hi)
    return round(float(fr[sel][np.argmax(sp[sel])]), 1), round(float(np.std(r) * np.sqrt(2)), 1)


idx = np.flatnonzero(good)
s0, s1 = idx[0], idx[-1] + 1
f0c, ac = f0[s0:s1], ampf[s0:s1]
f0c = np.where(np.abs(f0c - np.median(f0c)) > 0.4 * np.median(f0c), np.median(f0c), f0c)
cents = 1200 * np.log2(f0c / np.median(f0c))
pts = [f"{q:.1f}:{np.median(f0c[max(0, int(q * (len(f0c) - 1)) - 3): int(q * (len(f0c) - 1)) + 4]):.0f}" for q in np.linspace(0, 1, 6)]
print(f"{spec.rsplit('/', 1)[-1]} h{k}: voiced {s0 / fs:.2f}..{s1 / fs:.2f}s f0 med {np.median(f0c):.0f} Hz contour {' '.join(pts)}")
print(f"   vibrato (Hz, +-cents) {wobble(cents)}   harmonic tremolo (Hz, +-dB) {wobble(20 * np.log10(ac + 1e-9))}")
wb = ss.sosfiltfilt(ss.butter(2, [150, 6000], "bp", fs=sr, output="sos"), x)
eb = np.sqrt((wb[: n * dec].reshape(n, dec) ** 2).mean(1))[s0:s1]
print(f"   broadband tremolo (Hz, +-dB) {wobble(20 * np.log10(eb + 1e-9), 3, 30)}")
# harmonic levels h2..h8 re h1 from the average spectrum of the voiced part (max within +-8 %)
seg = x[int(s0 / fs * sr): int(s1 / fs * sr)]
fq, p = ss.welch(seg, sr, nperseg=min(8192, len(seg)))
fm = float(np.median(f0c))
lv = [10 * np.log10(p[(fq > h * fm * 0.92) & (fq < h * fm * 1.08)].max() + 1e-20) for h in range(1, 13)]
print(f"   harmonics h2..h12 dB re h1 {[round(v - lv[0], 1) for v in lv[1:]]}")

if "plot" in opts:
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(2, 1, figsize=(12, 5), sharex=True)
    t = (np.arange(s0, s1)) / fs + float(a)
    ax[0].plot(t, f0c); ax[0].set_ylabel("f0 Hz")
    ax[1].plot(t, 20 * np.log10(eb + 1e-9)); ax[1].set_ylabel("dB 150-6k")
    fig.suptitle(spec.rsplit("/", 1)[-1])
    fig.tight_layout(); fig.savefig(opts["plot"], dpi=80)
