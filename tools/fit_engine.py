#!/usr/bin/env python3
"""Fit the `piston` engine to recordings of a real one.

    tools/fit_engine.py recording.wav 0.3:1.9:835:0 10:13.5:2992:0.25
    tools/fit_engine.py --preset "Heavy truck" semi.wav@2:45:650-750:0 hill.wav@1:6:2000-2600:1
    tools/fit_engine.py --preset "Muscle V8" --start engine/hunt=0.8 idle.wav@1:9:1139:0 ...

Each condition is `[recording@]t0:t1:rpm:throttle`: a steady stretch of a recording, the engine
speed there and a guess of the throttle. Without `recording@` it is the first argument. The rpm
may be a range `lo-hi`: speed estimates of real engines are often off by 2:1, so the fit then
searches it too, which settles where the firing harmonics line up. The first condition should
be the idle; its rpm becomes `engine/idle_rpm`.

Coordinate descent over the combustion, exhaust and mechanical parameters minimises, per
condition, the third-octave level error, plus half the error of the level pattern over the first
16 harmonics of the 720 degree cycle, plus half the error of the envelope's modulation spectrum
(the rhythm: cam lope, burble, an uneven idle). With `--preset` the fit starts from that preset
and keeps everything it does not search (layout, turbo, blower, clatter); without it, from a
generic V8. `--bands 80-5000` compares only those third-octaves (below 100 Hz recordings
differ with the microphone, wind and low-cut, above a few kHz with distance). `--start name=value` starts a searched parameter elsewhere (the search moves one
parameter at a time, so it can stop short where two act together). Prints the fitted parameters in the form `render_params` and
`SoundGenerator.set_param` accept. Needs numpy and a release build.
"""
import contextlib, io, os, subprocess, sys
import numpy as np
import engine_analysis as ea

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RENDER = os.path.join(ROOT, "target/release/examples/render_params")
MAX_RPM = 6500
SPACE = {  # name: (start, low, high, first step)
    "exhaust/muffling": (0.45, 0.0, 1.0, 0.15), "exhaust/resonance": (0.6, 0.0, 0.9, 0.15), "exhaust/length_m": (2.8, 0.8, 5.5, 0.6),
    "exhaust/header_m": (0.8, 0.25, 1.8, 0.2), "exhaust/unequal_ms": (1.5, 0.0, 5.0, 0.6), "exhaust/interference": (0.5, 0.0, 1.0, 0.2),
    "pulse/degrees": (60, 20, 160, 20), "pulse/turbulence": (0.35, 0.0, 1.0, 0.2), "pulse/steepening": (0.5, 0.0, 1.0, 0.2),
    "intake/level": (0.4, 0.0, 1.0, 0.2), "intake/hz": (420, 150, 1800, 150), "mechanical/valvetrain": (0.3, 0.0, 1.0, 0.2),
    "mechanical/block": (0.3, 0.0, 1.0, 0.2), "mechanical/fan": (0.25, 0.0, 1.0, 0.25), "engine/roughness": (0.3, 0.0, 1.0, 0.2),
    "engine/cam_lope": (0.35, 0.0, 1.0, 0.2), "engine/hunt": (0.0, 0.0, 1.0, 0.25), "engine/hunt_hz": (3.5, 0.8, 10.0, 1.0),
}
# Octave bands of envelope modulation, Hz: the idle's rhythm lives here.
MOD_BANDS = [(1, 2), (2, 4), (4, 8), (8, 16), (16, 32), (32, 64), (64, 128)]


def quiet(*args, **kwargs):
    with contextlib.redirect_stdout(io.StringIO()):
        return ea.analyse(*args, **kwargs)


def modulation(path, t0, t1):
    """How deeply the 2 ms envelope swings in each octave band of rates: the rms of its
    band-passed relative change, in dB (0 dB = swings as large as the mean)."""
    x, sr = ea.load(path)
    x = x[int(t0 * sr):int(t1 * sr)]
    n = int(sr * 0.002)
    e = np.sqrt((x[: len(x) // n * n].reshape(-1, n) ** 2).mean(axis=1))
    e = e / (e.mean() + 1e-12) - 1.0
    E = np.fft.rfft(e)
    f = np.fft.rfftfreq(len(e), 0.002)
    out = []
    for a, b in MOD_BANDS:
        band = np.fft.irfft(np.where((f >= a) & (f < b), E, 0), len(e))
        out.append(20 * np.log10(np.sqrt(np.mean(band ** 2)) + 1e-4))
    return np.array(out)


def preset_params(preset):
    """The preset's parameter values, as render_params lists them."""
    out = subprocess.run([RENDER, "piston", os.path.join(ROOT, "target", f"fit_engine_{os.getpid()}.wav"), "0.05", f"preset={preset}"],
                         env={**os.environ, "BRUSVERK_PRINT_PARAMS": "1"}, capture_output=True, text=True, check=True).stdout
    return {k: float(v) for k, v in (line.split("=", 1) for line in out.split())}


def main():
    args = sys.argv[1:]
    preset, start, band_lo, band_hi = None, {}, 40, 8000
    while args[:1] in (["--preset"], ["--start"], ["--bands"]):
        if args[0] == "--preset":
            preset = args[1]
        elif args[0] == "--bands":
            band_lo, band_hi = (float(v) for v in args[1].split("-"))
        else:
            k, v = args[1].split("=")
            start[k] = float(v)
        args = args[2:]
    if not args:
        sys.exit(__doc__)
    default_rec = args[0] if "@" not in args[0] and not args[0][0].isdigit() else None
    conds = []
    for c in args[1:] if default_rec else args:
        rec, _, spec = c.rpartition("@") if "@" in c else (default_rec, "", c)
        t0, t1, rpm, thr = spec.split(":")
        lo, _, hi = rpm.partition("-")
        conds.append(dict(rec=rec, t0=float(t0), t1=float(t1), lo=float(lo), hi=float(hi or lo), thr=float(thr)))
    subprocess.run(["cargo", "build", "-q", "-p", "brusverk-core", "--release", "--example", "render_params"], cwd=ROOT, check=True)
    base = preset_params(preset) if preset else {}
    max_rpm = base.get("engine/max_rpm", MAX_RPM)
    for c in conds:
        c["mod"] = modulation(c["rec"], c["t0"], c["t1"])
    tmp = os.path.join(ROOT, "target", f"fit_engine_{os.getpid()}.wav")

    ref_cache = {}

    def reference(i, rpm):
        if (i, rpm) not in ref_cache:
            c = conds[i]
            ref_cache[(i, rpm)] = quiet(c["rec"], c["t0"], c["t1"], 0, 0, fc=rpm / 120)[1:]
        return ref_cache[(i, rpm)]

    def cost(params, rpms, detail=False):
        idle = rpms[0]
        total, parts = 0.0, []
        for i, (c, rpm) in enumerate(zip(conds, rpms)):
            bands_ref, harm_ref = reference(i, rpm)
            rev = (rpm - idle) / (max_rpm - idle)
            cmd = [RENDER, "piston", tmp, "4"] + ([f"preset={preset}"] if preset else []) + [
                f"engine/idle_rpm={idle}", f"engine/max_rpm={max_rpm}", "engine/external_rpm=1", f"@rpm={rev}", f"@throttle={c['thr']}"]
            subprocess.run(cmd + [f"{k}={v:.4f}" for k, v in params.items()], check=True)
            _, bands, harm = quiet(tmp, 0.8, 3.8, 0, 0, fc=rpm / 120)
            keys = [k for k in bands if band_lo <= k <= band_hi]
            band = np.mean(np.abs([bands[k] - bands_ref[k] for k in keys]))
            pattern = np.mean(np.abs(np.clip(harm[:16], -30, 0) - np.clip(harm_ref[:16], -30, 0)))
            rhythm = np.mean(np.abs(np.clip(modulation(tmp, 0.8, 3.8), -40, 0) - np.clip(c["mod"], -40, 0)))
            total += band + 0.5 * pattern + 0.5 * rhythm
            parts.append((rpm, band, pattern, rhythm))
        return (total, parts) if detail else total

    cur = {k: start.get(k, base.get(k, v[0])) for k, v in SPACE.items()}
    rpms = [(c["lo"] + c["hi"]) / 2 for c in conds]
    # Speeds first, on a coarse grid, since everything else depends on where the harmonics fall.
    for i, c in enumerate(conds):
        if c["hi"] > c["lo"]:
            grid = np.linspace(c["lo"], c["hi"], 9)
            rpms[i] = min(grid, key=lambda r: cost(cur, rpms[:i] + [r] + rpms[i + 1:]))
    best = cost(cur, rpms)
    print(f"start: {best:.2f} at " + ", ".join(f"{r:.0f}" for r in rpms) + " rpm", flush=True)
    for rnd in range(3):
        for k, (_, lo, hi, step) in SPACE.items():
            for cand in (cur[k] - step / 2**rnd, cur[k] + step / 2**rnd):
                cand = float(np.clip(cand, lo, hi))
                if cand != cur[k]:
                    c = cost({**cur, k: cand}, rpms)
                    if c < best - 0.02:
                        best, cur[k] = c, cand
        for i, c in enumerate(conds):
            step = (c["hi"] - c["lo"]) / 16 / 2**rnd
            for r in (rpms[i] - step, rpms[i] + step):
                if step > 0 and c["lo"] <= r <= c["hi"]:
                    t = cost(cur, rpms[:i] + [r] + rpms[i + 1:])
                    if t < best - 0.02:
                        best, rpms[i] = t, r
        print(f"round {rnd + 1}: {best:.2f}", flush=True)
    _, parts = cost(cur, rpms, True)
    print(f"engine/idle_rpm={rpms[0]:.0f} " + " ".join(f"{k}={v:.3f}" for k, v in cur.items()))
    for rpm, band, pattern, rhythm in parts:
        print(f"  at {rpm:.0f} rpm: third-octave error {band:.1f} dB, harmonic pattern error {pattern:.1f} dB, rhythm error {rhythm:.1f} dB")


if __name__ == "__main__":
    main()
