"""Signal panel: the v2 engine panel and end card, drawn frame by frame (numpy + Pillow), for the
Brusverk promo films (see FILMING.md, 1e). Run from the repo root with a Python that has numpy,
scipy and Pillow (target/refs/.venv has them):
  target/refs/.venv/bin/python tools/clips/signal_panel.py <spec.json> <hd|square> <out.mov>

Two kinds of spec ("kind"):
- "panel": a preset tour of one generator. A full-bleed scrolling spectrogram (the hero), a glowing
  oscilloscope trace of the actual output, a big rev counter with a segmented LED bar, peak hold and
  the redline at each preset's max_rpm, status chips (LIMITER, BOOST, ENGINE BRAKE) read from the
  render's trace, and a compact code card whose changed values flash and roll in. Each preset switch
  is a beat: a flash, a scope-trace sweep, a camera punch and the preset's name slammed full-frame,
  then flown into the top-left label. Revs drive the motion: grid speed, the glow behind the counter,
  a shake on the limiter.
- "card": the end card. The logo is the hero: the symbol pops in on the engine's blip and sends sound
  arcs out on each blip, the wordmark rises, then the claim, the typed repo URL and the stack line,
  over a faint live spectrogram and scope trace of the same sound.

The audio is the spec's WAV (a fresh render_timeline render) with "gain_db" applied; it is muxed as
PCM so design.py encodes it once. The badge matches design.py's (same sizes), so it sits still
across the cut between game footage and panel.
"""
import json
import math
import multiprocessing as mp
import os
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter

FONTS = "target/clip-fonts"
MONO = f"{FONTS}/IBMPlexMono-Medium.ttf"
DISP = f"{FONTS}/SairaCondensed-Bold.ttf"
SYMBOL = "web/assets/brusverk-symbol.png"          # 198x250
WORDMARK = "web/assets/brusverk-wordmark-white.png"  # 703x120
GROUND, PANEL, LINE = (15, 20, 27), (22, 29, 39), (42, 53, 66)
TEXT, MUTED, READOUT = (232, 236, 241), (133, 147, 165), (191, 216, 230)
ACCENT, RED, HOT = (254, 106, 55), (255, 122, 107), (255, 214, 190)
FPS, SR = 60, 48000
CLIPS = os.environ.get("CLIPS", "clips_out")


def media(p):
    return CLIPS + p[len("clips_out"):] if p.startswith("clips_out/") else p


spec = json.load(open(sys.argv[1]))
mode, out = sys.argv[2], sys.argv[3]
KIND = spec.get("kind", "panel")
DUR = float(spec["duration"])
NF = int(round(DUR * FPS))
SQ = mode == "square"
W, H = (1080, 1080) if SQ else (1920, 1080)

_fonts = {}


def font(path, size):
    key = (path, int(size))
    if key not in _fonts:
        _fonts[key] = ImageFont.truetype(path, int(size))
    return _fonts[key]


def ease(x):
    x = min(max(x, 0.0), 1.0)
    return 1 - (1 - x) ** 3


def smooth(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def back(x):
    x = min(max(x, 0.0), 1.0)
    return 1 + 2.70158 * (x - 1) ** 3 + 1.70158 * (x - 1) ** 2


# ---------------- Audio ----------------
gain = spec.get("gain_db", 0.0)
af = f"volume={gain}dB"
if spec.get("fade_out"):
    af += f",afade=t=out:st={DUR - spec['fade_out']:.3f}:d={spec['fade_out']}"
raw = subprocess.run(["ffmpeg", "-v", "error", "-i", media(spec["audio"]), "-t", f"{DUR}", "-af", af, "-ac", "1",
                      "-ar", str(SR), "-f", "f32le", "-"], capture_output=True, check=True).stdout
mono = np.frombuffer(raw, dtype=np.float32).copy()
mono = np.concatenate([mono, np.zeros(max(0, int(DUR * SR) + SR - len(mono)), np.float32)])
APEAK = float(np.percentile(np.abs(mono), 99.95)) + 1e-6
# RMS envelope at frame rate (for glows), 30 ms window.
_win = int(0.03 * SR)
_sq = np.concatenate([[0.0], np.cumsum(mono.astype(np.float64) ** 2)])


def rms_at(t):
    n = int(t * SR)
    a = max(0, n - _win)
    return math.sqrt(max(0.0, (_sq[n] - _sq[a]) / max(1, n - a))) / APEAK if n > 0 else 0.0


# ---------------- Spectrogram (precomputed strip, sliced per frame) ----------------
STOPS = [(0.00, GROUND), (0.30, (40, 24, 44)), (0.52, (120, 32, 52)), (0.70, (214, 70, 46)),
         (0.82, ACCENT), (0.92, (255, 176, 110)), (1.00, (255, 240, 220))]
LUT = np.zeros((256, 3), np.float32)
for i in range(256):
    v = i / 255
    for (a, ca), (b, cb) in zip(STOPS, STOPS[1:]):
        if a <= v <= b:
            k = (v - a) / (b - a)
            LUT[i] = [ca[c] + (cb[c] - ca[c]) * k for c in range(3)]
            break


def spectrogram(width_px, height_px, window_s, fmin=35.0, fmax=11000.0, rng=60.0, tilt=3.0):
    pps = width_px / window_s
    ncol = int(math.ceil(DUR * pps)) + 2
    nfft = 4096
    pad = np.concatenate([np.zeros(nfft, np.float32), mono, np.zeros(nfft, np.float32)])
    centers = (np.arange(ncol) / pps * SR).astype(np.int64) + nfft // 2
    win = np.hanning(nfft).astype(np.float32)
    f = fmin * (fmax / fmin) ** (np.arange(height_px)[::-1] / (height_px - 1))  # top row = fmax
    binf = f / (SR / nfft)
    i0 = np.floor(binf).astype(int)
    fr = (binf - i0).astype(np.float32)
    db = np.zeros((height_px, ncol), np.float32)
    for c0 in range(0, ncol, 512):
        cs = centers[c0:c0 + 512]
        frames = np.stack([pad[c:c + nfft] for c in cs]) * win
        mag = np.abs(np.fft.rfft(frames, axis=1)).astype(np.float32)
        m = mag[:, i0] * (1 - fr) + mag[:, i0 + 1] * fr
        db[:, c0:c0 + len(cs)] = (20 * np.log10(m + 1e-7)).T
    db += (tilt * np.log2(f / 120.0))[:, None].astype(np.float32)  # lift the highs a little
    v = np.clip((db - db.max() + rng) / rng, 0, 1) ** 1.5
    img = LUT[(v * 255).astype(np.uint8)]  # (h, ncol, 3)
    glow = gaussian_filter(img, sigma=(7, 7, 0))
    img = 255 - (255 - img) * (255 - 0.65 * glow) / 255  # screen-blended glow
    return np.ascontiguousarray(img.transpose(1, 0, 2)), pps  # column-major for slicing: (ncol, h, 3)


# ---------------- Static pieces ----------------
def grid_strip(w, h, step):
    g = np.zeros((h, w + step, 3), np.float32) + np.array(GROUND, np.float32)
    lc = np.array(LINE, np.float32)
    for x in range(0, w + step, step):
        g[:, x] = g[:, x] * 0.55 + lc * 0.45
    for y in range(step // 2, h, step):
        g[y, :] = g[y, :] * 0.7 + lc * 0.3
    yy, xx = np.mgrid[0:h, 0:w + step].astype(np.float32)
    vig = 1 - 0.35 * (((xx - w / 2) / (w * 0.75)) ** 2 + ((yy - h / 2) / (h * 0.75)) ** 2)
    return g * np.clip(vig, 0.55, 1)[..., None]


def make_badge(bh):
    """design.py's badge: [symbol wordmark | ~wave~ SOUND ON]; returns the image and the wave box."""
    k = bh / 50
    sym_h, wm_h = round(34 * k), round(24 * k)
    sym_w, wm_w = round(sym_h * 198 / 250), round(wm_h * 703 / 120)
    chip_w = round(12 * k) + sym_w + round(10 * k) + wm_w + round(14 * k)
    wave_w, wave_h, wave_x = round(50 * k), round(26 * k), round(12 * k)
    pill_w = round(205 * k)
    im = Image.new("RGBA", (chip_w + pill_w, bh), GROUND + (214,))
    sym = Image.open(SYMBOL).convert("RGBA").resize((sym_w, sym_h), Image.LANCZOS)
    wm = Image.open(WORDMARK).convert("RGBA").resize((wm_w, wm_h), Image.LANCZOS)
    im.alpha_composite(sym, (round(12 * k), (bh - sym_h) // 2))
    im.alpha_composite(wm, (round(12 * k) + sym_w + round(10 * k), (bh - wm_h) // 2 + 1))
    d = ImageDraw.Draw(im)
    d.rectangle([chip_w, 0, chip_w + pill_w - 1, bh - 1], fill=ACCENT + (255,))
    f = font(DISP, round(32 * k))
    tx0 = chip_w + wave_x + wave_w
    tw = f.getlength("SOUND ON")
    d.text((tx0 + (pill_w - wave_x - wave_w - tw) / 2, bh / 2), "SOUND ON", font=f, fill=GROUND, anchor="lm")
    return im, (chip_w + wave_x, (bh - wave_h) // 2, wave_w, wave_h)


def scope_points(t, x0, x1, cy, amp, ms=50.0, npts=700):
    """Triggered scope of the last `ms` of output: starts on the biggest peak in the preceding stretch."""
    n = int(t * SR)
    N = int(ms / 1000 * SR)
    a = max(0, n - N - int(0.025 * SR))
    b = max(a + 1, n - N)
    seg = mono[a:b]
    st = a + int(np.argmax(seg)) if len(seg) else 0
    st = max(0, min(st, len(mono) - N - 1))
    y = mono[st:st + N]
    if n < N:
        y = y * 0
    idx = np.linspace(0, N - 1, npts).astype(int)
    k = 3
    ys = np.convolve(y, np.ones(k) / k, mode="same")[idx] / APEAK
    xs = np.linspace(x0, x1, npts)
    return [(float(x), float(cy - amp * max(-1.2, min(1.2, v)))) for x, v in zip(xs, ys)]


def draw_scope(img, pts, width, alpha=1.0):
    """Glowing orange trace with a hot core."""
    ys = [p[1] for p in pts]
    pad = 26
    y0, y1 = int(min(ys)) - pad, int(max(ys)) + pad
    x0 = int(min(p[0] for p in pts)) - pad
    x1 = int(max(p[0] for p in pts)) + pad
    m = Image.new("L", (x1 - x0, y1 - y0), 0)
    dm = ImageDraw.Draw(m)
    sp = [(x - x0, y - y0) for x, y in pts]
    dm.line(sp, fill=int(150 * alpha), width=width * 4, joint="curve")
    from PIL import ImageFilter
    m = m.filter(ImageFilter.GaussianBlur(width * 2.5))
    dm = ImageDraw.Draw(m)
    dm.line(sp, fill=int(255 * alpha), width=width, joint="curve")
    img.paste(Image.new("RGB", m.size, ACCENT), (x0, y0), m)
    d = ImageDraw.Draw(img, "RGBA")
    d.line(pts, fill=HOT + (int(200 * alpha),), width=max(1, width // 2), joint="curve")


# =====================================================================================
#                                       PANEL
# =====================================================================================
if KIND == "panel":
    if SQ:
        L = dict(band=(190, 400), card=(40, 205, 520, 372), cfs=21, clh=32, scope_y=624, scope_amp=28,
                 slot=(48, 112), slot_fs=50, ticks=(1032, 128), ticks_fs=20, slam_fs=150, slam_y=390,
                 num=(905, 596), num_fs=150, rpm_fs=34, tags=(48, 672), tag_fs=24, tag_h=38,
                 led=(48, 786, 984, 40), ledlab_fs=18, cap=(48, 945), cap_fs=66, cap_w=984, sub_fs=24, sub_dy=52,
                 badge_h=58, badge_y=36, grid=54, glow=(820, 720, 320))
    else:
        L = dict(band=(126, 572), card=(56, 150, 690, 500), cfs=26, clh=42, scope_y=726, scope_amp=40,
                 slot=(60, 32), slot_fs=60, ticks=(1860, 52), ticks_fs=22, slam_fs=230, slam_y=420,
                 num=(1700, 742), num_fs=200, rpm_fs=40, tags=(1180, 926), tag_fs=26, tag_h=42,
                 led=(1180, 984, 680, 46), ledlab_fs=20, cap=(60, 900), cap_fs=80, cap_w=1060, sub_fs=27,
                 sub_dy=60, badge_h=75, badge_y=33, grid=64, glow=(1560, 830, 420))
    by, bhh = L["band"]
    SPEC, PPS = spectrogram(W, bhh, 5.0)
    # Band alpha: dark under the code card on the left, full on the right; soft top and bottom edges.
    xa = np.array([smooth((x / W - 0.05) / 0.5) * 0.85 + 0.15 for x in range(W)], np.float32)
    ya = np.array([min(1.0, y / 46, (bhh - 1 - y) / 46) for y in range(bhh)], np.float32)
    BAND_A = (ya[:, None] * xa[None, :])[..., None]
    GSTEP = L["grid"]
    GRID = grid_strip(W, H, GSTEP)
    BADGE, WBOX = make_badge(L["badge_h"])
    BX, BY = (W - BADGE.width) // 2, L["badge_y"]
    gx, gy, gr = L["glow"]
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    GLOW = np.exp(-(((xx - gx) / gr) ** 2 + ((yy - gy) / (gr * 0.55)) ** 2))[..., None].astype(np.float32)
    del yy, xx

    # Trace (60 Hz rows): rpm, throttle, boost.
    import csv
    rows = list(csv.DictReader(open(media(spec["trace"]))))
    TT = np.array([float(r["t"]) for r in rows])
    RPM = np.array([float(r["engine_rpm"]) for r in rows])
    THR = np.array([float(r["throttle"]) for r in rows])
    BST = np.array([float(r.get("boost", 0) or 0) for r in rows])
    # Grid travel: integral of rpm.
    TRAVEL = np.concatenate([[0], np.cumsum(np.interp(np.arange(NF) / FPS, TT, RPM))]) / FPS * 0.05

    segs = spec["segments"]
    params = [list(p) for p in spec["params"]]
    state = {k: v for k, v in params}
    for i, s in enumerate(segs):
        s["t1"] = segs[i + 1]["t"] if i + 1 < len(segs) else DUR
        s["prev"] = dict(state)
        state.update(s.get("values", {}))
        s["shown"] = dict(state)
        s["max"] = float(s["shown"].get("engine/max_rpm", 9000))
    SCALE = spec.get("rpm_scale", 9000)
    NSEG = 36
    # Peak hold, computed causally over all frames once.
    lit_seq = []
    hold, held_at = 0, -9.0
    for fi in range(NF):
        t = fi / FPS
        lit = max(1, min(NSEG, int(np.interp(t, TT, RPM) / SCALE * NSEG + 0.999)))
        if lit >= hold:
            hold, held_at = lit, t
        elif t - held_at > 0.5:
            hold, held_at = max(lit, hold - 1), t - 0.42
        lit_seq.append((lit, hold))

    def seg_at(t):
        return [s for s in segs if s["t"] <= t + 1e-9][-1]

    def text(d, xy, s, f, fill, alpha=1.0, anchor="la"):
        d.text(xy, s, font=f, fill=fill + (int(255 * max(0, min(1, alpha))),), anchor=anchor)

    def typed(d, xy, s, f, fill, t0, t, spc=1 / 70):
        if t < t0:
            return
        k = min(len(s), int((t - t0) / spc) + 1)
        d.text(xy, s[:k], font=f, fill=fill + (255,), anchor="ls")
        if t < t0 + len(s) * spc + 0.35:
            cx = xy[0] + f.getlength(s[:k])
            d.text((cx, xy[1]), "_", font=f, fill=fill + (255,), anchor="ls")

    def fit(s, path, size, maxw):
        while size > 10 and font(path, size).getlength(s) > maxw:
            size -= 2
        return font(path, size)

    # Pre-rendered slam titles.
    SLAM = []
    for i, s in enumerate(segs):
        f = fit(s["title"].upper(), DISP, L["slam_fs"], W * 0.9)
        tw = int(f.getlength(s["title"].upper())) + 8
        asc = f.getbbox("H")
        im = Image.new("RGBA", (tw, asc[3] - asc[1] + 8), (0, 0, 0, 0))
        ImageDraw.Draw(im).text((4, 4 - asc[1]), s["title"].upper(), font=f, fill=TEXT + (255,))
        SLAM.append(im)

    def render(fi):
        t = fi / FPS
        s = seg_at(t)
        si = segs.index(s)
        u = t - s["t"]
        rpm = float(np.interp(t, TT, RPM))
        thr = float(np.interp(t, TT, THR))
        bst = float(np.interp(t, TT, BST))
        limiter = rpm >= s["max"] * 0.985
        # Background grid, travelling with the revs.
        off = int(TRAVEL[fi]) % GSTEP
        fr = GRID[:, off:off + W].copy()
        # Spectrogram band.
        c = int(t * PPS)
        a = c - W
        if a >= 0:
            sl = SPEC[a:c]
        else:
            sl = np.concatenate([np.zeros((-a, bhh, 3), np.float32) + np.array(GROUND, np.float32), SPEC[0:max(c, 0)]])
        sl = sl.transpose(1, 0, 2)
        band = fr[by:by + bhh]
        fr[by:by + bhh] = band * (1 - BAND_A) + sl * BAND_A
        # Glow behind the rev counter.
        gi = 0.04 + 0.34 * (rpm / SCALE) ** 1.4 + (0.18 if limiter and (fi // 3) % 2 == 0 else 0)
        fr += GLOW * (np.array(ACCENT, np.float32) * gi)
        img = Image.fromarray(np.clip(fr, 0, 255).astype(np.uint8), "RGB")
        d = ImageDraw.Draw(img, "RGBA")

        # Code card.
        cx, cy, cw, ch = L["card"]
        ch = round(L["cfs"] * 0.85) * 2 + L["clh"] * (len(params) + 2) - (L["clh"] - round(L["cfs"] * 1.3))
        d.rectangle([cx, cy, cx + cw, cy + ch], fill=GROUND + (205,), outline=LINE + (255,), width=2)
        fs, lh = L["cfs"], L["clh"]
        mf = font(MONO, fs)
        pad = round(fs * 0.85)
        y = cy + pad
        text(d, (cx + pad, y), spec["file"], font(MONO, fs - 3), MUTED)
        y += lh
        keyw = max(len(k) for k, _ in params + [[spec.get("input", "throttle"), ""]])
        vx = cx + pad + mf.getlength("x" * (keyw + 3))
        for key, _ in params:
            changed = key in s.get("values", {})
            val = str(s["shown"][key])
            if changed:
                k = list(s["values"]).index(key)
                ta = s["t"] + 0.38 + 0.05 * k
                e = ease((t - ta) / 0.24) if si > 0 else 1.0
                fl = max(0.0, 1 - (t - ta) / 0.35) if (si > 0 and t >= ta) else 0.0
                d.rectangle([cx + 8, y - 5, cx + cw - 8, y + lh - 9], fill=ACCENT + (int(40 + 120 * fl),))
                d.rectangle([cx + 8, y - 5, cx + 12, y + lh - 9], fill=ACCENT + (255,))
                text(d, (cx + pad, y), key.ljust(keyw) + " = ", mf, READOUT)
                if si > 0 and e < 1:
                    pv = str(s["prev"][key])
                    text(d, (vx, y - 14 * e), pv, mf, TEXT, 1 - e)
                    text(d, (vx, y + 14 * (1 - e)), val, mf, ACCENT, e)
                else:
                    text(d, (vx, y), val, mf, ACCENT)
            else:
                text(d, (cx + pad, y), key.ljust(keyw) + " = ", mf, READOUT)
                text(d, (vx, y), val, mf, TEXT)
            y += lh
        # The input the game sets every frame: a live bar.
        inp = spec.get("input", "throttle")
        text(d, (cx + pad, y), inp.ljust(keyw) + " = ", mf, READOUT)
        bw = cx + cw - pad - vx
        d.rectangle([vx, y + 4, vx + bw, y + lh - 14], fill=LINE + (255,))
        d.rectangle([vx, y + 4, vx + max(2, bw * thr), y + lh - 14], fill=ACCENT + (255,))

        # Scope trace.
        pts = scope_points(t, 0, W, L["scope_y"], L["scope_amp"])
        draw_scope(img, pts, 4 if not SQ else 3)
        d = ImageDraw.Draw(img, "RGBA")

        # Rev counter.
        nx, ny = L["num"]
        nf = font(DISP, L["num_fs"])
        col = RED if limiter else TEXT
        text(d, (nx, ny), f"{rpm:.0f}", nf, col, anchor="ra")
        asc = nf.getbbox("0")
        text(d, (nx + 14, ny + asc[3] - 4), "RPM", font(DISP, L["rpm_fs"]), ACCENT if not limiter else RED, anchor="ls")
        # LED bar.
        lx, ly, lw, lhh = L["led"]
        pitch = lw / NSEG
        lit, hold = lit_seq[fi]
        redseg = int(round(s["max"] / SCALE * NSEG))
        for j in range(NSEG):
            x0 = lx + j * pitch
            x1 = x0 + pitch - 4
            red = j >= redseg
            if j < lit:
                fill = (RED if red or limiter else ACCENT) + (255,)
            elif j == hold - 1:
                fill = TEXT + (230,)
            else:
                fill = ((90, 40, 44) if red else LINE) + (255,)
            d.rectangle([x0, ly, x1, ly + lhh], fill=fill)
        rx = lx + redseg * pitch - 3
        d.rectangle([rx - 1, ly - 8, rx + 2, ly + lhh + 8], fill=RED + (255,))
        lf = font(MONO, L["ledlab_fs"])
        for k in range(0, 10, 3):
            text(d, (lx + k * 1000 / SCALE * lw, ly + lhh + 8), f"{k}k" if k else "0", lf, MUTED)
        # Status chips.
        tx, ty = L["tags"]
        tf = font(DISP, L["tag_fs"])
        chips = []
        if limiter:
            chips.append(("LIMITER", RED, (fi // 4) % 2 == 0))
        if bst > 0.03:
            chips.append((f"BOOST {bst * 100:3.0f}%", ACCENT, True))
        if "brake" in s.get("tags", []) and thr < 0.02 and u > 1.0 and rpm > 1.25 * float(s["shown"].get("engine/idle_rpm", 0)):
            chips.append(("ENGINE BRAKE", ACCENT, True))
        for label, cc, on in chips:
            w = tf.getlength(label) + 28
            if on:
                d.rectangle([tx, ty, tx + w, ty + L["tag_h"]], fill=cc + (255,))
                text(d, (tx + 14, ty + L["tag_h"] / 2), label, tf, GROUND, anchor="lm")
            else:
                d.rectangle([tx, ty, tx + w, ty + L["tag_h"]], outline=cc + (255,), width=2)
                text(d, (tx + 14, ty + L["tag_h"] / 2), label, tf, cc, anchor="lm")
            tx += w + 12

        # Caption and typed sub line.
        capx, capy = L["cap"]
        if s.get("caption"):
            e = ease((u - 0.5) / 0.32)
            if e > 0:
                cf = fit(s["caption"], DISP, L["cap_fs"], L["cap_w"])
                text(d, (capx - 40 * (1 - e), capy), s["caption"], cf, TEXT, e, anchor="ls")
            if s.get("sub"):
                sf = fit(s["sub"], MONO, L["sub_fs"], L["cap_w"])
                typed(d, (capx + 2, capy + L["sub_dy"]), s["sub"], sf, ACCENT, s["t"] + 0.8, t)

        # Progress ticks: 01 02 03 04, the current one filling over its segment.
        rx, ry = L["ticks"]
        tf2 = font(MONO, L["ticks_fs"])
        labels = [f"{k + 1:02d}" for k in range(len(segs))]
        step = tf2.getlength("00") + 18
        x = rx - step * len(labels) + 18
        for k, lab in enumerate(labels):
            colr = ACCENT if k == si else (TEXT if k < si else MUTED)
            text(d, (x, ry), lab, tf2, colr, anchor="ls")
            if k == si:
                p = min(1.0, u / (s["t1"] - s["t"]))
                d.rectangle([x, ry + 8, x + (step - 18) * p, ry + 11], fill=ACCENT + (255,))
            x += step

        # Preset title: slammed full-frame on the switch, then flown into the top-left slot.
        slx, sly = L["slot"]
        sfs = L["slot_fs"]
        im = SLAM[si]
        # The slot's scale relative to the slam image (which may have been fitted smaller).
        small = font(DISP, sfs).getlength(s["title"].upper()) / max(1, im.width - 8)
        num = f"{si + 1:02d}"
        nf2 = font(DISP, sfs)
        numw = nf2.getlength(num) + 16
        if u < 0.98:
            scrim = 0.55 * (1 - smooth((u - 0.5) / 0.3))
            if scrim > 0:
                d.rectangle([0, 0, W, H], fill=GROUND + (int(255 * scrim),))
            if u < 0.14:
                sc_, al = 1.25 - 0.25 * ease(u / 0.14), u / 0.14
            elif u < 0.62:
                sc_, al = 1.0 - 0.03 * (u - 0.14) / 0.48, 1.0
            else:
                p = smooth((u - 0.62) / 0.36)
                sc_, al = 0.97 + (small - 0.97) * p, 1.0
            p = smooth((u - 0.62) / 0.36) if u >= 0.62 else 0.0
            iw, ih = max(2, int(im.width * sc_)), max(2, int(im.height * sc_))
            sim = im.resize((iw, ih), Image.BILINEAR)
            if al < 1:
                sim.putalpha(sim.getchannel("A").point(lambda v: int(v * al)))
            cx0, cy0 = W / 2 - iw / 2, L["slam_y"] - ih / 2
            tx0, ty0 = slx + numw - 4 * sc_, sly
            img.paste(sim, (int(cx0 + (tx0 - cx0) * p), int(cy0 + (ty0 - cy0) * p)), sim)
            d = ImageDraw.Draw(img, "RGBA")
            if u < 0.62:  # the counter above the slam
                kf = font(MONO, round(L["slam_fs"] * 0.13))
                text(d, (W / 2, cy0 - 18), f"PRESET {si + 1:02d} / {len(segs):02d}", kf, ACCENT, al, anchor="ms")
            else:
                text(d, (slx, sly), num, nf2, ACCENT, p)
        else:
            asc = nf2.getbbox("H")
            text(d, (slx, sly - asc[1] + 4), num, nf2, ACCENT)
            text(d, (slx + numw, sly - asc[1] + 4), s["title"].upper(), nf2, TEXT)

        # Badge, with a live mini waveform on the pill.
        img.paste(BADGE, (BX, BY), BADGE)
        wx, wy, ww, wh = WBOX
        n = int(t * SR)
        seg = mono[max(0, n - int(0.03 * SR)):n]
        if len(seg) > 8:
            idx = np.linspace(0, len(seg) - 1, ww).astype(int)
            v = np.sign(seg[idx]) * np.sqrt(np.abs(seg[idx]) / APEAK)
            d.line([(BX + wx + i, BY + wy + wh / 2 - wh / 2 * max(-1, min(1, vv))) for i, vv in enumerate(v)],
                   fill=GROUND + (255,), width=2)

        # Switch beat: flash, scope-trace sweep.
        if u < 0.16 and si > 0:
            d.rectangle([0, 0, W, H], fill=(255, 236, 225, int(110 * (1 - u / 0.16))))
        if u < 0.24 and si > 0:
            x = W * (1 - smooth(u / 0.22))
            for wdt, al in [(30, 50), (12, 120), (4, 255)]:
                d.rectangle([x - wdt / 2, 0, x + wdt / 2, H], fill=(254, 150, 110, al))
        # Camera: a punch on each switch, a shake on the limiter.
        z = 1 + (0.035 * (1 - ease(u / 0.4)) if si > 0 else 0)
        dx = dy = 0
        if limiter:
            rng = np.random.default_rng(fi)
            dx, dy = (int(v) for v in rng.integers(-4, 5, 2))
        if dx or dy:
            z = max(z, 1.008)  # zoom past the shake so no edge shows
        if z > 1.0005:
            zw, zh = int(W * z), int(H * z)
            ox, oy = (zw - W) // 2 + dx, (zh - H) // 2 + dy
            ox, oy = min(max(ox, 0), zw - W), min(max(oy, 0), zh - H)
            img = img.resize((zw, zh), Image.BILINEAR).crop((ox, oy, ox + W, oy + H))
        return img.tobytes()

# =====================================================================================
#                                        CARD
# =====================================================================================
else:
    if SQ:
        SH, WMW, CL, UF, FF, gaps, grid = 270, 700, 70, 34, 24, (34, 52, 30, 30), 54
    else:
        SH, WMW, CL, UF, FF, gaps, grid = 300, 820, 76, 40, 26, (34, 58, 30, 32), 64
    GRID = grid_strip(W, H, grid)[:, :W]
    SW = round(SH * 198 / 250)
    SYM = Image.open(SYMBOL).convert("RGBA")
    WM = Image.open(WORDMARK).convert("RGBA").resize((WMW, round(WMW * 120 / 703)), Image.LANCZOS)
    WMH = WM.height
    PILL_H = round(UF * 1.6)
    col = SH + gaps[0] + WMH + gaps[1] + CL + gaps[2] + PILL_H + gaps[3] + FF
    top = (H - col) // 2 - (70 if not SQ else 60)
    sy = top
    wy = sy + SH + gaps[0]
    cy = wy + WMH + gaps[1]
    uy = cy + CL + gaps[2]
    fy = uy + PILL_H + gaps[3]
    # Faint live spectrogram along the bottom, a scope trace on its top edge.
    SB = 150 if not SQ else 140
    SPEC, PPS = spectrogram(W, SB, 3.0)
    ya = np.array([0.42 * min(1.0, y / (SB * 0.8)) for y in range(SB)], np.float32)
    BAND_A = ya[:, None, None]
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)
    GLOW = np.exp(-(((xx - W / 2) / (SH * 1.6)) ** 2 + ((yy - (sy + SH * 0.62)) / (SH * 1.2)) ** 2))[..., None].astype(np.float32)
    del yy, xx
    f_dot = SH / 250
    dotx, doty = W / 2 - SW / 2 + 81 * f_dot, sy + 162 * f_dot
    # Arcs leave the dot on each blip: find the blips from the envelope.
    env = np.array([rms_at(i / FPS) for i in range(NF)])
    blips = []
    for i in range(1, NF - 1):
        if env[i] > 0.35 and env[i] >= env[i - 1] and env[i] >= env[i + 1] and (not blips or i / FPS - blips[-1] > 0.5):
            blips.append(i / FPS)
    ARCS = []
    for b in blips[:3]:
        ARCS += [max(0.30, b) + 0.15 * k for k in range(3)]
    if not ARCS:
        ARCS = [0.40, 0.56, 0.72]

    def render(fi):
        t = fi / FPS
        fr = GRID.copy()
        c = int(t * PPS)
        a = c - W
        sl = SPEC[max(a, 0):c]
        if a < 0:
            sl = np.concatenate([np.zeros((-a if c > 0 else W, SB, 3), np.float32) + np.array(GROUND, np.float32), sl])[:W]
        sl = sl.transpose(1, 0, 2)
        band = fr[H - SB:]
        fr[H - SB:] = band * (1 - BAND_A) + sl * BAND_A
        e_sym = ease((t - 0.10) / 0.3)
        fr += GLOW * (np.array(ACCENT, np.float32) * (0.10 + 0.55 * min(1.0, env[fi])) * e_sym)
        img = Image.fromarray(np.clip(fr, 0, 255).astype(np.uint8), "RGB")
        pts = scope_points(t, 0, W, H - SB, 30 if SQ else 38)
        draw_scope(img, pts, 3, alpha=0.75)
        d = ImageDraw.Draw(img, "RGBA")
        # Symbol pops in with a back-ease overshoot.
        if t >= 0.10:
            p = back((t - 0.10) / 0.42)
            sc_ = 0.4 + 0.6 * p
            sw_, sh_ = max(2, int(SW * sc_)), max(2, int(SH * sc_))
            sim = SYM.resize((sw_, sh_), Image.LANCZOS)
            al = min(1.0, (t - 0.10) / 0.14)
            if al < 1:
                sim.putalpha(sim.getchannel("A").point(lambda v: int(v * al)))
            img.paste(sim, (int(W / 2 - sw_ / 2), int(sy + SH / 2 - sh_ / 2)), sim)
        # Sound arcs.
        R0, span = 132 * f_dot, 300 * f_dot
        for ta in ARCS:
            if t < ta:
                continue
            R = R0 + span / 0.85 * (t - ta)
            life = 1 - (R - R0) / span
            if life <= 0:
                continue
            wdt = max(3, int(10 * f_dot * (0.6 + 0.4 * life)))
            d.arc([dotx - R, doty - R, dotx + R, doty + R], -42, 28, fill=ACCENT + (int(255 * life),), width=wdt)
        # Wordmark rises in.
        if t >= 0.30:
            e = ease((t - 0.30) / 0.4)
            wm = WM.copy()
            if e < 1:
                wm.putalpha(wm.getchannel("A").point(lambda v: int(v * e)))
            img.paste(wm, ((W - WMW) // 2, int(wy + 18 * (1 - e))), wm)
        e = ease((t - 0.55) / 0.35)
        if e > 0:
            f = font(DISP, CL)
            d.text((W / 2, cy + 16 * (1 - e)), spec["caption"], font=f, fill=TEXT + (int(255 * e),), anchor="ma")
        # The repo URL types in, inside an outlined pill.
        uf = font(MONO, UF)
        url = spec["sub"]
        uw = uf.getlength(url)
        px0, px1 = W / 2 - uw / 2 - UF * 0.7, W / 2 + uw / 2 + UF * 0.7
        e = ease((t - 0.8) / 0.3)
        if e > 0:
            d.rounded_rectangle([px0, uy, px1, uy + PILL_H], radius=PILL_H / 2, outline=ACCENT + (int(255 * e),), width=3)
        if t >= 0.85:
            k = min(len(url), int((t - 0.85) / (1 / 60)) + 1)
            d.text((W / 2 - uw / 2, uy + PILL_H / 2), url[:k], font=uf, fill=ACCENT + (255,), anchor="lm")
            if t < 0.85 + len(url) / 60 + 0.35:
                d.text((W / 2 - uw / 2 + uf.getlength(url[:k]), uy + PILL_H / 2), "_", font=uf, fill=ACCENT + (255,), anchor="lm")
        e = ease((t - 1.45) / 0.4)
        if e > 0:
            d.text((W / 2, fy), spec.get("foot", ""), font=font(MONO, FF), fill=MUTED + (int(255 * e),), anchor="ma")
        return img.tobytes()


def main():
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    gain_af = f"volume={gain}dB"
    if spec.get("fade_out"):
        gain_af += f",afade=t=out:st={DUR - spec['fade_out']:.3f}:d={spec['fade_out']}"
    enc = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}",
                            "-r", str(FPS), "-i", "-", "-i", media(spec["audio"]), "-af", gain_af, "-map", "0:v",
                            "-map", "1:a", "-t", f"{DUR}", "-c:v", "libx264", "-preset", "medium", "-crf", "14",
                            "-pix_fmt", "yuv420p", "-c:a", "pcm_s24le", "-ar", str(SR), "-ac", "2", out],
                           stdin=subprocess.PIPE)
    only = os.environ.get("SP_FRAMES")  # e.g. "0,90,300": write PNG stills instead (for checking)
    if only:
        enc.stdin.close()
        enc.kill()
        for fi in [int(v) for v in only.split(",")]:
            Image.frombytes("RGB", (W, H), render(fi)).save(f"{out}.{fi}.png")
        return
    ctx = mp.get_context("fork")
    with ctx.Pool(int(os.environ.get("SP_JOBS", "7"))) as pool:
        for k, buf in enumerate(pool.imap(render, range(NF), chunksize=6)):
            enc.stdin.write(buf)
            if k % 120 == 0:
                print(f"  frame {k}/{NF}", file=sys.stderr)
    enc.stdin.close()
    if enc.wait() != 0:
        sys.exit("ffmpeg failed")
    print(out)


if __name__ == "__main__":
    main()
