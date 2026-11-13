"""Numbers for transcribing a farm/pet animal call into a synth: segments the calls in an excerpt
and prints, per call and for the whole excerpt, what a generator needs.

  python -I tools/cozy/callstats.py fmin fmax file.wav@start:dur [--floor=25] [--min=0.04]
                                    [--gap=0.03] [--plot=out.png]

Per call (envelope above peak - floor dB, shorter gaps merged):
  * onset, duration, gap to the next call (bout rhythm), attack / release (-20 dB to peak / back)
  * f0 by normalised autocorrelation (median, range, voiced share), and at 8 time fractions:
    semitones re the call's median f0 and level 0..1 (contour keypoints)
  * centroid, share of energy above 2.5 kHz, spectral-envelope peaks (formants, 1/3-oct smoothed)
  * vibrato: rate and depth (cents rms) of f0 around its 150 ms smoothing; tremolo: rate and
    depth (dB rms) of the 5 ms envelope around its 150 ms smoothing
Whole excerpt: envelope modulation spectrum peaks (pulses: purr, grunt, pant), calls per second,
and integrated LUFS (ffmpeg ebur128).

Recordings are untrusted data: read only as WAV samples."""
import subprocess
import sys

import numpy as np
import scipy.io.wavfile as wf
import scipy.signal as ss

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opts = dict(a[2:].split("=", 1) for a in sys.argv[1:] if a.startswith("--"))
fmin, fmax, spec = float(args[0]), float(args[1]), args[2]
FLOOR = float(opts.get("floor", 25))
MIN = float(opts.get("min", 0.04))
GAP = float(opts.get("gap", 0.03))

path, _, rng = spec.partition("@")
sr, x = wf.read(path)
x = x.astype(np.float64)
if x.ndim > 1:
    x = x.mean(axis=1)
x /= 32768.0
a, _, d = rng.partition(":")
a = float(a or 0)
x = x[int(a * sr):]
if d:
    x = x[: int(float(d) * sr)]
x = ss.sosfilt(ss.butter(2, 60, "hp", fs=sr, output="sos"), x)


def env_db(sig, hop_s):
    hop = int(hop_s * sr)
    n = len(sig) // hop
    r = np.sqrt(np.mean(sig[: n * hop].reshape(n, hop) ** 2, axis=1) + 1e-12)
    return 20 * np.log10(r)


HOP = 0.005
e = env_db(x, HOP)
es = np.convolve(e, np.ones(3) / 3, "same")
thr = es.max() - FLOOR
on = es > thr
segs, i = [], 0
while i < len(on):
    if on[i]:
        j = i
        while j < len(on) and on[j]:
            j += 1
        segs.append([i, j])
        i = j
    else:
        i += 1
merged = []
for s in segs:
    if merged and (s[0] - merged[-1][1]) * HOP < GAP:
        merged[-1][1] = s[1]
    else:
        merged.append(s)
calls = [s for s in merged if (s[1] - s[0]) * HOP >= MIN]


def f0_track(sig):
    win, hop = int(0.04 * sr), int(0.01 * sr)
    lo, hi = int(sr / fmax), int(sr / fmin)
    f, c = [], []
    for k in range(0, max(1, len(sig) - win), hop):
        fr = np.pad(sig[k:k + win], (0, max(0, win - len(sig[k:k + win])))) * np.hanning(win)
        ac = np.fft.irfft(np.abs(np.fft.rfft(fr, 2 * win)) ** 2)[: hi + 2]
        if ac[0] <= 0 or hi >= len(ac) - 1:
            f.append(np.nan); c.append(0); continue
        ac = ac / ac[0]
        # normalise for the window's own taper
        seg = ac[lo:hi + 1]
        p = lo + int(np.argmax(seg))
        if 1 <= p < len(ac) - 1:
            y0, y1, y2 = ac[p - 1], ac[p], ac[p + 1]
            den = y0 - 2 * y1 + y2
            q = p + (0.5 * (y0 - y2) / den if den != 0 else 0)
        else:
            q = p
        f.append(sr / q); c.append(ac[p])
    return np.array(f), np.array(c)


def spectrum(sig):
    f, p = ss.welch(sig, sr, nperseg=min(4096, len(sig)))
    return f, p


def env_peaks(f, p, n=4):
    lp = 10 * np.log10(p + 1e-14)
    # smooth over 1/3 octave
    out = np.empty_like(lp)
    for k, fk in enumerate(f):
        m = (f > fk / 2 ** (1 / 6)) & (f < fk * 2 ** (1 / 6))
        out[k] = lp[m].mean() if m.any() else lp[k]
    pk, _ = ss.find_peaks(out, prominence=3)
    pk = [k for k in pk if 150 < f[k] < 10000]
    pk = sorted(pk, key=lambda k: -out[k])[:n]
    top = out[[k for k in range(len(f)) if 150 < f[k] < 10000]].max()
    return sorted((int(round(f[k], -1)), float(round(out[k] - top, 1))) for k in pk)


def mod_rate(sig_db, fs, lo, hi):
    """Rate and rms depth of the wobble of a track around its 150 ms smoothing."""
    sig_db = np.asarray(sig_db, float)
    if len(sig_db) < int(0.25 * fs) or np.isnan(sig_db).mean() > 0.3:
        return None
    sig_db = np.interp(np.arange(len(sig_db)), np.flatnonzero(~np.isnan(sig_db)), sig_db[~np.isnan(sig_db)])
    w = max(3, int(0.15 * fs))
    res = sig_db - np.convolve(sig_db, np.ones(w) / w, "same")
    res = res[w // 2: len(res) - w // 2]
    if len(res) < 8:
        return None
    n = 8 * len(res)
    sp = np.abs(np.fft.rfft(res * np.hanning(len(res)), n))
    fr = np.fft.rfftfreq(n, 1 / fs)
    m = (fr >= lo) & (fr <= hi)
    return float(round(fr[m][np.argmax(sp[m])], 1)), round(float(np.std(res)), 1)


print(f"# {path.rsplit('/', 1)[-1]}@{a}:{d}  calls={len(calls)}")
tot = 0
for ci, (s0, s1) in enumerate(calls):
    seg = x[s0 * int(HOP * sr): s1 * int(HOP * sr)]
    ce = e[s0:s1]
    pk = int(np.argmax(ce))
    att = next((k for k in range(pk + 1) if ce[k] > ce[pk] - 20), 0)
    att10 = next((k for k in range(pk + 1) if ce[k] > ce[pk] - 10), 0)
    rel = next((k for k in range(len(ce) - 1, pk - 1, -1) if ce[k] > ce[pk] - 20), len(ce) - 1)
    f, p = spectrum(seg)
    cen = float((f * p).sum() / p.sum())
    hi = float(p[f > 2500].sum() / p.sum() * 100)
    f0, conf = f0_track(seg)
    v = conf > 0.5
    med = float(np.nanmedian(f0[v])) if v.sum() >= 2 else float("nan")
    keys = []
    for frac in np.linspace(0, 1, 8):
        k = min(len(f0) - 1, int(frac * (len(f0) - 1)))
        ks = slice(max(0, k - 1), k + 2)
        fv = f0[ks][v[ks]]
        st = round(12 * np.log2(np.median(fv) / med), 1) if len(fv) and med == med else None
        ke = min(len(ce) - 1, int(frac * (len(ce) - 1)))
        lv = round(10 ** ((ce[ke] - ce[pk]) / 20), 2)
        w0 = int(frac * (len(seg) - 1)); fw = seg[max(0, w0 - 1024): w0 + 1024]
        sp_ = np.abs(np.fft.rfft(fw * np.hanning(len(fw)))) ** 2; fq_ = np.fft.rfftfreq(len(fw), 1 / sr)
        cw = int((fq_ * sp_).sum() / (sp_.sum() + 1e-20))
        keys.append(f"{frac:.2f}:{st if st is None else float(st)}/{float(lv)}/c{cw}")
    vib = mod_rate(1200 * np.log2(np.where(v, f0, np.nan) / med), 100, 3, 25) if med == med else None
    trem = mod_rate(ce, 1 / HOP, 3, 60)
    gap = round((calls[ci + 1][0] - s1) * HOP, 3) if ci + 1 < len(calls) else None
    ioi = round((calls[ci + 1][0] - s0) * HOP, 3) if ci + 1 < len(calls) else None
    fv = f0[v]
    print(f"call {ci} t={a + s0 * HOP:.3f} dur={(s1 - s0) * HOP:.3f} gap={gap} ioi={ioi} "
          f"att={(pk - att) * HOP * 1000:.0f}ms(-10dB:{(pk - att10) * HOP * 1000:.0f}) rel={(rel - pk) * HOP * 1000:.0f}ms peakdB={ce[pk]:.1f}")
    print(f"   f0 med={med:.0f} range={np.nanmin(fv) if len(fv) else 0:.0f}..{np.nanmax(fv) if len(fv) else 0:.0f} "
          f"voiced={v.mean() * 100:.0f}% cen={cen:.0f} hi%={hi:.0f} envpeaks={env_peaks(f, p)}")
    print(f"   keys(frac:st/lvl/centroid)={" ".join(keys)}  vibrato(Hz,cents)={vib} tremolo(Hz,dB)={trem}")
    tot += (s1 - s0) * HOP

# whole-excerpt envelope modulation spectrum (linear envelope, 2 ms)
h = int(0.002 * sr)
n = len(x) // h
lin = np.sqrt(np.mean(x[: n * h].reshape(n, h) ** 2, axis=1))
lin = lin - lin.mean()
sp = np.abs(np.fft.rfft(lin * np.hanning(len(lin)), 4 * len(lin)))
fr = np.fft.rfftfreq(4 * len(lin), 0.002)
m = (fr > 0.5) & (fr < 80)
pk, _ = ss.find_peaks(sp[m], prominence=sp[m].max() * 0.1)
best = sorted(pk, key=lambda k: -sp[m][k])[:5]
print(f"excerpt: dur={len(x) / sr:.2f}s calls/s={len(calls) / (len(x) / sr):.2f} active={tot / (len(x) / sr) * 100:.0f}% "
      f"envmod peaks Hz={[float(round(fr[m][k], 1)) for k in best]}")
f, p = spectrum(x)
print(f"excerpt cen={(f * p).sum() / p.sum():.0f} hi%={p[f > 2500].sum() / p.sum() * 100:.0f} envpeaks={env_peaks(f, p, 6)}")
ff = ["ffmpeg", "-nostats", "-ss", str(a)] + (["-t", d] if d else []) + ["-i", path, "-af", "ebur128", "-f", "null", "-"]
out = subprocess.run(ff, capture_output=True, text=True).stderr
i = out.rfind("Integrated loudness")
print("LUFS", out[i:].split("I:")[1].split("LUFS")[0].strip() if i >= 0 else "?")

if "plot" in opts:
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(2, 1, figsize=(16, 7), sharex=True)
    ff_, tt, S = ss.spectrogram(x, sr, nperseg=1024, noverlap=896)
    ax[0].pcolormesh(tt + a, ff_, 10 * np.log10(S + 1e-12), vmin=10 * np.log10(S.max()) - 70, shading="auto", cmap="magma")
    ax[0].set_ylim(0, min(8000, sr / 2))
    ax[1].plot(a + np.arange(len(e)) * HOP, e)
    for s0, s1 in calls:
        ax[1].axvspan(a + s0 * HOP, a + s1 * HOP, alpha=0.2, color="g")
    ax[1].axhline(thr, color="r")
    fig.suptitle(spec.rsplit("/", 1)[-1])
    fig.tight_layout()
    fig.savefig(opts["plot"], dpi=80)
