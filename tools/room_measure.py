"""Reverberation time of impulse responses, per octave band, the ISO 3382 way (Schroeder backward
integration, a line fitted from -5 to -25 dB and extrapolated to 60 dB: T20), plus EDT (0 to
-10 dB) and C50 (early-to-late energy ratio, speech clarity).

Used to compare Brusverk's room presets with measured impulse responses (target/refs/rooms).

  python tools/room_measure.py file.wav [file.wav ...] [--json]

Mono or stereo WAV (the energy of the channels is summed). The noise floor is found from the last 10 % of the
file and the decay curve is cut where it meets the floor (a simple Lundeby), so balloon pops and
claps with background noise still give a usable T20. Needs numpy and scipy
(e.g. target/refs/.venv).
"""
import json
import sys

import numpy as np
from scipy.io import wavfile
from scipy.signal import butter, sosfiltfilt

BANDS = [125, 250, 500, 1000, 2000, 4000]


def load(path):
    sr, x = wavfile.read(path)
    scale = 32768.0 if x.dtype == np.int16 else 2147483648.0 if x.dtype == np.int32 else 1.0
    x = x.astype(np.float64) / scale
    if x.ndim == 1:
        x = x[:, None]
    # Zeros in front, so the band filters (run forwards and backwards) have room to ring.
    return sr, np.concatenate([np.zeros((sr // 10, x.shape[1])), x])


def decay_times(sr, x):
    """(T20, EDT) in seconds of a band-limited impulse response, or (nan, nan)."""
    e = (x ** 2).sum(axis=1)  # energy of all channels: stereo tails decorrelate, a sum would not
    peak = int(np.argmax(e))
    e = e[peak:]
    if len(e) < sr * 0.02:
        return float("nan"), float("nan")
    # Noise floor from the last 10 %; integrate only down to where the smoothed decay meets it.
    tail = e[int(len(e) * 0.9):]
    floor = tail.mean() if len(tail) else 0.0
    win = max(1, int(sr * 0.01))
    smooth = np.convolve(e, np.ones(win) / win, mode="same")
    above = np.nonzero(smooth > floor * 3.0)[0]
    end = int(above[-1]) if len(above) else len(e)
    end = max(end, int(sr * 0.03))
    e = e[:end] - floor
    e = np.maximum(e, 0)
    sch = np.cumsum(e[::-1])[::-1]
    if sch[0] <= 0:
        return float("nan"), float("nan")
    db = 10 * np.log10(np.maximum(sch / sch[0], 1e-30))
    t = np.arange(len(db)) / sr

    def fit(hi, lo):
        idx = np.nonzero((db <= hi) & (db >= lo))[0]
        if len(idx) < 8:
            return float("nan")
        slope = np.polyfit(t[idx], db[idx], 1)[0]
        return -60.0 / slope if slope < 0 else float("nan")

    t20 = fit(-5, -25)
    if not np.isfinite(t20):
        t20 = fit(-5, -15)  # a short or noisy decay: T10
    return t20, fit(0, -10)


def c50(sr, x):
    e = (x ** 2).sum(axis=1)
    peak = int(np.argmax(e))
    n = int(0.05 * sr)
    early, late = e[peak:peak + n].sum(), e[peak + n:].sum()
    return 10 * np.log10(early / late) if late > 0 else float("inf")


def measure(path):
    sr, x = load(path)
    out = {"file": path, "bands": {}}
    for f in BANDS:
        lo, hi = f / np.sqrt(2), min(f * np.sqrt(2), sr * 0.45)
        sos = butter(4, [lo, hi], btype="band", fs=sr, output="sos")
        t20, edt = decay_times(sr, sosfiltfilt(sos, x, axis=0))
        out["bands"][f] = {"t20": t20, "edt": edt}
    t20, edt = decay_times(sr, x)
    out["broadband"] = {"t20": t20, "edt": edt, "c50": c50(sr, x)}
    mids = [out["bands"][f]["t20"] for f in (500, 1000)]
    out["t20_mid"] = float(np.nanmean(mids)) if any(np.isfinite(mids)) else float("nan")
    return out


def main():
    paths = [a for a in sys.argv[1:] if not a.startswith("--")]
    res = [measure(p) for p in paths]
    if "--json" in sys.argv:
        print(json.dumps(res, indent=1))
        return
    print(f"{'file':44} " + " ".join(f"{f:>6}" for f in BANDS) + "   mid   EDT   C50")
    for r in res:
        name = r["file"].split("/")[-1][:44]
        cells = " ".join(f"{r['bands'][f]['t20']:6.2f}" for f in BANDS)
        b = r["broadband"]
        print(f"{name:44} {cells} {r['t20_mid']:5.2f} {b['edt']:5.2f} {b['c50']:5.1f}")


if __name__ == "__main__":
    main()
