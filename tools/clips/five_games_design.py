"""five_games_design.py: a copy of design.py for the Brusverk five-games montage (five_games.json), with
the badge placeable per piece: "badge_pos": "tl" | "tr" | "tc" (cut default, or per piece). Otherwise unchanged.

Motion-designed version of a game + panel cut (the "design" pass on v8_game). Run from the repo root:
  python3 tools/clips/design.py <cut.json> <wide|hd|square> <out.mp4>

Same cut format as assemble.py (see tools/clips/v8_game_design.json). The sound is assemble.py's audio
graph unchanged, so the mix is identical; only the picture differs:
- the cut between pieces is a "signal sweep": an orange scope trace wipes right to left, starting
  exactly on the sound cut;
- game footage gets a slow push-in (a short settle on the first frames), a grade that sits with the
  dark panel and a vignette; HUD stays clear of anything we draw;
- a Brusverk badge (symbol, wordmark, SOUND ON with a live mini waveform of the game audio) sits
  top-centre on game footage, between the position list and the minimap;
- the lower third has the panel's orange "changed line" marker, slides in and types its sub line;
- the end card pushes the footage back (blur and darken), the logo pops in and emits sound arcs,
  then the claim, the typed URL and the stack line.
Media paths starting with clips_out/ are read from $CLIPS instead when it is set. A game path may hold
{mode} (720p, 1080p or sq) for footage captured separately per format; footage already at the output size
(e.g. a native 1080x1080 capture) is not cropped, only pushed in. With "continuous_audio": true, the
sound of contiguous pieces from one file runs on unbroken (no fade at each caption change).
v2 additions (1e in FILMING.md):
- "panel" may be a dict keyed by 720p/1080p/sq (a 1080p render serves 720p too, scaled down);
- a piece with "cut": "hard" is joined by a hard cut instead of the sweep (montages on the beat);
- a piece with "hold": true keeps the previous piece's lower third, already in place, across the cut;
- "hud_dim": [[x, y, w, h, blur_sigma, darken, feather_px], ...] softens busy HUD areas of the game footage (source
  pixels, feathered), e.g. the standings list and the controls strip behind the lower third;
- "master_limit": a peak limiter on the final mix (oversampled), for a true peak under -1 dBTP;
- a piece may set its own "gain_db" (else game_gain_db).
"""
import json
import os
import subprocess
import sys

FONTS = "target/clip-fonts"
MONO = f"{FONTS}/IBMPlexMono-Medium.ttf"
DISP = f"{FONTS}/SairaCondensed-Bold.ttf"
SYMBOL = "web/assets/brusverk-symbol.png"          # 198x250, orange, the dot and arcs cut out
WORDMARK = "web/assets/brusverk-wordmark-white.png"  # 703x120
C = dict(ground="0x0F141B", panel="0x161D27", text="0xE8ECF1", muted="0x8593A5", accent="0xFE6A37")
CLIPS = os.environ.get("CLIPS", "clips_out")


def media(p):
    return CLIPS + p[len("clips_out"):] if p.startswith("clips_out/") else p


cut = json.load(open(sys.argv[1]))
mode, out = sys.argv[2], sys.argv[3]
WIDE = mode in ("wide", "hd")  # hd: the wide layout at 1920x1080, every size scaled by K
K = 1.5 if mode == "hd" else 1.0
W, H = {"wide": (1280, 720), "hd": (1920, 1080)}.get(mode, (1080, 1080))
TAG = {"wide": "720p", "hd": "1080p"}.get(mode, "sq")


def sc(v):
    return round(v * K)

WIPE = cut.get("wipe", 0.2)
work = os.path.join("target", "clips_work", cut["name"] + "_" + mode)
os.makedirs(work, exist_ok=True)
n = 0


def textfile(s):
    global n
    n += 1
    p = os.path.join(work, f"d{n}.txt")
    open(p, "w").write(s)
    return p


def dt(s, x, y, font, size, color, t0=None, t1=None, extra=""):
    en = f":enable='between(t,{t0:.4f},{t1:.4f})'" if t0 is not None else ""
    return (f"drawtext=fontfile={font}:textfile={textfile(s)}:x={x}:y={y}:fontsize={size}"
            f":fontcolor={color}{extra}{en}")


def ease(t0, d, var="t"):
    """Cubic ease-out 0->1 over [t0, t0+d]."""
    return f"(1-pow(1-clip(({var}-{t0:.4f})/{d},0,1),3))"


def typed(s, x, y, font, size, color, t0, t1, spc=1 / 70):
    """Monospaced s typed in, a character every spc s, with a _ cursor; x is the left edge (a number).
    Font-line alignment keeps every prefix on one baseline; y is where y_align=text would put it."""
    yf, al = round(y - 0.33 * size), ":y_align=font"
    out = [dt(s[:k], x, yf, font, size, color, t0 + (k - 1) * spc, t0 + k * spc, extra=al) for k in range(1, len(s))]
    tend = t0 + (len(s) - 1) * spc
    out.append(dt(s, x, yf, font, size, color, tend, t1, extra=al))
    out.append(dt("_", f"'{x}+{size * 0.6}*min({len(s)},floor((t-{t0:.4f})/{spc:.5f})+1)'", yf, font, size,
                  color, t0, tend + 0.35, extra=al))
    return out


def dims(path):
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height",
                        "-of", "csv=p=0", path], capture_output=True, text=True, check=True)
    return tuple(int(v) for v in r.stdout.strip().split(",") if v)[:2]


def probe(path):
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path],
                       capture_output=True, text=True, check=True)
    return float(r.stdout)


pieces = cut["pieces"]
for i, p in enumerate(pieces):
    if p.get("hold") and i > 0:  # carry the previous lower third over the cut, already in place
        p["caption"], p["sub"] = pieces[i - 1].get("caption"), pieces[i - 1].get("sub")
for p in pieces:
    if "panel" in p:
        src = p["panel"]
        if isinstance(src, dict):
            src = src.get(TAG) or src["1080p"]
        p["path"] = media(src.format(mode=TAG))
        p["len"] = probe(p["path"])
    else:
        p["path"] = media(p["game"].format(mode=TAG))
        p["len"] = p["dur"]

# ---------------- Audio: every piece placed on the timeline and mixed (not concatenated) ----------------
# Between pieces from different sources the sounds crossfade over "audio_xfade" s (default 0.3) centred on
# the cut: the outgoing piece runs on xf/2 past it, the incoming one starts xf/2 early. A hard cut
# ("cut": "hard") crossfades over 0.06 s; contiguous pieces of one file join with no fade at all.
# A piece's "gain_db" (else game_gain_db) sets its level; panel pieces play as rendered. "audio_pre": s
# lets a piece's sound fade in that long before its picture (bridges the logo open's quiet tail).
inputs, graph, alabels = [], [], []
XF = cut.get("audio_xfade", 0.3)


def joined(a, b):
    """b carries straight on from a: same game file, b starts where a ends."""
    return ("game" in a and "game" in b and a["path"] == b["path"]
            and abs(a["start"] + a["len"] - b["start"]) < 1e-6)


def xf_between(a, b):
    if a is None or b is None or joined(a, b):
        return 0.0
    return 0.06 if b.get("cut") == "hard" else XF


T = 0.0
for i, piece in enumerate(pieces):
    prv = pieces[i - 1] if i > 0 else None
    nxt = pieces[i + 1] if i + 1 < len(pieces) else None
    xin, xout = xf_between(prv, piece), xf_between(piece, nxt)
    L_ = piece["len"]
    post = xout / 2
    if "panel" in piece:
        pre = 0.0
        inputs += ["-i", piece["path"]]
        g = 0.0
    else:
        pre = min(piece.get("audio_pre", xin / 2), piece["start"])  # "audio_pre": an earlier, longer fade-in
        if "audio_pre" in piece:
            xin = pre + xin / 2
        g = piece.get("gain_db", cut.get("game_gain_db", 0.0))
        inputs += ["-ss", f"{piece['start'] - pre:.4f}", "-t", f"{L_ + pre + post:.4f}", "-i", piece["path"]]
    k = sum(1 for a in inputs if a == "-i") - 1
    tot = L_ + pre + post
    af = f"volume={g}dB" + (f",{piece['af']}" if piece.get("af") else "") + f",apad,atrim=0:{tot:.4f}"  # "af": extra filters
    if not (prv is not None and joined(prv, piece)):
        af += f",afade=t=in:d={max(xin, 0.03 if i > 0 else 0.01):.3f}"
    if "card" in piece:
        af += f",afade=t=out:st={tot - 2.0:.4f}:d=2.0"
    elif not (nxt is not None and joined(piece, nxt)):
        d = max(xout, 0.03)
        af += f",afade=t=out:st={tot - d:.4f}:d={d:.3f}"
    ms = max(0, round((T - pre) * 1000))
    graph.append(f"[{k}:a]aresample=48000,aformat=channel_layouts=stereo,{af},adelay={ms}|{ms}[a{i}]")
    alabels.append(f"[a{i}]")
    T += L_
graph.append("".join(alabels) + f"amix=inputs={len(alabels)}:normalize=0:duration=longest,atrim=0:{T:.4f}[aout]")
AOUT = "[aout]"
if cut.get("master_limit"):
    graph.append("[aout]aresample=192000,alimiter=limit=0.78:attack=4:release=60:level=disabled,aresample=48000[alim]")
    AOUT = "[alim]"
# Optional beds under the whole cut, mixed over the game sound: a music render that runs on across cuts, a
# closing sting. "beds": [{"path": "x.wav", "gain_db": -6, "delay": 2.0, "highpass": 60,
# "fade_out": [start, dur], "volume": "<expr in t>"}] (times in cut time). The sum goes through a limiter.
beds = cut.get("beds", [cut["bed"]] if "bed" in cut else [])
if beds:
    mix = [AOUT]
    for b, bed in enumerate(beds):
        k = sum(1 for a in inputs if a == "-i")
        inputs += ["-i", media(bed["path"])]
        bf = f"[{k}:a]aresample=48000,aformat=channel_layouts=stereo,volume={bed.get('gain_db', 0.0)}dB"
        if bed.get("highpass"):
            bf += f",highpass=f={bed['highpass']}"
        if bed.get("delay"):
            ms = round(bed["delay"] * 1000)
            bf += f",adelay={ms}|{ms}"
        if bed.get("volume"):  # an ffmpeg volume expression in cut time, e.g. "if(gte(t,12),1.4,1)"
            bf += f",volume='{bed['volume']}':eval=frame"
        if bed.get("fade_out"):
            bf += f",afade=t=out:st={bed['fade_out'][0]}:d={bed['fade_out'][1]}"
        graph.append(bf + f"[bed{b}]")
        mix.append(f"[bed{b}]")
    graph.append("".join(mix) + f"amix=inputs={len(mix)}:normalize=0:duration=first,"
                 "aresample=192000,alimiter=limit=0.79:attack=5:release=80:level=disabled,aresample=48000[amix]")
    AOUT = "[amix]"

# ---------------- Video ----------------
# Contiguous game pieces from one file (a shot and the end card over it) become one segment, so the
# footage runs on under the card. Every segment that is followed by another runs WIPE s longer
# (more footage, or the panel's last frame held) to feed the sweep that starts on the cut.
segs, T = [], 0.0
for p in pieces:
    last = segs[-1] if segs else None
    if (last and "game" in p and last["kind"] == "game" and last["path"] == p["path"]
            and abs(last["start"] + last["len"] - p["start"]) < 1e-6):
        last["parts"].append((last["len"], p))
        last["len"] += p["len"]
    else:
        segs.append(dict(kind="panel" if "panel" in p else "game", path=p["path"], start=p.get("start", 0),
                         len=p["len"], T=T, parts=[(0.0, p)]))
    T += p["len"]
TOTAL = T
HARD = 1 / 60  # a hard cut: a one-frame xfade
TR = [None] + [HARD if sg["parts"][0][1].get("cut") == "hard" else WIPE for sg in segs[1:]]

nin = sum(1 for a in inputs if a == "-i")


def add_input(args):
    global nin
    inputs.extend(args)
    nin += 1
    return nin - 1


# Badge: [symbol wordmark | ~wave~ SOUND ON], rendered once to a PNG.
bh = sc(50) if WIDE else 58
k = bh / 50
b_sym_h, b_wm_h = round(34 * k), round(24 * k)
b_sym_w, b_wm_w = round(b_sym_h * 198 / 250), round(b_wm_h * 703 / 120)
chip_w = round(12 * k) + b_sym_w + round(10 * k) + b_wm_w + round(14 * k)
wave_w, wave_h, wave_x = round(50 * k), round(26 * k), round(12 * k)
pill_w = round(205 * k)
badge_w = chip_w + pill_w
badge_png = os.path.join(work, "badge.png")
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", SYMBOL, "-i", WORDMARK, "-filter_complex",
                f"color=c={C['ground']}@0.84:s={chip_w}x{bh},format=rgba[chip];"
                f"[0:v]scale={b_sym_w}:{b_sym_h},format=rgba[s];[1:v]scale={b_wm_w}:{b_wm_h},format=rgba[w];"
                f"[chip][s]overlay={round(12 * k)}:(H-h)/2[c1];"
                f"[c1][w]overlay={round(12 * k) + b_sym_w + round(10 * k)}:(H-h)/2+1[c2];"
                f"color=c={C['accent']}:s={pill_w}x{bh},format=rgba,"
                f"drawtext=fontfile={DISP}:text='SOUND ON':fontsize={round(32 * k)}:fontcolor={C['ground']}"
                f":x={wave_x + wave_w}+(w-{wave_x + wave_w}-text_w)/2:y=(h-text_h)/2-2[pill];"
                f"[c2][pill]hstack", "-frames:v", "1", badge_png], check=True)
BM = sc(28) if WIDE else 30


def badge_xy(pos):
    y = sc(22) if WIDE else 36
    if pos == "tl":
        return BM, y
    if pos == "tr":
        return W - badge_w - BM, y
    return (W - badge_w) // 2, y


badge_x, badge_y = badge_xy(cut.get("badge_pos", "tc"))

# Scrim over game footage: navy gradients from the left edge (calms the standings list) and the bottom
# (a bed for the lower third), rendered once to a PNG. "scrim": {"left": [width_frac, alpha], "bottom": [...]}
SCRIM = None
if cut.get("scrim"):
    lw_, la_ = cut["scrim"].get("left", [0.0, 0.0])
    hb_, ba_ = cut["scrim"].get("bottom", [0.0, 0.0])
    SCRIM = os.path.join(work, "scrim.png")
    lx_, by_ = max(1, round(lw_ * W)), max(1, round(hb_ * H))
    aexpr = (f"255*(1-(1-{la_}*pow(clip(1-X/{lx_},0,1),1.6))*(1-{ba_}*pow(clip((Y-{H - by_})/{by_},0,1),1.6)))")
    r_, g_, b_ = (int(C["ground"][i:i + 2], 16) for i in (2, 4, 6))
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"color=c=black:s={W}x{H}:d=1",
                    "-vf", f"format=rgba,geq=r={r_}:g={g_}:b={b_}:a='{aexpr}'", "-frames:v", "1", SCRIM], check=True)

vlabels = []
for si, sg in enumerate(segs):
    extra = TR[si + 1] if si + 1 < len(segs) else 0.0
    vdur = sg["len"] + extra
    if sg["kind"] == "panel":
        j = add_input(["-i", sg["path"]])
        graph.append(f"[{j}:v]fps=60,scale={W}:{H},setsar=1,tpad=stop_mode=clone:stop_duration={extra},"
                     f"format=yuv420p[sv{si}]")
        vlabels.append(f"[sv{si}]")
        continue
    j = add_input(["-ss", str(sg["start"]), "-t", f"{vdur:.4f}", "-i", sg["path"]])
    first = sg["T"] == 0
    # Push-in: a settle from a slight zoom on the first frames (a punch on the cut), then a slow drift.
    # The first frame is the thumbnail: no punch there, so the HUD is whole.
    punch = 0.0 if first else sg["parts"][0][1].get("punch", 0.03)
    z = f"1+{punch}*pow(1-min(on/60/0.45,1),3)+0.025*on/60/{vdur:.3f}"
    zp = f"zoompan=z='{z}':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=1:fps=60"
    if dims(sg["path"]) == (W, H):  # captured at the output size: upscale for the push-in, no crop
        geo = f"fps=60,scale={2 * W}:{2 * H}:flags=bicubic,{zp}:s={W}x{H}"
    else:
        geo = (f"fps=60,{zp}:s={W}x{H}" if WIDE else
               f"fps=60,crop=1080:1080:420:0,scale=2160:2160:flags=bicubic,{zp}:s=1080x1080")
    grade = "eq=contrast=1.05:saturation=0.9:gamma=0.97,colorbalance=rs=-0.02:bs=0.04:rm=-0.01:bm=0.02,vignette=angle=0.45"
    chain = []
    src = f"[{j}:v]"
    for k, (rx, ry, rw, rh, sig, dark, f) in enumerate(cut.get("hud_dim", [])):
        # Soften a busy HUD area in source pixels: a light blur, darkened, desaturated, with wide feathered
        # edges (f px) so it reads as a scrim, not a box.
        chain.append(f"{src}split=2[hb{si}_{k}][hr{si}_{k}];"
                     f"[hr{si}_{k}]crop={rw}:{rh}:{rx}:{ry},gblur=sigma={sig},"
                     f"eq=brightness={-dark}:saturation=0.55,format=yuva444p[hc{si}_{k}];"
                     f"color=c=black:s={rw}x{rh}:r=60:d={vdur + 1:.4f},format=gray,"
                     f"drawbox=x={f}:y={f}:w={rw - 2 * f}:h={rh - 2 * f}:color=white:t=fill,gblur=sigma={f / 2.5:g}[hm{si}_{k}];"
                     f"[hc{si}_{k}][hm{si}_{k}]alphamerge[ha{si}_{k}];"
                     f"[hb{si}_{k}][ha{si}_{k}]overlay={rx}:{ry}:shortest=1[hd{si}_{k}]")
        src = f"[hd{si}_{k}]"
    chain.append(f"{src}{geo},{grade},setsar=1,format=yuv420p[g{si}]")
    if SCRIM:
        js_ = add_input(["-loop", "1", "-framerate", "60", "-t", f"{vdur:.4f}", "-i", SCRIM])
        chain.append(f"[g{si}][{js_}:v]overlay=0:0:shortest=1,format=yuv420p[g{si}x]")
    cur = f"g{si}x" if SCRIM else f"g{si}"

    def ov(layer, x, y, en=None):
        global cur
        e = f":enable='{en}'" if en else ""
        chain.append(f"[{cur}][{layer}]overlay=x='{x}':y='{y}'{e}[{cur}o]")
        cur = cur + "o"

    # Badge with a live mini waveform of the game audio (ground-coloured on the orange pill).
    badge_x, badge_y = badge_xy(sg["parts"][0][1].get("badge_pos", cut.get("badge_pos", "tc")))
    jb = add_input(["-loop", "1", "-framerate", "60", "-t", f"{vdur:.4f}", "-i", badge_png])
    cfade, ct0 = "", 0.0
    for t0, p in sg["parts"]:
        if "card" in p:  # the end card's logo takes over from the badge
            cfade, ct0 = f",fade=t=out:st={t0:.3f}:d=0.3:alpha=1", t0
    chain.append(f"[{jb}:v]format=rgba{cfade}[bd{si}]")
    ov(f"bd{si}", badge_x, badge_y)
    chain.append(f"[{j}:a]showwaves=s={wave_w}x{wave_h}:mode=cline:rate=60:colors={C['ground']}:draw=full"
                 f":scale=sqrt,format=rgba[mw{si}]")
    chain.append(f"[mw{si}]fade=t=out:st={ct0:.3f}:d=0.3:alpha=1[mwf{si}]" if cfade else f"[mw{si}]null[mwf{si}]")
    ov(f"mwf{si}", badge_x + chip_w + wave_x, badge_y + (bh - wave_h) // 2)

    card = None
    for t0, p in sg["parts"]:
        if "card" in p:
            card = (t0, p)
            continue
        if not p.get("caption"):  # a shot that plays without a lower third
            continue
        # Ends with the segment, or stays on while an end card pushes it back.
        t1 = t0 + p["len"] + (extra if (t0, p) == sg["parts"][-1] else 0.5)
        # Lower third: dark box with the orange "changed line" marker; slides in unless it is the
        # very first frame of the clip (the thumbnail must be complete).
        bx, by, bw, bhh = (sc(24), H - sc(166), sc(860), sc(142)) if WIDE else (24, H - 206, W - 48, 170)
        static = (first and t0 == 0) or p.get("hold", False)
        e = "1" if static else ease(t0 + 0.02, 0.38)
        off = f"-({bw}+40)*(1-{e})"
        chain.append(f"color=c={C['ground']}@0.80:s={bw}x{bhh}:r=60:d={vdur:.4f},format=rgba[lb{si}];"
                     f"color=c={C['accent']}:s={sc(6)}x{bhh}:r=60:d={vdur:.4f},format=rgba[la{si}]")
        en = f"between(t,{t0:.4f},{t1:.4f})"
        ov(f"lb{si}", f"{bx}{off}", by, en)
        ov(f"la{si}", f"{bx}{off}", by, en)
        capx, capy = bx + sc(18), by + sc(16)
        capfs, subfs = (sc(52), sc(24)) if WIDE else (58, 26)
        suby = capy + (sc(70) if WIDE else 80)
        chain[-1] = chain[-1][:-len(f"[{cur}]")] + "," + dt(p["caption"], f"'{capx}{off}'", capy, DISP, capfs,
                                                            C["text"], t0, t1) + f"[{cur}]"
        if p.get("sub"):
            if static:
                subs = [dt(p["sub"], capx, round(suby - 0.33 * subfs), MONO, subfs, C["accent"], t0, t1,
                           extra=":y_align=font")]
            else:
                subs = typed(p["sub"], capx, suby, MONO, subfs, C["accent"], t0 + 0.38, t1)
            chain[-1] = chain[-1][:-len(f"[{cur}]")] + "," + ",".join(subs) + f"[{cur}]"

    if card:
        c0, p = card
        c = p["card"]
        # Push the footage back: blur and darken fade in over 0.45 s.
        chain.append(f"[{cur}]split[cs{si}][cb{si}];[cb{si}]gblur=sigma={18 * K:g}:enable='gte(t,{c0 - 0.05:.3f})',"
                     f"format=yuva420p,fade=t=in:st={c0:.3f}:d=0.45:alpha=1[cbf{si}];"
                     f"[cs{si}][cbf{si}]overlay[cbo{si}];"
                     f"color=c={C['ground']}@0.80:s={W}x{H}:r=60:d={vdur:.4f},format=rgba,"
                     f"fade=t=in:st={c0:.3f}:d=0.45:alpha=1[dk{si}];[cbo{si}][dk{si}]overlay[cd{si}]")
        cur = f"cd{si}"
        # Layout: symbol, wordmark, claim, URL, stack, as one centred column.
        if WIDE:
            SH, WMW, CL, UF, FF = sc(140), sc(340), sc(62), sc(34), sc(22)
            g = tuple(sc(v) for v in (22, 40, 26, 24))
        else:
            SH, WMW, CL, UF, FF, g = 200, 480, 84, 40, 26, (30, 54, 34, 28)
        SW = round(SH * 198 / 250)
        WMH = round(WMW * 120 / 703)
        col = SH + g[0] + WMH + g[1] + CL + g[2] + UF + g[3] + FF
        top = (H - col) // 2 - (sc(14) if WIDE else 20)
        sy = top
        wy = sy + SH + g[0]
        cy = wy + WMH + g[1]
        uy = cy + CL + g[2]
        fy = uy + UF + g[3]
        # Symbol pops in (back-ease overshoot from 40 %).
        ts = c0 + 0.08
        pp = f"clip((t-{ts:.3f})/0.42,0,1)"
        back = f"(1+2.70158*pow({pp}-1,3)+1.70158*pow({pp}-1,2))"
        js = add_input(["-loop", "1", "-framerate", "60", "-t", f"{vdur:.4f}", "-i", SYMBOL])
        chain.append(f"[{js}:v]format=rgba,scale=w='max(2,{SW}*(0.4+0.6*{back}))':h=-1:eval=frame,"
                     f"fade=t=in:st={ts:.3f}:d=0.14:alpha=1[sym{si}]")
        ov(f"sym{si}", f"{W / 2}-w/2", f"{sy + SH / 2}-h/2", f"gte(t,{c0:.3f})")
        # Sound arcs leave the symbol's dot, like its own arcs carrying on outwards.
        f = SH / 250
        dotx, doty = W / 2 - SW / 2 + 81 * f, sy + 162 * f
        R0, span = 132 * f, 240 * f
        AW, AH = int(R0 + span + 20), int(2 * 0.72 * (R0 + span) + 20)
        sig = 3.4 * f * 1.4
        terms = []
        for a in range(3):
            ta = c0 + 0.40 + 0.16 * a
            R = f"({R0:.1f}+{span / 0.85:.1f}*(T-{ta:.3f}))"
            life = f"gt(T,{ta:.3f})*clip(1-({R}-{R0:.1f})/{span:.1f},0,1)"
            terms.append(f"exp(-pow((hypot(X,Y-{AH / 2})-{R})/{sig:.2f},2))*{life}")
        gate = f"clip((0.72-abs(atan2(Y-{AH / 2},X)))/0.12,0,1)"
        alpha = f"255*min(1,({'+'.join(terms)}))*{gate}"
        chain.append(f"color=c=black@0:s={AW}x{AH}:r=60:d={vdur:.4f},format=rgba,"
                     f"geq=r=254:g=106:b=55:a='{alpha}':enable='between(t,{c0 + 0.38:.3f},{c0 + 1.6:.3f})'[arc{si}]")
        ov(f"arc{si}", int(dotx), int(doty - AH / 2), f"between(t,{c0 + 0.38:.3f},{c0 + 1.6:.3f})")
        # Wordmark rises in, then the claim, the URL types, the stack fades in.
        jw = add_input(["-loop", "1", "-framerate", "60", "-t", f"{vdur:.4f}", "-i", WORDMARK])
        chain.append(f"[{jw}:v]format=rgba,scale={WMW}:-1,fade=t=in:st={c0 + 0.3:.3f}:d=0.25:alpha=1[wm{si}]")
        ov(f"wm{si}", f"{(W - WMW) // 2}", f"{wy}+16*(1-{ease(c0 + 0.3, 0.4)})", f"gte(t,{c0:.3f})")
        e = ease(c0 + 0.5, 0.35)
        texts = [dt(c["caption"], "(w-text_w)/2", f"'{cy}+16*(1-{e})'", DISP, CL, C["text"], c0 + 0.5, vdur,
                    extra=f":alpha='{e}'")]
        ux = round((W - len(c["sub"]) * UF * 0.6) / 2)
        texts += typed(c["sub"], ux, uy, MONO, UF, C["accent"], c0 + 0.8, vdur)
        e = ease(c0 + 1.3, 0.4)
        texts.append(dt(c.get("foot", ""), "(w-text_w)/2", fy, MONO, FF, C["muted"], c0 + 1.3, vdur,
                        extra=f":alpha='{e}'"))
        chain.append(f"[{cur}]{','.join(texts)}[ct{si}]")
        cur = f"ct{si}"
    chain.append(f"[{cur}]format=yuv420p[sv{si}]")
    graph += chain
    vlabels.append(f"[sv{si}]")

# Signal sweep between segments: xfade reveals the next segment right to left behind a scope trace.
PE = "(P*P*(3-2*P))"
cur = vlabels[0]
for si in range(1, len(segs)):
    T = segs[si]["T"]
    graph.append(f"{cur}{vlabels[si]}xfade=transition=custom:duration={TR[si]:.5f}:offset={T:.4f}"
                 f":expr='if(gt(X/W,{PE}),B,A)'[x{si}]")
    cur = f"[x{si}]"
LW = 44
SWEPT = [si for si in range(1, len(segs)) if TR[si] == WIPE]
if SWEPT:  # one continuous take has no cuts, so no sweep
    graph.append(f"color=c=black@0:s={LW}x{H}:r=60:d={TOTAL:.4f},format=rgba,"
                 f"geq=r=254:g='106+130*exp(-pow((X-{LW // 2})/1.6,2))':b='55+150*exp(-pow((X-{LW // 2})/1.6,2))'"
                 f":a='255*min(1,exp(-pow((X-{LW // 2})/2.4,2))+0.32*exp(-pow((X-{LW // 2})/9,2)))',split={len(SWEPT)}"
                 + "".join(f"[ln{si}]" for si in SWEPT))
    for si in SWEPT:
        T = segs[si]["T"]
        P = f"clip(1-(t-{T:.4f})/{WIPE},0,1)"
        graph.append(f"{cur}[ln{si}]overlay=x='W*{P}*{P}*(3-2*{P})-{LW // 2}':y=0"
                     f":enable='between(t,{T:.4f},{T + WIPE:.4f})'[y{si}]")
        cur = f"[y{si}]"
graph.append(f"{cur}trim=duration={TOTAL:.4f},format=yuv420p[v]")

fcfile = os.path.join(work, "graph.txt")
open(fcfile, "w").write(";\n".join(graph))
cmd = ["ffmpeg", "-v", "error", "-y", *inputs, "-filter_complex_script", fcfile, "-map", "[v]", "-map", AOUT,
       "-c:v", "libx264", "-preset", "slow", "-crf", "17", "-profile:v", "high", "-pix_fmt", "yuv420p", "-r", "60",
       "-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2", "-movflags", "+faststart", out]
subprocess.run(cmd, check=True)
print(out)
