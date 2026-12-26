"""Transcribe animal calls from CC0 recordings into the tables `animal_call` sings from.

  python tools/animals/transcribe_calls.py WAV_DIR crates/brusverk-core/src/generators/animal_calls

For every take in TAKES it measures, every 6 ms, the level in 30 log-spaced bands (the background
of the recording subtracted), the pitch and how voiced the sound is. The generator plays a pulse
train and noise through the same 30 filters, so the levels are solved for (non-negative least
squares over the filters' overlap) rather than copied. No audio is stored.
Writes calls.bin (33 bytes a frame) and takes.rs. Needs numpy and scipy.
"""
import os
import sys

import numpy as np
from scipy import optimize, signal
from scipy.io import wavfile

SR, HOP, N = 48000, 288, 30
FC = 45.0 * (16000.0 / 45.0) ** (np.arange(N) / (N - 1))
K = 0.32
# name, file, start, end, lowest and highest pitch, freesound source
TAKES = [
    ("HOWLER_BARK_A", "howler_232748_franciscoguerrero", 13.0, 14.35, 70, 135),
    ("HOWLER_BARK_B", "howler_232748_franciscoguerrero", 14.35, 16.9, 70, 135),
    ("HOWLER_ROAR_A", "howler_414248_FlyingMarmot", 16.35, 18.95, 70, 135),
    ("HOWLER_ROAR_B", "howler_559490_nicotep", 14.3, 16.7, 70, 135),
    ("MACAW_A", "macaw_504988_felix.blume", 8.52, 8.98, 250, 1100),
    ("MACAW_B", "macaw_504988_felix.blume", 11.98, 12.48, 250, 1100),
    ("MACAW_C", "macaw_504988_felix.blume", 5.8, 6.2, 250, 1100),
    ("BAT_A", "bat_404152_Selector", 0.0, 1.2, 1500, 9000),
    ("BAT_B", "bat_404152_Selector", 1.6, 3.3, 1500, 9000),
    ("BAT_C", "bat_404152_Selector", 3.6, 4.55, 1500, 9000),
    ("BAT_D", "bat_404152_Selector", 8.4, 9.1, 1500, 9000),
    ("CAT_ROAR", "571287", 0.12, 2.4, 60, 400),
    ("CAT_GROWL", "675428", 6.6, 10.4, 40, 300),
    ("CAT_SNARL", "675428", 19.0, 20.4, 60, 400),
    ("CAT_GRUNT_A", "jaguar_69572_Bidone", 25.7, 26.7, 60, 300),
    ("CAT_GRUNT_B", "jaguar_69572_Bidone", 27.1, 28.0, 60, 300),
    ("BOAR_GRUNT", "352698", 0.0, 0.72, 50, 400),
    ("BOAR_BARK", "352698", 4.75, 5.35, 50, 400),
    ("BOAR_GROWL", "620080", 1.55, 4.45, 40, 300),
    ("BOAR_SQUEAL", "344972", 4.46, 5.62, 250, 1000),
    ("SNAKE_HISS", "553374", 0.15, 2.95, 40, 300),
    ("SNAKE_SPIT", "678971", 0.08, 1.6, 40, 300),
    ("GATOR_BELLOW_A", "crocodile_527844_D.jones", 4.2, 6.85, 28, 60),
    ("GATOR_BELLOW_B", "crocodile_437933_craigsmith", 8.2, 11.3, 28, 60),
]


def response(fc, f):
    """The generator's band: two trapezoidal state-variable band-passes, peak 1."""
    g = np.tan(np.pi * fc / SR)
    s = 1j * np.tan(np.pi * f / SR) / g
    return np.abs(K * s / (s * s + K * s + 1)) ** 2


def pitch(x, lo, hi, n):
    """Normalised autocorrelation pitch track with a smoothness cost (Viterbi)."""
    lags = np.unique(np.round(SR / np.geomspace(hi, lo, 160)).astype(int))
    win = int(min(max(2.5 * SR / lo, 0.012 * SR), 0.07 * SR))
    pad = np.pad(x, (win, win + lags[-1] + HOP))
    score = np.zeros((n, len(lags)))
    for i in range(n):
        a = pad[i * HOP + win // 2 : i * HOP + win // 2 + win]
        b = pad[i * HOP + win // 2 : i * HOP + win // 2 + win + lags[-1]]
        a = a - a.mean()
        c = signal.correlate(b, a, "valid", "fft")
        e = np.concatenate([[0], np.cumsum(b * b)])
        e = e[win:] - e[:-win]
        score[i] = (c / np.sqrt(e[0] * e + 1e-12))[lags]
    score -= 0.03 * np.log2(lags / lags[0])
    jump = 1.5 * np.abs(np.log2(lags[:, None] / lags[None, :]))
    cost, back = score[0].copy(), np.zeros((n, len(lags)), int)
    for i in range(1, n):
        m = cost[None, :] - jump
        back[i] = m.argmax(1)
        cost = m.max(1) + score[i]
    k = int(cost.argmax())
    hz, v = np.zeros(n), np.zeros(n)
    for i in range(n - 1, -1, -1):
        hz[i], v[i] = SR / lags[k], score[i, k]
        k = back[i, k]
    return hz, np.clip((v - 0.2) / 0.5, 0, 1)


def main(src, out):
    f = np.linspace(1, SR / 2, 12000)
    h = np.array([response(c, f) for c in FC]) ** 2  # two in cascade, power
    overlap = h @ h.T / len(f)
    blob, rows = bytearray(), []
    for name, file, a, b, lo, hi in TAKES:
        sr, x = wavfile.read(os.path.join(src, file + ".wav"))
        assert sr == SR
        x = x / 32768.0
        x = signal.sosfilt(signal.butter(2, 35, "high", fs=SR, output="sos"), x)
        i0, i1 = int(a * SR), int(b * SR)
        ctx0 = max(0, i0 - 2 * SR)
        y = x[ctx0 : i1 + SR // 4]
        n = (i1 - i0) // HOP
        pw = np.zeros((N, n))
        ff = np.fft.rfftfreq(len(y) * 2, 1 / SR)
        Y = np.fft.rfft(y, len(y) * 2)
        for k, c in enumerate(FC):
            band = np.fft.irfft(Y * response(c, np.minimum(ff, SR / 2 - 1)))[: len(y)]
            e = band * band
            w = signal.windows.hann(int(0.012 * SR) if c > 160 else int(2.0 / c * SR))
            e = signal.oaconvolve(e, w / w.sum(), "same")
            floor = np.percentile(e[::HOP], 4)
            pw[k] = np.maximum(e[i0 - ctx0 : i0 - ctx0 + n * HOP : HOP] - 1.6 * floor, 0)
        g = np.array([optimize.nnls(overlap, pw[:, i])[0] for i in range(n)]).T
        # A solved zero between two loud bands reads as a hole: keep each within reach of the measured level.
        direct = pw / overlap.sum(1)[:, None]
        g = np.maximum(g, 0.1 * direct)
        hz, v = pitch(x[i0:i1], lo, hi, n)
        db = 10 * np.log10(g / g.max() + 1e-12)
        q = np.clip(np.round(255 + db / 0.35), 0, 255).astype(np.uint8)
        # Fade the cut ends.
        rms = np.sqrt(pw.sum(0).mean())
        gain = 0.12 / np.sqrt((g / g.max()).T @ np.ones(N) @ np.ones(n) / n * (h.sum(1) / len(f)).mean())
        rows.append((name, len(blob) // 33, n, gain, file, a, b))
        h16 = np.clip(np.round(np.log2(hz / 20.0) * 6000), 0, 65535).astype(int)
        for i in range(n):
            blob += bytes(q[:, i]) + int(h16[i]).to_bytes(2, "little") + bytes([int(v[i] * 255)])
        print(f"{name:16s} {n * HOP / SR:.2f} s  pitch {np.median(hz[v > 0.4]) if (v > 0.4).any() else 0:6.0f} Hz  voiced {v.mean():.2f}  gain {gain:.2f}  floor-rms {rms:.4f}")
    open(os.path.join(out, "calls.bin"), "wb").write(blob)
    with open(os.path.join(out, "takes.rs"), "w") as o:
        o.write("// Written by tools/animals/transcribe_calls.py; the sources are listed there.\n")
        o.write("use super::Take;\n\n")
        for name, at, n, gain, file, a, b in rows:
            o.write(f"/// {file}, {a}..{b} s.\npub const {name}: Take = Take {{ at: {at}, frames: {n}, gain: {gain:.3f} }};\n")
    print(len(blob), "bytes")


main(*sys.argv[1:3])
