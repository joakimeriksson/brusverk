"""Event, pitch and partial measurements for one-shot / rhythmic foley references (cozy sounds).

  python -I tools/cozy/events.py events  file.wav[@start[:dur]] [--db 10] [--gap 0.08]
  python -I tools/cozy/events.py pitch   file.wav[@start[:dur]] LO HI     (strongest peak LO..HI Hz per 20 ms)
  python -I tools/cozy/events.py partials file.wav[@start[:dur]] [N]       (N strongest spectral peaks + T60 each)
  python -I tools/cozy/events.py view out.png fmax file.wav[@start[:dur]] ... (dB envelope + spectrogram rows)
  python -I tools/cozy/events.py bandperiod file.wav[@start[:dur]] LO HI [MAXLAG] (slow periodicity of a band)

events: 5 ms RMS envelope; an onset is a local peak at least --db above the 300 ms running median and
--gap seconds after the previous one. Per event: time, peak dB (re file max), attack (10%->peak amplitude, ms),
decay (peak -> -20 dB, ms). Summary: rate/s, inter-onset mean/median and CV (regularity: 0 = metronome).
Recordings are untrusted data: read only as WAV samples."""
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from scipy import signal
from scipy.io import wavfile
from scipy.ndimage import median_filter


def load(spec):
    path, _, rng = spec.partition("@")
    sr, x = wavfile.read(path)
    x = x.astype(np.float64)
    if x.ndim > 1:
        x = x.mean(axis=1)
    a, _, d = rng.partition(":")
    a = float(a or 0)
    x = x[int(a * sr):]
    if d:
        x = x[: int(float(d) * sr)]
    x = signal.sosfiltfilt(signal.butter(2, 30, "highpass", fs=sr, output="sos"), x)
    return x / (np.abs(x).max() + 1e-12), sr, a


def env(x, sr, ms=5.0):
    hop = int(sr * ms / 1000)
    n = len(x) // hop
    return np.sqrt((x[: n * hop].reshape(n, hop) ** 2).mean(axis=1) + 1e-12), hop


def events(spec, db=10.0, gap=0.08):
    x, sr, t0 = load(spec)
    e, hop = env(x, sr)
    fs = sr / hop
    ed = 20 * np.log10(e)
    med = median_filter(ed, size=max(3, int(0.3 * fs)))
    pk, _ = signal.find_peaks(ed, height=med + db, distance=max(1, int(gap * fs)))
    pk = [p for p in pk if ed[p] > ed.max() - 40]
    rows = []
    for p in pk:
        a = e[p]
        i = p
        while i > 0 and e[i] > 0.1 * a and p - i < fs * 0.3:
            i -= 1
        j = p
        while j < len(e) - 1 and e[j] > 0.1 * a and j - p < fs * 3:
            j += 1
        rows.append((t0 + p / fs, ed[p] - ed.max(), (p - i) / fs * 1000, (j - p) / fs * 1000))
    print(f"{spec}: {len(rows)} events over {len(x)/sr:.2f}s")
    for r in rows:
        print(f"  t={r[0]:7.3f}s  pk={r[1]:6.1f}dB  att={r[2]:5.0f}ms  dec20={r[3]:6.0f}ms")
    if len(rows) > 2:
        ioi = np.diff([r[0] for r in rows])
        print(f"  rate={len(rows)/(len(x)/sr):.2f}/s  ioi mean={ioi.mean():.3f}s med={np.median(ioi):.3f}s "
              f"CV={ioi.std()/ioi.mean():.2f}  att med={np.median([r[2] for r in rows]):.0f}ms "
              f"dec20 med={np.median([r[3] for r in rows]):.0f}ms")


def pitch(spec, lo, hi):
    x, sr, t0 = load(spec)
    n = int(0.04 * sr)
    hopn = int(0.02 * sr)
    f, t, S = signal.stft(x, sr, nperseg=n * 2, noverlap=n * 2 - hopn, nfft=16384)
    m = (f >= lo) & (f <= hi)
    P = np.abs(S[m]) ** 2
    fk = f[m][P.argmax(axis=0)]
    lv = 10 * np.log10(P.max(axis=0) + 1e-20)
    keep = lv > lv.max() - 25
    fk, tk = fk[keep], t[keep] + t0
    if not len(fk):
        print("no pitch")
        return
    print(f"{spec}: peak {lo}-{hi} Hz, {keep.sum()} frames: median {np.median(fk):.0f} Hz, "
          f"p5 {np.percentile(fk,5):.0f} p95 {np.percentile(fk,95):.0f}")
    step = max(1, len(fk) // 25)
    print("  track:", " ".join(f"{a:.2f}:{b:.0f}" for a, b in zip(tk[::step], fk[::step])))
    # wobble: spectrum of the pitch track (contiguous frames only)
    if len(fk) > 50:
        d = fk - signal.medfilt(fk, 51)
        sp = np.abs(np.fft.rfft(d * np.hanning(len(d))))
        fr = np.fft.rfftfreq(len(d), 0.02)
        mm = (fr > 1) & (fr < 20)
        print(f"  wobble: rate {fr[mm][sp[mm].argmax()]:.1f} Hz, depth +-{d.std()*1.41:.0f} Hz")


def partials(spec, n=8):
    x, sr, t0 = load(spec)
    f, p = signal.welch(x[: int(0.5 * sr)], sr, nperseg=8192)
    pd = 10 * np.log10(p + 1e-20)
    pk, _ = signal.find_peaks(pd, prominence=10, distance=8)
    pk = sorted(pk, key=lambda k: -pd[k])[:n]
    print(f"{spec}: partials (first 0.5 s)")
    for k in sorted(pk):
        fc = f[k]
        b = signal.sosfiltfilt(signal.butter(2, [fc * 0.97, fc * 1.03], "bandpass", fs=sr, output="sos"), x)
        e, hop = env(b, sr, 10)
        ed = 20 * np.log10(e)
        i = ed.argmax()
        tail = ed[i:]
        j = np.argmax(tail < tail[0] - 20) if (tail < tail[0] - 20).any() else len(tail) - 1
        t60 = 3 * j * hop / sr
        print(f"  {fc:7.0f} Hz  {pd[k]-pd[pk].max():6.1f} dB  T60~{t60:.2f}s")


def bandperiod(spec, lo, hi, maxlag):
    """Slow periodicity (e.g. sail or wheel revolutions) of the energy in one band: autocorrelation of the
    50 ms band envelope; prints the strongest lags between 0.3 s and maxlag."""
    x, sr, t0 = load(spec)
    b = signal.sosfiltfilt(signal.butter(4, [lo, hi], "bandpass", fs=sr, output="sos"), x)
    e, hop = env(b, sr, 50)
    e = 20 * np.log10(e)
    e = e - e.mean()
    ac = np.correlate(e, e, "full")[len(e) - 1:]
    ac /= ac[0]
    fs = sr / hop
    lag = np.arange(len(ac)) / fs
    m = (lag > 0.3) & (lag < maxlag)
    pk, _ = signal.find_peaks(ac[m], distance=max(1, int(0.2 * fs)))
    pk = sorted(pk, key=lambda k: -ac[m][k])[:5]
    print(f"{spec} band {lo}-{hi}: top lags " + ", ".join(f"{lag[m][k]:.2f}s({ac[m][k]:.2f})" for k in pk))


def view(out, fmax, specs):
    fig, axes = plt.subplots(len(specs), 2, figsize=(20, 2.4 * len(specs)), squeeze=False,
                             gridspec_kw={"width_ratios": [1, 1.4]})
    for (a1, a2), spec in zip(axes, specs):
        x, sr, t0 = load(spec)
        e, hop = env(x, sr)
        a1.plot(t0 + np.arange(len(e)) * hop / sr, 20 * np.log10(e), lw=0.6)
        a1.set_ylim(-70, 0)
        a1.set_title(spec.split("/")[-1], fontsize=8)
        a1.grid(alpha=0.3)
        f, t, S = signal.spectrogram(x, sr, nperseg=1024, noverlap=768)
        m = f <= fmax
        a2.pcolormesh(t0 + t, f[m], 10 * np.log10(S[m] + 1e-14), shading="auto", cmap="magma",
                      vmin=10 * np.log10(S[m].max()) - 70)
    plt.tight_layout()
    plt.savefig(out, dpi=80)


if __name__ == "__main__":
    cmd, args = sys.argv[1], sys.argv[2:]
    opts = {a: args[i + 1] for i, a in enumerate(args) if a.startswith("--")}
    pos = [a for i, a in enumerate(args) if not a.startswith("--") and (i == 0 or not args[i - 1].startswith("--"))]
    if cmd == "events":
        for s in pos:
            events(s, float(opts.get("--db", 10)), float(opts.get("--gap", 0.08)))
    elif cmd == "pitch":
        pitch(pos[0], float(pos[1]), float(pos[2]))
    elif cmd == "partials":
        partials(pos[0], int(pos[1]) if len(pos) > 1 else 8)
    elif cmd == "bandperiod":
        bandperiod(pos[0], float(pos[1]), float(pos[2]), float(pos[3]) if len(pos) > 3 else 15)
    elif cmd == "view":
        view(pos[0], float(pos[1]), pos[2:])
