#!/usr/bin/env python3
"""Fit the `piston` engine to a whole recording of a real one, revs and all.

    tools/fit_engine_clip.py recording.wav script.csv rpm.csv --preset "Muscle V8" \\
        --set engine/idle_rpm=1370 --set engine/max_rpm=6500 [--start name=value] [--skip 4.3:4.5] [--grid] [--es 60]

`script.csv` drives the engine through what the recording does (`t,throttle,rpm,load`, as
`render_params` takes it, rpm 0..1 between idle_rpm and max_rpm). `rpm.csv` is the measured
engine speed of the recording (`t,rpm`), used to read the engine orders. The engine is rendered
with the script and both are analysed the same way, frame by frame (150 ms windows every 50 ms):

  * third-octave levels, 63 Hz to 8 kHz, after matching the clips' overall loudness;
  * the level pattern over the first 24 orders of the 720 degree cycle, re the frame's strongest;
  * the frame level over time (how loud the idle, the pull and the coast are against each other);
  * the 1.5-8 kHz crackle: how spiky that band's envelope is;
  * steadiness: how alike one engine cycle's envelope is to the next.

Coordinate descent over the parameters minimises their sum; `--grid` first tries the exhaust
layout (bank offset, pipe and header lengths, crossover) on a coarse grid, since which orders lead
depends on it and the descent only takes small steps. `--es N` runs N generations of an
evolution strategy (8 renders each, 4 at a time) before the descent, for parameters that only
help together. `--skip` leaves out stretches (a
clipped recording, a voice). Prints the parameters in the form `render_params` takes, and the
error per part. Needs numpy and scipy, and a release build of the examples.
"""
import os, subprocess, sys
import numpy as np
from scipy import signal
import engine_analysis as ea

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RENDER = os.path.join(ROOT, "target/release/examples/render_params")
SPACE = {  # name: (low, high, first step)
    "exhaust/muffling": (0.0, 1.0, 0.15), "exhaust/resonance": (0.0, 0.9, 0.15), "exhaust/length_m": (0.6, 5.5, 0.5),
    "exhaust/header_m": (0.25, 1.8, 0.2), "exhaust/unequal_ms": (0.0, 5.0, 0.6), "exhaust/interference": (0.0, 1.0, 0.2),
    "exhaust/crossover": (0.0, 1.0, 0.2), "exhaust/drive": (0.0, 1.0, 0.2), "exhaust/overrun_burble": (0.0, 1.0, 0.2),
    "exhaust/backfire": (0.0, 1.0, 0.25), "pulse/degrees": (15, 160, 15), "pulse/turbulence": (0.0, 1.0, 0.2),
    "pulse/steepening": (0.0, 1.0, 0.2), "intake/level": (0.0, 1.0, 0.2), "intake/hz": (150, 1800, 150),
    "mechanical/valvetrain": (0.0, 1.0, 0.2), "mechanical/block": (0.0, 1.0, 0.2), "mechanical/fan": (0.0, 1.0, 0.25),
    "engine/roughness": (0.0, 1.0, 0.2), "engine/cam_lope": (0.0, 1.0, 0.2), "engine/hunt": (0.0, 1.0, 0.2),
    "blower/level": (0.0, 1.0, 0.2), "blower/ratio": (4.0, 40.0, 4.0),
    "engine/closed_quiet_db": (0.0, 30.0, 4.0), "exhaust/closed_dark": (0.0, 1.0, 0.2), "exhaust/bank_pairing": (0.0, 0.9, 0.15),
}
GRID = {"exhaust/unequal_ms": [0.0, 0.4, 0.9, 1.6, 2.6], "exhaust/length_m": [0.8, 1.2, 1.8, 2.6, 3.6],
        "exhaust/header_m": [0.4, 0.8, 1.3], "exhaust/crossover": [0.0, 0.5, 1.0]}
BANDS = 1000 * 2.0 ** (np.arange(-12, 10) / 3)   # 63 Hz .. 8 kHz
HOP, WIN = 0.05, 0.15
W_ORDERS = float(os.environ.get("FIT_ORDER_WEIGHT", "0.5"))


def features(path, rpm_t, rpm_v, skip, length):
    x, sr = ea.load(path)
    x = x[: int(length * sr)]
    length = len(x) / sr
    n, w = int(WIN * sr), np.hanning(int(WIN * sr))
    nfft = 1 << 14
    f = np.fft.rfftfreq(nfft, 1 / sr)
    edges = [(f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6)) for c in BANDS]
    sos = signal.butter(4, [1500, 8000], btype="band", fs=sr, output="sos")
    hi = signal.sosfilt(sos, x)
    times, bands, orders, level, crackle, steady = [], [], [], [], [], []
    env_all = np.sqrt(np.convolve(x ** 2, np.ones(int(0.001 * sr)) / int(0.001 * sr), "same"))[:: int(0.001 * sr)]
    for c in np.arange(WIN / 2, length - WIN / 2, HOP):
        if any(a <= c <= b for a, b in skip):
            continue
        s = x[int((c - WIN / 2) * sr): int((c - WIN / 2) * sr) + n]
        P = np.abs(np.fft.rfft(s * w, nfft)) ** 2
        bands.append([10 * np.log10(P[m].sum() + 1e-12) for m in edges])
        level.append(10 * np.log10(np.mean(s ** 2) + 1e-12))
        fc = np.interp(c, rpm_t, rpm_v) / 120
        amp = [np.sqrt(P[(f > (k - 0.3) * fc) & (f < (k + 0.3) * fc)].max(initial=1e-12)) for k in range(1, 25)]
        orders.append(20 * np.log10(np.array(amp) / max(amp) + 1e-6))
        h = hi[int((c - WIN / 2) * sr): int((c - WIN / 2) * sr) + n]
        e = np.sqrt(np.convolve(h ** 2, np.ones(int(0.002 * sr)) / int(0.002 * sr), "valid"))
        crackle.append(20 * np.log10(e.max() / (np.median(e) + 1e-9) + 1e-9))
        # How alike one engine cycle is to the next: the 1 ms envelope's correlation at a lag
        # of one cycle, over 300 ms.
        lag = max(1, int(round(1000 / fc)))
        a0 = int((c - 0.15) * 1000)
        seg = env_all[max(0, a0): a0 + 300 + lag]
        if len(seg) > lag + 50:
            u, v = seg[:-lag] - seg[:-lag].mean(), seg[lag:] - seg[lag:].mean()
            steady.append(float((u * v).sum() / (np.sqrt((u * u).sum() * (v * v).sum()) + 1e-12)))
        else:
            steady.append(0.0)
        times.append(c)
    return np.array(times), np.array(bands), np.array(orders), np.array(level), np.array(crackle), np.array(steady)


def main():
    args = sys.argv[1:]
    # FIT_LIMIT="exhaust/unequal_ms=0:1.5,..." narrows a parameter's search range.
    for item in filter(None, os.environ.get("FIT_LIMIT", "").split(",")):
        k, r = item.split("=")
        lo, hi = (float(v) for v in r.split(":"))
        SPACE[k] = (lo, hi, min(SPACE[k][2], (hi - lo) / 3))
    preset, fixed, start, skip, grid, es = None, {}, {}, [], False, 0
    rest = []
    while args:
        a = args.pop(0)
        if a == "--preset":
            preset = args.pop(0)
        elif a in ("--set", "--start"):
            k, v = args.pop(0).split("=")
            (fixed if a == "--set" else start)[k] = float(v)
        elif a == "--grid":
            grid = True
        elif a == "--es":
            es = int(args.pop(0))
        elif a == "--skip":
            skip.append(tuple(float(v) for v in args.pop(0).split(":")))
        else:
            rest.append(a)
    if len(rest) != 3:
        sys.exit(__doc__)
    recording, script, rpm_csv = rest
    rpm = np.loadtxt(rpm_csv, delimiter=",", skiprows=1)
    length = float(np.loadtxt(script, delimiter=",", skiprows=1)[-1, 0])
    subprocess.run(["cargo", "build", "-q", "-p", "brusverk-core", "--release", "--example", "render_params"], cwd=ROOT, check=True)
    ref = features(recording, rpm[:, 0], rpm[:, 1], skip, length)
    base = {}
    if preset:
        out = subprocess.run([RENDER, "piston", os.path.join(ROOT, "target", f"fit_clip_{os.getpid()}.wav"), "0.05", f"preset={preset}"],
                             env={**os.environ, "BRUSVERK_PRINT_PARAMS": "1"}, capture_output=True, text=True, check=True).stdout
        base = {k: float(v) for k, v in (line.split("=", 1) for line in out.split())}
    floor = ref[1].max() - 70
    import threading
    local = threading.local()

    def cost(params, detail=False):
        if not hasattr(local, "tmp"):
            local.tmp = os.path.join(ROOT, "target", f"fit_clip_{os.getpid()}_{threading.get_ident()}.wav")
        tmp = local.tmp
        cmd = [RENDER, "piston", tmp, str(length)] + ([f"preset={preset}"] if preset else []) + [
            "engine/external_rpm=1", f"script={script}"] + [f"{k}={v:.4f}" for k, v in {**params, **fixed}.items()]
        subprocess.run(cmd, check=True, capture_output=True)
        _, bands, orders, level, crackle, steady = features(tmp, rpm[:, 0], rpm[:, 1], skip, length)
        gain = np.mean(ref[3]) - np.mean(level)          # match overall loudness
        b = np.mean(np.abs(np.maximum(bands + gain, floor) - np.maximum(ref[1], floor)))
        o = np.mean(np.abs(np.clip(orders, -30, 0) - np.clip(ref[2], -30, 0)))
        lv = np.mean(np.abs(level + gain - ref[3]))
        cr = np.mean(np.abs(crackle - ref[4]))
        st = np.mean(np.abs(steady - ref[5]))
        total = b + W_ORDERS * o + 0.5 * lv + 0.25 * cr + 10 * st
        return (total, dict(bands=b, orders=o, level=lv, crackle=cr, steadiness=st, gain_db=gain)) if detail else total

    cur = {k: start.get(k, base.get(k, (lo + hi) / 2)) for k, (lo, hi, _) in SPACE.items()}
    best = cost(cur)
    print(f"start: {best:.2f}  {cost(cur, True)[1]}", flush=True)
    if grid:
        # The exhaust layout decides which orders lead; the descent below only takes small steps,
        # so first try it coarsely all over.
        import itertools
        for vals in itertools.product(*GRID.values()):
            cand = {**cur, **dict(zip(GRID, vals))}
            c = cost(cand)
            if c < best:
                best, cur = c, cand
        print(f"grid: {best:.2f}  " + " ".join(f"{k}={cur[k]:g}" for k in GRID), flush=True)
    if es:
        # (1+8) evolution strategy in the unit cube: moves all parameters at once, which the
        # descent cannot when two only help together. Step size by the one-fifth rule.
        from concurrent.futures import ThreadPoolExecutor
        keys = list(SPACE)
        lo = np.array([SPACE[k][0] for k in keys]); hi = np.array([SPACE[k][1] for k in keys])
        u = (np.array([cur[k] for k in keys]) - lo) / (hi - lo)
        rng = np.random.default_rng(1)
        sigma = 0.12
        with ThreadPoolExecutor(4) as pool:
            for it in range(es):
                cands = [np.clip(u + sigma * rng.standard_normal(len(u)) * (rng.random(len(u)) < 0.35), 0, 1) for _ in range(8)]
                costs = list(pool.map(lambda c: cost(dict(zip(keys, lo + c * (hi - lo)))), cands))
                i = int(np.argmin(costs))
                wins = sum(c < best for c in costs)
                if costs[i] < best:
                    best, u = costs[i], cands[i]
                sigma = float(np.clip(sigma * (1.25 if wins >= 2 else 0.85), 0.02, 0.3))
                if it % 10 == 9:
                    print(f"es {it + 1}: {best:.2f} (step {sigma:.3f})", flush=True)
        cur = dict(zip(keys, (lo + u * (hi - lo)).tolist()))
    for rnd in range(3):
        for k, (lo, hi, step) in SPACE.items():
            for cand in (cur[k] - step / 2 ** rnd, cur[k] + step / 2 ** rnd):
                cand = float(np.clip(cand, lo, hi))
                if cand != cur[k]:
                    c = cost({**cur, k: cand})
                    if c < best - 0.01:
                        best, cur[k] = c, cand
        print(f"round {rnd + 1}: {best:.2f}", flush=True)
    total, parts = cost(cur, True)
    print(" ".join(f"{k}={v:g}" for k, v in {**fixed, **{k: round(v, 3) for k, v in cur.items()}}.items()))
    print("  " + ", ".join(f"{k} {v:.2f}" for k, v in parts.items()))


if __name__ == "__main__":
    main()
