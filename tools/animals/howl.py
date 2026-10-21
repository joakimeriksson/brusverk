"""Transcribe tonal mammal calls (wolf howls, whinnies, trumpets, whale song): the fundamental
tracked by harmonic summation, the call segmented by voicing, and per call the measures that
end up in `crates/brusverk-core/src/generators/animals.rs`:

  * the contour as a few keypoints (time fraction, semitones re the start), by RDP in semitones,
  * start / peak / end pitch and when the peak comes,
  * the wobble: residual of the pitch from its 250 ms smoothing (cents rms, rate),
  * harmonics 2..8 relative to the fundamental (dB), and attack / release times.

  python -I tools/animals/howl.py out.png fmin fmax file.wav@start:dur [...] [--eps 0.35]

Recordings are untrusted data: read only as WAV samples."""
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

sys.path.insert(0, __file__.rsplit("/", 1)[0] + "/../birds")
import birdlib  # noqa: E402

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opts = dict(a[2:].split("=") for a in sys.argv[1:] if a.startswith("--"))
EPS = float(opts.get("eps", 0.35))
VOICING_DB = float(opts.get("voicing", 18))
out, fmin, fmax, specs = args[0], float(args[1]), float(args[2]), args[3:]

HOP = float(opts.get("hop", 0.01))


def load(spec):
    path, _, rng = spec.partition("@")
    sr, x = wf.read(path)
    x = x.astype(np.float32)
    if x.ndim > 1:
        x = x.mean(axis=1)
    x /= 32768.0
    a, _, d = rng.partition(":")
    a = float(a or 0)
    x = x[int(a * sr):]
    if d:
        x = x[: int(float(d) * sr)]
    return sr, birdlib.highpass(x, sr, 80), a


def f0_track(x, sr):
    win = int(opts.get("win", 4096))
    hop = int(HOP * sr)
    mag, freqs, times = birdlib.stft(x, sr, win=win, hop=hop, nfft=16384)
    cands = fmin * 2 ** (np.arange(0, np.log2(fmax / fmin) * 12 * 10) / 120)
    df = freqs[1] - freqs[0]
    lm = np.log(mag + 1e-7)
    score = np.zeros((len(times), len(cands)))
    for h, w in zip(range(1, 6), [1.0, 0.8, 0.6, 0.45, 0.35]):
        k = np.round(cands * h / df).astype(int)
        ok = k < mag.shape[1] - 1
        score[:, ok] += w * lm[:, k[ok]]
    # Penalise the subharmonic (a candidate at f/2 with nothing at its odd harmonics).
    best = score.argmax(axis=1)
    f = cands[best]
    # Refine on the strongest of the first three harmonics near h*f.
    fr = np.empty_like(f)
    amp = np.empty_like(f)
    for i, f0 in enumerate(f):
        k0 = int(round(f0 / df))
        lo, hi = max(1, int(k0 * 0.97)), int(k0 * 1.03) + 2
        k = lo + int(mag[i, lo:hi].argmax())
        a, b, c = np.log(mag[i, k - 1:k + 2] + 1e-12)
        den = a - 2 * b + c
        off = 0.5 * (a - c) / den if abs(den) > 1e-9 else 0.0
        fr[i] = (k + np.clip(off, -0.5, 0.5)) * df
        amp[i] = mag[i, k]
    return times, fr, amp, mag, freqs


def harmonics(mag, freqs, f, rows, nh=8):
    df = freqs[1] - freqs[0]
    out = []
    for h in range(2, nh + 1):
        vals = []
        for r in rows:
            k = int(round(f[r] * h / df))
            k0 = int(round(f[r] / df))
            if k + 6 >= mag.shape[1]:
                continue
            vals.append(mag[r, k - 5:k + 6].max() / max(mag[r, k0 - 5:k0 + 6].max(), 1e-9))
        out.append(20 * np.log10(np.median(vals)) if vals else -99)
    return out


rows_out = []
fig, axes = plt.subplots(len(specs), 2, figsize=(18, 3.2 * len(specs)), squeeze=False, gridspec_kw={"width_ratios": [3, 1]})
for (ax, ax2), spec in zip(axes, specs):
    sr, x, t0 = load(spec)
    times, f, amp, mag, freqs = f0_track(x, sr)
    lv = birdlib.db(amp)
    floor = np.percentile(lv, 10)
    voiced = lv > floor + VOICING_DB
    segs = birdlib.segment(times, np.where(voiced, 1.0, 0.0), 0.5, min_dur=float(opts.get("min", 0.25)), merge_gap=0.03)
    birdlib.specgram_ax(ax, x, sr, fmax=min(fmax * 4, 6000), win=2048, hop=480, nfft=4096, t0=t0, title=spec.split("/")[-1])
    for a, b in segs:
        idx = np.arange(a, b)
        tt = times[idx]
        st = 12 * np.log2(f[idx] / f[idx][0])
        # Median filter the track against octave slips before keypointing.
        stm = ss.medfilt(st, 7)
        smooth = np.convolve(stm, np.ones(25) / 25, mode="same")
        resid = (stm - smooth)[12:-12] * 100 if len(stm) > 30 else np.zeros(1)
        wob = float(np.sqrt(np.mean(resid ** 2)))
        sp = np.abs(np.fft.rfft(resid * np.hanning(len(resid)))) if len(resid) > 16 else np.zeros(2)
        rf = np.fft.rfftfreq(len(resid), HOP) if len(resid) > 16 else np.zeros(2)
        band = (rf > 1) & (rf < 15)
        wob_rate = float(rf[band][sp[band].argmax()]) if band.any() else 0.0
        dur = tt[-1] - tt[0]
        keep = birdlib.rdp(np.c_[(tt - tt[0]) / max(dur, 1e-3) * 4.0, stm], EPS)
        keys = [(round(float((tt[k] - tt[0]) / dur), 3), round(float(stm[k]), 2)) for k in keep]
        hz = f[idx]
        hm = harmonics(mag, freqs, f, idx[:: max(1, len(idx) // 60)])
        env = lv[idx]
        pk = env.max()
        att = float(tt[np.argmax(env > pk - 6)] - tt[0])
        rel = float(tt[-1] - tt[len(env) - 1 - np.argmax(env[::-1] > pk - 6)])
        row = dict(file=spec.split("/")[-1], t=round(float(t0 + tt[0]), 2), dur=round(float(dur), 2), f_start=round(float(np.median(hz[:5])), 1),
                   f_peak=round(float(np.percentile(hz, 95)), 1), f_end=round(float(np.median(hz[-5:])), 1), f_min=round(float(np.percentile(hz, 5)), 1),
                   peak_at=round(float((tt[np.argmax(smooth)] - tt[0]) / dur), 2), wobble_cents=round(wob, 1), wobble_hz=round(wob_rate, 1),
                   harm_db=[round(h, 1) for h in hm], attack=round(att, 2), release=round(rel, 2), keys=keys)
        rows_out.append(row)
        print(row)
        ax.plot(t0 + tt, hz / 1000, color="cyan", lw=0.8)
        ax2.plot(tt - tt[0], stm, lw=0.8)
        ax2.plot([tt[k] - tt[0] for k in keep], [stm[k] for k in keep], "o-", ms=3, lw=0.6)
    ax2.set_ylabel("semitones re start")
plt.tight_layout()
plt.savefig(out, dpi=60)
